# RE-642: a stair's own record names every Level it repeats on, and the copies have Revit's GlobalIds

**Date:** 2026-12-25
**Issues:** #1977
**Supersedes:** the rule of RE-463 §3, which inferred the copies from the spans that a group's stairs leave uncovered
**Files and exports:** Autodesk's Snowdon Towers Architectural 2024 with Revit 24's export, and `rac_advanced` 2026 with Revit 26.5's (both local only); a project of our own with stairs that repeat, made and exported by Revit 2024 (in the repository, [`corpus/original-stairs-2024`](../../corpus/original-stairs-2024/README.md)), 2026 and 2027 (local only)
**Probe:** `probes/examples/probe_native_records.rs MODEL --class StairsElement`; **scorer:** `tools/re/multistory_copies_vs_ifc.py`
**Status:** positive, on files of Revit 2021 to 2027. The cell is read from Revit 2018 on, but no file of 2018 to 2020 at hand has a stair with one

## 1. What was missing

Revit has one stair for all the storeys it repeats on, and its export writes a copy on each. RE-463 found where the copies of three stairs of Snowdon Towers stand by the gaps between the other stairs of their group. It read no more than that in the file, so the rule ran on Revit 2024 only and reached no other project. On `rac_advanced` five stairs repeat, and rvt-rs wrote each of them once.

## 2. Where the file says it

RE-463 had looked for a `MultistoryStairsDataCell` in the group's record, `MultistoryStairs`, and it isn't there. It's in the record of the stair, `StairsElement`. Its `m_levelIdIndexPairSet` lists the Levels on which another one of the stair stands:

| file | stair | Levels in its cell | copies in Revit's export |
|---|---|---|---|
| Snowdon Towers | 621690, 701090, 882250 | L4 | one each, on L4 |
| Snowdon Towers | the other 8 that have a cell | none | none |
| `rac_advanced` 2026 | 354339, 355798, 357340, 358313, 360203 | `02 - Floor` | one each, on `02 - Floor` |

Every save of `rac_advanced` from 2021 to 2027 gets the same 69 entities more.

None of these stairs has more than one copy. So we had Revit make a project with one that has four and one that has three, one of them below the Level the stair is drawn on. The Levels were made out of the order of their heights. The add-in wrote down what Revit's API says of them (`MultistoryStairs.GetStairsPlacementLevels`). On all three releases the cell lists the same Levels but the stair's own.

## 3. What a copy is

RE-463 §2 has it from Snowdon Towers, and the other two agree. A copy is the stair and its parts again, moved by the difference of the two Levels, on the storey of the Level it stands on. Only these differ:

- **The name.** `:2` after that of the stair and of each part but a railing. A second copy has `:3`, and so on, in the order of the Levels' ElementIds, not of their heights.
- **The type.** A stringer's copy has its original's type object. The copies of the stair, its flights and landings have none, and neither have railings, which Revit writes without one inside a stair of either kind.
- **The kind** of a flight's copy is `NOTDEFINED`.
- **The storey of the original** is that of its base Level (`m_baseLevelId`), also where it stands below that too.
- **The GlobalId.** RE-463 tried 10,068 keys and found none that gives it. It's the MD5 hash of the original's GlobalId and a key, as in revit-ifc (`StairsExporter.ExportMultistoryStair`, `RailingExporter.CopyRailingHandle` and `GUIDUtil`; CLEANROOM.md source 5, only the keys' wording is used), where *n* is 2 for the first copy:

| element | what is hashed |
|---|---|
| the stair | `<GlobalId>Sub-element:IfcStair Copy: <n>` |
| a flight, landing or stringer | `<GlobalId>Sub-element:IfcStairFlight: <n - 2>`, `IfcSlab` or `IfcMember` likewise |
| a railing | `IfcRailing:<n - 1>:<GlobalId>` |

All 243 copies in Revit's exports have it: 53 stairs and parts on Snowdon Towers, 64 on `rac_advanced` 2026 and 126 in the three projects of our own. They have Revit's name, storey, whole and type object too, and its kind, but on the project by Revit 2027, where rvt-rs leaves the kinds of all elements out (RE-427).

## 4. Railings

Revit draws such a railing once for each storey it stands on, all in the one element: its drawing holds an instance of the railing's symbol for each, moved by the difference of the Levels. rvt-rs drew all of them in the railing, and since 0.24.0 (RE-463) in its copy too, so that on Snowdon Towers the 11 railings of the three stairs reached a storey too high. Revit's exporter takes the one at the stair's own Level (`GeometryUtil.GetOneLevelGeometryElement`), and so does rvt-rs now. The other instances say where the railing stands besides, and it's copied there and nowhere else. A railing whose drawing isn't read, or isn't alike on each storey, stays in the stair's own storey and is left out of its copies, and the export's notes count it.

Asked by an add-in, Revit 2026 draws all 13 railings of `rac_advanced`'s five stairs on both storeys. For five of them, all on walls, its API lists no Level at all (`Railing.GetMultistoryStairsPlacementLevels`), and its exporter makes as many copies as the API lists Levels, less one. So Revit's export lacks five handrails on `02 - Floor` that Revit shows there. rvt-rs writes them, on purpose: those five are the only entities of a repeated stair, on all these files, that Revit's exports don't have. A railing that someone has set to some of its stair's storeys comes out wrong in another way: Revit's export has a railing set to `Level 1` and `At 40` on `Level 1` and `At 10`, the storey of the stair's first copy. rvt-rs has it `At 40`, where it's drawn.

## 5. Measured

**Bodies.** Each copy's body is its original's, moved. So it's as near to Revit's as the original is: in the three projects of our own all 54 stringers and 54 railings are Revit's, and the 27 flights have Revit's box and volume, which its export writes in several solids. On the two buildings the 132 stringers and the 12 flights of Snowdon Towers are, too. What isn't is off alike on both storeys: the 43 railings within 5 mm, as rvt-rs draws their round pipes with more sides, and the 16 landings and `rac_advanced`'s 20 flights within 50 mm.

**On every model of Measure** (run [51781729967](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51781729967)) 10 of 128 exports move, all by their repeated stairs: `rac_advanced` 2021 to 2027, Snowdon Towers, our project of Revit 2024 and one held-out building.

**That building is BIM Whale's advanced project,** saved and exported by Revit 2021. Of it only counts are seen, and no rule here was made on it. One of its stairs stands on five storeys, so that Revit's export has 52 elements that share an earlier one's Tag: 36 stringers, 8 railings, 4 stairs and 4 flights. rvt-rs's export has the same 52, by class. Of its 47 stringers and 5 flights with a Tag of their own, 47 and 5 have Revit's body, where 38 and 4 had.

## 6. What's left

- **Sketched stairs**, the older kind, stay one `IfcStair` whose body has all its storeys, as on `rac_advanced` up to its 2020 save. Revit's export splits those five into flights, landings and stringers, storey by storey. The eight of `rme_advanced` stand once each, and Revit splits four of them into two flights and a landing. Their record (`Stairs`) names the last Level in `m_multistoryTopId`, and their drawing holds an instance for each storey, as a railing's does. Revit 2021 gave the copies' parts GlobalIds of no pattern.
- **Legacy sketched stair storeys and children** are implemented separately in [RE-649](RE-649-legacy-sketched-stair-children.md); the modern stair copy rule above is unchanged.
- **Files from before Revit 2018** have no cell. A stair of theirs names the last Level in `m_multistoryUpToLevelId`. None at hand has one, so no copies are written there.
