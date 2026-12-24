# RE-597: the type of a basic wall is `STANDARD`

**Date:** 2026-12-24
**Issues:** #408 (what Revit's export has that rvt-rs's doesn't)
**Files:** the exports by Revit 2023 to 2026 that hold wall types: the BIM4LCA office and housing, eight files (CC BY-SA 4.0); `corpus/original-walls-2019`, two Revit 2019 projects by @WallanceLee (Apache-2.0); BIM-Speed's Vitoria `ALD26 Before` (CC BY 4.0); and, local only, Autodesk's `rac_basic`, `rac_advanced`, `rme_basic`, `rme_advanced`, `rst_basic`, `rst_advanced` and Snowdon Towers (architectural, structural, electrical)
**Reader:** `src/ifc/export_content.rs` (`IfcEntity::StandardWallTypes`), written by `type_objects` (`src/ifc/step_writer.rs`)
**Status:** exported by default

## 1. What Revit writes

An `IfcWallType` has a `PredefinedType`. A user can set it by name, and rvt-rs writes such a value (RE-45). Where nobody did, rvt-rs wrote `NOTDEFINED`. Revit writes `STANDARD`, and leaves the walls themselves `NOTDEFINED`.

That's `WallExporter` in Autodesk's open-source exporter (revit-ifc, CLEANROOM.md source 5): `STANDARD` where the wall's type is of the kind Basic and nothing sets one. The rule is in the versions 19.2.0, 20.0.0, 21.1.0, 22.1.0, 23.1.0, 25.5.20, 26.5.20 and 27.4.0, the ones that were read for this. `NOTDEFINED` set by name isn't blank to it (`IFCExportInfoPair.IsPredefinedTypeDefault`), so it stays. No file here has one.

| exports | wall types with no kind set | `STANDARD` | `NOTDEFINED` |
|---|---:|---:|---:|
| the BIM4LCA office and housing, eight files | 2 | 2 | 0 |
| the two Revit 2019 projects, exported by Revit 2024 | 12 | 12 | 0 |
| Vitoria, exported by Revit 2024 | 9 | 9 | 0 |
| Autodesk's six samples, by Revit 2024 or 2026 | 31 | 31 | 0 |
| Snowdon Towers, three files, by Revit 2023 or 2026 | 48 | 46 | 2 |

The two that aren't, both on Snowdon Towers, are of 16 walls made by picking faces of a mass (`FaceWall` in the file, RE-76) and of one in-place family. Neither is a basic wall to the exporter.

Revit 2019's own exports of the first two projects have `NOTDEFINED`. They were made by version 19.0, the one that release came with. rvt-rs does what the later ones do.

## 2. What rvt-rs does

The type of a wall that the file has as an `SWall` or `ArcWall` is `STANDARD` where none of its walls has a kind set. A stacked wall is an `SWall` too, but rvt-rs gives it no type object, since it doesn't read a family for it.

TYPEMEASURE

## Reproduce

```bash
cargo test --profile ci --test integration wall_parameters_2019
```
