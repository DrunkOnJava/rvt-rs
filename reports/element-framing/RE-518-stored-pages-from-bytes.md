# RE-518: the stored page of a Revit stream, from the bytes of the file alone

**Date:** 2026-12-21
**Issues:** #151 and Discussion #112 (the first report, by @STE1200), #410 (`Formats/Latest`)
**Status:** positive. The layout rvt-rs has read since August is the only one of 5.7 million that fits, on each of two files, and the files' own checksums say which streams have it. The code that reads it is written again by an agent that was given only file bytes.
**Tool:** `tools/re/stored_page_from_bytes.py`

## 1. The question

`compression.rs` cuts the last 353 bytes from every full 65,249 bytes of a stored stream before it inflates it, which leaves 64,896 bytes of payload in a page. @STE1200 reported that layout in Discussion #112, checked it against the trailers of all 209 gzip members of two files, and noted that it agrees with another project's constants, the project of section 4. So this report rests on neither: it derives the layout again with nothing assumed, from file bytes that anyone can read.

A gzip member that crosses a page's tail still inflates without an error, and what it gives past the tail is garbage. But its last 8 bytes are the CRC32 and the length of what it should give (RFC 1952). So the file itself says whether a reading is right.

## 2. Every place and every length, tried blind

Take a stream a little longer than one page, so that one tail lies in it. Leave out every run of 1 to 1,024 bytes that starts at any byte from 60,000 to 65,599, inflate what is left, and keep a run only where the result has the member's own CRC32 and length. That is 5,734,400 readings of each stream.

| file | stream | stored | as stored | runs that fit |
|---|---|---:|---|---|
| `racbasicsamplefamily-2026.rfa` (Revit 2026) | `Global/Latest` | 68,508 bytes | ends cleanly, 6,673 bytes too long, wrong CRC32 | one: 353 bytes from 64,896 |
| `rstbasicsampleproject.rvt` (Revit 2024) | `Global/ElemTable` | 71,985 bytes | ends cleanly, 2,572 bytes too long, wrong CRC32 | one: 353 bytes from 64,896 |

64,896 and 353 make the page of 65,249 bytes. The two files are of different releases and kinds, and the streams hold different things.

## 3. Which streams are stored in pages, and the last short page

