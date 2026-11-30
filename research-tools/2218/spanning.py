"""Every well-formed record (u64 id, u32 size, the leading chain's u16 constant at +0x0c, trailer flag 0|0x01000000
and size echo after the body) that starts within 2 MiB before a position and whose body spans it.
Usage: spanning.py FILE STREAM MEMBER_OFFSET POS"""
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
buf, offset = bytearray(), None
for off, data in members(raw):
    if off == member:
        offset = len(buf) + pos
    buf += data
constant = struct.unpack_from("<H", buf, 0x0c)[0]
found = 0
for start in range(offset - 16, max(0, offset - (2 << 20)), -1):
    if struct.unpack_from("<H", buf, start + 0x0c)[0] != constant:
        continue
    eid, size = struct.unpack_from("<QI", buf, start)
    end = start + size
    if size < 16 or end <= offset or end + 16 > len(buf):
        continue
    flags, echo = struct.unpack_from("<II", buf, end + 8)
    if flags in (0, 0x0100_0000) and echo == size:
        found += 1
        print(f"record at {start} (pair at +0x{offset - start:x}): ElementId {eid}, size {size}, flag 0x{flags:08x}")
        if found >= 3:
            break
if not found:
    print("no well-formed record within 2 MiB spans the pair")
