"""Hex-dump an inflated member of a Revit stream around an offset, with f64 and u32 readings per 8-byte step.
Usage: dump_at.py FILE STREAM MEMBER_OFFSET POS BEFORE AFTER"""
import struct, sys, zlib
import olefile
path, stream, member, pos, before, after = sys.argv[1], sys.argv[2], int(sys.argv[3]), int(sys.argv[4], 0), int(sys.argv[5], 0), int(sys.argv[6], 0)
raw = olefile.OleFileIO(path).openstream(stream.split("/")).read()
data = zlib.decompressobj(-15).decompress(raw[member + 10:])
lo, hi = max(0, pos - before), min(len(data), pos + after)
for at in range(lo, hi, 16):
    chunk = data[at:at + 16]
    ascii_ = "".join(chr(b) if 32 <= b < 127 else "." for b in chunk)
    mark = " <==" if at <= pos < at + 16 else ""
    print(f"{at:08x}  {chunk.hex(' ')}  {ascii_}{mark}")
