# RE-633: bits 1, 6 and 15 of the flag word against the element's own fields

**Date:** 2026-12-27
**Issue:** #223 (the flag word at `+0x46`). Follows RE-630, which read the word behind the modification-history blocks and found bit 1 on a group as "owned by a view" true on 634 of 635 groups, and RE-632.
**Files:** the 25 pinned 2024 to 2027 saves of `research/autodesk-sample-projects.tsv`, fetched with `tools/fetch-autodesk-samples.sh`, and Core Interior (Revit 2024). None is committed.
**Probe:** `probes/examples/probe_re633_flag_word_bits_1_6_15.rs`
**Result:** positive, with one exception on the pinned files. Bit 15 (`0x8000`) is set only with bit 6 (`0x40`), and bit 6 only with bit 1 (`0x2`), on every record. Each bit is on every record of most classes that have it. On each class where it varies, one reading of the record's own fields or header holds. The one exception is 4 lines of a family document stored in the project. No one field covers every class. On groups bit 1 follows the members: a group has it exactly when every member has it (635 of 635, RE-630's exception among them), which bits 6 and 15 do not do. Bit 1's readings share a sense: the record is not a placed model element (a view's or a sketch's element, an inactive or annotation type, an unloaded link, a group of nothing else). Nothing ships: no reader uses the word.

## 1. What the probe reads

- **The word, the class and the header:** as RE-630 reads them, behind the record's modification-history blocks, from each partition's leading record chain (RE-35). The header gives the category and the owner view.
- **The fields:** the graphs of `CurveElem`, `FamilyInstance`, `ElementGroup`, `RoomElem`, `ZoneElement`, `FamilySymbol`, `SysMullionFamSym`, `SysPanelFamSym`, `RvtLinkSymbol`, `FaceSplitter`, `ReferencePoint` and `Family`, read with `native_document::extract_graphs`.
  - A `FamilySymbol` names its family in `m_familyId`. The `Family` record holds `m_isModel`.
  - For a family instance whose owner (`m_ownerElemId`) is set, the owner's class is read from the chain.
  - A group lists its members in an `ElementIdIndexPairSet`. Its reference planes (`Plane`) carry an envelope (`m_Envelope.m_corners`). On a group with no model extent it is the empty box, corners (1, 1) and (0, 0).
- **The box:** the `Outline` in each record's header, behind the word (RE-32, RE-80), where the record has one.
- **Imports from the header alone:** an `ImportInstance`'s owner view. A `MasterImportSymbol` or `SlaveImportSymbol` is paired with the import instance of its header category, if the project holds one.

## 2. The three bits nest

| over the 26 pinned files | records |
|---|---:|
| all | 536,461 |
| with bit 1 | 354,741 |
| with bit 6 | 66,243 |
| with bit 15 | 63,956 |
| bit 15 without bit 6 | 0 |
| bit 6 without bit 1 | 0 |

## 3. Bit 1

### On a group, it follows the members

A group has bit 1 exactly when every member it lists has it. The rule is bit 1's own: it fails for bits 6 and 15.

| a group has the bit when no member is without it | true, set | true, clear | false, set | false, clear |
|---|---:|---:|---:|---:|
| bit 1 | 150 | 0 | 0 | 485 |
| bit 6 | 80 | 0 | 29 | 526 |
| bit 15 | 46 | 0 | 63 | 526 |

Every one of the 635 groups has a member in the chain. The rule covers RE-630's exception and takes one reading where "owned by a view, or no model extent" takes two. It also says the bit has one sense across the classes a group can hold: a group with any wall, pipe, model line or other element without the bit is without it.

### A group's box

A group's record has a box of its own, and so do many of its members'. All 485 groups without bit 1 have one. Against the union of their members' boxes:

| members taken | group's box is the union | is not |
|---|---:|---:|
| all | 463 | 22 |
| those without bit 1 | 484 | 1 |
| all but sketches (`VarSketch`) and lines with bit 1 | 485 | 0 |

- **Lines and sketches with the bit are left out.** That is what decides the 22 groups, all on Snowdon Towers Architectural 2024. Lines without the bit are counted.
- **A room with the bit is counted** in the one group where it matters: 19276 on Core Interior, whose box follows room 16338 out to x = -29.07. So the bit does not mean "left out of the model's extent".
- **Groups with the bit:** the 75 of the 150 that have a box have the union of all their members' boxes.

