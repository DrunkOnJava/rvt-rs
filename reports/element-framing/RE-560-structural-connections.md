# RE-560: structural connections are elements of their own

**Date:** 2026-12-22
**Issues:** #2357, #2358 (a contributor's steel project); follows RE-36 (structural categories) and RE-557 (what draws nothing)
**Artefacts:** the contributor's extract of one roof truss (`truss-f24.rvt`, sha256 `cd739084…`, Revit 2024), against Revit 2024's own export of it, and Autodesk's Snowdon Towers Structural (a 2024 file), against Revit 2026's. All four are local only
**Status:** Positive. All 5,512 bolts and washers of the first and all 50 embeds and studs of the second that Revit writes are written, and none that it doesn't

## 1. What was missing

Revit 2024's export of `truss-f24.rvt` has 7,428 elements, and rvt-rs wrote 1,936. The 5,512 it didn't write are the bolts and washers of the truss's nodes. The support matrix said that connections aren't exported, but the export and its diagnostics didn't.

All of them are placed instances of `OST_StructConnections` (−2009030), with no container and a volume, so they pass every rule an exported element passes (RE-21). RE-36 had counted 70 of the category on Snowdon Towers Structural in September 2026, when there was no Revit export of it.

| file | placed instances of the category | in Revit's export | draw nothing (RE-557) |
|---|---:|---:|---:|
| `truss-f24.rvt` | 5,512 | 5,512 | 0 |
| Snowdon Towers Structural | 70 | 50 | 20 |

The 20 are holders of an embed and its studs, families of their own.

## 2. The rule

A family instance of the category is an `IfcBuildingElementProxy`, as in both exports. It takes its name, type, Level, material and body as any other family instance does.

**A steel connection is something else.** From Revit 2018 on, a connection placed with Revit's own steel tools is of the same category and another class. No file at hand has one with Revit's export beside it, and revit-ifc has no code of its own for it. So one is counted as `element_record_steel_connection` and not written, and so is one whose class isn't read.

## 3. Whole files

WHOLEFILES560

## 4. What is left

- What Revit's export writes for a steel connection.
- **Three more kinds of difference on these files,** not part of this: 13 members of the truss are `IfcMember` `.BRACE.` in Revit's export and `IfcBeam` here. Revit 2026's export of Snowdon Towers Structural writes 602 joists as `IfcBeam` `.JOIST.` and 25 purlins as `IfcMember` `.PURLIN.`, where rvt-rs has `IfcBeam` `.BEAM.`

## Reproduce

The two exports can't be shared. On any file, `rvt-ifc MODEL.rvt -o model.ifc --diagnostics model.json` lists the category's elements as proxies, and steel connections under `skipped`.
