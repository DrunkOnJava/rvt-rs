# RE-565: where three walls or more meet, the order of the join decides

**Date:** 2026-12-23
**Issues:** #1194, #408 (walls); follows RE-521 (corners of two layered walls), RE-556 (joins that leave a wall out, and ends by height) and RE-322 (joints of walls of one layer)
**Artefacts:** eleven files of five projects: Autodesk's `rac_advanced` (2026) and `rac_basic` (2024), Snowdon Towers Architectural (2024), and the BIM4LCA housing and office, which are two buildings in four versions each. Revit's exports of Autodesk's samples and Snowdon Towers are local only
**Probe:** `probes/examples/probe_re521_layer_corners.rs`. **Scorer:** `tools/re/wall_layer_corners_vs_ifc.py`
**Status:** Positive. THREESTATUS

## 1. What was missing

RE-521 reads a corner of two layered walls. With a third wall at the joint rvt-rs read nothing for them, but where two continue each other. That was most of what was left on BIM4LCA's timber housing: on the 63 walls there that were wrong only at their ends, 37 of the wrong ends were at such joints.

## 2. The rule

A wall's record lists the walls of a joint in the order Revit joined them. Of those that stand at one height:

- **The first two end as if they were alone.** Square to each other, they end layer by layer, and the first runs through (RE-521). Where one continues the other, both end at the joint.
- **Every later one stops flat,** all its layers alike, at the face of the earlier ones across it.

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

**One case isn't settled:** two walls of which each goes on where the other doesn't, one below and one above. UNLIKETEXT

## 4. A column in the corner

COLUMNTEXT

## 5. Against Revit's bodies

The rule was read off the timber housing's joints. So the other files are the check, Snowdon Towers and the office above all. "Cut" is right at some heights and shorter at the others, where something else cuts the wall too.

THREETABLE

Walls that are Revit's as a whole, by box (0.002 ft) and volume (0.1%):

WALLTABLE

LOSTTEXT

## 6. What is left

PLAINTEXT

- Joints where a wall comes in at another angle, or where the earlier walls across a later one have different faces, are left alone.
- A wall that stops at a joint's third wall over part of its height only is read by height, but not where nothing says how to read most of it (section 3).

## Reproduce

```bash
cargo run --profile ci -p rvt-probes --example probe_re521_layer_corners -- MODEL.rvt > corners.jsonl
python3 tools/re/wall_layer_corners_vs_ifc.py corners.jsonl revit.ifc rvt-rs.ifc
```
