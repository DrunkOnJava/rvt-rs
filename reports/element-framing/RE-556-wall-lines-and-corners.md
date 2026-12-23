# RE-556: a wall's line from its own record, which walls meet at a corner, and an end by height

**Date:** 2026-12-22
**Issues:** #1194, #408 (walls); follows RE-216 (data kept in several copies), RE-70 and RE-73 (corners and T joints), RE-322 (the record's join order), RE-488 (an end left flat) and RE-521 (layered corners)
**Artefacts:** the eight large BIM4LCA models (Revit 2024, CC BY-SA 4.0, `research/bim4lca-measure.tsv`). They're two buildings, one of housing and one of offices, each in concrete and in timber, at permit and as built. Also Core Interior (Revit 2024, MIT) and Autodesk's Snowdon Towers Architectural sample saved by Revit 2024 (local only). For §6 also puzzbobb's 24 small models (Revit 2025), RE1 Architecture (Revit 2025, MIT), and Autodesk's `rac_advanced` (saved by Revit 2026), `rac_basic`, `rme_basic` and `rst_basic` (2024), whose exports are local only
**Reference exports:** Revit's own IFC4 export of each
**Probe:** `probes/examples/probe_re521_layer_corners.rs`. **Scorer:** `tools/re/wall_layer_corners_vs_ifc.py`
**Status:** positive

## 1. A wall whose data copies disagree

A file that was saved many times can keep an element's data in more than one partition, and the copies can differ (RE-216). rvt-rs dropped such a wall's line. It then drew the wall as its record's box, without layers and with no joint at either end, and at every corner it stood in the other wall lost its joint too.

On the eight BIM4LCA models that was 478 of 3,829 walls, and 285 of them were wrong. They're most of what was wrong on the two files with the most copies, the concrete housing as built (144) and the timber office at permit (177).

**The wall's own record has the line.** Its location curve is in the record that Revit routes to, which is the current copy. rvt-rs already took the wall's exterior side from there when the copies disagreed. Now it takes the line too.

## 2. Which walls meet at a corner

The record of a wall lists, for each end, the walls joined there. A corner of an outside wall often lists more than the two that make it:

- **Walls of the storeys above and below.** They share no height with this one.
- **A partition that stops at the corner from inside.** Its line ends beside the corner point, at the face of the wall or on its core.

Revit's bodies pass over both. The two walls whose lines end at the corner, at the same height, make it alone. Before, rvt-rs read such a corner only where the record listed exactly two walls.

**A layered wall that is listed before the two does take part,** though its line ends beside them. Two ends of the timber office nest with such a wall and not with the one whose line ends at the corner (2599119 with 2000502, 3481192 with 3481263). rvt-rs leaves those ends as they were.

**The first in the list runs through** (RE-521), as at a corner of two. rvt-rs now asks the record first. It used to ask the join lists of the partition data (RE-70) and the record only where they were silent, but those lists can be an older copy's. On Snowdon Towers the two agree on all 657 ends that both decide.

## 3. A mitre

Where the record's join type is 1, the two walls meet at a mitre (RE-322). rvt-rs read that for walls of one layer. On layered walls of the same layers it's the same line, from the corner where the outer faces meet to the one where the inner faces meet, and every layer ends on it. A layer whose middle lies `y` from the wall's centre towards the outside reaches `y` past the joint.

Example: wall 1346787 of the concrete housing as built, against 1346792. Its five layers end 0.664, 0.361, 0.230, -0.107 and -0.640 ft past the joint in Revit's body, which are the distances of their middles.

## 4. A T joint that isn't alone

An end that lies on another wall's line is a T joint (RE-73). Two things hid some:

- **Two walls' lines run through the point.** The record names the one this wall stops at.
- **A second partition meets the same wall from its far side,** so two ends meet at one point and looked like a corner. Where the record says that this end meets one wall's middle, it's a T joint.

**Its layers run into the other wall only beside it.** rvt-rs had them run in over the wall's whole height. Where the wall goes on above or below the one it meets, Revit's end is flat there, at that wall's near face: 62 of the 66 such ends on the eight BIM4LCA models. At the other four a second wall stands on the first, and the end follows whichever stands at a height (1542256 on 2305875).

## 5. An end whose join leaves a wall out

At some ends the wall's own step (`JoinEndGStep`) names a wall it leaves out (`m_omittedTarget`). RE-488 found those ends flat, except where the wall is joined to a roof or floor. It couldn't say why one of them, 1550779 of the concrete housing, isn't.

