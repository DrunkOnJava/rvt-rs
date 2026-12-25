# RE-646: a family type's Manufacturer before Revit 2024 is in its saved parameter slot

**Date:** 2026-12-26
**Issues:** #1158
**Status:** Positive for `Pset_ManufacturerTypeInformation.Manufacturer` on Revit
2016 to 2023 saves of Autodesk's `rac_basic` sample. Old-release door Fire Rating
remains unverified and unchanged.
**Artefacts:** local copies of Autodesk's public `rac_basic` and `rst_basic`
samples saved by Revit 2016 to 2027 (the `tools/fetch-autodesk-samples.sh`
files). No old-save Revit IFC export is at hand for these runs.
**Run:** local only; no Measure run and no GitHub write.

## 1. What was missing

On `rac_basic`, rvt-rs before this change wrote no
`Pset_ManufacturerTypeInformation` on saves from Revit 2016 to 2023, and 23 such
sets on each save from 2024 to 2027. Each of the newer exports has 66
`Manufacturer` properties: the 23 `IFCLABEL` values of those sets and 43
`IFCTEXT` values in the elements' `RvtElementRecordGeometry` property sets.
`rst_basic` has none in any release.

The 2024-and-later path reads the type's value block in the type table
(`partition_type_parameters::type_text_parameters`, RE-354). The 2015 to 2023
partition branch returns before that call. Saving a Manufacturer in those files
instead uses the family type's saved built-in parameter slot, `-1010108`
(RE-207, RE-515). `builtin_parameter_names` had no row for it, so the slot in
the type's `FamilyParams` stayed unnamed and unresolved, and the saved-parameter
readers only look for parameters the file defines; an old save does not define
this built-in parameter.

## 2. Measurements

On the 2019 `rac_basic` save every one of the 142 `FamilySymbol` records was
read. Twenty-eight slots carry parameter id `-1010108`; 24 hold a non-empty
string, and 4 are empty. The string is the slot's `m_str` field; its double,
integer and ElementId fields are empty. Examples are type 211807 / 213558
`Kohler`, 287141 `Caroma`, 698708 `TOTO`, 754016 `Cooper Industries, Inc.`,
778223 `Tankworks`, 802440 `Litecontrol`, 776839 `SolarWorld`, 288367 `TOTO`.
For each of the 17 type ids that the 2024 sample exports, that value is the
Manufacturer the 2024-and-later path already writes for the type.

The candidate exports for 2019, 2022 and 2023 each write the same 23 type sets
and the same Manufacturer values. A 2024 spot check of nine type ids (211807,
496586, 754016, 856591, 856593, 856595, 856597, 856599, 937021) still finds
the same `-1010108` string slots; seven of the 24 ids belong to types the 2024
export does not place. The 23 `Pset_ManufacturerTypeInformation` sets of the
2024 `rac_basic` export carry these nine values:

| Manufacturer | types |
|---|---:|
| Caroma | 1 |
| Cooper Industries, Inc. | 6 |
| Kohler | 2 |
| Litecontrol | 1 |
| Miele Australia Pty.Ltd. | 7 |
| Miele Australia Pty. Ltd. | 1 |
| SolarWorld | 1 |
| TOTO | 3 |
| Tankworks | 1 |

## 3. The change

- `builtin_parameter_names` gains `-1010108 Manufacturer`, Identity Data,
  `Kind::Text`, slot field `m_str`, local-only.
- `native_element_parameters::read_builtin_property_values` reads selected ids
  with the built-in table alone, without requiring a definition caption in the
  file. Its `accepts` and `inherits` arguments have the same roles as in
  `read_property_values`.
- `partition_schema_mvp::saved_type_manufacturers` collects the type ids the six
  old-branch element groups name in `TYPE_ID_FIELD`, reads the type's own
  `String` parameter with id `-1010108`, and returns `Manufacturer` per type.
  The old branch attaches those values through `attach_type_text_parameters`
  before returning, as the 2024 branch does with the type table. Releases
  2024 to 2027 take the unchanged path. The scope is Revit 2015 to 2023, the
  releases whose elements' saved parameters are read.

