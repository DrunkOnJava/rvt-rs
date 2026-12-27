# RE-635: fifteen bits of the flag word against the record's own cells and fields

**Date:** 2026-12-27
**Issue:** #223 (the flag word at `+0x46`). Follows RE-630, which read the word behind the modification-history blocks and found that bit 11 is not a room's airflow, and RE-631 (#2583) and RE-632 (#2584), which read bit 12 on walls and on MEP curves.
**Files:** the 25 pinned 2024 to 2027 saves of `research/autodesk-sample-projects.tsv`, fetched with `tools/fetch-autodesk-samples.sh`, and Core Interior (Revit 2024). None is committed.
**Probe:** `probes/examples/probe_re635_flag_word_cells_and_kinds.rs`
**Result:** positive. Bit 11 has one reading for every class: the element holds a cell whose class name ends in `PatternHelper`, on 535,709 of 535,709 decoded records. Bits 2, 5, 8, 9, 10, 12, 13, 14, 19, 20, 21, 22, 24 and 26 are read per class, in 31 readings that each hold on every record of these files. Two more rows relate a bit to the same bit of another record. The readings were searched for on these same files, some rest on few records, and 35 records of a wider corpus break one (§6). Bit 16 is not explained: the same symbol gains or loses it between saves with no decoded field changing. Nothing ships: no reader uses the word.

## 1. What the probe reads

- **The word and header:** as RE-630 reads them, from each partition's leading record chain (RE-35). The header gives the category, family, owner view and design option.
- **The fields:** every record's graph, of every class on the chain, read with `native_document::extract_graphs`. 541,839 records are on the chain and 535,709 decode to a graph. RE-630 has 536,461 for the same files, as it counts ElementIds: some have more than one record.
- **How the readings were found:** by scoring each decoded field, and pairs of fields, against each bit, mostly on the 2024 files, then testing the best on all 26. The pinned files are therefore not independent of the search. The wider local corpus (§6) tested the readings, and some were corrected on it; §6 says which.

## 2. Bit 11 (`0x800`): a pattern cell

An element's `m_cellList` points at a `CellList`, whose `m_cells` are small objects attached to the element. One kind has a class name ending in `PatternHelper`: `FamilyInstancePatternHelper`, `HostObjPatternHelper`, `VWallPatternHelper`, `FamilySymbolPatternHelper`, `CeilingAndFloorPatternHelper`, or plain `PatternHelper` on elements with no geometry.

| the graph holds one | set | clear |
|---|---:|---:|
| yes | 200,981 | 0 |
| no | 0 | 334,728 |

- **It can look like age:** in `rac_basic`, categories, fonts, fill patterns and styles with low ElementIds have the bit and later ones mostly do not. The ones with the bit hold a plain `PatternHelper`; the others hold none.
- **Why RE-630's airflow reading failed:** a room has the bit when it holds the cell, whatever its airflow.
- **What the cell is for** is not measured.

## 3. The other bits, by class

Each count is over the 26 files.

