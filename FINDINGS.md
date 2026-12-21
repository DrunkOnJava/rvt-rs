# Stream layout findings

All numbers below were derived directly from the 201 streams in `streams/` (15 public files from Revit 2016 to 2026). Every file size and SHA-256 digest in `streams/` matched `MANIFEST.tsv`.

Prior knowledge note: I did not recognise the `64,896` / `353` framing layout or the `509 * k - 256` trailing-block formula from any other project, library analysis, or forum post. Only the background stated in `BRIEF.md` (that these are Revit OLE compound file streams containing gzip members) was assumed at the start.

## 1. Why long streams fail, and the exact layout

Every stream longer than 64,896 bytes in `Formats/Latest`, `Global/*`, and `Partitions/<n>` inserts a fixed metadata block after every fixed-size payload block, measured from **byte 0 of the stored stream**:

| Constant | Value (decimal) | Value (hex) | Meaning |
| --- | ---: | ---: | --- |
| `DATA_LEN` | `64,896` | `0xFD80` | Payload bytes kept per frame |
| `GAP_LEN` | `353` | `0x161` | Metadata bytes skipped after each full payload frame |
| `UNIT_LEN` | `65,249` | `0xFEE1` | Total stored bytes per full frame (`64,896 + 353`) |

To recover the bytes to inflate, keep `[i * 65,249 .. i * 65,249 + 64,896)` (clamped to the stream length) for `i = 0, 1, 2, ...`, and skip the up to `353` bytes that follow each full `64,896`-byte payload.

The offset is always `0` relative to the start of the stream, not relative to the first gzip header:

- `Formats/Latest` begins directly with `1f 8b 08` at offset `0`.
- `Global/*` begins with an 8-byte prefix (little-endian `0`, `1`, or `5`) before `1f 8b 08` at offset `8`.
- `Partitions/<n>` begins with a 44-byte header before the first `1f 8b 08` at offset `44`, with consecutive gzip members separated by 32 bytes (or 220 bytes where a section restarts).

Across all 201 streams, there are **1,486** genuine gzip members (all with header `1f 8b 08 00 00 00 00 00 00 0b`, and zero false-positive `1f 8b 08` sequences anywhere in the dataset):

- Read raw: **1,175 pass, 311 fail** across **39** streams (all 39 streams longer than 64,896 bytes).
- Raw failure breakdown: 200 `incorrect data check`, 96 `invalid distance too far back`, 5 `invalid stored block lengths`, 3 `invalid block type`, 2 `invalid literal/lengths set`, 2 `invalid code lengths set`, 2 `invalid literal/length/distance code`, 1 `invalid distances set`.
- Read with `64,896` kept / `353` skipped: **1,486 pass, 0 fail**. Every member matches its own CRC-32 and uncompressed length.

The silent failure mode (`incorrect data check`, 200 of 311 failures) happens because the inserted 353 bytes occasionally decode through raw DEFLATE without hitting an invalid Huffman code or distance, reaching EOF with the wrong uncompressed bytes and length. For example:

- `racbasicsamplefamily-2026/Global/Latest` (68,508 bytes): raw inflate reaches EOF with 1,387,969 bytes instead of the trailer's 1,381,296 bytes (+6,673 bytes).
- `rstbasic2024/Global/ElemTable` (71,985 bytes): raw inflate reaches EOF with 555,362 bytes instead of 552,790 bytes (+2,572 bytes).
- `rst2023/Formats/Latest` (169,647 bytes): raw inflate reaches EOF with 464,741 bytes instead of 462,765 bytes (+1,976 bytes).

In `Partitions/<n>`, 16 of 23 streams exceed 64,896 bytes, 288 gzip members span a 64,896-byte boundary, and those exact 288 members are the 288 raw failures (up to 91 gaps in `rstbasic2024/Partitions/21`, 5,962,991 bytes).

## 2. How the numbers were found and searched

Scripts are kept in `work/`.

