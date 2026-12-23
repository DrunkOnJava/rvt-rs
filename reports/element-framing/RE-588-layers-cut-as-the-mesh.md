# RE-588: a layered wall's own ends and its saved mesh's cuts make Revit's body

**Date:** 2026-12-23
**Issues:** #1194 (walls with Revit's body), #408; follows RE-521 (each layer ends at its own place at a corner), RE-584 to RE-586 (what a wall's saved mesh gives)
**Reference exports:** Revit's own of the eight BIM4LCA models, two buildings in four versions each (CC BY-SA 4.0), of Autodesk's Snowdon Towers Architectural 2024, `rac_advanced` 2026 and `rac_basic` 2024 (local only)
**Reader:** `src/ifc/mesh_wall_layers.rs`
**Status:** LAYERSSTATUS

## 1. Two halves

Revit's export writes a wall of several layers as an item for each. rvt-rs has two sources for such a wall, and each is right about one half of it:

- **the wall made of its layers** ends each of them where Revit does, at a corner of two or more walls. It doesn't know of every roof, beam or other wall that cuts into it further in;
- **the mesh that Revit saved** has every cut. But it has no layers, and ends flat at a corner.

RE-586 tried the mesh alone where it lacked more than the ends could account for. That gave some walls the right volume and took a right corner away from them, by up to 1.1 ft.

## 2. The rule

The wall is read at every depth at which the mesh or the plan of the drawn wall has a corner, and in between nothing changes. At each depth:

- a plane along the wall cuts the mesh. At each height that gives the runs of wall there are,
- the drawn wall says where its layer starts and ends at that depth and height,
- the first run starts there and the last one ends there, whichever of the two is longer. But where the layer goes further past the mesh than 1.5 times the wall's thickness (or 1 ft, if that's more), the mesh is cut there and keeps its end,
- a slope that reaches the end of the mesh, such as a roof's, goes on along its own line.

The runs over all heights make an outline, with holes. It's read at a quarter, a half and three quarters of the way between two depths. Where all three are the same it's extruded, and depths that go on from each other make one solid. Where each corner moves along a straight line, at a mitre or under a roof that slopes across the wall, the solid is a body of faces. Where one doesn't, something else changes on the way, and the wall keeps its body.

A wall keeps the body it has where this takes nothing off it. So it does where an opening written in the wall takes anything more off it, since the mesh has every opening already. And so it does where the mesh has wall that the drawn body hasn't: past a face, past the end of its longest layer, or at a height where a layer has stopped. There the drawn ends are no guide.

The mesh may be narrower than the plan, though: a whole layer can be cut away. That counts as a cut only where the layer is longer than the corners at its two ends can account for.

## 3. What it says of walls that are right already

The rule was first tried outside rvt-rs, on every layered wall of five models whose mesh closes. Of those that had Revit's body already 1,084 can be read this way, and all of them come out the same, within 0.1 % of their volume and 0.002 ft. LAYERSRIGHT

## 4. Measured

LAYERSTABLE

## Reproduce

```bash
cargo run --release -p rvt-probes --example probe_export_ifc -- model.rvt rvt-rs.ifc
python3 tools/re/mesh_bodies_vs_ifc.py rvt-rs.ifc revit.ifc
```
