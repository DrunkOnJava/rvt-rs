# RE-617: areas get `IsExternal` on Revit 2015–2023 saves (#1158)

**Date:** 2026-12-28
**Issues:** #1158
**Result:** Positive. The 25 missing values are 25 areas among the 116
`IfcSpace`s of Autodesk's `rac_advanced`, not 25 rooms. The older-schema
branch omitted `out.areas` from two existing attachment steps. Adding areas to
those steps fills exactly the 25 missing values, all `false`. No existing
value changes. A Revit-authored 2021 IFC2X3 export marks the same 116
GlobalIds `INTERNAL`, including all 25 areas.

**Artefacts:** `rac_advanced` 2019, 2022 and 2024 saves and exports (local
only); Revit 2021's own IFC2X3 export of `rac_advanced` (local only);
`rac_basic` 2016–2027 saves and exports (local only). This work installed no
Revit version and used no decompiled Autodesk code.

## 1. What was wrong

On a Revit 2019 or 2022 `rac_advanced` save, baseline rvt-rs writes 116
`IfcSpace`s. The 91 rooms have `Pset_SpaceCommon.IsExternal = false`; the 25
areas have no `IsExternal`. The 2024 save of the same project writes `false`
for all 116, with the same GlobalIds. The decoded baseline records show the
same partition: 91 `Room` records carry `m_is_external = false`, while 25
`Area` records have no such field. The 25 are `1 Service`, `2 Administration`,
`3 Cirrculation`, `4 Service`, … `25 Service` (spelling as exported).

In `recover_partition_schema_mvp`, the 2015–2023 early branch attaches native
named parameters and record `IsExternal` to walls, columns, doors, windows,
slabs, **rooms** and products. It omitted **areas**. The 2024+ branch already
includes areas in both groups.

## 2. The change

Include `out.areas` in the two existing older-schema attachment chains:
`attach_native_named_parameters` and `attach_record_is_external`. This is two
source lines; the rest of the branch is unchanged. Floors and ceilings are not
touched. No per-element default is added.

The existing attachment code already supports the source count. Areas take the
same record calculation as on 2024+, including the native last-step value:
`NATIVE_RELEASES` is `2015..=2027`, and
`src/research/partition_schema_mvp/parameters.rs:580` already treats the
native source as present on every release in that range. The area converter
does not retain a raw `IsExternal` field. Thus the change restores the omitted
group; it does not claim to recover an arbitrary saved boolean from an area
record.

## 3. Revit-authored IFC and the exact 25

The owner identified a Revit-authored IFC2X3 export of `rac_advanced` in the
three.js r160 example data. A local copy was hashed and parsed directly:
42,831,859 bytes, SHA-256
`9440a72eb2d27e3ba9edeafdcdfb71945e6baec56d5b09211bcde743de7fe0a5`.

- It contains **116** `IfcSpace` entities with **116 distinct** GlobalIds.
- The IFC2X3 `InteriorOrExteriorSpace` attribute is `.INTERNAL.` on **all
  116**; none is `.EXTERNAL.` or another value.
- Its GlobalId set equals the candidate rvt-rs IFC4 GlobalId set for the 2019,
  2022 and 2024 saves: set differences are empty in both directions for every
  pair.

Therefore the same 91 rooms **and 25 areas** identified by the rvt-rs records
are all `INTERNAL` in Revit's own 2021 export of this project. This supplies
the same-class truth that was missing from the local stock samples: no areas
are external here. The owner separately reports that a local-only Revit 2026
cloud IFC4 export of the same project gives all 116 spaces
`Pset_SpaceCommon.IsExternal = false`; that file is not retained in this
workspace, so its bytes were not independently measured here.

The 25 new values are `false`, not `true` and not a guessed class default. They
agree with the 2021 IFC2X3 `INTERNAL` classification, with the 2024
same-project records and exports, and with the owner's 2026 cloud anchor.
The rvt-rs 2021 oracle is not read at runtime; it validates the result.

## 4. Exports on both sides of the fix

Inputs:

- `2019-rac_advanced_sample_project.rvt` — SHA-256
  `3f6ec9f4650766b84c99c8d36db54b79d35ee3e570016a64461b2859cceff7f8`
