# RE-614 — Older saves write a railing's type height

**Date:** 2026-12-25
**Issue:** #1158
**Result:** positive on every sampled older save, and Revit's own value on
every railing of three exports by Revit 2017, 2018 and 2021, 46 in all. The ten
railings of `rac_basic` from 2015 through 2023 now get
`Pset_RailingCommon.Height` of 1.1 m, the value its 2024 export already
has. The 2024–2027 exports are unchanged.

## What was missing

An `IFCRAILING` already carried `Reference` and `IsExternal` on
older saves. `Height` was there only from the 2024 save onward.
The property-set writer already knew how to write the height: its
input was missing.

Three things on the research side kept it out of the older path:

- `RAILING_HEIGHT_REVIT_VERSIONS`, the release list guarding the
  attachment, started at 2024.
- `railing_type_heights` called `extract_graphs` with
  `Options::default()`, whose default release list starts at 2023.
  It now passes `NATIVE_RELEASES`, the list of releases whose records
  this reader has been opened against.
- `attach_railing_heights` was called only on the 2024-and-later path.
  The older path returned before reaching it.

## What changed

- `RAILING_HEIGHT_REVIT_VERSIONS` now covers 2015–2027.
- `railing_type_heights` asks the graph reader for
  `NATIVE_RELEASES`. The value it reads is still
  `StairsRailingAttr.m_topRailHeight` on a `Railing` type's legacy
  record, in feet. Nothing about the 2024-and-later branch changes.
- The older `recover_partition_schema_mvp` path calls
  `attach_railing_heights` right after `attach_native_type_names`.
  Railings there already have their type id; the attachment uses the
  same function and the same property name as on 2024 saves. The IFC
  writer itself is unchanged.

The height is a property of the railing's type, not of an instance.
All ten railings in `rac_basic` share the type
`Railing:SH_1100mm`. Their native records read 1.1 m of top-rail
height on every measured release.

## Measured result

Autodesk's `rac_basic_sample_project` is the same project in each
save. The 2016–2023 files were exported before and after the change;
the 2024 file is the existing baseline. Each export was read by
IFC tag, which is the element's Revit id.

| Save, each of 2016–2023 | `IFCRAILING` | `Pset_RailingCommon` | `Height` | Value |
|---|---:|---:|---:|---:|
| before | 10 | 10 | 0 of 10 | absent |
| after | 10 | 10 | 10 of 10 | 1.100000 m |

The ten tags are 566588, 567887, 665711, 931377, 931569, 931630,
932401, 932862, 933811 and 933840 on every save. Before the change
each railing's set had `Reference = SH_1100mm` and
`IsExternal = false`. After it, each has those two values and a
positive-length `Height` of 1.100000 m.

**Against the 2024 baseline.** Every one of the ten older values is
equal to the 2024 value by tag. The 2024 export is structurally
unchanged: both before and after it has the same ten railings, each
with a 1.1 m `Height`.

**Releases 2025–2027.** Exports before and after are canonical-identical.
Each has ten railings with `Height` = 1.1 m. The change does not
write a second property or alter any other property on these saves.

**Rest of the older export.** The canonical comparison removes only
timestamps and the changing owner-history identity. Between before
and after, every older save changes exactly three entity types:

| Entity | Before → after | Why |
|---|---|---|
| `IFCPROPERTYSINGLEVALUE` | +10 | the ten `Height` values |
| `IFCPROPERTYSET` | 10 replaced | their `Pset_RailingCommon` gains `Height` |
| `IFCRELDEFINESBYPROPERTIES` | 10 replaced | the same sets are related to the same railings |

No other entity type changes. Every wall, door, window, furniture
element and other property set has the same canonical bytes as
before. The same is true of a separate 2025 three-storey sample
export before and after: it is canonical-identical.

## Corroborating height evidence

**Revit 2020, public API.** On the local Revit 2020 save of
`rac_basic`, the API reports ten `OST_StairsRailing` instances,
all of the type `SH_1100mm` (`Autodesk.Revit.DB.Architecture.RailingType`).
The type's `Railing Height` and its `Height` parameter both display
1100 mm. That is the same 1.1 m the native record reader gives and
the same value the 2024 IFC export writes. An IFC export made by
Revit 2020 from this file in the present work area contained only
project metadata, not the railings, so it is not used as a
property-set oracle.

**Older Revit exports.** The maintainer has three exports by releases
before 2024 and compared them with this change by ElementId. Every
railing in them has the height that rvt-rs now writes:

| Project and exporter | Railings | Revit's `Height` | saves compared | equal on each |
|---|---:|---|---|---:|
| `rac_basic`, Revit 2017 (IFC4, public) | 10 | 1,100 mm | 2015 to 2019 | 10 |
| `rac_advanced`, Revit 2021 (IFC2X3, the three.js r160 sample) | 22 | 1,219.2 mm | 2015 to 2020 | 22 |
| a project saved by Revit 2018 (IFC2X3, local only) | 14 | 500 mm on 8, 1,100 mm on 6 | 2018 | 14 |

The `rac_advanced` export was made from a save of 2020 or before: it has
the ElementIds of those. It repeats 13 of the railings on further
storeys, 35 in all. In the 2021 save those 13 have other ids and the
same height, and the other nine are equal by ElementId.

On `rac_advanced` 13 of the 22 are of types whose names say “900mm
Pipe”. The value follows the type's measured height, not its name.
The third project has two types of its own height each. Neither its
file nor its export is committed or distributed with the repository.

**Revit 2015** has the same field in its records, so the reader takes
it, too. On `rac_basic` 2015 the ten heights are the only thing in the
export that changes.

## Verification

- `tests/railing_height_before_2024.rs` is a new integration test.
  It exports the 2019 and 2022 `rac_basic` saves and checks, by IFC
  tag, that there are exactly ten railings and that every one has
  `Pset_RailingCommon.Height` = 1.1 m, within 1e-9 ft. When the 2024
  baseline is present it also compares every older value directly
  with its 2024 counterpart. The test is registered in
  `tests/integration/main.rs` and classified `corpus=sample-projects`
  in `tools/ci/test-targets.txt`.
- Without the corpus directory the test skips locally. With
  `RVT_REQUIRE_CORPUS=1`, as in CI, a missing directory or a missing
  2019 or 2022 fixture fails the test rather than skipping it.
- Run with the sample corpus and the strict flag: 1 passed, 0 failed.
  The other integration tests were filtered out of that run.
- `rustfmt --edition 2024 --check` passes on the changed Rust files;
  `tools/ci/verify-real-files.sh --check-only` reports the new test
  target classified and registered.
- The report and changelog are documentation; the measured candidate
  is unchanged by them.

## Evidence boundary

- Measured saves: Autodesk's `rac_basic` from 2015 through 2027.
  The older saves are the local sample corpus; they are not
  redistributed. The tests require the external corpus and fail
  loudly under `RVT_REQUIRE_CORPUS=1` when it is missing.
- Revit's own exports confirm the height on every save from 2015 to
  2020, and on nine railings of the 2021 one. Revit 2020's public API
  gives it, too. For 2022 and 2023 it's held to the 2024 export of the
  same project, which is rvt-rs's own.
- This changes railing types only. No curtain wall, door, window,
  wall, stair or other type attachment is touched, and the canonical
  comparison on the same files finds no other output change.
