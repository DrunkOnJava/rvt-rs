#!/usr/bin/env python3
"""Inspect gzip members and anomalies across streams."""
import csv
import os
import struct
import zlib

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
STREAMS_DIR = os.path.join(ROOT, "streams")
MANIFEST = os.path.join(ROOT, "MANIFEST.tsv")

def load_stream(model, stream):
    return open(os.path.join(STREAMS_DIR, model, stream), "rb").read()

def inspect_contents():
    print("=== Inspecting Contents streams ===")
    with open(MANIFEST, newline="") as f:
        for r in csv.DictReader(f, delimiter="\t"):
            if r["stream"] == "Contents":
                d = load_stream(r["model"], r["stream"])
                p = d.find(b"\x1f\x8b\x08")
                print(f"  {r['model']:28s} len={len(d):4d} gz_pos={p:3d} head={d[:32].hex(' ')}")
                if p != -1:
                    print(f"    around {p}: {d[max(0,p-8):p+24].hex(' ')}")
                    try:
                        dec = zlib.decompressobj(16 + zlib.MAX_WBITS)
                        out = dec.decompress(d[p:])
                        out += dec.flush()
                        print(f"    inflated ok! eof={dec.eof} out_len={len(out)} unused={len(dec.unused_data)}")
                    except zlib.error as e:
                        print(f"    inflate err: {e}")

def walk_members_raw(data, start, max_members=10):
    pos = start
    members = []
    for i in range(max_members):
        if pos >= len(data):
            break
        if data[pos:pos+3] != b"\x1f\x8b\x08":
            members.append(("NO_HDR", pos, data[pos:pos+16].hex(" ")))
            break
        dec = zlib.decompressobj(16 + zlib.MAX_WBITS)
        try:
            out = dec.decompress(data[pos:])
            out += dec.flush()
            consumed = len(data[pos:]) - len(dec.unused_data)
            if dec.eof:
                members.append(("OK", pos, consumed, len(out)))
                pos += consumed
            else:
                members.append(("TRUNC", pos, consumed, len(out)))
                break
        except zlib.error as e:
            members.append(("ERR", pos, str(e)))
            break
    return members, pos

