# RE-621: a layered wall is as long as its `Axis`

**Date:** 2026-12-25
**Issues:** #1046 and #1584 (a wall's `Length`); finishes what RE-601 left open
**Files:** `corpus/original-walls-2019`, two Revit 2019 projects by @WallanceLee (Apache-2.0), with Revit 2019's own exports; the BIM4LCA office and housing (Revit 2024, CC BY-SA 4.0). Local only: the office, Autodesk's `rac_basic` 2024 and BIM-Speed's Vitoria `ALD26 Before`, exported by Revit 24.3.60 in Autodesk's cloud as a Design Transfer View, and the first two again with Revit's own property sets
**Code:** `measure_along_axes` (`src/ifc/saved_meshes.rs`), `Course::plan` and `line_lengths` (`src/ifc/wall_axes.rs`), `revit_property_sets`
**Status:** positive

## 1. What was left open

Revit's export gives a wall one of two lengths: that of its whole location line, or that of the line cut back at its joins, which is also the wall's `Axis`. RE-601 found what decides. A wall of one layer has the second wherever it has a `Height`, and the first where it has none (§4). On a wall of several layers it's the kind of export:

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

- **`Length`** is how long the wall's `Axis` is (RE-606), where the wall has a `Height` and side areas.
- **`GrossFootprintArea`** is that length times the thickness of the wall's type, less what a mitre takes off. A mitred end leaves one long side of the wall behind the other, and the triangle between them isn't part of the plan.
- A wall without side areas has both only where its ends are square and its top or its base is that whole plan.
- A wall of one layer that's drawn as its saved shape has no `Height` where that shape has a notch: a level face between its foot and its top, at neither the head nor the sill of an opening. So it has neither of the two either (§4).
- A wall with a sloped top and a mitred end has neither (RE-569).
- A layered wall has no other `Length` than its `Axis`'s any more.

The corners of the shape that Revit saves for a wall are in single precision, and the planes of its faces in double. So each corner of the plan is worked out as the point where the plane of a side meets the one that ends it. From the saved corners alone, a wall of 29 cm on the office came out 4 µm shorter than in Revit's export, and 12 mitred walls of Vitoria had up to 3 mm² too much.

**Revit's own length** is the whole line's, and people who have the model open in Revit know that one. With `--revit-property-sets` it's in the wall's `Dimensions` set, as `Length`, where Revit's export has it too. A curtain wall's is there as well.

## 4. Measured

Against exports that write layered walls as one solid, the walls of several layers:

| Model | Export | `Length`: Revit's / wrong / none, before → now | `GrossFootprintArea`, the same |
| --- | --- | --- | --- |
| `walls-2019-function` | Revit 2019, Coordination View | 0 / 0 / 3 → 3 / 0 / 0 | 0 / 0 / 3 → 3 / 0 / 0 |
| `walls-2019-parameters` | Revit 2019, Coordination View | 0 / 0 / 3 → 3 / 0 / 0 | 0 / 0 / 3 → 3 / 0 / 0 |
| BIM4LCA office (export local only) | Design Transfer View | 6 / 1 / 297 → 225 / 0 / 79 | 0 / 0 / 261 → 223 / 0 / 38 |
| `rac_basic` 2024 (local only) | Design Transfer View | 1 / 0 / 29 → 18 / 0 / 12 | 0 / 0 / 26 → 18 / 0 / 8 |
| Vitoria (local only) | Design Transfer View | 1 / 0 / 238 → 143 / 0 / 96 | 0 / 0 / 215 → 143 / 0 / 72 |

The first two are in the repository, so anyone can check them.

Against Reference Views:

| Model | Layered walls with a `Length` in Revit's export | Line and `Axis` alike there | rvt-rs has the `Axis`'s, unlike the line's | the one length, both alike | none |
| --- | ---: | ---: | ---: | ---: | ---: |
| BIM4LCA office | 304 | 36 | 202 | 23 | 79 |
| BIM4LCA timber office | 515 | 110 | 310 | 89 | 116 |
| BIM4LCA housing | 153 | 32 | 76 | 18 | 59 |
| `rac_basic` 2024 (local only) | 30 | 5 | 16 | 2 | 12 |
| Vitoria (local only) | 239 | 42 | 125 | 18 | 96 |

