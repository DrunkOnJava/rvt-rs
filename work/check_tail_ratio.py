#!/usr/bin/env python3
"""Plot tail, gz_in_last_chunk, lead0, and nz for ALL Global/* and Formats/Latest streams!"""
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

rows = []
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
        # payload in last chunk (if tail == 0, it's 0 after full chunks)
        tail = len(d) % STRIDE
        # Check last chunk bytes in `sd`!
        gz_tail = gz_end % KEEP
        rows.append((tail, gz_tail, l0, nz, len(d), len(rem), st, m, gz_end))

print(f"{'tail':>6s} {'gz_t':>6s} {'l0':>4s} {'nz':>4s} {'t-nz':>6s} {'(t-nz)/nz':>9s} {'t/184':>6s} {'rem':>4s}  {'stream':26s} {'model'}")
for row in sorted(rows, key=lambda x: x[0]):
    tail, gz_t, l0, nz, raw, rem, st, m, gz_end = row
    t_nz = tail - nz
    ratio = f"{t_nz/nz:.2f}" if nz else "-"
    print(f"{tail:6d} {gz_t:6d} {l0:4d} {nz:4d} {t_nz:6d} {ratio:>9s} {tail/184:6.2f} {rem:4d}  {st:26s} {m}")
