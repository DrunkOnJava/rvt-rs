# RE-618: Beams cut back before 2024 — gross and net areas and volumes, and the two section areas left out

**Date:** 2026-12-28
**Issues:** #1158
**Status:** Positive. On every local Revit 2016–2023 `rst_basic` save the nine cut beams that had no base
quantities get `GrossSurfaceArea`, `NetSurfaceArea`, `GrossVolume` and `NetVolume` equal to the 2024 save.
`CrossSectionArea` and `OuterSurfaceArea` are left out on every cut beam of those saves, by the owner's
ruling of 2026-12-28; the 2024–2027 saves keep all six. `Length` is not changed (separate question, §6).
**Artefacts:** `2019-rst_basic_sample_project.rvt` (SHA-256 `2d05d5249c6bd2d5d82661f2e640506c7d9bb33b796c59ee16e84df2192b1de9`),
`2024-rstbasicsampleproject.rvt` (`aab838f861e0473be1cbb00e3ec57a20bc53fc16e1cec4c5d049bb401fcc616e`), all the local stock
`sample` saves of 2016–2027 (25 `.rvt` files), and Revit 2020's own IFC4 export of `rst_basic` (WP01, made through
Revit's public API with `ExportBaseQuantities=true`; SHA-256 `10ea5bc3bf49f09f6ca9c3c0e4fde7f90edf6ee06e00950c1b1bf85fefa4c695`).
All are local only; no `.rvt` or export is committed.
**Run:** local only, no CI run. Base commit `3d54e57c8ff499de4dd0b1b1f74480509bd584d1` (upstream `main`, 2026-12-28).

## 1. What was missing

Comparing rvt-rs's export of `2019-rst_basic_sample_project.rvt` with that of `2024-rstbasicsampleproject.rvt`, nine
`IFCBEAM`s of the 2019 save had only `Qto_BeamBaseQuantities.Length`, where the 2024 save has seven names
(`Length`, `CrossSectionArea`, `OuterSurfaceArea`, `GrossSurfaceArea`, `NetSurfaceArea`, `GrossVolume`, `NetVolume`):

`1175914`, `1175953`, `1176088`, `1176129`, `1196823`, `1196827`, `1196831`, `1196835`, `1417434`.

They are the beams whose saved body is cut back to a joined column on the 2015–2023 path
(`RvtElementRecordGeometry.BodySource = partition_element_record_column_cut`). The RE-423 saved-mesh base-quantity
step (`src/ifc/saved_meshes.rs`, `beam_lines`) accepted only `BodySource = partition_beam_axis` beams, so those nine
never reached it; `Length` came from the record. Of the 372 tagged beams/members in the 2019 save
(370 `IFCBEAM` + 2 `IFCMEMBER`), 31 are column-cut; 22 of the 31 also have no six quantities in the 2024 save.

| export | beams with seven names | beams with `Length` only | `IFCMEMBER` with no Qto | beams with `GrossSurfaceArea`+`NetSurfaceArea`+`GrossVolume`+`NetVolume` |
|---|---:|---:|---:|---:|
| 2019 baseline (before) | 162 | 208 | 2 | 162 |
| 2019 after this change | 0 | 199 | 2 | **171** |
| 2024 save (anchor, unchanged) | 171 | 199 | 2 | 171 |

On the 2019 save `CrossSectionArea` and `OuterSurfaceArea` are now written for no beam, and the 171 beams have
`Length` plus the four gross/net names; `Length` is untouched everywhere.

## 2. The change

- `src/ifc/saved_meshes.rs` (`attach_impl`) selects `BodySource = partition_element_record_column_cut` beams into
  `column_cut_beams` beside `beam_lines`, and for a beam with a whole, closed flat-faced saved-mesh prism pushes its
  `BeamQuantities` into the same `beams` list the RE-423 step uses. Only the nine meshes pass `beam_mesh_quantities`;
  the other 22 column-cut beams have no closed prism (as in the 2024 anchor).
