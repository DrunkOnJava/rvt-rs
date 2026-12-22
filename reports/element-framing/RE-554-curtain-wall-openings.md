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

RE-338's half foot at the wall's end and its test for other walls nearby are gone. So is its second reading of the curtain wall's record, which missed the layout most records of Snowdon Towers have (RE-30): none of that project's was written. The box now comes from the record that the curtain wall itself is exported from.

**A wall that runs along no axis** gets this opening too, since nothing in the rule asks for one. The other openings of such a wall are still left out.

**A mirrored cut.** A wall's record can mirror the cut that a curtain wall makes in the wall beside it (`WallShadowCutoutGStep`, RE-398). Revit's exports write the same opening for it, also where the curtain wall stands beside this wall and not in it, and so does rvt-rs. The one exception is in a turned wall of Snowdon Towers, where Revit's has another shape and stands 0.53 ft higher, so in a turned wall it's left out.

**An outline that isn't a rectangle.** Revit's opening follows the curtain wall's outline, and the curtain wall's own record says when that isn't a rectangle. On the seven files 319 of the 323 openings are one, and the curtain walls of all 319 have only these steps in their records: `BaseWallGStep`, `CGridDivideFaceGStep`, `CWallGridFaceGStep`, `JoinEndGStep`, `VCWSplitFaceGStep`, `VerticalExtensionOfLayersGStep`, `WallJoinTweakGStep` and `WallRefPlanesGStep`. The other four are on Snowdon Towers:

- one curtain wall has three doors cut out of itself (`WallCutoutGStep`), and Revit's opening leaves their places out;
- one is joined to a roof (`JoinToRoofGStep`), and its foot slopes, in two walls;
- the mirrored cut above.

So a curtain wall with any other step is left out and counted (`curtain_wall_outline_not_a_rectangle`). That covers an edited profile too: such a wall has an `ExtrusionGStep` in place of `BaseWallGStep`, as Core Interior's wall 55840 has. None of these curtain walls is one.

**One curtain wall, two walls.** The records of two walls can embed the same curtain wall. On the timber office two curtain walls stand in two walls each, and Revit's exports have the opening in both. On Snowdon Towers one stands in a wall and dips 0.39 ft into the foundation wall under it, and Revit's has the opening in the first only. That's the one with the sloping foot, so rvt-rs writes it in neither. A curtain wall with a level foot that Revit leaves out of a second wall is in none of the seven files.

## 4. What it gives

| | Revit's openings | written before | written now | walls that become Revit's |
|---|---:|---:|---:|---:|
| BIM4LCA office as built | 70 | 27 | 70 | 24 |
| BIM4LCA office at permit | 72 | 13 | 72 | 23 |
| BIM4LCA timber office as built | 77 | 29 | 77 | 9 |
| BIM4LCA timber office at permit | 75 | 16 | 75 | 9 |
| `rac_basic` 2024 (local only) | 4 | 0 | 4 | 0 |
| `rac_advanced` 2026 (local only) | 3 | 0 | 3 | 0 |
| Snowdon Towers Architectural 2024 (local only) | 22 | 0 | 18 | 6 |
| all | 323 | 85 | 319 | 71 |

Each of the 319 has Revit's box within 0.01 ft and its volume within 0.01 %, and Revit's GlobalId and name (`unfilled_openings_vs_ifc.py`). A wall counts as Revit's where its net volume is within 0.1 % and its box within 2 mm. No wall of the seven files that was Revit's stops being so.

FULLMEASURE

One wall of the timber office at permit, 2495621, only looks worse. Revit writes its body in ten pieces, already cut, with the openings beside them, and IfcOpenShell fails to cut those again. The ten pieces hold 178.3 ft³. rvt-rs's wall is 182.8 ft³ now and was 430.3.

## 5. What is left

- **Three curtain walls of the office** have an opening that Revit's export of that file leaves out, and its export of the building's other state has. They're written, and counted apart (RE-338 §6).
- **A curtain wall in a wall that rvt-rs draws in several pieces,** or that has an arc for its line. None of the seven files has one.
- **The other openings of a turned wall.**
- **The two curtain walls of Snowdon Towers whose outline isn't a rectangle.** Both can be read: the doors' cuts are those of any door in a wall, and the slope is the roof's.