## 4. Baseline and candidate

The same binary-free export command (`rvt-ifc --no-saved-meshes`) was run on
all 25 local sample saves before and after the change.

| saves | sets before | sets after | `Manufacturer` properties before → after |
|---|---:|---:|---:|
| `rac_basic` 2016, 2017, 2018, 2019 | 0 | 23 | 0 → 66 |
| `rac_basic` 2020 (two files), 2021, 2022, 2023 | 0 | 23 | 0 → 66 |
| `rac_basic` 2024, 2025, 2026, 2027 | 23 | 23 | 66 → 66 |
| every `rst_basic` 2016 to 2027 (12 files) | 0 | 0 | 0 → 0 |

After the change the 2019 and 2022 saves carry the same value histogram as the
2024 export, shown in section 2. The export of every one of the 16 unchanged
files (all `rst_basic`, and `rac_basic` 2024 to 2027) is byte-identical once the
two timestamp lines (`FILE_NAME`, `IFCOWNERHISTORY`) are removed. On each of the
nine changed old `rac_basic` exports, the only entity-shape differences are 23
added `IFCPROPERTYSET('...', 'Pset_ManufacturerTypeInformation')` sets, 23 added
`IFCPROPERTYSINGLEVALUE` `IFCLABEL` values, 23 type objects gaining one property
set reference (10 `IFCBUILDINGELEMENTPROXYTYPE`, 6
`IFCDISTRIBUTIONELEMENTTYPE`, 7 `IFCLIGHTFIXTURETYPE`), and the 43
`RvtElementRecordGeometry` sets gaining one `IFCTEXT` `Manufacturer` property
each. No other entity changes shape.

## 5. Limits and door Fire Rating

No Revit-exported IFC of an old `rac_basic` save is local. The oracle for the
typed Manufacturer values is rvt-rs's 2024 to 2027 export of the same sample,
which reads the type table already validated against Revit's own exports
(RE-354), together with the exact match of the saved string values to the
Manufacturer of those types. This is a same-sample, cross-save comparison, not
a new Revit 2020 export.

Old-release door Fire Rating is not changed. `-1001206 Fire Rating` already has
its `m_str` slot field in the built-in table (RE-515), but none of the local
2019, 2022 or 2023 `rac_basic` family types, nor the eight `FamilySymbol`s of
the committed Revit 2020 door/window fixture, has a `-1001206` slot. All 25
sample exports have zero `FireRating` values before and after this change; the
2024 `rac_basic` save has none either. An old-release door family that stores a
Fire Rating in that slot (or as a family parameter captioned `Fire Rating`)
should be compared with a Revit 2020 export before a rule is written for it.

## 6. Checks

- `RVT_SAMPLE_PROJECTS_DIR=…/corpora/sample cargo test --test integration
  old_type_manufacturer -- --nocapture`: 2 passed (`rac_basic` 2019 and 2023),
  in 8.80 s.
- `rustfmt --edition 2024 --check` on the seven changed Rust files: clean.
  `cargo fmt --all` on this Windows checkout stops with OS error 206 (file name
  too long) before formatting, so rustfmt was run directly on those files.
- `cargo clippy --lib --test integration -- -D warnings`: the only diagnostic is
  a pre-existing `clippy::manual_range_contains` in untouched
  `src/research/partition_area_boundaries.rs:244` (clippy 1.97.0). With that
  lint allowed, the library and integration test compile warning-free.
- `python3 tools/release/changelog.py check`: 54 fragments, each valid.

Regression tests are in `tests/old_type_manufacturer.rs` (registered in
`tests/integration/main.rs` and `tools/ci/test-targets.txt`), and the changelog
fragment is `changelog.d/fixed/older-type-manufacturer.md`.
