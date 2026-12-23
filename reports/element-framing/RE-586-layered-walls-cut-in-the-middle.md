# RE-586: a layered wall that's cut away from its ends takes its saved mesh

**Date:** 2026-12-23
**Issues:** #1194 (walls with Revit's body); follows RE-520 and RE-584 (one-layer walls), RE-585 (a layered wall under one sloping plane)
**Reference exports:** Revit's own of the eight BIM4LCA models, two buildings in four versions each (CC BY-SA 4.0). MIDDLEREFS
**Reader:** `src/ifc/mesh_wall_ends.rs` (`cut_in_the_middle`)
**Status:** MIDDLESTATUS

## 1. Why a layered wall isn't its mesh

Revit's export ends each layer of a wall at its own place at a corner. The mesh Revit saves ends flat there. So for a wall of several layers rvt-rs makes the body itself, and on the two buildings as built 397 of 450 have Revit's, where the mesh has it on 157.

What rvt-rs can't make is a cut it doesn't know of: a roof through the wall's side, a beam, another wall. The mesh has every one.

## 2. Where they differ

Away from the corners the mesh is right. The two long faces of a wall, 1.5 thicknesses and at least 1 ft from its ends, compared between the drawn body and the mesh, on every layered wall without openings that's long enough:

| missing from the mesh, on the worse face | walls | rvt-rs's body is Revit's | the mesh is |
|---|---:|---:|---:|
| under 0.5 % | 177 | 168 | 67 |
| 0.5 to 5 % | 0 | | |
| over 5 % (least 8.8 %) | 19 | 0 | 9 |

So a wall is cut in its middle or it isn't, with nothing between.

## 3. The rule

A wall of several layers is drawn from its mesh where the mesh lacks over 1 % of the drawn middle's volume, and more than the two differ by at the ends. The drawn body is wrong by at least the first and the mesh by at most the second, so the mesh is the nearer. A wall under one sloping plane has Revit's own body by RE-585 and isn't asked.

With openings in the wall they are cut out of the drawn body first, and the mesh has to have every one of them already (RE-584).

A wall too short to have a middle keeps its body.

## 4. Measured

MIDDLETABLE

## Reproduce

```bash
cargo run --release -p rvt-probes --example probe_export_ifc -- model.rvt rvt-rs.ifc
python3 tools/re/mesh_bodies_vs_ifc.py rvt-rs.ifc revit.ifc
```
