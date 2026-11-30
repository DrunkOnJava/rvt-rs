"""The record of a partition's leading record chain (RE-35, a port of partition_record_chain and enclosing_record)
whose body holds a position given as (member offset, position in that member).
Usage: enclosing.py FILE STREAM MEMBER_OFFSET POS"""
import struct, sys, zlib
import olefile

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
        at = i + 10 + max(len(raw[i + 10:]) - len(d.unused_data), 1)
    return out

path, stream, member, pos = sys.argv[1], sys.argv[2], int(sys.argv[3]), int(sys.argv[4], 0)
raw = olefile.OleFileIO(path).openstream(stream.split("/")).read()
parts = members(raw)
offset, buf = None, bytearray()
for off, data in parts:
    if off == member:
        offset = len(buf) + pos
    buf += data
assert offset is not None, "member not found"
constant = struct.unpack_from("<H", buf, 0x0c)[0]
chain, at = [], 0
while at + 16 <= len(buf):
    eid, size = struct.unpack_from("<QI", buf, at)
    if size < 16 or struct.unpack_from("<H", buf, at + 0x0c)[0] != constant or at + size + 16 > len(buf):
        break
    flags, echo = struct.unpack_from("<II", buf, at + size + 8)
    if flags not in (0, 0x0100_0000) or echo != size:
        break
    chain.append((at, at + size, eid))
    at = at + size + 16
hit = [c for c in chain if c[0] <= offset < c[1]]
member_start = offset - pos
def walk(start):
    out, at = [], start
    c = struct.unpack_from("<H", buf, start + 0x0c)[0]
    while at + 16 <= len(buf):
        eid, size = struct.unpack_from("<QI", buf, at)
        if size < 16 or struct.unpack_from("<H", buf, at + 0x0c)[0] != c or at + size + 16 > len(buf):
            break
        flags, echo = struct.unpack_from("<II", buf, at + size + 8)
        if flags not in (0, 0x0100_0000) or echo != size:
            break
        out.append((at, at + size, eid))
        at = at + size + 16
    return out, c
mchain, mconst = walk(member_start)
mhit = [x for x in mchain if x[0] <= offset < x[1]]
print(f"from the member's start: constant 0x{mconst:04x} (leading chain's 0x{constant:04x}), {len(mchain)} records, ends at +{(mchain[-1][1] + 16 - member_start) if mchain else 0} of the member's {len(dict(parts)[member])} bytes; pair inside: {mhit[0][2] if mhit else None}")
if mhit:
    s_, e_, eid_ = mhit[0]
    print(f"  record ElementId {eid_} size {e_ - s_}, pair at +0x{offset - s_:x}; header {bytes(buf[s_:s_ + 16]).hex()}")
print(f"members {len(parts)} partition bytes {len(buf)} chain records {len(chain)} chain ends at {at} pair at {offset}")
if hit:
    s, e, eid = hit[0]
    print(f"enclosing record: ElementId {eid} start {s} end {e} size {e - s} pair at +0x{offset - s:x} in the record")
else:
    print("not inside the leading chain")
