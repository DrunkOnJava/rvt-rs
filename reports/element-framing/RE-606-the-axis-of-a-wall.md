# RE-606: where a wall's `Axis` ends

**Date:** 2026-12-24
**Issue:** #2367, by @MadsHolten. Follows RE-252 and RE-601 (a wall's two lengths), and RE-520 and RE-588 (the shape that Revit saves for a wall)
**Files:** the BIM4LCA office and housing, as built, in concrete and in timber (Revit 2024, CC BY-SA 4.0) and Core Interior (Revit 2024, MIT), with Revit's own exports. Local only: four of Autodesk's samples and Snowdon Towers, with exports of them, and an export that Revit 2024 made of BIM-Speed's Vitoria `ALD26 Before` (Revit 2018, CC BY 4.0)
**Reader:** `src/ifc/wall_axes.rs`
**Status:** positive, written by default

## 1. What it is

Revit's exports give a wall a second representation beside its `Body`: the `Axis`, the line that the wall is drawn along. Programs that lay walls out again read it, for joins, outlines or the walls of a room. @MadsHolten wrote it along the longer side of a wall's box, which is right on all 360 walls of Core Interior.

A box isn't enough everywhere. In Revit's Reference View a wall of several layers is written layer by layer, and at a corner each layer ends at its own place. Some go on past the line, by up to 1.38 ft on the housing.

## 2. Where it ends

It lies on the wall's location line. At a corner it's cut back or goes on. RE-252 worked out how far from the walls joined there, in two ways that had to agree.

The file says it more simply. Revit saves a shape for each wall, for its 3D views. That shape has no layers, and it ends flat at a corner. Measured along the line, that's exactly where the `Axis` ends, and its lowest point is the height that the `Axis` lies at. It's the same on a curved wall, whose arc turns as far as the corners of its shape.

One kind of shape doesn't say it: one that ends in a point between its two sides, at a corner with a wall that stands at an angle. Vitoria has such a corner on four storeys, and Revit's line stops 0.09 ft short of the point. A wall like that has no `Axis` here.

## 3. Measured

`tools/re/wall_axes_vs_ifc.py` pairs the walls by GlobalId and compares the two ends in Revit's own coordinates, and the middle of an arc. The same is within 1e-4 ft:

| file | walls with an `Axis` in Revit's export | the same here | another | none |
|---|---:|---:|---:|---:|
| BIM4LCA housing, concrete | 369 | 368 | 0 | 1 |
| BIM4LCA housing, timber | 367 | 363 | 0 | 4 |
| BIM4LCA office, concrete | 607 | 603 | 0 | 4 |
| BIM4LCA office, timber | 611 | 609 | 1 | 1 |
| Core Interior | 360 | 360 | 0 | 0 |
| Autodesk's `rac_basic` of 2024 | 47 | 47 | 0 | 0 |
| Autodesk's `rac_advanced` of 2026 | 146 | 146 | 0 | 0 |
| Autodesk's `rme_basic` of 2024 | 133 | 133 | 0 | 0 |
| Autodesk's `rst_basic` of 2024 | 9 | 9 | 0 | 0 |
| Snowdon Towers | 1,061 | 1,040 | 0 | 21 |
| Vitoria, Revit 2018 | 247 | 242 | 0 | 5 |

The four BIM4LCA files are two buildings. Of Snowdon's walls 21 are curved.

AXMEASURE

## 4. What still has none

- **No saved shape:** 31 of the 36 walls without one here. rvt-rs finds none in the file for them.
- **A shape that ends in a point:** the other five, four of them on Vitoria.

The one that differs is wall 2002928 of the timber office. Another wall crosses it, and Revit's export has only the short end of it, 0.42 ft long, with an `Axis` along that. rvt-rs draws both parts, and its `Axis` goes along both.

## Reproduce

```bash
cargo run --profile ci -p rvt-probes --example probe_export_ifc -- model.rvt model.ifc
python3 tools/re/wall_axes_vs_ifc.py model.ifc revit.ifc
cargo test --test integration wall_axis
```
