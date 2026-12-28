# RE-648: stairs on older saves, and the length of a wound flight

**Date:** 2026-12-28
**Issues:** #1158
**Status:** Positive. The saved stair records give the dimensions Revit 2017 and 2024 write for the three stairs and flights of `rac_basic`, including a rule for the winder's 16 risers and treads. Its `Length` comes from the offset stairs path, not from the run's straight sketch.
**Artefacts:** Autodesk's `rac_basic` saves of Revit 2016 to 2024 (local only; the 2019, 2022 and 2024 files are `69726bb8…`, `131c02b8…` and `bb62c161…`), with rvt-rs IFC exports before and after the change. Revit's own exports of `rac_basic` 2017 and 2024 belong to the maintainer's comment on #1158 (comment 8135718870); they are not redistributed here.
**Run:** Local only; no Measure run yet.

## 1. What was missing

On a Revit 2016 to 2023 save, rvt-rs read the old stair members and names, but skipped the stair dimensions and flight quantities altogether. The 2024 path reads `Pset_StairCommon` and `Pset_StairFlightCommon` from scanned stair dimensions and straight-flight bodies. The native dimension reader and the run-body reader were only called from the 2024 path, and the 32-bit save branch returned before reaching them. The older records do hold the values: the stair record is a `StairsElement`, the flights are `StairsRun`, and each run also holds its ordered risers, ordered treads and run information.

The maintainer confirmed from Revit 2017's and Revit 2024's own exports that the three flights of `rac_basic` agree on risers, treads, riser height and tread length (comment 8135718870). Revit 2017 writes no base quantities, so `Length` is checked against Revit 2024's export alone.

| flight | risers | treads | riser height | tread length | `Length` |
|---|---:|---:|---:|---:|---:|
| 513309 | 3 | 3 | 180.56 mm | 300 mm | 900 mm |
| 665560, the winder | 16 | 16 | 187.5 mm | 250 mm | 6,518.8 mm |
| 725046 | 3 | 3 | 166.67 mm | 300 mm | 900 mm |

The maintainer also noted that rvt-rs's existing 2024 output lacks the dimensions of stair 725045 and flight 725046, and the winder's tread count and length where Revit has them. This change deliberately leaves the 2024 branch as it was; the values it adds to older saves are the ones Revit writes there.

## 2. Reads on the old records

- **Stairs.** `Pset_StairCommon` takes `NumberOfRiser`, `RiserHeight` and `TreadLength` from the stair record's `m_actualNumberOfRisers`, `m_actualRiserHeight` and `m_actualTreadDepth`. For `rac_basic` these are 3 / 0.180556 m / 0.300000 m on stair 513254, 16 / 0.187500 m / 0.250000 m on stair 665557 and 3 / 0.166667 m / 0.300000 m on stair 725045, matching Revit's export.
- **Runs: counts and riser height.** A `StairsRun` has a top riser index of 17 on the winder, although its `m_orderedRisers` holds 16 entries and its last `StairsRunInfo` has `m_lastRiser` 16. Counting the ordered risers, as the old record stores them, gives 16 on the winder and 3 on both straight flights. Riser height is still the rise over the index steps: `(m_topElevation − m_bottomElevation) / (m_topRiserIndex − m_baseRiserIndex)`. On the winder that is 10.457677 ft / 17 = 0.615157 ft = 187.5 mm, agreeing with stair 665557's `m_actualRiserHeight`. Treads are `risers − 1 + !m_beginWithRiser + !m_endWithRiser`: 16 on the winder, 3 on the straight flights.
- **Runs: length.** Revit's `StairsRun.GetStairsPath()` is the offset of the run's left boundary by half `m_actualRunWidth` toward the right normal. The record holds that boundary in `m_startLineEnds` and `m_endLineEnds` (the first point of each pair is on the left), one line per riser, with the last line of a run ending on a tread closing its last tread. The reader walks those lines from the first `m_firstRiser`, validates the chain and offsets each segment, mitring at turns. The winder's three lines total 21.387053 ft = 6.518774 m, which prints as 6.5188 m at Revit's 0.1 mm; the straight flights give 0.9 m.

## 3. What changed

- The saved-run length reader (`attach_saved_stair_run_lengths`) runs on 2016 to 2023 saves next to the existing native stair dimensions. It emits only `Length` and `NosingLength` for flights whose path can be read; it does not add a drawn body. The saved bodies, and hence `NetVolume`, stay those of the old saves.
- `native_stair_counts` uses the ordered risers for the count while keeping the index-step height. `native_runs` and the new `native_run_lengths` share the run graph rows, including the `StairsRunInfo` array, rather than duplicating the lookup.
- This publication branch is based on `c7f39a9e`, before two stair-flight quantity changes already on `83a9ed7c`: its `add_stair_flight_quantities` needed a drawn body's volume before writing a set, and its saved-mesh volume pass had no stair-flight arm. The branch carries the first change only (so the Length-only quantity set is written); it adds no saved-mesh volume on that older base. On current main the saved-mesh stair-flight volumes and 2024 behaviour remain as they are there.

## 4. Counts against the exports

`rac_basic`, all three stairs and all three flights, baseline (`51f66e8a` / `83a9ed7c`) against this change:

| save | stairs with dimensions before → after | flights with dimensions before → after | flights with `Length` before → after |
|---|---:|---:|---:|
| 2016 to 2023, each of the eight saves | 0 → 3 | 0 → 3 | 0 → 3 |
| 2024 | 2 → 2 | 2 → 2 | 1 → 1 |

Every 2016 to 2023 save gives the same values as the 2019 save. The focused test checks stair 513254/665557/725045 and flights 513309/665560/725046 on the 2019 and 2022 saves; the wider local sweep checked the counts on all eight older saves. `NetVolume` is unchanged for every flight on every save from 2016 to 2024. On the main-based commit these are the 2024 saves' 0.739683, 0.579781 and 1.465481 m³; the publication branch based on `c7f39a9e` predates main's saved-mesh stair-flight volume, so its exports leave `NetVolume` absent, as its baseline does. On the 2024 save the main-based commit differs from main only in the file header timestamp. The publication branch based on `c7f39a9e` does not change its base's 2024 stair path (2024 is not in the old-save reader's gates), so its 2024 output is its base's output, not current main's.

## 5. Reproduce

For the code commit `f1d384bb` that adds the reader:

```bash
cargo build --bin rvt-ifc
./target/debug/rvt-ifc 2019-rac_basic_sample_project.rvt -o 2019.ifc
```

The checked-in test `tests/stairs_before_2024.rs` reads the property and quantity sets of the six stair elements from `2019.ifc` and from the 2022 save's export: it checks the values in the table above, including the winder's 16 risers and treads and 6.5188 m length.

## 6. Limits

- Revit's own exports at hand are `rac_basic` 2017 and 2024; the local saves are Autodesk stock files 2016 to 2024, and no other project's stairs were compared with a Revit export for this change.
- Only the three `rac_basic` stairs/flights are covered by the oracle. Spiral and monolithic runs without a straight boundary sketch are not measured; their values stay as before. Runs with more than one tread in a boundary line and non-orthogonal risers are rejected rather than guessed.
- This does not add 2024's missing values (stair 725045, flight 725046, winder counts and length); that is a separate follow-up.
