#!/usr/bin/env python3
"""Inspect the 353 skipped bytes at 64896 and test periodic layouts across all failing streams."""
import csv
import os
import struct
import zlib

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
S = os.path.join(ROOT, "streams")
MANIFEST = os.path.join(ROOT, "MANIFEST.tsv")

def load(m, st):
    return open(os.path.join(S, m, st), "rb").read()

# 1. Inspect the 353 bytes at offset 64896 in multiple streams
print("=== First 64 and last 32 of the 353 bytes at offset 64896 ===")
samples = [
    ("racbasicsamplefamily-2026", "Global/Latest"),
    ("rstbasic2024", "Global/ElemTable"),
    ("rst2023", "Formats/Latest"),
    ("racbasicsamplefamily-2023", "Formats/Latest"),
    ("rstbasic2024", "Formats/Latest"),
    ("RE1-Architecture", "Formats/Latest"),
    ("RE1-Architecture", "Global/ContentDocuments"),
    ("rst2023", "Global/ContentDocuments"),
]
for m, st in samples:
    d = load(m, st)
    chunk = d[64896:64896+353]
    print(f"\n{m} {st} (len={len(d)}):")
    print(f"  [0..32]   : {chunk[:32].hex(' ')}")
    print(f"  [32..64]  : {chunk[32:64].hex(' ')}")
    print(f"  [-32:]    : {chunk[-32:].hex(' ')}")
    # Check if this 353-byte slice appears elsewhere in d!
    other = d.find(chunk[:32], 0, 64896)
    other_after = d.find(chunk[:32], 64896+353)
    print(f"  chunk[:32] before 64896: {other}, after: {other_after}")

# 2. Test BOTH periodic models on all 23 failing streams:
# Model A: keep K, skip S, repeat (stride = K + S)
#   Wait: test (K=64896, S=353)
# Model B: skip S starting at K, wait — maybe second gap is at K + S + K, or at 2*K, or at something else!
# Model C: what if there is a trailing chunk at the end? Check `end` relative to K and S!
def strip_periodic(data, keep, skip):
    out = bytearray()
    i = 0
    n = len(data)
    while i < n:
        end = min(i + keep, n)
        out.extend(data[i:end])
        i = end + skip
    return bytes(out)

def test_gz(data, start):
    if data[start:start+3] != b"\x1f\x8b\x08":
        return False, "no_hdr", 0, 0
    d = zlib.decompressobj(16 + zlib.MAX_WBITS)
    try:
        out = d.decompress(data[start:])
        out += d.flush()
        consumed = len(data[start:]) - len(d.unused_data)
        return d.eof, "ok" if d.eof else "trunc", consumed, len(out)
    except zlib.error as e:
        return False, str(e), 0, 0

print("\n=== Testing (keep=64896, skip=353) on ALL Global/* and Formats/Latest failing streams ===")
failing = []
with open(MANIFEST, newline="") as f:
    for r in csv.DictReader(f, delimiter="\t"):
        st = r["stream"]
        if not (st == "Formats/Latest" or st.startswith("Global/")):
            continue
        d = load(r["model"], st)
        start = 0 if st == "Formats/Latest" else 8
        ok_raw, msg_raw, cons_raw, out_raw = test_gz(d, start)
        if not ok_raw:
            stripped = strip_periodic(d, 64896, 353)
            ok, msg, cons, out_len = test_gz(stripped, start)
            print(f"  {st:26s} {r['model']:28s} raw_len={len(d):7d} str_len={len(stripped):7d} ok={ok} msg={msg} end={start+cons}/{len(stripped)} rem={len(stripped)-start-cons} out={out_len}")
            failing.append((r["model"], st, d, start))

# Also check if keep=64896, skip=353 with raw_len > 2*64896+353 works!
print("\n=== Checking the EXACT positions of ALL gaps in RE1-Architecture Global/ContentDocuments (453672) ===")
# Wait: earlier RE1-Architecture Global/ContentDocuments had length 453672, which is ~7 chunks of 64896!
# If (keep=64896, skip=353) works on it, let's also check if gap 0, gap 1, ... ALL are (keep=64896, skip=353)!
for m, st in [
    ("RE1-Architecture", "Global/ContentDocuments"),
    ("rstbasic2024", "Global/ContentDocuments"),
    ("rst2023", "Global/ContentDocuments"),
    ("RE1-Architecture", "Formats/Latest"),
    ("rst2023", "Formats/Latest"),
    ("rac_basic_sample_family-2016", "Formats/Latest"),
]:
    d = load(m, st)
    start = 0 if st == "Formats/Latest" else 8
    str_d = strip_periodic(d, 64896, 353)
    ok, msg, cons, out_len = test_gz(str_d, start)
    print(f"  {m:28s} {st:26s} len={len(d):7d} chunks={(len(d)+352)//(64896+353)} rem_mod_stride={len(d)%(64896+353):5d} ok={ok} msg={msg} rem_after_gz={len(str_d)-start-cons}")

print("\n=== Testing if the 353 bytes are IDENTICAL or follow a rule relative to adjacent chunks ===")
# Check bytes just after the 353 bytes vs inside, and check `d` at k*(64896+353) + 64896 for k = 0..6 in RE1-Architecture Global/ContentDocuments
d = load("RE1-Architecture", "Global/ContentDocuments")
for k in range(8):
    off = k * (64896 + 353) + 64896
    if off >= len(d):
        break
    sl = d[off:off+min(353, len(d)-off)]
    print(f"  gap {k} at {off:6d} (0x{off:05x}), avail={len(sl):3d}: {sl[:24].hex(' ')} ... {sl[-16:].hex(' ')}")
    # Check if sl[:16] matches anything in d
    p1 = d.find(sl[:16], 0, off)
    p2 = d.find(sl[:16], off + len(sl))
    print(f"    sl[:16] elsewhere: before={p1} after={p2}")
    # Check entropy / byte distribution / zero count
    print(f"    zeros={sl.count(0)} unique={len(set(sl))}")

# Also test the LAST chunk boundary! Look at the end of EVERY failing stream!
print("\n=== Last-gap detail on ALL failing streams (including mod stride) ===")
stride = 64896 + 353
for m, st, d, start in failing:
    str_d = strip_periodic(d, 64896, 353)
    ok, msg, cons, out_len = test_gz(str_d, start)
    gz_end_in_stripped = start + cons
    n_full_units = len(d) // stride
    tail = len(d) % stride
    print(f"  {st:26s} {m:28s} len={len(d):7d} units={n_full_units} tail={tail:5d} gz_end={gz_end_in_stripped:7d} str_len={len(str_d):7d} after_gz={len(str_d)-gz_end_in_stripped:5d} ok={ok}")
    # Print the tail bytes of `d` if tail <= 353 or near 64896!
    if tail <= 400 or tail >= 64800:
        print(f"    INTERESTING TAIL={tail}! d[-32:]={d[-32:].hex(' ')}")
