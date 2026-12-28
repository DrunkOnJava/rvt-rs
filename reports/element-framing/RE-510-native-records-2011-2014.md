# RE-510: the native records of Revit 2011 to 2014, and their saved parameters

**Date:** 2026-12-06
**Issues:** follows RE-280 (the native framing on 2015 to 2022), RE-281 (saved parameters on 2015 to 2022), RE-259 and RE-260 (2008 to 2014 files open and their partition element records read)
**Probes:** `probes/examples/probe_re280_native_framing_pre2023.rs` (RE-280's, run unchanged on these files, one file and the pair of §4); `probes/examples/probe_re510_elem_table.rs` (a file's `Global/ElemTable` around the end of its rows, §2.2)
**Artefacts:**
- The committed 2013 family `tests/fixtures/families/empty.rfa` (MIT, DynamoDS/RevitTestFramework, sha256 `5f194a9a70a2…`).
- Autodesk's `rac_advanced_sample_project.rvt` of Revit 2015 as `research/autodesk-sample-projects.tsv` pins it (`0d1d77ebf281…`), fetched from Autodesk's host and not stored.
- Local only, never committed, closed source: a Revit 2013 save of the same `rac_advanced` sample (`b879b74eaee2…`, the copy RE-259 measured), and eleven other files of Revit 2008 to 2014 (§1 lists them with their hashes).

**Status:** positive for Revit 2011 to 2014; negative for 2008 to 2010. Five differences from 2015 stopped the native reader on 2011 to 2014. Read, every record group of the nine files of 2011 to 2014 frames as on 2015 to 2017, 98.7 to 99.4 per cent of the declared elements' graphs decode, and the Element base decodes on every record (§2, §3). The saved parameters of the 2013 `rac_advanced` equal its 2015 save's: 59,683 of 59,683 values both hold, through `rvt-elements` (§4). `rvt-elements` and Python give the elements of these files their saved parameters. No default export changes (§5). Revit 2008 to 2010 store a partition as one gzip member with no record channels, which this does not read (§6).

## 1. The files

| file | release | sha256 | declared elements |
|---|---|---|---:|
| a road bridge | 2008 | `8843cc306643…` | 17,949 |
| a project of six doors | 2009 | `e5210c8d8b21…` | 25,053 |
| a small project | 2009 | `e03dc3b19faa…` | 1,133 |
| a schedule of duct terminals | 2010 | `7b04b3f5feb9…` | 4,669 |
| project A | 2011 | `29efe434e063…` | 10,291 |
| project B | 2011 | `857099f6839b…` | 45,735 |
| project C | 2011 | `68a593c977f5…` | 41,885 |
| a generator schedule (`.rfa.rvt`) | 2011 | `8cc4fa0f7adc…` | 38,992 |
| a small project | 2012 | `f08a166defa6…` | 8,884 |
| a simple building | 2012 | `aacf26fc56e8…` | 29,683 |
| `empty.rfa` (committed) | 2013 | `5f194a9a70a2…` | 2,858 |
| `rac_advanced` 2013 save | 2013 | `b879b74eaee2…` | 54,707 |
| a project | 2014 | `366be21d9510…` | 24,069 |

No Revit IFC export of any of them is held. Autodesk's download host serves its sample projects from 2015 on only (2012 to 2014 `rac_advanced`, `rac_basic`, `rst_basic` and `rme_basic` all return 404).

## 2. What stopped the reader, and what is read now

`native_document::extract` admitted Revit 2015 to 2027. RE-280's probe rebuilds its preamble one stream at a time and runs on any release. On these files it stopped at five places.

### 2.1 The schema has no GUID lists before 2014

`schema_registry::parse` read a `u32`-counted list of 16-byte entries after each class's fields. A schema written before Revit 2014 has none: RE-259 found this for the partition reader's grammar (`formats::schema_classes`), and `schema_registry::parse` failed on every 2008 to 2013 file (`schema declared field budget`). It now reads with the lists and, where that fails, without them. Each reading must consume the stream to its terminator. Every file of 2008 to 2013 reads without them (2,239 classes on 2008 to 3,519 on 2013), every file of 2014 to 2027 with them as before.

### 2.2 The element table's identifier source is a shared object

