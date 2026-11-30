"""The site-location row at a known spot: the 16 bytes before the latitude as hex, then the latitude, longitude and
the next six 8-byte slots as f64. Usage: row_at.py FILE STREAM MEMBER_OFFSET LAT_POS"""
import struct, sys, zlib
import olefile
path, stream, member, pos = sys.argv[1], sys.argv[2], int(sys.argv[3]), int(sys.argv[4], 0)
raw = olefile.OleFileIO(path).openstream(stream.split("/")).read()
data = zlib.decompressobj(-15).decompress(raw[member + 10:])
before = data[pos - 16:pos]
slots = [struct.unpack_from("<d", data, pos + 8 * k)[0] for k in range(8)]
print(f"before={before.hex()} lat={slots[0]!r} lon={slots[1]!r} then={[round(v, 6) for v in slots[2:]]}")
