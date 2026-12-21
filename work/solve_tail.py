#!/usr/bin/env python3
"""Solve the exact arithmetic behind tail, p, nz across all Global/* and Formats/Latest streams."""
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
        dec.decompress(sd[start:])
        gz_end = start + (len(sd[start:]) - len(dec.unused_data))
        rem = sd[gz_end:]
        l0 = 0
        while l0 < len(rem) and rem[l0] == 0:
            l0 += 1
        nz = len(rem) - l0
        tail = len(d) % STRIDE
        if tail > 0:
            pts.append((tail - nz, nz, l0, tail, st, m))
        else:
            pts.append((KEEP, SKIP, l0, STRIDE, st, m))

big = sorted(set((p, nz, tail) for p, nz, l0, tail, st, m in pts if p > 15000))
print(f"{'p':>6s} {'nz':>4s} {'tail':>6s} {'k=ceil(p/509)':>13s} {'p-509*k':>8s} {'tail-512*k':>10s} {'nz-3*k':>7s} {'k*512-256-t':>11s}")
for p, nz, tail in big:
    k = (p + 508) // 509
    print(f"{p:6d} {nz:4d} {tail:6d} {k:13d} {p-509*k:8d} {tail-512*k:10d} {nz-3*k:7d} {k*512-256-tail:11d}")

print("\n=== Check `4096` / `22` / `509` / `256`! WAIT: (p - 256) / 509!! ===")
print(f"{'p':>6s} {'nz':>4s} {'tail':>6s} {'m=(p+256)//509':>14s} {'p - 509*m':>9s} {'tail-512*m':>10s} {'p%509':>6s}")
for p, nz, tail in big:
    m = (p + 256) // 509
    print(f"{p:6d} {nz:4d} {tail:6d} {m:14d} {p-509*m:9d} {tail-512*m:10d} {p%509:6d}")

# Check Partitions too!
print("\n=== Check Partitions/<n> tail % 512 and (tail - 256) ===")
with open(MANIFEST, newline="") as f:
    for r in csv.DictReader(f, delimiter="\t"):
        m, st = r["model"], r["stream"]
        if not st.startswith("Partitions/"):
            continue
        d = load(m, st)
        tail = len(d) % STRIDE
        k = (tail + 256) // 512
        if tail > 15000:
            print(f"  {m:28s} {st:14s} tail={tail:5d} k={k:3d} tail-512*k={tail-512*k:+5d} tail%512={tail%512:3d}")

# OH WAIT A SECOND!
# Look at `p` = 64896 vs 64387 vs 62351 vs 61842...
# Compute exact diffs between consecutive `big` rows:
print("\n=== Check `nz` for `tail - 512*k` — WAIT: `m*509` + `256` vs `m*512` + `256`! ===")
# Check `65249 = 128 * 512 - 287 = 128 * 510 - 31` -> wait: `p` had diff 509 and `nz` had diff 3, wait sometimes `nz` had diff 2!
# Wait: `509` * 2 + `2`? NO! Look at `tail` = `64737`, `65249`:
#   diff_p = 509, diff_nz = 3, diff_tail = 512!
#   62351 -> 61842: diff_p = 509, diff_nz = 3, diff_tail = 512!
#   43009 -> 42500: diff_p = 509, diff_nz = 2, diff_tail = 511!
#   26721 -> 26212: diff_p = 509, diff_nz = 2, diff_tail = 511!
#   26212 -> 25703: diff_p = 509, diff_nz = 3, diff_tail = 512!
#   38937 -> 38429: diff_p = 508, diff_nz = 3, diff_tail = 511!
#   30793 -> 29775: diff_p = 1018 = 2*509, diff_nz = 5, diff_tail = 1023!
# WAIT A SECOND!
# `diff_p` IS ALWAYS `509`! Wait: `30794 - 30793 = 1`, `30794` -> `nz = 167`, `30793` -> `nz = 168`, `tail = 30961`!
# WAIT! `64896` = `128 * 507`! `509 * 127 + 253` = `64896`!
# CHECK `p = 509 * n + 253` FOR ALL `big`!
print("\n=== WAIT: Check (p - 253) / 509 and (p - 253) % 509!! ===")
for p, nz, tail in big:
    q, rem = divmod(p - 253, 509)
    print(f"  p={p:5d} nz={nz:3d} tail={tail:5d}  (p-253) = {q:3d}*509 + {rem:+4d}   nz_pred? (22*q)/8={22*q/8:.3f}")
