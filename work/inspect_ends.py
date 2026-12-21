#!/usr/bin/env python3
"""Inspect trailing bytes after gzip in Formats/Latest, Global/*, and Partitions/*,
and check if any non-periodic interpretation or end-of-stream rule explains 2017."""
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

print("=== Formats/Latest: full end-of-stream anatomy ===")
with open(MANIFEST, newline="") as f:
    for r in csv.DictReader(f, delimiter="\t"):
        if r["stream"] != "Formats/Latest":
            continue
        m = r["model"]
        d = load(m, "Formats/Latest")
        sd = strip_periodic(d)
        dec = zlib.decompressobj(16 + zlib.MAX_WBITS)
        out = dec.decompress(sd)
        out += dec.flush()
        gz_end = len(sd) - len(dec.unused_data)
        rem = sd[gz_end:]
        lz = 0
        while lz < len(rem) and rem[lz] == 0:
            lz += 1
        nz = len(rem) - lz
        # Also check last bytes of raw `d` if `len(d) % STRIDE == 0` or nonzero
        # Check if rem[lz:] has byte[0] or byte[-1] patterns
        print(f"  {m:28s} raw={len(d):7d} units={len(d)//STRIDE} tail={len(d)%STRIDE:5d} sd={len(sd):7d} gz_end={gz_end:7d} rem={len(rem):3d} lead0={lz:3d} nz={nz:3d} nz_head={rem[lz:lz+4].hex(' '):11s} nz_tail={rem[-2:].hex(' ') if nz else 'NONE'}")

