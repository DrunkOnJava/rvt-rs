# RE-565: where three walls or more meet, the order of the join decides

**Date:** 2026-12-23
**Issues:** #1194, #408 (walls); follows RE-521 (corners of two layered walls), RE-556 (joins that leave a wall out, and ends by height) and RE-322 (joints of walls of one layer)
**Artefacts:** eleven files of five projects: Autodesk's `rac_advanced` (2026) and `rac_basic` (2024), Snowdon Towers Architectural (2024), and the BIM4LCA housing and office, which are two buildings in four versions each. Revit's exports of Autodesk's samples and Snowdon Towers are local only
**Probe:** `probes/examples/probe_re521_layer_corners.rs`. **Scorer:** `tools/re/wall_layer_corners_vs_ifc.py`
**Status:** Positive. Of 627 wall ends at such joints on ten files, a building's versions counted apart, 476 are Revit's in every layer, where 282 were. 107 more different walls are Revit's as a whole, and none is lost

## 1. What was missing

RE-521 reads a corner of two layered walls. With a third wall at the joint rvt-rs read nothing for them, but where two continue each other. That was most of what was left on BIM4LCA's timber housing: on the 63 walls there that were wrong only at their ends, 37 of the wrong ends were at such joints.

## 2. The rule

A wall's record lists the walls of a joint in the order Revit joined them. Of those that stand at one height:

- **The first two end as if they were alone.** Square to each other, they end layer by layer, and the first runs through (RE-521). Where one continues the other, both end at the joint.
- **Every later one stops flat,** all its layers alike, at the face of the earlier ones across it. Those can be two walls in line, one on each side, with different faces. Then each layer stops at the one on its side: 1391852 of the timber housing stops at 0.563 ft with two layers and at 0.376 ft with three. That's right on seven of the eight different ends of this kind that nothing else cuts. On the eighth, 837987 of Snowdon Towers, the middle layer goes with the other side.

The walls' lines needn't end at one point. A wall's faces are where its own line has them, and the layers of the first two are counted from there.

One joint of the timber housing, 180.9 to 191.8 ft, how far each layer reaches past the point where the first wall's line ends, exterior first (less than zero stops short of it):

| wall | listed | ft |
|---|---|---|
| 1439160 | first | −0.799, −0.727, −0.589, −0.559, 0.261, 0.326, 0.376 |
| 1437585 | second | −0.633, −0.541, −0.469, −0.331, −0.302, 0.518, 0.584 |
| 1437600 | third | −0.633 for all five |

The first runs through: its layers on the outside of the corner go 0.376 ft on, to the second's far face. The third stops at the first's near face, 0.633 ft from its line.

## 3. Height by height

The walls of two storeys can be in one list. So the end is read for each stretch between the heights at which one of the walls starts or stops, as in RE-556, with the walls that stand there. Where none of the others does, it's flat as next to it.

A wall's heights are its own here, without a layer that its type lets go on past its top or its base (RE-564). Such a layer isn't a wall that stands in the way: 3598669 of the timber office starts at 179.30 ft, where the two walls below it end but for one layer each, and in Revit's body only the wall beside it stops it.

**One case isn't settled:** two walls of which each goes on where the other doesn't, one below and one above. Where one stands within the other's height, Revit has them layer by layer as a rule, on 1,614 of the 1,668 different ends that can be told, corners of two walls included. Where they pass each other it's even: eight are plain and seven layer by layer where the functions of the two walls' layers differ, and five against 12 where they're alike. Nothing found tells which. So where they're alike the stretch is read as usual. Where they differ it's drawn plain, and an end where that's more than half of the height isn't read at all. Of the 12 different ends with a stretch drawn plain like this four are plain there in Revit's body (1346772, both ends of 1347020, 3477099) and none is layer by layer. On three it's neither, and on five something else takes the stretch away.

## 4. What takes the whole end takes the layers past it

A wall that stops at another has a square end, at the other's near face. Its layers go on from there to the other's. RE-521 found that an opening that takes all of the square end leaves nothing of the wall beyond it. At a joint of three walls a column often stands in the corner, and the same holds for it, and for a floor above:

- **A column** (RE-522) that covers the end over the wall's whole thickness. 1445086 of the timber office ends at its column's face, 1.585 ft short of the joint, with both layers.
- **A floor** that the wall's top is stepped under (RE-320). Above 3164101 of the timber office it covers the square end, and only the layers past it stood free, 10 ft higher than the wall.

By itself this moves no wall to or from Revit's body on the thirteen files of section 5. It matters with the layers of section 2.

