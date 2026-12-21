#!/usr/bin/env python3
"""Audit every stream kind across all 15 files: bytes, gzip members, and tails."""
import csv
import io
import os
import struct
import zipfile
import zlib
from collections import defaultdict

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
S = os.path.join(ROOT, "streams")
MANIFEST = os.path.join(ROOT, "MANIFEST.tsv")

KEEP = 64896
SKIP = 353
STRIDE = KEEP + SKIP

def load(m, st):
    return open(os.path.join(S, m, st), "rb").read()

def strip_periodic(data):
    out = bytearray()
    i = 0
    n = len(data)
    while i < n:
        end = min(i + KEEP, n)
        out.extend(data[i:end])
        i = end + SKIP
    return bytes(out)

def stream_kind(st):
    parts = st.split("/")
    if len(parts) == 2 and parts[0] == "Partitions" and parts[1].isdigit():
        return "Partitions/<n>"
    return st

def find_gz_members(data):
    """Find every 1f 8b 08 with flg == 0 and os == 0x0b, check inflate+CRC+ISIZE."""
    # Wait: also report any 1f 8b 08 with flg != 0 or os != 0x0b just in case!
    all_sig = []
    pos = 0
    while True:
        i = data.find(b"\x1f\x8b\x08", pos)
        if i == -1:
            break
        if i + 10 <= len(data):
            flg, xfl, osb = data[i+3], data[i+8], data[i+9]
            dec = zlib.decompressobj(16 + zlib.MAX_WBITS)
            try:
                out = dec.decompress(data[i:])
                out += dec.flush()
                cons = len(data[i:]) - len(dec.unused_data)
                if dec.eof:
                    all_sig.append(("OK", i, cons, len(out), flg, xfl, osb))
                else:
                    all_sig.append(("TRUNC", i, cons, len(out), flg, xfl, osb))
            except zlib.error as e:
                all_sig.append(("ERR", i, str(e), 0, flg, xfl, osb))
        pos = i + 1
    return all_sig

