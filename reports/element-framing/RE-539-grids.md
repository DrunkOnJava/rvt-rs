# RE-539: a storey's grid lines, from each line's own record

**Date:** 2026-12-22
**Issues:** none open; the largest thing every one of Revit's exports holds and rvt-rs's didn't
**Artefacts:** Autodesk's sample projects, as `research/autodesk-sample-projects.tsv` pins them: `rst_advanced` (2019 save), `rac_advanced` and `rme_advanced` (2024), and Snowdon Towers Structural and Plumbing (Revit 2024)
**Reference exports:** IFC4 exports that Autodesk's cloud Revit made of those files, kept local: Revit 2024's of `rst_advanced` and Plumbing, Revit 2026's of `rst_advanced` and the other three
**Probe:** `probes/examples/probe_native_records.rs --class Grid`
**Scorer:** `tools/re/grids_vs_ifc.py`, in every Measure run from now on
**Status:** positive. Every grid line is Revit's, on Revit's storeys, in every IFC4 export at hand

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

- **Curved grid lines.** `rst_advanced` has one, and Revit's export leaves it out, because no straight line runs through its centre. Where some do, revit-ifc makes a round grid of them. No export at hand shows one, so a curved line is left out and counted (`grid_line_not_straight`).
- **Revit 2025.** No export by it at hand holds a grid, so which way it runs a line isn't known. A 2025 file's grids are written as 2024's, with GlobalIds of rvt-rs's own.
- **Revit 2015 to 2023.** No export by one of them at hand holds a grid. A file of theirs is written as Revit 2024 would.
- **A file without storeys** has no grid, as in Revit's exports (`rst_basic`).
- **A line that runs against its set** is written as it is drawn, with `SameSense` false. Revit 2026 turns such a line round and still writes false. The line is the same.