**The end depends on which walls stand at a height.** 1550779's end is flat from its base to 199.29 ft and layered from there to its top at 200.56. The partition in that corner, 1550879, ends at 199.26. At permit, 1347017 is layered from 160.20 to 160.98 ft, flat to 169.56 and layered again to 170.60. Its partition stands from 160.99 to 169.62.

The step says which walls count. It lists the walls whose bodies it joins (`m_geomJoined`) and an index into that list (`m_weakIdx`). The ones before the index are the strong ones, and the end is flat over their height. In 1550779's list only the partition is strong. In 1437589's a wall of the same height is too, and that end is flat to the top.

At each height:

1. **Two layered walls alone, and no strong one:** they end layer by layer, as at any corner (RE-521).
2. **More of them:** the end is flat, at the near face of the first wall across it that the record lists before this one.
3. **None of those, but a strong one across it:** the end is flat at that one's near face. Wall 796396 of Snowdon Towers lists only 684173, which it leaves out and which goes on from it. It stops at 1299759, which only its step names.
4. **Only a wall that continues this one:** it ends at the joint.
5. **None:** it goes on flat, as next to it.

3481436 of the timber office shows the second and the fourth. It stops at the near face of 3481534, 0.289 ft short of the joint, up to that wall's top at 230.62 ft. Above it, beside 3481535 which continues it, it ends at the joint.

**A roof or floor joined to the wall changes nothing.** On the eight models 343 layered ends leave a wall out. 273 are Revit's at every height read, and 48 more are only cut shorter, by an element the wall's record names. 21 are shorter with nothing read that says why, and one is wrong (1509698 of the timber housing at permit). On Snowdon Towers it's 127 of 141, with 7 cut shorter, 6 wrong and one not seen.

**An end that leaves none out but joins a strong wall** at a corner is read the same way. All 14 on the BIM4LCA models are Revit's. On Snowdon Towers 4 of 12 are, 3 are cut shorter and 5 are wrong, as they were before.

**Curtain walls in the list don't count.** They're drawn as their own panels and mullions, and end no wall.

**A floor covers such a wall where it covers what stands over its underside.** Above the wall it makes a corner with, this one has no layer that sticks out. rvt-rs held the floor to the outline of the wall's tallest stretch, where one does, and left a post of 0.05 by 0.05 ft standing on 796396 of Snowdon Towers. This rests on that one wall.

## 6. Against Revit's bodies

The rule alone, worked out by the scorer from the probe's data: each layer's end at five heights of what the two walls share, within 0.002 ft. `cut` is an end that is the rule's at one height or more and shorter at the others, where a slab, a beam or an opening also cuts the wall. `rvt-rs right` is its own export, with columns and openings taken out.

| model | corners | right | cut | wrong | rvt-rs right | mitres | right | cut | wrong |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| BIM4LCA housing, concrete, as built | 179 | 135 | 26 | 18 | 133 | 30 | 10 | 19 | 1 |
| BIM4LCA housing, concrete, at permit | 200 | 158 | 29 | 13 | 156 | 0 | 0 | 0 | 0 |
| BIM4LCA housing, timber, as built | 269 | 198 | 51 | 20 | 203 | 16 | 12 | 4 | 0 |
| BIM4LCA housing, timber, at permit | 223 | 173 | 36 | 14 | 178 | 16 | 12 | 4 | 0 |
| BIM4LCA office, concrete, as built | 211 | 149 | 45 | 17 | 163 | 0 | 0 | 0 | 0 |
| BIM4LCA office, concrete, at permit | 192 | 129 | 41 | 22 | 143 | 0 | 0 | 0 | 0 |
| BIM4LCA office, timber, as built | 389 | 268 | 56 | 65 | 310 | 0 | 0 | 0 | 0 |
| BIM4LCA office, timber, at permit | 389 | 265 | 57 | 67 | 308 | 0 | 0 | 0 | 0 |
| Snowdon Towers Architectural (local only) | 835 | 800 | 14 | 21 | 784 | 0 | 0 | 0 | 0 |
| **all** | **2,887** | **2,275** | **355** | **257** | **2,378** | **62** | **34** | **27** | **1** |

Of the 253 ends the scorer lists as wrong, 137 are in walls that a column, a floor or another element cuts as well. In 51 of those both walls stop short of the corner, because a column stands in it (RE-522). 23 more end flat at the other wall's near face with nothing in the record that says so yet.

