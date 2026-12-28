# RE-657: the base quantities of a foundation

**Date:** 2026-12-28
**Issues:** #1016 (W7). Follows RE-512 and RE-609
**Status:** Positive. 26 foundations of one model gain 96 values that equal Revit's, and none differs
**Artefacts:** Snowdon Towers Structural saved by Revit 2025, with an export of Revit 25.4 (not public; counts only here); `rst_basic` 2025 with an export of Revit 25.4, made with base quantities off; the BIM4LCA office and housing with their exports; the pinned Autodesk projects
**Tools:** `tools/re/qtos_vs_ifc.py`

## 1. What was missing

A foundation is drawn from its saved mesh. A pile cap or a foundation slab had that mesh's `NetVolume` and no more, and a wall foundation had no quantity at all.

## 2. The rule

Revit's export extrudes such a solid upwards from its outline. RE-609 measures the same shape from the saved mesh of a floor, so a foundation of the Structural Foundations category is measured that way too. With the outline's area A, its perimeter P and the depth d:

| pile cap, foundation slab | wall foundation | value |
|---|---|---|
| `GrossArea` | `CrossSectionArea` | A |
| `Depth` | | d |
| | `OuterSurfaceArea` | P d |
| | `GrossSurfaceArea` | 2 A + P d |
| `GrossVolume` | `GrossVolume` | A d |
| `NetVolume` | `NetVolume` | the mesh's |

They are written where the shape is level at top and bottom with upright sides, has flat faces only, is in one piece without a hole, and is cut by no other element.

## 3. Results

| Snowdon Towers Structural | elements | values gained | different |
|---|---:|---:|---:|
| pile caps and foundation slabs | 17 | 51 | 0 |
| wall foundations | 9 | 45 | 0 |

The model's equal values go from 1,596 to 1,692. The BIM4LCA files don't change: the office's eight foundation slabs have theirs from their sketch.

On `rst_basic`, whose export has no quantities, the rule takes 15 pile caps and 4 wall foundations. Revit extrudes all 19 upwards, by the depth found here. It takes none of the 17 steel pipe piles, which Revit writes as breps.

On the pinned projects `rac_basic` gains its 12 foundations' values on every save of 2015 to 2027, `rst_basic` its 19 on every save from 2016, and `rst_advanced` 78 on 2015 and 2019. No Revit export with quantities of those was compared. Nothing else in the 60 exports changes.

## 4. Left out

- Round foundations, 64 on Snowdon: their mesh is chords, and Revit's `GrossArea` is itself short of the circle.
- `NetArea`: exporter 25.4 writes it on every slab and 24.0.5 on none, and on the pile caps it is twice the area.
- `Width` and `Length`, which side is which isn't measured. `Width` of a slab is RE-294's disagreement.
- `Perimeter` of a slab (RE-235).
- A foundation with a hole or a step. None was measured.
