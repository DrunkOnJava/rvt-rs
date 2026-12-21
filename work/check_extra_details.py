#!/usr/bin/env python3
"""Check Partitions framing, Contents trailing bytes, and 1f 8b occurrences across all streams."""
import csv
import os
import struct
import zlib

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
S = os.path.join(ROOT, "streams")
MANIFEST = os.path.join(ROOT, "MANIFEST.tsv")

KEEP = 64896
SKIP = 353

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

print("=== 1. Verify ALL 15 Contents streams: gzip header, payload, trailing blob ===")
with open(MANIFEST, newline="") as f:
    for r in csv.DictReader(f, delimiter="\t"):
        if r["stream"] != "Contents":
            continue
        m = r["model"]
        d = load(m, "Contents")
        gz = d.find(b"\x1f\x8b\x08")
        dec = zlib.decompressobj(16 + zlib.MAX_WBITS)
        out = dec.decompress(d[gz:])
        rem = dec.unused_data
        l0 = 0
        while l0 < len(rem) and rem[l0] == 0:
            l0 += 1
        print(f"  {m:28s} len={len(d):3d} gz@{gz:2d} gz_len={len(d)-gz-len(rem):3d} out={len(out):3d} rem={len(rem):2d} l0={l0} nz={len(rem)-l0:2d} head={rem[l0:l0+4].hex(' ')} tail={rem[-2:].hex(' ')}")

print("\n=== 2. Check Partitions/<n> exact structure after stripping (64896, 353) ===")
with open(MANIFEST, newline="") as f:
    for r in csv.DictReader(f, delimiter="\t"):
        m, st = r["model"], r["stream"]
        if not st.startswith("Partitions/"):
            continue
        d = load(m, st)
        sd = strip_periodic(d) if len(d) > KEEP else d
        # Walk every 1f 8b 08 00 ... 0b member
        members = []
        pos = 0
        while True:
            i = sd.find(b"\x1f\x8b\x08", pos)
            if i == -1:
                break
            dec = zlib.decompressobj(16 + zlib.MAX_WBITS)
            out = dec.decompress(sd[i:])
            cons = len(sd[i:]) - len(dec.unused_data)
            assert dec.eof
            members.append((i, cons, len(out)))
            pos = i + cons
        gaps = sorted({members[j+1][0] - (members[j][0] + members[j][1]) for j in range(len(members) - 1)})
        first_off = members[0][0]
        last_end = members[-1][0] + members[-1][1]
        rem = len(sd) - last_end
        if len(members) > 5 or rem < 200 or first_off != 44 or len(gaps) != 1 or gaps != [32]:
            print(f"  {m:28s} {st:14s} raw={len(d):7d} sd={len(sd):7d} n={len(members):3d} first@{first_off} inter_gaps={gaps} tail_rem={rem}")

print("\n=== 3. Check ALL 201 streams: any non-deflate `1f 8b` outside valid members? ===")
# Check stripped streams with `1f 8b` where third byte != 0x08 (just count)
# Actually only check `Contents`, `Global/*`, `Formats/Latest`, `BasicFileInfo`, `PartAtom`, `ProjectInformation`, `RevitPreview4.0`, `TransmissionData`
with open(MANIFEST, newline="") as f:
    for r in csv.DictReader(f, delimiter="\t"):
        m, st = r["model"], r["stream"]
        if st.startswith("Partitions/"):
            continue
        d = load(m, st)
        sd = strip_periodic(d) if (len(d) > KEEP and (st == "Formats/Latest" or st.startswith("Global/"))) else d
        pos = 0
        hits = []
        while True:
            i = sd.find(b"\x1f\x8b", pos)
            if i == -1:
                break
            hits.append((i, sd[i:i+4].hex(" ")))
            pos = i + 1
        if st in ("BasicFileInfo", "PartAtom", "ProjectInformation", "RevitPreview4.0", "TransmissionData"):
            if hits:
                print(f"  UNEXPECTED 1f 8b in {m} {st}: {hits}")
        else:
            if len(hits) != 1:
                print(f"  MULTIPLE/ZERO 1f 8b in {m} {st}: {hits}")
print("  Done checking 1f 8b across all 178 non-Partitions streams.")

print("\n=== 4. Check Global/* 8-byte prefix values and Formats/Latest gzip header bytes ===")
prefixes = set()
gz_hdrs = set()
with open(MANIFEST, newline="") as f:
    for r in csv.DictReader(f, delimiter="\t"):
        m, st = r["model"], r["stream"]
        if st.startswith("Global/"):
            d = load(m, st)
            prefixes.add((st, d[:8].hex(" ")))
            gz_hdrs.add((st, d[8:18].hex(" ")))
        elif st == "Formats/Latest":
            d = load(m, st)
            gz_hdrs.add((st, d[:10].hex(" ")))
print("  Global/* 8-byte prefixes:", sorted(prefixes))
print("  Gzip 10-byte headers:", sorted(gz_hdrs))

print("\n=== 5. Check Partitions/<n> 220-byte gap content (why 220 instead of 32?) ===")
for m, st in [("Revit_IFC5_Einhoven", "Partitions/0"), ("RE1-Architecture", "Partitions/80")]:
    d = load(m, st)
    sd = strip_periodic(d)
    pos = 0
    prev_end = None
    shown = 0
    while shown < 2:
        i = sd.find(b"\x1f\x8b\x08", pos)
        if i == -1:
            break
        dec = zlib.decompressobj(16 + zlib.MAX_WBITS)
        dec.decompress(sd[i:])
        cons = len(sd[i:]) - len(dec.unused_data)
        if prev_end is not None and i - prev_end != 32:
            gap = sd[prev_end:i]
            print(f"  {m} {st}: gap {prev_end}..{i} (len={len(gap)}): {gap[:40].hex(' ')} ... {gap[-16:].hex(' ')}")
            shown += 1
        prev_end = i + cons
        pos = prev_end

print("\n=== 6. Check if BasicFileInfo, RevitPreview4.0, TransmissionData, PartAtom, ProjectInformation show any trailing checksum ===")
for m, st in [
    ("rac_basic_sample_family-2016", "BasicFileInfo"),
    ("RE1-Architecture", "BasicFileInfo"),
    ("rac_basic_sample_family-2016", "RevitPreview4.0"),
    ("RE1-Architecture", "RevitPreview4.0"),
]:
    d = load(m, st)
    print(f"  {m:28s} {st:16s} len={len(d):5d} tail[-24:]={d[-24:].hex(' ')}")
