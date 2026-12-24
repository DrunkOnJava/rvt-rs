# RE-597: Revit's exporters don't agree on the kind of a basic wall's type

**Date:** 2026-12-24
**Issues:** #408 (what Revit's export has that rvt-rs's doesn't)
**Files:** Revit's IFC4 exports of the BIM4LCA office and housing (CC BY-SA 4.0), Core Interior (MIT), puzzbobb's Revit 2025 models, `corpus/original-walls-2019` (Apache-2.0) and BIM-Speed's Vitoria (CC BY 4.0); local only, Autodesk's samples and Snowdon Towers; and, held out and read as counts only, the files of `research/holdout-models.tsv`
**Status:** Negative. rvt-rs keeps writing `NOTDEFINED`

## What was found

An `IfcWallType` has a `PredefinedType`. Where a project sets one by name, rvt-rs writes it (RE-45). Where nothing does, Revit's exports have one of two values, by the version that made them:

| exported by | files | wall types with no kind set | `STANDARD` | `NOTDEFINED` |
|---|---|---:|---:|---:|
| Revit 2019 (19.0) | `corpus/original-walls-2019` | 12 | 0 | 12 |
| Revit 2020 | Frigento, held out | 19 | 0 | 19 |
| Revit 2021 | Warmond, held out, whose IFC went through another tool | 3 | 0 | 3 |
| Revit 2022 | a house and an office, held out | 4 | 4 | 0 |
| Revit 2023 to 2026 | all others above, and the same house and office | 144 | 142 | 2 |
| Revit 2027 (27.3.0) | the same house and office, held out | 4 | 0 | 4 |

The two of Revit 2023 to 2026 are of walls made by picking faces of a mass and of an in-place family, both on Snowdon Towers.

Autodesk's open-source exporter (revit-ifc, CLEANROOM.md source 5) has a rule for it in `WallExporter`: `STANDARD` where the wall's type is of the kind Basic and nothing sets one. It's in the source of 27.3.0 as well, but the files that Revit 2027 made with 27.3.0 have `NOTDEFINED`. So the source alone would have given the wrong answer here.

## What rvt-rs does

Where Revit's own exporters disagree on a value, rvt-rs leaves it out. An `IfcWallType` must have a `PredefinedType`, and `NOTDEFINED` is IFC4's way to say that none is given. It's also what the newest version writes.

A trial wrote `STANDARD` on basic wall types (branch `feat/basic-wall-types`). Measure run [51524969725](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51524969725) showed that this agrees with the exports by Revit 2022 to 2026 and with none by Revit 2020, 2021 or 2027.