- `add_beam_quantities` now takes the release and, on `CUT_BEAM_SECTION_AREAS_LEFT_OUT_REVIT_VERSIONS` (2015–2023),
  gives a cut beam only `GrossSurfaceArea`, `NetSurfaceArea`, `GrossVolume` and `NetVolume`. A beam is cut when its
  mesh prism is shorter than its length by more than one part in a thousand (`beam_is_cut_back`: prism length =
  volume / cross-section area against the held `Length`, else `AxisLength`; an unknown length counts as cut). On the
  2019 save all 171 beams that receive the four are cut, by 2.2 to 19.4 parts in a hundred (volume / (cross-section
  area × `Length`) = 0.806–0.978); no beam reaches 0.999. The four already on the 162 beams of that save stayed and
  equal the 2024 save's; held values are never overwritten.
- `tests/beam_base_quantities_before_2024.rs` (new) checks, for `RVT_SAMPLE_PROJECTS_DIR`: 2024 keeps all six on 171
  beams; the 2019 save has the four on exactly those 171 with values equal to 2024 (≤ 1e-9), has neither section
  area on any `IFCBEAM`, keeps `Length` equal to 2024 for those 171, and the five beams of §3 have neither section
  area on 2019 and both on 2024. The test is wired in `tests/integration/main.rs` and
  `tools/ci/test-targets.txt` (`real … corpus=sample-projects`).

## 3. Revit 2020's own numbers for the two names that are left out

Revit 2020's own export (WP01) writes `CrossSectionArea` and `OuterSurfaceArea` for 14 of the 372 beams, and for five
cut beams differently from the 2024 save. With `Length` they are:

| tag | Revit 2020 `CrossSectionArea` (raw) | Revit 2020 `OuterSurfaceArea` (raw) | Revit 2020 `Length` (raw) | 2024 `CrossSectionArea` | 2024 `OuterSurfaceArea` | 2024 `Length` |
|---|---:|---:|---:|---:|---:|---:|
| 1417434 | 0.440024999908567 | 308349.999939074 | 50.0000000000049 | 0.0075 | 1.1734 | 3.0 |
| 1417290 | 0.436365000000001 | 305910.000000023 | 50.0000000000038 | 0.0075 | 1.16364 | 2.9738 |
| 1417323 | 0.430049999999994 | 301700.000000018 | 50.0000000000038 | 0.0075 | 1.1468 | 3.0 |
| 1417422 | 0.436365000000018 | 305910.000000041 | 50.0000000000049 | 0.0075 | 1.16364 | 3.0 |
| 1417436 | 0.419025000000007 | 294350.000000035 | 50.0000000000054 | 0.0075 | 1.1174 | 3.0 |

The raw 2020 numbers are as emitted. As WP01's report (§7) found, that export is unit-inconsistent: `Length` comes
out in mm, `OuterSurfaceArea` at 10⁶ times the m² figure, `GrossSurfaceArea` as `OuterSurfaceArea + 2 ×
CrossSectionArea` (raw), `GrossVolume` at 10³ times m³; the Net pair agrees with the 2024 save (for these five,
`NetSurfaceArea` 1.1884, 1.17864, 1.1618, 1.17864, 1.1324 and `NetVolume` 0.022001, 0.021818, 0.021502, 0.021818,
0.020951). Even after scaling, the 2020 `OuterSurfaceArea` is 0.30835, 0.30591, 0.30170, 0.30591, 0.29435 m² against
the 2024 save's 1.1734, 1.16364, 1.1468, 1.16364, 1.1174, and its `CrossSectionArea` is 0.419–0.440 against 0.0075.
So both names conflict whether the raw values or the scaled ones are taken. The Net pair agrees with the 2024 save
on all five, and for 1417434 (one of the nine) `NetSurfaceArea` 1.1884, `NetVolume` 0.022001 and the scaled
`GrossVolume` 0.022001 still agree with the 2024 save's gross/net areas and volumes: only the two section areas and
`Length` conflict. (`GrossSurfaceArea` as emitted is `OuterSurfaceArea + 2 × CrossSectionArea` on the export's
mixed footing and normalises to neither figure.)

## 4. Why the two names are left out on every cut beam

