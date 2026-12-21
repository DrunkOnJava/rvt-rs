# RE-518: the stored page of a Revit stream, from the bytes of the file alone

**Date:** 2026-12-21
**Issues:** #151 and Discussion #112 (the first report, by @STE1200), #410 (`Formats/Latest`)
**Status:** positive. The layout rvt-rs has read since August is the only one of 5.7 million that fits, on each of two files.
**Tool:** `tools/re/stored_page_from_bytes.py`

## 1. The question

`compression.rs` cuts the last 353 bytes from every full 65,249 bytes of a stored stream before it inflates it, which leaves 64,896 bytes of payload in a page. @STE1200 reported that layout in Discussion #112 and checked it against the trailers of all 209 gzip members of two files. This report derives it again with nothing assumed, so that it rests on file bytes that anyone can read.

A gzip member that crosses a page's tail still inflates without an error, and what it gives past the tail is garbage. But its last 8 bytes are the CRC32 and the length of what it should give (RFC 1952). So the file itself says whether a reading is right.

## 2. Every place and every length, tried blind

Take a stream a little longer than one page, so that one tail lies in it. Leave out every run of 1 to 1,024 bytes that starts at any byte from 60,000 to 65,599, inflate what is left, and keep a run only where the result has the member's own CRC32 and length. That is 5,734,400 readings of each stream.

| file | stream | stored | as stored | runs that fit |
|---|---|---:|---|---|
| `racbasicsamplefamily-2026.rfa` (Revit 2026) | `Global/Latest` | 68,508 bytes | ends cleanly, 6,673 bytes too long, wrong CRC32 | one: 353 bytes from 64,896 |
| `rstbasicsampleproject.rvt` (Revit 2024) | `Global/ElemTable` | 71,985 bytes | ends cleanly, 2,572 bytes too long, wrong CRC32 | one: 353 bytes from 64,896 |

64,896 and 353 make the page of 65,249 bytes. The two files are of different releases and kinds, and the streams hold different things.

## 3. Which streams are stored in pages

In 19 files (11 releases of Autodesk's family sample, Core Interior, Einhoven, the four RE1 models, the `rst_basic` sample above and the BIM4LCA office as built), the gzip members that match their own CRC32 and length, in streams longer than a page and up to 24 MB:

| stream | streams | members that match as stored | with the tails left out |
|---|---:|---:|---:|
| `Formats/Latest` | 19 | 0 | 19 |
| `Global/ContentDocuments` | 7 | 0 | 7 |
| `Global/ElemTable` | 3 | 0 | 3 |
| `Global/Latest` | 8 | 0 | 8 |
| `Partitions/NN` | 27 | 3,237 | 4,205 |

The four kinds with one member each go from none to all. A partition holds many members, and those that lie inside one page match either way.

`is_checksum_paged_stream` also names `Global/History`, `Global/PartitionTable` and `Global/DocumentIncrementTable`. In these 19 files none of them is longer than a page, so this check says nothing about them, and leaving out the tails changes nothing in them.

## 4. What this replaces

A comment in `compression.rs`, two of the reports on Discussion #112, a draft reply and a framing note cited another project's analysis of ODA's loader as support for these numbers. That is not an accepted source (`CLEANROOM.md`), and the citations are gone. `CLEANROOM.md` holds the correction note.

## 5. Not covered

What the 353 bytes hold is not read. A page whose tail is damaged inflates to garbage as a missed tail would, and only a member's own trailer shows it.

## Reproduce

The family file is `phi-ag/rvt`'s copy of Autodesk's sample, the `RVT_SAMPLES_DIR` corpus. The project is Autodesk's own download, at `https://revit.downloads.autodesk.com/download/2024RVT_RTM/Docs/InProd/rstbasicsampleproject.rvt`.

```bash
python3 tools/re/stored_page_from_bytes.py blind racbasicsamplefamily-2026.rfa Global/Latest
python3 tools/re/stored_page_from_bytes.py blind rstbasicsampleproject.rvt Global/ElemTable
python3 tools/re/stored_page_from_bytes.py kinds <the 19 files>
```

| file | sha256 |
|---|---|
| `racbasicsamplefamily-2026.rfa` | `00425e9d0766c3d520df344189375970c5219bd5f48e58b399484132fdb41e8d` |
| `rstbasicsampleproject.rvt` (2024) | `aab838f861e0473be1cbb00e3ec57a20bc53fc16e1cec4c5d049bb401fcc616e` |