def inspect_single_member_bytes(data, start, label):
    print(f"\n=== {label} len={len(data)} start={start} ===")
    # Find all bytes around multiples of 65536 and also try skipping bytes at various offsets
    print(f"  data[0..32]:   {data[:32].hex(' ')}")
    print(f"  data[start..start+20]: {data[start:start+20].hex(' ')}")
    print(f"  data[-32:]:    {data[-32:].hex(' ')}")
    for b in range(0xfe00, min(len(data), 0x10200)):
        pass
    # Look for gzip trailer / end of deflate stream in Formats/Latest?
    # Better: find the exact prefix length where zlib starts failing or where skipping k bytes fixes CRC!
    # Also inspect raw deflate error if we drop the gzip wrapper (wbits=-15)
    if data[start:start+3] == b"\x1f\x8b\x08":
        flg = data[start+3]
        print(f"  gzip flg=0x{flg:02x} mtime={struct.unpack_from('<I', data, start+4)[0]} xfl=0x{data[start+8]:02x} os=0x{data[start+9]:02x}")
        hdr_len = 10
        dec = zlib.decompressobj(-zlib.MAX_WBITS)
        try:
            out = dec.decompress(data[start+hdr_len:])
            out += dec.flush()
            consumed = len(data[start+hdr_len:]) - len(dec.unused_data)
            crc_actual = zlib.crc32(out) & 0xffffffff
            isize_actual = len(out) & 0xffffffff
            trailer_off = start + hdr_len + consumed
            crc_stored, isize_stored = struct.unpack_from("<II", data, trailer_off)
            print(f"  raw deflate eof={dec.eof} consumed={consumed} trailer_off={trailer_off} (remaining={len(data)-trailer_off})")
            print(f"  out_len={len(out)} isize_actual={isize_actual} isize_stored={isize_stored} diff={isize_actual-isize_stored}")
            print(f"  crc_actual=0x{crc_actual:08x} crc_stored=0x{crc_stored:08x}")
            print(f"  bytes at trailer_off-8..+16: {data[trailer_off-8:trailer_off+16].hex(' ')}")
        except zlib.error as e:
            print(f"  raw deflate err: {e}")

    # Test removing `skip` bytes at position `off` (step over candidate ranges)
    # Wait: for Global/Latest (68508 bytes) just above 65536, test removing 0..32 bytes around 65536, or removing last k bytes!
    if 65000 < len(data) < 75000:
        print("  Testing single contiguous removal in [60000, len) for length 1..64...")
        hits = []
        hdr_len = 10
        for cut in range(len(data) - 64, 60000, -1):
            for skip in (1, 2, 3, 4, 5, 6, 7, 8, 12, 16, 20, 24, 32, 44, 64):
                if cut + skip > len(data):
                    continue
                # Quick test only at 1024-byte aligned or 512-byte aligned or near 65536 first
                if cut % 512 != 0 and not (65500 <= cut <= 65560):
                    continue
                buf = data[start:cut] + data[cut+skip:]
                try:
                    d = zlib.decompressobj(16 + zlib.MAX_WBITS)
                    out = d.decompress(buf)
                    out += d.flush()
                    if d.eof:
                        hits.append((cut, skip, len(out), len(d.unused_data)))
                except zlib.error:
                    pass
        print(f"  Hits: {hits[:20]}")

    # Even simpler: check every offset for a 4-byte or 8-byte insertion in Formats/Latest?
    # First let's inspect Global/Latest 68508 for exact single-cut anywhere in 0..len(data)!
    if 65000 < len(data) < 75000:
        # Compare raw byte histogram around 65536
        for base in [65520, 65536]:
            print(f"  bytes around 0x{base:x} ({base}): {data[base-16:base+32].hex(' ')}")
        # Check every cut from 65400 to 65600 with skip 1..32
        hits = []
        for cut in range(start + 10, len(data)):
            pass
        # Fast probe for skip=1..16 at every 256-aligned or exact 0x10000 - k
        for base in [0x10000, 0xfff0, 0xfe00, 0xfc00, 0xf800, 0xf000, 0x8000]:
            for delta in range(-16, 17):
                cut = base + delta
                if cut <= start + 10 or cut >= len(data):
                    continue
                for skip in range(1, 33):
                    if cut + skip > len(data):
                        continue
                    buf = data[start:cut] + data[cut+skip:]
                    try:
                        d = zlib.decompressobj(16 + zlib.MAX_WBITS)
                        out = d.decompress(buf)
                        out += d.flush()
                        if d.eof:
                            hits.append((cut, hex(cut), skip, len(out), len(d.unused_data)))
                    except zlib.error:
                        pass
        print(f"  Near-power-of-two hits: {hits[:30]}")

def main():
    inspect_contents()

    print("\n=== Walking first 10 members of Global/* and Partitions/<n> ===")
    with open(MANIFEST, newline="") as f:
        for r in csv.DictReader(f, delimiter="\t"):
            st = r["stream"]
            if st.startswith("Global/") or st.startswith("Partitions/") or st == "Formats/Latest":
                d = load_stream(r["model"], st)
                gz_pos = 0 if st == "Formats/Latest" else (8 if st.startswith("Global/") else 44)
                members, end = walk_members_raw(d, gz_pos, max_members=10)
                has_err = any(m[0] != "OK" for m in members)
                if has_err or len(d) > 60000 or st.startswith("Partitions/"):
                    if st.startswith("Partitions/") and not has_err and len(d) < 100000:
                        continue
                    print(f"  {r['model']:28s} {st:30s} len={len(d):7d} members={members}")

    # Inspect just-above-64KB streams
    inspect_single_member_bytes(
        load_stream("racbasicsamplefamily-2026", "Global/Latest"), 8,
        "racbasicsamplefamily-2026 Global/Latest"
    )
    inspect_single_member_bytes(
        load_stream("rstbasic2024", "Global/ElemTable"), 8,
        "rstbasic2024 Global/ElemTable"
    )
    inspect_single_member_bytes(
        load_stream("rac_basic_sample_family-2016", "Formats/Latest"), 0,
        "rac_basic_sample_family-2016 Formats/Latest"
    )

if __name__ == "__main__":
    main()