In 26 public files (11 releases of Autodesk's family sample, Core Interior, Einhoven, the four RE1 models, the `rst_basic` sample above and the eight large BIM4LCA models), the gzip members that match their own CRC32 and length, in streams longer than a page and up to 24 MB:

| stream | streams | members that match as stored | with the tails left out |
|---|---:|---:|---:|
| `Formats/Latest` | 26 | 0 | 26 |
| `Global/ContentDocuments` | 14 | 0 | 14 |
| `Global/DocumentIncrementTable` | 4 | 0 | 4 |
| `Global/ElemTable` | 10 | 0 | 10 |
| `Global/Latest` | 15 | 0 | 15 |
| `Partitions/NN` | 144 | 7,455 | 10,018 |

The five kinds with one member each go from none to all. A partition holds many members, and those that lie inside one page match either way.

- **Which streams.** These are the streams that hold gzip members: `Formats/Latest`, the six of the `Global` storage and the partitions. Each kind that is ever longer than a page is stored in pages. The other two of `Global`, `History` and `PartitionTable`, are never that long in any file we have (at most 36,591 and 187 bytes), so for them there is nothing to leave out and nothing to test.
- **The last page.** All 69 members of the five kinds end in the stream's last, shorter page, and they match with that page kept whole. That page does end in a block that isn't data, but behind the member, where no reader of the member meets it. In a last page of 17,000 bytes or more its place follows from the page's length alone: a page of 512k - 256 - floor((k-1)/4) bytes holds 509k - 256 of data and floor(11k/4) + 1 of the block, and the block's first two bytes say how many zeros stand before it. That is so of all 60 such pages in 19 files (Autodesk's family sample of 2016 to 2026, Core Interior, Einhoven, the four RE1 models, and `rst_basic` of 2023 and 2024). At k = 128 it gives the full page: 64,896 and 353. The block of a shorter page is there too, and its length isn't worked out.

## 4. The code, written again

The commit that added the rule (`5fba7ec9`, 2026-08-28) and four notes of that week cited another project's analysis of ODA's loader. That is not an accepted source (`CLEANROOM.md`). They cite it for the size of a page, beside @STE1200's report, for keeping the last short page whole, and for the list of streams, and the function that cut the pages had that project's name for it. So new evidence isn't enough. `CLEANROOM.md` asks for the code to be written again by someone else.

That was done on 2026-12-21 by a separate AI agent, Google's Gemini Helium at its highest effort setting, run in the Antigravity CLI:

- **It was given** the stored streams of 15 public files and the brief at the end of this report. The maintainer's agent wrote the brief, and it had read the August code. The brief gives away two things: that the bytes are stored in units, and that the last can be short. It names no number and no source.
- **It couldn't read** this repository, its history, or any earlier session. The system refused those folders, and that was tried before the run. It started with no memory.
- **The network wasn't cut off**, since the model is reached over it. The brief forbade the web, and the log of its 77 steps shows no use of it, of a package tool, or of a file other than those in its folder and the session's own notes.
- **It says** it did not recognise the layout from any other work. That can't be shown: the August code has been public since 0.2.0, and a model may have met it in training.

It searched 2,334,317 layouts and came to the same one, checked on 1,486 gzip members: 1,175 match as stored, and all 1,486 with the blocks left out. It also found how the last page ends, which section 3 checks again with the tool of this report.

[Its findings](https://raw.githubusercontent.com/DrunkOnJava/rvt-rs/11bff64f6c40e1d49b4e5d6f2b62b42bd09897af/FINDINGS.md), [its steps](https://raw.githubusercontent.com/DrunkOnJava/rvt-rs/11bff64f6c40e1d49b4e5d6f2b62b42bd09897af/steps.tsv), its scripts and its test are kept ([what is there](https://raw.githubusercontent.com/DrunkOnJava/rvt-rs/11bff64f6c40e1d49b4e5d6f2b62b42bd09897af/README.md)). The steps are a list made from the run's log, which is not published (sha256 `4971fc9d80b6d466009ec4dbdff56660000b5852da5bf9c9f4854c5ab2b5c98c`). `src/stream_layout.rs` is its file byte for byte, and `tests/stream_layout.rs` its tests, with the import changed. The maintainer's agent had read the August code, so it wrote none of either: it connected the module, and deleted the August layout code and the copy of it in the stream-evidence tool. The functions from that week that say when to apply it, `prepare_stream_for_inflate` and the `inflate_stream_*` functions, stay.

What reads differently:

- A page cut off inside its last 353 bytes loses what is there of them. The August code kept them. A whole file has no such page.
- Only `Partitions/` and a number is a partition, in that spelling.
- `rvt-write` refuses a patch of more than 64,896 stored bytes. It used to take up to 65,248. Such a stream, written by 0.29.0 or earlier, now reads short. Revit writes none.

Every real file reads as before: in 45 files, all 300 streams longer than 64,896 bytes come out byte for byte the same by the August rule and by this one.

## 5. An older mistake this settles

Since April the documentation said that Revit leaves out gzip's closing CRC32 and length. It doesn't: every one of the 1,486 members has them. A general gzip reader fails on these streams because of the blocks in the pages, and because more bytes follow the last member. `docs/format.md` and the pages that repeated it are corrected.

## 6. Not covered

What the 353 bytes hold is not read. A stream that `rvt-write` patches has no such block in its last page, which no reader here needs. A page whose tail is damaged inflates to garbage as a missed tail would, and only a member's own trailer shows it.

## Reproduce

The family file is `phi-ag/rvt`'s copy of Autodesk's sample, the `RVT_SAMPLES_DIR` corpus. The project is Autodesk's own download, at `https://revit.downloads.autodesk.com/download/2024RVT_RTM/Docs/InProd/rstbasicsampleproject.rvt`.

```bash
python3 tools/re/stored_page_from_bytes.py blind racbasicsamplefamily-2026.rfa Global/Latest
python3 tools/re/stored_page_from_bytes.py blind rstbasicsampleproject.rvt Global/ElemTable
python3 tools/re/stored_page_from_bytes.py kinds <the 26 files>
python3 tools/re/stored_page_from_bytes.py last <the 19 files>
```

| file | sha256 |
|---|---|
| `racbasicsamplefamily-2026.rfa` | `00425e9d0766c3d520df344189375970c5219bd5f48e58b399484132fdb41e8d` |
| `rstbasicsampleproject.rvt` (2024) | `aab838f861e0473be1cbb00e3ec57a20bc53fc16e1cec4c5d049bb401fcc616e` |

## The brief

What the agent was given, whole (sha256 `5ea45bc1f7c8924d8403664c72b13b075ff1aaf891d34058ca4ea176da73250b`):

> # A stream layout to work out, and a small Rust module
>
> You are writing one small part of an open-source reader for Autodesk Revit files. It has to be done in a clean room, so the rules come first.
>
> ## Rules
>
> - Work only from the files in this folder. Do not read anything outside it.
> - Do not use the web, any search tool, any MCP server or any other project's documentation or source code.
> - Work the layout out from the bytes. If you recognise it from something you have seen before (another project, an analysis of someone's library, a forum post), say so in `FINDINGS.md`, name what you recognised, and still derive every number from the bytes here.
> - Do not use any vendor's class or function names.
>
> ## What is known
>
> - A Revit file is an OLE compound file. `streams/<model>/<storage>/<stream>` holds every stream of 15 public files of Revit 2016 to 2026, exactly as it is stored. `MANIFEST.tsv` lists them with sizes and hashes.
> - Many streams hold one or more gzip members: a 10-byte header that starts `1f 8b 08`, then raw DEFLATE data, then the usual 8-byte trailer (the CRC-32 and the length of the uncompressed data, little-endian). In some streams a few bytes come before the first member.
> - Read that way, members in short streams match their own CRC-32 and length. Members in long streams do not: inflating fails, or, worse, ends without an error and gives data that does not match the trailer.
>
> ## What to work out
>
> 1. Why members in long streams fail, and how the stored bytes have to be read so that each matches its own CRC-32 and length. Give the exact numbers.
> 2. What happens at the end of a stream.
> 3. Which kinds of stream this applies to, with the evidence for each kind across all 15 files, and which kinds these files cannot test.
>
> Search widely enough that another set of numbers which also fits would have shown up, and say how many you tried. Keep your scripts in `work/`. `python3` with its standard library is available.
>
> ## What to write, in this folder
>
> 1. **`FINDINGS.md`**: what you found, the numbers, how you found them, a table of the evidence by kind of stream, and what stays untested.
> 2. **`stream_layout.rs`**: one self-contained Rust module. Edition 2024, Rust 1.87, standard library only, no `unsafe`, and no input may make it panic. Choose your own names. It needs:
>    - public constants for the numbers;
>    - a public function that says whether a stream is stored this way, given its path (`"Storage/Stream"`, sometimes with a leading `/` or `Root Entry/`);
>    - a public function that takes the stored bytes and returns `Cow<'_, [u8]>`, the bytes to inflate, borrowed when nothing has to change;
>    - a public function that takes a `Vec<u8>` of stored bytes and does the same in the same buffer, without a second one.
>
>    Doc comments say what each does and what was measured. Comments say why, never what the next line does.
> 3. **`stream_layout_test.rs`**: tests that use only those public items, on hand-made bytes: nothing to change, exactly one unit, several units and a short end, a length one byte either side of each boundary, an empty input, and the two functions agreeing on every length around three units. Start it with `mod stream_layout;` so that `rustc --edition 2024 --test stream_layout_test.rs` builds it here. Run it.
>
> Plain words, no emojis. When everything is written and the tests pass, finish with a short summary of the numbers and the evidence.
