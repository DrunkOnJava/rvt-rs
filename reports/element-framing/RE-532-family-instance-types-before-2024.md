# RE-532: before Revit 2024 any family instance can name its type itself, not only a door or window

**Date:** 2026-12-22
**Issues:** #2394, #2395 (WallanceLee's Revit 2019 project); follows RE-477 (the rule, for doors and windows), RE-473 (the materials of such a type), RE-527 (reading the records of an old file that hold an add-in's data)
**Artefacts:** Autodesk's sample projects saved by Revit 2015, 2019 and 2023, as `research/autodesk-sample-projects.tsv` pins them, each held to the same project's 2024 save
**Reference exports:** for `rme_basic`, the IFC4 export Autodesk's cloud Revit 2024 made of its 2024 save, kept local
**Runs:** Measure [50984019168](https://github.com/DrunkOnJava/rvt-rs/actions/runs/50984019168) (before) and [50984022732](https://github.com/DrunkOnJava/rvt-rs/actions/runs/50984022732) (with this)
**Status:** positive: every type it adds is the 2024 save's

## 1. The gap

On Revit 2015 to 2023 rvt-rs takes an element's type from its element record's reference list. RE-477 found doors and windows whose list names no type, and read it from the instance's own native record instead: the symbol it is placed from, that symbol's name and its family's. It asked for doors and windows alone, the only ones that project lacked.

Other family instances lack theirs too. `rme_basic`'s 44 heat pumps were named `MechanicalEquipment-386031` and had no type, `rac_advanced`'s parking spaces were `Parking-130846`, and `rac_basic`'s chairs and lavatories the same. On WallanceLee's project it is 2,678 of 4,790 beams.

## 2. The rule

The same reading, for every family instance whose list names no type. A record that is no `FamilyInstance`, or that breaks off anywhere on the way to a name, leaves the element as it was.

## 3. What it gives

| sample | elements without a type, before | after | gained | with the type name of the 2024 save |
|---|---:|---:|---:|---:|
| `rac_advanced` 2015, 2019 (each) | 68 | 41 | 27 | 27 |
| `rac_advanced` 2023 | 119 | 92 | 27 | 27 |
| `rac_basic` 2015, 2019 (each) | 47 | 23 | 24 | 24 |
| `rac_basic` 2023 | 45 | 23 | 22 | 22 |
| `rme_advanced` 2015, 2019 (each) | 103 | 56 | 47 | 47 |
| `rme_basic` 2015, 2019 (each) | 104 | 57 | 47 | 47 |
| `rme_basic` 2023 | 101 | 57 | 44 | 44 |

All 383 are the 2024 save's, and so are the names of the 93 looked at on 2019 and 2023. The `rst` samples lack no family instance's type. No other type, and no storey, changes.

A family instance's connectors are its symbol's, so its ports follow. On the 2019 and 2023 saves of `rme_basic` the heat pumps get theirs: 7,644 of the ports rvt-rs then writes are in Revit's export of the 2024 save, as on that save itself, and with RE-530 each has Revit's system.

## 4. What is left

The elements still without a type are of system families, whose type is not a symbol: railings, stairs and their flights, roofs and slabs. On `rme_basic` 2023 the 14 railings have a type on the 2024 save. The type's materials are not read (RE-473 §6): the element takes none.
