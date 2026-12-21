#!/usr/bin/env python3
"""Initial survey of all streams in MANIFEST.tsv."""
import csv
import hashlib
import os
import struct
import zlib
from collections import defaultdict

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
STREAMS_DIR = os.path.join(ROOT, "streams")
MANIFEST = os.path.join(ROOT, "MANIFEST.tsv")

def stream_kind(name):
    parts = name.split("/")
    if len(parts) == 2 and parts[0] == "Partitions" and parts[1].isdigit():
        return "Partitions/<n>"
    return name

def main():
    manifest_rows = []
    with open(MANIFEST, newline="") as f:
        reader = csv.DictReader(f, delimiter="\t")
        for row in reader:
            manifest_rows.append(row)

    disk_files = set()
    for dirpath, _, filenames in os.walk(STREAMS_DIR):
        for fn in filenames:
            rel = os.path.relpath(os.path.join(dirpath, fn), STREAMS_DIR)
            disk_files.add(rel)

    manifest_files = {f"{r['model']}/{r['stream']}" for r in manifest_rows}
    print(f"Manifest entries: {len(manifest_rows)}, Disk files: {len(disk_files)}")
    if disk_files != manifest_files:
        print("MISMATCH!")
        print("  Only on disk:", sorted(disk_files - manifest_files))
        print("  Only in manifest:", sorted(manifest_files - disk_files))

    by_kind = defaultdict(list)
    for r in manifest_rows:
        path = os.path.join(STREAMS_DIR, r["model"], r["stream"])
        data = open(path, "rb").read()
        sha = hashlib.sha256(data).hexdigest()
        assert len(data) == int(r["bytes"]), (path, len(data), r["bytes"])
        assert sha == r["sha256"], (path, sha, r["sha256"])

        kind = stream_kind(r["stream"])
        gz_pos = data.find(b"\x1f\x8b\x08")
        gz_all = []
        start = 0
        while True:
            i = data.find(b"\x1f\x8b\x08", start)
            if i == -1:
                break
            gz_all.append(i)
            start = i + 1

        # Try inflating from first gzip header straight
        inflate_ok = False
        inflate_err = None
        trailer_ok = False
        consumed = 0
        if gz_pos != -1 and gz_pos < 64:
            try:
                d = zlib.decompressobj(16 + zlib.MAX_WBITS)
                out = d.decompress(data[gz_pos:])
                out += d.flush()
                consumed = len(data[gz_pos:]) - len(d.unused_data)
                inflate_ok = d.eof
                trailer_ok = d.eof  # zlib checks CRC & ISIZE automatically when eof is reached
                if not d.eof:
                    inflate_err = f"truncated (out={len(out)}, consumed={consumed}, rem={len(data)-gz_pos-consumed})"
            except zlib.error as e:
                inflate_err = str(e)

        by_kind[kind].append({
            "model": r["model"],
            "stream": r["stream"],
            "size": len(data),
            "head": data[:24].hex(" "),
            "gz_pos": gz_pos,
            "gz_count": len(gz_all),
            "inflate_ok": inflate_ok,
            "inflate_err": inflate_err,
            "consumed": consumed,
            "data": data,
        })

    print("All SHA-256 and byte sizes verified against MANIFEST.tsv.\n")
    print(f"{'Kind':32s} {'N':>3s} {'Min':>9s} {'Max':>9s} {'GZpos':>12s} {'OK':>3s} {'Fail':>4s}")
    for kind in sorted(by_kind):
        rows = by_kind[kind]
        sizes = [r["size"] for r in rows]
        gzpos = sorted({r["gz_pos"] for r in rows})
        ok = sum(1 for r in rows if r["inflate_ok"])
        fail = sum(1 for r in rows if not r["inflate_ok"] and r["gz_pos"] != -1 and r["gz_pos"] < 64)
        print(f"{kind:32s} {len(rows):3d} {min(sizes):9d} {max(sizes):9d} {str(gzpos):>12s} {ok:3d} {fail:4d}")

    print("\n--- Streams with gzip header in first 64 bytes: failures and sample heads ---")
    for kind in sorted(by_kind):
        rows = by_kind[kind]
        print(f"\n[{kind}]")
        for r in sorted(rows, key=lambda x: x["size"]):
            if r["gz_pos"] != -1 and r["gz_pos"] < 64:
                status = f"OK(end={r['gz_pos']+r['consumed']}/{r['size']})" if r["inflate_ok"] else f"FAIL({r['inflate_err']})"
                if not r["inflate_ok"] or r["size"] > 10000:
                    print(f"  {r['model']:28s} {r['stream']:30s} size={r['size']:8d} gz@{r['gz_pos']} {status}")
            else:
                if r["size"] == min(x["size"] for x in rows) or r["size"] == max(x["size"] for x in rows):
                    print(f"  {r['model']:28s} {r['stream']:30s} size={r['size']:8d} no_gz head={r['head']}")

    print("\n--- Checking exact 1f 8b 08 occurrences in non-gz streams too ---")
    for kind in sorted(by_kind):
        rows = by_kind[kind]
        if all(r["gz_pos"] == -1 or r["gz_pos"] >= 64 for r in rows):
            any_gz = [r for r in rows if r["gz_pos"] != -1]
            if any_gz:
                print(f"  {kind}: {len(any_gz)} streams have 1f 8b 08 later: {[(r['model'], r['gz_pos'], r['size']) for r in any_gz]}")

if __name__ == "__main__":
    main()
