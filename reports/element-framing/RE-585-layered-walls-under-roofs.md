# RE-585: a layered wall's sloping top is one plane of its saved mesh

**Date:** 2026-12-23
**Issues:** #1194 (walls with Revit's body); follows #1478 (a wall under a roof drawn from its slopes) and RE-520 (a one-layer wall's saved mesh)
**Reference exports:** Revit's own of the eight BIM4LCA models, two buildings in four versions each (CC BY-SA 4.0). ROOFREFS
**Reader:** `src/ifc/mesh_wall_tops.rs`
**Status:** ROOFSTATUS

## 1. What was wrong

A wall whose top is attached to a roof ends on that roof's underside. rvt-rs cuts it there where it draws the roof from its slopes, on Revit 2025 to 2027. A roof that's drawn from its saved mesh gets that mesh after the walls are made, so a wall under it kept its full height. On the BIM4LCA housing that's twelve walls of four layers, up to 27 ft too high, in all four versions.

Their own saved mesh has the right top. It isn't Revit's body all the same: the export ends each layer at its own place at a corner, where the mesh ends flat. Its volume is 0.74 to 1.29 times that of Revit's body on those twelve.

## 2. What tells such a wall

On the two buildings as built the top of the saved mesh lies more than 0.003 ft below the drawn wall's on those twelve walls and on no other. The other 953 walls with a mesh that closes have the two at one height, and 898 of them are Revit's already.

On eight of the twelve the mesh is a prism of the wall's plan between its base and one plane, sloping 1 in 7. In Revit's body of wall 1567744 the four layers all end on that plane: the outside of one is at the height where the next begins.

## 3. The rule

A wall that rvt-rs makes of its layers, with no opening in it, is cut along a plane where its saved mesh

- is one closed piece,
- starts at the drawn wall's base and ends at least 0.01 ft below its top,
- has every corner at that base or on the plane of its largest face that looks up.

The wall keeps its plan, layer by layer. A mesh with any other step, hole or slope says more than that, and the wall keeps its body: that's the other four, which also step at their base or under two slopes.

## 4. Measured

ROOFTABLE

## Reproduce

```bash
cargo run --release -p rvt-probes --example probe_export_ifc -- model.rvt rvt-rs.ifc
python3 tools/re/mesh_bodies_vs_ifc.py rvt-rs.ifc revit.ifc
```
