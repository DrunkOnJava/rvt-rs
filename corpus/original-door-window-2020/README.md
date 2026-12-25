# Original Revit 2020 door and window base-quantity fixture

Original fixture for [rvt-rs issue #1158](https://github.com/DrunkOnJava/rvt-rs/issues/1158), requested by the repository owner in [#1158 (comment 8065561744)](https://github.com/DrunkOnJava/rvt-rs/issues/1158#issuecomment-8065561744). It was authored from scratch for this contribution. No Autodesk sample project, sample family content, earlier stock-sample fixture, or repository corpus file was copied or reused.

## Provenance and license

- **Author and copyright:** WallanceLee. Copyright 2026 WallanceLee.
- **License:** Apache License 2.0 for every file in this folder. See [corpus/LICENSE](../LICENSE) and the `.license.json` sidecar beside each file.
- **Revit:** Autodesk Revit 2020, build 20.0.0.377 (`VersionBuild 20190327_2315(x64)`). IFC exporter: `20190327_2315(x64) - Exporter 20.0.0.377 - Default UI`. Revit's user name was `WallanceLee`; saves and exports used a public workspace folder rather than a personal profile folder.
- **Project:** created by `Application.NewProjectDocument(UnitSystem.Metric)` with no project template. The four families were created with the Revit API. Each family document used the installed blank `Metric Door.rft` or `Metric Window.rft` only as its empty family container; each saved family contains one programmatic rectangular extrusion written by the author. No template project, sample family instance, title block, linked model, shared parameter, or Autodesk sample BIM component was placed in the project.
- **Saves and exports:** the `.rvt` is the file written by Revit's `Document.SaveAs`, and the `.ifc` is the native IFC4 export made by Revit 2020 from that same saved project. All family `.rfa` files are the files saved by Revit's `Document.SaveAs`.

## Files

| File | Bytes | SHA-256 | Role |
| --- | ---: | --- | --- |
| `re612-door-window.rvt` | 856064 | `81d04048a8cb4a903d33fa8cf15cafbafd84fe03b7b525004c375efbe94eb90d` | Revit 2020 original project |
| `re612-door-window.ifc` | 47169 | `047dee718cb28bcb7cd186d3399331045e8f0f78515021b88d79d8220d2b1aa3` | Revit 2020 native IFC4 export (public-scrubbed) |
| `re612-door-800x2100.rfa` | 401408 | `1436bde4a06718b2bdc2f2d37b57f608791ffdb555fce400b7a97cf732cc741b` | Original door family, 800 x 2100 mm |
| `re612-door-900x2000.rfa` | 397312 | `e6492ac663393c9e9e73e0df558d609d693f47e7890e3ad9b210d7afc394b6b2` | Original door family, 900 x 2000 mm |
| `re612-window-1000x1000.rfa` | 385024 | `8af511f6ad01601f09fe01b757ddafee168134db29c8e6437e06eb9fe9c4a956` | Original window family, 1000 x 1000 mm |
| `re612-window-1200x1200.rfa` | 385024 | `df7d62ad89887c2ac88fa0c842bddb89191d470ed71680c7fa45f03a065e4fa5` | Original window family, 1200 x 1200 mm |
| `native-authoring.json` | 3783 | `919966dd7f7358d641e8894201e6aa03962d273f2a0333803bfb056ec264614a` | Machine-readable authoring provenance and geometry summary |

The `.rvt` and `.rfa` files are exactly as saved by Revit and were not modified. The `.ifc` is the Revit IFC4 export with two representation changes: its CRLF line endings are stored as LF, following the repository's text-file convention, and the values of the `Host` and `Database` fields in the STEP header comments were replaced with `[scrubbed for public distribution]` to remove a workstation name and a temporary export path. No entity, type, relationship, property, geometry, or other header field was changed. The untouched raw export before those changes had **47900 bytes** and SHA-256 `7ecaf2987d5f466b8f7535ba76746fe5ec87809ef53230acc73bb1abd4a668bc`. The `.license.json` sidecars describe the distributed files with their SHA-256 values above.

## Geometry and placement

The project contains one straight wall, four hosted instances, and four family documents. The wall is created with `Wall.Create` from (0, 0, 0) to (16 ft, 0, 0), with unconnected height 3 ft. It uses the new empty project's default basic wall type (200 mm wide in the native IFC quantity set). Elements and instance marks are:

| Mark | Revit element id | Host wall id | Family type | Placed at x | Native geometry dimensions (mm) |
| --- | ---: | ---: | --- | ---: | --- |
| `RE612-D-A` | 3540 | 2472 | `RE612 Door 800x2100` | 2 ft (609.6 mm) | 800 wide x 2100 high x 15.24 deep |
| `RE612-D-B` | 4503 | 2472 | `RE612 Door 900x2000` | 5 ft (1524 mm) | 900 wide x 2000 high x 15.24 deep |
| `RE612-W-A` | 5417 | 2472 | `RE612 Window 1000x1000` | 9 ft (2743.2 mm) | 1000 wide x 1000 high x 15.24 deep |
| `RE612-W-B` | 6322 | 2472 | `RE612 Window 1200x1200` | 13 ft (3962.4 mm) | 1200 wide x 1200 high x 15.24 deep |

Each family has one closed rectangular profile on a vertical sketch plane and one extrusion of 0.05 ft = **15.24 mm**. Width is centered on the family x axis, width runs from -width/2 to +width/2, height runs from z = 0 to the type height, and the extrusion is centered on the family's y plane. Door families were created from the blank `Metric Door.rft` and window families from the blank `Metric Window.rft`; the window families' `Default Sill Height` parameter is 900 mm.

## Native IFC4 quantity oracle

The native export is an IFC4 file written by Revit 2020 for this project; the quantity values below are Revit's own property values, not values computed by rvt-rs. The raw and at-rest public-scrubbed files have the same entities and quantities. It has one `IFCWALL`/`IFCWALLTYPE`, two `IFCDOOR` plus their two door types, two `IFCWINDOW` plus their two window types, four `IFCOPENINGELEMENT` occurrences (one per hosted instance), one `IFCBUILDINGSTOREY`, and the following four door/window quantity sets. The native IFC project declares `.MILLI. .METRE.` for length (the quantities below are in the project's millimetres) and square metres for area:

| Native IFC set / element | Width (mm) | Height (mm) | Area (m²) |
| --- | ---: | ---: | ---: |
| `Qto_DoorBaseQuantities` — `RE612-D-A` | 800 | 2100 | 1.68 |
| `Qto_DoorBaseQuantities` — `RE612-D-B` | 900 | 2000 | 1.8 |
| `Qto_WindowBaseQuantities` — `RE612-W-A` | 1000 | 1000 | 1.0 |
| `Qto_WindowBaseQuantities` — `RE612-W-B` | 1200 | 1200 | 1.44 |

The reconstructed rvt-ifc output normalizes length quantities to SI metres (0.8, 2.1, 1.68 etc.); its door/window width, height, and area values agree with the native values above after that unit conversion.

There are four `Qto_OpeningElementBaseQuantities` sets, one per hosted door/window opening, and one `Qto_WallBaseQuantities` set on the native wall. There are no spaces, slabs, or other product categories in this fixture.

## Verification

- The four door/window native quantity sets above and all of their values were read directly from the saved native IFC4 export. The RVT is the same project from which that IFC was exported before header scrubbing. Counts were checked from the same file.
- With the current `rvt-ifc` baseline reader for Revit 2020, this project yields only opening, wall, and other existing quantity sets: it produces **zero** `Qto_DoorBaseQuantities` and **zero** `Qto_WindowBaseQuantities` sets for this file. With the RE-612 implementation, it gains exactly the two door and two window sets listed above and reproduces all twelve width/height/area values after unit normalization. This is an original 2020 authoring test, not an Autodesk or repository stock-sample fixture.
- Public-safety checks: the distributed IFC contains no workstation name or personal profile path; its `Host` and `Database` header values are scrubbed and line endings are LF. The `.rvt`, `.rfa`, and metadata were scanned for the contributor workstation name and personal profile path; none occur. Only the public contributor name `WallanceLee` and the public workspace folder are present in authoring provenance; the RVT embeds the public workspace's save/temporary path, not a personal profile path.
