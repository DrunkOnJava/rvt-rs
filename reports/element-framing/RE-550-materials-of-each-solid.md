# RE-550: a family element's materials are those its solids are drawn in

**Date:** 2026-12-22
**Issues:** #2426 (a contributor holds what the faces of an element name to the materials in Revit's own export); follows RE-82 (a family type's material map), RE-200 (an instance's material parameters), RE-547 (a material's name) and RE-548 (stairs, railings and layers)
**Artefacts:** 19 projects with Revit's own export of each: Autodesk's `rac_basic` (2018 and 2024), `rac_advanced`, `rme_basic`, `rme_advanced`, `rst_basic` (2024 and 2026) and `rst_advanced` (2019), Snowdon Towers Architectural and Structural, the BIM4LCA office and housing, Core Interior, RE1 Architecture, 255ribeiro's four and BIM-Speed's Vitoria (2018). The exports of Autodesk's samples and of Snowdon are local only
**Probe:** `probes/examples/probe_re550_solid_materials.rs`. **Scorer:** `tools/re/element_materials_vs_ifc.py`
**Status:** Positive. With RE-547 and RE-548, 46,106 of the 46,237 elements of 19 projects have exactly Revit's materials, 99.7 %, where 43,061 had, 93.1 %. Of the 14,531 family elements this reads, 14,516 have them.

## 1. What was missing

A family element had the materials its type's map lists. The map doesn't know paint, a material the instance sets itself, or one a nested part is given. And it lists what the type is made of, not what a solid of the element is drawn in. So a painted window lacked its paint, and a steel column with another steel than its type's had the type's.

## 2. Where the file says it

The element's saved graphics draw it solid by solid, and every face names its material in `m_renderStyleId`, whatever gave it: the form, a parameter of the type or the instance, or paint. An imported mesh (`GPolyMesh`) has one, `m_materialID`.

Revit's exports don't list all of those. Its open-source exporter gives each solid one (revit-ifc, `BodyExporter.GetBestMaterialIdForGeometry`): the material that covers the most area of its faces, faces without one left out, and of two that cover the same the one with the smaller id. On 854 elements of these projects a face names a material that Revit doesn't list, because another covers more of its solid. A solid with none has the element's Structural Material, or that of its duct or pipe system's type (`CalcBestMaterialIdFromParameter`), else `<Unnamed>`. A family element written as a covering has one material, its first solid's, or none (`CeilingExporter.ExportCovering`).

## 3. The rule

Each family element, but for the parts of a curtain wall, has the material of each of its solids at the Fine level of detail:

- **One material on a solid's faces** is the solid's. The faces are measured only where a solid has several, by their triangles.
- **A plane with no boundary** doesn't count. It's what a cut leaves of a face it takes away. 58 cut beams of `rst_advanced` and 22 of the housing have one, in the material under their paint.
- **A solid with none** has the element's Structural Material, its own or its type's. No solid of these files has a duct or pipe system whose type has a material. In a file where one does, such an element keeps what it had.
- **Without that** it's `<Unnamed>` from Revit 2024 on. In the exports by Revit 2017 and 2018 it isn't listed, but for a solid in a material of Revit's own (an id below -1), which is.
- **Trees and people** are `<Unnamed>` from Revit 2024 on (RE-202), and have none in Revit 2017's export.
- **A covering** has its material where all its solids have the same one, else none.
- **A part drawn in some views alone**, a nested detail item for one, is passed over. An element with a part that isn't read keeps what it had.

An element with no solid of its own is drawn by a symbol, and one is read for all that a symbol draws. On 38 files of 2015 to 2027, 86,393 family elements read one by one have the same as what their symbol gives, every one.

## 4. What it gives

Elements in rvt-rs's export and in Revit's, and those with exactly Revit's materials, before RE-547 and with all three changes:

| project | elements | before | after |
|---|---:|---:|---:|
| `rst_advanced` 2019 | 920 | 288 | 920 |
| `rst_basic` 2024 | 816 | 596 | 816 |
| `rst_basic` 2026 | 816 | 596 | 816 |
| `rac_basic` 2018 | 438 | 307 | 380 |
| `rac_basic` 2024 | 456 | 399 | 456 |
| `rac_advanced` 2026 | 5,567 | 5,466 | 5,555 |
| `rme_basic` 2024 | 6,805 | 6,676 | 6,797 |
| `rme_advanced` 2024 | 6,792 | 6,663 | 6,784 |
| Snowdon Towers Architectural (local only) | 5,945 | 5,535 | 5,935 |
| Snowdon Towers Structural (local only) | 1,261 | 1,240 | 1,261 |
| BIM4LCA office, concrete, as built | 12,666 | 11,940 | 12,645 |
| BIM4LCA housing, concrete, as built | 1,430 | 1,157 | 1,426 |
| Core Interior | 854 | 836 | 854 |
| RE1 Architecture | 73 | 72 | 73 |
| Vitoria 2018 | 1,314 | 1,214 | 1,308 |
| `modelo_bim` 2023 | 37 | 31 | 35 |
| `Exemplo_data` 2023 | 37 | 36 | 36 |
| `teste_export_2025` | 8 | 7 | 7 |
| `Projeto1` | 2 | 2 | 2 |
| all | 46,237 | 43,061 | 46,106 |

Of the family elements that aren't parts of a curtain wall, all but one of those in the exports are read. 14,516 of 14,531 have Revit's materials. 32 of them are coverings that Revit gives none. The other 15 are 12 solar panels in Revit 2017's export of `rac_basic`; two potted plants, whose plant is a nested part that isn't read; and a door with a solid Revit doesn't draw.

The 12 panels are drawn at another level of detail there, not in other materials. Revit 2017's export lists three materials for each, where Revit 2024's lists five. Read at Medium, the file gives those three, and then all 303 of its family elements that are in the export have Revit 2017's materials. At Fine 291 do. So that export was made from a view at Medium, where the panels' cells and rack aren't drawn. rvt-rs reads every element at Fine, as Revit's exporter does where no view says otherwise.

No element that had Revit's materials has others now, but for 9 roofs that Revit splits into pieces (RE-548).

The full measurement ([run](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51106144949)) scores the elements that Revit gives materials:

| models | elements | before | after |
|---|---:|---:|---:|
| 42 reference models, some of them among the 19 | 54,609 | 50,185 | 54,473 |
| 15 held-out models, scored as counts | 3,213 | 2,525 | 3,147 |

None of these rules was made on a model of the second row. Three more held-out models are left out of it: `modelo_bim` and `teste_export_2025` are among the 19, and Vitoria is another state of one of them. None of the 60 has fewer than before.

`element_materials_vs_ifc.py` and `layer_sets_vs_ifc.py` drop the white space around a material's name from this change on. Revit 2018's exporter writes ` <Unnamed>`, with a space in front, and later ones don't.

Every material that Revit's exports style has Revit's colour and transparency there, 867 of 867, where 834 had.

One stair flight in each of the office's four building files is in a grating, which is 66 % see-through in Revit's export, and so in the GLB.

An export takes as long as before, and more memory: on the BIM4LCA office 1,350 MB at its peak, where it was 1,120.

## 5. What is left

Of the 131 elements left:

- 38 glass panels of `rac_basic` 2018 that Revit 2018 has in `<Unnamed>` and Revit 2024 in glass, and its 12 solar panels, drawn at Medium there;
- 19 roofs and floors that Revit splits into pieces, and 4 sloped roofs of files from before Revit 2024 (RE-548);
- 20 walls with a layer without a material, 16 stairs and parts of stairs from before component stairs, and a landing (RE-548);
- 8 wall sweeps of `rac_advanced`. Its export gives them a material, where Revit's exports of two other projects give 267 sweeps none, so rvt-rs gives none;
- 13 others: the two plants and the door named above; two roofs whose type's layers rvt-rs doesn't read; four floors with a deck or a membrane that has no thickness; two pads and a foundation slab of `rac_basic` 2018 that get none; and a wall that Revit gives its default material.