1. **Survey (`work/survey.py`, `work/inspect_members.py`, `work/inspect_failing.py`)**: Verified `MANIFEST.tsv` hashes and sizes. Found that `Global/Latest` passed raw in `Revit_IFC5_Einhoven` (64,737 bytes) and failed raw in `racbasicsamplefamily-2026` (68,508 bytes), placing the boundary just above 64,737.
2. **Same-trailer pairs (`work/compare_formats.py`, `work/pinpoint.py`)**: Three pairs of `Formats/Latest` streams share the exact same gzip trailer (CRC-32 and uncompressed length) while differing in compressed length: `racbasicsamplefamily-2023` (153,271) vs `rst2023`/`Revit_IFC5_Einhoven` (169,647), `racbasicsamplefamily-2024` (156,854) vs `rstbasic2024` (173,230), and `racbasicsamplefamily-2025` (161,459) vs `RE1-Architecture` (178,347). Feeding raw DEFLATE one byte at a time showed that in all three pairs the longer stream first emitted a byte differing from the shorter stream's uncompressed output at compressed offset **`64,896` (`0xFD80`)** (uncompressed offsets 147,569, 143,773, and 141,101 respectively).
3. **Gap length (`work/test_skip.py`)**: Removing bytes starting at `64,896` showed that skipping **`353` (`0x161`)** bytes restored exact matching in all three pairs (for 11,438, 12,086, and 12,706 bytes respectively, until the shorter stream itself reached `64,896`) and made `racbasicsamplefamily-2026/Global/Latest` (8-byte prefix) pass both CRC-32 and uncompressed length.
4. **Full verification (`work/deep_audit.py`, `work/audit_all_kinds.py`, `work/verify_summary_counts.py`)**: Repeating `(keep=64,896, skip=353)` from offset `0` fixed all 39 failing streams and all 1,486 gzip members across all 15 files.

### Parameter search (`work/exhaustive_search.py`, `work/verify_p3.py`)

A total of **2,334,317** parameter tuples were tested; `(offset=0, keep=64,896, skip=353)` was the unique match:

| Phase | Scope | Candidates tried | Filter hits | Verified hits |
| --- | --- | ---: | ---: | --- |
| 1 | `rst2023/Formats/Latest`, `keep` in `63,884..=64,920`, `skip` in `1..=1,024` | 1,061,888 | 5,369 (16-byte prefix) | `(64,896, 353)` |
| 2 | `racbasicsamplefamily-2026/Global/Latest` (independent CRC-32 + length), `keep` in `64,796..=65,000`, `skip` in `1..=2,048` | 419,840 | — | `(64,896, 353)` |
| 3 | Wide grid: 831 `keep` values (multiples of 128 in `128..=64,960`, powers of 2 +/- 16 from 128 to 65,536, divisors of 64,896, 65,249, and 65,536) x `skip` in `1..=1,024` | 850,944 | 715 (16-byte prefix) | `(64,896, 353)` |
| 4 | Neighborhood `keep` in `64,894..=64,898`, `skip` in `351..=355` on `RE1-Architecture/Global/ContentDocuments` (6 gaps) and `rstbasic2024/Partitions/21` (91 gaps, first and last members) | 25 | — | `(64,896, 353)` |
| 5 | Leading offset `0..=64` with `(64,896, 353)` across `Formats/Latest`, `Global/*`, and `Partitions/21` | 65 | — | `0` |
| 6 | `racbasicsamplefamily-2026/Global/Latest`, `keep=64,896`, `skip` in `2,049..=3,603` | 1,555 | — | none |
| Total | | **2,334,317** | | **`(0, 64,896, 353)`** |

In Phase 5, `offset=8` failed on `Global/Latest`, `Global/ElemTable`, and `Global/ContentDocuments`, and `offset=44` failed on the `Partitions/21` member crossing byte `64,896`. Note that `keep` values below `63,884` not on the Phase 3 grid were not tested exhaustively one by one, though every byte in `rst2023/Formats/Latest[10..64,896]` decoded cleanly to match `racbasicsamplefamily-2023/Formats/Latest` up to uncompressed offset `147,569`.

## 3. What happens at the end of a stream

Investigated in `work/analyze_gaps.py`, `work/solve_tail.py`, `work/check_padding_and_nz.py`, and `work/check_extra_details.py`.

### Exact block structure behind 64,896 and 353

Every `Formats/Latest` and `Global/*` stream whose final frame (`len % 65,249`, or `65,249` when `len % 65,249 == 0`) is at least `17,000` bytes (28 streams total), and every `Partitions/<n>` stream with a final frame of at least `17,000` bytes (10 streams total), matches an exact integer `k` in `34..=128`:

- Payload bytes (including trailing `0x00` padding after the gzip member or partition footer): `p = 509 * k - 256`
- Trailing metadata bytes: `t = floor(11 * k / 4) + 1`
- Frame length: `p + t = 512 * k - 256 - floor((k - 1) / 4)`
- First two bytes of the trailing metadata block (little-endian `u16`, low 12 bits): bits `0..3` are `0`, and bits `3..12` hold the exact count `l0` of `0x00` padding bytes immediately preceding the metadata block (28/28 exact matches in `Formats/Latest` + `Global/*`, 10/10 in `Partitions/<n>`, where the byte before the zero padding is `0xff`).