def main():
    by_kind = defaultdict(list)
    with open(MANIFEST, newline="") as f:
        for r in csv.DictReader(f, delimiter="\t"):
            m, st = r["model"], r["stream"]
            d = load(m, st)
            by_kind[stream_kind(st)].append((m, st, d))

    print("=== Summary of ALL 14 stream kinds ===")
    for kind in sorted(by_kind):
        items = by_kind[kind]
        sizes = [len(d) for _, _, d in items]
        gt = [x for x in items if len(x[2]) > KEEP]
        raw_ok = raw_bad = str_ok = str_bad = 0
        raw_streams_bad = 0
        str_streams_bad = 0
        # Also track false-positive 1f 8b 08 (flg!=0 or os!=0x0b)
        other_sig_ok = 0
        other_sig_err = 0
        for m, st, d in items:
            rm = find_gz_members(d)
            r_real = [h for h in rm if h[4] == 0 and h[6] == 0x0b]
            r_other = [h for h in rm if not (h[4] == 0 and h[6] == 0x0b)]
            other_sig_ok += sum(1 for h in r_other if h[0] == "OK")
            other_sig_err += sum(1 for h in r_other if h[0] != "OK")
            rok = sum(1 for h in r_real if h[0] == "OK")
            rbad = sum(1 for h in r_real if h[0] != "OK")
            raw_ok += rok
            raw_bad += rbad
            if rbad:
                raw_streams_bad += 1

            sd = strip_periodic(d) if len(d) > KEEP else d
            sm = find_gz_members(sd) if len(d) > KEEP else rm
            s_real = [h for h in sm if h[4] == 0 and h[6] == 0x0b]
            sok = sum(1 for h in s_real if h[0] == "OK")
            sbad = sum(1 for h in s_real if h[0] != "OK")
            str_ok += sok
            str_bad += sbad
            if sbad:
                str_streams_bad += 1

        print(f"{kind:30s} n={len(items):2d} >64896:{len(gt):2d} sizes=[{min(sizes):7d}..{max(sizes):7d}] raw={raw_ok:4d}ok/{raw_bad:3d}bad({raw_streams_bad:2d}st) strip={str_ok:4d}ok/{str_bad:2d}bad({str_streams_bad:2d}st) other_sig={other_sig_ok}ok/{other_sig_err}err")

    print("\n=== Check non-gzip stream kinds' internal structure & endings ===")
    for kind in ("BasicFileInfo", "Contents", "PartAtom", "ProjectInformation", "RevitPreview4.0", "TransmissionData"):
        print(f"\n[{kind}]")
        for m, st, d in by_kind[kind][:3]:
            if kind == "ProjectInformation":
                try:
                    zf = zipfile.ZipFile(io.BytesIO(d))
                    print(f"  {m:28s} len={len(d):5d} valid ZIP! bad={zf.testzip()} names={zf.namelist()}")
                except Exception as e:
                    print(f"  {m:28s} len={len(d):5d} ZIP err: {e}")
            elif kind == "PartAtom":
                txt = d.decode("utf-8")
                print(f"  {m:28s} len={len(d):5d} valid UTF-8 XML end={txt[-40:]!r}")
            elif kind == "TransmissionData":
                n_chars = struct.unpack_from("<I", d, 0)[0]
                txt = d[4:].decode("utf-16le")
                print(f"  {m:28s} len={len(d):5d} prefix_u32={n_chars} (4+2*n={4+2*n_chars}) end={txt[-40:]!r}")
            elif kind == "BasicFileInfo":
                print(f"  {m:28s} len={len(d):5d} head={d[:24].hex(' ')} tail={d[-32:].hex(' ')}")
            elif kind == "RevitPreview4.0":
                png = d.find(b"\x89PNG")
                print(f"  {m:28s} len={len(d):5d} png_at={png} head={d[:24].hex(' ')} tail={d[-24:].hex(' ')}")
            elif kind == "Contents":
                gz = d.find(b"\x1f\x8b\x08")
                dec = zlib.decompressobj(16 + zlib.MAX_WBITS)
                out = dec.decompress(d[gz:])
                rem = dec.unused_data
                print(f"  {m:28s} len={len(d):5d} gz@{gz} out={len(out)} rem={len(rem)} rem_hex={rem[:24].hex(' ')} ... {rem[-8:].hex(' ')}")
        # Check ALL 15 of Contents, ProjectInformation, PartAtom, TransmissionData, BasicFileInfo, RevitPreview4.0
        if kind == "ProjectInformation":
            ok = sum(1 for _, _, d in by_kind[kind] if zipfile.ZipFile(io.BytesIO(d)).testzip() is None)
            print(f"  ALL valid ZIPs: {ok}/{len(by_kind[kind])}")
        elif kind == "PartAtom":
            ok = sum(1 for _, _, d in by_kind[kind] if d.decode("utf-8").strip().endswith(">"))
            print(f"  ALL valid UTF-8 XML: {ok}/{len(by_kind[kind])}")
        elif kind == "TransmissionData":
            ok = sum(1 for _, _, d in by_kind[kind] if 4 + 2 * struct.unpack_from("<I", d, 0)[0] == len(d))
            print(f"  ALL exact 4+2*len UTF-16LE: {ok}/{len(by_kind[kind])}")
        elif kind == "RevitPreview4.0":
            ok = sum(1 for _, _, d in by_kind[kind] if d.find(b"\x89PNG") != -1 and d.endswith(b"IEND\xaeB`\x82"))
            print(f"  ALL contain PNG ending with IEND: {ok}/{len(by_kind[kind])}")
        elif kind == "Contents":
            # Check trailing bytes of Contents!
            for m, st, d in by_kind[kind]:
                gz = d.find(b"\x1f\x8b\x08")
                dec = zlib.decompressobj(16 + zlib.MAX_WBITS)
                out = dec.decompress(d[gz:])
                rem = dec.unused_data
                lz = 0
                while lz < len(rem) and rem[lz] == 0:
                    lz += 1
                if m in ("rac_basic_sample_family-2016", "racbasicsamplefamily-2025", "racbasicsamplefamily-2026", "rstbasic2024", "Revit_IFC5_Einhoven", "RE1-Architecture"):
                    print(f"    Contents {m:28s}: len={len(d)} gz@{gz} gz_end={len(d)-len(rem)} rem={len(rem)} lead0={lz} nz={len(rem)-lz} last=0x{rem[-1]:02x}")

if __name__ == "__main__":
    main()
