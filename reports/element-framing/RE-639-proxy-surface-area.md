# RE-639: a proxy's NetSurfaceArea is its mesh's

**Date:** 2026-12-27
**Issues:** #1016 (W7). Follows RE-387 and RE-603
**Status:** Positive. `NetSurfaceArea` is written on every building element proxy that has its `NetVolume` from its mesh, and equals Revit's on all 79 compared
**Artefacts:** the BIM4LCA office as built and at permit and the housing on terrain at permit (Revit 2024), and six R2025 room models (Revit 2025), each with Revit's IFC4 export
**Tools:** `tools/re/qtos_vs_ifc.py`

## 1. The two come together

rvt-rs writes a proxy's `NetVolume` where its saved mesh is made of closed solids of flat faces (RE-387, RE-603). Revit's exports give a proxy a second quantity, `NetSurfaceArea`. In every export here that holds base quantities, each proxy with one has the other: 79 of 79.

## 2. The value

The mesh whose volume is Revit's has Revit's surface too: the sum of the areas of its triangles. The faces are flat, so nothing is lost to tessellation.

| model | proxies | equal | different |
|---|---:|---:|---:|
| office as built | 12 | 12 | 0 |
| office at permit | 12 | 12 | 0 |
| housing on terrain at permit | 1 | 1 | 0 |
| R2025 12 to 17 | 54 | 54 | 0 |

They are boxes, placed families and wall sweeps folded from thin sheet, some of two solids. A sweep 1 mm thick has 200.8 m² of surface around 0.2 m³.

Before the change none of them had a `NetSurfaceArea`. No other value of the census moves.

## 3. What gets none

- A proxy with a curved face, or whose mesh doesn't close. It has no `NetVolume` either.
- Every other class. A curtain mullion's `NetSurfaceArea` isn't its whole mesh's, as Revit leaves out end faces that meet another mullion (RE-438).
