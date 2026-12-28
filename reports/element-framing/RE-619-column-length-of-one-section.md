# RE-619: before Revit 2024, a column has a `Length` only where it is solid and one section

**Date:** 2026-12-28
**Issues:** #1158 (older columns lack `Qto_ColumnBaseQuantities.Length`); the rule was approved by @DrunkOnJava in issue comment 8135718870
**Files:** Autodesk's Revit 2020 `rac_basic_sample_project.rvt` and `rstbasicsampleproject.rvt`, with Revit 2020's own IFC4 exports made by @WallanceLee's public-API oracle. Boundary observations on Autodesk's Revit 2016 to 2027 `rac_basic` and `rst_basic` saves. The 2020 files and the two reference exports have these SHA-256s:

| file | SHA-256 |
|---|---|
| `2020-rac_basic_sample_project.rvt` | `9806069bce0349355dcd08905160ffcb71367dbe8ee575e7ec9499db83bb3633` |
| `2020-rstbasicsampleproject.rvt` | `64ed91306a7ffbe2bf66fa0700d6109a7b199c56034361cb6b951d98c5c136c5` |
| oracle `rac2020-col-qto-ifc4.ifc` | `38d7ae158ade9c8d260f3693ead4dd23ca5282952811147cb4532470754a5c18` |
| oracle `rst2020-col-qto-ifc4.ifc` | `10ea5bc3bf49f09f6ca9c3c0e4fde7f90edf6ee06e00950c1b1bf85fefa4c695` |

**Reader:** `add_section_column_lengths`, `constant_section_volume`, `column_end_areas` and `COLUMN_SECTION_LENGTH_REVIT_VERSIONS` (`src/ifc/saved_meshes.rs`); `solid_without_hole` and `volume_without_hole` (`src/ifc/mesh_volume.rs`)
**Status:** positive on the only same-year column oracle available, Revit 2020. On its 33 columns the new rule writes `Length` on exactly the 20 where Revit 2020's IFC4 export has it, with the same values, and writes none of the 13 where Revit omits it. For 2019 there is no same-year column oracle; on the 2019 save the candidate emits the same 20 tags, which are candidate-output observations only. For 2021 to 2023 there is also no same-year column oracle, and 2024 to 2027 outputs are unchanged by the version gate.

## 1. The question

Revit 2024 writes `Length` for every column, including hollow HSS columns and a round drop-cap. Older saves do not. On the two Autodesk samples saved by Revit 2020, the 2024-style quantity `Qto_ColumnBaseQuantities.Length` is present on only 20 of 33 columns. The owner's narrowed rule for the older files is: write it only where the column has the same section along its height and is not hollow. That excludes the 12 hollow HSS columns and the drop-cap.

Before this change, the older-file column path already gave `Length` to flat prisms and to shortened column boxes. It found only the square column `1173925` on the 2020 saves: 0 of the 3 `rac_basic` columns and 1 of the 30 `rst_basic` columns.

## 2. The rule from the saved mesh

For a column with no `Length`, on a save from 2015 to 2023, the reader adds the height between the saved mesh body's lowest and highest vertices when both of these hold:

- **Not hollow.** The body is one closed solid without a hole: `solid_without_hole` accepts the welded mesh after rvt-rs's closed-edge and single-component checks, and its Euler characteristic is 2, `2V - T = 4` for `V` welded vertices and `T` triangles. A through-hole in a closed surface has characteristic 0, so the 12 HSS bodies are rejected even though their side area and volume match a solid bar of their height.
- **Same section.** `constant_section_volume` requires both end areas to be positive and

  ```text
  | A * height - volume | <= 0.001 * volume
  ```

  where `A` is the plan area of each of the bottom and top ends. `column_end_areas` sums the triangles whose three vertices all lie within `COLUMN_LENGTH_TOLERANCE_FEET` = 0.001 ft (0.3048 mm) of the bottom and top of the body. The tolerance and the 0.1% volume tolerance are the existing ones used by the newer-file column rule (RE-645); no new limit or cap is introduced.

The `Length` written is that height. Existing `Length` values are never replaced; the new pass only adds a missing `Length` to an existing `Qto_ColumnBaseQuantities` or creates a set holding only `Length`. It changes no other quantity.

This is an inferred geometric test, not a reconstruction of the proprietary exporter. The end-area and volume identity is a necessary condition for a vertical prism of constant section; it is not a proof for every possible curved or irregular section. It is the test the owner approved from the measured cases below.

## 3. Measured on the 2020 saves

The saved body distinguishes the three groups:

| column (Revit 2020) | kind | welded V | triangles T | 2V-T | pieces | bottom / top area, ft^2 | volume, ft^3 | result |
|---|---|---:|---:|---:|---:|---:|---:|---|
| `708715` | L-angle | 569 | 1134 | 4 | 1 | 0.024786883 / 0.024786883 | 0.487930775 | `Length` 6.000 m |
| `1173925` | square | 8 | 12 | 4 | 1 | 2.179691859 / 2.179691859 | 21.45366003 | already had `Length` 3.000 m |
| `1046264` | one of 17 UBs | 208 | 412 | 4 | 1 | 0.034885080 / 0.034885080 | 0.354802325 | `Length` 3.100 m |
| `1417448` | one of 12 HSS | 528 | 1056 | 0 | 1 | 0.017895787 / 0.017895787 | 0.163986002 | no `Length`: hole |
| `414482` | drop-cap | 2120 | 4468 | -228 | 2 | 8.448520108 / 24.218798438 | does not match end areas | no `Length`: not one piece, ends differ |

