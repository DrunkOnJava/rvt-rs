#!/usr/bin/env python3
"""Compare Formats/Latest pairs that share the same gzip trailer (crc+isize)."""
import os
import zlib

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
S = os.path.join(ROOT, "streams")

def load(m, st="Formats/Latest"):
    return open(os.path.join(S, m, st), "rb").read()

pairs = [
    ("2023", "racbasicsamplefamily-2023", "rst2023"),
    ("2024", "racbasicsamplefamily-2024", "rstbasic2024"),
    ("2025", "racbasicsamplefamily-2025", "RE1-Architecture"),
]

for label, m1, m2 in pairs:
    a, b = load(m1), load(m2)
    print(f"\n=== Pair {label}: {m1} ({len(a)}) vs {m2} ({len(b)}) ===")
    # Find first differing byte
    n = min(len(a), len(b))
    first_diff = next((i for i in range(n) if a[i] != b[i]), n)
    print(f"  first_diff={first_diff} (0x{first_diff:x})")
    print(f"  a[{first_diff-8}:{first_diff+32}] = {a[max(0,first_diff-8):first_diff+32].hex(' ')}")
    print(f"  b[{first_diff-8}:{first_diff+32}] = {b[max(0,first_diff-8):first_diff+32].hex(' ')}")

    # Search for a 32-byte chunk of `a` inside `b` at several positions
    for pos in [0, 30000, 60000, 65000, 65536, 70000, 100000, 130000, len(a) - 400]:
        if pos + 32 > len(a):
            continue
        needle = a[pos:pos+32]
        idx = b.find(needle)
        if idx != -1:
            print(f"  a[{pos}:+32] -> b[{idx}] (shift={idx-pos:+d}, hex_pos=0x{pos:x}, hex_idx=0x{idx:x})")
        else:
            # Try 16-byte needle
            idx16 = b.find(a[pos:pos+16])
            print(f"  a[{pos}:+32] not found (16B -> {idx16})")

    # Decompress both raw and find where uncompressed outputs first differ
    da = zlib.decompressobj(-zlib.MAX_WBITS).decompress(a[10:])
    db = zlib.decompressobj(-zlib.MAX_WBITS).decompress(b[10:])
    u_diff = next((i for i in range(min(len(da), len(db))) if da[i] != db[i]), min(len(da), len(db)))
    print(f"  uncompressed len a={len(da)} b={len(db)} first_diff={u_diff}")
    print(f"  da[{u_diff-32}:{u_diff+32}] = {da[max(0,u_diff-32):u_diff+32]!r}")
    print(f"  db[{u_diff-32}:{u_diff+32}] = {db[max(0,u_diff-32):u_diff+32]!r}")
    # Look for a slice of da after u_diff in db
    for off in [u_diff, u_diff + 100, u_diff + 500, u_diff + 2000, len(da) - 100]:
        if off + 40 <= len(da):
            idx = db.find(da[off:off+40])
            print(f"  da[{off}:+40] -> db[{idx}] (shift={idx-off if idx!=-1 else 'N/A'})")

if __name__ == "__main__":
    pass
