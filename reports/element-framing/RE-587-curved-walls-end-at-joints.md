# RE-587: a curved wall's four corners are its saved mesh's

**Date:** 2026-12-23
**Issues:** #1194 (walls with Revit's body); follows RE-75 (a curved wall is its arc's ring sector) and RE-520 (a one-layer wall's ends from its saved mesh)
**Reference export:** Revit 2024's own IFC4 export of Autodesk's Snowdon Towers Architectural 2024 (local only)
**Reader:** `src/ifc/mesh_wall_arcs.rs`
**Status:** ARCSTATUS

## 1. What was wrong

rvt-rs draws a curved wall as the sector of a ring: its location arc, half the wall's thickness either way, between the arc's two ends. So it ends on a radius. Where it meets another wall Revit cuts it along that wall's face, or lets it go on to there, and its two faces end at different places.

On Snowdon Towers 24 walls are curved. Both radii are right on all of them. ARCENDS

## 2. The rule

A curved wall of one layer keeps its two arcs and takes its four corners from its saved mesh, where

- every point of the mesh lies on one of the two arcs, within 0.001 ft, and between the wall's base and top,
- the mesh's level faces at the base and at the top each cover the plan between those corners, within 1 %.

The mesh needn't close: on seven of these walls its points are up to 0.001 ft apart at a corner. A mesh with a point anywhere else has another cut, and the wall stays as it was. It isn't drawn from the mesh, whose arcs are coarser chords, because Revit's export writes true arcs.

A curved wall of several layers isn't touched. Each of its layers could end at a place of its own, and no model measured has one that shows it.

## 3. Measured

ARCTABLE

## Reproduce

```bash
cargo run --release -p rvt-probes --example probe_export_ifc -- model.rvt rvt-rs.ifc
python3 tools/re/mesh_bodies_vs_ifc.py rvt-rs.ifc revit.ifc
```
