# RE-584: a one-layer wall with openings takes its saved mesh, too

**Date:** 2026-12-23
**Issues:** #1194 (walls with Revit's body); follows RE-520 (a one-layer wall without openings)
**Reference exports:** Revit's own of the eight BIM4LCA models, two buildings in four versions each (CC BY-SA 4.0). ONELAYERREFS
**Reader:** `src/ifc/mesh_wall_ends.rs`
**Status:** ONELAYERSTATUS

## 1. What the saved mesh is for such a wall

The mesh Revit saves for a wall has everything cut from it: joins, floors, roofs, doors and windows. For a wall of one layer that is the body Revit's export writes. On the two BIM4LCA buildings as built 515 walls of one layer have a mesh that closes, and all 515 have Revit's volume and heights. There isn't one where rvt-rs's own body is Revit's and the mesh isn't.

RE-520 took the mesh where the two differ, but not on a wall with an opening in it: the mesh has the hole already, and the opening would cut it twice. 14 of the 515 were still wrong, 13 of them for that.

Revit's export does write both. On those walls it has the wall as one face set with the hole in it, and the opening beside it, related by `IfcRelVoidsElement`. Cutting the opening again takes nothing.

## 2. The rule

A one-layer wall with openings is drawn from its mesh, and its openings stay, where

- the mesh is one closed piece between the wall's two faces,
- the body as it's drawn, less its openings, isn't that mesh by volume,
- the mesh holds nothing of the wall in any of the openings: neither face has any area there.

The last keeps an opening that rvt-rs writes too large from cutting more than Revit does. Such a wall keeps its body, and so does one with an opening whose box isn't known.

The same now goes for a one-layer wall whose ends rvt-rs drew by its neighbours' layers, with or without openings.

## 3. Measured

ONELAYERTABLE

## Reproduce

```bash
cargo run --release -p rvt-probes --example probe_export_ifc -- model.rvt rvt-rs.ifc
python3 tools/re/mesh_bodies_vs_ifc.py rvt-rs.ifc revit.ifc
```
