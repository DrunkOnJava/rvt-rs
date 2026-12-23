# RE-572: a cut that says it cuts has an opening in Revit's export

**Date:** 2026-12-23
**Issues:** #1194, #408 (walls' bodies), #1165 (the openings nothing fills); follows RE-321 (the steps of a wall's record), RE-398 (shadow steps), RE-471 (a door's opening in a second wall along its own) and RE-558 (openings that are a solid)
**Artefacts:** the BIM4LCA housing and office in concrete and in timber, as built and at permit (Revit 2024, CC BY-SA 4.0), and Snowdon Towers Architectural 2024 (Revit's export local only)
**Scorer:** `tools/re/unfilled_openings_vs_ifc.py`
**Status:** Positive. All 38 openings this adds to the BIM4LCA models, each version of a building counted, are in Revit's exports. Walls with Revit's body go from 766 to 779 of 1,078 on Snowdon Towers, and none loses it.

## 1. The question

A door or window often cuts a second wall besides the one it stands in: the other leaf of a double wall, or a wall that ends at the door. The second wall's record has a step for it, with a flag, `m_bCutSomething`. RE-471 wrote such an opening for a door whose flag is 0 and whose two walls span the same heights. A step whose flag is 1 was refused, and a window's was never looked at.

## 2. What the flag says

Every step of a door or window in a wall it doesn't stand in, in three buildings: BIM4LCA's housing and office, each in concrete and in timber as built, and Snowdon Towers. A cut that's in both versions of a building counts once. It's held to the opening Revit's export has there. "As predicted" is the box RE-471 gives: the door's own opening where the walls cross, and 10 ft deep about the opening's face where they run along each other.

| flag | the walls | the family cuts | steps | Revit has it as predicted | has another | has none |
|---|---|---|---:|---:|---:|---:|
| 1 | across | either | 6 | 6 | 0 | 0 |
| 1 | along | an outline | 28 | 27 | 0 | 1 |
| 1 | along | a solid | 4 | 0 | 4 | 0 |
| 0 | across | an outline | 39 | 38 | 0 | 1 |
| 0 | along | an outline | 91 | 59 | 0 | 32 |
| 0 | along | a solid | 5 | 0 | 5 | 0 |

- **With the flag, Revit has the opening,** whatever the heights of the two walls and whether or not it goes past the wall's top.
- **The one it lacks** is door 660430 in Snowdon's wall 1299867. The wall's body in Revit's export has the hole all the same, so the opening is right for the body.
- **Where the family cuts a solid** the opening in the second wall is that solid again, not the 10 ft box, on all 4.
- **Without the flag** nothing is taken out of the wall's body. Most of those openings lie above or below the wall. RE-471's rule stays for doors, and a window's is left out.

## 3. What rvt-rs writes

- **The opening of a door or window whose step has the flag,** wherever it reaches the wall: its own opening again where the walls cross or its family cuts a solid, and else 10 ft deep. The solid is written as Revit writes it.
- **The quantities** `Height` and `Depth` go on an opening 10 ft deep or cut by an outline, as before. On one cut from a solid Revit writes the family's own width, height, area and volume. Those aren't read, so such an opening has none.
- **The direction of the door's own wall** comes from the wall. Before, it was the longer side of the opening, which a deep solid gets wrong.
- **A wall of one layer with nothing in it but such openings** is still drawn from its saved mesh on Revit 2023 to 2027. The mesh has every cut, also those that rvt-rs can't write, and then the openings are left out (`door_or_window_in_a_wall_drawn_from_its_mesh`).

Walls with Revit's body, by box and by volume, on local exports:

| | walls | before | now |
|---|---:|---:|---:|
| Snowdon Towers Architectural | 1,078 | 766 | 779 |
| BIM4LCA housing, timber, as built | 367 | 313 | 316 |
| BIM4LCA housing, timber, at permit | 355 | 315 | 318 |
| the six other BIM4LCA models, `rac_advanced` 2026 and `rac_basic` 2024 | 3,300 | 2,940 | 2,940 |

No wall loses it. Over the BIM4LCA models' two buildings 1,011 of 1,183 different walls have Revit's body in every version they're in, where 1,008 had. Nine more walls move closer to Revit's body without reaching it: something else is wrong with them as well.

[Measure run 51373385619](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51373385619) moves 9 of 127 exports: seven of the BIM4LCA housing and office models, Snowdon Towers Architectural 2024 and a held-out project.

- **On the BIM4LCA models** 38 openings are new, each version of a building counted. All 38 have the GlobalId, box, volume and references of one in Revit's export, and the 16 that are a door's have its `FireExit`. Twelve of the solids had a `Height` that isn't Revit's. They have no quantities since (above).
- **The held-out project** (Revit 2021) has 6 new openings, in 6 walls (counts only). In 4 of the walls the cut volume is now Revit's to 0.001 %, where it was 9 to 11 % off. The other 2 are closer and still far off, for another reason. The scorers count all 6 as openings that Revit's export lacks. That exporter (21.0, Coordination View) tags an opening with the id of its wall and not of the door, so no opening can be paired by its tag there.
- `ifcopenshell.validate` has no finding on 306 checks.

## 4. What is left

- **Other families that cut walls:** elevator doors, scuppers, trash chutes and families that are only an opening. On Snowdon their steps have the flag as well, about 50 of them, and rvt-rs writes none, in the family's own wall or in another.
- Openings without the flag that lie above or below their wall. They change no body.

## Reproduce

```bash
cargo run --release -p rvt-probes --example probe_native_records -- model.rvt <wall ids>   # WallCutoutGStep, WallShadowCutoutGStep
python3 tools/re/unfilled_openings_vs_ifc.py rvt-rs.ifc revit.ifc
```