Each whole wall, by its net volume (0.1 %) and its box (2 mm). "Before" is with RE-521 and without this:

| model | walls without a line | with Revit's body before | now | nearer | further | of |
|---|---:|---:|---:|---:|---:|---:|
| BIM4LCA housing, concrete, as built | 144 | 239 | 268 | 56 | 13 | 369 |
| BIM4LCA housing, concrete, at permit | 8 | 262 | 278 | 11 | 0 | 345 |
| BIM4LCA housing, timber, as built | 62 | 203 | 245 | 42 | 13 | 367 |
| BIM4LCA housing, timber, at permit | 5 | 207 | 234 | 31 | 5 | 355 |
| BIM4LCA office, concrete, as built | 5 | 526 | 545 | 2 | 1 | 607 |
| BIM4LCA office, concrete, at permit | 70 | 492 | 513 | 6 | 2 | 589 |
| BIM4LCA office, timber, as built | 7 | 408 | 447 | 17 | 15 | 611 |
| BIM4LCA office, timber, at permit | 177 | 335 | 436 | 39 | 17 | 586 |
| **all** | **478** | **2,672** | **2,966** | **204** | **66** | **3,829** |

No wall that had Revit's body as a whole loses it. Of the 774 single ends that move, 580 are Revit's now, 154 are nearer, 21 are further, 4 are as far as before, and 15 had been Revit's and aren't any more. Those 15 are in walls that were wrong elsewhere.

**These are two buildings, and not eight.** Most walls are in several versions of the same building: the 3,829 are 1,183 different ElementIds. Counted once, and only where it's right in every version it's in:

| building | different walls | right in v0.30.0 | now |
|---|---:|---:|---:|
| housing, four versions | 406 | 206 (51 %) | 247 (61 %) |
| office, four versions | 777 | 418 (54 %) | 564 (73 %) |

**Where the rules come from.** Sections 1 to 4 are from the housing as built and the timber office at permit, and section 5 from the housings and the timber office as built. Snowdon Towers corrected section 5: the first version made seven of its walls wrong that had been right, all at ends with a strong wall that their list doesn't have. So these files are what the rules were made on, and not a test of them. Snowdon Towers now has 727 of its 1,078 walls right where it had 682, with 31 nearer, 8 further and none lost. 

**Quantities.** On the BIM4LCA models `Length` equals Revit's on 407 walls, 361 before, and on the concrete housing as built `Height` on 278, 277 before. None differs. `GrossFootprintArea` falls from 106 to 100, on the two housings as built (1391850, 1724566, 1724612, 1724649, 1724359 and 2346498), and six of Core Interior's walls lose theirs, which Revit's export of that file can't confirm. The housings' six have one layer and were drawn as their record's box. They're drawn from their own line now, to the same shape, and the rule for the footprint (RE-292) only takes the box. Core Interior's were shortened by an older join list, and their saved mesh puts the ends back, as an outline the rule doesn't take. RE-559 mends both.

**Projects that no rule here was made on,** v0.30.0 against this and RE-521 together, each by the export its own Revit version wrote:

| project | walls | right in v0.30.0 | now | nearer | further |
|---|---:|---:|---:|---:|---:|
| Autodesk's `rac_advanced`, 2026 | 146 | 56 | 71 | 12 | 8 |
| Autodesk's `rme_basic`, 2024 | 133 | 120 | 120 | 0 | 0 |
| Autodesk's `rac_basic`, 2024 | 47 | 23 | 23 | 10 | 2 |
| Autodesk's `rst_basic`, 2024 | 9 | 5 | 5 | 0 | 0 |
| **four projects** | **335** | **204 (61 %)** | **219 (65 %)** | **22** | **10** |
| Core Interior, 2024, one-layer walls | 360 | 360 | 360 | 0 | 0 |
| puzzbobb's 24 small models, 2025 | 138 | 138 | 138 | 0 | 0 |

The gain is much smaller there: 4 points, where the two buildings gain 11 by the same count. None is lost. RE1 Architecture isn't in the table: its export is a CoordinationView, which writes every layered wall as one box, so no layered end can equal it. By the scorer for such exports, `wall_ends_cv_vs_ifc`, all 14 of its wall ends are right, as before.

