# A stream layout to work out, and a small Rust module

You are writing one small part of an open-source reader for Autodesk Revit files. It has to be done in a clean room, so the rules come first.

## Rules

- Work only from the files in this folder. Do not read anything outside it.
- Do not use the web, any search tool, any MCP server or any other project's documentation or source code.
- Work the layout out from the bytes. If you recognise it from something you have seen before (another project, an analysis of someone's library, a forum post), say so in `FINDINGS.md`, name what you recognised, and still derive every number from the bytes here.
- Do not use any vendor's class or function names.

## What is known

- A Revit file is an OLE compound file. `streams/<model>/<storage>/<stream>` holds every stream of 15 public files of Revit 2016 to 2026, exactly as it is stored. `MANIFEST.tsv` lists them with sizes and hashes.
- Many streams hold one or more gzip members: a 10-byte header that starts `1f 8b 08`, then raw DEFLATE data, then the usual 8-byte trailer (the CRC-32 and the length of the uncompressed data, little-endian). In some streams a few bytes come before the first member.
- Read that way, members in short streams match their own CRC-32 and length. Members in long streams do not: inflating fails, or, worse, ends without an error and gives data that does not match the trailer.

## What to work out

1. Why members in long streams fail, and how the stored bytes have to be read so that each matches its own CRC-32 and length. Give the exact numbers.
2. What happens at the end of a stream.
3. Which kinds of stream this applies to, with the evidence for each kind across all 15 files, and which kinds these files cannot test.

Search widely enough that another set of numbers which also fits would have shown up, and say how many you tried. Keep your scripts in `work/`. `python3` with its standard library is available.

## What to write, in this folder

1. **`FINDINGS.md`**: what you found, the numbers, how you found them, a table of the evidence by kind of stream, and what stays untested.
2. **`stream_layout.rs`**: one self-contained Rust module. Edition 2024, Rust 1.87, standard library only, no `unsafe`, and no input may make it panic. Choose your own names. It needs:
   - public constants for the numbers;
   - a public function that says whether a stream is stored this way, given its path (`"Storage/Stream"`, sometimes with a leading `/` or `Root Entry/`);
   - a public function that takes the stored bytes and returns `Cow<'_, [u8]>`, the bytes to inflate, borrowed when nothing has to change;
   - a public function that takes a `Vec<u8>` of stored bytes and does the same in the same buffer, without a second one.

   Doc comments say what each does and what was measured. Comments say why, never what the next line does.
3. **`stream_layout_test.rs`**: tests that use only those public items, on hand-made bytes: nothing to change, exactly one unit, several units and a short end, a length one byte either side of each boundary, an empty input, and the two functions agreeing on every length around three units. Start it with `mod stream_layout;` so that `rustc --edition 2024 --test stream_layout_test.rs` builds it here. Run it.

Plain words, no emojis. When everything is written and the tests pass, finish with a short summary of the numbers and the evidence.
