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

`tools/re/wall_axes_vs_ifc.py` pairs the walls by GlobalId and compares the two ends in Revit's own coordinates, and the middle of an arc. The same is within 1e-4 ft.

**Projects that the rule wasn't made on** (counts only), each once:

| project | exported by Revit | walls with an `Axis` in Revit's export | the same here | within 0.001 ft | another | none |
|---|---|---:|---:|---:|---:|---:|
| CIADD's house | 2026 | 59 | 59 | 0 | 0 | 0 |
| a house, saved by five releases | 2022, 2024 to 2027 | 10 | 10 | 0 | 0 | 0 |
| an office, saved by five releases | 2022, 2024 to 2027 | 9 | 9 | 0 | 0 | 0 |
| `modelo_bim`, saved by Revit 2023 | 2026 | 4 | 4 | 0 | 0 | 0 |
| `teste_export_2025` | 2025 | 3 | 3 | 0 | 0 | 0 |
| BIM-Speed's Frigento | 2020 | 71 | 54 | 5 | 1 | 11 |

Every wall that isn't the same is on Frigento. The other five projects have 85 of 85.

Four more are counted apart. Three have an IFC2X3 export, and Warmond's went through another program after Revit wrote it:

| project | exported by Revit | walls with an `Axis` in Revit's export | the same here | within 0.001 ft | another | none |
|---|---|---:|---:|---:|---:|---:|
| BIM-Speed's Warmond | 2021 | 185 | 185 | 0 | 0 | 0 |
| BIM-Speed's Vitoria, the project | 2018 | 359 | 353 | 0 | 0 | 6 |
| BIMwhale's advanced project | 2021 | 390 | 384 | 1 | 0 | 5 |
| BIM-Speed's Gdynia | 2021 | 104 | 83 | 1 | 19 | 1 |

On 17 of Gdynia's walls Revit's `Axis` lies lower than here. It's at the foot of the wall's body in that export, as the rule has it, but 19 of the project's walls start lower there than rvt-rs draws them. The other two are shorter in Revit's.

**Files that it was worked out on:**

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
| Snowdon Towers | 1,061 | 1,041 | 0 | 20 |
| Vitoria, before the works, Revit 2018 | 247 | 242 | 0 | 5 |

The four BIM4LCA files are two buildings. Of Snowdon's walls 21 are curved.

Both buildings at building permit are like that, too: 1,870 of 1,875 walls the same, one another and four without. In their four terrain files it's 30 of 32, and the other two are within 0.001 ft. All 138 walls of the 24 Revit 2025 models are the same.

Two more comparisons are with IFC2X3 exports, and all of their walls are the same: the 7 of RE1's architecture, and the 146 of `rac_advanced` as saved by each release from 2015 to 2020, against Revit 2021's export of it.

The counts are from Measure [51583836819](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51583836819), and for Snowdon and Autodesk's samples of 2024 and 2026 from local exports. The full Measure ([51570274735](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51570274735)) has nothing else that moves: 121 of 127 exports gain the `Axis` of their walls, and every other scorer says the same as before.

## 4. What still has none

Of the files that the rule was worked out on:

- **No saved shape:** 31 of the 35 walls without one here. rvt-rs finds none in the file for them.
- **A shape that ends in a point:** the other four, all on Vitoria.

The one that differs is wall 2002928 of the timber office. Another wall crosses it, and Revit's export has only the short end of it, 0.42 ft long, with an `Axis` along that. rvt-rs draws both parts, and its `Axis` goes along both.

## Reproduce

```bash
cargo run --profile ci -p rvt-probes --example probe_export_ifc -- model.rvt model.ifc
python3 tools/re/wall_axes_vs_ifc.py model.ifc revit.ifc
cargo test --test integration wall_axis
```
