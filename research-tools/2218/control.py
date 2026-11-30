"""Control for the chain negative, read as the crate reads: the leading record chain's ids over every partition, the
ElemTable header's record count (u32 at 0x02), and how many element Tags of Revit's export are chain ids. Also the
file's release as BasicFileInfo names it. Usage: control.py RVT IFC"""
import os, re, struct, sys
import olefile
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from rvtstream import partition, stream_members
rvt, ifc = sys.argv[1], sys.argv[2]
ole = olefile.OleFileIO(rvt)
chain_ids, chains = set(), 0
for entry in ole.listdir(streams=True):
    if entry[0] != "Partitions" or len(entry) != 2:
        continue
    buf, _ = partition(ole, "/".join(entry))
    if len(buf) < 16:
        continue
    c = struct.unpack_from("<H", buf, 0x0c)[0]
    at = 0
    while at + 16 <= len(buf):
        eid, size = struct.unpack_from("<QI", buf, at)
        if size < 16 or struct.unpack_from("<H", buf, at + 0x0c)[0] != c or at + size + 16 > len(buf):
            break
        flags, echo = struct.unpack_from("<II", buf, at + size + 8)
        if flags not in (0, 0x01000000) or echo != size:
            break
        chain_ids.add(eid); chains += 1; at += size + 16
et = b"".join(d for _, d in stream_members(ole, "Global/ElemTable"))
count = struct.unpack_from("<I", et, 0x02)[0] if len(et) >= 6 else None
text = open(ifc, encoding="utf-8", errors="replace").read()
tags = set()
for m in re.finditer(r"^#\d+= ?(IFCWALL|IFCSLAB|IFCDOOR|IFCWINDOW|IFCCOLUMN|IFCBEAM|IFCSTAIR|IFCRAILING|IFCSPACE|IFCCOVERING|IFCFURNITURE|IFCMEMBER|IFCPLATE|IFCROOF|IFCCURTAINWALL|IFCFLOWSEGMENT|IFCFLOWTERMINAL|IFCFLOWFITTING|IFCBUILDINGELEMENTPROXY)\((.*)\);", text, re.M):
    q = re.findall(r"'(\d+)'", m.group(2))
    if q:
        tags.add(int(q[-1]))
bfi = ole.openstream(["BasicFileInfo"]).read()
txt = bfi.decode("utf-16-le", errors="ignore")
rel = re.search(r"Autodesk Revit (\d{4})", txt) or re.search(r"Format: (\d{4})", txt)
print(f"release {rel.group(1) if rel else '?'} | chain records {chains} | ElemTable count {count} | export tags {len(tags)}, among chain ids {len(tags & chain_ids)}")
