#!/usr/bin/env python3
"""Compute exact summary counts for FINDINGS.md and verify every number."""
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

def count_members(data):
    ok = bad = 0
    err_types = {}
    pos = 0
    while True:
        i = data.find(b"\x1f\x8b\x08", pos)
        if i == -1:
            break
        d = zlib.decompressobj(16 + zlib.MAX_WBITS)
        try:
            out = d.decompress(data[i:])
            out += d.flush()
            if d.eof:
                ok += 1
            else:
                bad += 1
                err_types["truncated"] = err_types.get("truncated", 0) + 1
        except zlib.error as e:
            bad += 1
            msg = str(e).split(": ")[-1]
            err_types[msg] = err_types.get(msg, 0) + 1
        pos = i + 1
    return ok, bad, err_types

def main():
    total_raw_ok = total_raw_bad = total_str_ok = total_str_bad = 0
    total_streams_gt = 0
    total_streams_raw_bad = 0
    total_err_types = {}
    total_gaps = 0
    total_int_gaps = 0
    total_end_gaps = 0
    max_gaps_stream = (0, "")
    part_streams_crossing = 0
    part_members_crossing = 0
    part_raw_bad_detail = []

    with open(MANIFEST, newline="") as f:
        rows = list(csv.DictReader(f, delimiter="\t"))

    models = sorted({r["model"] for r in rows})
    print(f"Models ({len(models)}): {models}")
    print(f"Total streams: {len(rows)}")

    # Count gzip streams with > 64896
    for r in rows:
        m, st = r["model"], r["stream"]
        d = load(m, st)
        if st == "Formats/Latest" or st.startswith("Global/") or st.startswith("Partitions/") or st == "Contents":
            rok, rbad, rerrs = count_members(d)
            sd = strip_periodic(d) if len(d) > KEEP else d
            sok, sbad, serrs = count_members(sd) if len(d) > KEEP else (rok, rbad, rerrs)
            total_raw_ok += rok
            total_raw_bad += rbad
            total_str_ok += sok
            total_str_bad += sbad
            for k, v in rerrs.items():
                total_err_types[k] = total_err_types.get(k, 0) + v
            if rbad:
                total_streams_raw_bad += 1
            assert sbad == 0, (m, st, sbad, serrs)
            if len(d) > KEEP:
                total_streams_gt += 1
                ngaps = (len(d) + STRIDE - 1 - KEEP) // STRIDE
                # exact count of gaps starting before len(d)
                g_cnt = 0
                for idx in range(len(d) // STRIDE + 1):
                    off = idx * STRIDE + KEEP
                    if off >= len(d):
                        break
                    g_cnt += 1
                    total_gaps += 1
                    if off + SKIP == len(d):
                        total_end_gaps += 1
                    else:
                        total_int_gaps += 1
                if g_cnt > max_gaps_stream[0]:
                    max_gaps_stream = (g_cnt, f"{m}/{st} ({len(d)} bytes)")
                # Check members crossing a gap in Partitions/<n>
                if st.startswith("Partitions/"):
                    part_raw_bad_detail.append((m, st, len(d), g_cnt, rok, rbad, sok))
                    # Count members in stripped that span a KEEP boundary
                    pos = 0
                    cr = 0
                    while True:
                        i = sd.find(b"\x1f\x8b\x08", pos)
                        if i == -1:
                            break
                        dec = zlib.decompressobj(16 + zlib.MAX_WBITS)
                        dec.decompress(sd[i:])
                        cons = len(sd[i:]) - len(dec.unused_data)
                        end = i + cons
                        if (i // KEEP) != ((end - 1) // KEEP):
                            cr += 1
                        pos = end
                    part_members_crossing += cr
                    if cr:
                        part_streams_crossing += 1

    print(f"Streams > {KEEP} bytes: {total_streams_gt}")
    print(f"Streams with raw failures: {total_streams_raw_bad}")
    print(f"Total gzip members: raw={total_raw_ok} ok / {total_raw_bad} bad; stripped={total_str_ok} ok / {total_str_bad} bad")
    print(f"Raw error breakdown: {total_err_types}")
    print(f"Total gaps: {total_gaps} (interior={total_int_gaps}, end={total_end_gaps})")
    print(f"Most gaps in one stream: {max_gaps_stream}")
    print(f"Partitions streams > {KEEP}: {len(part_raw_bad_detail)}, streams with crossing members: {part_streams_crossing}, total crossing members: {part_members_crossing}")
    # Verify total_raw_bad == part_members_crossing + 15 + 3 + 1 + 4
    print(f"Note: raw bad in Partitions = {sum(x[5] for x in part_raw_bad_detail)} vs crossing members = {part_members_crossing}")

    # Check if ANY member starts at offset `i` in `Partitions` where `i` is near a boundary (WAIT: inside raw data, could a member NOT cross a gap yet have its trailer after a gap? Our `(i // KEEP) != ((end - 1) // KEEP)` catches that exact condition!)
    # Check raw Partitions/<n> min/max sizes, and how many streams <= KEEP!
    all_p = [(r["model"], r["stream"], int(r["bytes"])) for r in rows if r["stream"].startswith("Partitions/")]
    le_p = [x for x in all_p if x[2] <= KEEP]
    print(f"Partitions <= {KEEP}: {len(le_p)} streams, sizes={[x[2] for x in sorted(le_p, key=lambda z: z[2])]}")

    # Also print exact min/max of stripped sizes for streams > KEEP!
    # Check if any stream has len in [64700..65300]
    near = [(r["model"], r["stream"], int(r["bytes"])) for r in rows if 62000 <= int(r["bytes"]) <= 73000]
    print(f"Streams in [62000..73000]: {sorted(near, key=lambda x: x[2])}")

    # Print exact error on each of the 15 Formats/Latest + 8 Global/* failing streams
    print("\nGlobal/* and Formats/Latest failing stream error types:")
    for r in rows:
        m, st = r["model"], r["stream"]
        if (st == "Formats/Latest" or st.startswith("Global/")) and int(r["bytes"]) > KEEP:
            d = load(m, st)
            rok, rbad, rerrs = count_members(d)
            print(f"  {st:26s} {m:28s} {int(r['bytes']):7d}  {rerrs}")

if __name__ == "__main__":
    main()
