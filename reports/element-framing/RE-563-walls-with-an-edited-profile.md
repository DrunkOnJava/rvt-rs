# RE-563: a wall with an edited profile has its line and its joins in its own record

**Date:** 2026-12-23
**Issues:** #1194, #408 (walls); follows RE-556 (a wall's own record) and RE-360 (a line's previous place)
**Artefacts:** Snowdon Towers Architectural (2024), Autodesk's `rac_basic` (2024) and the BIM4LCA office. Revit's exports of the first two are local only
**Probe:** `probes/examples/probe_re521_layer_corners.rs`. **Scorer:** `tools/re/wall_layer_corners_vs_ifc.py`
**Status:** Positive, in part. The record is read for the walls beside such a wall, for its T joints and for its free ends. Its own ends at a corner stay as they were

## 1. What wasn't read

A wall's own record says where its line runs, what is joined at each end and how thick its core is. rvt-rs read it only where the record holds one curve, or a second that's the line's previous place (RE-360). A wall whose elevation profile was edited holds the lines of that profile too, so its record gave nothing: 9 walls of Snowdon Towers, 8 of 47 in `rac_basic`, and 9 to 11 in each version of the BIM4LCA office.

The record names its location line among them (`VWallDriver.m_pCrv`), and that's the one now, however many there are. It makes the special case for a previous place unnecessary.

Such a wall builds its body from the outline (`ExtrusionGStep`, where another has `BaseWallGStep`), which is how it's known.

## 2. What it's read for

- **The walls beside it.** Their corners need its core and its line. 1302653 of Snowdon Towers meets 1263678, which has an edited profile, and is Revit's in every layer now.
- **Its T joints and its free ends,** as for any wall. 1475387 meets the middle of 736143.
- **Not its own ends at a corner of two walls.** Read by RE-521's rule four of the six on Snowdon Towers are right. The other two are both ends of 736143, which Revit leaves plain (RE-562, section 6), and on `rac_basic` two ends of 530178 that were right would be wrong. Nothing in the record tells these walls from the others. So those ends stay as they are without the record: walls of one layer pattern, base and top are read rank for rank, and the rest ends flat. That leaves out walls 845266 and 977133 of `rac_basic` and 1429569 of the office, which would be Revit's as a whole.

RE-562's table has what both do together.
