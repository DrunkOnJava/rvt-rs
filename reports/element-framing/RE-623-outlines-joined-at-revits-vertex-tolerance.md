# RE-623: two ends of a saved outline are one point where they are to Revit

**Date:** 2026-12-25
**Issues:** #1191 (bodies from saved meshes), #2085 (trims that don't join)
**Follows:** RE-410 (room solids close at 0.000523 ft), RE-497 and RE-498 (joins up to 0.003 mm), RE-579 (corners up to 0.03 mm)
**Files:** 37 of Autodesk's sample projects from 2015 to 2027; the BIM4LCA housing and office; Revit's own exports of them
**Probe:** `probes/examples/probe_2085_trim_breaks.rs` (`widths` lines for §2, `piece` lines for §5)
**Status:** Positive. Measure run `52250656669` (split RE-623 against Guard 1 v2 `eb25e05c7`): `same-project gates` PASS, 129/129 exports valid, 0 body regressions; two BIM4LCA `IfcSpace` `Qto_SpaceBaseQuantities.NetVolume` values fail closed to missing (`different = 0`, bodies unchanged)

## 1. The question

A face of a saved solid lists its edges one after the other. Where the end of one isn't the start of the next, rvt-rs took the outline as open and refused the whole solid. The element kept its record's box. That's why most of the boxes on the held-out buildings are boxes: 308 bodies there are refused for such an outline.

How far apart can two ends be and still be one point?

## 2. Revit's own answer

Revit has a tolerance for that, `Application.VertexTolerance`. Its API documentation says: "Two points within this distance are considered coincident." Asked in Autodesk's cloud, Revit 2026 gives:

| | feet | mm |
|---|---:|---:|
| `VertexTolerance` | 0.0005233832795 | 0.160 |
| `ShortCurveTolerance` | 0.0025602645572916664 | 0.780 |
| `AngleTolerance` | 0.0017453292519943279 rad | 0.1° |

RE-410 had found the same number from the other side: 0.000523 ft is where 3,748 of 3,759 room solids of Snowdon Towers close.

The gaps that files hold end there, too. These are all outlines of all saved faces whose edges leave a gap wider than the 0.003 mm that joined before, whether or not the face was drawn. Each save of one project has the same:

| project | saves | outlines with a gap | the widest | over the tolerance |
|---|---|---:|---:|---:|
| `rac_advanced` | 2019, 2023 to 2027 | 1,208 | 0.013 mm | 0 |
| `rac_basic` | 2015, 2018, 2022 to 2024 | 35 | 0.157 mm | 0 |
| `rme_basic`, `rme_advanced` | 2023 to 2027 | 2 | 0.059 mm | 0 |
| `rst_basic`, `rst_advanced` | 2015 to 2027 | 0 | | |
| BIM4LCA housing, concrete, as built | 2024 | 310 | 0.141 mm | 0 |
| BIM4LCA office, concrete, as built | 2024 | 123 | 0.158 mm | 17 |

So 1,661 of 1,678 are within the tolerance, up to 99 % of it. The 17 others, all on the office, begin at 0.225 mm. Nothing lies between.

## 3. The rule

Only an outline that doesn't join as before, exactly or by the narrower rules, is tried at `VertexTolerance`.

- Two ends that are nearer to each other than that, in space, are one vertex. **Both stay**, since the faces across the two edges end at them, and the outline runs straight from one to the other.
- Where an edge runs on past the vertex, the outline would run back over itself. Then the points that do so go, as long as they're at that vertex.
- On a curved face, the points halfway have to be at the vertex, too. Across a seam they aren't.
- An outline with an edge shorter than the tolerance is refused, since such an edge could join at either end.
- A side of a face that is shorter than the tolerance needs no edge: Revit saves none that short.

A strip of a trimmed face that is narrower than a knot's tolerance, and that a border touches only by rounding, is left out, too. That was behind a switch before (`RVT_2085_NARROW_TRIM_STRIP`), which is gone.

