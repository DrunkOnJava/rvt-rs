# RE-647: old-save family Manufacturer and door Fire Rating from built-in parameter slots

**Date:** 2026-12-28
**Issues:** #1158
**Status:** Positive for `Pset_ManufacturerTypeInformation.Manufacturer` on
saves written by Revit 2016 to 2023, and for `Pset_DoorCommon.FireRating` on
Revit 2015 to 2020 saves whose door types hold the built-in Fire Rating slot.
Releases 2021 to 2023 are left unchanged: their Revit export also writes a
non-standard door `FireRating` this exporter does not produce (section 5).
**Artefacts:** local copies of Autodesk's public `rac_basic` and `rst_basic`
samples saved by Revit 2016 to 2027; a local copy of Autodesk's public
`rac_advanced` sample saved by Revit 2019; Revit-authored IFC exports of
`rac_basic` (Revit 2019 and 2020) and `rac_advanced` (Revit 2019 and 2021);
and a locally authored Revit 2020 door/window fixture. No corpus file is
committed.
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

For Fire Rating, `-1001206 Fire Rating` already has its `m_str` slot field in
the built-in table (RE-515), but the old branch never reads a type's built-in
slot for it. The 2024-and-later branch reads a parameter captioned
`Fire Rating` (`attach_saved_fire_ratings`), which those saves do not define
for the value. On Revit 2019 to 2020 (and the older slot layout) the value is
the type's saved built-in slot `-1001206`, which Revit's own export writes as
`Pset_DoorCommon.FireRating` on the doors. All 25 local sample exports have
zero such values before and after this change; the value-bearing oracle is
`rac_advanced` (2019) and the local 2020 door/window fixture.

## 2. Measurements: Manufacturer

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
the same `-1010108` string slots; seven of the 24 non-empty ids belong to types
the 2024 export does not place. The 23 `Pset_ManufacturerTypeInformation` sets
of the 2024 `rac_basic` export carry these nine values:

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

### Where Revit's own older exports put Manufacturer

Ownership was read from the Revit-authored IFC exports: a property set is on
an element when an `IFCRELDEFINESBYPROPERTIES` names it, and on a type when a
type object lists it directly.

- **Revit 2017, `rac_basic`** (owner's export, reported in the owner's review;
  not present locally): `Pset_ManufacturerTypeInformation` is on elements and
  on no type. It also has it on 12 walls and 9 pieces of furniture, which no
  later release does. Those walls and furniture are left out, as the owner
  asked.
- **Revit 2019, `rac_basic`** (local Revit-authored IFC4 export, Exporter
  19.0.0.405): 52 sets, all on elements — 24 `IFCBUILDINGELEMENTPROXY`, 10
  `IFCLIGHTFIXTURE`, 9 `IFCFURNITURE`, 9 `IFCFLOWTERMINAL` — and none on a
  type.
- **Revit 2020, `rac_basic`** (local Revit-authored IFC2X3 export, Exporter
  20.0.0.377): 62 sets — 52 on elements (24 `IFCBUILDINGELEMENTPROXY`, 19
  `IFCFLOWTERMINAL`, 9 `IFCFURNISHINGELEMENT`) and 10 directly on
  `IFCBUILDINGELEMENTPROXYTYPE` type objects. No light-fixture or furniture
  type has one.
- **Revit 2023 and 2024, `rac_basic`**: on the types and not on elements
  (owner's review for 2023; rvt-rs's 2024 type-table export for 2024).

The owner accepted that, because an IFC element takes over what its type says,
the type is the right place on every release, and that the candidate should
write it on the type throughout. This report therefore records where the older
Revit exports differ without reproducing those element-level placements or
Revit 2017's walls and furniture.

## 3. Measurements: Fire Rating