Having a box does not decide the bit either: 60,720 records with a box have it (sketch lines, rooms, inactive types, scope boxes, base points) and 173,731 do not.

### Per class

| class | reading | true, set | true, clear | false, set | false, clear |
|---|---|---:|---:|---:|---:|
| `FamilySymbol` | inactive (`m_active` false), or its family is not a model family (`m_isModel` false) | 2,920 | 0 | 0 | 8,297 |
| `SysMullionFamSym` | inactive | 31 | 0 | 0 | 4,088 |
| `SysPanelFamSym` | inactive | 33 | 0 | 0 | 2,610 |
| `RvtLinkSymbol` | not loaded (`m_shouldLoadSource` false) | 4 | 0 | 0 | 28 |
| `ReferencePoint` | in a family (`m_famId` set) | 36 | 0 | 0 | 3,362 |
| `ElementGroup` | no member without the bit | 150 | 0 | 0 | 485 |
| `ElementGroup` | owned by a view (`m_ownerDBViewId`), or no model extent | 150 | 0 | 0 | 485 |
| `FaceSplitter` | owned by a view | 5 | 0 | 0 | 8 |
| `FamilyInstance` | owned by a view, or by a `PartMaker` | 1,600 | 0 | 0 | 97,153 |
| `CurveElem` | owned by a view, a member of a sketch (`SketchMembership`), an area boundary (`m_isAreaMeasurementScheme`) or a 3D path curve (`Path3dMembership`) | 53,060 | 4 | 0 | 943 |
| `RoomElem` | no `ElectricalLoadAreaData` | 2,601 | 0 | 0 | 50 |
| `ImportInstance` | owned by a view (header) | 16 | 0 | 0 | 2 |
| `MasterImportSymbol` | its import is owned by a view, or the project holds none | 16 | 0 | 0 | 2 |
| `SlaveImportSymbol` | the same | 8 | 0 | 0 | 6 |

RE-630's table of bit 7 had 30, 16 and 8 records of the link and import symbols on these files, against 32, 18 and 14 here. The counts here are the right ones for the imports. RE-630 added up its probe's lines, and the probe left a class out of a file where none of its records had bit 7: `rst_basic`'s 4 links, one on each save, and Core Interior's 2 and 6 imports. Its table is corrected. The files have 34 links: 2 on Core Interior have no field record that decodes, so no reading here covers them.

- **Symbols:** of the active symbols, those of tag, annotation, title block and other non-model families have it (1,253), model families' do not (8,297). Every inactive symbol has it (1,667). `Family.m_is2d` does not separate them: detail-item and profile families are 2D and clear. Nor does use: placed title blocks and annotations have it.
- **Groups:** RE-630's exception, the nested model group on Snowdon Towers Architectural 2024 (`0x102a`) with no owner view, has the empty envelope: 217 of its type's members are excluded from it. No group without bit 1 has the empty envelope.
- **Imports:** the 2 clear are Core Interior's model imports, with no owner view, and their symbols.
- **Lines:** bit 1 adds to bit 6's lines the railing path curves and the other 3D path curves (1,306).
- **Not explained:** `SketchGrid`, 23 of 1,610 clear. No field of their records differs from the set grids'. Each was created just after its view (its ElementId is the view's plus 7 or 8), and its word carries bits 5 and 8 (`0x128`, `0x928`, `0x938`), which no set grid has.

## 4. Bit 6

| class | reading | true, set | true, clear | false, set | false, clear |
|---|---|---:|---:|---:|---:|
| `CurveElem` | owned by a view, in a sketch or an area boundary | 51,754 | 4 | 0 | 2,249 |
| `FamilyInstance` | owned by a view, or by a `PartMaker` | 1,600 | 0 | 0 | 97,153 |
| `ElementGroup` | a detail group (`m_isDetailPresentationType`) | 109 | 0 | 0 | 526 |
| `RoomElem` | no `ElectricalLoadAreaData` | 2,601 | 0 | 0 | 50 |
| `ZoneElement` | no `AreaBasedLoadData` | 333 | 0 | 0 | 46 |
| `FaceSplitter` | owned by a view | 5 | 0 | 0 | 8 |
| `ImportInstance` | owned by a view | 16 | 0 | 0 | 2 |
| `MasterImportSymbol`, `SlaveImportSymbol` | as bit 1 | 24 | 0 | 0 | 8 |

