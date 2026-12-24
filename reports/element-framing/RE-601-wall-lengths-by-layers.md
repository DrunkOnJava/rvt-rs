# RE-601: which of its two lengths a wall has in Revit's export

**Date:** 2026-12-24
**Issues:** #1046 and #1584 (a wall's `Length`); answers section 6 of RE-252, which left it open
**Files:** the BIM4LCA office and housing, as built (Revit 2024, CC BY-SA 4.0), with Revit 24.0.5's exports; BIM-Speed's Vitoria `ALD26 Before` (Revit 2018, CC BY 4.0); `corpus/original-walls-2019`, two Revit 2019 projects by @WallanceLee (Apache-2.0), with Revit 2019's own exports. Local only: exports by Revit 2024 of the last two and of Autodesk's `rac_basic`
**Reader:** `add_wall_quantities` and `confirmed_plan` (`src/ifc/saved_meshes.rs`)
**Status:** positive for walls of one layer, exported by default. `tests/older_walls.rs` holds twelve of them. For walls of several layers the rule is known, and rvt-rs still writes their `Length` only where both are the same

## 1. The question

Revit's export writes a wall's `Qto_WallBaseQuantities.Length` as the length of its location line, or as that of the line cut back at its joins, which is also its exported `Axis`. RE-252 found that on every wall it's one of the two, and nothing that said which. So rvt-rs wrote a `Length` only where they are the same.

@WallanceLee's report on #1584, of a Revit 2020 project whose six walls had a `Length` in Revit's export and none here, was the reason to look again.

## 2. The answer

Autodesk's open-source exporter (revit-ifc, `WallExporter`, CLEANROOM.md source 5) takes the length of the cut-back line when it tries to draw the wall as an extrusion, whether that works or not. If it doesn't try, `CreateWallBaseQuantities` takes the location line's. It doesn't try if it writes the wall layer by layer, as it does in the Reference View with a wall of two or more.

The wall's `GrossFootprintArea` is worked out a little later in the same attempt. In the files the two go together, so an export says which walls it was tried on:

| Reference View exports by Revit 2024 | walls | with a `GrossFootprintArea`: `Length` is the cut-back line's | without: `Length` is the location line's |
|---|---:|---:|---:|
| BIM4LCA office | 607 | 279 of 279 | 328 of 328 |
| BIM4LCA housing | 369 | 204 of 204 | 165 of 165 |
| `rac_basic` | 47 | 15 of 15 | 32 of 32 |
| Vitoria | 247 | 15 of 15 | 232 of 232 |

Which walls have a footprint follows from two things in the file:

- **One layer:** those that have a `Height`, 505 of the 544 walls of one layer above. The other 39 have neither.
- **Several layers:** none, but for eight of 726 walls, one of the office's and seven of Vitoria's. Each is cleaned and also cut with the same neighbour (`CleanPairGStep` and `CutPairGStep` with one id), as 173 more walls of these two projects are that have no footprint.

In a Coordination View no wall is written layer by layer. Revit 2019's own exports of the two test projects are of that kind, and give all twelve walls the cut-back line's length. Revit 2024's of the same files do that for the six of one layer, and give the others their location line's:

| wall 2461, three layers | `Length` |
|---|---:|
| Revit 2019, Coordination View | 12.3521 m |
| Revit 2024, Reference View | 12.0000 m |

So on a wall of one layer that has a `Height` every export agrees, and on the others the kind of export decides.

## 3. How long the cut-back line is

RE-252 worked it out from the joins, and two readings of them had to agree. There's a simpler way. On the 497 walls of one layer with a `Height` that the office, the housing and `rac_basic` have, Revit's own body is exactly as long as the cut-back line, measured along the wall. At a mitre that's to its tip. The file has this body, since Revit saves the shape of each wall.

The corners of a saved shape are in single precision, too coarse for a quantity. So rvt-rs takes the length of the plan it draws the wall from, and only where the saved shape is as long and as thick within 2e-4 ft.

## 4. Measured

Equal is within 1e-5 of the value or a micrometre, as `tools/re/qtos_vs_ifc.py` has it:

| file | walls | `Length` equal to Revit's before | now |
|---|---:|---:|---:|
| BIM4LCA housing, concrete, as built | 369 | 27 | 180 |
| BIM4LCA housing, concrete, permit | 345 | 26 | 186 |
| BIM4LCA housing, timber, as built | 367 | 13 | 105 |
| BIM4LCA housing, timber, permit | 355 | 13 | 97 |
| BIM4LCA office, concrete, as built | 607 | 93 | 244 |
| BIM4LCA office, concrete, permit | 589 | 90 | 213 |
| BIM4LCA office, timber, as built | 611 | 81 | 132 |
| BIM4LCA office, timber, permit | 586 | 83 | 130 |
| #2504's two projects, Revit 2019 | 12 | 0 | 6 |
| `corpus/original-rooms-2020`, Revit 2020 | 6 | 0 | 6 |
| Autodesk's `rac_basic`, Revit 2024 | 47 | 2 | 12 |

None is different, and none is written that Revit doesn't have. The first eight are two buildings, each in four versions. The project from Revit 2020 is the one that @WallanceLee's report was about. It came after the rule was made, and there all of a wall's quantities are Revit's: length, thickness, height, footprint, net area and net volume.

245 more walls of these files and two others have a footprint in Revit's export and still no `Length` here. Their saved shape isn't as long as the plan that rvt-rs draws them from, or it isn't one closed body, or their `Height` isn't confirmed.

The full Measure has 49 models whose walls have a `Length` in Revit's export. None of rvt-rs's is different:

| | models | `Length` equal to Revit's before | now |
|---|---:|---:|---:|
| BIM4LCA's office and housing | 8 | 426 | 1,287 |
| BIM4LCA's terrain files | 4 | 4 | 30 |
| puzzbobb's Revit 2025 models | 23 | 56 | 130 |
| held-out models, by counts alone | 14 | 5 | 48 |

The new ones of the held-out models are Warmond's 32 (Revit 2021), and 11 on three projects of Revit 2023, 2025 and 2026.

Five more held-out or older exports are IFC2X3 and have no quantities. They do have each wall's `Axis`, which is as long as the `Length` on all 505 walls of section 2 that have one layer and a `Height`. There 321 of rvt-rs's 325 lengths are the `Axis`'s. Two more are off by less than 0.5 mm. On one the whole wall is half its thickness longer in Revit's export than in the shape saved in the file. The last one's reason isn't known: it's on Gdynia, whose file isn't at hand.

## 5. What stays open

- **Walls of several layers** where the two lengths differ. rvt-rs could write what today's Reference View does, the location line's length. That's also the `Length` that Revit shows for the wall. Older exports have the other, so it's a choice, and until it's made the census counts these apart (`wall-two-lengths` in `docs/counted-apart.md`).
- **Walls of one layer that have no `Height`,** 39 on these projects. Revit gives them their location line's length. rvt-rs leaves out a `Height` on more walls than those.

## Reproduce

```bash
cargo test --profile ci --test integration older_walls
gh workflow run measure.yml --ref main -f ref=53ae45c088e385d7b0b4df8994bc6bad5e313e8a \
  -f base=1979acdf0cf3e6a80e722a99c11031009afda00f -f nordic=true -f r2025=true \
  -f samples=true -f holdout=true -f racadv=true -f bimcollab=true   # run 51540740234
```
