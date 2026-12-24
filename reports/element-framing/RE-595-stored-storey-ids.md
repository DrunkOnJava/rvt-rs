# RE-595: a storey has the GlobalId its Level stores, as Revit 2024 writes it

**Date:** 2026-12-24
**Issues:** #1984 (stored storey ids rested on one file, RE-220); beside RE-459 (how Revit makes a storey's id)
**Files:** `corpus/original-storeys-2019`, one project that @WallanceLee made in Revit 2019 for this, saved twice, each with Revit 2019's own IFC4 export (Apache-2.0, #2505). Revit 2024's IFC4 export of the second, made in Autodesk's cloud with default settings (exporter 24.3.60.12, sha256 `0939c8369752d5163dab293a79eaca26c2bbadf16685c12b6fb171e661a9887d`, local only)
**Reader:** `revit_global_ids::stored_global_ids`, `src/ifc/mod.rs` (`revit_model_global_ids`), both unchanged
**Status:** exported by default since RE-220. `tests/stored_storey_ids.rs` holds both files to it

## 1. The question

A Level can store the id that its storey has in IFC, in `IFC_GUID`. rvt-rs writes a stored one first, and makes it as Revit does only where there's none. That rested on BIMcollab's Revit 2015 example alone.

In the first file no Level stores an id. In the second all six do: five have the one that Revit 2019 made, and `EXP1984_B_Mezz` one that was set by hand.

## 2. What Revit writes

| export of the second file | storeys with the stored id |
|---|---:|
| Revit 2024, default settings | 6 of 6 |
| Revit 2019, with `Assign2009GUIDToBuildingStoriesOnIFCExport=1` | 6 of 6 |

The five say as much as the sixth. Since Revit 2023 a Level that stores none gets an id from the GUID of its own editing episode (RE-459). Revit 2024 does so for older files too: its exports of three others that store none (Revit 2018, 2019 and 2020, 10 storeys, local only) have such ids, and none has the one its own release gave it. All six Levels here are of the episode that made the walls. By that rule their ids would start with `2ElO`, as the walls' do, and Revit 2024 wrote the stored ones, which start with `3YDa` and `2wfX`.

Without the variable Revit 2019 makes the ids anew, as @WallanceLee found while making the files. No export of the second file shows that yet.

The source of Autodesk's open-source exporter (revit-ifc, CLEANROOM.md source 5) can't tell this. `GUIDUtil.GetLevelGUID` takes a stored id itself only with the variable set. Else it leaves the id to Revit (`ExporterIFCUtils.CreateAlternateGUID`), and what that does with a stored one isn't in the source. The files show it.

## 3. What rvt-rs writes

| | storeys with Revit 2024's id | with Revit 2019's |
|---|---:|---:|
| first file, no ids stored | no export of it | 6 of 6 |
| second file, all stored | 6 of 6 | 6 of 6, with the variable set |

The project, the site, the building and the six walls have Revit's ids in both files, too.

## 4. What stays open

- What Revit 2020 to 2023 do with a stored id by default.
- A file of 2017 to 2022 that stores none has the ids of its own release in rvt-rs's export (RE-459). Revit 2024 would give its storeys others, as above.
- Revit 2015 and 2016 where a file stores none (RE-459 §5).

## Reproduce

```bash
cargo test --profile ci --test integration stored_storey_ids
```
