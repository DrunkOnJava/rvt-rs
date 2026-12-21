#!/usr/bin/env python3
"""Test skipping/dropping/swapping/XORing bytes around 64896 and also check how far da matches db after skipping."""
import os
import zlib

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
S = os.path.join(ROOT, "streams")

def load(m, st="Formats/Latest"):
    return open(os.path.join(S, m, st), "rb").read()

# 1. Look at da vs db in pair 2023 when we drop/skip/swap/rotate bytes in `b` around 64896
pairs = [
    ("2023", "racbasicsamplefamily-2023", "rst2023"),
    ("2024", "racbasicsamplefamily-2024", "rstbasic2024"),
    ("2025", "racbasicsamplefamily-2025", "RE1-Architecture"),
]

for label, m1, m2 in pairs:
    a, b = load(m1), load(m2)
    da = zlib.decompressobj(-zlib.MAX_WBITS).decompress(a[10:])
    # Wait! In b, if we keep feeding up to 64896, what is the uncompressed prefix?
    d_b = zlib.decompressobj(-zlib.MAX_WBITS)
    out_prefix = d_b.decompress(b[10:64896])
    print(f"\n=== Pair {label}: b[10:64896] produces {len(out_prefix)} bytes; matches da? {da[:len(out_prefix)] == out_prefix} ===")
    print(f"  b[64890:64920] = {b[64890:64920].hex(' ')}")
    # Test dropping skip bytes (1..2048) starting at cut in [64880..64912]
    best = (0, None)
    for cut in range(64880, 64920):
        # First get clean prefix up to cut
        dc = zlib.decompressobj(-zlib.MAX_WBITS)
        pre = dc.decompress(b[10:cut])
        if da[:len(pre)] != pre:
            continue
        state0 = dc.copy()
        for skip in range(1, 1025):
            if cut + skip >= len(b):
                break
            d2 = state0.copy()
            try:
                rest = d2.decompress(b[cut+skip:cut+skip+4000])
                full = pre + rest
                # Compare length of matching prefix against da
                lim = min(len(full), len(da))
                if lim <= len(pre) + 20:
                    continue
                # Quick check first 16 bytes past pre
                if full[len(pre):len(pre)+16] != da[len(pre):len(pre)+16]:
                    continue
                mm = len(pre) + 16
                while mm < lim and full[mm] == da[mm]:
                    mm += 1
                if mm > best[0]:
                    best = (mm, (cut, hex(cut), skip, hex(skip), mm - len(pre)))
            except zlib.error:
                pass
    print(f"  Best skip match: {best}")

# Also test Global/Latest racbasicsamplefamily-2026 (sz=68508, st=8) with cut in [64000..65536] and skip in 1..2048!
print("\n=== Testing Global/Latest racbasicsamplefamily-2026 (sz=68508, st=8) ===")
g = load("racbasicsamplefamily-2026", "Global/Latest")
# Wait: look at `t_off=68422` vs `len=68508`, so trailer is likely right at 68422 - skip!
# First check if `crc_s, isize_s` match when we drop `skip` bytes at `cut`!
hits = []
for cut in range(64800, 65600):
    pass
# Fast test with exact cut values: 64896, 64896+8, 65536, etc. and also full range with skip in (1..1024)
# Wait: using zlib copy at cut=64800 first!
d_base = zlib.decompressobj(-zlib.MAX_WBITS)
# Even faster: test cut in range(64800, 64960) and skip in range(1, 2048) -> wait, only 160*2048 = 320k, too slow? No, 100ms in C! Wait, let's check a few first:
import struct
# Wait! Look for the gzip trailer bytes in `g`? No, it was at 68422 already!
# Wait! Why was `g[68422:68430]` `3e dc dd 2b b0 13 15 00` AND `rem = 86`?!
# Let's check `skip` bytes dropped at `cut = 64896` in `g`!
for cut in range(64888, 64920):
    dc = zlib.decompressobj(-zlib.MAX_WBITS)
    pre = dc.decompress(g[18:cut])
    st0 = dc.copy()
    for skip in range(1, 2049):
        if cut + skip >= len(g) - 8:
            break
        d2 = st0.copy()
        try:
            rest = d2.decompress(g[cut+skip:])
            if d2.eof:
                out = pre + rest
                # check trailer
                t_off = len(g) - len(d2.unused_data)
                if t_off + 8 <= len(g):
                    cs, is_ = struct.unpack_from("<II", g, t_off)
                    ca = zlib.crc32(out) & 0xffffffff
                    ia = len(out) & 0xffffffff
                    if is_ == ia or ca == cs:
                        print(f"  HIT! cut={cut} (0x{cut:x}, rel={cut-8}) skip={skip} (0x{skip:x}) ca==cs:{ca==cs} ia==is:{ia==is_} unused={len(d2.unused_data)}")
        except zlib.error:
            pass
print("Done testing g near 64896.")

# Wait: what about dropping `skip` bytes at `cut` in `range(64896-1024, 65536)` with `skip` = 1..512? No, wait, let's check if ANY byte sequence inside `b` near 64896 repeats or looks like a header!
print("\n=== Checking rst2023 Formats/Latest for any 64896+k byte anomaly ===")
b = load("rst2023")
for off in [64896, 64896*2]:
    print(f"  b[{off-16}:{off+32}] = {b[off-16:off+32].hex(' ')}")
# Wait! What is the difference between `b[64896]` and `da`?! Wait: `b` in Pair 2023 had `isize_a=464741, isize_s=462765` (diff=1976).
# Wait: check `b[64896:]` for ALL positions where `b[64896]` might be swapped with another byte or chunk, OR check byte-frequency around 64896!