- `2022-racadvancedsampleproject.rvt` — SHA-256
  `430176be888c85e1af36e4477cde23b73dc83f70ea48315a52e3ab93083fefe6`
- `2024-racadvancedsampleproject.rvt` — SHA-256
  `ff791052979d8f0acd51c35da1f9976f3357c10495b96fa322dca7555dfe5afc`

Baseline and candidate binaries were built from the same source revision,
before and after the two-line patch. Both sides used the same CLI options and
fresh output directories; no corpus file was edited.

| Check for 2019 and 2022 saves | Baseline | Candidate | 2024 anchor |
| --- | ---: | ---: | ---: |
| Spaces with GlobalId | 116 | 116 | 116 |
| `Pset_SpaceCommon.IsExternal = false` | 91 | 116 | 116 |
| `= true` | 0 | 0 | 0 |
| property absent | 25 | 0 | 0 |

- Existing values changed: **0**. Spaces removed: **0**. Other space payload
  changes: **0**.
- Newly present values: **25** per old save, all candidate `false` and all
  2024-anchor `false`. Candidate-versus-2024 mismatches: **0**.
- All 116 GlobalIds match the 2019, 2022 and 2024 reference sets and the
  Revit-authored 2021 IFC2X3 set.
- The only remaining payload difference between a newly filled 2019/2022 space
  and the 2024 anchor is `Qto_SpaceBaseQuantities.Height` on those 25. It was
  already an old-versus-2024 baseline difference and is unchanged here. It is
  outside this work; no height, volume or other reserved quantity is touched.

## 5. Non-regression and limits

`compare_timestamps.py` removed only the IFC header timestamp and the
`IFCOWNERHISTORY` timestamp, then compared all remaining lines. It reported
`IDENTICAL_AFTER_TIMESTAMP_NORMALIZATION` for:

- `rac_advanced` **2024**, the unchanged modern control (306,060 lines).
- `rac_basic` **2016, 2017, 2018, 2019, 2020, 2021, 2022, 2023, 2024, 2025,
  2026, 2027** — 12 earlier saves plus four modern saves. Their line counts were
  31,194; 31,194; 31,194; 31,194; 31,327; 31,314; 31,322; 31,244; 32,433;
  34,017; 34,017; 34,004.

The advanced 2019 and 2022 outputs differ by exactly **+25 lines** each
(291,989 → 292,014 and 296,747 → 296,772), being the 25 restored properties. No
other space changes; the other baseline/candidate comparisons above find no
change to existing values or space payload.

The checked-in test `tests/older_area_is_external.rs` exercises the candidate
on the 2019, 2022 and 2024 saves. It asserts 116 values, all false, for each,
and exact GlobalId→value equality of the two older maps with the 2024 map. It
is corpus-gated by `RVT_OLD_AREA_CORPUS_DIR` and skips when the local files are
absent.

## 6. Revision and checks

Publication branch: `fix/1158-old-room-isexternal`, base
`c7f39a9e2440f139bef3697deefca0056bb58ab6`, with only the WP19 patch (source,
test and module registration, CI target, changelog and this report). Later
`main` commits are not included in the publication branch. The older/newer
comparisons in §4–§5 were generated with the same patched source logic before
that publication-base rebase; the final branch was built and tested as recorded
below.

```text
RVT_OLD_AREA_CORPUS_DIR=<task>/samples \
  CARGO_PROFILE_DEV_DEBUG=0 cargo test -j 4 --test integration older_area_is_external
```

Final publication-base run (2026-12-28): built on `c7f39a9e`, **1 passed;
0 failed; 460 filtered out**, finished in 84.61 s (log
`out-candidate/test-older-area-is-external-publication.log`; Cargo exit code
0). The target is declared as `local older_area_is_external` in
`tools/ci/test-targets.txt`, as required for every `tests/*.rs` target;
`tools/ci/verify-real-files.sh --check-only` reports every target is classified
and merged. `rustfmt --edition 2024 --check` on the changed Rust files,
`git diff --check`, and the changelog-fragment check pass.
