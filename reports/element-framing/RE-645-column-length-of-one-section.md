# RE-645: a column whose section changes has no `Length` in Revit's export

**Date:** 2026-12-25
**Issues:** #1158, #1046
**Status:** Positive. One column of Autodesk's `rac_basic` had a value Revit doesn't write.
**Artefacts:** `rac_basic` 2024 (SHA-256 `bb62c161…`) and `rst_basic` 2024 with exports by Revit 2024, `rac_advanced` 2025 with one by Revit 2025. All are local only.
**Run:** Measure MEASURE645

## 1. What was wrong

rvt-rs takes a column's `Qto_ColumnBaseQuantities.Length` from the height of its record's box. Revit's exporter takes it from the one extrusion that it finds the column to be (revit-ifc, `PropertyUtil.CreateBeamColumnBaseQuantities`). A round column with drop caps isn't one, and Revit writes only its `CrossSectionArea` and `NetVolume`. rvt-rs gave column 414482 of `rac_basic` a `Length` of 4.78 m.

WallanceLee found it in the files of Revit 2020 (#1158), where rvt-rs writes no `Length` of a column yet.

## 2. The change

A column that's drawn from its saved mesh keeps its `Length` only if its section is the same all the way up: the area of its bottom face times its height is its volume, and so for its top face, to 0.1%. A mesh without a level face at both ends says nothing, and the value stays.

| project | columns | Revit has a `Length` | ours before | ours now |
|---|---:|---:|---:|---:|
| `rac_basic` 2024 | 3 | 2 | 3 | 2 |
| `rst_basic` 2024 | 30 | 30 | 30 | 30 |
| `rac_advanced` 2025 | 176 | 176 | 176 | COLUMNSRA |

MEASURETEXT645

## 3. Hollow sections on older files

Revit 2020's exports have no `Length` on `rst_basic`'s 12 HSS columns, as WallanceLee measured, and Revit 2024's have it. Revit's exporters disagree there, so for a file from before Revit 2024 the value should be left out on hollow sections. No release of rvt-rs writes it there.
