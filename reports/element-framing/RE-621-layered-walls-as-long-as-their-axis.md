# RE-621: a layered wall is as long as its `Axis`

**Date:** 2026-12-24
**Issues:** #1046 and #1584 (a wall's `Length`); finishes what RE-601 left open
**Files:** `corpus/original-walls-2019`, two Revit 2019 projects by @WallanceLee (Apache-2.0), with Revit 2019's own exports; the BIM4LCA office and housing (Revit 2024, CC BY-SA 4.0). Local only: the office, Autodesk's `rac_basic` 2024 and BIM-Speed's Vitoria `ALD26 Before`, exported by Revit 24.3.60 in Autodesk's cloud as a Design Transfer View
**Code:** `measure_along_axes` (`src/ifc/saved_meshes.rs`), `Course::plan` and `straight_lengths` (`src/ifc/wall_axes.rs`)
**Status:** positive

## 1. What was left open

Revit's export gives a wall one of two lengths: that of its whole location line, or that of the line cut back at its joins, which is also the wall's `Axis`. RE-601 found what decides. A wall of one layer has the second wherever it has a `Height`. On a wall of several layers it's the kind of export:

- A **Reference View** writes such a wall layer by layer, and its `Length` is the whole line's.
- A **Design Transfer View** and a **Coordination View** write it as one solid, with the length of its `Axis`.

So rvt-rs gave a layered wall a `Length` only where the two are the same, and never a `GrossFootprintArea`.

## 2. Which one it gets

The length of its `Axis`. Three things speak for that:

- **IFC4 defines it so.** `Length` is the "total nominal length of the wall along the wall center line (even if different to the wall path)".
- **It's how long the wall is.** The whole line goes on into the walls that it joins. On the BIM4LCA office the two differ on 234 layered walls, by 12.5 cm in the median and by 64 cm at most.
- **A Reference View contradicts itself.** It gives a wall of one layer the one length and a wall of two the other. Since 27.3.0.12 it also has the footprint of a layered wall, which Autodesk's release notes list as "missing" until then, and works that out from the cut-back line (revit-ifc, `ExportWallBaseQuantities` in `WallExporter`, CLEANROOM.md source 5). The `Length` beside it is still the whole line's, so the two don't fit each other.

rvt-rs leaves a value out where Revit's exporters disagree on it. This is an exception to that, decided on 2026-12-24.

## 3. The rule

- **`Length`** is how long the wall's `Axis` is (RE-606), where the wall has a `Height` and side areas. Both ends have to be corners of the body that rvt-rs draws, since those of the saved shape are in single precision: that made a wall of 29 cm 4 µm shorter than Revit has it.
- **`GrossFootprintArea`** is that length times the thickness of the wall's type, less what a mitre takes off. A mitred end leaves one long side of the wall behind the other, and the triangle between them isn't part of the plan.
- A wall without side areas, as one with a notch, has both only where its ends are square and its top or its base is that whole plan.
- A wall with a sloped top and a mitred end has neither (RE-569).
- A layered wall has no other `Length` than its `Axis`'s any more.

## 4. Measured

Against exports that write layered walls as one solid, the walls of several layers:

AGAINSTDT

The first two are in the repository, so anyone can check them.

Against Reference Views:

AGAINSTRV

`tools/re/qtos_vs_ifc.py` counts a layered wall's `Length` apart only where Revit's isn't that of the wall's own `Axis` in the same file, and rvt-rs's is. It counts a footprint apart where the view has none and rvt-rs's is no more than that `Axis` times the thickness. Anything else is a difference.

## 5. What's left

- Layered walls that have no `Height` here have neither value: LEFTHEIGHT. Their body isn't confirmed by their saved shape, or a roof or a floor cuts them.
- Vitoria's wall 683336 (local only) has a `Height` here and none in Revit's export, and its `Axis` is 9 cm longer here. One of its ends has a step and the other a mitre. It gets neither value.

## Reproduce

```bash
rvt-ifc corpus/original-walls-2019/walls-2019-function.rvt -o rvt-rs.ifc
python3 tools/re/qtos_vs_ifc.py rvt-rs.ifc corpus/original-walls-2019/walls-2019-function.ifc
```