`Global/ElemTable` ends with a pointer word, `IdentifierSource`'s class tag, the flags, the source's fields and four zero bytes. Revit 2015 on writes the pointer word as `u32::MAX`, an object not shared; Revit 2008 to 2014 write a shared-object token (2 on the 2014 file). The object follows inline either way, as the graph decoder reads any token that is not 0. `native_index::parse` required `u32::MAX`, so it refused every file of 2008 to 2014. It now reads any token but 0 (null) before 2015, and still requires `u32::MAX` from 2015 on. The table then reads on all thirteen files with 28-byte rows.

### 2.3 An Element of 2008 to 2013 has more fields

`Element` has 20 fields from Revit 2014. 2011 to 2013 have one more, `m_famParamDrivenData` (an array of `ParamIdPair`), before `m_cellList`. 2008 to 2010 also have three helper pointers before the parameter sets and `m_groupMemberships` before `m_constrInfo`, so 25. `native_element::decode_base` checked 20 fields by position. It now checks the 20 by name and in order, and allows these five besides where the schema has no GUID lists, which is on every release before 2014 (§2.1). An Element with them is read through the graph decoder (`read_base_by_graph`), which reads every field the schema declares. The Element base then decodes on every record of 2011 to 2014.

### 2.4 No extensible storage before 2012

The schemas of 2008 to 2011 have no `ESSchemaStorage` class: extensible storage came with Revit 2012. `native_es_catalog::decode` required one schema storage in `Global/Latest`. Where the schema has no such class, the catalogue is now empty without reading the stream. From 2012 on (every file here holds the class) it is read as before.

### 2.5 Revit 2011's partitions write their segments with no class tag

From Revit 2012 a partition is an 8-byte header and markers, each opening with its class tag: `ContentMarker`, `SegmentMarker` with its gzip member, `SegmentCheckback`. Revit 2011's schema has none of these classes, and its partitions write the same segments with no tag:

