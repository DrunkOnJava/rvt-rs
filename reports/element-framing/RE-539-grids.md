# RE-539: a storey's grid lines, from each line's own record

**Date:** 2026-12-22
**Issues:** none open; the largest thing every one of Revit's exports holds and rvt-rs's didn't
**Artefacts:** Autodesk's sample projects, as `research/autodesk-sample-projects.tsv` pins them: `rst_advanced` (2019 save), `rac_advanced` and `rme_advanced` (2024), and Snowdon Towers Structural and Plumbing (Revit 2024)
**Reference exports:** IFC4 exports that Autodesk's cloud Revit made of those files, kept local: Revit 2024's of `rst_advanced` and Plumbing, Revit 2026's of `rst_advanced` and the other three
**Probe:** `probes/examples/probe_native_records.rs --class Grid`
**Scorer:** `tools/re/grids_vs_ifc.py`, in every Measure run from now on
**Status:** positive. Every grid line is Revit's, on Revit's storeys, in every IFC4 export at hand; since 2026-12-25 curved ones too, on Revit 2024 to 2027 (§6)

## 1. What was missing

A building's grid lines are how everyone on site says where a thing is. Revit's IFC4 exports hold them, an `IfcGrid` on each storey. rvt-rs wrote none.

## 2. Where they are

A grid line is a `Grid` record. It holds its name (`m_text`, the text in the bubble) and the upright plane it stands in:

- `Plane.m_origin`, `m_xVec` and `m_yVec`, one of the two axes level and the other upright. On Snowdon Towers Structural 8 of the 15 have the second one level;
- `m_Envelope.m_corners`, how far the plane goes along each. The level extent is the line, the upright one how far down and up it reaches.

A curved grid line has a `CylSurf` in place of the plane.

## 3. What Revit writes

Revit has one grid line for a building's whole height. Its exporter gives each storey an `IfcGrid`, "Default Grid", with the lines whose height covers the storey's elevation. revit-ifc's `GridExporter` (CLEANROOM.md source 5, read and cited, not copied) puts lines of one direction in one set:

- two sets square to each other are a grid's U and V axes. Lines drawn the other way go at the end of their set, with `SameSense` false;
- what is left, or lines of three directions in all, makes a grid of U, V and W axes;
- a single direction makes no grid.

Which way a line runs decides the sets' order, and it isn't stored as such. It is the upright direction crossed with the plane's normal (`m_xVec` crossed with `m_yVec`). **Revit 2026 runs every line the other way to Revit 2024.** Its sets are the same and in the opposite order.