The owner's ruling (issue #1158 comment 8135718870) is: leave `CrossSectionArea` and `OuterSurfaceArea` out on every
beam of these old saves that something cuts, where the file cannot tell the conflicting beams from the others. The
2019 save does not: the four saved-graphics beams that already had six quantities and the conflicting 1417434 are
`Timber_50 x150 _ContentGenerator` beams of the same section, `AxisLength` and `BodySource` as their neighbours, and
Revit 2020's own export itself gives seven quantities to 1417290, 1417323, 1417422, 1417436, 1417434 while its next
identical twins 1417292, 1417294, 1417432 get only `NetSurfaceArea` and `NetVolume`. All 171 beams that get the four
quantities here are cut on the old saves (§2), so the rule leaves both names off all 171: the 162 that had them
lose them (and keep their other quantities), and the nine get only the four. The 2024–2027 saves are unchanged and
keep all six on the same 171.

## 5. Measured result

- 2019 save: 372 tagged beams/members, 171 with the four gross/net names, 0 with either section area, values equal
  to the 2024 save (≤ 1e-9) on all 171, `Length` unchanged (baseline vs after: 0 differences).
- Every one of the eight local stock RST saves 2016–2023: the same 171 tags get the four, the same 162 tags lose
  `CrossSectionArea` and `OuterSurfaceArea`, no other value changes (`out-sweep/comparison-owner.json`).
- Full 25-save sweep of the local stock `sample` folder (2016–2027; baseline is the commit before this change, the
  candidate is this change): 8 files `beam-qto-changed` (all RST 2016–2023: +four on 9, −two on 162, 0 changed, 0
  lost other names), 17 files timestamp-only (13 `rac_basic`/`racbasicsampleproject` saves of 2016–2027 and the four
  RST saves 2024–2027); 0 export errors, 0 other differences. Byte-level only the `IFCOWNERHISTORY` epoch differs
  in the 17.
- Gates: the focused test `tests/beam_base_quantities_before_2024.rs` passes; the `beam_` integration filter passes;
  `tools/release/changelog.py check`, `tools/ci/verify-real-files.sh --check-only` and
  `rustfmt --edition 2024 --check` on the touched files pass.

## 6. `Length` — not changed here

The owner keeps the `Length` of 1417434, 1196823, 1196827, 1196831 and 1196835 for a separate change. Today all five
write the 2024 save's `Length` on the old saves as well: 3.0 for 1417434 and 1.5 for the four 11968xx. Revit 2020's
own export writes `Length` 50.0000000000049 (0.05 m after mm→m), 1208.5, 1208.54087955305, 1208.5 and
1208.54087955305 respectively (1.2085 / 1.20854087955305 m for the 11968xx four; 0.05 m for 1417434 equals the
section width and its `CrossSectionArea` is the volume over that length). No Revit-authored 2024 or newer beam export
is available locally to say which value Revit 2024 writes. A second change would therefore need that oracle, or an
owner decision, before it can pick a value. Nothing about `Length` is changed in this report.

## 7. Limitations

- Only the local stock `sample` corpus (2016–2027) and the single Revit 2020-authored WP01 oracle were measured; no
  other acquired older IFC export with `Qto_BeamBaseQuantities` was available locally.
- The 2019 save's nine gained values were checked against the project's 2024 rvt-rs export (the 2024 anchor); Revit
  2020's own export corroborates the Net pair on all nine and, for the four 11968xx, the `OuterSurfaceArea` and
  gross/net volume after the unit scaling of §3. Its `GrossSurfaceArea` is on a mixed footing and normalises to
  neither figure; for 1417434 the outer and section areas conflict with 2024 as §3 shows, and for the four 11759xx
  it writes only the Net pair.
- The other 22 column-cut beams have no closed saved-mesh prism and no six quantities in the 2024 save; they are not
  touched. The two `IFCMEMBER`s (1404374, 1404375) never have these names and are not touched.
- Pre-existing differences to the 2024 save were left alone: 2016's 35 `Length` values, and `Length` on 46 of the 47
  beams where Revit 2020's export gives all seven quantities.
- No Revit version was installed; only Revit-authored exports made locally through Revit's public API were used, and
  no decompiled Autodesk code.

## 8. Reproduce

```bash
# base 3d54e57c8ff499de4dd0b1b1f74480509bd584d1, plus the commit that adds this report
export RVT_SAMPLE_PROJECTS_DIR=.tmp-rvt-verify/corpora/sample
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_TARGET_DIR=.tmp-rvt-verify/issue1158-wp20-beam-quantities/target
cargo test --test integration beam_base_quantities_before_2024 -j4
# export every sample save with the built rvt-ifc and compare with the parent commit's binary
```