A wall whose top is stepped under a floor is drawn in pieces, and those are now cut along its layers instead of into triangles. That's for the same reason: what a column takes out of a wall is only read where the pieces run along and across it. With three walls at its end, 1347198 of the timber office would have lost nine columns' cuts, 96 ft³. On the same wall of the concrete office at permit the cuts weren't read before either, and it goes from 49.8 ft³ too much to 7.7 ft³ too little. 156 more walls are the same solids as before in fewer pieces.

## 5. Against Revit's bodies

The rule was read off the timber housing's joints. So the other files are the check, Snowdon Towers and the office above all. "Cut" is right at some heights and shorter at the others, where something else cuts the wall too.

| file | ends read | the rule right | cut | wrong | exported right, before | now |
|---|---:|---:|---:|---:|---:|---:|
| `rac_advanced`, 2026 (local only) | 2 | 0 | 0 | 2 | 1 | 0 |
| Snowdon Towers, 2024 (local only) | 53 | 49 | 2 | 2 | 34 | 50 |
| BIM4LCA housing, concrete, as built | 51 | 46 | 3 | 2 | 30 | 46 |
| the same, at permit | 53 | 48 | 4 | 1 | 43 | 48 |
| BIM4LCA housing, timber, as built | 84 | 68 | 13 | 3 | 29 | 69 |
| the same, at permit | 92 | 76 | 13 | 3 | 22 | 77 |
| BIM4LCA office, concrete, as built | 52 | 22 | 18 | 12 | 22 | 27 |
| the same, at permit | 34 | 16 | 10 | 8 | 13 | 19 |
| BIM4LCA office, timber, as built | 106 | 51 | 17 | 38 | 44 | 71 |
| the same, at permit | 100 | 49 | 15 | 36 | 44 | 69 |

The rule says where the walls alone would end. On the offices a column often stands in the corner and takes the end off, so there the exported wall is right more often than the rule. `rac_basic` has no such end that can be read, and on both ends of `rac_advanced` the rule is wrong: Revit has the two walls plain there.

Walls that are Revit's as a whole, by box (0.002 ft) and volume (0.1%):

| file | walls | before | now |
|---|---:|---:|---:|
| `rac_advanced`, 2026 (local only) | 146 | 96 | 96 |
| `rac_basic`, 2024 (local only) | 47 | 23 | 23 |
| `rst_basic`, 2024 (local only) | 9 | 5 | 5 |
| RE1 Architecture, 2025 | 7 | 1 | 1 |
| Snowdon Towers, 2024 (local only) | 1,078 | 738 | 745 |
| BIM4LCA housing, concrete, as built | 369 | 323 | 337 |
| the same, at permit | 345 | 320 | 324 |
| BIM4LCA housing, timber, as built | 367 | 274 | 309 |
| the same, at permit | 355 | 258 | 309 |
| BIM4LCA office, concrete, as built | 607 | 553 | 561 |
| the same, at permit | 589 | 528 | 538 |
| BIM4LCA office, timber, as built | 611 | 467 | 496 |
| the same, at permit | 586 | 452 | 479 |

No wall stops being Revit's as a whole. Of BIM4LCA's 1,183 different walls 956 are right in every version that has them, where 874 were. Three ends were right before and aren't now (section 6).

## 6. What is left

- **Plain ends** (RE-562, section 6). Revit leaves some walls plain at both ends, whatever they meet, and nothing found tells which. At a joint of three walls that's so too. Three ends were right before and aren't now, 148769 of `rac_advanced` and 3484876 and 1493966 of the concrete office, and 1566551 of the timber housing was right over most of its height. Revit has all four plain.

- **Another angle:** a joint where a wall comes in at any other angle than a right one or straight on is left alone, and so is a later wall where two earlier ones on the same side of it have different faces.
- **A third wall at a mitred corner** isn't read. At the two such ends at hand, 1391674 and 1399323 of the timber housing, it stops flat at the face across it. (Read since RE-575.)
- **Walls without a centreline.** 14 ends on the timber housing and 20 on Snowdon Towers list a wall that rvt-rs had none for. Such a joint wasn't read at all. The housing's have one now (RE-566). Snowdon Towers' are curved, lean, or have no line in the data that's read.

## Reproduce

```bash
cargo run --profile ci -p rvt-probes --example probe_re521_layer_corners -- MODEL.rvt > corners.jsonl
python3 tools/re/wall_layer_corners_vs_ifc.py corners.jsonl revit.ifc rvt-rs.ifc
```
