"""Revit stream reading as the crate does it: for checksum-paged streams (`is_checksum_paged_stream`), cut the
353-byte trailer off every full 65,249-byte stored page first (`strip_revit_page_checksums`, last short page kept
whole), then inflate every gzip member (10-byte header, raw DEFLATE) found by its magic."""
import zlib

PAGE, PAYLOAD = 65_249, 64_896
PAGED_GLOBAL = {"Global/ContentDocuments", "Global/DocumentIncrementTable", "Global/ElemTable", "Global/History",
                "Global/Latest", "Global/PartitionTable", "Formats/Latest"}

def paged(name):
    if name.startswith("Partitions/"):
        rest = name[len("Partitions/"):]
        return bool(rest) and "/" not in rest
    return name in PAGED_GLOBAL

def strip(data):
    full = len(data) // PAGE
    if full == 0:
        return data
    return b"".join(data[p * PAGE:p * PAGE + PAYLOAD] for p in range(full)) + data[full * PAGE:]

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

def stream_members(ole, name):
    raw = ole.openstream(name.split("/")).read()
    return members(strip(raw) if paged(name) else raw)

def partition(ole, name):
    """(buffer, [(member offset in the stripped stream, start in buffer, length)])"""
    buf, index = bytearray(), []
    for off, data in stream_members(ole, name):
        index.append((off, len(buf), len(data)))
        buf += data
    return bytes(buf), index
