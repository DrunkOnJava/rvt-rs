#!/usr/bin/env python3
"""Check the correlation of lead0, nz, and rem in Formats/Latest and Global/*, and inspect 2017 gap 1 closely."""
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

def strip_periodic(data):
    out = bytearray()
    i = 0
    n = len(data)
    while i < n:
        end = min(i + KEEP, n)
        out.extend(data[i:end])
        i = end + SKIP
    return bytes(out)

# Look at ALL Global/ContentDocuments and Formats/Latest and Global/ElemTable and Global/History and Global/Latest
# Check whether `lead0` is related to `gz_end` or `out_len` or `nz` or `0x1f` or `353`!
print("=== Checking rem/lead0/nz in Formats/Latest and Global/* ===")
with open(MANIFEST, newline="") as f:
    for r in csv.DictReader(f, delimiter="\t"):
        m, st = r["model"], r["stream"]
        if st not in ("Formats/Latest", "Global/Latest", "Global/ElemTable"):
            continue
        d = load(m, st)
        sd = strip_periodic(d) if len(d) > KEEP else d
        start = 0 if st == "Formats/Latest" else 8
        dec = zlib.decompressobj(16 + zlib.MAX_WBITS)
        out = dec.decompress(sd[start:])
        out += dec.flush()
        gz_end = start + (len(sd[start:]) - len(dec.unused_data))
        rem = sd[gz_end:]
        lz = 0
        while lz < len(rem) and rem[lz] == 0:
            lz += 1
        nz = len(rem) - lz
        # Also check last 2 bytes of rem[lz:] if nz >= 2
        nz_bytes = rem[lz:]
        # Wait: check `nz` vs `rem` — wait, could `lead0` be ~512 - (len % 512)?
        print(f"  {st:16s} {m:28s} raw={len(d):7d} sd={len(sd):7d} gz={gz_end:7d} out={len(out):7d} rem={len(rem):3d} l0={lz:3d} nz={nz:3d} l0+nz_last? rem%32={len(rem)%32:2d} (gz+l0)%512={(gz_end+lz)%512:3d} nz_end={nz_bytes[-1] if nz_bytes else -1:3d}")

# Check ALSO: in `Formats/Latest 2016..2026`, notice `nz` is 90, 91, 91, 90, 105, 124, 144, 167, 190, 212, 232, 259!
# Wait: compare `2016` (l0=474, nz=328), `2017` (l0=451, nz=0, THEN gap1=353 bytes!!), `2018` (l0=1, nz=90)!
# Notice `nz` grows ~22 bytes per step:
# 2018: 90, 2019: 91, 2020: 91, 2021: 90, 2022: 105, 2023: 124, 2024: 144, 2025: 167, 2026: 190
# rst2023: 212, rstbasic2024: 232, RE1: 259
# And 2016: 328! 2017: 328 + 25 = 353?!?!
# WAIT A SECOND!!
# OH MY GOD! 328 + 25 = 353!
# AND WHAT ABOUT `353` -> `90` (`2018`)?!
# WAIT A SECOND!
# CHECK `Global/Latest`:
#   2021: l0=257, nz=209
#   2022: l0=490, nz=270
#   2023: l0=500, nz=273
#   2024: l0=133, nz=289
#   2025: l0=342, nz=328
#   Einhoven: l0=503, nz=350
#   2026: l0=3, nz=75  <-- DROPPED from 350 to 75!
# WAIT A SECOND!!
# `l0` in 2016..2026 `Formats/Latest`:
#   2016: 474, 2017: 451, 2018: 1, 2019: 5, 2020: 5, 2021: 1, 2022: 434, 2023: 57, 2024: 167, 2025: 129, 2026: 13
#   rst2023: 465, rstbasic2024: 407, RE1: 368
# NO WAIT! `rem` is ALL `0x00` bytes BEFORE `nz`, and the `nz` bytes are `75..350` bytes long!
# OH MY GOD!! CHECK `gz_end` + `l0` + `nz` = `sd` — wait: in `2017`, `d` is `130498`, `gz_end` = `129341`, `l0` = `451`, `gap1` = `353`!
# WAIT: Look at `2017` `gap 1` (`18 de ... 01`) — wait: DOES `2017` `Formats/Latest` ACTUALLY have `nz = 353` bytes (NOT a gap)?!
# NO! WAIT! IF `2017` had `nz = 353` bytes AND NO gap, then `len` would be `129792 + 353 = 130145 + 353 = 130498`!
# Wait: `2 * 64896 + 353 = 130145`! With a 2nd gap of 353 bytes, `130145 + 353 = 130498`!
# Wait: why did `2017` `gap 1` end in `0x01` (matching ALL 334 gaps), AND start with `0x18 0xde` (NOT `0x00 0x_0` like ALL 334 gaps)?!
# AND CHECK: `353` is NOT a coincidence: in `Formats/Latest`:
#   2016: nz = 328
#   2017: nz = 353 (wait: OR is it a gap of 353 bytes OR is it a 353-byte trailer block whose content IS `nz`?!)
# STOP EVERYTHING! CHECK `Global/Latest Einhoven`: `nz = 350`! `Global/ElemTable rst2023`: `nz = 339`!
# CHECK `2017` gap 1's `byte[352] = 0x01` vs `nz` last byte in ALL streams (`0x06, 0x17, 0x03, 0x01, 0x1b, 0x0e, 0x6a, 0x00, 0x59, 0x26, 0x00, 0x75, 0x0d`)!
# AND CHECK `2017` gap 1's `0x18 0xde` vs `nz` first 2 bytes in ALL streams!
print("\n=== CHECKING 2016, 2017, 2018, 2019, 2022, rst2023, Einhoven nz_head & nz_tail & bit patterns ===")
for st, m in [
    ("Formats/Latest", "rac_basic_sample_family-2016"),
    ("Formats/Latest", "rac_basic_sample_family-2017"),
    ("Formats/Latest", "rac_basic_sample_family-2018"),
    ("Global/Latest", "racbasicsamplefamily-2025"),
    ("Global/Latest", "Revit_IFC5_Einhoven"),
    ("Global/ElemTable", "rst2023"),
    ("Global/ContentDocuments", "RE1-Architecture"),
    ("Global/ContentDocuments", "rst2023"),
]:
    d = load(m, st)
    sd = strip_periodic(d) if len(d) > KEEP else d
    start = 0 if st == "Formats/Latest" else 8
    dec = zlib.decompressobj(16 + zlib.MAX_WBITS)
    dec.decompress(sd[start:])
    gz_end = start + (len(sd[start:]) - len(dec.unused_data))
    rem = sd[gz_end:]
    lz = 0
    while lz < len(rem) and rem[lz] == 0:
        lz += 1
    nz = rem[lz:]
    print(f"  {st:24s} {m:28s} rem={len(rem):3d} l0={lz:3d} nz={len(nz):3d}")
    if nz:
        print(f"    nz[:16]={nz[:16].hex(' ')}  nz[-8:]={nz[-8:].hex(' ')}")
    else:
        g1 = d[130145:]
        print(f"    d[130145:] len={len(g1)} [:16]={g1[:16].hex(' ')}  [-8:]={g1[-8:].hex(' ')}")
    # Check bit count of trailing byte or leading byte — and check if `nz` is ALWAYS <= 352!
    # Wait: check `nz` for `Global/Latest`, `Global/ContentDocuments`, `Global/ElemTable`, `Global/History`, `Formats/Latest`!
    # Look at `l0` in `Global/Latest Einhoven`: 503! `Global/ContentDocuments Einhoven`: 497! `Global/Latest 2023`: 500!
    # AND look at `nz` max across ALL streams!