| bit | class | reading | true, set | true, clear | false, set | false, clear |
|---|---|---|---:|---:|---:|---:|
| 2 (`0x4`) | `GStyleElem` | `m_categoryId` is built-in (negative) | 36,415 | 0 | 0 | 26,354 |
| 2 (`0x4`) | `CategoryElem` | no `m_ownerId`, and its parent is not -2000196 | 2,125 | 0 | 0 | 22,718 |
| 2 (`0x4`) | `SunAndShadowSettings` | no owner view | 491 | 0 | 0 | 1,999 |
| 2 (`0x4`) | `BrowserOrganization` | `m_bDefault` false | 188 | 0 | 0 | 92 |
| 5 (`0x20`) | `FamilyInstance` | no owner view | 97,169 | 0 | 0 | 1,584 |
| 8 (`0x100`) | `FamilyInstance` | no owner view | 97,169 | 0 | 0 | 1,584 |
| 5 (`0x20`) | `RoomElem` | a room or space, not an area (-2003200) | 2,439 | 0 | 0 | 212 |
| 8 (`0x100`) | `RoomElem` | a room or space, not an area (-2003200) | 2,439 | 0 | 0 | 212 |
| 5 (`0x20`) | `ReferencePoint` | its header names no family | 3,362 | 0 | 0 | 36 |
| 8 (`0x100`) | `ReferencePoint` | its header names no family | 3,362 | 0 | 0 | 36 |
| 5 (`0x20`) | `SysMullionFamSym`, `SysPanelFamSym` | `m_active` | 6,698 | 0 | 0 | 64 |
| 8 (`0x100`) | `CurveElem` | its category is not a sketch category | 27,496 | 0 | 0 | 26,511 |
| 9 (`0x200`) | `ExtrusionElem` | `m_cutting` false (a solid, not a void) | 38 | 0 | 0 | 10 |
| 10 (`0x400`) | `ExtrusionElem` | `m_cutting` false | 38 | 0 | 0 | 10 |
| 9 (`0x200`) | `FilledRegion` | its header names a family | 7 | 0 | 0 | 347 |
| 12 (`0x1000`) | `CurveElem` | `CurveElemDriver.m_controlJoinsSet` not empty (an end joined) | 46,481 | 0 | 0 | 7,526 |
| 12 (`0x1000`) | `FamilyInstance` | joined, in a space, or one of three kinds (§4) | 35,816 | 0 | 0 | 62,937 |
| 12 (`0x1000`) | `Floor` | `m_oUserData` set | 62 | 0 | 0 | 581 |
| 12 (`0x1000`) | `AllPlanTopologies` | a `PlanTopologies.m_set` has an entry | 30 | 0 | 0 | 185 |
| 13 (`0x2000`) | nine style classes | no pattern cell | 73,026 | 0 | 0 | 4,661 |
| 13 (`0x2000`) | `GStyleElem` | no pattern cell, and no `m_materialElemId` | 50,778 | 0 | 0 | 11,991 |
| 13 (`0x2000`) | `SketchPlane` | has a `DummyPlaneRef`, no `Path3dMembership`, and no design option | 2,498 | 0 | 0 | 8,089 |
| 14 (`0x4000`) | `ExtrusionElem` | has a `FamilyGeomCombinationMembership` | 15 | 0 | 0 | 33 |
| 19 (`0x80000`) | `CurveElem` | has a `SketchMembership` | 25,280 | 0 | 0 | 28,727 |
| 20 (`0x100000`) | `CurveElem` | one of its objects has `m_oLastAssocProp` set | 739 | 0 | 0 | 53,268 |
| 21 (`0x200000`) | `SysMullionFamSym`, `SysPanelFamSym` | `m_refs` not empty | 6,589 | 0 | 0 | 173 |
| 22 (`0x400000`) | `FamilyInstance` | belongs in a space and has none (§5) | 1,922 | 0 | 0 | 96,831 |
| 24 (`0x1000000`) | `CurveElem` | its category is a sketch category | 26,511 | 0 | 0 | 27,496 |
| 24 (`0x1000000`) | `VarSketch` | `m_userId` set | 2,831 | 0 | 0 | 41 |
| 26 (`0x4000000`) | `CategoryElem` | no `m_ownerId` | 2,278 | 0 | 0 | 22,565 |
| 26 (`0x4000000`) | `ImageHolder` | `m_idImageSymbol` set | 137 | 0 | 0 | 6 |

**Two rows that relate two records.** They hold as well, but they test the bit against the same bit of another record, so they don't say what it means:

| bit | class | relation | true, set | true, clear | false, set | false, clear |
|---|---|---|---:|---:|---:|---:|
| 8 (`0x100`) | `ElementGroup` | at least one member has bit 8 | 560 | 0 | 0 | 75 |
| 26 (`0x4000000`) | `GStyleElem` | built-in category, or its category has the bit and the style is in no family | 40,016 | 0 | 0 | 22,753 |

