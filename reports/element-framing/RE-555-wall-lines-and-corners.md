# RE-555: a wall's line from its own record, and which walls meet at a corner

**Date:** 2026-12-22
**Issues:** #1194, #408 (walls); follows RE-216 (data kept in several copies), RE-70 and RE-73 (corners and T joints), RE-322 (the record's join order), RE-488 (an end left flat) and RE-521 (layered corners)
**Artefacts:** the eight large BIM4LCA models (Revit 2024, CC BY-SA 4.0, `research/bim4lca-measure.tsv`), Core Interior (Revit 2024, MIT) and Autodesk's Snowdon Towers Architectural sample saved by Revit 2024 (local only)
**Reference exports:** Revit's own IFC4 export of each
**Probe:** `probes/examples/probe_re521_layer_corners.rs`. **Scorer:** `tools/re/wall_layer_corners_vs_ifc.py`
**Status:** positive

## 1. A wall whose data copies disagree

A file that was saved many times can keep an element's data in more than one partition, and the copies can differ (RE-216). rvt-rs dropped such a wall's line. It then drew the wall as its record's box, without layers and with no joint at either end, and at every corner it stood in the other wall lost its joint too.

On the eight BIM4LCA buildings that was 478 of 3,829 walls, and 285 of them were wrong. They're most of what was wrong on the two files with the most copies, the concrete housing as built (144) and the timber office at permit (177).

**The wall's own record has the line.** Its location curve is in the record that Revit routes to, which is the current copy. rvt-rs already took the wall's exterior side from there when the copies disagreed. Now it takes the line too.

## 2. Which walls meet at a corner

The record of a wall lists, for each end, the walls joined there. A corner of an outside wall often lists more than the two that make it:

- **Walls of the storeys above and below.** They share no height with this one.
- **A partition that stops at the corner from inside.** Its line ends beside the corner point, at the face of the wall or on its core.

Revit's bodies pass over both. The two walls whose lines end at the corner, at the same height, make it alone. Before, rvt-rs read such a corner only where the record listed exactly two walls.

**The first in the list runs through** (RE-521), as at a corner of two. rvt-rs now asks the record first. It used to ask the join lists of the partition data (RE-70) and the record only where they were silent, but those lists can be an older copy's. On Snowdon Towers the two agree on all 657 ends that both decide.

## 3. A mitre

Where the record's join type is 1, the two walls meet at a mitre (RE-322). rvt-rs read that for walls of one layer. On layered walls of the same layers it's the same line, from the corner where the outer faces meet to the one where the inner faces meet, and every layer ends on it. A layer whose middle lies `y` from the wall's centre towards the outside reaches `y` past the joint.

Example: wall 1346787 of the concrete housing as built, against 1346792. Its five layers end 0.664, 0.361, 0.230, -0.107 and -0.640 ft past the joint in Revit's body, which are the distances of their middles.

## 4. A T joint that isn't alone

An end that lies on another wall's line is a T joint (RE-73). Two things hid some:

- **Two walls' lines run through the point.** The record names the one this wall stops at.
- **A second partition meets the same wall from its far side,** so two ends meet at one point and looked like a corner. Where the record says that this end meets one wall's middle, it's a T joint.

## 5. Against Revit's bodies

RULETABLE

Each whole wall, by its net volume (0.1 %) and its box (2 mm), before and after:

WALLTABLE

**No wall that had Revit's body loses it.** ENDSTABLE

The rules came from the housing as built and the timber office at permit. On the two files that played no part, Core Interior keeps all 360 of its walls right, and Snowdon Towers goes from 682 to 708 of 1,078, with 10 nearer, 9 further and none lost.

## 6. What rvt-rs does

- `partition_schema_mvp/walls.rs`: a wall whose partition data gives no line and no arc takes its record's.
- `element_record_wall_joins::butt_joins`: `listed_first` counts only the walls that end at the corner at this wall's height, and comes before the join lists. `tee_join` takes the wall the record names.
- `element_record_wall_joins::corner_joins`: a mitre of layered walls, `CornerEnd::Mitre` with two reaches a layer.

## 7. What is left

- **Openings that aren't boxes.** About 21 walls of the concrete housing are wrong only because a window's or door's opening has a sloped sill or a step, and rvt-rs cuts its box.
- **Corners of three layered walls,** and mitres of walls with different layers.
- **Walls joined to a roof or cut by an element that isn't a wall** keep the end they had at a mitre (RE-322).

## Reproduce

```bash
cargo run --profile ci -p rvt-probes --example probe_re521_layer_corners -- MODEL.rvt > walls.jsonl
python3 tools/re/wall_layer_corners_vs_ifc.py walls.jsonl revit.ifc rvt-rs.ifc
```