- **Lines:** detail lines, sketch lines and area boundaries have it. Model lines outside a sketch, room, space and load-area separation lines, and 3D path curves do not.
- **The 4 lines:** clear in all three bits, and members of a sketch with no owner view. They are records of a family document stored in the project: their header names family 1982107, which has its own views, levels, reference planes and sketches in the chain, on Snowdon Towers Architectural 2024. The two other lines of their sketch have the bits. The four differ from them in `m_famElemVisibility.m_flags` (57406 against 57344) and their sketch plane, but neither separates them across the file: 5 other family lines with 57406 have the bits, and the sketch planes' words do not divide sketch lines. Of the 796 lines with a family (`m_famId`) and a sketch, the other 792 have the bits.
- **Family instances:** the 1,584 owned by a view, and the 16 on `rst_basic` 2026 and 2027 owned by a `PartMaker`.
- **Bit 6 always set:** for example `FilledRegion`, `ImageInstance`, `PlanRegion`, `RevisionCloud`, `PropertyLineSegment`, `PathOfTravel`, `VolumeOfInterest`, `GenericZone`, `RbsWireCurve`.

## 5. Bit 15

| class | reading | true, set | true, clear | false, set | false, clear |
|---|---|---:|---:|---:|---:|
| `CurveElem` | as bit 6 | 51,754 | 4 | 0 | 2,249 |
| `ElementGroup` | a detail group | 109 | 0 | 0 | 526 |
| `FamilyInstance` | owned by a `PartMaker` | 16 | 0 | 0 | 98,737 |
| `RoomElem` | a room or space: no `ElectricalLoadAreaData` and not an area (`m_areaSchemeId` -1) | 2,389 | 0 | 0 | 262 |
| `ZoneElement` | never | 0 | 0 | 0 | 379 |
| `ImportInstance`, `MasterImportSymbol` | as bit 6 | 32 | 0 | 0 | 4 |
| `SlaveImportSymbol` | the project holds no import of its category | 0 | 0 | 0 | 14 |

So bit 15 is bit 6 without the view-owned family instances, the areas, the zones and the slave symbols of a project's own imports.

## 6. The wider local corpus

On the 103 2024 to 2027 saves of puzzbobb's local corpus (some of them saves of the pinned projects, the rest their own models and the Snowdon Towers 2025 models; not shareable), 989,678 records, the nesting holds without exception, and so does every reading of the symbol, link, group, room, zone, face splitter and import instance classes (18,479 family symbols, 943 groups among them). A group has bit 1 exactly when every member has it on all 943, against 187 misses for bit 6 and 245 for bit 15. Leaving out sketches and lines with bit 1, the group's box is the union of its members' on all 446 groups without the bit; the 44 it decides are on two more saves of Snowdon Towers Architectural. Where the project holds no import of their category, 1,628 slave import symbols of the built-in import category (-2000196, the imports inside loaded families) have all three bits. The exceptions:
- the same 4 lines, on two saves of Snowdon Towers Architectural;
- 8 sketch lines on Snowdon Towers Site 2025, clear in all three bits. Like the 4, their header names a family; each has a `SkeletonCurveData` and faces of its own;
- 2 family instances on `rst_advanced` owned by a `TrussElement`, set in all three bits;
- 13 reference points in a family and clear. 11, on Snowdon Towers Site 2025, are free points: they have no `PointOn…` or `PointRelativeToPoint…` data, where the 47 set points of that file all do. 2 are on one other model;
- on three Japanese models, 10 master import symbols of the built-in category, clear, whose words (`0x1a8`, `0x9a8`) carry bits 5 and 8 like the sketch grids of §3, and 4 slave symbols with bit 15 whose import the project holds.

## 7. Not done

- A single field for any of the three bits across classes.
- What Revit uses bit 1 for. The box of a group is evidence on lines and sketches only, and from one model.
- The 23 sketch grids, the 4 and 8 lines of family documents, and the local exceptions of §6.
- Revit 2023 and earlier, as RE-630.

## 8. Reproduce

```bash
tools/fetch-autodesk-samples.sh samples 2024 2027
for f in samples/*.rvt; do
  cargo run --profile ci -p rvt-probes --example probe_re633_flag_word_bits_1_6_15 -- "$f"
done
```

Core Interior isn't one of the fetched samples; give its path the same way.

Each run prints a `claim` line per bit, class and reading with its four counts and the first ten records that break it, the group box comparisons and member counts of §3, a `records` line with the nesting counts of §2, and per bit the classes where it varies. It prints counts, ElementIds and words, no coordinate.
