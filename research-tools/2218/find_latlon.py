"""#2218 step 1 scout: where a Revit file holds its site's latitude and longitude.
Inflates every CFB stream (Revit's truncated gzip: 10-byte header, raw DEFLATE, several members per
Partitions/NN stream found by the gzip magic) and lists every little-endian f64 within TOL of the
expected latitude and longitude, in degrees and in radians. Usage: find_latlon.py FILE LAT_DEG LON_DEG"""
import math, struct, sys, zlib
import os
import olefile
import numpy as np
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from rvtstream import stream_members, paged, strip

TOL = 2e-5

def members(raw):
    out, at = [], 0
    while True:
        i = raw.find(b"\x1f\x8b\x08", at)
        if i < 0:
            break
        d = zlib.decompressobj(-15)
        try:
            data = d.decompress(raw[i + 10:])
        except zlib.error:
            at = i + 1
            continue
        out.append((i, data))
        used = len(raw[i + 10:]) - len(d.unused_data)
        at = i + 10 + max(used, 1)
    return out

path, lat, lon = sys.argv[1], float(sys.argv[2]), float(sys.argv[3])
targets = {"lat deg": lat, "lon deg": lon, "lat rad": math.radians(lat), "lon rad": math.radians(lon)}
ole = olefile.OleFileIO(path)
for entry in ole.listdir(streams=True):
    name = "/".join(entry)
    raw = ole.openstream(entry).read()
    blobs = [("raw", 0, raw)] + [("inflated", off, data) for off, data in stream_members(ole, name)]
    for kind, off, data in blobs:
        for align in range(8):
            n = (len(data) - align) // 8
            if n <= 0:
                continue
            arr = np.frombuffer(data, dtype="<f8", count=n, offset=align)
            for label, want in targets.items():
                tol = TOL * (1 if "rad" in label else 57.3)
                with np.errstate(invalid="ignore"):
                    hits = np.nonzero(np.abs(arr - want) < tol)[0]
                for h in hits:
                    pos = align + 8 * int(h)
                    print(f"{name} [{kind} member@{off}] +0x{pos:x}: {label} {float(arr[h])!r}")
