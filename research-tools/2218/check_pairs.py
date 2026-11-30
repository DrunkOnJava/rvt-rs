"""From find_latlon.py's output, the adjacent latitude-longitude pairs, each turned into (d, m, s, millionths) with
the millionths cut, and whether it equals the IFC's IfcSite tuples. Usage: check_pairs.py SCAN_OUT IFC"""
import math, re, sys
out, ifc = sys.argv[1], sys.argv[2]
text = open(ifc, encoding="utf-8", errors="replace").read()
tuples = [tuple(int(x) for x in t) for t in re.findall(r"\((-?\d+),(-?\d+),(-?\d+),(-?\d+)\)", re.search(r"IFCSITE\((.*?)\);", text).group(1))][:2]
def dms(r):
    d = math.degrees(r); s = -1 if d < 0 else 1; d = abs(d); D = int(d); m = (d - D) * 60; M = int(m); x = (m - M) * 60; S = int(x); u = int((x - S) * 1e6)
    return tuple(s * v for v in (D, M, S, u))
at = {}
for line in open(out):
    m = re.match(r"(.*) \[.*member@(\d+)\] \+0x([0-9a-f]+): (lat|lon) rad (\S+)", line.strip())
    if m:
        at.setdefault((m.group(1), m.group(2)), {})[int(m.group(3), 16)] = (m.group(4), float(m.group(5)))
pairs = [(k, p, v[1], d[p + 8][1]) for k, d in at.items() for p, v in d.items() if v[0] == "lat" and d.get(p + 8, ("",))[0] == "lon"]
print(f"IfcSite {tuples}; adjacent pairs {len(pairs)}")
for (stream, member), p, la, lo in pairs:
    got = (dms(la), dms(lo))
    print(f"  {stream} member@{member} +0x{p:x}: {got} {'EXACT' if list(got) == tuples else 'differs'}")
