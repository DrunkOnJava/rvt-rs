# RE-542: which way a door opens

**Date:** 2026-12-22
**Issues:** none open; follows RE-343 (a door's flips) and RE-347 (its placement), which left the operation unread
**Artefacts:** BIM4LCA housing and office (Revit 2024, CC BY-SA 4.0), Core Interior (Revit 2024, MIT), Autodesk's sample projects as `research/autodesk-sample-projects.tsv` pins them: `rme_basic` and `rac_basic` (Revit 2024), `rac_advanced` (Revit 2026); a published IFC example house (Revit 2026) and Snowdon Towers Architectural (Revit 2024), both local only
**Reference exports:** Revit's own IFC4 exports of all of them, by Revit 24.0.5, 24.0.20, 24.3.60 and 2026. Those of the samples are Autodesk's cloud Revit's, kept local
**Probe:** `probes/examples/probe_re542_door_operations.rs`
**Scorer:** `tools/re/door_operations_vs_ifc.py`, in every Measure run from now on
**Status:** positive. Every door whose operation Revit's exports say has it, 859 of 859, and none has one that Revit's don't say

## 1. What was missing

An `IfcDoorType` says how its doors work: `SINGLE_SWING_LEFT`, `DOUBLE_DOOR_SLIDING`. Revit's exports say it of 859 of the 1,202 doors in ten files. rvt-rs wrote `NOTDEFINED` on every one.

## 2. Where Revit's export takes it from

revit-ifc's `DoorWindowInfo.cs` and `GeometryUtil.cs` (CLEANROOM.md source 5, read and cited, not copied) look in two places:

- **text on the door's type**: a parameter named "Operation", or the built-in `DOOR_OPERATION_TYPE` (-1001211). On the housing 7 of 20 types hold one, `DOUBLE_DOOR_SLIDING` or `SLIDING_TO_RIGHT`, and are sliding doors with no swing to draw. On a door flipped one way and not the other, left and right change places;
- else **the swing the type draws in plan**: the arcs, where each is hinged and how far it turns. Only the type's own curves count, and only its own solids for the size of the door, not those of parts nested in it.

## 3. What the arcs say

Each family type has its saved graphics (`symbol_graphics`, #2288), arcs and all. Six things decide what Revit's export makes of them. Each was found by holding the file's records to those 1,202 doors.

| | what counts | what shows it |
|---|---|---|
| the drawing | the type's, not the door's | a door set to 15 degrees by hand is drawn so, and Revit's export still sees 90 |
| the plan | the first floor plan or structural plan of the Level of the type's first door, for all its doors | the sauna doors' whole circles are drawn at fine detail only. That plan is at medium, and Revit's export doesn't count them |
| the cut | an arc drawn "only where cut" is seen where the plan's cut plane passes through the type as it stands at height zero | on `rac_advanced` a type first placed on the ground floor has its swing, one first placed two floors up has none. On Core Interior no type has one: all 132 doors are `NOTDEFINED` |
| mirrored | the door's own drawing is the mirror image of its type's: every level arc runs the other way round | in a plain wall that is `m_flippedX` and not `m_flippedY`, or the reverse. In a curtain wall 61 of 178 doors differ from that |
| left or right | the hinge is within half a foot of the door's left edge, or not | seven doors are "right" with the hinge 0.525 ft from it |
| both ways | the arc's ends are on both sides of the wall's line | 26 office doors whose arc starts 2e-8 of its radius past the line are `DOUBLE_SWING_LEFT` or `_RIGHT`, though they are drawn as a quarter turn |

A door's left edge is half its `OverallWidth` from its type's origin. In a curtain wall it is half the largest width any of its type's solids has.

An arc counts where it lies level and its hinge is within half a foot of the door's box, and it turns 30 to 170 degrees from the wall's line or crosses it with more than 60. A leaf narrower than half the door has a fixed one beside it (`SWING_FIXED_LEFT`). Arcs hinged in three places or more say nothing.

The last two rows say what Revit's export says, not always how the door works. It is the value a reader of that export has, so it is the one written.

## 4. What is written

The `OperationType` of the `IfcDoorType`, where every door of the type object has the same. The `IfcDoor` itself keeps `$`: Revit 2024's exports repeat the value there, and Revit 2026's leave it out, as IFC4 asks for a door that has a type.

Nothing is said, and `NOTDEFINED` stays, where

- a value is so near a limit that the exporter's own arithmetic decides: 1e-6 ft or degrees, and for an arc's end on the wall's line 1e-10 to 1e-8 of its radius;
- a condition on an arc that counts is of a kind not measured, or a record doesn't read;
- the type's text says `USERDEFINED`, or a door flipped one way and not the other has text for a fixed leaf, or stands in a curtain wall;
- a parameter of the family's own names an operation, since which one is called "Operation" isn't read;
- a solid of the door has a face that doesn't read, and the door would have another operation if it were half a foot wider on each side;
- the arcs come to `REVOLVING` or `DOUBLE_DOOR_DOUBLE_SWING`: no export at hand holds one.

## 5. What it gives

Each door held to Revit's by `Tag`, by the operation of its type object. "Says which" is where Revit's export has another value than `NOTDEFINED`.

| file | Revit's export by | doors | Revit says which | rvt-rs, the same | another, or one Revit doesn't say |
|---|---|---:|---:|---:|---:|
| BIM4LCA housing, concrete | 24.0.5 | 74 | 71 | 71 | 0 |
| BIM4LCA housing, timber | 24.0.5 | 76 | 73 | 73 | 0 |
| BIM4LCA office, concrete | 24.0.5 | 269 | 193 | 193 | 0 |
| BIM4LCA office, timber | 24.0.5 | 266 | 189 | 189 | 0 |
| Core Interior | 24.0.20 | 132 | 0 | 0 | 0 |
| Snowdon Towers Architectural (local only) | 24.0.20 | 132 | 128 | 128 | 0 |
| `rme_basic` | 24.3.60 | 124 | 107 | 107 | 0 |
| `rac_basic` | 24.3.60 and 2026 | 16 | 10 | 10 | 0 |
| `rac_advanced` | 2026 | 100 | 77 | 77 | 0 |
| the example house (local only) | 2026 | 13 | 11 | 11 | 0 |

It was 0 of 859. RE1 Architecture (Revit 2025, exported to IFC2X3 by Revit 26.2) had no part in the rule: 2 of its 5 doors swing, and both have Revit's operation.

The exporter's versions agree with each other where one file was exported by several: the office by 24.0.5 and 24.3.60, and `rac_basic` by 24.3.60 and 2026.

The read adds up to a second: Snowdon Towers Architectural exports in 18.8 s of processor time with it and 17.8 s without, the office in 15.2 s and 14.8 s (two runs each).

The full measurement ([run](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51022992094)) gives the same, and has these files that had no part in the rule:

| files | doors Revit says it of | the same | another |
|---|---:|---:|---:|
| six R2025 models | 6 | 6 | 0 |
| nine held-out files of Revit 2024 to 2027 | 39 | 39 | 0 |
| five held-out files of Revit 2018 to 2023 | 234 | 23 | 0 |

No property value moves against Revit's in it, and it passes the gates between saves of one project.

## 6. What is left

- **Files from before Revit 2024.** A door is read there as well as on later ones, but rvt-rs writes one type object for the doors of both sides, where Revit writes one for each. A type whose doors open differently stays `NOTDEFINED`. That is what the last row above lacks. RE-545 splits those types.
- **A door type whose operation is typed into the family's own "Operation" parameter** is left `NOTDEFINED`.
- **Windows** have a like attribute, `PartitioningType`. Revit's exports at hand write `NOTDEFINED` there.
