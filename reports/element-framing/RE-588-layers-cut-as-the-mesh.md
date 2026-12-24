# RE-588: a layered wall's own ends and its saved mesh's cuts make Revit's body

**Date:** 2026-12-23
**Issues:** #1194 (walls with Revit's body), #408; follows RE-521 (each layer ends at its own place at a corner) and RE-584 to RE-586 (what a wall's saved mesh gives)
**Reference exports:** Revit's own of the eight BIM4LCA models, two buildings in four versions each (CC BY-SA 4.0), of Autodesk's Snowdon Towers Architectural 2024, `rac_advanced` 2026 and `rac_basic` 2024 (local only)
**Reader:** `src/ifc/mesh_wall_layers.rs`
**Status:** Positive on five projects: 133 walls become Revit's, none that was right is lost, and one of 1,078 on Snowdon Towers gets worse for a reason of its own (§4).

## 1. Two halves

Revit's export writes a wall of several layers as an item for each. rvt-rs has two sources for such a wall, and each is right about one half of it:

- **the wall made of its layers** ends each of them where Revit does, at a corner of two or more walls. It doesn't know of every roof, beam or other wall that cuts into it further in;
- **the mesh that Revit saved** has every cut. But it has no layers, and ends flat at a corner.

Where a wall has no corner the mesh alone is Revit's body (RE-586). This is about the others.

## 2. The rule

The wall is read at every depth at which the mesh or the plan of the drawn wall has a corner, and in between nothing changes. At each depth:

- a plane along the wall cuts the mesh. At each height that gives the runs of wall there are,
- the drawn wall says where its layer starts and ends at that depth and height,
- the first run starts there and the last one ends there, whichever of the two is longer. But where the layer goes further past the mesh than 1.5 times the wall's thickness (or 1 ft, if that's more), the mesh is cut there and keeps its end,
- a slope that reaches the end of the mesh, such as a roof's, goes on along its own line.

The runs over all heights make an outline, with holes. It's read at a quarter, a half and three quarters of the way between two depths. Where all three are the same it's extruded, and depths that go on from each other make one solid. Where each corner moves along a straight line, at a mitre or under a roof that slopes across the wall, the solid is a body of faces. Where one doesn't, something else changes on the way, and the wall keeps its body.

A wall keeps the body it has where this takes nothing off it. So it does where an opening written in the wall takes anything more off it, since the mesh has every opening already. And so it does where the mesh has wall that the drawn body hasn't: past a face, past the end of its longest layer, or at a height where a layer has stopped. There the drawn ends are no guide.

The mesh may be narrower than the plan, though: a whole layer can be cut away. That counts as a cut only where the layer is longer than the corners at its two ends can account for.

## 3. What it says of walls that are right already

The rule was first tried outside rvt-rs, on every layered wall of five models whose mesh closes. Of those that had Revit's body already 1,084 can be read this way, and all of them come out the same, within 0.1 % of their volume and 0.002 ft.

## 4. Measured

Different walls, each counted once, that become Revit's by this rule (volume within 0.1 %, box within 2 mm) in at least one version of the building:

| | walls that become Revit's | nearer | further |
|---|---:|---:|---:|
| BIM4LCA housing, 406 walls in four versions | 12 | 11 | 0 |
| BIM4LCA office, 777 walls in four versions | 29 | 6 | 0 |
| Snowdon Towers, 1,078 walls (local only) | 78 | 23 | 1 |
| `rac_advanced` 2026, 146 walls (local only) | 4 | 3 | 0 |
| `rac_basic` 2024, 47 walls (local only) | 10 | 3 | 0 |

Two walls want a word. One of the housing's goes from 30 % too much volume to 0.03 %, while its top is 0.1 ft below Revit's, which has a sliver there. And Snowdon Towers' 837426 goes from 0.2 % off to 4.1 %. It had two errors that cancelled out: it lacked this cut, and its layers end too early at one corner, where Revit's export ends the wall flat. A wall beside it, 752956, has the same corner and the same cut, and is Revit's now. Nothing found so far tells the two apart.

With RE-584 to RE-587, walls that have Revit's body:

| | before | now | of |
|---|---:|---:|---:|
| Snowdon Towers (local only) | 779 | 900 | 1,078 |
| BIM4LCA office, right in every version | 666 | 702 | 777 |
| BIM4LCA housing, right in every version | 357 | 377 | 406 |
| `rac_advanced` 2026 (local only) | 96 | 105 | 146 |
| `rac_basic` 2024 (local only) | 23 | 35 | 47 |

No wall that had Revit's body loses it, on any of the eleven files. The rules were found on these five projects. On two that no wall rule was made on (local only), `rme_basic` 2024 goes from 120 to all 133 of its walls and `rst_basic` 2024 stays at 5 of 9.

On the held-out projects, where only the counts are known, one moves: a house of Revit 2026 goes from 14 to 17 of its 59 walls with Revit's volume and box. The others stay as they were: a small house and office with 19 walls have 18 right as saved by Revit 2024 and 2025, 11 by 2026 and 2027, and none by 2022. It's 6 of 7 on two small files of Revit 2023 and 2025, 469 of 1,199 on five projects of Revit 2018 to 2021 and 49 of 114 on BIMcollab's example of Revit 2015. Before Revit 2023 a wall doesn't take its shape from its mesh yet (#1158). Why the small pair falls from 18 to 11 isn't known yet.

[Measure run 51494321288](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51494321288) has all of it together with RE-583, RE-590 and RE-591. On the public reference models 4,136 of 4,366 walls have Revit's volume and box, where 3,996 had. Of those walls 3,829 are the BIM4LCA housing's and office's, each building in four versions. No quantity, property, type or storey moves by this.

A mesh narrower than the wall, with a whole layer cut away, is on Snowdon Towers alone: 31 of its walls become Revit's by that. So is what tells a cut layer from a short one, which rests on two walls there.

## 5. What it leaves

The walls that are still wrong are mostly off at a corner, by 0.1 to 3 % of their volume. Some of the reasons for which the rule leaves a wall cost a few: a layer in two runs, a mesh that branches, and an outline that changes between two depths where neither body has a corner. And one wall, `rac_basic`'s 430064, has two pocket doors. Whether the rule takes something off a wall is asked of the drawn body less its openings, and there each opening is the box round what the door cuts. The file has the solid the family cuts (RE-558), which is less, so the wall seems to have nothing to lose. None of the other walls that the rule leaves alone is wrong for that.

## Reproduce

```bash
cargo run --release -p rvt-probes --example probe_export_ifc -- model.rvt rvt-rs.ifc
python3 tools/re/mesh_bodies_vs_ifc.py rvt-rs.ifc revit.ifc
```
