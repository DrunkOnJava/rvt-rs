# RE-606: where a wall's `Axis` ends

**Date:** 2026-12-24
**Issue:** #2367, by @MadsHolten. Follows RE-252 and RE-601 (a wall's two lengths), and RE-520 and RE-588 (the shape that Revit saves for a wall)
**Files:** the BIM4LCA office and housing, as built, in concrete and in timber (Revit 2024, CC BY-SA 4.0) and Core Interior (Revit 2024, MIT), with Revit's own exports. Local only: Autodesk's `rac_basic`, `rac_advanced` and Snowdon Towers, and an export that Revit 2024 made of BIM-Speed's Vitoria `ALD26 Before` (Revit 2018, CC BY 4.0)
**Reader:** `src/ifc/wall_axes.rs`
**Status:** positive, written by default

## 1. What it is

Revit's exports give a wall a second representation beside its `Body`: the `Axis`, the line that the wall is drawn along. Programs that lay walls out again read it, for joins, outlines or the walls of a room. @MadsHolten wrote it along the longer side of a wall's box, which is right on all 360 walls of Core Interior.

A box isn't enough everywhere. In Revit's Reference View a wall of several layers is written layer by layer, and at a corner each layer ends at its own place. Some go on past the line, by up to 1.38 ft on the housing.

## 2. Where it ends

It lies on the wall's location line. At a corner it's cut back or goes on. RE-252 worked out how far from the walls joined there, in two ways that had to agree.

The file says it more simply. Revit saves a shape for each wall, for its 3D views. That shape has no layers, and it ends flat at a corner. Measured along the line, that's exactly where the `Axis` ends, and its lowest point is the height that the `Axis` lies at. It's the same on a curved wall, whose arc turns as far as the corners of its shape.

There are two kinds of shape that don't say it, and their walls have no `Axis` here:

- **One that ends in a point between its two sides,** at a corner with a wall that stands at an angle. Vitoria has one such corner, on four storeys, and Revit's line stops 0.09 ft short of the point.
- **One with more gap than wall along the line.** That's one wall of the timber office, 2002928, of which two stubs are left. Revit's export has one of them alone, and its line goes along that one.

## 3. Measured

`tools/re/wall_axes_vs_ifc.py` pairs the walls by GlobalId and compares the two ends in Revit's own coordinates, and the middle of an arc. The same is within 1e-4 ft:

AXTABLE

AXMEASURE

## 4. What still has none

AXREST

## Reproduce

```bash
cargo run --profile ci -p rvt-probes --example probe_export_ifc -- model.rvt model.ifc
python3 tools/re/wall_axes_vs_ifc.py model.ifc revit.ifc
cargo test --test integration wall_axis
```
