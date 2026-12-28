# RE-651: a door's Mark is its door number

**Date:** 2026-12-27. **Status:** positive.

**Result:** the Mark of a door placed in a wall is `m_doorNumber`, a field of the `FamInstDoor` object in the door's own record. rvt-rs read a Mark only where a record holds it among its text parameters, as a window does, so it had none for these doors. It has them now.

## 1. How it was found

Revit keeps the finished table of a schedule in the file. On Autodesk's `rac_advanced` the door schedule is sorted by Mark and has 100 rows. For the 17 doors in curtain walls the table also holds the width as text (`915` or `1830`), so it shows in which rows those doors are. rvt-rs read a Mark for 14 of the 100 doors, all of them in curtain walls. With those alone the 17 widths don't come out in the rows where Revit has them.

The record of any other door holds an object that rvt-rs did not read:

```
FamInstDoor {"m_doorNumber":"122", ...}
```

86 of the 100 doors have one, and the 14 others have the Mark parameter. Sorted by these, the 17 widths are in exactly the rows where Revit has them. The other 83 rows have no text to compare.

## 2. Against Revit's exports

Revit's IFC export writes `Mark` in the set `Identity Data` when Revit's own property sets are switched on. Compared by `Tag`:

| Revit's export | doors with a number | equal | different |
|---|---:|---:|---:|
| puzzbobb's Revit 2025 models 12 to 17 (public, Apache-2.0, `research/r2025-models.tsv`) | 6 | 6 | 0 |
| `rac_basic` 2024, exported by Revit 2024 (local only) | 11 | 11 | 0 |
| BIM4LCA office, as built, exported by Revit 2024 (local only), doors | 215 | 215 | 0 |
| the same, doors that Revit writes as `IfcPlate` | 26 | 26 | 0 |

On 13 more such panels of the office the number is empty, and Revit writes no `Mark`. rvt-rs reads none there either. The 5 other doors of `rac_basic`, and 47 of the office, have no `FamInstDoor` object, and their `Mark` is the text parameter that rvt-rs already read.

## 3. What changes

- `rvt-elements`, Python's `parameters` and `rvt::native_element_parameters` give a door its Mark (parameter -1001203, a text).
- `rvt-ifc --revit-property-sets` writes it in `Identity Data`, as Revit does.
- The IFC and glTF that are written by default don't have a Mark, and stay as they are.

A value that is empty is not listed. Where a door had both, the parameter would be used, as for any other parameter that is read in two places. On the files below no door has both.

| project | releases | doors with a number | empty | with a Mark parameter too |
|---|---|---:|---:|---:|
| `rac_advanced` | 2015 to 2018, 2020 to 2022, 2025, 2027 | 90 | 4 | 0 |
| `rac_basic` | 2016, 2017, 2019 to 2022, 2024 to 2027 | 11 | 0 | 0 |
| `rme_advanced` | 2015, 2025 | 109 | 2 | 0 |
| Core Interior | 2024 | 185 | 0 | 0 |
| BIM4LCA office, as built | 2024 | 359 | 25 | 0 |

Revit's exports in §2 are of 2024 and 2025 files. On the other releases the numbers were compared with the same project's 2025 save: every door with a number has the same one there, by ElementId.

## 4. Not covered

- Parameters are read from Revit 2008 on, and so is the number. On files from before Revit 2015 it was not looked at.
- The marks of ducts, pipes and other elements that Revit numbers by itself were not looked at.

## 5. Reproduce

```bash
gh workflow run probe-binaries.yml --ref COMMIT -f probe=probe_re651_door_marks
probe_re651_door_marks --list 12_Rooms_Door_Windows.rvt
```

`tools/re/revit_property_sets_vs_ifc.py` compares every property of the public models with Revit's exports in Measure (`-f r2025=true`): `Mark` is equal on 6 more.