print("\n=== WAIT: Check nz in ALL Global/* streams (min/max, lead0, raw_len, gz_end) ===")
with open(MANIFEST, newline="") as f:
    rows = []
    for r in csv.DictReader(f, delimiter="\t"):
        if not r["stream"].startswith("Global/"):
            continue
        m, st = r["model"], r["stream"]
        d = load(m, st)
        sd = strip_periodic(d) if len(d) > KEEP else d
        dec = zlib.decompressobj(16 + zlib.MAX_WBITS)
        out = dec.decompress(sd[8:])
        out += dec.flush()
        gz_end = 8 + len(sd[8:]) - len(dec.unused_data)
        rem = sd[gz_end:]
        lz = 0
        while lz < len(rem) and rem[lz] == 0:
            lz += 1
        nz = len(rem) - lz
        rows.append((st, m, len(d), len(d)//STRIDE, len(d)%STRIDE, gz_end, len(rem), lz, nz, rem[lz:lz+4].hex(" "), rem[-2:].hex(" ") if nz else "NONE"))

for st in sorted({x[0] for x in rows}):
    sub = [x for x in rows if x[0] == st]
    rems = [x[6] for x in sub]
    lzs = [x[7] for x in sub]
    nzs = [x[8] for x in sub]
    print(f"  {st:30s} rem=[{min(rems)}..{max(rems)}] lead0=[{min(lzs)}..{max(lzs)}] nz=[{min(nzs)}..{max(nzs)}]")
    for x in sub:
        if x[2] > 60000 or x[6] > 200 or x[8] > 200:
            print(f"    {x[1]:28s} raw={x[2]:7d} u={x[3]} tail={x[4]:5d} rem={x[6]:4d} lead0={x[7]:3d} nz={x[8]:3d} nz_h={x[9]:11s} nz_t={x[10]}")

print("\n=== WAIT: Check Partitions/<n> trailer after last valid gzip member ===")
def check_partition_end(m, st):
    d = load(m, st)
    sd = strip_periodic(d) if len(d) > KEEP else d
    # Find ALL valid gzip members in sd with flg=0, os=0x0b
    pos = 44
    last_end = 0
    count = 0
    gaps_between = set()
    prev_end = 44
    while pos < len(sd):
        if sd[pos:pos+3] == b"\x1f\x8b\x08" and sd[pos+3] == 0 and sd[pos+9] == 0x0b:
            dec = zlib.decompressobj(16 + zlib.MAX_WBITS)
            try:
                out = dec.decompress(sd[pos:])
                out += dec.flush()
                if dec.eof:
                    cons = len(sd[pos:]) - len(dec.unused_data)
                    if count > 0:
                        gaps_between.add(pos - prev_end)
                    prev_end = pos + cons
                    last_end = prev_end
                    count += 1
                    pos = prev_end
                    continue
            except zlib.error:
                pass
        pos += 1
    rem = sd[last_end:]
    print(f"  {m:28s} {st:14s} raw={len(d):7d} sd={len(sd):7d} members={count:3d} last_end={last_end:7d} rem={len(rem):4d} gaps_sizes_sample={sorted(gaps_between)[:8]}")
    if rem:
        print(f"    rem[:48]={rem[:48].hex(' ')}")
        print(f"    rem[-32:]={rem[-32:].hex(' ')}")

for m, st in [
    ("rac_basic_sample_family-2016", "Partitions/58"),
    ("rac_basic_sample_family-2017", "Partitions/60"),
    ("racbasicsamplefamily-2024", "Partitions/67"),
    ("Revit_IFC5_Einhoven", "Partitions/0"),
    ("Revit_IFC5_Einhoven", "Partitions/5"),
    ("Revit_IFC5_Einhoven", "Partitions/6"),
    ("RE1-Architecture", "Partitions/80"),
    ("rst2023", "Partitions/20"),
    ("rstbasic2024", "Partitions/21"),
]:
    check_partition_end(m, st)

print("\n=== WAIT: Check relationship between raw byte length and compressed/uncompressed length in 2016/2017 Formats/Latest! ===")
# Check if `rem` in 2016..2026 has ANY correlation with `d[gz_end:]`!
for m in ["rac_basic_sample_family-2016", "rac_basic_sample_family-2017", "rac_basic_sample_family-2018"]:
    d = load(m, "Formats/Latest")
    print(f"\n  {m}: len={len(d)} (0x{len(d):x})")
    sd = strip_periodic(d)
    dec = zlib.decompressobj(16 + zlib.MAX_WBITS)
    dec.decompress(sd)
    gz_end = len(sd) - len(dec.unused_data)
    print(f"    gz_end={gz_end}, sd_len={len(sd)}, rem={len(sd)-gz_end}")
    # Check 0x10000 / 0x20000 / 0x100 / etc.
    print(f"    len%65536={len(d)%65536}, gz_end%64896={gz_end%64896}, rem+353={(len(sd)-gz_end)+353}")
    if m == "rac_basic_sample_family-2017":
        # Wait: in 2017, what is `rem` in `sd`? 451 zeros!
        # Wait: is `sd[gz_end:gz_end+451]` ALL zero?
        print(f"    all zero in 2017 sd[gz_end:]? {all(b == 0 for b in sd[gz_end:])}")
        # Wait: is `d[130145:130498]` truly a 353-byte gap, OR could it be the `nz` blob of 2017?!
        # Wait!! Check `nz` in `2016` (328), `2018` (90), `2019` (91), `2020` (91), `2021` (90), `2022` (105), `2023` (124), `2024` (144), `2025` (167), `2026` (190)!
        # WAIT!! LOOK AT 2016 (rem=802, nz=328), 2017 (rem=451+353=804, nz=353!), 2018 (rem=91, nz=90)!
        # WAIT A SECOND!
        # Look at `2017`: `gap 1` ends in `0x01`, whereas `2016` ends in `0x06`, `2018` ends in `0x17`!
        # AND ALL 334 OTHER gaps end in `0x00` or `0x01`!
        # Wait: why would `2017` gap 1 end in `0x01` (matching ALL 334 gaps!) AND NOT start with `00 x0`?!
        # Check `byte[0..2]` of `2017` gap 1 vs `sd[gz_end:]`!
        print(f"    Wait: check if 2017 gap1 bytes 0..15 match anything; 2017 gap1[0..32]: {d[130145:130177].hex(' ')}")
        print(f"    2017 gap1[-16:]: {d[-16:].hex(' ')}")