**Held-out models,** scored as counts in the full measurement. On the largest, bimwhale's advanced project (Revit 2021), 140 of 381 walls have Revit's body, where 129 had, and 240 of 390 have both ends right, where 226 had. The held-out office has both ends right on 7 of 9, where it was 6, in each of its saves from 2024 to 2027. The flowbim.ee house (Revit 2026) is a CoordinationView export too. The measurement's general count of walls with both ends right falls there from 25 to 21 of 59, since it holds layers to a box; by the scorer for such exports 93 of its 118 wall ends are right, before and after. On no held-out model do fewer walls have Revit's body.

What the open projects show:

- **The corner rule holds on them.** `rac_advanced` and `rac_basic` have 107 corners it reads: 89 are Revit's, 15 are only cut shorter and 3 are wrong. None of them is an end of section 5, so that one has no independent test yet.
- **Of the ten that get further, nine have the ends that moved right now,** and are wrong for something else that had hidden the error of the end: a notch in four (below), the lowest 0.125 ft of three of the four layers, which Revit takes away, in three, a corner of four walls in one, and in one something else than its ends, not looked into. Two of the four with a notch (152271 and 153506) also have their other end wrong. The tenth is a mistake of section 4: 425745 of `rac_basic` stops at two walls, one on the other, and only the upper one's line runs through the point. Below that one it's flat, and Revit runs its core 0.03 ft further into the lower one, which the end's step names.
- **What's still wrong there,** on the 99 walls of `rac_advanced` and `rac_basic` that aren't Revit's: an end on 59. On `rac_advanced` most of those are T joints of a wall with two boards on one side: rvt-rs stops both at the other wall's face, and Revit runs the inner one past that wall's outer board, on 63 of its 114 T joints.
- **The notch is in Revit 2026's exports.** On 38 walls of `rac_advanced` the layers of a wall that stops there leave a notch in the finish, and on 13 it's all that's wrong. The same save of `rac_basic` has it at 27 of 30 such joints in Revit 2026's export and at 1 of 30 in Revit 2024's, and Snowdon Towers' at 274 of 369 and at 9 of 369. Two more exports by Revit 2024 agree: 15 of 137 on the timber office as built, none of 10 on the concrete one. Whether that's the exporter's or Revit 2026's own geometry isn't known. Where the two disagree rvt-rs adds nothing, so the finish stays whole, as Revit 2024 writes it.

## 7. What rvt-rs does

- `partition_schema_mvp/walls.rs`: a wall whose partition data gives no line and no arc takes its record's.
- `element_record_wall_joins::butt_joins`: `listed_first` counts only the walls that end at the corner at this wall's height, and comes before the join lists. `tee_join` takes the wall the record names.
- `element_record_wall_joins::corner_joins`: a mitre of layered walls, `CornerEnd::Mitre` with two reaches a layer.
- `element_record_wall_joins::left_out_ends`: section 5, for layered walls. `NativeWall::strong` has the strong walls of each end's step, and `NativeEnds::omitted` the wall it leaves out.
- `ifc::export_content::wall_tops`: a floor is held to each outline the wall has over its underside.
- **An end that changes with height is a list of stretches** (`EndStretch`), each with its heights and how far every layer reaches, also at the corners of RE-521 and at T joints. `ifc::export_content::wall_corner_bands` draws the wall as pieces standing on each other.

## 8. What is left

- ~~The footprint area of a one-layer wall drawn from its line~~ and ~~two layers of one function at a T joint~~ (§6): done in [RE-559](RE-559-t-joint-layers.md).
- **T joints with two walls, one on the other,** where the lower one's line doesn't run through the point (§6).
- **A strong wall that goes on from the end,** where the list has another across it. Three ends of Snowdon Towers go on to the joint there (734799, 751526, 889286), and the same case stops short on the BIM4LCA buildings. Nothing read so far tells the two apart.
- **Openings that aren't boxes.** About 21 walls of the concrete housing are wrong only because a window's or door's opening has a sloped sill or a step, and rvt-rs cuts its box.
- **Corners of three layered walls whose step leaves none out,** and mitres of walls with different layers.
- **Other corners whose list names a curtain wall.** rvt-rs reads none of them yet. Passing the curtain wall over is right on most, not all.
- **Walls joined to a roof or cut by an element that isn't a wall** keep the end they had at a mitre (RE-322). (Not since RE-575.)

## Reproduce

```bash
cargo run --profile ci -p rvt-probes --example probe_re521_layer_corners -- MODEL.rvt > walls.jsonl
python3 tools/re/wall_layer_corners_vs_ifc.py walls.jsonl revit.ifc rvt-rs.ifc
```