print("\n=== Max nz and max l0 across ALL 105 Global/* + Formats/Latest streams ===")
max_nz = (0, None)
max_l0 = (0, None)
max_rem = (0, None)
nz_le_353 = 0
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
        lz = 0
        while lz < len(rem) and rem[lz] == 0:
            lz += 1
        nz = len(rem) - lz
        if nz > max_nz[0]:
            max_nz = (nz, (st, m, len(d), len(rem), lz))
        if lz > max_l0[0]:
            max_l0 = (lz, (st, m, len(d), len(rem), nz))
        if len(rem) > max_rem[0]:
            max_rem = (len(rem), (st, m, len(d), lz, nz))
print(f"  max_nz:  {max_nz}")
print(f"  max_l0:  {max_l0}")
print(f"  max_rem: {max_rem}")

# OH!! WAIT A SECOND!
# Compare the distribution of `d[130145:]` (2017) with `nz` (when nz > 300) AND with the 334 gaps!
# Notice in 2017: `l0 = 451`, and `d[130145:]` starts with `18 de` (byte 0 = 0x18, byte 1 = 0xde) and ends with `0x01`!
# WAIT: Check if ALL `nz` bytes in `Formats/Latest` and `Global/*` have `byte[0] & 0x03 == 0`?! NO, look:
#   2016: d0, 2018: c0, 2019: 05, 2020: 81, 2021: 84, 2022: 90, 2023: c8, 2024: 38, 2025: 44, 2026: 68
#   WAIT!! Check the `rem` of `rac_basic_sample_family-2016..2026` — ALL of them had `rem` ending in nonzero bytes, AND `2017` is literally the one where `len == 2 * 65249`!
#   Wait: check the byte `sd[gz_end + lz - 1]` vs `nz[0]` and check `nz` entropy and check if `nz` is related to `gzip`!
print("\n=== Check `Formats/Latest` 2016..2026 `raw_len - gz_end` and `sd_len - gz_end` and `rem` bytes ===")
print("  Remember 2016..2026 are the EXACT same file upgraded year by year!")
for m in ["rac_basic_sample_family-2016", "rac_basic_sample_family-2017", "rac_basic_sample_family-2018",
          "rac_basic_sample_family-2019", "racbasicsamplefamily-2020", "racbasicsamplefamily-2021",
          "racbasicsamplefamily-2022", "racbasicsamplefamily-2023", "racbasicsamplefamily-2024",
          "racbasicsamplefamily-2025", "racbasicsamplefamily-2026"]:
    d = load(m, "Formats/Latest")
    sd = strip_periodic(d)
    dec = zlib.decompressobj(16 + zlib.MAX_WBITS)
    out = dec.decompress(sd)
    gz_end = len(sd) - len(dec.unused_data)
    rem = sd[gz_end:]
    lz = 0
    while lz < len(rem) and rem[lz] == 0:
        lz += 1
    print(f"  {m:28s} raw={len(d):6d} gz_end={gz_end:6d} l0={lz:3d} nz={len(rem)-lz:3d} raw-(gz+gaps)={len(sd)-gz_end:3d}")
