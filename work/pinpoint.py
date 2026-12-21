#!/usr/bin/env python3
"""Pinpoint the exact compressed byte offset where corruption starts in Formats/Latest pairs."""
import os
import zlib

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
S = os.path.join(ROOT, "streams")

def load(m, st="Formats/Latest"):
    return open(os.path.join(S, m, st), "rb").read()

def out_len_at(buf, start, target_out):
    d = zlib.decompressobj(-zlib.MAX_WBITS)
    total = 0
    for i in range(start, len(buf)):
        out = d.decompress(buf[i:i+1])
        total += len(out)
        if total >= target_out:
            return i, total, out
    return -1, total, b""

def find_first_diff(a, b, start=10):
    da = zlib.decompressobj(-zlib.MAX_WBITS).decompress(a[start:])
    db = zlib.decompressobj(-zlib.MAX_WBITS).decompress(b[start:])
    u_diff = next((i for i in range(min(len(da), len(db))) if da[i] != db[i]), min(len(da), len(db)))
    return u_diff, da, db

pairs = [
    ("2023", "racbasicsamplefamily-2023", "rst2023"),
    ("2024", "racbasicsamplefamily-2024", "rstbasic2024"),
    ("2025", "racbasicsamplefamily-2025", "RE1-Architecture"),
]

for label, m1, m2 in pairs:
    a, b = load(m1), load(m2)
    u_diff, da, db = find_first_diff(a, b)
    ia, ta, _ = out_len_at(a, 10, u_diff + 1)
    ib, tb, _ = out_len_at(b, 10, u_diff + 1)
    print(f"\n=== Pair {label}: u_diff={u_diff} ===")
    print(f"  {m1:28s} byte_off={ia} (0x{ia:x}) total_out={ta}")
    print(f"  {m2:28s} byte_off={ib} (0x{ib:x}) total_out={tb}")
    print(f"  b around {ib}: {b[ib-48:ib+48].hex(' ')}")
    print(f"  a around {ia}: {a[ia-48:ia+48].hex(' ')}")

    # Check if there is a readable difference around byte_off in b by checking raw zlib output of `b` right before u_diff
    print(f"  db[u_diff-80:u_diff+120] = {db[max(0,u_diff-80):u_diff+120]!r}")
    print(f"  da[u_diff-80:u_diff+120] = {da[max(0,u_diff-80):u_diff+120]!r}")

    # Also check ALL points where da and db resync or diverge
    print("  Comparing bytes around ib (ib-100..ib+100) for sync markers:")
    # Check 00 00 ff ff
    for name, buf, off in [(m1, a, ia), (m2, b, ib)]:
        idx = buf.find(b"\x00\x00\xff\xff", max(0, off - 2000), min(len(buf), off + 2000))
        print(f"    {name}: nearest 00 00 ff ff to {off} is at {idx} (delta={idx-off if idx!=-1 else 'N/A'})")

    # Find exact compressed offset in `a` where `a` itself becomes corrupted (in pair 2023 look near 0x10000!)
    # Check if db matches da again if we look for da[u_diff+200:u_diff+240]? Earlier we didn't find it,
    # probably because the LZ77 window got shifted/desynced by a tiny bit!
    # Look for exact compressed bytes `a[10..]` vs `b[10..]`? No, wait: check if `ib` is near 65536 or 32768!
    print(f"  ratio ib/len(b)={ib/len(b):.4f}, ia/len(a)={ia/len(a):.4f}")

# Also inspect raw `b` around 65536 by finding where `00 00 ff ff` sync flushes appear!
print("\n=== Sync flush markers (00 00 ff ff) in rst2023 Formats/Latest ===")
b = load("rst2023")
pos = 0
markers = []
while True:
    i = b.find(b"\x00\x00\xff\xff", pos)
    if i == -1:
        break
    markers.append(i)
    pos = i + 1
print(f"count={len(markers)}, positions={markers}")

print("\n=== Inspecting bytes around 65536 in rst2023 Formats/Latest ===")
print("  around 65536:", b[65500:65580].hex(" "))
print("  last 65536?", len(b), hex(len(b)))

# Wait! In DEFLATE, what about swapping/dropping/skipping at `ib`? Wait: if ib ~ 65536, let's check ib first!
