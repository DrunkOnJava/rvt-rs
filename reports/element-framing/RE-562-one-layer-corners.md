# RE-562: a one-layer wall takes part in a corner, and a drawn line doesn't

**Date:** 2026-12-23
**Issues:** #1194, #408 (walls); follows RE-521 (corners of layered walls) and RE-556 (a wall's own record)
**Artefacts:** Autodesk's `rac_advanced` (2026) and `rac_basic` (2024), Snowdon Towers (2024), and the BIM4LCA housing and office. The exports of Autodesk's samples and Snowdon Towers are local only
**Probe:** `probes/examples/probe_re521_layer_corners.rs`. **Scorer:** `tools/re/wall_layer_corners_vs_ifc.py`
**Status:** Positive. CORNERSTATUS

## 1. A corner with a wall of one layer

Where a layered wall and a wall of one layer make a corner, rvt-rs ended every layer of the first at the other's near face. In Revit's body the finish on the outside of the corner goes on, across the end of the other wall to its far face. The core and the inner finish stop at the near face.

Two walls show it, how far each layer reaches past the other wall's near face, in feet:

| wall | its layers, outside first | the other wall | outer finish | core | inner finish |
|---|---|---|---:|---:|---:|
| `rac_advanced` 154427 | 0.328, 0.623, 0.043 | 154279, 0.656 thick | 0.656 | 0 | 0 |
| BIM4LCA housing 1445920 | 0.043, 0.216, 0.043 | 1445916, 0.656 thick | 0.656 | 0 | 0 |

That's what RE-521's rule gives for two layered walls if the other wall is taken as all core. The rule asked both walls to have several layers and left these corners alone. Now only the wall whose ends are read needs them.

## 2. A drawn line in a wall's join

A wall's record lists the walls in the join at each of its ends. On `rac_advanced` 32 of those lists name a `CurveElem` too: a drawn line, such as a room separation or an area boundary, that ends at the same joint. rvt-rs knows no direction for it as for a wall, so it took the whole join as unreadable, and the end stayed where the record's box or an older join list put it.

A line has no part in how walls end. It's left out of the list now, and the rule reads what's left. Where only the wall itself is left, its end is free.

ENDSTABLE562

## 3. Whole walls

WALLS562

## 4. What is left

- **A curtain wall in the join.** It still makes the join unreadable: 16 ends on `rac_advanced`, of which 4 are Revit's today.
- Corners where three walls or more meet in other ways than RE-521 §5 reads.

## Reproduce

```bash
cargo run --profile ci -p rvt-probes --example probe_re521_layer_corners -- MODEL.rvt > corners.jsonl
python3 tools/re/wall_layer_corners_vs_ifc.py corners.jsonl revit.ifc rvt-rs.ifc
```
