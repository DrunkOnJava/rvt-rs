# RE-610: a pipe's `Constraints`, from its own record

**Date:** 2026-12-24
**Issue:** #96
**Files:** Snowdon Towers Sample Plumbing, saved by Revit 2025, and Revit 25.4's own IFC4X3 export of it with Revit's property sets (local only, #2232); the same project's 2024 save; Autodesk's `rme_basic` and `rme_advanced` samples, 2019 and 2027 saves; and `rme_basic`'s 2024 save as Revit 2025 and 2027 export it with Revit's property sets (made in Autodesk's cloud, local only)
**Reader:** `attach_native_pipes` (`src/research/partition_schema_mvp/mep.rs`), written by `pipe_elevation_properties` (`src/ifc/export_content.rs`)
**Status:** positive: every value of Revit's set on every pipe of both projects with an export that holds it

## 1. What Revit writes

With its property sets, Revit's export gives each of Snowdon Plumbing's 3,051 pipes a `Constraints` set of 16 values, and 1,963 of them a 17th, `Slope`:

| value | type |
|---|---|
| `Reference Level` | `IfcLabel` |
| `Horizontal Justification`, `Vertical Justification` | `IfcIdentifier` |
| `Start Middle Elevation`, `End Middle Elevation`, `Middle Elevation` | `IfcLengthMeasure` |
| `Lower End` and `Upper End` `Centerline`, `Bottom`, `Top`, `Invert` and `Obvert Elevation` | `IfcLengthMeasure` |
| `Slope` | `IfcPositiveRatioMeasure` |

`main` writes none of them on 2025 and only `Reference Level` on 2024, from the pipe's association record.

## 2. What the record holds

A pipe's `RbsPipeCurve` record holds a duct's fields (RE-371): its reference level in `m_assocLevelId` (before 2024 `m_idLevelStart`), the elevations of its centreline's two ends above that level in `m_dOffsetStart` and `m_dOffsetEnd`, and its justification across and up in `m_eHorOffset` and `m_eVertOffset`. Its `PipeDomainDesignPropertyManager` holds its outer and inner diameters (`m_dOuterDiameter`, `m_dInnerDiameter`), and its one `GLine` its line. On all 3,051 pipes every one of these is given, every level is named, and the justification is 0 and 0, Center and Middle.

One more field matters. `m_iEndReference` is 0 on 3,047 pipes and 1 on 4. Where it is 1, Revit's `Middle Elevation` is the end's offset and not the start's. Two of the four are level, so the two offsets are equal and the field can't be seen there. The other two are sloped, and their Middle Elevation is the end's.

## 3. The rule

For a pipe justified at its centre:

- `Start Middle Elevation` and `End Middle Elevation` are the two offsets. `Middle Elevation` is the offset of the end `m_iEndReference` names.
- The lower end's and the upper end's `Centerline Elevation` are their offsets. Their `Bottom` and `Top` are the centreline less and plus half the outer diameter times the cosine of the slope (the run over the length). Their `Invert` and `Obvert` are the same with the inner diameter. So a vertical pipe's are all its centreline, as a duct's are.
- `Slope` is the rise over the run.
- `Reference Level` is the level's name. The justifications are `Center` and `Middle`.

Revit rounds the slope at both ends of its range:

| the pipe's | Revit's `Slope` |
|---|---|
| rise up to 3.3e-6 ft | 0 |
| rise from 7.1e-4 ft | the rise over the run |
| run up to 3.6e-5 ft (14 pipes) | none |
| run from 1.0e-4 ft | the rise over the run, up to 17,544 |

The cut-off is on the run and not the angle. A pipe 5.7e-5 of its length across has a slope, and one 8.4e-4 across has none. One length, `PIPE_SLOPE_TOLERANCE_FEET` = 6e-5 ft, falls in both gaps. It's measured, not Revit's own, which no export shows. Revit's `IfcPositiveRatioMeasure` doesn't allow the 0 it writes on 1,647 level pipes, so rvt-rs writes an `IfcRatioMeasure`, as RE-371 does for a duct's.

## 4. Against Revit's export

`tools/re/pipe_constraints_vs_ifc.py`, by Tag, lengths to 0.001 ft and the slope to 1e-6 of itself:

| value | rvt-rs's export, equal to Revit's |
|---|---|
| each of the 16 | 3,051 of 3,051 |
| `Slope` | 1,963 of 1,963, and none where Revit writes none |

Only the probe's output, printed to 1e-9 ft, misses one slope: that pipe's run is 1.0e-4 ft, short enough for the printed digits to move its slope by 8e-6 of itself. The export works from the record's own doubles and gives Revit's.

**A project the rule wasn't made on.** Revit 2025 (25.5.20.11) and Revit 2027 (27.2.0.39) exported the 2024 save of Autodesk's `rme_basic` with Revit's property sets. Both write the same values, and rvt-rs has all of them:

| value | `rme_basic` 2024, equal to both of Revit's exports |
|---|---|
| each of the 16 | 491 of 491 |
| `Slope` | 365 of 365 (348 of them 0), and none on the 126 pipes where Revit writes none |

Its 2023 and 2026 saves have the same values on all 491 pipes. `tests/pipe_constraints.rs` holds three pipes of the 2023 save, which CI has, to them.

## 5. Other saves

The other releases are held to the same project's other saves, as RE-370's pipes are:

| project | pipes | each with the 16 | equal, where the pipe's line is the same in both saves |
|---|---|---|---|
| Snowdon Plumbing 2024 against 2025 | 3,056 | 3,056 | 2,721 of 2,721 |
| `rme_basic` 2019 against 2027 | 491 | 491 | 490 of 490 |
| `rme_advanced` 2019 against 2027 | 488 | 488 | 487 of 487 |

Every Snowdon pipe whose values differ between 2024 and 2025 has a different line too (320 pipes): they were moved between the saves. On all 979 pipes of the `rme` samples `m_iEndReference` is 0 and the justification centred.

## 6. What else is unchanged

Without the pipes' new values, every property set of every element of Snowdon Plumbing 2025 is `main`'s (6,404 elements). Core Interior, which has no pipes, exports byte for byte as on `main` apart from the time stamp.

## Reproduce

```bash
cargo run --profile ci -p rvt-probes --example probe_re610_pipe_constraints -- \
    "Snowdon Towers Sample Plumbing.rvt" > native.txt
python3 tools/re/pipe_constraints_vs_ifc.py native.txt revit-with-revit-sets.ifc

rvt-ifc "Snowdon Towers Sample Plumbing.rvt" -o rvt-rs.ifc --revit-property-sets
python3 tools/re/pipe_constraints_vs_ifc.py rvt-rs.ifc revit-with-revit-sets.ifc

RVT_SAMPLE_PROJECTS_DIR=<samples> cargo test --test integration pipe_constraints
```