## 4. Held to Revit's exports

How far the farthest point of either surface is from the other's, before and now:

| model | elements | before, mm | now, mm |
|---|---|---:|---:|
| BIM4LCA housing, concrete, as built | 7 doors `UO-5` | 698 | 0.6 to 0.7 |
| `rac_basic` 2024 | sink 211850 | 177 | 1.2 |
| | faucet 213811 | 259 | 2.6 |
| | oven 686184 | 140 | 3.2 |
| | 2 lounge chairs, 735739 and 736435 | 448 | 2.4 |
| `rme_basic` 2024 | 2 urinals, 543319 and 593903 | 265 | 1.1 |
| | slab 576122 | 29,027 | 0.3 |

The chairs, the urinals, the faucet and the sink need RE-624 as well. What's left between the two is that Revit cuts a curve into other chords for its export than rvt-rs does.

Across the 129 models in Measure run `52250656669` (against Guard 1 v2, run `52246080961`, where 128 of 129 exports were byte-identical and Snowdon architectural moved `placement composition` `4432 -> 4446`), 62 exports are byte-identical and 67 differ, with 0 body regressions and 129/129 valid:

- BIM4LCA housing (`concrete` and `timber`, as built and permit): `IfcDoor` matching Revit rises from `60/74` to `67/74` (`329.52% -> 0.14%` volume error) and `62/76` to `69/76` (`305.89% -> 0.13%`). `wall_axes` reach 100% (`368 -> 369`, `363 -> 367`, `351 -> 355`).
- BIM4LCA housing terrain (`concrete` and `timber`): `IfcWasteTerminal` volume error drops from `186.36%` to `0.18%`, and `IfcGeographicElement` `none` drops from `12 -> 8` and `13 -> 8`.
- BIM4LCA office as built: `IfcWall` matching Revit rises `535 -> 536` (`0.34% -> 0.18%`), `Qto_WallBaseQuantities.NetVolume` rises `556 -> 557`, and `wall_axes` reach `607/607` (`603 -> 607`).
- BIM4LCA office terrain timber: `IfcGeographicElement` `none` drops `4 -> 2`, and `space_profiles` within 0.1% rises `7 -> 8`.
- `re1-architecture`: `IfcFurnishingElement` volume error drops `26.79% -> 0.01%` (`close` `1 -> 3`, `wrong` `2 -> 0`).
- Held-out models (counts only): one model moves `IfcWindow` `close` from `0` to `263` of `263` (`wrong` `263 -> 0`, `3602.85% -> 0.53%`), `IfcDoor` `close` from `0` to `10` (`wrong` `10 -> 0`, `right + close` `116/126 -> 126/126`, `488.06% -> 0.06%`), total `close` from `36` to `320` (`5.12% -> 1.01%`), and `wall_axes` from `385` to `389`; four other held-out models improve doors, furniture, walls and `wall_axes` with no regressions.
- Local Snowdon Towers check (6,101 products, probe `52246077064`): 11 better, 0 worse, 0 regressions.
- Two `IfcSpace` `Qto_SpaceBaseQuantities.NetVolume` values drop by 1 each (`nordic-housing-concrete-as-built` `83 -> 82`, `nordic-office-as-built` `214 -> 213`), both `different = 0` (`missing +1`) with `space_profiles_vs_ifc.txt` unchanged (fail-closed past `WELD_FEET = 1e-6`).

## 5. What stays refused

- Gaps wider than the tolerance. The BIM4LCA office has 22 of them, on flat faces of seven shapes, 0.23 to 0.47 mm wide. They're shorter than `ShortCurveTolerance`, so an edge between the two ends would be too short for Revit to save. Nothing in the file shows that it's straight.
- Faces with a spline surface (`HermiteSurf`), which exports don't read yet (RE-460).

## Reproduce

```bash
cargo run --profile ci -p rvt-probes --example probe_2085_trim_breaks -- racbasicsampleproject.rvt
```
