# RE-562: what takes part in a corner of two walls, and which finish is outermost

**Date:** 2026-12-23
**Issues:** #1194, #408 (walls); follows RE-521 (corners of layered walls) and RE-556 (a wall's own record)
**Artefacts:** eleven files of five projects: Autodesk's `rac_advanced` (2026) and `rac_basic` (2024), Snowdon Towers Architectural (2024), and the BIM4LCA housing and office, which are two buildings in four versions each. Revit's exports of Autodesk's samples and Snowdon Towers are local only
**Probe:** `probes/examples/probe_re521_layer_corners.rs`. **Scorer:** `tools/re/wall_layer_corners_vs_ifc.py`
**Status:** Positive. Over the eleven files, eight of which are two buildings, 2,814 of 3,310 ends at corners of two walls are Revit's in every layer, where 2,671 were, and 96 more walls are Revit's as a whole. No whole wall is lost. Why Revit leaves some corners plain isn't solved, with a new lead in section 6

RE-521 reads a corner layer by layer. It left four kinds of corner alone or wrong, for reasons that have nothing to do with the layers. "Right" below is every layer's end within 0.002 ft at five heights, and "cut" is right at one height or more and shorter at the others, where something else cuts the wall too.

## 1. A wall of one layer takes part

Where a layered wall and a wall of one layer make a corner, rvt-rs ended every layer of the first at the other's near face. In Revit's body the finish on the outside of the corner goes on, across the end of the other wall to its far face:

| wall | its layers, outside first, ft | the other wall | how far they pass its near face, ft |
|---|---|---|---|
| `rac_advanced` 154427 | 0.328, 0.623, 0.043 | 154279, one layer, 0.656 | 0.656, 0, 0 |
| BIM4LCA housing 1445920 | 0.043, 0.216, 0.043 | 1445916, one layer, 0.656 | 0.656, 0, 0 |

That's what RE-521's rule gives if the other wall is taken as all core. The rule asked both walls for several layers. Now only the wall whose end is read needs them: of 46 such ends 32 are right, 9 cut and 5 wrong.

## 2. A drawn line doesn't

A wall's record lists what is joined at each of its ends. A drawn line that ends at the joint, such as a room separation or an area boundary, is in the list too (`CurveElem`). rvt-rs has no body for it, so it took the whole join as unreadable and the end stayed where an older join list or the wall's box put it. Lines are left out of the lists now. Of the 222 ends that this lets the rule read, 149 are right, 33 cut and 40 wrong. Twenty-nine of the wrong ones are plain ends (section 6), 25 of them on the concrete office's façade.

## 3. Neither does a curtain wall

A curtain wall that ends at the same joint made the join unreadable in the same way. RE-556 passes over curtain walls where the wall's step leaves one out. It's so at every corner: of 42 such ends on `rac_advanced` and the office, 36 are right, 6 cut and none wrong.

Where a line or a curtain wall is all that's joined, the end is free.

One kind of end isn't read, though its join is: where the join also lists a wall square to it that stands only above or below the other one, and beside more of this wall. That wall decides most of the end then. On the files at hand it's two different ends, both of the timber office. 1344124 stops at the wall of the storey above over its top 1.5 ft, and over the 11.3 ft below it runs through the one of its own storey.

## 4. The softer finish is outermost

RE-521 orders the layers of the two walls from the outside of the corner in, shell with shell and core with core. Where neither wall has a layer of the other's function there, it put the stronger function first (finish 4 before finish 5). Outside the core it's the other way round:

| | right | wrong |
|---|---:|---:|
| the softer finish outermost | 38 | 1 |
| the same 39 ends, the stronger outermost | 0 | 39 |

They're on `rac_advanced` (9), where the rule was found, the BIM4LCA housing (28 in its four files) and Snowdon Towers (2). The one that's wrong is a corner that Revit leaves plain. So on both sides of the core the layers get softer outwards: on the inside of a corner the stronger function comes first, as before.

## 5. What it gives

All four parts were found on `rac_advanced`. So the check is what the other ten files show:

| part | right | cut | wrong |
|---|---:|---:|---:|
| the softer finish outermost (housing and Snowdon Towers) | 30 | 0 | 0 |
| a wall of one layer | 23 | 7 | 5 |
| a curtain wall in the join (the office alone) | 27 | 5 | 0 |
| a drawn line in the join | 131 | 31 | 39 |

