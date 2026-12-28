# RE-656: a stair's stringer has a beam's quantities

**Date:** 2026-12-28
**Issues:** #1016 (W7). Follows RE-423 and RE-646
**Status:** Positive. The six stringers of three models have all six of Revit's `Qto_MemberBaseQuantities`, 30 values more than before, none different
**Artefacts:** the Revit 2025 models 13, 14 and 15 with their own exports; `rst_basic` 2025 with an export of Revit 25.4, made with base quantities off; the pinned Autodesk projects
**Tools:** `tools/re/qtos_vs_ifc.py`

## 1. What was missing

Revit's export gives a stringer `CrossSectionArea`, `OuterSurfaceArea`, `GrossSurfaceArea`, `NetSurfaceArea`, `GrossVolume` and `NetVolume`. rvt-rs wrote the volume of its mesh as `NetVolume` and nothing else, as only members of the Structural Framing class went by RE-423's rule for a beam.

## 2. The rule

A stringer is a plate, which Revit extrudes over its thickness. That is RE-423's prism, and its mesh gives the same six values. One that is no such prism has RE-646's two, `NetVolume` and `NetSurfaceArea`.

| model | stringers | values equal, before | after | different |
|---|---:|---:|---:|---:|
| 13, risers | 2 | 2 | 12 | 0 |
| 14, no end riser | 2 | 2 | 12 | 0 |
| 15, no risers | 2 | 2 | 12 | 0 |

The BIM4LCA files have no stringer, and nothing in them moves.

`rst_basic` has two. Its export has no quantities, but it extrudes both along the same 50 mm that the section here is taken across.

Of the pinned samples of 2015, 2019, 2023, 2025 and 2027, `rst_basic` gains the values on those two from 2019, and `rac_advanced` on 72 members from 2023: all of them on 54, and the volume and surface on the 18 that are no such prism. The earlier saves of the two gain nothing.

## 3. Open

- No export with quantities of a stringer that isn't such a prism was compared.
- A stringer gets no common set by this.
