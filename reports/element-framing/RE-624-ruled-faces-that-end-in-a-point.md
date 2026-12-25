# RE-624: a ruled face that ends in a point is drawn, whatever its other end is and whatever it's part of

**Date:** 2026-12-25
**Issue:** #1191 (bodies from saved meshes)
**Follows:** RE-443, which read these faces between a point and an arc, on duct fittings
**Files:** Autodesk's `rac_basic` and `rme_basic` samples of 2024 with Revit's own exports (local only)
**Status:** STATUSLINE

## 1. The faces

A `RuledSurf` is drawn between two curves. Where one of its two pointers is zero, the file holds a point instead (`m_Point1` or `m_Point2`), and the face runs out to it like a cone's tip.

RE-443 took such a face only where the other curve is an arc, the face is the whole of its rectangle, and the element is a duct fitting. All 105 fittings that it was measured on had that. Two urinals beside them were 0.72 mm off at another spot, over the 0.3 mm that was asked then, and kept their boxes.

## 2. The rule

- The other end can be any curve that rvt-rs reads. Two points are still refused.
- The face can be cut to any outline.
- The element can be anything.

Where a plane cuts through a curved face, the edge between the two is found by moving along the face until it's in the plane. Near the tip that has to stay on the face:

- At the face's border the slope is taken from the inner side.
- A step that would leave the face goes as far as its border.
- Where the face ends before the plane does, by less than Revit's `VertexTolerance` (RE-623), the edge is at the border.

## 3. Held to Revit's exports

In RE-623 §4: the lounge chairs, the sink, the faucet and the two urinals.

MEASURETEXT

## Reproduce

```bash
cargo run --profile ci -p rvt-probes --example probe_collapsed_ruled -- rmebasicsampleproject.rvt
```