- an 8-byte header whose first word is 6 (7 on 2012, 4 on 2008 and 5 on 2009 and 2010);
- per segment: `m_continuationBits`, `m_segmentSize`, `m_uncompressedSize`, `m_objectCount` (the last two in the other order from 2012's), the channel as a `u64`, the gzip member (`m_segmentSize` less 8 bytes), and the size again as the checkback;
- a word of 0 where the flags would be, then an opaque terminal under one storage page (1,738 bytes on the 2011 files' 9 partitions together).

`native_segments::walk_selected` reads this layout where the schema has no `SegmentMarker` and the header word is 6. On the four 2011 files, every one of their 9 partitions walks to its terminal: 830 segments, every member inflating to its end with its checkback equal to its size. The continuation flags are 2012's (flag 2 continues into the next segment, 1 from the previous). The 353 bytes after the data of each full stored page are left out first, as on every release (RE-518). `tests/tagless_segments.rs` holds the reader to this layout with hand-made bytes, since no Revit 2011 file is in the repository: groups of one and two segments, a wrong checkback or size, a group that never ends, one past its budget, a terminal past one page, and a partition cut at every byte.

## 3. The records

`probe_re280_native_framing_pre2023 FILE`:

| file | release | groups framed | records framed (ch. 102) | graphs decoded | Element base | saved parameter values |
|---|---|---:|---:|---:|---:|---:|
| project A | 2011 | 50 of 50 | 10,292 | 10,188 of 10,291 | 10,291 | 6,410 |
| project B | 2011 | 272 of 272 | 45,736 | 45,160 of 45,735 | 45,735 | 29,672 |
| project C | 2011 | 223 of 223 | 41,886 | 41,437 of 41,885 | 41,885 | 26,916 |
| generator schedule | 2011 | 213 of 213 | 39,262 | 38,527 of 38,992 | 38,992 | 26,557 |
| the small project | 2012 | 40 of 40 | 8,888 | 8,832 of 8,884 | 8,884 | 6,175 |
| the simple building | 2012 | 172 of 172 | 29,721 | 29,412 of 29,683 | 29,683 | 21,872 |
| `empty.rfa` | 2013 | 12 of 12 | 2,859 | 2,842 of 2,858 | 2,858 | 1,186 |
| `rac_advanced` 2013 | 2013 | 529 of 529 | 54,708 | 54,042 of 54,707 | 54,707 | 37,263 |
| the 2014 project | 2014 | 132 of 132 | 24,072 | 23,818 of 24,069 | 24,069 | 19,168 |

Every group of channels 101 to 103 frames as on 2015 to 2017: a `u32` id, on channels 102 and 103 one more word, the length, the body and the length again. Each group's declared object count equals its records. Its declared body bytes equal its bodies plus the 4 bytes of each record's trailing length, the 2015 to 2017 rule (RE-280 §4). The owner id each decoded graph names equals the framed id on every record. Every file routes each element's current record by its stored revision.

The 2,846 graphs that do not decode are 2,731 `VarSketch` (`VarParam.m_pSubst`, a pointer with modifier 4, as on 2015 to 2017: RE-280 §5), 56 `RefPlane` and 8 `ProfileRefPlane` (a non-finite double), 50 `Viewport` and 1 `SiteSurface`.

## 4. Against the same model's 2015 save

The 2013 `rac_advanced` against its 2015 save (`probe_re280_native_framing_pre2023 OLD NEW`): 16,204 ElementIds are in both, every one with the same class. Of the 16,065 Element bases both decode, 15,815 are equal; 223 differ in `m_famId`, 23 in `m_locked` and 4 in `m_assocLevelId`. Over the 2,214 records with saved parameters in both, 6,262 values agree by parameter id and none differ; 7 are in the 2015 save only.

Through `rvt-elements`, which reads the saved parameters of the elements it walks (5,702 on the 2013 save): 59,707 values on the 2013 save and 60,492 on the 2015 save. Of the 59,683 values both hold (by element, parameter id, level and the record read), every one is equal in name, storage type, value and target name.

This is the only pair. The values of the other files of 2011 to 2014 are checked only by the framing and decoding of §3.

## 5. What changes

`native_document::FRAMED_RELEASES` (2011 to 2027) is the releases whose records frame. `NATIVE_RELEASES` (2015 to 2027) stays the releases the readers built on the records are measured on. Saved parameters (`native_element_parameters::read`, `PARAMETER_RELEASES`) are the only reader widened to 2011 to 2014. The reader of the parameters named for a property (RE-193, RE-283), which the default export uses, keeps 2015 on.

- `rvt-elements` and Python give the elements of the nine 2011 to 2014 files their saved parameters: 694 to 59,707 values a file, none before. Their other output is identical to `main`'s.
- `rvt-ifc` writes the same IFC as `main` apart from the export timestamp on the nine files, on Autodesk's 2015 and 2019 `rac_advanced`, on the BIM4LCA office as built and on R2025's `13_Rooms_Stairs`.
- `rvt-ifc --revit-property-sets` (RE-210) reads the saved parameters, so it now writes them on 2011 to 2014 files. No Revit export of such a file is held to score it.
- `tests/pre2015_native_records.rs` holds the committed 2013 fixture to §3's counts (2,858 records, 2,842 graphs, 87 saved parameter values on its walked elements). Since #2618 all 2,858 graphs decode: the 16 refused here are `VarSketch` records whose `VarParam::m_pSubst` is a null token (RE-323 §9).

## 6. Revit 2008 to 2010

The preamble now reads on all four files (§2.1 to §2.4). Their partitions have no segments: after the 8-byte header (4 or 5) a partition is one gzip member, 9.5 MB inflated on the 2008 file, with no channel, count or size around it. RE-260 reads element records in them by their markers. The native framing, a group of channel 101, 102 or 103 records with declared counts, is not there to read, and how the records are laid out inside the member is not studied here. `extract` refuses these releases as before ("native record framing is unvalidated"). RE-511 reads them: the member is the three channels' sections, one after the other.

## 7. Reproduce

```bash
cargo build --profile ci -p rvt-probes --example probe_re280_native_framing_pre2023 --example probe_re510_elem_table
P=target/ci/examples/probe_re280_native_framing_pre2023
$P FILE.rvt                         # §3, one file
$P RAC_ADVANCED_2013.rvt RAC_ADVANCED_2015.rvt   # §4
rvt-elements FILE.rvt > FILE.json  # §4, §5
cargo test --profile ci --test integration -- pre2015_native_records
```

## 8. Sources

The changes in this report are based on public byte observations of the files above (CLEANROOM.md source 1). No Autodesk SDK source, ODA SDK source, leaked documentation, NDA material or decompiled Revit code was used, and no code was copied or translated from another implementation.
