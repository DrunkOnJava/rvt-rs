# RE-571: a roof of sloped glazing is its panels and mullions

**Date:** 2026-12-23
**Issues:** #2468 (WallanceLee: six roofs of sloped glazing that rvt-rs doesn't list); follows RE-46 and RE-72 (a curtain wall and its parts), RE-31 (the owner in `Global/ElemTable`) and RE-537 (beam systems and trusses as assemblies)
**Artefacts:** Autodesk's `rac_advanced`, its 2019 and 2026 saves, against Revit 2026's IFC4 export of the 2026 save (local only); for section 3 also `rac_basic`, `rme_basic`, Snowdon Towers Architectural (Revit's exports local only), RE1 Architecture (MIT) and the BIM4LCA office and housing (CC BY-SA 4.0)
**Scorer:** `tools/re/saved_elements_vs_ifc.py` for the elements; the comparison of parts is in section 3
**Status:** Positive. The three such roofs of `rac_advanced` have Revit's name, storey and type, no body of their own, and exactly the 54 panels and mullions each that Revit's export has under them.

## 1. What was wrong

Revit's Sloped Glazing is a roof with a curtain grid. Its export writes an `IfcRoof` with no body, and the panels and mullions as its parts. rvt-rs gave the three of `rac_advanced` a solid body, the name `Roof-165755`, no type and no parts, so the panes were drawn twice over and stood on the storey by themselves.

## 2. Where the file says it

- A roof's record (`ProfileRoof` by extrusion, `Roof` by footprint) names its type in `m_roofAttributesId`. For the other roofs that's a `RoofAttributes`, which has layers. For these three it's a `CurtainRoofAttributes`, with the type's name in `SymbolInfo.m_name`.
- `Global/ElemTable` gives each panel and mullion its owner: the roof.

## 3. The owner is Revit's whole

Every part that Revit's export puts under a curtain wall or one of these roofs, against its owner in `Global/ElemTable`:

| | parts in Revit's export | whose owner is Revit's whole | other |
|---|---:|---:|---:|
| `rac_advanced` 2026 | 4,642 | 4,642, 162 of them in the three roofs | 0 |
| `rac_basic` 2024 | 193 | 193 | 0 |
| Snowdon Towers Architectural | 1,911 | 1,822 | 89 |
OWNERROWS

The 89 are the mullions of Snowdon's solar panels, whose owner is another wall. No panel or mullion that one of the three roofs owns is left out of it in Revit's export.

rvt-rs keeps its own rules for curtain walls, which give Revit's whole on all of these. Only a part with no whole yet takes a glazed roof as its owner.

## 4. What rvt-rs writes

- **The roof** is an `IfcRoof` with no body, named `Sloped Glazing:<type>:<ElementId>`, on its storey, with its panels and mullions under it. A door or window set in the grid is one of its parts too, as in a curtain wall; no file at hand has one.
- **Its parts** have `IsExternal`, which Revit gives all 162 and rvt-rs left out.
- **Its type** is an `IfcRoofType` with the GlobalId of Revit's. Revit writes an `IfcCurtainWallType` there, which IFC4 doesn't allow on an `IfcRoof` (`IfcRoof.CorrectTypeAssigned`).
- **A roof without an element record** is added from its own record, on the Level that names. WallanceLee's six are like that; none of the files here is, so that part rests on the same rule and on no measured file.

| | before | after |
|---|---|---|
| name, storey and type GlobalId of the three roofs | storey only | all three, on both saves |
| parts under them | 0 of 162 | 162 of 162, on both saves |
| `IsExternal` on the parts | 0 of 162 | 162 of 162 |

GLAZEDRESULT

## Reproduce

```bash
cargo run --release -p rvt-probes --example probe_export_ifc -- model.rvt out.ifc
cargo run --release -p rvt-probes --example probe_2468_every_element -- model.rvt --json > elements.jsonl
```
