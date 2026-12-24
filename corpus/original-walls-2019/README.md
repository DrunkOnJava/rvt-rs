# Original Revit 2019 wall function and bound-parameter fixtures

Original fixtures for [rvt-rs issue #1982](https://github.com/DrunkOnJava/rvt-rs/issues/1982). They were built from scratch for this contribution. No Autodesk sample project, sample family, title block, linked model, or earlier stock-sample fixture was copied or reused.

## Provenance and license

- **Author and copyright:** WallanceLee. Copyright 2026 WallanceLee.
- **License:** Apache License 2.0 for every file in this folder. See [corpus/LICENSE](../LICENSE) and the `.license.json` sidecar beside each file. The repository owner approved this contribution in [#1982 (comment 8017575976)](https://github.com/DrunkOnJava/rvt-rs/issues/1982#issuecomment-8017575976).
- **Revit:** Autodesk Revit 2019, build `20180216_1515(x64)` (`VersionName` Autodesk Revit 2019, `SubVersionNumber` 2019.0), English (GB). IFC exporter: `20180216_1515(x64) - Exporter 19.0.0.405 - Default UI`. Revit's user name was `WallanceLee`; the save and export workspace was the public folder `C:\Users\Public\Documents\rvt-rs-1982`, not a personal profile folder.
- **Project:** created with `Application.NewProjectDocument(UnitSystem.Metric)`, with no project template argument and no existing RVT opened. The new document contained an empty `Level 1` and Revit's stock system wall types `Wall 1`, `Curtain Wall 1`, and `Stacked Wall 1`. Only `Wall 1` (Basic Wall) served as the blank base for six API `WallType.Duplicate` calls per file; the new types' Function and compound layers were then set through the API. No placement came from a stock wall. All geometry is from ten independently created `Wall.Create` walls (six in each file), four `NewOpening` void cuts (two in each file), and three API-created materials. No hosted door, window, family instance, or sample BIM component was placed.
- **Saves and exports:** each `.rvt` is the unmodified file written by `Document.SaveAs` (`Compact` and `OverwriteExistingFile`) and then closed and reopened with `OpenDocumentFile`. The case matrix below was read back from that reopened document through the Revit API. Each `.ifc` is IFC4 exported by Revit 2019 from that reopened document.

## Files

| File | Bytes | SHA-256 |
| --- | ---: | --- |
| `walls-2019-function.rvt` | 380928 | `5b63607016c4d8a748bbfbd0ae4d5b9a0af42419828b66d73ccd6981654bdfa5` |
| `walls-2019-function.ifc` | 49758 | `fd40123991a8620c571667f886a412387632fe223147aadbc66b737130fe5124` |
| `walls-2019-parameters.rvt` | 380928 | `1c84c751f59f8aea71fff17054f58dbb477a6367d52f99123ab956bcd00c29a5` |
| `walls-2019-parameters.ifc` | 49894 | `cf868f09917ff90c9d7ed0599d8d112e7560b01ca6857b3d2c1271280c23c645` |

The two `.rvt` files are exactly as saved by Revit and were not modified. The two `.ifc` files are the raw Revit IFC4 exports with two distribution-only changes: CRLF line endings were stored as LF following the repository's text-file convention, and the values of the `Host` and `Database` fields in the STEP header comments were replaced with `[scrubbed for public distribution]` to remove a workstation name and an environment-specific export path. No entity, type, relationship, property set, quantity, geometry, or other header field was changed. The raw exports, before those changes, had these SHA-256 values:

| Raw export | Bytes | SHA-256 |
| --- | ---: | --- |
| `walls-2019-function.ifc` | 50556 | `81ad12efb2ba6dc8b3f67c60d34431eb3e978e133e27d0354b773452debcab48` |
| `walls-2019-parameters.ifc` | 50687 | `f1d54f5792d0d8f7b04cc26944702f2f54b9798e780a95fc5e30d9066c5cbf77` |

The `.license.json` sidecars describe the distributed files with their SHA-256 values above.

## Export settings

Both exports used the API settings from [#2496](https://github.com/DrunkOnJava/rvt-rs/pull/2496): `IFCExportOptions.FileVersion = IFCVersion.IFC4`, `ExportBaseQuantities = true`, and `AddOption("ExportIFCCommonPropertySets", "true")`. The filter view was the fixture's own untemplated 3D view. The IFC header is `FILE_SCHEMA(('IFC4'))`; each file has 690 STEP entities in the function fixture and 685 in the parameter fixture. Each contains six `IFCWALL`, six `IFCWALLTYPE`, two `IFCOPENINGELEMENT`, three `IFCMATERIAL`, twelve `IFCMATERIALLAYER`, six `IFCMATERIALLAYERSET`, six `IFCMATERIALLAYERSETUSAGE`, one `IFCBUILDINGSTOREY`, and zero `IFCSPACE`. Both have 92 `IFCPROPERTYSET` instances; `IFCPROPERTYSINGLEVALUE` is 167 and 162 respectively. Geometry is eight `IFCEXTRUDEDAREASOLID` and four `IFCRECTANGLEPROFILEDEF` per file.

## Plan geometry shared by both files

Both files contain the same six wall placements on `Level 1` (base offset 0 mm, unconnected height 3000 mm). Coordinates are the wall location-curve endpoints in mm, in the order written:

| Case | Wall | Type | Revit structural usage | Start (x, y) | End (x, y) |
| --- | --- | --- | --- | --- | --- |
| 1 | South | F1 `F1-Exterior-3L-200`; F2 `F2-South-Interior-3L-200` | NonBearing | (0, 0) | (12000, 0) |
| 2 | East | F1 `F1-Foundation-1L-300`; F2 `F2-East-Interior-1L-300` | F1 Bearing; F2 NonBearing | (12000, 0) | (12000, 8000) |
| 3 | North | F1 `F1-Retaining-1L-300`; F2 `F2-North-Exterior-1L-300` | NonBearing | (12000, 8000) | (4618.802, 8000) |
| 4 | West (slanted) | F1 `F1-Soffit-3L-250`; F2 `F2-West-Exterior-3L-250` | NonBearing | (4618.802, 8000) | (0, 0) |
| 5 | Inner1 | F1 `F1-Interior-1L-200`; F2 `F2-Inner1-Interior-1L-200` | NonBearing | (2309.401, 4000) | (7000, 4000) |
| 6 | Inner2 | F1 `F1-CoreShaft-3L-250`; F2 `F2-Inner2-Interior-3L-250` | F1 NonBearing; F2 Bearing | (8000, 8000) | (8000, 4500) |

South, East, North, and West meet on their centerlines as a closed trapezoidal building outline. South and North are horizontal, East is vertical, and West follows `x = 0.577350269·y` (`x = y/√3`): its direction is 60° from horizontal and 30° from the vertical East wall. Inner1 is horizontal and ends on the West (slanted) wall at `(2309.401, 4000)`; its other end at `x = 7000` is free. Inner2 is vertical and ends on the straight North wall at `(8000, 8000)`; its other end at `y = 4500` is free. End trimming at joins, and the resulting IFC base-quantity lengths below, are Revit's export results rather than the nominal endpoint-to-endpoint distances.

Each file has two rectangular wall openings created with `Document.Create.NewOpening(Wall, XYZ, XYZ)`, read back as `is_rect_boundary=yes`, and exported as voided `IFCOPENINGELEMENT`s. No host family is involved.

- **Straight wall / South:** 1600 mm along the wall and 1200 mm high, centered at `x = 6500`; box `(5700, 0, 900)` to `(7300, 0, 2100)` in the RVT readback. In IFC it is `Qto_OpeningElementBaseQuantities` Depth 200, Height 1600, Width 1200, with an `IfcRectangleProfileDef` XDim 1200 × YDim 1600. It is an `IfcRelVoidsElement` of South in both files.
- **Slanted wall / West:** 1300 mm along the wall and 1200 mm high, centered on the West wall midpoint at `(2800, 4849.742)` with its long direction parallel to the wall. RVT readback boundary corners are `(2475, 4286.826, 900)` to `(3125, 5412.659, 2100)`. In IFC it is a void of West with `Qto_OpeningElementBaseQuantities` Depth 250, Height 1300, Width 1200 and an `IfcRectangleProfileDef` XDim 1200 × YDim 1300. It is an `IfcRelVoidsElement` of West in both files.

## Wall types and layers

There are six types in each file, all created for this fixture; some are one-layer and some are three-layer. The material names are prefixed `RVT-RS-1982-` in Revit. In every `.ifc` the three `IfcMaterial` names are `RVT-RS-1982-Core-Concrete`, `RVT-RS-1982-Exterior-Finish`, and `RVT-RS-1982-Interior-Finish`. Each wall uses an `IfcMaterialLayerSetUsage`; its layer set is named `Basic Wall:<type name>`.

| Type recipe (mm) | Layers in order, Revit layer function | Used in File 1 by | Used in File 2 by |
| --- | --- | --- | --- |
| `3L-200` | 30 `Exterior-Finish` (Finish1); 140 `Core-Concrete` (Structure); 30 `Interior-Finish` (Finish2) | `F1-Exterior-3L-200` | `F2-South-Interior-3L-200` |
| `1L-300` | 300 `Core-Concrete` (Structure) | `F1-Foundation-1L-300`, `F1-Retaining-1L-300` | `F2-East-Interior-1L-300`, `F2-North-Exterior-1L-300` |
| `3L-250` | 25 `Exterior-Finish` (Finish1); 200 `Core-Concrete` (Structure); 25 `Interior-Finish` (Finish2) | `F1-Soffit-3L-250`, `F1-CoreShaft-3L-250` | `F2-West-Exterior-3L-250`, `F2-Inner2-Interior-3L-250` |
| `1L-200` | 200 `Core-Concrete` (Structure) | `F1-Interior-1L-200` | `F2-Inner1-Interior-1L-200` |

The Revit type Function values are: `F1-Exterior-3L-200` Exterior; `F1-Foundation-1L-300` Foundation; `F1-Retaining-1L-300` Retaining; `F1-Soffit-3L-250` Soffit; `F1-Interior-1L-200` Interior; `F1-CoreShaft-3L-250` Coreshaft (IFC type property `Construction.Function = Core-shaft`). In File 2, `F2-South-Interior-3L-200`, `F2-East-Interior-1L-300`, `F2-Inner1-Interior-1L-200`, and `F2-Inner2-Interior-3L-250` are Interior; `F2-North-Exterior-1L-300` and `F2-West-Exterior-3L-250` are Exterior. In IFC, Function and Width appear on each `IfcWallType` in the `Construction` property set, while the wall instances carry `Pset_WallCommon`.

## File 1 — `walls-2019-function`: no bound wall parameters

No shared parameter definitions were created and no parameters were bound to walls or wall types in this file (reopened binding count 0). For every wall, `LookupParameter` of `IsExternal`, `LoadBearing`, and `Pset_WallCommon.IsExternal` returned null: all three parameters are absent, so they have no stored value. The Revit wall Function, and its Revit structural usage, are the only inputs for the exported classification.

| Wall | `IsExternal` | `LoadBearing` | `Pset_WallCommon.IsExternal` | RVT type Function | RVT structural usage |
| --- | --- | --- | --- | --- | --- |
| `F1-South-Exterior` (2461) | not bound; absent | not bound; absent | not bound; absent | Exterior | NonBearing |
| `F1-East-Foundation` (2462) | not bound; absent | not bound; absent | not bound; absent | Foundation | Bearing |
| `F1-North-Retaining` (2464) | not bound; absent | not bound; absent | not bound; absent | Retaining | NonBearing |
| `F1-West-Soffit` (2465) | not bound; absent | not bound; absent | not bound; absent | Soffit | NonBearing |
| `F1-Inner1-Interior` (2466) | not bound; absent | not bound; absent | not bound; absent | Interior | NonBearing |
| `F1-Inner2-CoreShaft` (2467) | not bound; absent | not bound; absent | not bound; absent | Coreshaft | NonBearing |

## File 2 — `walls-2019-parameters`: three Yes/No parameters bound to every wall

The shared definitions `IsExternal`, `LoadBearing`, and `Pset_WallCommon.IsExternal` were created as `ParameterType.YesNo` (storage Integer) and bound at the instance level to the `Walls` category `OST_Walls` for every wall (reopened binding count 3, each an InstanceBinding). Their GUIDs are `aefe8203-f49e-4daa-a426-b262124db512`, `a6bc84a2-78cd-4f0e-83de-55425419a7e4`, and `d9aa0f5c-72d4-4dcb-9f76-54f2f2c6242e` respectively. Plain names matter: the third definition is literally named `Pset_WallCommon.IsExternal` with a dot, intentionally not the plain `IsExternal`.

Only the value in each non-empty cell below was explicitly set with `Parameter.Set` on that wall after reopening. All other bound parameters on that wall were left unset (`HasValue = false`). The table is the API readback after reopening the saved `.rvt`; `HasValue` is reported for every bound parameter, including the unset ones.

| Wall | `IsExternal` | `LoadBearing` | `Pset_WallCommon.IsExternal` | RVT type Function | RVT structural usage |
| --- | --- | --- | --- | --- | --- |
| `F2-South-Interior-IsExternal-Yes` (2467) | **Yes** (`HasValue=true`, integer 1) | unset (`HasValue=false`, AsString `No`, integer empty) | unset (`HasValue=false`, AsString `No`, integer empty) | Interior | NonBearing |
| `F2-East-Interior-NonBearing-LoadBearing-Yes` (2468) | unset (`HasValue=false`, AsString `No`, integer empty) | **Yes** (`HasValue=true`, integer 1) | unset (`HasValue=false`, AsString `No`, integer empty) | Interior | NonBearing |
| `F2-North-Exterior-IsExternal-No` (2469) | **No** (`HasValue=true`, integer 0) | unset (`HasValue=false`, AsString `No`, integer empty) | unset (`HasValue=false`, AsString `No`, integer empty) | Exterior | NonBearing |
| `F2-West-Exterior-IsExternal-Unset` (2470) | unset (`HasValue=false`, AsString `No`, integer empty) | unset (`HasValue=false`, AsString `No`, integer empty) | unset (`HasValue=false`, AsString `No`, integer empty) | Exterior | NonBearing |
| `F2-Inner1-Interior-PsetIsExternal-Yes` (2471) | unset (`HasValue=false`, AsString `No`, integer empty) | unset (`HasValue=false`, AsString `No`, integer empty) | **Yes** (`HasValue=true`, integer 1) | Interior | NonBearing |
| `F2-Inner2-Interior-Bearing-LoadBearing-No` (2472) | unset (`HasValue=false`, AsString `No`, integer empty) | **No** (`HasValue=true`, integer 0) | unset (`HasValue=false`, AsString `No`, integer empty) | Interior | Bearing |

In particular, the west wall's `IsExternal` is bound but was never set: its `HasValue` is false, although the Revit API's `AsString()`/`RawValueAsString()` for an unset Yes/No parameter says `No` and `AsInteger()` has no value. An unset Yes/No parameter is therefore not a stored `No` (`HasValue=true`, integer 0). The exporter behaves accordingly: it skips the valueless parameter and falls back to the wall Function.

## IFC readback — `Pset_WallCommon` and `Qto_WallBaseQuantities`

The cells below are the actual values parsed from each distributed `.ifc` with IfcOpenShell 0.9.0.post1 (instance property sets, no inheritance). Every wall has `Pset_WallCommon.Reference = <type name>`, `ExtendToStructure = false`, and the listed `IsExternal` and `LoadBearing` booleans. The `Function` column is the value of `Construction.Function` on the wall's `IfcWallType`. In every row `Height = 3000` mm and `Width` equals the type thickness; `Length`, `GrossFootprintArea` (m²), `GrossSideArea` (m²), and `GrossVolume` (m³) are the exported `Qto_WallBaseQuantities` values. Displayed numbers are rounded to 3 decimal places, not recomputed; gross side area already deducts the opening where applicable.

### File 1 (no bound parameters)

| Wall | Type Function | IFC `IsExternal` | IFC `LoadBearing` | Length | GrossFootprintArea | GrossSideArea | GrossVolume |
| --- | --- | --- | --- | ---: | ---: | ---: | ---: |
| `F1-South-Exterior` (2461) | Exterior | true | false | 12352.073 | 2.459 | 35.136 | 6.993 |
| `F1-East-Foundation` (2462) | Foundation | true | true | 8050.000 | 2.415 | 24.150 | 7.245 |
| `F1-North-Retaining` (2464) | Retaining | true | false | 7462.138 | 2.213 | 22.386 | 6.638 |
| `F1-West-Soffit` (2465) | Soffit | true | false | 9093.267 | 2.237 | 25.287 | 6.322 |
| `F1-Inner1-Interior` (2466) | Interior | false | false | 4603.996 | 0.909 | 13.812 | 2.728 |
| `F1-Inner2-CoreShaft` (2467) | Core-shaft | true | false | 3350.000 | 0.838 | 10.050 | 2.513 |

All five non-Interior Functions export `IsExternal = true`; `Interior` exports false. LoadBearing follows Revit structural usage: only the Foundation wall exports true.

### File 2 (bound and selectively set parameters)

| Wall | Type Function | RVT `IsExternal` HasValue / value | RVT `LoadBearing` HasValue / value | RVT `Pset_WallCommon.IsExternal` HasValue / value | IFC `IsExternal` | IFC `LoadBearing` | Length | GrossFootprintArea | GrossSideArea | GrossVolume |
| --- | --- | --- | --- | --- | --- | --- | ---: | ---: | ---: | ---: |
| `F2-South-Interior-IsExternal-Yes` (2467) | Interior | true / Yes | false / — | false / — | **true** | false | 12063.397 | 2.401 | 34.270 | 6.819 |
| `F2-East-Interior-NonBearing-LoadBearing-Yes` (2468) | Interior | false / — | true / Yes | false / — | false | **true** | 7750.000 | 2.325 | 23.250 | 6.975 |
| `F2-North-Exterior-IsExternal-No` (2469) | Exterior | true / No | false / — | false / — | **false** | false | 7762.138 | 2.303 | 23.286 | 6.908 |
| `F2-West-Exterior-IsExternal-Unset` (2470) | Exterior | false / — | false / — | false / — | **true** | false | 9324.207 | 2.295 | 25.980 | 6.495 |
| `F2-Inner1-Interior-PsetIsExternal-Yes` (2471) | Interior | false / — | false / — | true / Yes | false | false | 4603.996 | 0.909 | 13.812 | 2.728 |
| `F2-Inner2-Interior-Bearing-LoadBearing-No` (2472) | Interior | false / — | true / No | false / — | false | **false** | 3350.000 | 0.838 | 10.050 | 2.513 |

Here `true/Yes` under RVT means `HasValue=true` with stored Yes (integer 1), `true/No` means `HasValue=true` with stored No (integer 0), `false / —` means `HasValue=false` and unset, and `false/Yes` means an unbound parameter that was actually set Yes (integer 1). IFC `Pset_WallCommon.IsExternal` follows the Revit Function unless the plain `IsExternal` parameter has a stored value that overrides it; an unset plain parameter does not override it.

The dotted-name finding is significant: on wall 2471 the Revit parameter named `Pset_WallCommon.IsExternal` was successfully bound and read back as stored Yes, but the Revit 2019 exporter did not emit a property with that literal dotted name anywhere in the IFC, and it did not use it to override the standard `Pset_WallCommon.IsExternal` (which still says false for this Interior wall). Leaving that name out of the model or setting it as a plain `IsExternal` are therefore different cases: only the plain shared name changed the exported common property.

## Verification performed

- **Revit reopen:** resaved `Document.Close`, then `Application.OpenDocumentFile` on each `.rvt` in the isolated Revit 2019 process; read back all six wall types, functions, layers, materials, placements, openings, bound definitions, and each parameter's binding/HasValue/stored value. The readback also confirms zero bindings in File 1 and three instance bindings in File 2.
- **IFC parse:** IfcOpenShell checked both IFC4 files for six walls and six wall types, the matching wall type and Function per wall, both `IfcRelVoidsElement` hosts, opening `Qto_OpeningElementBaseQuantities` and rectangular profiles, `IfcMaterialLayerSetUsage` layer recipes, every wall's `Pset_WallCommon` booleans and `Qto_WallBaseQuantities` values listed above, and three materials. An independent STEP entity-count pass and the IFC schema validator were also run; the only schema notes are the same `IfcPostalAddress.AddressLines` empty-list note seen on the #2496 files, and the IFC EXPRESS rules gate reports zero findings.
- **Hygiene:** binary RVT bytes were scanned for the workstation username and profile path, and raw IFC headers were scrubbed only as documented above. The raw `.rvt` bytes distributed here are byte-for-byte what Revit wrote; the `Host`/`Database` scrub exists only in the distributed `.ifc` text.

### Known limitations of these files

- The dotted Revit parameter `Pset_WallCommon.IsExternal` is present and set correctly in RVT, but as described above this Revit 2019 IFC exporter neither emits it nor lets it override the standard common property set. The fixture records that observed behavior rather than claiming an override.
- The Revit API itself returns `AsString() == "No"` for an unset Yes/No parameter, so only `HasValue` and the empty integer storage distinguish "never set" from an explicit No. This is why both the RVT readback and the IFC fallback are included here.
- The base new document supplied stock system types and `Level 1` without a template path; every fixture wall and wall type is API-created from a duplicated type as described in Provenance. No claim is made that Revit's new-document default contains no system definitions at all.
