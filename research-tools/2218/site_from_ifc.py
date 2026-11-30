"""Print an IFC file's IfcSite RefLatitude and RefLongitude as decimal degrees (compound: d, m, s, millionths)."""
import re, sys
text = open(sys.argv[1], encoding="utf-8", errors="replace").read()
m = re.search(r"IFCSITE\((.*?)\);", text)
args = m.group(1)
tuples = re.findall(r"\((-?\d+),(-?\d+),(-?\d+)(?:,(-?\d+))?\)", args)
def deg(t):
    d, mi, s, u = (int(x) if x else 0 for x in t)
    sign = -1 if min(d, mi, s, u) < 0 else 1
    return sign * (abs(d) + abs(mi) / 60 + (abs(s) + abs(u) / 1e6) / 3600)
print(" ".join(f"{deg(t):.9f}" for t in tuples[:2]) if len(tuples) >= 2 else "none")
