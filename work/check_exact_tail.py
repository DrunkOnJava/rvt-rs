#!/usr/bin/env python3
"""Inspect small and big trailing blobs and the bit alignment of b0 and blast."""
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
            pts.append((tail - nz, nz, l0, tail, st, m, rem[l0:], rem))
        else:
            pts.append((KEEP, SKIP, l0, STRIDE, st, m, d[-SKIP:], rem))

print("=== Check ALL interior gap lengths & trailing blobs: bit zero counts of b0 (LSB) and blast (MSB) ===")
def ctz(x):
    if x == 0: return 8
    c = 0
    while (x & 1) == 0:
        c += 1
        x >>= 1
    return c

def clz(x):
    if x == 0: return 8
    c = 0
    while (x & 0x80) == 0:
        c += 1
        x <<= 1
    return c

# Check `30794` (`Formats/Latest 2025`), `38429` (`Global/Latest 2021`), `60315` (`2016`, `2025`), `64387`, `64896`:
for p, nz, l0, tail, st, m, blob, rem in sorted(pts, key=lambda x: (x[3], x[0])):
    if p in (30793, 30794, 38429, 38937, 60315, 64387, 64896) or (p < 17000 and m in ("rac_basic_sample_family-2016", "racbasicsamplefamily-2026", "rst2023", "rstbasic2024", "Revit_IFC5_Einhoven")):
        print(f"  tail={tail:5d} p={p:5d} nz={nz:3d} l0={l0:3d} b0=0x{blob[0]:02x}(ctz={ctz(blob[0])}) b1=0x{blob[1]:02x} blast=0x{blob[-1]:02x}(clz={clz(blob[-1])}) {st:28s} {m}")

# Also check `p = 30794`: wait, in `Formats/Latest 2025`, what is `tail % 512`? `60*512 + 241 = 30961`.
# What is `61 * 509 - 256`? `30793`! Wait: `61 * 509 - 256 = 30793`!
# Look at `blob[0]` if we shift `l0` back by 1 byte on `30794` and `38429`:
print("\n=== Check `rem` right around `l0` for p=30794 and p=38429! ===")
for m, st in [("racbasicsamplefamily-2025", "Formats/Latest"), ("racbasicsamplefamily-2021", "Global/Latest")]:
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
    print(f"  {m} {st}: rem[{l0-8}:{l0+8}] = {rem[l0-8:l0+8].hex(' ')}")
    print(f"    (Notice! If byte {l0-1} = 0x00 IS the first byte of the trailing blob, then blob len becomes {len(rem)-(l0-1)}, p becomes {(len(d)%STRIDE)-(len(rem)-(l0-1))}!)")

# Check `b0` LSB zero count & `blast` MSB zero count across ALL `big` entries (using exact formula p = 509*k - 256)!
print("\n=== Exact formula p = 509*k - 256, nz = (11*k)//4 + 1 for ALL tail >= 17000 ===")
for p, nz, l0, tail, st, m, blob, rem in sorted(pts, key=lambda x: x[3]):
    if tail >= 17000:
        k = (tail + 256 + 511) // 512  # wait, solve exact k!
        # Find k such that 512*k - 256 - ((k-1)//4) == tail
        ks = [kk for kk in range(1, 130) if 512*kk - 256 - ((kk-1)//4) == tail]
        assert len(ks) == 1, (tail, ks)
        k = ks[0]
        p_exp = 509 * k - 256
        nz_exp = (11 * k) // 4 + 1
        real_blob = d_tail = None
        d = load(m, st)
        real_blob = d[-nz_exp:]
        # Total bits = nz_exp * 8; trailing zeros of real_blob[0] + leading zeros of real_blob[-1]
        print(f"  k={k:3d} tail={tail:5d} p_exp={p_exp:5d} nz_exp={nz_exp:3d} (diff_nz={nz-nz_exp:+d}) b0=0x{real_blob[0]:02x}(ctz={ctz(real_blob[0])}) bl=0x{real_blob[-1]:02x}(clz={clz(real_blob[-1])}) k%4={k%4} {st:24s} {m}")

# WAIT! CHECK `k * 22` mod `8` and `ctz(b0)` + `clz(bl)`!!
print("\n=== WAIT: Check small streams (tail < 17000) for `nz` and `rem` AND `b0` AND `bl`! ===")
# Check if small streams use a DIFFERENT block size or just a minimum / 256-aligned / something
for p, nz, l0, tail, st, m, blob, rem in sorted(pts, key=lambda x: x[3]):
    if tail < 17000:
        print(f"  tail={tail:5d} p={p:5d} nz={nz:3d} l0={l0:3d} b0=0x{blob[0]:02x}(ctz={ctz(blob[0])}) bl=0x{blob[-1]:02x}(clz={clz(blob[-1])}) {st:28s} {m}")
