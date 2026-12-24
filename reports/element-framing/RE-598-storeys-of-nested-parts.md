# RE-598: the storey of a nested part, and of a column far from its Level

**Date:** 2026-12-24
**Issue:** #2358; follows RE-59 (two Levels in a record), RE-68 and RE-553 (elements on no Level) and RE-469 (columns that name three)
**Files:** a contributor's steel project from Revit 2024, with Revit's own export of it made in Autodesk's cloud (both local only). For the stored Level, seventeen more files with Revit's exports: the BIM4LCA office and housing (CC BY-SA 4.0), BIM-Speed's Vitoria (CC BY 4.0) and, local only, Snowdon Towers and Autodesk's samples from Revit 2018 to 2026
**Reader:** `place_on_storeys`, `follow_work_planes_and_owners` (`src/research/partition_schema_mvp/levels.rs`), `stored_places` (`src/research/native_instance_rooms.rs`)
**Status:** Positive on one project: 257 of its 7,428 elements were on another storey than Revit's, and none is now. No file that CI can fetch has such a part, so no test holds it

## 1. What was wrong

In that project 255 parts of steel nodes (bolts, plates and profiles) and two columns were one storey too high.

A part is an instance of a shared family inside another instance. Its record names no Level, so rvt-rs took the storey its height gives (RE-68). Revit doesn't do that first.

## 2. Where a part is

Revit's exporter asks the instance that the part is directly in for its Base Level, its Schedule Level or its Reference Level (revit-ifc, `LevelUtil.GetBaseLevelIdForElement`, CLEANROOM.md source 5). Only where that has none is the part placed by its own height. An instance that's nested itself has none.

| the part is directly in | such instances | parts | on Revit's storey by height | now |
|---|---:|---:|---:|---:|
| a beam, a brace or a truss's member, so on its Reference Level | 39 | 214 | 80 | 214 |
| an instance on a work plane, so on its Schedule Level or the Level that plane lies on | 3 | 121 | 0 | 121 |
| a part of another | – | 6,816 | 6,816 | 6,816, still by height |

The file says each of these. A part's record has the instance it's in (`m_superInstanceId`), and that one's has whether it's on a work plane (`m_workPlaneBased`), its Schedule Level (`m_scheduleOnlyLevelId`) and its sketch plane (`m_hostId`), whose own record names the Level it lies on (`OnDatumPlaneRef.m_datumPlaneId`).

One instance holds 113 of the 121 parts. It has no Schedule Level, and its sketch plane lies on the Level that Revit has the parts on. On Snowdon Towers four instances are like it, and both the plane and their height give Revit's storey.

A column can have parts too. Revit's exporter asks it for its Base Level, and rvt-rs does the same, but no file here has one.

## 3. A column far from its Level

An element record lists a column's Base Level and its Top Level, and doesn't say which is which. rvt-rs took the higher one that's at or below the column's base (RE-59). The two columns start 8 m above their Base Level, so they got their Top Level.

Their own record names the Base Level (`m_assocLevelId`). So does every column's and wall's. On the eighteen files the stored Level and the one by height are the same for 5,533 of 5,535 elements, and Revit's for 5,521 of those. The other twelve are columns in two of Vitoria's assemblies, which Revit writes on the storey of the assembly (#1444). For the two that differ, the stored one is Revit's, so what says that it's the better one is those two columns. A stair's record names none, and it keeps the Level its base gives.

A column that names three or more Levels had one by its base only on Revit 2027 (RE-469). Now it has its own on every release.

## 4. Other files

The full Measure (run [51524969725](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51524969725)) compares the storey of every element on 42 more files with Revit's exports. None changes. None of them has such a part. The run had three other changes in it, of walls and of the kind of their types, and none of those reads a storey.

With RE-592, which came to `main` in between, the steel project still has all 7,428 elements on Revit's storey, and RE-592's two files both of their storeys.

## Reproduce

```bash
python3 tools/re/storeys_vs_ifc.py rvt-rs.ifc revit.ifc
```