Ends at corners of two walls that are Revit's in every layer, and walls that are Revit's as a whole, by box (0.002 ft) and volume (0.1%). RE-563 is in the figures too: it accounts for walls 1302653 and 1475387 of Snowdon Towers.

| file | corner ends | right before | after | walls | right before | after |
|---|---:|---:|---:|---:|---:|---:|
| `rac_advanced`, 2026 (local only) | 133 | 86 | 115 | 146 | 75 | 84 |
| `rac_basic`, 2024 (local only) | 20 | 12 | 12 | 47 | 23 | 23 |
| Snowdon Towers, 2024 (local only) | 748 | 655 | 665 | 1,078 | 727 | 738 |
| BIM4LCA housing, concrete, as built | 244 | 166 | 179 | 369 | 295 | 309 |
| the same, at permit | 237 | 188 | 199 | 345 | 305 | 317 |
| BIM4LCA housing, timber, as built | 321 | 230 | 254 | 367 | 260 | 271 |
| the same, at permit | 273 | 204 | 227 | 355 | 247 | 258 |
| BIM4LCA office, concrete, as built | 226 | 181 | 187 | 607 | 545 | 553 |
| the same, at permit | 218 | 164 | 176 | 589 | 519 | 528 |
| BIM4LCA office, timber, as built | 444 | 397 | 401 | 611 | 453 | 457 |
| the same, at permit | 446 | 388 | 399 | 586 | 445 | 452 |

No wall stops being Revit's as a whole. Each wall counted once, 276 of the housing's 406 are right in every version that has them, where 260 were, and 582 of the office's 777, where 568 were.

Four different ends were right and aren't now: 148769 of `rac_advanced`, 1542256 and 1566551 of the housing, and 1491862 of the timber office. Each was read before by something else and is read by the corner rule now. At all four Revit leaves the corner plain, and the wall goes on above or below the other one.

Of the walls that were wrong as a whole and still are, 28 get nearer to Revit's volume and 25 further, 19 of them by more than 0.1%. On 17 of the 19 one end is now nearer to Revit's in its layers, or Revit's exactly, and neither is worse. What's left is something else that was wrong before, and the wrong end had partly hidden it. The housing's 1538935 is the largest: its corner is Revit's now, while in Revit's export only two of its four layers go up the last 0.97 ft, which rvt-rs doesn't read yet. 1566551 is one of the four ends above, and at Snowdon's 735573 neither end moves.

## 6. What is left: plain corners

Of the 2,976 ends whose layers the rule staggers 64 are plain in Revit's body: the wall that runs through ends flat at the other's far face, or the one that stops ends flat at its near face. RE-521 found nine on Snowdon Towers and nothing that tells them apart. This is what's known now.

- **It belongs to the wall, not the corner.** Of the walls whose two ends the rule staggers 779 are layered at both and 18 plain at both. One is mixed. 1344124 is plain at both too, in both versions of the timber office, but one of its ends isn't read (section 3). The wall beside a plain one can be layered. Revit's export writes each layer as a solid of its own on both kinds. A guess is that a plain wall's were cut from its whole body.
- **The same corner can be either.** Walls 1348462 to 1348464 of the BIM4LCA concrete office are plain at permit and layered as built. The two files have the same walls in the same joins there.
- **How the wall was built differs.** At permit every one of their window cuts has `WallCutoutGStep.m_bIsTrueBoolean` false, and as built it's true. The step that cleans joins (`WallJoinTweakGStep`) lists fewer edges for each joined wall.
- **It's a strong sign and not a rule.** Over both files 22 of 55 ends are plain on walls with such a cut, and 9 of 314 on the others. Walls 1348465, 1348535 and 1348538 have only such cuts, and their ends are layered.
- **What doesn't decide it:** the walls' types, whether one goes on above or below the other, wall sweeps (311 ends with a sweep on both walls are layered on Snowdon Towers, and 6 plain), the join's `m_cleanData` (empty on all), and whether the walls the step says are really joined are the ones the join lists (where they differ, 131 ends are layered and 5 aren't).

Corners where three walls or more meet in other ways than RE-521 reads are left too.

## Reproduce

```bash
cargo run --profile ci -p rvt-probes --example probe_re521_layer_corners -- MODEL.rvt > corners.jsonl
python3 tools/re/wall_layer_corners_vs_ifc.py corners.jsonl revit.ifc rvt-rs.ifc
```
