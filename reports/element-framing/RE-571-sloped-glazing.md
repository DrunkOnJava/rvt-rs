# RE-571: a roof of sloped glazing is its panels and mullions

**Date:** 2026-12-23
**Issues:** #2468 (WallanceLee: six roofs of sloped glazing that rvt-rs doesn't list), #1865 (corner mullions between two curtain walls); follows RE-46, RE-72 and RE-449 (a curtain wall and its parts), RE-31 (the owner in `Global/ElemTable`) and RE-537 (beam systems and trusses as assemblies)
**Artefacts:** Autodesk's `rac_advanced`, its 2019, 2026 and 2027 saves, against Revit 2026's IFC4 export of the 2026 save (local only; the ids are the same in all three); for section 3 also `rac_basic`, `rme_basic` and Snowdon Towers Architectural (Revit's exports local only), RE1 Architecture (MIT) and the BIM4LCA office and housing (CC BY-SA 4.0)
**Readers:** `rvt::research::native_glazed_roofs`, `partition_schema_mvp::curtain_owners`. **Scorer:** `tools/re/aggregates_vs_ifc.py`
**Status:** Positive. The three such roofs of `rac_advanced` have Revit's name and storey, no body of their own, and exactly the 54 panels and mullions each that Revit's export has under them, on all three saves. GLAZEDSTATUS

## 1. What was wrong

Revit's Sloped Glazing is a roof with a curtain grid. Its export writes an `IfcRoof` with no body, and the panels and mullions as its parts. rvt-rs gave the three of `rac_advanced` a solid body, the name `Roof-165755`, no type and no parts, so the glass was drawn over a solid block and the panels and mullions stood on the storey by themselves.

## 2. Where the file says it

- A roof's record (`ProfileRoof` by extrusion, `Roof` by footprint) names its type in `m_roofAttributesId`. For the other roofs that's a `RoofAttributes`, which has layers. For these three it's a `CurtainRoofAttributes`, with the type's name in `SymbolInfo.m_name`.
- `Global/ElemTable` gives each panel and mullion its owner: the roof.

## 3. The owner is Revit's whole

Every panel, mullion, door and curtain wall that Revit's export puts under a curtain wall or one of these roofs, against its owner in `Global/ElemTable`:

| | parts in Revit's export | whose owner is Revit's whole | other |
|---|---:|---:|---:|
| `rac_advanced` 2026 | 4,642 | 4,642, 162 of them in the three roofs | 0 |
| `rac_basic` 2024 | 193 | 193 | 0 |
| `rme_basic` 2024 | 2,095 | 2,095 | 0 |
| Snowdon Towers Architectural | 1,911 | 1,822 | 89 |
| RE1 Architecture | 13 | 13 | 0 |
| BIM4LCA office, concrete, as built | 10,330 | 10,330 | 0 |
| BIM4LCA housing, timber, as built | 522 | 522 | 0 |

The 89 are the mullions of Snowdon's solar panels. Their owner is a wall that Revit's export doesn't have. In none of the seven does a curtain wall or one of these roofs own an element of Revit's export that isn't its part there.

rvt-rs keeps its own rules for curtain walls (RE-46, RE-72, RE-449), which give the 89 their wall. The owner is used only for a part that those leave without a whole, and only where it's one of these roofs or a curtain wall:

- the 162 parts of the three roofs;
- the office's 1417045 and 1430620, corner mullions on the grids of two curtain walls;
- 5 of the 79 corner mullions of `rac_advanced`'s 2027 save, whose lists name both walls and no grid (#1865).

## 4. What rvt-rs writes

- **The roof** is an `IfcRoof` with no body, named `Sloped Glazing:<type>:<ElementId>`, on its storey, with its panels and mullions under it. A door or window set in the grid is one of its parts too, as in a curtain wall; no file here has one.
- **Its parts** are external, as Revit has all 162. rvt-rs left that out.
- **Its type** is an `IfcRoofType` with the name and GlobalId of Revit's. Revit writes an `IfcCurtainWallType` there, which IFC4 doesn't allow on an `IfcRoof` (`IfcRoof.CorrectTypeAssigned`).
- **A roof without an element record** is added from its own record, on the Level that names. WallanceLee's six are like that. No file here has one, so that part rests on the same rule and on no measured file.

On `rac_advanced`, against Revit's export of the 2026 save:

| | before | after |
|---|---|---|
| parts with Revit's whole, 2026 save | 4,480 of 4,642 | 4,642 |
| the same, 2027 save | 4,475 | 4,642 |
| the same, 2019 save | 4,480 | 4,642 |
| a whole that Revit's export doesn't have | 0 | 0 |
| the three roofs' names | 0 of 3 | 3 of 3, on each save |
| `IsExternal` equal on the 162 parts | 0 | 162, on each save |

On the BIM4LCA concrete office as built, 10,330 of 10,330 parts have Revit's whole, where 10,328 had.

GLAZEDRESULT

## Reproduce

```bash
cargo run --release -p rvt-probes --example probe_export_ifc -- model.rvt rvt-rs.ifc
python3 tools/re/aggregates_vs_ifc.py rvt-rs.ifc revit.ifc
cargo run --release -p rvt-probes --example probe_2468_every_element -- model.rvt --json > elements.jsonl
```