- **Bits 5 and 8** agree on family instances, rooms and reference points. They differ on lines and on groups, and bit 5 on symbols is `m_active` (RE-630).
- **Bit 8 on a group** follows its members (`ElementIdIndexPairSet`): set when any member has it. RE-633 (#2584) finds bit 1 set when every member has it.
- **Bits 8 and 24 on lines are opposites**, and the category alone decides them. No category has lines of both kinds. The sketch categories are -2000045 (sketch lines), -2000067, -2000068, -2000069, -2000070, -2000945 and -2000954, plus -2009603 and -2009604, which only the local corpus has. This is a list read off the files, not a field.
- **Bit 12 on a line** is RE-631's reading of a wall: the driver's `m_controlJoinsSet` lists its joined ends.
- **Bit 19 is not bit 24:** of the lines on the chain (the probe's `chain` lines), 1,306 have bit 24 and not 19, and 75 have bit 19 and not 24.
- **Bits 2 and 26** read as "the project's own, not a family's or a view's" on styles and categories. -2000196 is the parent of the imports inside loaded families.
- **The nine style classes of bit 13:** `CategoryElem`, `ParamElemFamily`, `ParamElemExternal`, `FontElem`, `FillPatternElem`, `LinePatternElem`, `HVACLoadSpaceTypeElem`, `DBDrawing` and `ParamBinding`. On other classes many records have neither bit, so bit 13 is not the opposite of bit 11 in general.
- **Bit 20 on a line** is a separate reading from RE-630's (a beam, on `FamilyInstance`).
- **Small samples:** the `ExtrusionElem`, `ImageHolder`, `AllPlanTopologies` and `FilledRegion` rows rest on 48, 143, 215 and 354 records.

## 4. Bit 12 on a family instance

The bit is set exactly on an instance that has at least one of:
- a `Connector` that names another element other than its system, as RE-632 reads a pipe;
- a space: its `FamInstDesignPropertyManager` or `ElectricalFamInstDesignPropertyManager` has `m_idSpace` set;
- structural data: `StructFramUserData`, `StructColumnUserData` or `StructFootingUserData`;
- a `RailingSupportInstCell` (a baluster or railing support);
- a `FlexGeomInstFamRef` (an instance placed on reference points).

So a join alone, as on a wall (RE-631) or an MEP curve (RE-632), is too narrow here: an unconnected light in a space has the bit. The last kind rests on 1 pinned instance.

## 5. Bit 22: an MEP element that is in no space

The categories below are a list read off these files, not a field or a known rule of Revit's.

Bit 22 is never set where `m_idSpace` is set. Where it is -1, the bit is set exactly on instances that:
- have an electrical connector (`MEPFamilyConnectorDataElectrical`); or
- are lighting fixtures (-2001120), electrical equipment (-2001040), mechanical equipment (-2001140) or plumbing equipment (-2008234), with or without one; or
- are air terminals (-2008013) with a duct connector; or
- are plumbing fixtures (-2001160) in a 2027 file.

Pipe and duct fittings, accessories and other instances with no space are clear. The plumbing-fixture line rests on 12 instances of `rac_basic`: clear in 2026, set in 2027. No other 2027 pinned file has a plumbing fixture outside a space.

## 6. The wider local corpus

102 other 2024 to 2027 saves read (some are saves of the pinned projects, the rest cannot be shared), 981,661 decoded records. Bit 11 holds on all of them: 225,571 set, 756,090 clear. 35 records break another reading:

| bit | class | records | what breaks |
|---|---|---:|---|
| 5 and 8 | `ReferencePoint` | 13 | the header names a family, and both bits are set |
| 12 | `FamilyInstance` | 5 | plumbing fixtures of one file that are in a space and have no `Connector`, with the bit clear |
| 14 | `ExtrusionElem` | 14 | the bit with no `FamilyGeomCombinationMembership`, all in one file |
| 19 | `CurveElem` | 3 | a `SketchMembership` without the bit, all in one file |

These parts were corrected on this corpus, so it does not test them: mechanical equipment and the duct connector in bit 22, the two extra categories of bit 24, "in no family" for styles in bit 26, the instances placed on points in bit 12, and `Path3dMembership` in bit 13 on a `SketchPlane`.

## 7. Not explained

The counts of bits 3, 16 and 25 are over all 541,839 records of the chain, and the probe prints them.

- **Bit 16 (`0x10000`):** 1,181 records, 1,049 of them `FamilySymbol` and the rest views, none with bit 21. It changes between saves of one project. `rme_advanced` has it on 134 symbols in 2024, none in 2025 or 2026, and 134 in 2027. From 2026 to 2027, 123 of the 134 gained it with no compared field changing (the first three objects of each class, and the first twelve entries of each list). That points to a state of the save, not a property of the element, but what sets it is not known.
- **The smaller classes** where bits 2, 5, 8, 9, 13, 14 and 26 vary, such as `ImageSymbol`, `SketchGrid`, `FaceSplitter` and `GeoLocation`.
- **Bit 3** is set on every record (541,839).
- **Bit 25** is set on every `Hub` record (3,360) and on no other.
- Releases before 2024.

## Reproduce

```bash
tools/fetch-autodesk-samples.sh
cargo run --profile ci -p rvt-probes --example probe_re635_flag_word_cells_and_kinds -- MODEL.rvt
```
