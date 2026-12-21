#!/usr/bin/env python3
"""Inspect ALL 353-byte gaps, ALL Partitions/<n> gzip members, and ALL stream endings."""
import csv
import os
import struct
import zlib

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

def check_all_gz_in_stream(data, label):
    """Find every 1f 8b 08 in data and try inflating it."""
    pos = 0
    hits = []
    while True:
        i = data.find(b"\x1f\x8b\x08", pos)
        if i == -1:
            break
        # quick check: is flg reasonable (<= 0x1f)?
        if i + 10 <= len(data) and data[i+3] <= 0x1f and data[i+8] in (0, 2, 4):
            d = zlib.decompressobj(16 + zlib.MAX_WBITS)
            try:
                out = d.decompress(data[i:])
                out += d.flush()
                cons = len(data[i:]) - len(d.unused_data)
                if d.eof:
                    hits.append(("OK", i, cons, len(out), data[i+3], data[i+9]))
                else:
                    hits.append(("TRUNC", i, cons, len(out), data[i+3], data[i+9]))
            except zlib.error as e:
                hits.append(("ERR", i, str(e), 0, data[i+3], data[i+9]))
        pos = i + 1
    return hits

print("=== 1. Check ALL 201 streams for valid gzip members (raw vs stripped with 64896/353) ===")
with open(MANIFEST, newline="") as f:
    for r in csv.DictReader(f, delimiter="\t"):
        m, st = r["model"], r["stream"]
        d = load(m, st)
        raw_hits = check_all_gz_in_stream(d, f"{m}/{st}")
        str_d = strip_periodic(d) if len(d) > KEEP else d
        str_hits = check_all_gz_in_stream(str_d, f"{m}/{st}") if len(d) > KEEP else raw_hits

        raw_ok = sum(1 for h in raw_hits if h[0] == "OK")
        raw_bad = sum(1 for h in raw_hits if h[0] != "OK")
        str_ok = sum(1 for h in str_hits if h[0] == "OK")
        str_bad = sum(1 for h in str_hits if h[0] != "OK")

        # Filter out random false-positive 1f 8b 08 hits inside deflate data by checking flg==0 and os==0x0b
        raw_real = [h for h in raw_hits if h[4] == 0 and h[5] == 0x0b]
        str_real = [h for h in str_hits if h[4] == 0 and h[5] == 0x0b]
        if len(d) > KEEP or raw_bad or len(raw_real) != 1:
            r_ok = sum(1 for h in raw_real if h[0] == "OK")
            r_err = sum(1 for h in raw_real if h[0] != "OK")
            s_ok = sum(1 for h in str_real if h[0] == "OK")
            s_err = sum(1 for h in str_real if h[0] != "OK")
            if r_err > 0 or s_err > 0 or len(raw_real) != 1 or len(str_real) != 1:
                print(f"  {st:28s} {m:28s} len={len(d):7d} raw(1f8b08,flg0,os0b): ok={r_ok:4d} bad={r_err:4d} | strip: ok={s_ok:4d} bad={s_err:4d}")

