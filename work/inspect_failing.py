#!/usr/bin/env python3
"""Inspect raw deflate behavior of every failing gzip stream."""
import csv
import os
import struct
import zlib

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
STREAMS_DIR = os.path.join(ROOT, "streams")
MANIFEST = os.path.join(ROOT, "MANIFEST.tsv")

def main():
    rows = []
    with open(MANIFEST, newline="") as f:
        for r in csv.DictReader(f, delimiter="\t"):
            st = r["stream"]
            if not (st == "Formats/Latest" or st.startswith("Global/")):
                continue
            d = open(os.path.join(STREAMS_DIR, r["model"], st), "rb").read()
            start = 0 if st == "Formats/Latest" else 8
            if d[start:start+3] != b"\x1f\x8b\x08":
                continue
            dec = zlib.decompressobj(-zlib.MAX_WBITS)
            try:
                out = dec.decompress(d[start+10:])
                out += dec.flush()
                consumed = len(d[start+10:]) - len(dec.unused_data)
                t_off = start + 10 + consumed
                if t_off + 8 <= len(d):
                    crc_s, isize_s = struct.unpack_from("<II", d, t_off)
                else:
                    crc_s, isize_s = 0, 0
                crc_a = zlib.crc32(out) & 0xffffffff
                isize_a = len(out) & 0xffffffff
                if crc_a != crc_s or isize_a != isize_s or not dec.eof:
                    rows.append((st, r["model"], len(d), start, consumed, t_off, len(d)-t_off, isize_a, isize_s, isize_a-isize_s, d[t_off-8:t_off+16].hex(" "), "EOF" if dec.eof else "NOEOF"))
            except zlib.error as e:
                rows.append((st, r["model"], len(d), start, -1, -1, -1, -1, -1, 0, str(e), "ERR"))

    for row in sorted(rows, key=lambda x: x[2]):
        st, model, sz, start, cons, t_off, rem, ia, is_, diff, info, flag = row
        print(f"{st:26s} {model:28s} sz={sz:7d} st={start} t_off={t_off:7d} rem={rem:5d} isize_a={ia:8d} isize_s={is_:8d} diff={diff:7d} {flag:5s} {info}")

if __name__ == "__main__":
    main()
