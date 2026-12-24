# Original Revit 2020 furniture parameter fixtures

Original fixtures for [rvt-rs issue #1695](https://github.com/DrunkOnJava/rvt-rs/issues/1695). They were built from scratch for this contribution. No Autodesk sample project, sample family, or earlier stock-sample fixture was copied or reused.

## Provenance and license

- **Author and copyright:** WallanceLee. Copyright 2026 WallanceLee.
- **License:** Apache License 2.0 for every file in this folder. See [corpus/LICENSE](../LICENSE) and the `.license.json` sidecar beside each file. The repository owner approved this contribution in [#1695 (comment 8015859549)](https://github.com/DrunkOnJava/rvt-rs/issues/1695#issuecomment-8015859549).
- **Revit:** Autodesk Revit 2020, build 20.0.0.377 (`VersionBuild 20190327_2315(x64)`). IFC exporter: `20190327_2315(x64) - Exporter 20.0.0.377 - Default UI`. Revit's user name was `WallanceLee`, and saves/exports used a public workspace folder rather than a personal profile folder.
- **Project:** created by `Application.NewProjectDocument` with no project template. The six furniture families were created with the Revit API and consist of simple programmatic solid extrusions. Each family document used the installed blank `Metric Furniture.rft` only as a required empty family container; no template project, sample family, title block, linked model, or Autodesk sample BIM component was placed in the project. Each saved model and IFC export has six product instances and fifteen extruded solids, all from these six families.
- **Saves and exports:** each `.rvt` is the file written by Revit's `Document.SaveAs`; each `.ifc` is IFC4 exported by Revit 2020 from the same-named `.rvt`.

## Files

| File | Bytes | SHA-256 |
| --- | ---: | --- |
| `furniture-2020-instance.rvt` | 876544 | `529a1316103f2567680364ef8cf1d0440c08660b8cb75a5a90d3a0b7b0024e24` |
| `furniture-2020-instance.ifc` | 38827 | `e5f17cad8983fa8063be69399c6f4a67a54853b25fd6121ff6fd43e8a65a1688` |
| `furniture-2020-type.rvt` | 876544 | `20f71f4daecbc4e88fce133b7d02b279a6ddfaae797a81423e1887781f648b16` |
| `furniture-2020-type.ifc` | 38443 | `915d8f9d16eb5605c738d17e1bf772a9c609bed563fe0467be55d734fb957619` |

The two `.rvt` files are exactly as saved by Revit and were not modified. The two `.ifc` files are the Revit IFC4 exports with two representation changes: their CRLF line endings are stored as LF, following the repository's text-file convention, and the values of the `Host` and `Database` fields in the two STEP header comments were replaced with `[scrubbed for public distribution]` to remove a workstation name and a temporary export path. No entity, type, relationship, property, geometry, or other header field was changed. The untouched raw exports, before those changes, had these SHA-256 values:

| Raw export | Bytes | SHA-256 |
| --- | ---: | --- |
| `furniture-2020-instance.ifc` | 39452 | `a630e64d9e7c06a383fd7f1bef07b8ccf2311844e0a2af234ecfa8ed30b9cd81` |
| `furniture-2020-type.ifc` | 39064 | `69215046b2abec7e0c730d36d9b576f9dd7a6b2de2086aad798af3fdd1933cdf` |

The `.license.json` sidecars describe the distributed files with their SHA-256 values above.

## Parameter bindings and layout

The stock Revit 2020 shared parameter definitions `IfcExportAs` (GUID `f53d1285-ae3d-4992-a3f1-2e7978be529a`) and `IfcExportType` (GUID `765c61bc-7588-4846-bfef-befb28681767`) were bound to the built-in category `OST_Furniture`. Both values are plain text.

Each model contains the same six independently created furniture types, placed once each:

| Case | Family type | Programmatic solid extrusions (mm, family coordinates) |
| --- | --- | --- |
| 1 | `01 Plain Seat` | one box, 450 (x) × 450 (y) × 450 (z) |
| 2 | `02 Chair` | seat box 550 × 550 × 420; rear back box 550 × 60 × 300 above it (y 215..275, z 420..720) |
| 3 | `03 Dining Chair` | seat box 450 × 480 × 460; rear back box 450 × 55 × 380 above it (y 185..240, z 460..840) |
| 4 | `04 Daybed` | base box 1200 × 800 × 400; top slab 1120 × 720 × 80 (z 400..480) |
| 5 | `05 Shelf` | two 40 × 300 × 900 side uprights; three 600 × 300 × 40 shelf boards (z 0..40, 420..460, 860..900); one 600 × 20 × 900 back panel (y 130..150) |
| 6 | `06 Block` | base box 500 × 500 × 500; centred knob 250 × 250 × 150 above it (z 500..650) |

The boxes are centred on the family origin in x/y with z = 0 at their base. The six instances are placed in case order on a level, at x = 0, 1500, 3000, 4500, 6000, 7500 mm, y = 0, z = 0. In total the six families contain fifteen solid extrusions (one, two, two, two, six, and two respectively), matching the fifteen `IFCEXTRUDEDAREASOLID` entities in each IFC export.

The `<unset>` values below are empty strings stored in a bound parameter. In the instance-bound file, the type-level parameters are not bound; in the type-bound file, the instance-level parameters are not bound.

### `furniture-2020-instance` — both parameters instance-bound

| Case | Family type | Saved instance `IfcExportAs` | Saved instance `IfcExportType` | IFC product entity · PredefinedType | IFC type entity · PredefinedType |
| --- | --- | --- | --- | --- | --- |
| 1 | `01 Plain Seat` | `<unset>` | `<unset>` | `IFCFURNITURE` · `NOTDEFINED` | `IFCFURNITURETYPE` · `NOTDEFINED` |
| 2 | `02 Chair` | `<unset>` | `CHAIR` | `IFCFURNITURE` · `CHAIR` | `IFCFURNITURETYPE` · `CHAIR` |
| 3 | `03 Dining Chair` | `IfcFurniture` | `CHAIR` | `IFCFURNITURE` · `CHAIR` | `IFCFURNITURETYPE` · `CHAIR` |
| 4 | `04 Daybed` | `<unset>` | `<unset>` | `IFCFURNITURE` · `NOTDEFINED` | `IFCFURNITURETYPE` · `NOTDEFINED` |
| 5 | `05 Shelf` | `IfcFurniture.SHELF` | `<unset>` | `IFCFURNITURE` · `SHELF` | `IFCFURNITURETYPE` · `SHELF` |
| 6 | `06 Block` | `IfcBuildingElementProxy` | `<unset>` | `IFCBUILDINGELEMENTPROXY` · `$` | `IFCBUILDINGELEMENTPROXYTYPE` · `NOTDEFINED` |

### `furniture-2020-type` — both parameters type-bound

| Case | Family type | Saved type `IfcExportAs` | Saved type `IfcExportType` | IFC product entity · PredefinedType | IFC type entity · PredefinedType |
| --- | --- | --- | --- | --- | --- |
| 1 | `01 Plain Seat` | `<unset>` | `<unset>` | `IFCFURNITURE` · `NOTDEFINED` | `IFCFURNITURETYPE` · `NOTDEFINED` |
| 2 | `02 Chair` | `<unset>` | `<unset>` | `IFCFURNITURE` · `NOTDEFINED` | `IFCFURNITURETYPE` · `NOTDEFINED` |
| 3 | `03 Dining Chair` | `<unset>` | `<unset>` | `IFCFURNITURE` · `NOTDEFINED` | `IFCFURNITURETYPE` · `NOTDEFINED` |
| 4 | `04 Daybed` | `IfcFurniture` | `BED` | `IFCFURNITURE` · `BED` | `IFCFURNITURETYPE` · `BED` |
| 5 | `05 Shelf` | `<unset>` | `<unset>` | `IFCFURNITURE` · `NOTDEFINED` | `IFCFURNITURETYPE` · `NOTDEFINED` |
| 6 | `06 Block` | `<unset>` | `<unset>` | `IFCFURNITURE` · `NOTDEFINED` | `IFCFURNITURETYPE` · `NOTDEFINED` |

Only case 4 is type-bound in the type-bound file. The `IfcBuildingElementProxy` case is exercised by case 6's instance binding in the instance-bound file.

## Verification

- **Saved RVT readback.** Both `.rvt` files were reopened in Revit 2020 after saving and read back with the Revit API. For every instance in both files, the binding of both parameters and the stored values were checked. The results are the saved-parameter columns above: the instance-bound file reports `InstanceBinding` for each of the two parameters on the `OST_Furniture` category, and the type-bound file reports `TypeBinding` for each parameter on that category. The instance-bound file's type-level parameters are unbound; the type-bound file's instance-level parameters are unbound. The IFC type-level `PredefinedType` values in the instance-bound model follow the shared type's mapped IFC type even when only instance values set it, while the IFC product `PredefinedType` values follow the merged instance/type mapping shown above.
- **IFC structure and matrix.** Both `.ifc` files load as IFC4 with IfcOpenShell 0.9.0.post1 (`ifcopenshell.open`). An independent STEP token check read the six products, their linked types, their `PredefinedType` attributes, the six `IFCRELDEFINESBYTYPE` links per file, and the fifteen `IFCEXTRUDEDAREASOLID` entities per file. It confirmed the product/type pairs and `PredefinedType` values in both tables above.
- **Schema validation.** The repository's `tools/ci/ifc_validate_summary.py` reports two findings for each file. Both findings in each file are `IfcPostalAddress.AddressLines: ... Value: () Not valid`: Revit wrote an empty address-line list in `IFCPOSTALADDRESS`. There are no other schema findings; the address list was not changed by the privacy scrub.
- **Public-safety checks.** The IFC text files contain only the public contributor/user names and model data; the workstation name and temporary export path from the raw headers are absent. Both `.rvt` files were scanned in ASCII and UTF-16 string form; they contain no personal profile path or workstation name, and only the public workspace save/temporary paths. The project information's `Author` field is `WallanceLee`, and Revit's application user name during the saves was `WallanceLee`.