At `k = 128`, those formulas give `p = 64,896`, `t = 353`, and `p + t = 65,249` — the full frame constants found independently by gzip inflation.

### End-of-stream behavior observed in the 15 files

- **Exact multiple of `UNIT_LEN` (`tail = 0`)**: One stream hits this boundary: `rac_basic_sample_family-2017/Formats/Latest` is `130,498 = 2 * 65,249` bytes. It **does** carry a full 353-byte metadata block at the end (`130,145..130,498`). Stripping both 353-byte blocks yields `129,792 = 2 * 64,896` bytes: the gzip member ends at `129,341`, followed by `451` zero bytes. In that final 353-byte block, bytes `0..2` are `18 de` (`0xde18 & 0x0fff = 0x0e18 = 451 << 3`) and byte `352` is `0x01`.
- **Interior 353-byte blocks**: All 334 interior 353-byte blocks across the 39 multi-unit streams have `(b0 | (b1 << 8)) & 0x0fff == 0` (zero padding count `0`, low 3 bits `0`) and byte `352` in `{0x00, 0x01}` (155 are `0x00`, 179 are `0x01`). Bytes `2..352` across all 335 blocks have Shannon entropy `7.99838` bits/byte (mean `127.341`). Two models with identical `Formats/Latest` bytes (`rst2023` and `Revit_IFC5_Einhoven`) have identical bytes in their 353-byte blocks, so the block contents depend on the stream bytes rather than a per-save random value.
- **Short final frame (`17,000 <= tail < 65,249`)**: Carries a shorter metadata block of length `t = floor(11 * k / 4) + 1` (up to `350` bytes observed in `Revit_IFC5_Einhoven/Global/Latest`, `k = 127`), not `353` bytes. Because the metadata block follows the gzip trailer (and trailing `0x00` padding), stripping only the 353-byte blocks after each full `64,896`-byte unit leaves every gzip member intact; gzip decompression stops at its own trailer.
- **Very short final frame (`tail < 17,000`)**: `Global/*`, `Formats/Latest` (last chunk), and `Contents` also end with a short zero run followed by a metadata blob whose length plateaus around `34`, `36–38`, `42`, `46–51`, `58`, `62`, `73–75`, and `90–92` bytes. The exact sizing formula below `17,000` bytes was not derived because it does not affect stripping full frames.

No stream in the 15 files has length exactly `64,896` or `k * 65,249 + 64,897 ..= (k + 1) * 65,249 - 1` (a partial gap at EOF), and no multi-unit stream (`len > 65,249`) has `len % 65,249` in `1..=353` or `64,738..=65,248`. In code, `strip_layout_gaps` and `strip_layout_gaps_in_place` keep up to `DATA_LEN` bytes per `UNIT_LEN`-byte frame, so an input of exact length `64,896` is unchanged (borrowed in `strip_layout_gaps`), an exact multiple of `UNIT_LEN` drops every 353-byte block including the final one, and a hypothetical truncated trailing gap is dropped cleanly without panicking.

## 4. Evidence by kind of stream across all 15 files

