#!/usr/bin/env python3
"""The stored page of a Revit stream, from the bytes of the file alone (RE-518).

Revit stores a long stream in pages and puts bytes of its own at the end of each. A gzip member that
crosses one still inflates without an error, to garbage, but its last 8 bytes are the CRC32 and the
length of what it should give (RFC 1952), so the file itself says whether a reading is right.

`blind` assumes nothing about the layout. It takes one stream a little longer than a page, leaves out
every run of 1 to 1,024 bytes that starts anywhere in a range of places, inflates what is left and
prints the runs whose result has the member's own CRC32 and length.

`kinds` takes any number of files and counts, for each kind of stream longer than a page, the gzip
members that match their own CRC32 and length as stored, and with the last 353 bytes of every 65,249
left out.

`last` checks how a stream's last page ends. The page's length alone gives k, the number of 512-byte
blocks it is made of, and k gives the length of its data (509 k - 256) and of the block after it. The
first two bytes of that block must then say how many zeros stand before it.

Usage:

    python3 tools/re/stored_page_from_bytes.py blind <file> <stream> [<first> <last>]
    python3 tools/re/stored_page_from_bytes.py kinds <file>...
    python3 tools/re/stored_page_from_bytes.py last <file>...

Needs olefile (the version tools/ci pins). `blind` over its default range takes a minute or two on
eight cores.
"""

import collections
import multiprocessing
import struct
import sys
import time
import zlib

import olefile

MAGIC = b"\x1f\x8b\x08"
HEADER = 10
PAGE, TAIL = 65_249, 353
LONGEST = 1024
FIRST, LAST = 60_000, 65_600
# A partition of a large project takes minutes to split into members in Python.
LARGEST = 24_000_000

_BODY = b""


def trailer(rest):
    return struct.unpack("<II", rest[:8]) if len(rest) >= 8 else None


def as_stored(body):
    """How the member ends with nothing left out, the trailer after it and what its own bytes give."""
    inflater = zlib.decompressobj(-15)
    try:
        out = inflater.decompress(body)
    except zlib.error as error:
        return f"stops: {error}"
    state = "ends" if inflater.eof else "runs on"
    return f"{state}; the 8 bytes after it say {trailer(inflater.unused_data)}, its output is {(zlib.crc32(out), len(out))}"


def _take(body):
    global _BODY
    _BODY = body


def _try(places):
    first, last = places
    inflater = zlib.decompressobj(-15)
    head = inflater.decompress(_BODY[:first])
    crc, length, hits = zlib.crc32(head), len(head), []
    for place in range(first, last):
        for run in range(1, LONGEST + 1):
            branch = inflater.copy()
            try:
                rest = branch.decompress(_BODY[place + run :])
            except zlib.error:
                continue
            if branch.eof and trailer(branch.unused_data) == (
                zlib.crc32(rest, crc),
                (length + len(rest)) & 0xFFFFFFFF,
            ):
                hits.append((place, run))
        more = inflater.decompress(_BODY[place : place + 1])
        crc, length = zlib.crc32(more, crc), length + len(more)
    return hits


