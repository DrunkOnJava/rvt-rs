"""#2218: in every partition of a .rvt (read as the crate reads it: page checksums cut, members inflated and joined),
the adjacent f64 pair whose radians, cut to (d, m, s, millionths), equal the IFC's IfcSite RefLatitude and
RefLongitude; the 16 bytes before it and the 56 after it as hex; the partition's leading record chain (RE-35 form);
and any record of that form, starting within 2 MiB before the pair, whose body spans it.
Usage: site_row.py RVT IFC"""
import math, os, re, struct, sys
import numpy as np
import olefile
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from rvtstream import partition

rvt, ifc = sys.argv[1], sys.argv[2]
text = open(ifc, encoding="utf-8", errors="replace").read()
want = [tuple(int(x) for x in t) for t in re.findall(r"\((-?\d+),(-?\d+),(-?\d+),(-?\d+)\)", re.search(r"IFCSITE\((.*?)\);", text).group(1))][:2]

def dms(r):
    d = math.degrees(r); s = -1 if d < 0 else 1; d = abs(d); D = int(d); m = (d - D) * 60; M = int(m); x = (m - M) * 60; S = int(x); u = int((x - S) * 1e6)
    return tuple(s * v for v in (D, M, S, u))

def deg(t):
    s = -1 if min(t) < 0 else 1
    return s * (abs(t[0]) + abs(t[1]) / 60 + (abs(t[2]) + abs(t[3]) / 1e6) / 3600)

lat_r, lon_r = math.radians(deg(want[0])), math.radians(deg(want[1]))
ole = olefile.OleFileIO(rvt)
found = 0
for entry in ole.listdir(streams=True):
    if entry[0] != "Partitions" or len(entry) != 2:
        continue
    name = "/".join(entry)
    buf, _ = partition(ole, name)
    if len(buf) < 32:
        continue
    for align in range(8):
        n = (len(buf) - align) // 8
        arr = np.frombuffer(buf, dtype="<f8", count=n, offset=align)
        with np.errstate(invalid="ignore"):
            cand = np.nonzero(np.abs(arr[:-1] - lat_r) < 1e-6)[0]
        for k in cand:
            la, lo = float(arr[k]), float(arr[k + 1])
            if dms(la) != want[0] or dms(lo) != want[1]:
                continue
            pos = align + 8 * int(k)
            found += 1
            print(f"{name} @ {pos} of {len(buf)}: pair EXACT {want}")
            print(f"  before {buf[pos - 16:pos].hex()}")
            print(f"  after  {buf[pos + 16:pos + 72].hex()}")
            print(f"  after as f64 {[round(struct.unpack_from('<d', buf, pos + 16 + 8 * j)[0], 6) for j in range(4)]}")
            constant = struct.unpack_from("<H", buf, 0x0c)[0]
            at, chain = 0, []
            while at + 16 <= len(buf):
                eid, size = struct.unpack_from("<QI", buf, at)
                if size < 16 or struct.unpack_from("<H", buf, at + 0x0c)[0] != constant or at + size + 16 > len(buf):
                    break
                flags, echo = struct.unpack_from("<II", buf, at + size + 8)
                if flags not in (0, 0x01000000) or echo != size:
                    break
                chain.append((at, at + size, eid)); at += size + 16
            inside = [c for c in chain if c[0] <= pos < c[1]]
            print(f"  leading chain: constant 0x{constant:04x}, {len(chain)} records, ends at {at}; pair inside: {inside[0][2] if inside else 'no'}")
            span = None
            for start in range(pos - 16, max(0, pos - (2 << 20)), -1):
                if struct.unpack_from("<H", buf, start + 0x0c)[0] != constant:
                    continue
                eid, size = struct.unpack_from("<QI", buf, start)
                end = start + size
                if size < 16 or end <= pos or end + 16 > len(buf):
                    continue
                flags, echo = struct.unpack_from("<II", buf, end + 8)
                if flags in (0, 0x01000000) and echo == size:
                    span = (start, eid, size); break
            print(f"  spanning chain-form record within 2 MiB: {span}")
print(f"pairs found: {found}")
