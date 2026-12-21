#!/usr/bin/env python3
"""Test the exact relationship between payload length and trailing nonzero blob nz,
and inspect Partitions/<n> ends as well."""
import csv
import os
import zlib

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

# Collect (payload_in_last_chunk, nz, l0, raw_tail, st, m) for all Global/* and Formats/Latest
pts = []
with open(MANIFEST, newline="") as f:
    for r in csv.DictReader(f, delimiter="\t"):
        m, st = r["model"], r["stream"]
        if not (st == "Formats/Latest" or st.startswith("Global/")):
            continue
        d = load(m, st)
        sd = strip_periodic(d) if len(d) > KEEP else d
        start = 0 if st == "Formats/Latest" else 8
        dec = zlib.decompressobj(16 + zlib.MAX_WBITS)
        out = dec.decompress(sd[start:])
        out += dec.flush()
        gz_end = start + (len(sd[start:]) - len(dec.unused_data))
        rem = sd[gz_end:]
        l0 = 0
        while l0 < len(rem) and rem[l0] == 0:
            l0 += 1
        nz = len(rem) - l0
        tail = len(d) % STRIDE
        if tail > 0:
            pts.append((tail - nz, nz, l0, tail, st, m, rem[l0:]))
        else:
            # 2017 Formats/Latest
            pts.append((KEEP, SKIP, l0, STRIDE, st, m, d[-SKIP:]))

# Check Partitions/<n> ends for a run of zeros before a trailing nz blob!
print("=== Checking Partitions/<n> tails for runs of zeros ===")
with open(MANIFEST, newline="") as f:
    for r in csv.DictReader(f, delimiter="\t"):
        m, st = r["model"], r["stream"]
        if not st.startswith("Partitions/"):
            continue
        d = load(m, st)
        tail = len(d) % STRIDE
        # Look for longest run of zeros in last 1000 bytes
        end_chunk = d[-min(1200, len(d)):]
        best = (0, -1)
        cur = 0
        for i, b in enumerate(end_chunk):
            if b == 0:
                cur += 1
                if cur > best[0]:
                    best = (cur, i - cur + 1)
            else:
                cur = 0
        nz = len(end_chunk) - (best[1] + best[0]) if best[0] > 0 else -1
        # Wait: in Partitions, we should inspect after last gzip member!
        # Quick check:
        if best[0] >= 5 or tail in (0,) or len(d) > 100000:
            print(f"  {m:28s} {st:14s} raw={len(d):7d} tail={tail:5d} max_zero_run={best[0]:3d} after_run_bytes={nz:4d}")

# Fit `nz` as a function of `p = tail - nz` (or `raw_tail`) for ALL pts with p > 15000!
big = [(p, nz, l0, tail, st, m, blob) for p, nz, l0, tail, st, m, blob in pts if p > 15000]
print(f"\n=== Big last chunks (p > 15000): {len(big)} samples ===")
for p, nz, l0, tail, st, m, blob in sorted(big):
    print(f"  p={p:5d} nz={nz:3d} p/nz={p/nz:7.3f} tail/nz={tail/nz:7.3f} l0={l0:3d} b0=0x{blob[0]:02x} b1=0x{blob[1]:02x} blast=0x{blob[-1]:02x} {st:24s} {m}")

# Check if `nz` is bounded below by something for p < 17000, AND check (p, nz) for p / nz!
# Wait: also check ALL divisors D around 180..190 for `round`/`floor`/`ceil` of p / D!
print("\n=== Testing formulas nz = ceil(p / D) + C, or ceil(p / D) for p > 17000 ===")
for p, nz, l0, tail, st, m, _ in sorted(big):
    print(f"  p={p:5d} nz={nz:3d}  p - 184*nz = {p - 184*nz:+5d}  tail - 185*nz = {tail - 185*nz:+5d}")

# OH! Check `p` vs `nz`: also check `gz_t` vs `nz`? No, wait, `l0` is up to 503, and look at `p - 184*nz`!
# Wait: check `nz` for `p` in [0..18000] too!
print("\n=== Testing `blob` bytes of `nz` (when p > 17000) ===")
small = [(p, nz, l0, tail, st, m, blob) for p, nz, l0, tail, st, m, blob in pts if p <= 17000]
# Group by nz!
from collections import defaultdict
by_nz = defaultdict(list)
for x in small:
    by_nz[x[1]].append(x[0])
for nz in sorted(by_nz):
    ps = by_nz[nz]
    print(f"  nz={nz:3d}: p in [{min(ps):5d}..{max(ps):5d}] (count={len(ps)})")

# WAIT A SECOND! Look at the gap between `l0` zeros and `blob` in `big`:
# Notice `blob[0]` in ALL `big` entries AND `blob[-1]`!
print("\n=== Checking `p` vs `blob[0]` and `blob[-1]` in big entries ===")
for p, nz, l0, tail, st, m, blob in sorted(big):
    print(f"  p={p:5d} nz={nz:3d} l0={l0:3d} first_4={blob[:4].hex(' ')} last_4={blob[-4:].hex(' ')} p%8={p%8} nz%8={nz%8}")

# WAIT: Look at `p = 64896` (rac_basic_sample_family-2017):
#   l0=451, gz_end=129341, 129341 + 451 = 129792 = 2 * 64896.
#   blob = d17[130145:130498] (len=353), first_4 = 18 de 3c 70, last_4 = 10 29 f0 01.
# WAIT: Why did `big` have `b0 = 0x18` (2017), `0xb8` (Einhoven), `0xd0` (2016), `0x70` (rst2023)...
#   HOLD EVERYTHING! CHECK `b0 & 0x07` OR `b0 & 0x0f` FOR `big`!!
print("\n=== Check `b0` bits and `blast` bits in big ===")
for p, nz, l0, tail, st, m, blob in sorted(big):
    print(f"  p={p:5d} nz={nz:3d} b0={blob[0]:08b} b1={blob[1]:08b} blast={blob[-1]:08b}")