def blind(path, name, first=FIRST, last=LAST):
    raw = olefile.OleFileIO(path).openstream(name).read()
    start = raw.find(MAGIC) + HEADER
    body = raw[start:]
    print(f"{name}: {len(raw)} bytes stored, one member from {start - HEADER}. As stored it {as_stored(body)}")
    began, parts = time.time(), 56
    edges = [first - start + (last - first) * i // parts for i in range(parts + 1)]
    with multiprocessing.Pool(initializer=_take, initargs=(body,)) as pool:
        found = [hit for hits in pool.map(_try, zip(edges, edges[1:])) for hit in hits]
    print(
        f"  {(last - first) * LONGEST} runs left out in turn (starting at {first} to {last - 1}, 1 to {LONGEST} bytes),"
        f" {time.time() - began:.0f} s. Those that give the member's own CRC32 and length:"
    )
    for place, run in found:
        print(f"    {run} bytes from {place + start}, so a page of {place + start + run}")
    if not found:
        print("    none")


def without_tails(raw):
    pages = len(raw) // PAGE
    return b"".join(raw[i * PAGE : (i + 1) * PAGE - TAIL] for i in range(pages)) + raw[pages * PAGE :]


def members_that_match(raw):
    """The gzip members of a stream whose own trailer is the CRC32 and the length of their output."""
    count, at = 0, raw.find(MAGIC)
    while at >= 0:
        inflater = zlib.decompressobj(-15)
        after = at + 3
        try:
            out = inflater.decompress(raw[at + HEADER :])
            if inflater.eof and out and trailer(inflater.unused_data) == (zlib.crc32(out), len(out) & 0xFFFFFFFF):
                count += 1
                after = len(raw) - len(inflater.unused_data) + 8
        except zlib.error:
            pass
        at = raw.find(MAGIC, after)
    return count


def _kinds_of(path):
    rows, ole = [], olefile.OleFileIO(path)
    for entry in ole.listdir():
        if PAGE < ole.get_size(entry) <= LARGEST:
            raw = ole.openstream(entry).read()
            if MAGIC in raw:
                kind = "Partitions/NN" if entry[0] == "Partitions" else "/".join(entry)
                rows.append((kind, members_that_match(raw), members_that_match(without_tails(raw))))
    return rows


def kinds(paths):
    totals = collections.defaultdict(lambda: [0, 0, 0])
    with multiprocessing.Pool() as pool:
        for rows in pool.imap_unordered(_kinds_of, paths):
            for kind, stored, stripped in rows:
                for i, n in enumerate((1, stored, stripped)):
                    totals[kind][i] += n
    print(f"{len(paths)} files. Kind of stream: streams over a page; members that match as stored; with the tails left out")
    for kind, row in sorted(totals.items()):
        print(f"  {kind}: {row[0]}; {row[1]}; {row[2]}")


def last(paths):
    """A page under 17,000 bytes is left out: its block does not follow the formula."""
    fits, off, short = collections.Counter(), [], 0
    for path in paths:
        ole = olefile.OleFileIO(path)
        for entry in ole.listdir():
            name = "/".join(entry)
            if entry[0] not in ("Global", "Partitions") and name != "Formats/Latest":
                continue
            raw = ole.openstream(entry).read()
            length = len(raw) % PAGE or min(len(raw), PAGE)
            if length < 17_000:
                short += 1
                continue
            blocks = next((k for k in range(1, 129) if 512 * k - 256 - (k - 1) // 4 == length), None)
            if blocks is None:
                off.append(f"{path} {name}: a last page of {length} bytes")
                continue
            page = raw[len(raw) - length :]
            data = page[: 509 * blocks - 256]
            zeros = len(data) - len(data.rstrip(b"\0"))
            said = int.from_bytes(page[len(data) : len(data) + 2], "little") & 0xFFF
            # A member's own length ends in one or two zero bytes, which the block does not count.
            if said % 8 == 0 and 0 <= zeros - said // 8 <= 2:
                fits["Partitions/NN" if entry[0] == "Partitions" else name] += 1
            else:
                off.append(f"{path} {name}: the block says {said / 8} zeros, there are {zeros}")
    print(f"{len(paths)} files. Last pages of 17,000 bytes or more that end as the formula says: {sum(fits.values())}")
    for name, n in sorted(fits.items()):
        print(f"  {name}: {n}")
    print(f"  not so: {len(off)}; shorter ones, not tested: {short}")
    for line in off:
        print("  " + line)


def main():
    args = sys.argv[1:]
    if len(args) in (3, 5) and args[0] == "blind":
        blind(args[1], args[2], *map(int, args[3:]))
    elif len(args) > 1 and args[0] == "kinds":
        kinds(args[1:])
    elif len(args) > 1 and args[0] == "last":
        last(args[1:])
    else:
        raise SystemExit(__doc__)


if __name__ == "__main__":
    main()
