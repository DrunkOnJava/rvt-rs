# RE-554: how far the opening of an embedded curtain wall reaches

**Date:** 2026-12-22
**Issues:** #1165 (openings that nothing fills), W6; follows RE-321, RE-335 and RE-338 (the curtain walls cut in a wall, and the rule this replaces)
**Artefacts:** BIM4LCA's four office buildings (Revit 2024, CC BY-SA 4.0) with their own exports; Autodesk's `rac_basic` 2024 and `rac_advanced` 2026, and Snowdon Towers Architectural 2024, each held to an export that's kept local
**Probe:** `probes/examples/probe_re554_curtain_wall_ends.rs`, counts only. **Scorer:** `tools/re/unfilled_openings_vs_ifc.py`
**Status:** STATUS

## 1. What was missing

A curtain wall embedded in a wall cuts an opening in it, and Revit's export writes that opening with the curtain wall's Tag. RE-338 wrote it only where the curtain wall lies at least half a foot inside its wall and no other wall touches it. Elsewhere Revit's opening is shorter than the curtain wall's record box, and nothing said by how much. So of the 294 on the four offices rvt-rs wrote 85, and the other walls were drawn as if they had no window in them.

## 2. Two candidates

RE-338 compared the opening with the record's box. That box isn't where the curtain wall ends. Two things are:

- **its location line** (`VWallDriver.m_pCrv`, a `GLine` from `m_endParams[0]` to `[1]`),
- **its own panels and mullions,** as far as they reach along the wall.

At each end of each opening one of them is Revit's within 0.01 ft, and where the two agree, to five decimals of a foot:

| at the end of the curtain wall | ends | Revit's opening ends at |
|---|---:|---|
| the two agree | 527 | both |
| a mullion stands there, and the line runs past it | 97 | the mullion |
| a mullion stands there, past the line | 7 | the line |
| glass or a rail ends there | 9 | the line |

Those are the ends of all 320 openings that Revit's exports of six files have in walls. Four of the files are one building in four states, so its curtain walls count up to four times: the last two rows are four and five different curtain walls, all in that building. The other two files, `rac_basic` and Snowdon Towers, played no part in finding this. They have the first two rows only. In the second row the curtain wall meets another wall. It's cut back there, by half that wall's thickness on most, and its line isn't. In the third a mullion is set outside the line, by 5 to 60 mm.

COUNTS

## 3. The rule

At each end of the curtain wall:

1. where a mullion stands upright at the end of its parts, the nearer of the mullion and the line;
2. where none does, the line.

Up, the opening is the box of the curtain wall's record, also where that passes the top or the base of the wall it's in. A top rail can stand past it, by 15 mm in `rac_advanced`. Across, it's the wall's thickness and half a foot past each face, as in RE-338.

A wall's record can also mirror the cut that a curtain wall makes in the wall beside it (`WallShadowCutoutGStep`, RE-398). Revit's exports write an opening for those too: on the office the same one, and on Snowdon Towers one of another shape and 0.53 ft higher. Both lie past the end of the wall they're in, so they cut nothing. rvt-rs doesn't write them, and counts them.

RE-338's half foot at the wall's end and its test for other walls nearby are gone.

## 4. What it gives

RESULTS

## 5. What is left

LEFT
