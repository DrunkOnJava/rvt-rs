#!/usr/bin/env python3
"""Verify the 12-bit padding-zero count in every gap and trailing blob,
and verify Partitions/<n> ends and whether any gzip member touches trailing blobs."""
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

print("=== 1. Verify ((b0 | (b1 << 8)) & 0x0fff) >> 3 == l0 on ALL 28 big tail streams ===")
ok_cnt = 0
bad_cnt = 0
with open(MANIFEST, newline="") as f:
    for r in csv.DictReader(f, delimiter="\t"):
        m, st = r["model"], r["stream"]
        if not (st == "Formats/Latest" or st.startswith("Global/")):
            continue
        d = load(m, st)
        tail = len(d) % STRIDE
        if tail != 0 and tail < 17000:
            continue
        if tail == 0:
            k = 128
        else:
            ks = [kk for kk in range(1, 130) if 512*kk - 256 - ((kk-1)//4) == tail]
            assert len(ks) == 1
            k = ks[0]
        nz_exp = (11 * k) // 4 + 1
        p_exp = 509 * k - 256
        sd = strip_periodic(d) if len(d) > KEEP else d
        start = 0 if st == "Formats/Latest" else 8
        dec = zlib.decompressobj(16 + zlib.MAX_WBITS)
        dec.decompress(sd[start:])
        gz_end = start + (len(sd[start:]) - len(dec.unused_data))
        l0_exact = (len(sd) - (0 if tail == 0 else nz_exp)) - gz_end
        blob = d[-nz_exp:]
        hdr12 = (blob[0] | (blob[1] << 8)) & 0x0fff
        encoded_l0 = hdr12 >> 3
        low3 = hdr12 & 0x07
        zeros_match = all(b == 0 for b in sd[gz_end:gz_end + l0_exact])
        match = (encoded_l0 == l0_exact and low3 == 0 and zeros_match)
        if match:
            ok_cnt += 1
        else:
            bad_cnt += 1
            print(f"  MISMATCH {st} {m}: k={k} l0_exact={l0_exact} encoded={encoded_l0} low3={low3} zeros_match={zeros_match}")
print(f"  Big tail check: {ok_cnt}/{ok_cnt+bad_cnt} exact matches (hdr12 >> 3 == zero padding length, low3 == 0, all zero bytes)!")

print("\n=== 2. Check ALL 334 interior 353-byte gaps: hdr12 == 0 ===")
int_ok = 0
int_bad = 0
with open(MANIFEST, newline="") as f:
    for r in csv.DictReader(f, delimiter="\t"):
        m, st = r["model"], r["stream"]
        if not (st == "Formats/Latest" or st.startswith("Global/") or st.startswith("Partitions/")):
            continue
        d = load(m, st)
        for idx in range(len(d) // STRIDE):
            off = idx * STRIDE + KEEP
            if off + SKIP == len(d):
                continue  # final gap (2017 Formats/Latest)
            hdr12 = (d[off] | (d[off + 1] << 8)) & 0x0fff
            bl = d[off + SKIP - 1]
            if hdr12 == 0 and bl in (0, 1):
                int_ok += 1
            else:
                int_bad += 1
                print(f"  ODD interior {st} {m} idx={idx} hdr12=0x{hdr12:03x} bl=0x{bl:02x}")
print(f"  Interior gaps: {int_ok}/{int_ok+int_bad} have hdr12==0 and byte[352] in {{0,1}}.")

print("\n=== 3. Check Partitions/<n> last chunks with tail >= 17000 ===")
p_ok = 0
p_bad = 0
with open(MANIFEST, newline="") as f:
    for r in csv.DictReader(f, delimiter="\t"):
        m, st = r["model"], r["stream"]
        if not st.startswith("Partitions/"):
            continue
        d = load(m, st)
        tail = len(d) % STRIDE
        if tail < 17000:
            continue
        ks = [kk for kk in range(1, 130) if 512*kk - 256 - ((kk-1)//4) == tail]
        if len(ks) != 1:
            print(f"  NO k for {m} {st} tail={tail}")
            p_bad += 1
            continue
        k = ks[0]
        nz_exp = (11 * k) // 4 + 1
        blob = d[-nz_exp:]
        hdr12 = (blob[0] | (blob[1] << 8)) & 0x0fff
        l0_enc = hdr12 >> 3
        low3 = hdr12 & 0x07
        pad_start = len(d) - nz_exp - l0_enc
        zeros_match = all(b == 0 for b in d[pad_start:len(d)-nz_exp])
        if low3 == 0 and zeros_match:
            p_ok += 1
            print(f"  OK {m:28s} {st:14s} tail={tail:5d} k={k:3d} nz={nz_exp:3d} l0_enc={l0_enc:3d} byte_before_pad=0x{d[pad_start-1]:02x}")
        else:
            p_bad += 1
            print(f"  BAD {m} {st}: low3={low3} l0_enc={l0_enc} zeros_match={zeros_match}")
print(f"  Partitions big tails: {p_ok}/{p_ok+p_bad} match!")

print("\n=== 4. Wait: Check if ANY `tail < 17000` stream ALSO encodes l0 in a 9-bit field (maybe not starting at byte 0 of nz?) ===")
# Look at Global/Latest 2026 (tail=3259, l0=3, nz=75) and Global/ElemTable rstbasic2024 (tail=6736, l0=5, nz=91)
# and Global/ContentDocuments 2016 (tail=82, l0=3, nz=34) and Formats/Latest 2018 (tail=5176, l0=1, nz=90)!
# Notice earlier: 2018 (l0=1, nz=90 -> b0=0xc0 = 1100_0000), 2019 (l0=5, nz=91 -> b0=0x05), 2020 (l0=5 -> b0=0x81)!
# Wait: check `nz` values vs `tail` for `tail < 17000`!
with open(MANIFEST, newline="") as f:
    small_rows = []
    for r in csv.DictReader(f, delimiter="\t"):
        m, st = r["model"], r["stream"]
        if not (st == "Formats/Latest" or st.startswith("Global/")):
            continue
        d = load(m, st)
        tail = len(d) % STRIDE
        if tail == 0 or tail >= 17000:
            continue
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
        # Check if rem[l0] is shifted! Compare `rem[l0-1:l0+3]` with `l0`!
        small_rows.append((tail, l0, nz, rem[max(0,l0-1):l0+3].hex(" "), rem[-1], st, m))
for row in sorted(small_rows):
    tail, l0, nz, h, bl, st, m = row
    if m in ("rac_basic_sample_family-2016", "rac_basic_sample_family-2018", "racbasicsamplefamily-2026", "rst2023", "rstbasic2024", "Revit_IFC5_Einhoven", "RE1-Architecture"):
        print(f"  tail={tail:5d} l0={l0:2d} nz={nz:2d} rem[l0-1:l0+3]={h:11s} bl=0x{bl:02x} {st:28s} {m}")

# WAIT: Look at `small` rows:
# tail=82, l0=3, nz=34:  00 4c b4 80 -> 0x4c = 76! Wait: 48 * ... no, check 0x03? No!
# Notice `0x00, 0x00, 0x00` vs `l0`: in `Global/DocumentIncrementTable rstbasic2024`:
# tail=1096, l0=21, nz=62, b0=0xa8! 0x0ba8 = 2984! Wait: 0x0ba8 >> 3 = 373? No!
# 0xa8 = 1010_1000 -> `21 * 8 = 168 = 0xa8`!!
# Check `tail = 6736, l0 = 5`: `0x0a` (not 40 = 0x28). Wait: `tail = 1096` had `l0 = 21` and `b0 = 0xa8 = 21 * 8`!
# WAIT: Why did `tail < 17000` have `l0` mostly 1..8 and `bl` small, while `tail >= 17000` ALWAYS had `b0 = (l0 << 3) & 0xff, b1 & 0x0f = l0 >> 5`?!
print("\n=== 5. Check `b0 = (l0 << 3)` in tail < 17000! ===")
# Check (l0 << 3) vs (blob[0] | (blob[1]<<8)) for tail in 1000..17000!
for tail, l0, nz, h, bl, st, m in sorted(small_rows):
    d = load(m, st)
    sd = strip_periodic(d) if len(d) > KEEP else d
    start = 0 if st == "Formats/Latest" else 8
    dec = zlib.decompressobj(16 + zlib.MAX_WBITS)
    dec.decompress(sd[start:])
    gz_end = start + (len(sd[start:]) - len(dec.unused_data))
    rem = sd[gz_end:]
    # Check if (rem[i] | (rem[i+1]<<8)) & 0x0fff == (i << 3) for any i!
    found = [i for i in range(len(rem) - 1) if ((rem[i] | (rem[i+1] << 8)) & 0x0fff) == (i << 3)]
    if tail >= 300 and (found or l0 >= 8):
        print(f"  tail={tail:5d} l0={l0:2d} found_i={found} nz_if_i={[len(rem)-i for i in found]} {st:28s} {m}")
print("  (Also check ALL tail < 17000 for ANY i where hdr12 == (i << 3) and all bytes before i are 0!)")
match_small = 0
miss_small = []
for tail, l0, nz, h, bl, st, m in sorted(small_rows):
    d = load(m, st)
    sd = strip_periodic(d) if len(d) > KEEP else d
    start = 0 if st == "Formats/Latest" else 8
    dec = zlib.decompressobj(16 + zlib.MAX_WBITS)
    dec.decompress(sd[start:])
    gz_end = start + (len(sd[start:]) - len(dec.unused_data))
    rem = sd[gz_end:]
    # Note: if l0 is 0 and rem[0]&0x0fff == 0, i=0 matches
    found = [i for i in range(min(l0 + 1, len(rem) - 1)) if ((rem[i] | (rem[i+1] << 8)) & 0x0fff) == (i << 3)]
    if found:
        match_small += 1
    else:
        miss_small.append((tail, l0, nz, st, m))
print(f"  small streams matching hdr12 == (i<<3): {match_small}/{len(small_rows)} (misses={len(miss_small)})")
for x in miss_small[:10]:
    print("   miss:", x)
