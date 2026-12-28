# RE-81 — Revit 2023 element records

**Date:** 2026-09-27
**Issue:** #421
**Artefacts (local only, no licence):** `255ribeiro/intro_ifc` `Exemplo_data.rvt` (Revit 2023, build 20221122) and `modelo_bim.rvt` (Revit 2023, build 20220503), each with Revit's own IFC4 export.
**Probe:** `examples/probe_re81_2023_element_records.rs`

**Result:** positive for element identity. Every element Tag of both exports is found, and on `modelo_bim` nothing else is. Not yet wired into the exporter.

## The 2023 prologue

2023 records sit behind the marker RE-80 derives from the schema: `[Outline][0xFF x 4][ElementParents]`, which is `3c 01 ff ff ff ff 82 05` on 2023. Relative to the marker:

| field | 2023 | 2024 and 2025 |
|---|---:|---:|
| ElementId | `u32` at -52 | `u64` at -80 (record `+0x00`) |
| BuiltInCategory | `i64` at -38 | `i64` at -62 (`+0x12`) |
| container reference | `u64` at -30 | same (`+0x32`) |
| placement kind | `u32` at -14, `0xffffef7f` placed | same (`+0x42`) |
| bounding box | six `f64` after the marker | same |
| ElementHeader tag | `u16` at -44 (`0x0576` = 1398) | |

The tail of the prologue is 2024's; only the id and category sit elsewhere. The ElementId offset was found by matching every `u32` before each marker against the export's Tags: -52 holds 44 of the 45 distinct Tags on `Exemplo_data` and 37 of 37 on `modelo_bim`. The 45th is in a record at the very start of its partition, which a first scan missed. The category offset holds a `BuiltInCategory` on every record whose marker is preceded by one.

The first reference list is not a list of `u64` ElementIds at the 2024 position (its values read as packed `u32` pairs), so references are not decoded yet.

## The instance rule

RE-21's rule (placed, no container, a box with volume), applied to the 2023 fields:

| file | category | instances | Tags of Revit's export | not in it |
|---|---|---:|---:|---:|
| `modelo_bim` | walls | 4 | 4 | 0 |
| | doors | 1 | 1 | 0 |
| | windows | 10 | 10 | 0 |
| | floors, roofs, foundations | 1, 1, 4 | 1, 1, 4 | 0 |
| | structural columns, framing | 8, 8 | 8, 8 | 0 |
| `Exemplo_data` | walls | 17 | 17 | 0 |
| | doors, windows | 10, 9 | 10, 9 | 0 |
| | floors | 1 | 1 | 0 |
| | generic models | 22 | 8 | 14 |
| | rooms | 9 | (9 `IfcSpace`, which carry no Tag) | |

Revit export Tags not found: 0 on both files. The 8 generic models Revit exports are window trims and cuts nested in the windows (`M_Moldura-janela-interior-plana`, `M_Recorte-Janela-Exterior-Plana`); the 14 it leaves out are other nested pieces of the same windows, with 13 references where the exported ones have 11. RE-79's mutual-reference rule does not separate them in 2023, because the reference lists are not decoded.

Update 2026-09-27 (RE-85): 2023's reference lists carry door and window hosts as 2024's do. The nearest exported wall a door's or window's list names binds it: 19 of 19 on `Exemplo_data` and 11 of 11 on `modelo_bim` take the wall Revit's filled opening voids, and with RE-83's cut 15 of the 30 openings equal Revit's within 0.01 ft (all but one within 1 ft).

## Not claimed

- The exporter still reads element records on 2024 and 2025 only; admitting 2023 needs the second prologue (RE-30), names and types, storeys and references on this layout (#421).
- Two files of one author; other 2023 files may differ.

## Implemented (2026-09-27, #421)

`partition_element_records_2023::scan_records` decodes 2023 records with the layout above, requiring a declared ElementId and the `ElementHeader` tag after it. The two reference lists after the box are `u32`-counted lists of `u32` ElementIds (2024 writes `u64`): a window lists the components nested in it and each component lists the window.

`partition_schema_mvp::recover_2023_records` exports each placed instance of a recovered category under the RE-21 rule, with its box as its body. A family instance (schema class `FamilyInstance`, RE-76's tag at the same place on 2023) that a placed door or window names, and that names it back, is nested in it and left out. The class test matters: a host wall and the doors it hosts name each other as well, and without it 10 of `Exemplo_data`'s 17 walls were dropped.

Exported with `rvt-ifc`, Tags against Revit's IFC4 exports:

| file | rvt-rs | Revit | common | outside Revit's export | missing |
|---|---:|---:|---:|---:|---:|
| `modelo_bim` | 37 | 37 | 37 | 0 | 0 |
| `Exemplo_data` | 37 | 45 | 37 | 0 | 8 (window trims) |

The 8 are the frames and sill cuts nested in 4 windows (`M_Moldura-janela-interior-plana:Quadro`, `M_Recorte-Janela-Exterior-Plana:com peitoril`). Revit exports those and leaves out the 16 mullion-pattern components (`M_Padrão do montante_2x2`) nested in the same windows. Their records differ only in their type and their reference lists, so no decoded rule separates them. All 24 are left out rather than guessed.

Entity types are Revit's except for 4 spread footings on `modelo_bim` (`Sapata distribuída - Cônica`), which Revit writes as `IfcSlab .BASESLAB.` and rvt-rs as `IfcFooting`, the category's default. The family most likely carries an "Export to IFC As" override, which is not read on 2023. Rooms: 9 `IfcSpace`, as in Revit's export (IfcSpace carries no Tag).

Einhoven (magnetar, Revit 2023, no Revit export available) goes from 24 walls (the 2023 ArcWall path) to 26 walls, 9 curtain panels and 2 windows. The additions are unverified.

The export diagnostics carry a warning listing what a 2023 export does not read.

## Since 2026-12-25: what's nested in a door or window

No rule told the 8 frames and sill cuts of `Exemplo_data` from the muntins nested in the same windows, so all were left out. The rule is in their saved graphics.

| nested in the 4 windows | elements | solids it's drawn with | in Revit's export |
|---|---:|---|---:|
| `M_Moldura-janela-interior-plana`, `M_Recorte-Janela-Exterior-Plana` | 8 | at every detail level | 8 |
| `M_Padrão do montante_2x2` | 14 | from the medium level on | 0 |

Revit's exporter draws an element at the detail level of the view that's exported, and at fine without a view (revit-ifc, `GeometryUtil.GetIFCExportGeometryOptions`; CLEANROOM.md source 5). It writes a family instance that is no door or window only if there's a body then (RE-557). This export was made from a coarse view: its door `337211` lacks the handle too, 63 mm deep, which the family draws at the fine level alone. So the muntins are missing for the view's sake. Revit 2024's export of Snowdon Towers Architectural (local only) does have such muntins, `Muntin Pattern_3x1` among them.

rvt-rs draws every element at the fine level. It writes all 22 now, and has every element of this export: 45 of 45. The 8 have Revit's body, to 0.1% of its volume. What's nested in a door or window and draws nothing at the fine level is left out by RE-557, as on files from Revit 2024 on, where this rule never was. Without the saved graphics (`--no-saved-meshes`) all 22 are written, each as its record's box, like any other element.

