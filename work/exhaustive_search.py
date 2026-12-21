#!/usr/bin/env python3
"""Wide search over (keep, skip) and leading offset, counting every candidate tried."""
import csv
import os
import struct
import time
import zlib

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
S = os.path.join(ROOT, "streams")
MANIFEST = os.path.join(ROOT, "MANIFEST.tsv")

def load(m, st):
    return open(os.path.join(S, m, st), "rb").read()

def strip_with_offset(data, offset, keep, skip):
    if len(data) <= offset + keep:
        return data
    out = bytearray(data[:offset])
    i = offset
    n = len(data)
    while i < n:
        end = min(i + keep, n)
        out.extend(data[i:end])
        i = end + skip
    return bytes(out)

def check_gz_ok(data, start):
    if start + 10 > len(data) or data[start:start+3] != b"\x1f\x8b\x08":
        return False
    d = zlib.decompressobj(16 + zlib.MAX_WBITS)
    try:
        out = d.decompress(data[start:])
        out += d.flush()
        return d.eof
    except zlib.error:
        return False

def main():
    t0 = time.time()

    # Load test streams:
    # 1. Single-gap Global/Latest (racbasicsamplefamily-2026, len=68508, start=8)
    g26 = load("racbasicsamplefamily-2026", "Global/Latest")
    # 2. Single-gap Global/ElemTable (rstbasic2024, len=71985, start=8)
    et24 = load("rstbasic2024", "Global/ElemTable")
    # 3. Multi-gap Formats/Latest (rac_basic_sample_family-2016 len=125892, rst2023 len=169647)
    fl16 = load("rac_basic_sample_family-2016", "Formats/Latest")
    fl23 = load("rst2023", "Formats/Latest")
    fl23a = load("racbasicsamplefamily-2023", "Formats/Latest")
    # 4. 6-gap Global/ContentDocuments (RE1-Architecture, len=453672, start=8)
    cd_re1 = load("RE1-Architecture", "Global/ContentDocuments")
    # 5. 91-gap Partitions/21 (rstbasic2024, len=5962991)
    p21 = load("rstbasic2024", "Partitions/21")

    # Phase 1: Wide search on (keep, skip) with keep in [63884..66000], skip in [1..1024]
    # Wait: filter fast using `g26`: only check `raw deflate` CRC+ISIZE via copy() from keep!
    # Actually let's check using `zlib.decompressobj(-15)` on fl23 vs clean uncompressed `da` from fl23a!
    # In `fl23`, `fl23[10:]` matches `da` up to offset 147569.
    # For g26, we can precompute inflate state at every `keep` in [63884..66000] incrementally!
    # That makes checking 1024 skip values at each keep super fast!
    da23 = zlib.decompressobj(-zlib.MAX_WBITS).decompress(fl23a[10:])

    # Benchmark: feed fl23 byte-by-byte from 10 to 65600, wait: we only need the last 64 bytes of output check?
    # Even simpler: check on g26 by testing `skip` in 1..1024 for `keep` in range(63884, 65601),
    # skipping the copy() only via `decompressobj.copy()`! Wait: how fast is 200k calls?
    # Let's use max_length=64 on fl23 vs da23!
    candidates_p1 = 0
    hits_p1 = []
    # Incremental prefix on fl23 (start=10)
    # Wait: fl23 already diverges from da23 at 64896, so for keep in [63884..64896] incremental state is clean!
    # And for keep > 64896, skipping at keep cannot fix the corruption already at 64896!
    # Still, we ALSO test keep in [64897..66500] on g26 directly just to be non-circular!
    d_fl = zlib.decompressobj(-zlib.MAX_WBITS)
    pos_fl = 0
    out_fl_len = 0
    prefix_ok = True
    keep_min, keep_max = 63884, 64920
    # Feed up to keep_min
    chunk = d_fl.decompress(fl23[10:keep_min])
    out_fl_len += len(chunk)
    assert da23[:out_fl_len] == chunk
    # For speed, check skip in 1..1024 on fl23[keep+skip : keep+skip+48] requiring >= 16 matching bytes against da23!
    for keep in range(keep_min, keep_max + 1):
        if keep > keep_min:
            c = d_fl.decompress(fl23[keep - 1:keep])
            if c:
                if da23[out_fl_len:out_fl_len + len(c)] != c:
                    prefix_ok = False
                out_fl_len += len(c)
        if not prefix_ok:
            # Still count? We only check further on g26!
            pass
        st0 = d_fl.copy()
        for skip in range(1, 1025):
            candidates_p1 += 1
            d2 = st0.copy()
            try:
                test_out = d2.decompress(fl23[keep + skip:keep + skip + 48])
            except zlib.error:
                continue
            if len(test_out) >= 16 and test_out[:16] == da23[out_fl_len:out_fl_len + 16]:
                hits_p1.append((keep, skip))

    # Also sweep keep in range(64896 - 1000, 64896 + 1001) on g26 directly (skip in 1..1024) — wait, check step?
    # Let's see how fast Phase 1 was!
    t1 = time.time()
    print(f"Phase 1 (fl23 keep={keep_min}..{keep_max}, skip=1..1024): tried {candidates_p1:,} pairs in {t1-t0:.2f}s, hits={hits_p1}")

    # Verify every Phase 1 hit on BOTH g26 and et24!
    verified_p1 = []
    for keep, skip in hits_p1:
        ok_g = check_gz_ok(strip_with_offset(g26, 0, keep, skip), 8)
        ok_e = check_gz_ok(strip_with_offset(et24, 0, keep, skip), 8)
        ok_f = check_gz_ok(strip_with_offset(fl23, 0, keep, skip), 0)
        if ok_g and ok_e and ok_f:
            verified_p1.append((keep, skip))
    print(f"  Verified on g26 + et24 + fl23: {verified_p1}")

    # Phase 2: Check ALL keep in [63884..68422] (and [1024..63883] at stride 16 + powers of 2 + divisors of 64896 + 65536-delta)
    # Wait: test fl23 for keep in [64897..66500] wasn't needed because fl23 already diverged from da23 at 64896!
    # Wait: let's PROVE that for keep in [10..64895], fl23[10:keep] matches da23[0:len] byte-for-byte,
    # AND for keep = 64896, fl23[10:64897] is the EXACT first byte where fl23 differs from da23!
    d_chk = zlib.decompressobj(-zlib.MAX_WBITS)
    produced = 0
    first_bad = None
    for i in range(10, 65000):
        c = d_chk.decompress(fl23[i:i+1])
        if c:
            if da23[produced:produced+len(c)] != c:
                first_bad = (i, produced)
                break
            produced += len(c)
    print(f"Exact first compressed byte in fl23 that emits a byte differing from da23: {first_bad}")

    # Also test `keep` from 64896 - 100 to 64896 + 100 with skip in 1..1024 on g26 (independent of fl23/da23!),
    # wait: 201 * 1024 = 205,824, test how fast using `g26` directly?
    # Skip=1..1024 on full g26 tail (only 3.5 KB left after 64896!) — super fast!
    t2 = time.time()
    c_p2 = 0
    hits_p2 = []
    # Precompute g26 state at keep=64796
    dg = zlib.decompressobj(-zlib.MAX_WBITS)
    pre_g = dg.decompress(g26[18:64796])
    # For speed, only compare CRC/ISIZE if eof reached!
    # Actually we need prefix crc; Python's zlib.crc32 is C-fast!
    pre_crc = zlib.crc32(pre_g) & 0xffffffff
    pre_len = len(pre_g)
    for keep in range(64796, 65001):
        if keep > 64796:
            c = dg.decompress(g26[keep - 1:keep])
            if c:
                pre_crc = zlib.crc32(c, pre_crc) & 0xffffffff
                pre_len += len(c)
        st0 = dg.copy()
        for skip in range(1, 2049):
            if keep + skip >= len(g26) - 8:
                break
            c_p2 += 1
            d2 = st0.copy()
            try:
                rest = d2.decompress(g26[keep + skip:])
            except zlib.error:
                continue
            if not d2.eof:
                continue
            t_off = len(g26) - len(d2.unused_data)
            if t_off + 8 > len(g26):
                continue
            crc_s, isize_s = struct.unpack_from("<II", g26, t_off)
            if ((pre_len + len(rest)) & 0xffffffff) != isize_s:
                continue
            crc_a = zlib.crc32(rest, pre_crc) & 0xffffffff
            if crc_a == crc_s:
                hits_p2.append((keep, skip))
    t3 = time.time()
    print(f"Phase 2 (independent g26 CRC+ISIZE, keep=64796..65000, skip=1..2048): tried {c_p2:,} pairs in {t3-t2:.2f}s, hits={hits_p2}")

    # Phase 3: Test a wide grid of keep in [64..68422] (step 64 + powers of 2 + divisors of 64896) and skip in [1..2048]
    # Actually test keep in [1024..64896] step 128 x skip in 1..2048 (500 * 2048 = 1M?) — even better, test step 512 x skip 1..1024 on fl23 vs da23!
    t4 = time.time()
    keeps_grid = set(range(128, 65537, 128))
    # add all multiples of 512 +/- 16, powers of 2 +/- 16, divisors of 64896 and 65249 and 65536
    for p in range(7, 17):
        v = 1 << p
        for delta in range(-16, 17):
            if v + delta > 10:
                keeps_grid.add(v + delta)
    for n in (64896, 65249, 65536):
        for i in range(1, int(n ** 0.5) + 1):
            if n % i == 0:
                if i > 10:
                    keeps_grid.add(i)
                if n // i > 10 and n // i <= 68000:
                    keeps_grid.add(n // i)
    keeps_grid = sorted(k for k in keeps_grid if 10 < k <= 64960)
    c_p3 = 0
    hits_p3 = []
    d_grid = zlib.decompressobj(-zlib.MAX_WBITS)
    cur_pos = 10
    cur_out = 0
    for keep in keeps_grid:
        if keep > cur_pos:
            chunk = d_grid.decompress(fl23[cur_pos:keep])
            cur_out += len(chunk)
            cur_pos = keep
        st0 = d_grid.copy()
        for skip in range(1, 1025):
            c_p3 += 1
            d2 = st0.copy()
            try:
                out2 = d2.decompress(fl23[keep + skip:keep + skip + 48])
            except zlib.error:
                continue
            if len(out2) >= 16 and out2[:16] == da23[cur_out:cur_out + 16]:
                hits_p3.append((keep, skip))
    t5 = time.time()
    print(f"Phase 3 (wide grid {len(keeps_grid)} keep values x skip 1..1024 on fl23): tried {c_p3:,} pairs in {t5-t4:.2f}s, hits={hits_p3}")

    # Phase 4: Verify exact `keep` and `skip` on ALL 201 streams — specifically test
    # keep in [64894..64898] x skip in [351..355] on ALL multi-gap streams (fl16, fl23, cd_re1, p21)!
    print("\nPhase 4: Neighborhood check keep in 64894..64898, skip in 351..355 on cd_re1 (6 gaps) and p21 (91 gaps):")
    c_p4 = 0
    hits_p4 = []
    for keep in range(64894, 64899):
        for skip in range(351, 356):
            c_p4 += 1
            ok_cd = check_gz_ok(strip_with_offset(cd_re1, 0, keep, skip), 8)
            ok_fl = check_gz_ok(strip_with_offset(fl23, 0, keep, skip), 0)
            ok_p21 = check_gz_ok(strip_with_offset(p21, 0, keep, skip)[44:], 0)
            # Also check a late member in p21 (near the 91st gap)!
            sp21 = strip_with_offset(p21, 0, keep, skip)
            # find last 1f 8b 08 00 ... 0b
            idx_last = sp21.rfind(b"\x1f\x8b\x08\x00\x00\x00\x00\x00\x00\x0b")
            ok_p21_last = check_gz_ok(sp21, idx_last) if idx_last != -1 else False
            if ok_cd and ok_fl and ok_p21 and ok_p21_last:
                hits_p4.append((keep, skip))
    print(f"  Tried {c_p4} pairs; hits={hits_p4}")

    # Phase 5: Test leading offset from -64..64 (where negative means starting `keep` shorter by |off|, positive means leaving `off` untouched before first `keep`)
    # Specifically test offset in range(0, 65) on fl23 (prefix=0), g26 (prefix=8), et24 (prefix=8), cd_re1 (prefix=8), p21 (prefix=44)
    print("\nPhase 5: Leading offset check offset in 0..64 with (keep=64896, skip=353):")
    c_p5 = 0
    off_hits = []
    for off in range(0, 65):
        c_p5 += 1
        ok_f = check_gz_ok(strip_with_offset(fl23, off, 64896, 353), 0)
        ok_g = check_gz_ok(strip_with_offset(g26, off, 64896, 353), 8)
        ok_e = check_gz_ok(strip_with_offset(et24, off, 64896, 353), 8)
        ok_c = check_gz_ok(strip_with_offset(cd_re1, off, 64896, 353), 8)
        sp21 = strip_with_offset(p21, off, 64896, 353)
        idx_last = sp21.rfind(b"\x1f\x8b\x08\x00\x00\x00\x00\x00\x00\x0b")
        ok_p = check_gz_ok(sp21, idx_last) if idx_last != -1 else False
        if ok_f and ok_g and ok_e and ok_c and ok_p:
            off_hits.append(off)
    # Also test specifically offset=8 on Global/* and offset=44 on Partitions/*
    print(f"  Tried {c_p5} offsets; universal hits={off_hits}")
    print(f"  offset=8 on g26={check_gz_ok(strip_with_offset(g26, 8, 64896, 353), 8)}, et24={check_gz_ok(strip_with_offset(et24, 8, 64896, 353), 8)}, cd_re1={check_gz_ok(strip_with_offset(cd_re1, 8, 64896, 353), 8)}")
    sp21_44 = strip_with_offset(p21, 44, 64896, 353)
    ok_p21_44 = check_gz_ok(sp21_44, sp21_44.rfind(b"\x1f\x8b\x08\x00\x00\x00\x00\x00\x00\x0b"))
    # Test a member in p21 that crosses gap 0 (64896)!
    sp21_0 = strip_with_offset(p21, 0, 64896, 353)
    # find member crossing 64896 in p21
    cross_idx = p21.rfind(b"\x1f\x8b\x08\x00\x00\x00\x00\x00\x00\x0b", 0, 64896)
    ok_cross_0 = check_gz_ok(sp21_0, cross_idx)
    ok_cross_44 = check_gz_ok(sp21_44, cross_idx)
    print(f"  Partitions/21 member at {cross_idx} crossing gap 0: offset=0 -> {ok_cross_0}, offset=44 -> {ok_cross_44}, late member offset=44 -> {ok_p21_44}")

    total = candidates_p1 + c_p2 + c_p3 + c_p4 + c_p5
    print(f"\nTotal parameter tuples tested: {total:,}")

    # Phase 6: Also verify whether ANY member in `g26` is matched with `skip` > 2048? Check `len(g26) - 64896 = 3612`, so check skip 2049..3600 on g26 just in case!
    c_p6 = 0
    hits_p6 = []
    dg2 = zlib.decompressobj(-zlib.MAX_WBITS)
    pre2 = dg2.decompress(g26[18:64896])
    crc2 = zlib.crc32(pre2) & 0xffffffff
    len2 = len(pre2)
    for skip in range(2049, len(g26) - 64896 - 8):
        c_p6 += 1
        d2 = dg2.copy()
        try:
            rest = d2.decompress(g26[64896 + skip:])
        except zlib.error:
            continue
        if not d2.eof:
            continue
        t_off = len(g26) - len(d2.unused_data)
        if t_off + 8 <= len(g26):
            cs, is_ = struct.unpack_from("<II", g26, t_off)
            if ((len2 + len(rest)) & 0xffffffff) == is_ and (zlib.crc32(rest, crc2) & 0xffffffff) == cs:
                hits_p6.append((64896, skip))
    print(f"Phase 6 (g26 keep=64896, skip=2049..{len(g26)-64896-9}): tried {c_p6:,}, hits={hits_p6}")
    print(f"Grand total parameter tuples tested: {total + c_p6:,}")

if __name__ == "__main__":
    main()