The grid's GlobalId is a hash of `IfcGrid:<name>:<direction>:<direction>:<storey's GlobalId>`, with each direction as Revit prints a point.

Worked out this way from the records alone, all 39 grids of the six exports come out whole: the storeys, the sets and their order, the 736 axes' names and lines, and the GlobalId.

## 4. What it gives

rvt-rs's export of each file held to Revit's by `tools/re/grids_vs_ifc.py`. A line is the same where both its ends are within 0.001 ft of Revit's, their height among the three measures.

| file | Revit's export by | grids | the same storey and axes | Revit's GlobalId | axes | the same line |
|---|---|---:|---:|---:|---:|---:|
| `rst_advanced` (2019) | Revit 2024 | 4 | 4 | 0 | 104 | 104 |
| Snowdon Towers Plumbing (2024, local only) | Revit 2024 | 11 | 11 | 11 | 165 | 165 |
| `rac_advanced` (2026) | Revit 2026 | 5 | 5 | 5 | 110 | 110 |
| `rac_advanced` (2024) | Revit 2026 | 5 | 5 | 0 | 110 | 110 |
| `rst_basic` (2024) | Revit 2024 | 0 | - | - | 0 | - |

The rule was worked out on those files. These had no part in it ([run](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51005749994)):

| file | Revit's export by | grids | the same storey and axes | Revit's GlobalId | axes | the same line |
|---|---|---:|---:|---:|---:|---:|
| Core Interior (2024) | Revit 2024 | 3 | 3 | 3 | 30 | 30 |
| BIM4LCA housing, concrete, 2 files (2024) | Revit 2024 | 8 each | 8 each | 8 each | 64 each | 64 each |
| BIM4LCA office, 4 files (2024) | Revit 2024 | 8 each | 8 each | 8 each | 172 each | 172 each |
| a held-out project (2023) | Revit 2026 | 2 | 2 | 0 | 8 | 8 |

Every other export of the run holds no grid, and rvt-rs writes none there, but for one project. Its two exports are IFC2X3 by Revit 2018 and hold no grid, though the file has nine grid lines across seven storeys. IFC2X3 exports are counted apart and take no value away, so rvt-rs writes them.

rvt-rs gives a grid the GlobalId Revit of the file's own release does. So the rows without one are exports by a newer Revit than the file's: Revit 2026 hashes the opposite directions, and a file of 2017 to 2022 has storeys whose own GlobalIds change when Revit 2024 opens it (RE-459).

No property value moves against Revit's in that run, the IFC4 schema check finds nothing, and it passes the gates between saves of one project.

## 5. What is left

- **Curved grid lines.** Done on 2026-12-25 (§6). `rst_advanced` has one, and Revit's export leaves it out, because no straight line runs through its centre.
- **Revit 2025.** Done on 2026-12-25 (§6).
- **Revit 2015 to 2023.** No export by one of them at hand holds a grid. A file of theirs is written as Revit 2024 would.
- **A file without storeys** has no grid, as in Revit's exports (`rst_basic`).
- **A line that runs against its set** is written as it is drawn, with `SameSense` false. Revit 2026 turns such a line round and still writes false, and since 2026-12-25 so does rvt-rs for its files.

## 6. 2026-12-25: arcs, Revit 2025, and two Levels at one elevation

#2547 has a project with two Levels at one elevation, whose grid lines rvt-rs gave to the wrong one. No export at hand had such a pair, or a curved grid line that Revit writes. So Revit was asked: an add-in of ours, run in Autodesk's cloud, made a project with both and exported it with Revit's own exporter, once each with Revit 24.3.60.12, 25.5.20.11, 26.5.0.14 and 27.2.0.39. The later three exported an earlier version of the project that Revit 2024 had made, too. The add-in also wrote down each line as Revit's API gives it. (All local.)

- **Two Levels at one elevation.** On all four the grids are on the Level with the higher ElementId, the one made later. The exporter puts a Level before those it already has at that elevation (revit-ifc, `LevelInfoCache`). rvt-rs took the first, and takes the last now.
- **An arc** stands in an upright `CylSurf`: a centre, a radius, two level axes from which its angle is counted, and the corners of its extent, an angle and a height each. In the API's words it runs the way that angle grows, drawn either way round, whichever of the four releases opens the file.
- **Arcs of one centre are a grid with the straight lines through that centre**, the arcs its U axes and the lines its V axes. Such a line is in no other grid of the storey. An arc without one is in no grid, and is counted (`grid_arc_without_line_through_centre`).
- **Height doesn't count.** The arc of one centre was drawn at 12 ft, with a line at 12 ft and another at 0 through it. Both are in its grid: the API has every grid line at height 0.
- **The GlobalId** hashes the centre in the place of the directions.
- **Revit 2025 runs a straight line as Revit 2024 does.** So a 2025 file's grids have Revit's GlobalIds now.
- **`SameSense`.** From Revit 2026 on, a line that runs against its set is written turned round. From Revit 2027 on, an arc drawn clockwise is, too. Both have `SameSense` false.
- **A line of several segments** (`GridChain`) is a `Grid` for each, all with its name, and each goes where a line of its own would.

rvt-rs's export of each project held to that release's own:

| made and exported by | grids | the same storey, sets and order of axes | Revit's GlobalId | axes | the same points in the same order, and `SameSense` |
|---|---:|---:|---:|---:|---:|
| Revit 2024 | 12 | 12 | 12 | 48 | 48 |
| Revit 2025 | 12 | 12 | 12 | 48 | 48 |
| Revit 2026 | 12 | 12 | 12 | 48 | 48 |
| Revit 2027 | 12 | 12 | 12 | 48 | 48 |

15 of each 48 axes are arcs. `tools/re/grids_vs_ifc.py` compares arcs now, by their ends and middle.

## 7. 2026-12-25: a line that is in no grid is counted

A straight line can end up in no grid: each grid needs lines of two directions, and where the directions don't pair off, one can be left alone (revit-ifc, `GridExporter`: "not export the orphan grid"). rvt-rs left such a line out as Revit does, but without a word. The diagnostics count them now (`grid_line_alone_in_its_direction`), and the decision log gives each line's direction in full, with the nearest of the others beside it. Lines and arcs that cross no storey's elevation are counted apart (`grid_line_crosses_no_storey`).

**Which line is left alone can depend on the release.** Two lines that look parallel are of two directions if they differ in the ninth decimal. The exporter takes the directions in the order of their X and Y, and Revit 2026 runs each line the other way, so it takes them in the reverse order. Then other pairs are made, and another line may be left. That's by the rules of §3, tried on 20,480 small cases of four directions, nearly square: with a turn of a few billionths of a radian, one release leaves out one line and the other a different one.

red1oon's building (#2547) looks like such a case. It's saved by Revit 2025 and exported by Revit 2026. On five of its models that export has two lines that rvt-rs leaves out, and lacks one that rvt-rs writes. rvt-rs writes what Revit 2025 would for a file of Revit 2025. No file at hand has such a line, so this isn't confirmed yet.

What a turn that small does shows on a made-up copy of `rac_basic` 2024 (local only), in which only the line `B` was turned by 3 billionths of a radian. As saved, the file has one grid of `D` to `G`, `1` to `7` and `A` to `C`, as in Revit's export. In the copy `A` and `C` are with `D` to `G`, and `B` is in no grid. The decision log says of it: `runs along (1, 0.000000002999996776814669), and nearest to it others along (1, -0.0000000000000032231853310744253)`.
