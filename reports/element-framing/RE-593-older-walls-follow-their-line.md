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

**Its length.** RE-252 gives a wall a `Length` where its joins say that both of the values Revit may write are the same. On these releases the saved shape has to be that long, too. Without that, a full Measure had 20 of Vitoria's held-out walls with a `Length`, and one of them wasn't as long as Revit's `Axis`. The condition also leaves out one right `Length`, that of wall 537930 in the other Vitoria file.

These hold for walls of every release:

**Openings.** A door or window cuts its wall where its own symbol's outline is, even if its box is much larger, as a shutter makes it. Of several outlines that's the one which holds the others. One in a wall at an angle is turned with it, and so is a rectangular opening.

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

The full Measure (run [51540740234](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51540740234)) has the files of Revit 2024 and later. The rules for walls of every release, and nothing else here, reach them. On the BIM4LCA files they give Revit's body to walls that didn't have it, and take it from none:

| BIM4LCA file, Revit 2024 | walls | right before | right now |
|---|---:|---:|---:|
| housing, concrete, as built | 369 | 355 (18) | 356 (18) |
| housing, timber, as built | 367 | 346 (44) | 347 (33) |
| housing, timber, permit | 355 | 331 (35) | 331 (24) |
| office, concrete, as built | 607 | 572 (40) | 576 (41) |
| office, concrete, permit | 589 | 554 (29) | 555 (28) |
| office, timber, as built | 611 | 569 (102) | 571 (102) |
| office, timber, permit | 586 | 541 (87) | 543 (87) |

These are two buildings, each in several versions, so many walls are there more than once.

Eight more files weren't used for any rule here. They are held out: only their counts are read, never an element (`research/holdout-models.tsv`). A wall is wrong if it's neither right nor within 0.02 ft and 1 % of Revit's. The six from before Revit 2022 draw a wall in one piece, so they can't say where each of its layers ends at a corner. Walls whose layers end apart here, and that agree in everything else, are counted by themselves (#2512):

| held-out file | Revit | walls | right before | right now | can't be judged now | wrong before | wrong now |
|---|---|---:|---:|---:|---:|---:|---:|
| BIMcollab's example | 2015 | 114 | 49 | 101 | 0 | 57 | 11 |
| Vitoria, the works | 2018 | 362 | 123 | 36 | 254 | 239 | 71 |
| Frigento | 2020 | 77 | 0 | 36 | 24 | 77 | 17 |
| Gdynia | 2021 | 105 | 14 | 37 | 35 | 91 | 33 |
| Warmond | 2021 | 265 | 190 | 71 | 166 | 75 | 28 |
| BIM Whale's advanced project | 2021 | 390 | 142 | 366 | 6 | 245 | 17 |
| a house | 2022 | 10 | 0 | 10 | 0 | 10 | 0 |
| an office | 2022 | 9 | 0 | 8 | 0 | 9 | 1 |
| all | | 1,332 | 518 | 665 | 485 | 803 | 178 |

On these files the openings of doors and windows follow, too: on Vitoria's all 133 have the box of Revit's, where 57 had. 25 of its windows now cut an opening in a second wall (RE-572). Its IFC2X3 export has none of those. On the other Vitoria file there are two such openings, and both are in Revit 2024's export with the same box and volume.

The second is another file of Vitoria's building. The volume of Frigento's walls was off by 321 % in all and is by 4 %, and that of most of Vitoria's by 317 % and is by 2.6 %.

## 4. What stays open

- **99 of Vitoria's walls.** 52 have a box within 20 mm of Revit's, and 27 one more than 100 mm off, by a layer that ends elsewhere at a corner. In volume the worst is 0.3 m³ off.
- **The 60° corner of #2504's projects.** The inner wall that ends there has one finish layer of 25 mm that Revit draws 300 mm longer, up to the outer face of the wall it meets.
- **Two walls of several layers are Revit's shape in one colour.** They're drawn as their saved shape, which can't be divided into the layers: 1341937 of the BIM4LCA timber office, whose layers had their colours before and the wrong shape, and 428745 of `rac_basic`.
- **A wall that leans** on Revit 2015 to 2020. No file here has one.
- **Areas and volumes** of these walls as quantities (RE-596).
- **The walls inside a curtain wall, and those with an edited profile,** as before.

## Reproduce

```bash
cargo test --profile ci --test integration older_walls
gh workflow run measure.yml --ref main -f ref=53ae45c088e385d7b0b4df8994bc6bad5e313e8a \
  -f base=1979acdf0cf3e6a80e722a99c11031009afda00f -f nordic=true -f r2025=true -f samples=true \
  -f holdout=true -f racadv=true -f bimcollab=true
```
