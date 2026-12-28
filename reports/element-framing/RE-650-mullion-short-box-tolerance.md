# RE-650: near-singular curtain-mullion boxes keep their saved-mesh `NetSurfaceArea`

**Date:** 2026-12-28
**Issues:** #1798, #1158
**Status:** Partial. On four BIM4LCA office exports the lower mullion-box determinant floor adds Revit's `Qto_MemberBaseQuantities.NetSurfaceArea` for 25 concrete and 28 timber mullions per model, with none wrong. Missing values remain 82 concrete and 89 timber per model.
**Artefacts:** Revit's own IFC exports of the BIM4LCA concrete and timber offices, each at building permit and as built, with the matching `.rvt` files. All are local only; the four Office models are one office in two materials at two stages.

## 1. What was wrong

Revit writes a `NetSurfaceArea` on every `IfcMember` of these offices with `PredefinedType=MULLION`. Our IFC export omitted it for 107 concrete mullions and 117 timber mullions at each stage, though every value we did write equalled Revit's.

For a mullion with its own axes, RE-106 reconstructs a box from its record's axis-aligned box using `sum_i |axis_i[row]| * e_i = half[row]`. Nearly linearly dependent axes make the determinant small and the solve ill-conditioned. The shared floor `ORIENTED_BOX_MIN_DET = 0.05` rejected it; the mullion then had no box for saved-mesh kept-end inference. That inference feeds `add_mullion_surface_areas`, which is why a missing box can leave `NetSurfaceArea` missing.

## 2. The change

Only `mullion_box` now calls `oriented_box_with_min_det` with `MULLION_ORIENTED_BOX_MIN_DET = 0.001`; the general `oriented_box` keeps 0.05 for body emission, box-based span and volume, and every other caller. The helper keeps the same absolute-axis determinant, Cramer's-rule solve, finite-positive half-extent checks, and rejects a non-finite or non-positive floor. It is an empirical guard, not a general claim that a near-singular box is exact.

| model | Revit mullions with area | ours before | ours after | missing before | missing after | gained | different | changed existing |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| concrete as built | 10,003 | 9,896 | 9,921 | 107 | 82 | 25 | 0 | 0 |
| concrete permit | 10,031 | 9,924 | 9,949 | 107 | 82 | 25 | 0 | 0 |
| timber as built | 7,876 | 7,759 | 7,787 | 117 | 89 | 28 | 0 | 0 |
| timber permit | 7,872 | 7,755 | 7,783 | 117 | 89 | 28 | 0 | 0 |

Measurements use each matching Revit IFC as oracle: `IfcMember` mullions are matched by `Tag` and their `Qto_MemberBaseQuantities.NetSurfaceArea` compared within the repository's quantity tolerance. After the change every previously written value is unchanged, every gained value equals Revit's, and we write none where Revit writes none. Baseline and changed exports were both produced locally from the same four `.rvt` files.

## 3. Why 0.001: determinants and reconstructed-box miss

The lower floor directly admits **10 distinct ElementIds** across the four files: 9 concrete boxes and 8 timber boxes, with 7 shared. The other 16 concrete and 20 timber gained areas per model come from **already-solved neighbour boxes**: at 0.05 the marginal mullions were left out and the kept-end inference also left out their neighbours; once a marginal mullion has a box, those neighbours are admitted too. Thus the 25/28 gained areas per model are 9/8 newly solved boxes plus 16/20 unlocked neighbours. Counting each mullion once by ElementId over the four files gives **28 distinct gained mullions: 10 directly admitted boxes and 18 unlocked neighbours**.

The table lists every box the lower floor directly admits. `determinant` is `|det|` of the absolute axis matrix. `miss` is the maximum over the three model axes of `abs(sum_j |axis_j[row]| * half_j - record_size[row] / 2)` in feet: how far the reconstructed box's axis-aligned extents sit from the record's own box. The permit and as-built measurements are identical for each material, so each pair of columns covers both stages. A dash means that ElementId is not a direct box in that material's export.

| ElementId | concrete determinant | concrete miss (ft) | timber determinant | timber miss (ft) |
|---:|---:|---:|---:|---:|
| 3024562 | 0.048536723 | 8.882e-16 | 0.048536723 | 8.882e-16 |
| 3024563 | 0.019242868 | 6.661e-16 | 0.019242868 | 6.661e-16 |
| 3024609 | 0.014655348 | 1.665e-16 | 0.014655348 | 3.331e-16 |
| 3027069 | — | — | 0.045277977 | 3.997e-15 |
| 3027070 | 0.005552596 | 1.510e-14 | 0.022504495 | 6.883e-15 |
| 3028418 | 0.028343507 | 5.274e-16 | 0.011393287 | 4.996e-16 |
| 3028419 | 0.039442319 | 3.886e-16 | — | — |
| 3028723 | 0.014655348 | 1.665e-16 | 0.014655348 | 5.274e-16 |
| 3028885 | 0.028343507 | 1.943e-16 | 0.011393287 | 1.638e-15 |
| 3028886 | 0.039442319 | 1.110e-16 | — | — |

The smallest determinant among direct boxes is **0.005552596** (3027070, concrete), 5.55 times above the 0.001 floor; the old 0.05 floor was 9.0 times above it. Direct-box determinants range 0.005552596–0.048536723 for concrete and 0.011393287–0.048536723 for timber. The largest miss is **1.510e-14 ft** (4.60e-15 m), concrete; timber's largest is 6.883e-15 ft (2.10e-15 m). These are floating-point roundoff at the scale of the mullion section (about 0.082 ft half-section), not a box being fitted loosely.

### Should the guard be the miss instead?

**No; keep the determinant floor.** On these four exports temporary instrumentation logged every mullion with its own axes and determinant below 0.05. Every such box solved at 0.001; none returned `None`. There is therefore no rejected near-threshold box in this corpus whose miss could separate a good candidate from a bad one. Miss is also the residual of the same linear solve that produced the box, so a solve can satisfy the record box to roundoff while still having badly conditioned or physically implausible half-extents. It measures arithmetic agreement, not how well the system determines the box; the determinant guards the latter. The 0.001 floor remains empirical and the PR's held-out run is the check outside these four files.

## 4. What this does not change

Only `NetSurfaceArea` through the mullion-box-fed saved-mesh path is changed. The box-based `Span`, `NetVolume` and area path and emitted body geometry still use the general 0.05 floor. The remaining 82 concrete and 89 timber missing values per model are separate causes (lone inside ends, no-axis records, released/excluded partner ends, centred crossing ends and offline neighbours); none is addressed or claimed here. The guard is not asserted to be exact for all near-singular mullions.
