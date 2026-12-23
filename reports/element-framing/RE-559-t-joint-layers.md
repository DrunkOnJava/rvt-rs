# RE-559: at a T joint two layers of one function each stop at their own

**Date:** 2026-12-22
**Issues:** #1194, #408 (walls); follows RE-73 (T joints), RE-223 (a type's core) and RE-556 (a wall's own record)
**Artefacts:** Autodesk's `rac_advanced` (2026) and `rac_basic` (2024), the BIM4LCA office and housing in their eight versions, Snowdon Towers and Core Interior (Revit 2024). The exports of Autodesk's samples and Snowdon Towers are local only
**Probe:** `probes/examples/probe_re521_layer_corners.rs`. **Scorer:** `tools/re/wall_layer_corners_vs_ifc.py`, its row "meets another wall's middle"
**Status:** Positive. On `rac_advanced` 113 of 114 T-joint ends are Revit's in every layer, where 50 were. No end and no wall that was right stops being so

## 1. Two boards on one side

Where a wall stops at the side of another, each of its layers passes the other's layers of a larger function number and stops at the first of an equal or a smaller one (RE-73). So where both walls have two boards on that side, both boards of the wall that stops ended at the other's face.

In Revit's body the outer one does. The inner one passes the other wall's outer board and stops at its inner one: each stops at its own.

**The rule.** Outside the two cores, layers of one function pair up in order from the outside. The nth such layer of the stopping wall's shell, counted from its own face, stops at the nth of the other wall's, counted from the face it meets. Where the other wall has fewer, the rest stop at its last. A layer of the core is unchanged (RE-223), and so is a wall whose type's core isn't read, or the other wall's.

| T-joint ends, every layer Revit's | ends | before | now |
|---|---:|---:|---:|
| `rac_advanced`, 2026 | 114 | 50 | 113 |
| BIM4LCA office, timber, as built | 334 | 217 | 243 |
| BIM4LCA office, timber, at permit | 298 | 190 | 216 |
| Snowdon Towers | 398 | 320 | 322 |
| BIM4LCA office, concrete, as built | 271 | 238 | 238 |
| BIM4LCA office, concrete, at permit | 238 | 217 | 217 |
| BIM4LCA housing, concrete, as built and at permit | 58 | 58 | 58 |
| `rac_basic`, 2024 | 28 | 25 | 25 |

The timber office's 26 are the same 26 ends in both of its versions. So the rule moves 91 different ends, on three projects, and all 91 are Revit's now.

**Whole walls.** Few change, because most of these walls are wrong somewhere else too. Four more of `rac_advanced` are Revit's as a whole, 75 of 146, and three of the timber office, in both of its versions (1746447, 1795541 and 3481201). With section 3 one more of the concrete office at permit is (3112714). Of BIM4LCA's 1,183 different walls 815 are now right in every version they're in, where 811 were.

Eight walls get further by volume. Seven are of `rac_advanced`: their ends are all Revit's now, and what's left is the notch of section 2, which the missing end had made up for. The eighth is 1619621 of the timber office, in both versions. Its T joint is right now, and the shells at its other end still go 0.22 ft too far.

**These projects are what the rule was made on.** With `rac_advanced` among them, three are left that no wall rule was made on, `rac_basic`, `rme_basic` and `rst_basic`. They have no such joint, and stay at 148 of 189 walls.

## 2. The notch isn't drawn

In the exports that Revit 2026 wrote, the layers that pass the other wall's finish leave a notch in it. In those of Revit 2024 they mostly don't, on the same save of the same building (RE-556 §6). Where they disagree rvt-rs adds nothing. On 20 walls of `rac_advanced` that notch is all that's wrong now, and on 18 more it comes with a wrong end.

## 3. An end that the wall's own record joins to nothing

RE-556 gives a wall its own record's line where the partition data's copies disagree. Its joins still came from the join lists there, and these can be an older copy's.

On the twelve files 20 ends have a join list that names a partner while the wall's own record lists none at that end. Revit's body never stops where the list says. It stands at the line's end on 16, of which 15 are in Core Interior: rvt-rs shortened those by half a wall, and only their saved mesh put them back. So an end whose own record lists no wall isn't joined.

The other four are two walls in two versions each. 1660027 stops 1.05 ft before its line's end, and 1815837 0.84 ft, and nothing read so far says why. The list had cut them back by 0.19 and 0.15 ft. So 1660027 gets further in the office at permit, and in the other three versions neither wall's body changes.

This holds only where the record's list was read. On sixteen files, at least one of each release from 2015 to 2027, it's read on every wall, and a building has the same number of such ends in each of its saves: `rac_advanced` 27 of 360 in 2019, 2023, 2024 and 2026.

## 4. The footprint area

`GrossFootprintArea` is a one-layer wall's length times its thickness (RE-292), and the rule took only a wall drawn as its record's box. Since RE-556 some are drawn from their own line, as the same block, and lost it: six of the BIM4LCA housings' walls and six of Core Interior's. They have it again, and so do 23 more walls that are drawn from their line. On the eight BIM4LCA models 335 walls have it, where 306 had and 312 in v0.30.0. All 335 are Revit's. Core Interior's Revit export has no quantities.

## 5. What is left

- **A T joint at an angle** still counts as before (`angled_tee_edges`). None of the 91 ends is one.
- **1,012 walls of the BIM4LCA models have a `GrossFootprintArea` in Revit's export only.** Why rvt-rs leaves each out wasn't counted.
- **The T joints that still aren't right:** 91 of the timber office's 334 as built, 76 of Snowdon Towers' 398 and 33 of the concrete office's 271. Their other ends and causes weren't looked at.
- T joints with two walls, one on the other (RE-556 §8).

## Reproduce

```bash
cargo run --profile ci -p rvt-probes --example probe_re521_layer_corners -- MODEL.rvt > walls.jsonl
python3 tools/re/wall_layer_corners_vs_ifc.py walls.jsonl revit.ifc rvt-rs.ifc
```