print("\n=== 2. Inspect Partitions/<n> framing around member 0 and member 1 ===")
for m, st in [
    ("Revit_IFC5_Einhoven", "Partitions/0"),
    ("Revit_IFC5_Einhoven", "Partitions/5"),
    ("rst2023", "Partitions/20"),
    ("RE1-Architecture", "Partitions/80"),
    ("rstbasic2024", "Partitions/21"),
]:
    d = load(m, st)
    raw_real = [h for h in check_all_gz_in_stream(d, "") if h[4] == 0 and h[5] == 0x0b]
    str_real = [h for h in check_all_gz_in_stream(strip_periodic(d), "") if h[4] == 0 and h[5] == 0x0b]
    print(f"  {m:24s} {st:14s} len={len(d):7d} raw_ok={sum(h[0]=='OK' for h in raw_real)} raw_bad={sum(h[0]!='OK' for h in raw_real)} str_ok={sum(h[0]=='OK' for h in str_real)} str_bad={sum(h[0]!='OK' for h in str_real)}")
    if len(raw_real) > 1:
        print(f"    first 5 raw_real: {raw_real[:5]}")
        # Also print where raw_bad are
        bads = [h for h in raw_real if h[0] != "OK"]
        if bads:
            print(f"    first 5 raw_bad:  {bads[:5]}")
    # Print any raw_real that crosses a 64896 boundary!
    cross = [h for h in raw_real if (h[1] // STRIDE) != ((h[1] + (h[2] if isinstance(h[2], int) else 0)) // STRIDE)]
    print(f"    raw_real crossing STRIDE boundary: {len(cross)} (sample: {cross[:3]})")
    # Also check members whose offset in raw data is near KEEP (64896)
    near = [h for h in raw_real if abs((h[1] % STRIDE) - KEEP) < 500 or (h[1] % STRIDE) < 500]
    if near:
        print(f"    raw_real starting near gap: {near[:5]}")

print("\n=== 3. Inspect EVERY 353-byte gap across ALL failing streams ===")
gaps = []
with open(MANIFEST, newline="") as f:
    for r in csv.DictReader(f, delimiter="\t"):
        m, st = r["model"], r["stream"]
        if not (st == "Formats/Latest" or st.startswith("Global/")):
            continue
        d = load(m, st)
        if len(d) <= KEEP:
            continue
        for k in range(len(d) // STRIDE + 1):
            off = k * STRIDE + KEEP
            if off >= len(d):
                break
            g = d[off:min(off + SKIP, len(d))]
            gaps.append((st, m, k, off, len(g), g))

print(f"Total gaps found: {len(gaps)}")
b0 = set(g[5][0] for g in gaps)
b1_lo = set(g[5][1] & 0x0f for g in gaps if len(g[5]) > 1)
b1_hi = set(g[5][1] >> 4 for g in gaps if len(g[5]) > 1)
blast = set(g[5][-1] for g in gaps if len(g[5]) == SKIP)
print(f"  byte[0] values: {sorted(hex(x) for x in b0)}")
print(f"  byte[1] low nibbles: {sorted(hex(x) for x in b1_lo)}")
print(f"  byte[1] high nibbles: {sorted(hex(x) for x in b1_hi)}")
print(f"  byte[352] values: {sorted(hex(x) for x in blast)}")
# Check if any stream has a short gap or ends cleanly on KEEP or STRIDE
for st, m, k, off, glen, g in gaps:
    if glen != SKIP:
        print(f"  SHORT GAP: {st} {m} k={k} off={off} glen={glen}")
# Check rac_basic_sample_family-2017 Formats/Latest (tail=0)!
d17 = load("rac_basic_sample_family-2017", "Formats/Latest")
print(f"\n  rac_basic_sample_family-2017 Formats/Latest: len={len(d17)} = 2 * {STRIDE} = {2*STRIDE}")
print(f"  last gap [130145..130498]: len={len(d17[130145:])}")
print(f"    head: {d17[130145:130177].hex(' ')}")
print(f"    tail: {d17[130466:130498].hex(' ')}")
print(f"    last 64 bytes of stripped[129341..129792] (after_gz=451): {strip_periodic(d17)[129341:129405].hex(' ')}")
print(f"    last 32 bytes of stripped: {strip_periodic(d17)[-32:].hex(' ')}")

# Check what follows the first gzip member in ALL Global/* and Formats/Latest streams!
print("\n=== 4. Inspect bytes immediately after first gzip member in stripped streams ===")
for st, m, k, off, glen, g in gaps:
    if k == 0:
        d = load(m, st)
        start = 0 if st == "Formats/Latest" else 8
        sd = strip_periodic(d)
        dec = zlib.decompressobj(16 + zlib.MAX_WBITS)
        out = dec.decompress(sd[start:])
        out += dec.flush()
        end = start + (len(sd[start:]) - len(dec.unused_data))
        rem = sd[end:]
        print(f"  {st:26s} {m:28s} rem_len={len(rem):4d} rem[:24]={rem[:24].hex(' ')}  zeros={rem.count(0)}")
