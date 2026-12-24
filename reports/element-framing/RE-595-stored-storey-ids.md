# RE-595: a storey's GlobalId isn't the one its Level stores

**Date:** 2026-12-24
**Issues:** #1984 (stored storey ids rested on one file); corrects RE-220 §3 for storeys, and follows RE-459 (how Revit makes a storey's id)
**Files:** `corpus/original-storeys-2019`, one project that @WallanceLee made in Revit 2019 for this, saved twice, each with Revit's own IFC4 export (Apache-2.0, #2505)
**Reader:** `src/ifc/mod.rs` (`revit_model_global_ids`)
**Status:** exported by default. `tests/stored_storey_ids.rs` holds both files to Revit's

## 1. What a Level stores

An export with "store IFC GUID" leaves the id it wrote for each storey on its Level (`IFC_GUID`). rvt-rs reads those (RE-220) and wrote them before any other, because Revit's exporter does so for an element.

For a Level it doesn't. In Autodesk's open-source exporter (revit-ifc, CLEANROOM.md source 5), `GUIDUtil.GetLevelGUID` makes the id anew on every export, and stores it if asked to. Only where the environment variable `Assign2009GUIDToBuildingStoriesOnIFCExport` is 1 does it take the stored one. That's so in each of the 11 versions looked at, from 19.3 to 27.4.

@WallanceLee found this out in Revit 2019. In the second file the Level `EXP1984_B_Mezz` stores an id that was set by hand, and Revit wrote it only with the variable set.

As long as an id was stored by an export, it's the one that's made anew, and nothing shows. That's why it held on every file so far.

## 2. What rvt-rs does

A storey gets the id that Revit makes: the project's GUID with the Level's ElementId on Revit 2017 to 2022, and the GUID of the Level's own episode with it from 2023 on (RE-459). The stored one is written where neither is known, which is so on Revit 2015 and 2016. There BIMcollab's example has its five storeys from it, as before (RE-220).

## 3. Measured

| | storeys with the id of an ordinary Revit export, before | now |
|---|---:|---:|
| the project as first saved, no ids stored | 6 of 6 | 6 of 6 |
| saved again, all stored, one set by hand | 5 of 6 | 6 of 6 |

The ordinary ids are those of Revit 2019's export of the first file. An ordinary export of the second by Revit 2019 isn't there yet. STOREYIDS2024

STOREYIDSMEASURE

## Reproduce

```bash
cargo test --profile ci --test integration stored_storey_ids
```
