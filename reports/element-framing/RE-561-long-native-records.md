# RE-561: an element's long native record is read whole

**Date:** 2026-12-23
**Issues:** #2357 (a contributor's steel project); follows #2373, which raised the same limit for saved graphics
**Artefacts:** the contributor's extract of one roof truss (`truss-f24.rvt`, sha256 `cd739084…`, Revit 2024), against Revit 2024's own export of it, and eighteen more projects from Revit 2019 to 2026. The truss, its export, Snowdon Towers and Revit's exports of Autodesk's samples are local only
**Probe:** `probes/examples/probe_re561_large_records.rs`
**Status:** Positive. No building element's record is lost to the limit on any of the nineteen files. On the truss 13 braces get Revit's class, and 41 more of their values are Revit's. On BIM4LCA's housing seven doors get their size

## 1. What was lost

An element's native record holds the history of what cut it. A purlin with many bolt holes has several hundred thousand values there. The readers stop at 100,000 values in one record, so that a file made to do harm can't make them work or allocate without end. At that point they gave up the whole record. The structural usage, the location line and the rotation of such an element went with it, though they stand at its start.

Seven readers had been given 1,000,000 one at a time, each when a file needed it. The others had not.

Records that hold more than 100,000 values, over every element record of each file:

| file | records | lost | what they are |
|---|---:|---:|---|
| `truss-f24.rvt` | 17,829 | 17 | framing members, family instances with bolt holes |
| BIM4LCA housing, concrete and timber | 20,485 and 22,377 | 6 each | 5 family types, those of seven doors, and a legend's drawing |
| `rac_advanced`, 2019 and 2026 | 17,197 and 17,231 | 1 each | the terrain's surface |
| `rme_advanced` and `rme_basic`, 2024 | 29,390 and 27,760 | 1 each | a stair type |
| Core Interior | 26,425 | 1 | a type of imported shape, with 4,932,012 values |

Beyond these, only schedules, legends, render assets and images pass it.

The longest of the building records has 458,382 values. All of them together take no measurable time to read: the truss's 17,829 records take 5 seconds with the limit and without it.

## 2. The rule

The limit grows with the record, by one value for each byte it has, up to 1,000,000 (`graph_budget` in `native_document.rs`). A value takes at least a byte, and the shortest of the building records that were lost is 439,391 bytes long. So a real record fits, and a short record of empty containers inside containers, the kind a harmful file would have, still stops at 100,000. A reader that sets a limit of its own keeps it.

Core Interior's shape type stays unread. No reader takes anything from it.

## 3. What it changes

On the truss 13 members whose usage is now read are `IfcMember` `.BRACE.`, as in Revit's export, where they were `IfcBeam`. Their `Pset_MemberCommon` has Revit's `IsExternal`, `LoadBearing` and `Reference`, 41 values in all with those of their types, and 53 values that Revit doesn't write are gone.

On BIM4LCA's housing the types that are read now are those of seven doors. In each of its four files these doors get Revit's `OverallWidth` and `OverallHeight`, so that 72 of the 74 doors of the concrete building as built have them, where 65 had. None differs from Revit's. One held-out project's export changes too, and no count that is scored on it moves. The other 122 of the 127 models are as they were, all of Autodesk's samples among them (Measure run [51257241591](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51257241591)).

## 4. What is left

- Four chords of the truss still have no `Length`, `Span` or `Slope`. Their records are read now, so the reason is another.
- `rac_advanced`'s terrain is read and still not exported: Revit's export has it as an `IfcGeographicElement`.

## Reproduce

```bash
cargo run --profile ci -p rvt-probes --example probe_re561_large_records -- MODEL.rvt
```
