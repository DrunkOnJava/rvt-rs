# RE-511: the native records of Revit 2008 to 2010, one gzip member a partition

**Date:** 2026-12-06
**Issues:** follows RE-510 (the native records of 2011 to 2014, whose §6 left 2008 to 2010 unread) and RE-260 (2008 to 2014 partition element records)
**Probes:** `probes/examples/probe_re280_native_framing_pre2023.rs` (RE-280's, run unchanged, §3)
**Artefacts:** local only, never committed, closed source: four files of Revit 2008 to 2010, the only ones of those releases held (§1).

**Status:** positive, unmeasured against Revit. A partition of Revit 2008 to 2010 is one gzip member. That member holds the partition's records as three sections, those of channels 101, 102 and 103, framed as from 2011 on. On the 2008 file, channels 102 and 103 write no id, and their records are channel 101's in the same order (§2). Read so, the 10 partitions of the four files frame whole, 98.7 to 100 per cent of their elements' graphs decode, and each graph names its record's id (§3). `rvt-elements` and Python give these files' elements their saved parameters; no other output and no IFC changes (§4). No later save of any of these models is held, so no value is checked against another reading.

## 1. The files

| file | release | sha256 | partitions | declared elements |
|---|---|---|---:|---:|
| a road bridge | 2008 | `8843cc306643…` | 5 | 17,949 |
| a project of six doors | 2009 | `e5210c8d8b21…` | 3 | 25,053 |
| a small project | 2009 | `e03dc3b19faa…` | 1 | 1,133 |
| a schedule of duct terminals | 2010 | `7b04b3f5feb9…` | 1 | 4,669 |

With RE-510 their preamble already reads (schema, element table, increments, no extensible storage).

## 2. A partition

After its 8-byte header (first word 4 on 2008, 5 on 2009 and 2010) a partition is one gzip member and an opaque terminal of 51 to 464 bytes. The schemas of these releases have no marker classes: no `ContentMarker`, `SegmentMarker` or `SegmentCheckback`.

The member is three sections, then a word of 0:

| section | channel | a record | closed by |
|---|---|---|---|
| 1 | 101 | `id`, `length`, the body, `length` | `ffffffff 00000000 00000000`: an `id` of `u32::MAX`, empty |
| 2 | 102 | 2009, 2010: `id`, a word, `length`, the body, `length`; 2008: the same with no `id` | `ffffffff 01000000 00000000 00000000` (2009, 2010); `01000000 00000000 00000000` (2008): a word of 1, empty |
| 3 | 103 | as section 2 | as section 2 |

Each record is framed as a 2011 to 2023 record of its channel (RE-280 §4, RE-510 §3): a 4-byte id, on channels 102 and 103 one more word, the length, the body, the length again. On all 6 partitions of 2009 and 2010, sections 2 and 3 list the ids of section 1, in its order, each once. On the 5 partitions of 2008, sections 2 and 3 hold as many records as section 1, so each of their records is given the id of section 1's record in the same place. §3 tests that pairing: every graph a channel-102 record decodes to names, as its owner, the id so given. Nothing in a channel-103 record names its element, so on 2008 those ids rest on the order alone.

On all 10 partitions each section closes where expected, and the member ends 4 bytes after the third: 16,804, 8, 1,147, 1 and 2 records a section on 2008; 21,374, 1,810 and 2,768 on the 2009 doors file; 1,133 and 4,669 on the other two.

`native_segments::walk_selected` reads a partition so where the schema has no `SegmentMarker` and the header word is 4 or 5. It gives each section as one group of its channel, with its own record count and body bytes as the group's declared counts: no marker declares them on these releases. It checks each record's two lengths, each section's close, the section lengths and ids against section 1, the final word and the terminal's size. A 2008 section of channel 102 or 103 is given in a copy, each record with its id written in, so `group_records` frames it as 2009's. `native_document::FRAMED_RELEASES` is now 2008 to 2027.

## 3. The records

`probe_re280_native_framing_pre2023 FILE`:

| file | release | groups | graphs decoded | owner id agrees | Element base | saved parameter values |
|---|---|---:|---:|---:|---:|---:|
| bridge | 2008 | 15 | 17,769 of 17,949 | 17,769 | 17,949 | 10,925 |
| doors | 2009 | 9 | 24,793 of 25,053 | 24,793 | 25,053 | 18,074 |
| the small project | 2009 | 3 | 1,133 of 1,133 | 1,133 | 1,133 | 267 |
| the schedule | 2010 | 3 | 4,656 of 4,669 | 4,656 | 4,669 | 2,275 |

Every element the element table lists has one current record. The 453 graphs that do not decode are 431 `VarSketch` (`VarParam.m_pSubst`, a pointer with modifier 4, as on 2011 to 2017), 20 `RefPlane` (a non-finite double) and 2 `Viewport`. Each Element carries the five fields 2014 dropped (RE-510 §2.3) and decodes through the graph decoder.

`NamedParam`, a family type's parameter slot, has no `m_reporting` before Revit 2011. The saved-metadata reader required it, so the parameters of 429 `FamilySymbol` records (167, 247 and 15) were refused. On these releases, whose Elements alone hold `m_groupMemberships` (RE-510 §2.3), a slot with no such field is now read as not reporting, and every record whose graph decodes has its saved metadata read. From 2011 every slot holds the field, and one without it is still refused.

## 4. What changes

- `rvt-elements` and Python give the elements of the four files their saved parameters, where they had none: 721, 1,154, 54 and 8 values on the elements `iter_elements` walks (102, 134, 9 and 1). Everything else they print is identical.
- `native_element_parameters::PARAMETER_RELEASES` is now 2008 to 2027. Every other reader keeps `NATIVE_RELEASES`.
- `rvt-ifc` writes the same IFC as `main`, apart from its timestamp, on the four files, the nine files of 2011 to 2014 RE-510 read, Autodesk's 2015 `rac_advanced`, the BIM4LCA office as built and R2025's `13_Rooms_Stairs`. `rvt-elements` prints the same bytes as RE-510's on all of those.
- The values have nothing to be held to. As a check of sense, the bridge's family lengths are whole millimetres (24.6063 ft, 7,500 mm; 1.1483 ft, 350 mm). Its ElementId values name materials (`Concrete - Cast-in-Place Concrete`), and the doors file's name nested types (`frame`, `molding`).
- Since RE-515 names more built-in parameters (#2303) the doors file has 1,175 values, 21 more. The 2008 and the 2010 file keep theirs, and so do all three files' elements and graphs (puzzbobb, on `main` at 581a6137, 2026-12-23).
- `tests/pre2011_native_records.rs` (`local`, `RVT_PRE2011_DIR`) holds the four files to §3's counts and these values. It passed on the 2008 file, the doors file and the 2010 file with §3's rule for `m_reporting` as it is now (2026-12-23). The small 2009 project is no longer held.
- `tests/one_member_partitions.rs` holds the reader to §2 in CI, with hand-made bytes in both forms: the three sections, a section that doesn't close or lists another element or another number of them, two lengths that disagree, a member that goes on past its third section or is cut at any byte, and a terminal past one page.

## 5. Reproduce

```bash
cargo build --profile ci -p rvt-probes --example probe_re280_native_framing_pre2023
target/ci/examples/probe_re280_native_framing_pre2023 FILE.rvt   # §3
rvt-elements FILE.rvt > FILE.json                                 # §4
RVT_PRE2011_DIR=DIR cargo test --profile ci --test integration -- pre2011_native_records
```

## 6. Sources

The changes in this report are based on public byte observations of the files above (CLEANROOM.md source 1). No Autodesk SDK source, ODA SDK source, leaked documentation, NDA material or decompiled Revit code was used, and no code was copied or translated from another implementation.
