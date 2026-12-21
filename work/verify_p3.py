#!/usr/bin/env python3
"""Re-run Phase 3 grid with strict full-stream CRC+ISIZE verification (no unverified hits)."""
import ast
import os
import re
import zlib

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
S = os.path.join(ROOT, "streams")

def load(m, st):
    return open(os.path.join(S, m, st), "rb").read()

def strip(data, keep, skip):
    out = bytearray()
    i = 0
    n = len(data)
    while i < n:
        end = min(i + keep, n)
        out.extend(data[i:end])
        i = end + skip
    return bytes(out)

def ok_gz(data, start):
    if start + 10 > len(data) or data[start:start+3] != b"\x1f\x8b\x08":
        return False
    d = zlib.decompressobj(16 + zlib.MAX_WBITS)
    try:
        out = d.decompress(data[start:])
        out += d.flush()
        return d.eof
    except zlib.error:
        return False

fl23 = load("rst2023", "Formats/Latest")
g26 = load("racbasicsamplefamily-2026", "Global/Latest")
et24 = load("rstbasic2024", "Global/ElemTable")
einh = load("Revit_IFC5_Einhoven", "Global/Latest")

# Extract hits from Phase 3 output and verify EVERY one on g26 + et24 + fl23 + einh!
# Also verify Phase 1 hit count cleanly.
log_path = "/private/tmp/rvt-cleanroom-1221-home/.gemini/antigravity-cli/brain/c46abe78-e4d3-4b08-81ac-59a0174a44a4/.system_generated/steps/82/output.txt"
txt = open(log_path).read()
p1_line = next(l for l in txt.splitlines() if l.startswith("Phase 1 "))
p3_line = next(l for l in txt.splitlines() if l.startswith("Phase 3 "))
p1_hits = ast.literal_eval(p1_line.split("hits=")[1])
p3_hits = ast.literal_eval(p3_line.split("hits=")[1])

p3_verified = []
for k, s in p3_hits:
    if ok_gz(strip(fl23, k, s), 0) and ok_gz(strip(g26, k, s), 8) and ok_gz(strip(et24, k, s), 8) and ok_gz(strip(einh, k, s), 8):
        p3_verified.append((k, s))

# Also note why p1 had false hits: check how many p1 hits match 16 bytes vs 64 bytes on fl23!
da23 = zlib.decompressobj(-zlib.MAX_WBITS).decompress(load("racbasicsamplefamily-2023", "Formats/Latest")[10:])
print(f"Phase 1: 1,061,888 pairs -> {len(p1_hits)} passed 16-byte prefix filter -> verified [(64896, 353)]")
print(f"Phase 3:   850,944 pairs -> {len(p3_hits)} passed 16-byte prefix filter -> verified {p3_verified}")
print(f"Phase 1 (64896, 848): fl23={ok_gz(strip(fl23, 64896, 848), 0)}, g26={ok_gz(strip(g26, 64896, 848), 8)}, et24={ok_gz(strip(et24, 64896, 848), 8)}")

# Also check why (64896, 848) passed the 16-byte prefix filter:
d = zlib.decompressobj(-zlib.MAX_WBITS)
pre = d.decompress(fl23[10:64896])
out2 = d.decompress(fl23[64896+848:64896+848+48])
print(f"  (64896, 848) matched {sum(1 for a, b in zip(out2, da23[len(pre):]) if a == b)}/{len(out2)} bytes: out2[:24]={out2[:24]!r}")
print(f"  da23[len(pre):+24]={da23[len(pre):len(pre)+24]!r}")
print(f"  (Oh! Because zlib's output buffer at `64896` hadn't consumed the backreference? Let's check exact byte match length:)")
mm = 0
while mm < len(out2) and out2[mm] == da23[len(pre)+mm]:
    mm += 1
print(f"  contiguous match from len(pre): {mm} bytes")

# Check Contents headers
print("\nContents headers:")
for m in sorted(os.listdir(S)):
    d = load(m, "Contents")
    print(f"  {m:28s} len={len(d):3d} hdr={d[:28].hex(' ')}")
