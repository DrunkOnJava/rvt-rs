# RE-593: a wall of Revit 2015 to 2023 follows its line, and ends and is cut as its saved shape is

**Date:** 2026-12-24
**Issues:** #1158 and #1535 (walls of older files), the walls at an angle of #1982; follows RE-364 (the lines and join lists of these releases) and RE-584 to RE-588 (a wall's cuts from the shape saved for it, on Revit 2023 to 2027)
**Files:** `corpus/original-walls-2019`, two Revit 2019 projects by @WallanceLee (Apache-2.0, #2504); BIM-Speed's Vitoria `ALD26 Before` (Revit 2018, CC BY 4.0); Autodesk's `rac_basic`, `rac_advanced`, `rme_basic` and `rst_basic` as saved by Revit 2015 to 2023 (local only). Each against an export by Revit 2024 or 2026 in the IFC4 Reference View, made in Autodesk's cloud (local only): of the file itself for the first two, and for Autodesk's of the same project saved later
**Readers:** `attach_wall_layers` (`src/research/partition_schema_mvp/walls.rs`), `mesh_wall_layers`, `mesh_wall_ends`, `native_symbol_cuts`, `native_wall_cuts`
**Status:** exported by default. `tests/older_walls.rs` holds the twelve walls of the first two projects to Revit's boxes and volumes

## 1. Why these walls were boxes

On files of Revit 2015 to 2023 a wall along the model's axes was its record's box, cut back at its joins. One at an angle followed its line, but before Revit 2021 only where the box closed on that line (RE-364). So no layer of such a wall ended at a corner by itself, a wall at an angle could be a box many times too large, and a wall under a roof stood too high.

RE-364 had measured this against Revit 2018's own export of Vitoria, where the walls end as their boxes do. But that export is a Coordination View. It writes a wall in one piece with flat ends, and leaves out how its layers meet. In the Reference View each layer is a solid of its own. Revit 2024's export of the same file has them, and they end where the rules for newer files say.

## 2. What rvt-rs does now

**Its line.** A straight wall follows its line on all of these releases, with the rules for joins, corners and layers that hold on Revit 2024 and later (RE-70 to RE-74, RE-86). Its flip is read from its own record. Revit 2015 to 2020 save nothing that marks a wall that leans, so there each is drawn upright.

**Its cuts.** The shape saved for it gives them, as on Revit 2023 and later (RE-584 to RE-588). On Revit 2015 to 2022 that's new. A wall's saved shape is taken as whole there on the same terms as on later releases: a nested detail filter or an instance resolved for a view leaves nothing of the wall out.

**Its openings.** A door or window cuts its wall where its own symbol's outline is, even if its box is much larger, as a shutter makes it. Of several outlines that's the one which holds the others. One in a wall at an angle is turned with it, and so is a rectangular opening.

These hold for walls of every release:

**Ends.** An end that has no corner, and that stops at no wall it meets squarely, is where the saved shape has it. A wall that stops squarely at another isn't, since its layers can go on into that one's: on the BIM4LCA office Revit's do on six such walls, by 13 to 26 mm. Where all the layers of a wall end together, the wall is read as one of a single layer is.

**Edges that cross.** RE-588 read a wall between two depths only if its outline had the same corners all the way. Where a corner's slope runs across the edge of a window, it hasn't, and the wall kept its layers uncut. Now those depths are halved until each part has.

**Corners and holes that nearly fit.** Revit saves a mesh in single precision. In a wall at an angle, two faces can each round the corner they share its own way, and the surface isn't closed. Corners within 0.03 mm of each other are one now. A hole in the saved shape can also be that much wider than the opening written there. To see that the shape has the hole, rvt-rs cuts the opening out of it once more. That took the hole's side away and put none back, so the wall seemed changed and kept its layers uncut. On Vitoria it was 16 walls.

## 3. Measured

Walls with Revit's body, by `tools/re/bodies_by_class_vs_ifc.py`: their box within 0.002 ft on every side, and volume and surface within 0.1 %. In brackets, those of them where only faces that two of our solids share make the surface differ. The volume off is the sum of every wall's difference. The files are measured on this machine, since their exports are local only.

| file | Revit | walls | right before | right now | volume off before, m³ | now |
|---|---|---:|---:|---:|---:|---:|
| Vitoria, before the works | 2018 | 247 | 1 | 148 (20) | 615.8 | 4.7 |
| `rac_advanced` | 2023 | 146 | 8 | 105 (19) | 27.8 | 1.5 |
| `rac_advanced` | 2019 | 146 | 7 | 99 (18) | 27.9 | 1.6 |
| `rac_basic` | 2023 | 47 | 19 | 38 | 17.4 | 1.0 |
| `rac_basic` | 2018 | 47 | 10 | 38 | 453.3 | 1.0 |
| `rac_basic` | 2015 | 47 | 9 | 35 | 453.5 | 1.6 |
| `rme_basic` | 2023 | 133 | 120 | 133 | 4.0 | 0.0 |
| `rst_basic` | 2023 | 9 | 5 | 5 | 1.5 | 1.5 |
| `rst_basic` | 2022 | 9 | 4 | 5 | 2.6 | 1.5 |
| `rst_basic` | 2019 | 9 | 4 | 5 | 588.2 | 1.5 |
| #2504's two projects | 2019 | 12 | 4 (2) | 10 | 116.5 | 0.1 |

These are four buildings and one plan made for this: Autodesk's saves of a project are one building, and `rst_basic` is the structure of `rac_basic`'s house, with five of its walls. The rules were worked out on these walls, so this isn't a test of them. The held-out models below are.

No wall that was right is lost in any of them. Some that weren't are further off: 39 on Vitoria, 8 of them in volume, by up to 0.1 m³, and 16 and 20 on `rac_advanced`, by up to 0.03 m³.

It's about as good as on the newer save of the same project: `rac_advanced` has 105 right walls from Revit 2026 as well, `rac_basic` 37 from Revit 2024, and `rme_basic` all 133.

NEWERTABLE

HELDTABLE

## 4. What stays open

- **99 of Vitoria's walls.** 52 have a box within 20 mm of Revit's, and 27 one more than 100 mm off, by a layer that ends elsewhere at a corner. In volume the worst is 0.3 m³ off.
- **The 60° corner of #2504's projects.** The inner wall that ends there has one finish layer of 25 mm that Revit draws 300 mm longer, up to the outer face of the wall it meets.
- **A wall that leans** on Revit 2015 to 2020. No file here has one.
- **Areas and volumes** of these walls as quantities (RE-596).
- **The walls inside a curtain wall, and those with an edited profile,** as before.

## Reproduce

```bash
cargo test --profile ci --test integration older_walls
RUNCMD
```