No layered wall has any other length. Their 223, 399, 91, 18 and 143 footprints aren't in such a view at all.

Revit's own length, in `Dimensions`, is Revit's on all 607 walls of the office and all 47 of `rac_basic`, and on 227 of their 229 curtain walls. The other two have none.

**A notch.** On five exports, two of the office and one each of the timber office, the timber house and `rac_basic`, every wall of one layer to which Revit gives no `Height` has the whole line's `Length`. Revit writes those as faces and not as an extrusion. rvt-rs had given a `Height` to six walls that it draws as their saved shape. Two are 1972381 and 1695499 of the house. The one is an upright prism, the other one with a door cut out of it, and Revit gives both a `Height`. The other four have a notch, and Revit gives none of them one: 1427007 and 1427008 of the timber house, 1391852 of the concrete one and 493879 of `rac_basic` (local only). Now rvt-rs doesn't either.

A notch doesn't settle it alone. On the exports of the BIM4LCA house and office in their four versions, `rac_basic` and two of puzzbobb's models, 33 notched walls of one layer have no `Height` and 19 have one, each counted once per building. Two of the office's have one in one version and none in another. Some walls without a notch have none, too. What Revit goes by isn't known. The rule costs a right `Height` on puzzbobb's Revit 2025 models `02_1Slope_Rafter2PlumbCut` and `02_1Slope_Rafter2SquareCut`: the top of wall 2892 follows a roof and has a step, and Revit gives it its whole 5.949 m. Slopes don't tell it apart from the others, since 8 notched walls of the office have some and no `Height`. On the other 18 rvt-rs had none before.

`tools/re/qtos_vs_ifc.py` counts a layered wall's `Length` apart only where Revit's isn't that of the wall's own `Axis` in the same file, and rvt-rs's is. It counts a footprint apart where the view has none and rvt-rs's is no more than that `Axis` times the thickness. Anything else is a difference.

## 5. On buildings nobody looks into

[Measure 51740316593](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51740316593) has this change with RE-608, RE-609 and RE-620, against `main` at `caf4e5292`. Of the held-out models only totals leave the runner. On those with base quantities:

| | quantities that are Revit's | different | walls with Revit's `Length` | with its `GrossFootprintArea` |
|---|---|---|---|---|
| Warmond, Revit 2021 | 771 → 1,033 | 5 → 0 | 32 → 155 of 160 | 20 → 153 of 181 |
| Single dwelling house, Revit 2026 | 334 → 366 | 0 | 9 → 25 of 38 | 8 → 24 of 36 |
| two-storey house, Revit 2024 | 189 → 194 | 1 → 0 | 0 → 4 of 4 | not in its export |
| one-storey office, Revit 2024 | 159 → 166 | 3 → 0 | 0 → 4 of 4 | not in its export |

None has a wrong `Length` or footprint, before or now. The house and the office are Reference View exports, so their layered walls are counted apart: there rvt-rs has the `Axis`'s length on all of them.

## 6. What's left

- Layered walls that have no `Height` here have neither value: 81 of the office's 304, 116 of the timber office's 515, 53 of the housing's 153, 11 of `rac_basic`'s 30 and 90 of Vitoria's 239. Their body isn't confirmed by their saved shape, or a roof or a floor cuts them.
- Vitoria's wall 683336 (the IFC4 export is local only) has a `Height` here and none in Revit's export, and its `Axis` is 9 cm longer here. One of its ends has a step and the other a mitre. It gets neither value.

## Reproduce

```bash
rvt-ifc corpus/original-walls-2019/walls-2019-function.rvt -o rvt-rs.ifc
python3 tools/re/qtos_vs_ifc.py rvt-rs.ifc corpus/original-walls-2019/walls-2019-function.ifc
```
