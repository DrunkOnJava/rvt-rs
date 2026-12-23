# RE-554: how far the opening of an embedded curtain wall reaches

**Date:** 2026-12-22
**Issues:** #1165 (openings that nothing fills), W6; follows RE-321, RE-335 and RE-338 (the curtain walls cut in a wall, and the rule this replaces)
**Artefacts:** BIM4LCA's four office buildings (Revit 2024, CC BY-SA 4.0) with their own exports; Autodesk's `rac_basic` 2024 and `rac_advanced` 2026, and Snowdon Towers Architectural 2024, each held to an export that's kept local
**Probe:** `probes/examples/probe_re554_curtain_wall_ends.rs`, counts only. **Scorer:** `tools/re/unfilled_openings_vs_ifc.py`
**Status:** positive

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

The probe counts them on every public file and sample that Measure exports (102 files, 414 embedded curtain walls): 547 ends agree, 205 end at a mullion before the line, 7 at one past it, and 61 at glass or a rail. Eight ends belong to four curtain walls with no part drawn.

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

**A wall of one layer with a curtain wall left out.** rvt-rs draws a wall of one layer from the mesh Revit saved for it where nothing is written in it (RE-520), and that mesh has every cut. So where one of its curtain walls is left out and it holds nothing else, the mesh becomes the wall's body and the openings of the others go (`curtain_wall_in_a_wall_drawn_from_its_mesh`), on Revit 2023 to 2027. With `--no-saved-meshes`, or where the mesh isn't whole, they stay. That wall is then Revit's, cuts and all. RE-520 kept walls with a curtain wall away from their mesh on 2024 and later, which isn't needed any more.

**One curtain wall, two walls.** The records of two walls can embed the same curtain wall. On the timber office two curtain walls stand in two walls each, and Revit's exports have the opening in both. On Snowdon Towers one stands in a wall and dips 0.39 ft into the foundation wall under it, and Revit's has the opening in the first only. That's the one with the sloping foot, so rvt-rs writes it in neither. A curtain wall with a level foot that Revit leaves out of a second wall is in none of the seven files.

## 4. What it gives

| | Revit's openings | written before | written now |
|---|---:|---:|---:|
| BIM4LCA office as built | 70 | 27 | 70 |
| BIM4LCA office at permit | 72 | 13 | 72 |
| BIM4LCA timber office as built | 77 | 29 | 77 |
| BIM4LCA timber office at permit | 75 | 16 | 75 |
| `rac_basic` 2024 (local only) | 4 | 0 | 4 |
| `rac_advanced` 2026 (local only) | 3 | 0 | 3 |
| Snowdon Towers Architectural 2024 (local only) | 22 | 0 | 18 |
| all | 323 | 85 | 319 |

Each of the 319 has Revit's box within 0.01 ft and its volume within 0.01 %, and Revit's GlobalId and name (`unfilled_openings_vs_ifc.py`).

The walls follow. On the four offices 59 more have Revit's body (`bodies_by_class_vs_ifc.py`), and 7 more on Snowdon Towers. With the opening known, a wall's quantities are too: 1,001 more of Revit's quantities on the four offices are written and equal, and 418 more properties, with none different.

**Two files that played no part.** `rme_basic` and `rme_advanced` 2024 (local only) each have three embedded curtain walls. Revit's opening is a full rectangle for one of them. It fills 80 % and 90 % of its box for the two that are joined to a roof, as the rule expects. Their two walls are of one layer, so they're drawn from their mesh, and all four are Revit's now, where they were 3 % and 7 % too big.

**Revit 2015 to 2023.** Two exports by an older Revit are at hand, and neither gives an opening a Tag, so they're compared by place. Revit 2018's IFC4 export of `rac_basic` (local only) has its walls open at all four places, and two of the four are written as openings too, at 0.0000 ft from rvt-rs's. On BIMSpeed's Vitoria (Revit 2018, IFC2X3) Revit's wall is open where the one opening goes.

Other older saves are held to the 2024 one. `rac_basic` 2015, 2018 and 2023 and `rac_advanced` 2019 and 2023 have the same openings as their 2024 saves, with the same size, place and GlobalId. One of `rac_advanced` 2019 stands 0.08 ft aside, and so do its wall and its panels: the project was edited. The probe counts the same kinds of end on every save of the four samples, 2015 to 2027.

[Measure run 51175503918](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51175503918), `7b6ba66ff` against `main`: 45 of the exports move, on saves of every release from 2015 to 2027, with no new schema or rule finding. The cuts by a curtain wall that are left out fall from 371 to 47 over all models: 33 with another outline, 9 in a wall drawn from its mesh, 4 with no part drawn and 1 in a wall that isn't framed. The same-project gate holds the openings of Autodesk's 2026 and 2027 saves to the 2025 ones, 14 by curtain walls among them, and all agree. On the office as built the one opening that Revit's export leaves out adds two values Revit doesn't write, its two `Reference`s.

One wall of the timber office at permit, 2495621, only looks worse. Revit writes its body in ten pieces, already cut, with the openings beside them, and IfcOpenShell fails to cut those again. The ten pieces hold 178.3 ft³. rvt-rs's wall is 182.8 ft³ now and was 430.3.

## 5. What is left

- **Three curtain walls of the office** have an opening that Revit's export of that file leaves out, and its export of the building's other state has. They're written, and counted apart (RE-338 §6). Revit cuts the wall there all the same: with the new one, 2295010's, its wall has Revit's body.
- **A curtain wall in a wall that rvt-rs draws in several pieces,** or that has an arc for its line. None of the seven files has one.
- **The other openings of a turned wall.**
- **Wall 2177158 of three offices** is 0.19 ft short at one end, as before. Its curtain wall now takes all of what stands beside it, so the wall starts 8.2 ft up, where Revit's keeps a strip of 0.19 ft down to the floor.
- **The two curtain walls of Snowdon Towers whose outline isn't a rectangle.** Both can be read: the doors' cuts are those of any door in a wall, and the slope is the roof's.
