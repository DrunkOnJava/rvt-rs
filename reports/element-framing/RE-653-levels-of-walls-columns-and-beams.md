# RE-653: the levels of walls, columns and beams

**Date:** 2026-12-27. **Status:** positive.

**Result:** a few fields of an element's record say which levels it belongs to, and Revit's exports agree on every element compared.

| Revit's parameter | id | where it is saved |
|---|---:|---|
| Base Constraint of a wall | -1001107 | `SWall.m_assocLevelId`, `ArcWall.m_assocLevelId` |
| Top Constraint of a wall | -1001103 | `m_upToLevelId`, -1 on a wall that Revit calls unconnected |
| Base Level and Base Offset of a column | -1002063, -1002065 | `m_elemId` and `m_offset` of its first `FamilyLevelRef` |
| Top Level and Top Offset of a column | -1002064, -1002066 | those of its second |
| Reference Level of a beam | -1001383 | `FamInstCurveDriver.m_refLevelId`, where it isn't -1 |

`native_metadata::project` lists them as parameters by their built-in parameter id (matching RE-652's `-1006916`, without adding entries to RE-515's `builtin_parameter_names` table; the two column offsets are converted from internal feet to SI metres). So `rvt-elements` and Python's `parameters` have them, and the saved schedules that are sorted or filtered by them can be worked out (RE-652).

## 1. Evidence

Revit's exports with its own property sets hold these parameters by name. By `Tag`, element by element:

| | Revit 2025 models (public) | `rac_basic` 2024 (local only) | BIM4LCA office 2024 (local only) |
|---|---:|---:|---:|
| Base Constraint | 107 of 107 | 56 of 56 | 801 of 801 |
| Top Constraint | 17 of 17 | 48 of 48 | 625 of 625 |
| no Top Constraint, and no level saved | 90 of 90 | 8 of 8 | 176 of 176 |
| Base Level | | 3 of 3 | 279 of 279 |
| Top Level | | 3 of 3 | 279 of 279 |
| Base Offset, Top Offset of a column | | | 279 of 279 |
| Reference Level | | | 8 of 8 |

The offsets differ from Revit's by 9e-15 m at most.

Revit's exports are of 2024 and 2025 files. On the other releases, the same element has the same levels and offsets as in a later save of the same project, by ElementId:

| Autodesk's project | releases | walls | columns | beams | different |
|---|---|---:|---:|---:|---:|
| `rac_advanced` | 2015 to 2018, 2020 to 2022, 2027 against 2025 | 180 | 176 | 14 | 0 |
| `rac_basic` | 2016, 2017, 2019 to 2022, 2024, 2026, 2027 against 2025 | 60 | 3 | | 0 |
| `rst_advanced` | 2024, 2026, 2027 against 2025 | 6 | 203 | 69 | 0 |
| `rst_basic` | 2023 against 2024 | 9 | 30 | 355 | 0 |


## 2. Limits

- Most beams don't name their level in the driver: 861 of the 942 of Snowdon Towers' structure lie on a sketch plane, whose level isn't followed. They list no Reference Level.
- A wall's Top Offset stays unnamed: what is saved isn't what Revit shows on some walls (RE-515 §6).
- Revit writes the Top Constraint as `Up to level: Level 2`. The parameter here is the level.

## 3. Reproduce

```bash
gh workflow run probe-binaries.yml --ref COMMIT -f probe=probe_native_records
probe_native_records MODEL.rvt --class SWall --class FamilyInstance --class Level
```