The other 16 UB columns, the RAC L-angle `709725` and the square `1173925` pass the same test. `709725` has a `Length` of 3.000 m. All of the L-angle and UB bodies are rejected by the old flat-prism rule because their faces are not all flat; the new rule uses topology, end area and volume instead.

The baseline and candidate counts on the two Revit 2020 saves are:

| 2020 save | columns | Revit 2020 has `Length` | baseline B | with this change |
|---|---:|---:|---:|---:|
| `rac_basic` | 3 | 2 | 0 | 2 |
| `rst_basic` | 30 | 18 | 1 | 18 |
| both | 33 | 20 | 1 | 20 |

All 20 written values equal Revit 2020's IFC4 values within 1e-6 mm: RAC `708715` 6.000 m and `709725` 3.000 m; RST `1173925` 3.000 m; the 17 UBs are eight at 3.100 m, three at 3.561 m, three at 7.200 m and three at 3.639 m. All 13 columns without a Revit value remain without one. No column loses a `Length`. The 19 newly filled tags are RAC `708715`, `709725` and the 17 RST UBs:

```text
1046264 1096385 1096413 1096419 1098642 1114995 1432709
1436414 1436418 1436521 1436526 1436688 1436726 1436859
1436866 1436901 1436907
```

The 12 HSS tags `1417448 1417450 1417452 1417454 1417456 1417459 1417475 1417477 1417479 1417481 1417485 1467946` and the drop-cap `414482` stay without `Length`.

## 4. Other releases and the limits of the evidence

The same two Autodesk sample families were saved by each release. Candidate counts below are observed output, not Revit agreement on releases other than 2020:

| save release | RAC columns | RAC with `Length`, baseline -> candidate | RST columns | RST with `Length`, baseline -> candidate | evidence against Revit |
|---|---:|---:|---:|---:|---|
| 2016 | 3 | 0 -> 2 | 30 | 1 -> 18 | no same-year column oracle |
| 2017 | 3 | 0 -> 2 | 30 | 1 -> 18 | no same-year column oracle |
| 2018 | 3 | 0 -> 2 | 30 | 1 -> 18 | no same-year column oracle |
| 2019 | 3 | 0 -> 2 | 30 | 1 -> 18 | no same-year column oracle; candidate-output observation on 2019 geometry |
| 2020 | 3 | 0 -> 2 | 30 | 1 -> 18 | **sole same-year oracle:** Revit 2020 IFC4, 20 of 20 values agree |
| 2021 | 3 | 0 -> 2 | 30 | 1 -> 18 | untested against a same-year column oracle |
| 2022 | 3 | 0 -> 2 | 30 | 1 -> 18 | untested against a same-year column oracle |
| 2023 | 3 | 0 -> 2 | 30 | 1 -> 18 | untested against a same-year column oracle |
| 2024 to 2027, each | 3 | 3 -> 3 | 30 | 30 -> 30 | IFC text identical after normalizing header timestamps |

Every old save from 2016 to 2023 gives the candidate the same 20 column tags as the 2020 oracle. Their heights come from each saved body: for 2016 to 2018 the UB groups measure 3.1078, 3.5688, 7.2078 and 3.6468 m, rather than the 2020 save's 3.100, 3.561, 7.200 and 3.639 m. Those older values are unverified against a Revit 2019/2021/2022/2023 export: no column oracle for those releases is available, and a 2020 oracle says nothing about them. No 2015 save was tested. On 2024 to 2027 the gate does not run; the baseline and candidate IFC files are byte-identical after replacing only the `FILE_NAME` timestamp and the `IFCOWNERHISTORY` epoch.

**What is measured:** the 2020 IFC4 oracle's tag set and values; the 2016 to 2027 candidate counts and tags; the 2016 to 2027 baseline counts; the saved-mesh vertex, triangle, component, end-area and volume measurements in section 3; and the 2024 RST boundary in the integration test, which still gives all 30 columns a `Length`, including the 12 hollow HSS columns at 2.793 m.

**What is inferred:** that `solid_without_hole` plus the end-area/volume identity is the right expression of the owner's "same section and not hollow" for columns outside these two samples. A valid column whose saved body is split into several solids, whose extreme faces straddle the 0.001 ft tolerance, or whose saved body is not a single closed surface would get no `Length` (a false negative). A hollow body with more than one hole has Euler characteristic below 0 and is still rejected; a non-prismatic body for which equal end areas and the volume identity happen to hold could get a `Length` (a false positive). No such case was measured here. The test does not change any existing `Length` and does not touch other quantities.

## Reproduce

```bash
cargo test --profile ci --test integration column_length_before_2024
```

The test reads the Autodesk sample saves from `RVT_SAMPLE_PROJECTS_DIR` (fetched with `tools/fetch-autodesk-samples.sh`), checks the 33 Revit 2020 oracle values when the two 2020 files are present, and checks the 2024 RST boundary when that save is present. It skips when the fixtures are absent unless `RVT_REQUIRE_CORPUS=1`. The Revit 2020 IFC4 reference exports were produced by @WallanceLee's public-API oracle add-in (`IFCExportOptions { FileVersion = IFCVersion.IFC4, ExportBaseQuantities = true }`); the oracle CSV and exports are not committed.
