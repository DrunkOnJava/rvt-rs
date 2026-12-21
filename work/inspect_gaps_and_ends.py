#!/usr/bin/env python3
"""Inspect every gap across ALL streams (including Partitions) and inspect stream tails."""
import csv
import os
import struct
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

def strip_periodic(data, keep=KEEP, skip=SKIP):
    out = bytearray()
    i = 0
    n = len(data)
    while i < n:
        end = min(i + keep, n)
        out.extend(data[i:end])
        i = end + skip
    return bytes(out)

def main():
    # 1. Collect EVERY gap in EVERY stream of length > KEEP that contains gzip
    b0 = Counter()
    b1_lo = Counter()
    b_last = Counter()
    b_end_prev = Counter()
    short_gaps = []
    exact_boundaries = []
    odd_gaps = []
    total_gaps = 0

    with open(MANIFEST, newline="") as f:
        for r in csv.DictReader(f, delimiter="\t"):
            m, st = r["model"], r["stream"]
            if not (st == "Formats/Latest" or st.startswith("Global/") or st.startswith("Partitions/")):
                continue
            d = load(m, st)
            if len(d) <= KEEP:
                continue
            tail = len(d) % STRIDE
            units = len(d) // STRIDE
            if tail <= SKIP or tail >= KEEP - 500:
                exact_boundaries.append((st, m, len(d), units, tail))
            for k in range(units + 1):
                off = k * STRIDE + KEEP
                if off >= len(d):
                    break
                g = d[off:min(off + SKIP, len(d))]
                total_gaps += 1
                if len(g) < SKIP:
                    short_gaps.append((st, m, k, off, len(g), g[:16].hex(" "), g[-16:].hex(" ")))
                b0[g[0]] += 1
                if len(g) > 1:
                    b1_lo[g[1] & 0x0f] += 1
                if len(g) == SKIP:
                    b_last[g[-1]] += 1
                if g[0] != 0 or (len(g) > 1 and (g[1] & 0x0f) != 0) or (len(g) == SKIP and g[-1] not in (0, 1)):
                    odd_gaps.append((st, m, k, off, len(g), len(d), g[:12].hex(" "), g[-8:].hex(" ")))

    print(f"Total gaps across Formats/Latest, Global/*, Partitions/*: {total_gaps}")
    print(f"  gap byte[0]:         {sorted((hex(k), v) for k, v in b0.items())}")
    print(f"  gap byte[1] & 0x0f:  {sorted((hex(k), v) for k, v in b1_lo.items())}")
    print(f"  gap byte[352]:       {sorted((hex(k), v) for k, v in b_last.items())}")
    print(f"  short gaps: {len(short_gaps)}")
    for sg in short_gaps:
        print("   ", sg)
    print(f"  exact/near boundaries (tail <= 353 or tail >= 64396): {len(exact_boundaries)}")
    for eb in exact_boundaries:
        print("   ", eb)
    print(f"  odd gaps (byte[0]!=0 or byte[1]&0xf!=0 or byte[352] not in (0,1)): {len(odd_gaps)}")
    for og in odd_gaps[:30]:
        print("   ", og)

    # 2. Look closely at `Partitions/<n>` tails AND `Global/*` and `Formats/Latest` tails (after last gzip member)!
    print("\n=== Trailing bytes after last valid gzip member in Formats/Latest and Global/* (short AND long) ===")
    with open(MANIFEST, newline="") as f:
        for r in csv.DictReader(f, delimiter="\t"):
            m, st = r["model"], r["stream"]
            if st == "Formats/Latest" or st.startswith("Global/"):
                d = load(m, st)
                sd = strip_periodic(d) if len(d) > KEEP else d
                start = 0 if st == "Formats/Latest" else 8
                dec = zlib.decompressobj(16 + zlib.MAX_WBITS)
                out = dec.decompress(sd[start:])
                out += dec.flush()
                assert dec.eof, (m, st)
                end = start + (len(sd[start:]) - len(dec.unused_data))
                rem = sd[end:]
                if st == "Formats/Latest" or (st == "Global/Latest" and len(d) > 35000) or (st == "Global/ElemTable" and len(d) > 60000) or (st == "Global/ContentDocuments" and len(d) > 30000) or (st == "Global/History" and len(d) > 10000):
                    # Count leading zero bytes in rem
                    lz = 0
                    while lz < len(rem) and rem[lz] == 0:
                        lz += 1
                    print(f"  {st:26s} {m:28s} raw={len(d):7d} sd={len(sd):7d} gz_end={end:7d} rem={len(rem):4d} lead0={lz:3d} rem_tail={rem[lz:lz+16].hex(' ')}  end_bytes={rem[-8:].hex(' ')}")

    # 3. Also check `rac_basic_sample_family-2016` and `2017` `Formats/Latest` rem byte-by-byte,
    #    AND `rem` in SHORT streams like `Global/History` and `Global/DocumentIncrementTable`!
    print("\n=== Comparing trailing zeros + nonzero blob across Formats/Latest 2016, 2017, 2018 ===")
    for m in ["rac_basic_sample_family-2016", "rac_basic_sample_family-2017", "rac_basic_sample_family-2018", "rac_basic_sample_family-2019", "racbasicsamplefamily-2026"]:
        d = load(m, "Formats/Latest")
        sd = strip_periodic(d)
        dec = zlib.decompressobj(16 + zlib.MAX_WBITS)
        dec.decompress(sd)
        end = len(sd) - len(dec.unused_data)
        rem = sd[end:]
        lz = 0
        while lz < len(rem) and rem[lz] == 0:
            lz += 1
        print(f"  {m}: raw={len(d)} mod_stride={len(d)%STRIDE} rem={len(rem)} lead0={lz} nonzero={len(rem)-lz}")
        if m in ("rac_basic_sample_family-2016", "rac_basic_sample_family-2017", "rac_basic_sample_family-2018"):
            print(f"    last 32 raw: {d[-32:].hex(' ')}")
            print(f"    rem[{lz}:] len={len(rem)-lz} first32={rem[lz:lz+32].hex(' ')}")
            print(f"    rem[lz:] end32={rem[-32:].hex(' ')}")

    # 4. Also check `Partitions/58`..`69`, `20`, `21`, `80`, `0`, `5` - is there a gap in `Partitions` near the end?
    print("\n=== Partitions/<n> end-of-stream check (raw len mod STRIDE and stripped last member) ===")
    with open(MANIFEST, newline="") as f:
        for r in csv.DictReader(f, delimiter="\t"):
            m, st = r["model"], r["stream"]
            if not st.startswith("Partitions/"):
                continue
            d = load(m, st)
            sd = strip_periodic(d) if len(d) > KEEP else d
            # Walk frames from offset 44: wait, let's check header framing of Partitions/<n>!
            pos = 44
            # Check what's between members: earlier we saw member 0 at 44 (len 7790), member 1 at 7866 (diff 32!)
            pos_list = []
            # Walk using the 32-byte gap? Wait, check first 44 bytes and the 32 bytes after member 0
            print(f"  {m:28s} {st:14s} raw={len(d):7d} units={len(d)//STRIDE:2d} tail={len(d)%STRIDE:5d} sd={len(sd):7d}")
            if len(d) == 5751736 or len(d) == 5962991 or len(d) == 5810070 or len(d) == 100304 or len(d) == 464357:
                print(f"    raw[-48:] = {d[-48:].hex(' ')}")

if __name__ == "__main__":
    main()