| Kind | Files | Size range (bytes) | `> 64,896` | Raw members (ok/bad) | Stripped members (ok/bad) | Observed format | Status |
| --- | ---: | ---: | ---: | ---: | ---: | --- | --- |
| `Formats/Latest` | 15 | 125,892..178,347 | 15 | 0 / 15 | 15 / 0 | gzip at offset 0 + tail blob | Proven (all 15 files, 2016–2026) |
| `Global/ContentDocuments` | 15 | 82..453,672 | 3 | 12 / 3 | 15 / 0 | 8-byte prefix + gzip + tail blob | Proven (`rst2023`, `rstbasic2024`, `RE1-Architecture`) |
| `Global/ElemTable` | 15 | 6,598..71,985 | 1 | 14 / 1 | 15 / 0 | 8-byte prefix + gzip + tail blob | Proven (`rstbasic2024`) |
| `Global/Latest` | 15 | 8,288..108,492 | 4 | 11 / 4 | 15 / 0 | 8-byte prefix + gzip + tail blob | Proven (`racbasicsamplefamily-2026`, `rst2023`, `rstbasic2024`, `RE1-Architecture`) |
| `Partitions/<n>` | 23 | 291..5,962,991 | 16 | 1,078 / 288 | 1,366 / 0 | 44-byte header + gzip members (32/220-byte gaps) + tail blob | Proven (16 streams across all 15 files) |
| `Global/DocumentIncrementTable` | 15 | 350..3,397 | 0 | 15 / 0 | 15 / 0 | 8-byte prefix + gzip + tail blob | Untested past 64,896; same `Global/` framing |
| `Global/History` | 15 | 228..17,144 | 0 | 15 / 0 | 15 / 0 | 8-byte prefix + gzip + tail blob | Untested past 64,896; 17,144-byte files match `k = 34` formula exactly |
| `Global/PartitionTable` | 15 | 130..187 | 0 | 15 / 0 | 15 / 0 | 8-byte prefix + gzip + tail blob | Untested past 64,896; same `Global/` framing |
| `Contents` | 15 | 212..307 | 0 | 15 / 0 | 15 / 0 | `62 19 22 05` header + gzip at 24/90/91/92 + 42–51 byte tail blob | Untested past 64,896; tail matches short-stream range |
| `BasicFileInfo` | 15 | 2,105..2,459 | 0 | 0 / 0 | 0 / 0 | Binary header + UTF-16LE text ending `\r\n` | Untested past 64,896; no gzip, no tail blob |
| `PartAtom` | 11 | 3,429..4,164 | 0 | 0 / 0 | 0 / 0 | Plain UTF-8 XML ending `</entry>\r\n` | Untested past 64,896; no gzip, no tail blob |
| `ProjectInformation` | 4 | 768..968 | 0 | 0 / 0 | 0 / 0 | Valid ZIP archive (`testzip()` passed 4/4) | Untested past 64,896; no gzip, no tail blob |
| `RevitPreview4.0` | 13 | 1,178..1,436 | 0 | 0 / 0 | 0 / 0 | `62 19 22 05` header + PNG + footer ending `80 00 00 00 80 00 00 00` | Untested past 64,896; no gzip, no tail blob |
| `TransmissionData` | 15 | 1,946..6,182 | 0 | 0 / 0 | 0 / 0 | `u32` char count + exact UTF-16LE XML (15/15 exact) | Untested past 64,896; no gzip, no tail blob |

### What these 15 files cannot test

- **`Global/DocumentIncrementTable`, `Global/History`, and `Global/PartitionTable`**: never exceed 64,896 bytes here. Because they share the exact `Global/` prefix (`0`, `1`, or `5` as 8 bytes), gzip header, and tail blob — and `Global/History` at 17,144 bytes matches the `k = 34` formula (`p = 17,050`, `t = 94`, `hdr12 >> 3 == l0`) — `uses_chunked_layout` returns `true` for all `Global/<name>` streams.
- **`Contents`**: never exceeds 307 bytes here. Unlike the five non-gzip root streams, `Contents` holds a gzip member and a trailing 42–51 byte blob matching the short-stream sizes of `Global/History` (228 bytes -> 42-byte tail) and `Global/DocumentIncrementTable` (350 bytes -> 50-byte tail), so it could plausibly use this layout if it ever grew past 64,896 bytes. Because it is never long enough to test in these files, `uses_chunked_layout` conservatively returns `false` for `"Contents"`.
- **`BasicFileInfo`, `PartAtom`, `ProjectInformation`, `RevitPreview4.0`, and `TransmissionData`**: never exceed 6,182 bytes here, and none carry gzip members or the trailing metadata blob. They are strictly untestable past 64,896 bytes in this dataset, though their plain unframed formats do not suggest periodic gap insertion.
- **Unseen stream names**: any `Formats/<name>` other than `Formats/Latest`, any non-numeric `Partitions/<name>`, and any storage/stream kind absent from these 15 files (for example worksharing or link-related streams in other Revit files) cannot be tested here.
- **Boundary cases not present in the files**: streams of exact length `64,896` bytes, streams ending inside a gap (`k * 65,249 + 64,897 ..= (k + 1) * 65,249 - 1`), and multi-unit streams with `len % 65,249` in `1..=353` or `64,738..=65,248`.
- **Sub-17 KB metadata sizing**: exact rule for the short tail blobs below 17,000 bytes (not needed for reading gzip members or stripping 353-byte frame gaps).
- **Trailing metadata contents**: the internal meaning of bytes `2..352` (bits `12..2817`) inside the metadata blocks was not decoded.

## 5. Files written

- `stream_layout.rs`: self-contained Rust 2024 module (std only, compatible with Rust 1.87, no `unsafe`, panic-free) exposing `DATA_LEN`, `GAP_LEN`, `UNIT_LEN`, `uses_chunked_layout`, `strip_layout_gaps`, and `strip_layout_gaps_in_place`.
- `stream_layout_test.rs`: unit tests using only those public items on hand-made bytes, covering empty input, unchanged borrowed inputs, exactly one unit, several units with a short end, one byte either side of every boundary, and agreement (plus zero reallocation for `strip_layout_gaps_in_place`) around every boundary up to three units.
- `work/`: analysis and verification scripts used to derive and check every number above.