**Revit 2019 `rac_advanced`.** The local copy of Autodesk's public sample
(saved by Revit 2019; SHA-256
`3f6ec9f4650766b84c99c8d36db54b79d35ee3e570016a64461b2859cceff7f8`) has ten
door family types whose `-1001206` slot holds the string `20 Minute`. Revit
2019's own default IFC4 export of it (`Exporter 19.0.0.405`) writes ten
`FireRating` properties, all `IFCLABEL('20 Minute')` in
`Pset_DoorCommon`, all related to ten `IFCDOOR` instances. No door type holds a
`FireRating`, and the export has no `Pset_ConcreteElementGeneral` sets. The
candidate writes exactly the same ten doors, identified by their IFC GlobalIds
(the set of owner GlobalId, class, set name and value is equal to Revit's),
and no type-level value.

**Revit 2020 authored fixture.** FamilySymbol 3522 holds
`WP17-SYMBOL-EI90` in its `-1001206` string slot; its two door instances
(3540 and 3541) have no such slot of their own. Revit 2020's own IFC4 export
of the fixture writes three `Pset_DoorCommon.FireRating` values with that
text: one on each of the two doors and one on their door type. The candidate
writes the same three values, the two element values being the type text
copied to both doors and the third on the type object.

**Revit 2021 `rac_advanced`.** The public three.js IFC export of
`rac_advanced` (Exporter 21.x; the file's public copy) writes 14 entities with
`FireRating` = `20 Minute`: ten doors and four `IFCDOORSTYLE` types. Each
carries it in two sets, `Pset_DoorCommon` and `Pset_ConcreteElementGeneral`,
making 28 values in all. That second placement is deliberately **not**
matched here; see section 5.

## 4. The change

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
- `partition_schema_mvp::attach_saved_builtin_fire_ratings` reads the door and
  window types' saved `-1001206` string values on Revit 2015 to 2020
  (`SAVED_TYPE_FIRE_RATING_REVIT_VERSIONS`). On **Revit 2015 to 2019** the text
  is attached as the element's own named `Pset_DoorCommon.FireRating` property
  and no type-level value is set, matching Revit 2019's element-only export.
  On **Revit 2020** it is attached as the type text that the export already
  copies to both instances and the type, matching the 2020 export. Releases
  2021 to 2023 do not run this reader and keep their previous output; 2024 to
  2027 keep the unchanged captioned-parameter path.

## 5. Baseline and candidate

The same binary-free export command (`rvt-ifc --no-saved-meshes`) was run on
all 25 local sample saves with the baseline binary and the candidate binary,
both built on this branch's base `c7f39a9e`: the baseline is that commit, the
candidate is the combined branch. Entity ids shift when a property is inserted,
so the two exports of each file were compared as multisets of entity shapes
after replacing every `#id` reference and dropping the two timestamp lines.

| saves | Manufacturer sets before | after | `Manufacturer` properties before → after |
|---|---:|---:|---:|
| `rac_basic` 2016, 2017, 2018, 2019 | 0 | 23 | 0 → 66 |
| `rac_basic` 2020 (two files), 2021, 2022, 2023 | 0 | 23 | 0 → 66 |
| `rac_basic` 2024, 2025, 2026, 2027 | 23 | 23 | 66 → 66 |
| every `rst_basic` 2016 to 2027 (12 files) | 0 | 0 | 0 → 0 |

Every one of the 25 saves has zero `FireRating` properties before and after;
`rac_basic` has no saved Fire Rating on any release. The value-bearing checks
are the separate 2019 `rac_advanced` and 2020 fixture exports in section 3.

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
each. No other entity changes shape. That comparison found exactly the same
counts on the final branch for all 25 files: 16 identical after dropping the
two timestamp lines, nine with exactly the 23/23/43 added shapes and the 43
geometry property sets plus 23 type objects gaining one reference each.

### Limits

- **Manufacturer oracle.** No Revit-exported IFC of an old `rac_basic` save
  was compared value by value with this candidate. The oracle for the typed
  values is rvt-rs's 2024 to 2027 export of the same sample, which reads the
  type table already validated against Revit's own exports (RE-354), together
  with the exact match of the saved string values to the Manufacturer of those
  types. This is a same-sample cross-save comparison plus the Revit 2019/2020
  placement observations above; the owner's Revit 2017 observations are the
  owner's own.
- **Fire Rating oracle.** The 2019 `rac_advanced` Revit export and the locally
  authored 2020 fixture are the only Revit-authored value checks. No Revit
  2015 to 2018 file holding the slot was exported here; they use the same gate
  and saved-slot path, with no value-bearing oracle. The 2020 fixture is a
  small authored model, not Autodesk's sample.
- **2021 to 2023 excluded.** Revit 2021's own `rac_advanced` export writes
  `FireRating` on doors and door types in both `Pset_DoorCommon` and
  `Pset_ConcreteElementGeneral`. rvt-rs's standard property-set table (from
  buildingSMART's IFC4 specification) defines no `FireRating` in
  `Pset_ConcreteElementGeneral` and does not apply that set to a door or door
  style; it also writes the type as `IFCDOORTYPE`, not Revit 2021's
  `IFCDOORSTYLE`. Emitting those extra type and concrete-element properties
  would be a separate, exporter-specific change, not this saved-slot reader.
  Revit 2021 to 2023 therefore remain unchanged, and `rac_basic` 2021 to 2023
  remain at zero `FireRating` values.

## 6. Checks

- Focused `old_type_manufacturer` regression tests on the combined branch:
  `cargo test --test integration old_type_manufacturer -- --nocapture` ran
  three tests, all passed (`3 passed; 0 failed; 460 filtered out`, 24.66 s)
  with `RVT_SAMPLE_PROJECTS_DIR` pointing at a copy of the three local saves;
  tests cover `rac_basic` 2019 and 2023 Manufacturer and Revit 2019
  `rac_advanced` element-only Fire Rating. The test file is
  `tests/old_type_manufacturer.rs`.
- `rustfmt --edition 2024 --check` on the changed Rust files: clean.
  `cargo fmt --all` on this Windows checkout stops with OS error 206 (file name
  too long) before formatting, so rustfmt was run directly on those files.
- `cargo clippy --lib --test integration -- -D warnings`: the only diagnostic
  is a pre-existing `clippy::manual_range_contains` in untouched
  `src/research/partition_area_boundaries.rs:244` (clippy 1.97.0); with that
  lint allowed, the library and integration test compile warning-free.
- `python3 tools/release/changelog.py check`: each fragment valid.

Regression tests are in `tests/old_type_manufacturer.rs` (registered in
`tests/integration/main.rs` and `tools/ci/test-targets.txt`), and the changelog
fragments are `changelog.d/fixed/older-type-manufacturer.md` and
`changelog.d/fixed/older-door-fire-rating.md`.
