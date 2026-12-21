#!/usr/bin/env python3
"""Analyze the exact byte structure of the 353-byte gaps and the trailing bytes after gzip."""
import csv
import os
import zlib
from collections import Counter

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

# Collect all 335 gaps
gaps = []
with open(MANIFEST, newline="") as f:
    for r in csv.DictReader(f, delimiter="\t"):
        m, st = r["model"], r["stream"]
        if not (st == "Formats/Latest" or st.startswith("Global/") or st.startswith("Partitions/")):
            continue
        d = load(m, st)
        for k in range(len(d) // STRIDE + 1):
            off = k * STRIDE + KEEP
            if off >= len(d):
                break
            gaps.append((st, m, k, off, d[off:min(off+SKIP, len(d))], len(d)))

print(f"=== Byte-position statistics across all {len(gaps)} gaps (length 353) ===")
for pos in list(range(8)) + list(range(345, 353)):
    vals = [g[4][pos] for g in gaps if len(g[4]) > pos]
    c = Counter(vals)
    top = c.most_common(6)
    print(f"  pos {pos:3d}: unique={len(c):3d} min=0x{min(vals):02x} max=0x{max(vals):02x} top={[(hex(k), v) for k, v in top]}")

# Check if ANY other byte position (8..344) is non-uniform!
print("\n=== Checking interior positions 2..351 for non-uniformity (unique < 150 or max_count > 10) ===")
for pos in range(2, 352):
    vals = [g[4][pos] for g in gaps]
    c = Counter(vals)
    if len(c) < 150 or c.most_common(1)[0][1] > 10:
        print(f"  pos {pos:3d}: unique={len(c):3d} top={[(hex(k), v) for k, v in c.most_common(5)]}")

# Check bytes IMMEDIATELY BEFORE and AFTER the gap!
print("\n=== Byte-position stats just BEFORE gap (offset -4..-1) and just AFTER gap (offset 353..356) ===")
with open(MANIFEST, newline="") as f:
    before = {i: Counter() for i in range(-4, 0)}
    after = {i: Counter() for i in range(353, 357)}
    for r in csv.DictReader(f, delimiter="\t"):
        m, st = r["model"], r["stream"]
        if not (st == "Formats/Latest" or st.startswith("Global/") or st.startswith("Partitions/")):
            continue
        d = load(m, st)
        for k in range(len(d) // STRIDE + 1):
            off = k * STRIDE + KEEP
            if off >= len(d):
                break
            for i in range(-4, 0):
                before[i][d[off + i]] += 1
            for i in range(353, 357):
                if off + i < len(d):
                    after[i][d[off + i]] += 1
for i in range(-4, 0):
    c = before[i]
    print(f"  before {i:2d}: unique={len(c):3d} top={[(hex(k), v) for k, v in c.most_common(5)]}")
for i in range(353, 357):
    c = after[i]
    print(f"  after +{i-353}: unique={len(c):3d} top={[(hex(k), v) for k, v in c.most_common(5)]}")

# Check if gap[0..2] == 0x18 0xde in rac_basic_sample_family-2017 relates to gap[352] or to previous bytes or to SHA/zeros!
print("\n=== Detailed look at rac_basic_sample_family-2017 Formats/Latest gap 1 (at EOF) ===")
d17 = load("rac_basic_sample_family-2017", "Formats/Latest")
print(f"  d17[130135:130165] = {d17[130135:130165].hex(' ')}")
print(f"  gap1 (353 bytes) zeros={d17[130145:].count(0)} unique={len(set(d17[130145:]))}")
# Check if gap 0 of d17 starts with 00 x0 and ends with 00/01
g0 = d17[64896:64896+353]
print(f"  gap0 head={g0[:12].hex(' ')} tail={g0[-8:].hex(' ')}")

# Check ALSO: if we take the 2017 gap 1, what about the 334 other gaps?
# Check if byte[1] is ALWAYS a multiple of 0x10 (16) and ALSO check bit distribution of byte[1]..byte[352]!
b1_vals = Counter(g[4][1] for g in gaps)
print(f"\n  gap byte[1] full values: {sorted((hex(k), v) for k, v in b1_vals.items())}")

# Check bit counts / parity / byte[351] low nibble!
b351_lo = Counter(g[4][351] & 0x0f for g in gaps)
b351_hi = Counter(g[4][351] >> 4 for g in gaps)
print(f"  gap byte[351] low nib: {sorted((hex(k), v) for k, v in b351_lo.items())}")
print(f"  gap byte[351] hi nib:  {sorted((hex(k), v) for k, v in b351_hi.items())}")

# Check XOR of gap[1]>>4 with anything? Wait: notice gap[1] values!
# Wait: check `0x50`, `0x70`, `0xa0` — were they missing just by chance or never occur?
print("  Check gap[0] == 0x00 and gap[1] == 0x_0: byte[1]>>4 missing:",
      [hex(x) for x in range(16) if (x << 4) not in b1_vals])

# Check if gap bytes depend on `k` or `stream` or are random-looking (entropy)!
import math
def entropy(bs):
    c = Counter(bs)
    n = len(bs)
    return -sum((v/n) * math.log2(v/n) for v in c.values())

all_interior = b"".join(g[4][2:352] for g in gaps)
print(f"\n  Entropy of gap[2:352] across all 335 gaps ({len(all_interior)} bytes): {entropy(all_interior):.5f} bits/byte")
print(f"  Mean byte value of gap[2:352]: {sum(all_interior)/len(all_interior):.3f}")
# Check if gap is identical between rst2023 and Revit_IFC5_Einhoven (same Formats/Latest)!
g_rst = load("rst2023", "Formats/Latest")[64896:64896+353]
g_ein = load("Revit_IFC5_Einhoven", "Formats/Latest")[64896:64896+353]
print(f"  rst2023 == Einhoven Formats/Latest gap0? {g_rst == g_ein}")
# Check if gap[2:352] is ALL unique across 335 gaps
g_set = len({g[4][2:352] for g in gaps})
print(f"  Unique gap[2:352] out of {len(gaps)}: {g_set} (note rst2023 & Einhoven share identical Formats/Latest, 2 gaps)")

# Check `rem` after last gzip member in SHORT Global/* streams too!
print("\n=== Trailing bytes after gzip member in Global/* (short streams sample) ===")
with open(MANIFEST, newline="") as f:
    for r in csv.DictReader(f, delimiter="\t"):
        m, st = r["model"], r["stream"]
        if st in ("Global/PartitionTable", "Global/DocumentIncrementTable", "Global/History", "Global/ContentDocuments"):
            d = load(m, st)
            if len(d) > 20000:
                continue
            dec = zlib.decompressobj(16 + zlib.MAX_WBITS)
            dec.decompress(d[8:])
            end = 8 + len(d[8:]) - len(dec.unused_data)
            rem = d[end:]
            if m in ("rac_basic_sample_family-2016", "racbasicsamplefamily-2026", "rstbasic2024", "Revit_IFC5_Einhoven"):
                lz = 0
                while lz < len(rem) and rem[lz] == 0:
                    lz += 1
                print(f"  {st:30s} {m:28s} len={len(d):6d} rem={len(rem):4d} lead0={lz:3d} tail_hex={rem[lz:lz+20].hex(' ')} last={hex(rem[-1]) if rem else '-'}")

# Check `d` vs `rem` in Global/ContentDocuments (len=82)!
# Wait: earlier `2016..2023` had `rem = 37`, `2024..2026` had `rem = 38`, ALL starting with `00 00 00`!
print("\n=== Wait: check bit pattern of `gap[0..2]` and `gap[352]`! Could the gap be a bit-stream?! ===")
# Wait: check bit 0..7 of byte 1, byte 2, byte 3, byte 350, byte 351, byte 352!
for pos in [0, 1, 2, 3, 350, 351, 352]:
    bits = [sum((g[4][pos] >> b) & 1 for g in gaps) / len(gaps) for b in range(8)]
    print(f"  pos {pos:3d} P(bit_i=1): {[round(x, 3) for x in bits]}")

# Wait: check `d[off-3:off]` for `Formats/Latest 2017`! And check `gap` in ALL streams where previous byte is 0x00!
zero_prev = [g for g in gaps if load(g[1], g[0])[g[3]-1] == 0]
print(f"\n  Gaps where byte immediately before gap (at off-1) is 0x00: {len(zero_prev)}")
for g in zero_prev:
    d = load(g[1], g[0])
    print(f"    {g[0]:24s} {g[1]:28s} k={g[2]} off={g[3]} prev8={d[g[3]-8:g[3]].hex(' ')} gap[:8]={g[4][:8].hex(' ')} gap[-4:]={g[4][-4:].hex(' ')}")
