# Vitoria ALD26 Before: P1 EA floor-plan DWG

This directory is a provenance and validation witness for a single floor plan from the public Vitoria `ALD26 Before` Revit model. It records what was downloaded, what was upgraded locally, how Revit produced the drawing, and what the resulting DWG actually contains.

- Issue: [DrunkOnJava/rvt-rs#1197](https://github.com/DrunkOnJava/rvt-rs/issues/1197)
- Owner approval of this source and export: [comment 8015859871](https://github.com/DrunkOnJava/rvt-rs/issues/1197#issuecomment-8015859871), 2026-12-24T01:20:00Z
- Drawing: `artifact/ald26-before-p1-ea.dwg` — AutoCAD 2018 DWG, 173,350 bytes, SHA-256 `f2ccfdf5fe875ce62f18fdf5f3961080c3f1354c9416566f8f1f4f952704e9be`
- Preview: `preview/ald26-before-p1-ea.png` — exported by Revit from the same view, 1,600 × 2,190 pixels, SHA-256 `ea2f448cc018c7bdfc18c6f65a355a8f6ffd23662ce0f55f721c7c4d812cd41e`

## Source and attribution

**Source model:** BIM-Speed project, *BIM-Speed Demonstration Projects - BIM and BEM models* (2022), creator as recorded in the DOI metadata: Garcia, Ana Galegos, Technische Universität Berlin, DepositOnce, DOI [10.14279/depositonce-16441](https://doi.org/10.14279/depositonce-16441). License: [Creative Commons Attribution 4.0 International](https://creativecommons.org/licenses/by/4.0/).

BIM-Speed is the dataset's creator and project name; no endorsement by BIM-Speed or the depositors is implied. The published archive and Revit file are unmodified. We did not author the building or the original drawing view.

The source is pinned in `research/holdout-archive-models.tsv` under key `vitoria`. The data file `provenance.json` records the archive and member details.

### What was downloaded and verified

| Object | Bytes | SHA-256 |
|---|---:|---|
| Public archive, from the pinned DepositOnce bitstream | 64,238,147 | `38180210ba9eed3de4e1a844787b16619d8ed90ac454928b1f6a893c0ac2f8ba` |
| Original `01 BIM Models/01 BIM Baseline/ALD26 Before.rvt` extracted from that archive | 23,699,456 | `d3e5b04631e67265927be98352021ed6290b33ae67d39b1b6727fd76f014ff6f` |

Both byte counts and hashes were checked against the pin before Revit touched the model. The original `.rvt` bytes were hashed before a separate working copy was opened and upgraded. The raw archive and original `.rvt` are **not committed**: this repository does not commit external model corpora, and the hashes pin the downloaded bytes. No archive, Revit file, add-in binary, source-document export log, or raw validation log is part of this change.

### Our changes and license

We opened a disposable working copy of the original in Revit 2019, let Revit upgrade it locally, and exported the existing view as the one DWG and one preview here. Those are our only changes: a format conversion and a raster preview. The original model and archive were not modified or redistributed. The DWG and preview, as adapted forms of the CC BY 4.0 material, are provided under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Attribution must credit BIM-Speed and the source identified above, link the license, and indicate that the material was upgraded and exported as described here. No additional restrictions are imposed.

## Revit and the exported view

| | |
|---|---|
| Application | Autodesk Revit 2019, product `20180216_1515(x64)`, build `2019.0` |
| `Revit.exe` file version | 19.0.0.405 |
| Original download | opened only on a disposable copy; original retained unchanged outside the repository |
| Upgraded disposable RVT | 23,203,840 bytes, SHA-256 `b19145e432af9db93415322edc9e65ee2ccea9d475dc309bf7b6f588816a8a7e`; not committed |
| View | `P1 EA`, `ViewPlan` (Floor Plan) |
| View id | `521855` (Revit `ElementId.IntegerValue` in the 2019 API) |
| View `UniqueId` | `355e9c14-9745-48f6-9b76-56b72cf557ed` |
| Source inventory, all levels | 256 walls, 73 rooms, 0 areas |
| Source inventory, P1 view | 63 walls, 17 rooms, 0 areas |

The owner approval described the P1 view as having 61 walls; the live Revit API inventory counted 63 wall elements intersecting the view. The recorded figure above is the measured count. Both figures are wall-element counts, not a count of individual DWG line entities.

## Export: settings requested and values read back

Revit's `Document.Export(String, String, IList<ElementId>, DWGExportOptions)` produced **one** DWG for the one selected view. The view identifiers passed as `ElementId` values were `[521855]`. No linked view was merged. The method returned `true`.

A fresh `DWGExportOptions` was used and only these five properties were assigned:

```csharp
using (var options = new DWGExportOptions())
{
    options.FileVersion = ACADVersion.R2018;
    options.TargetUnit = ExportUnit.Millimeter;
    options.SharedCoords = false;
    options.ExportingAreas = true;
    options.MergedViews = false;
    doc.Export(outDir, "ALD26-Before-P1-EA.dwg", new List<ElementId> { viewId }, options);
}
```

`provenance.json` also records the full `Document.Export` call used. Other `DWGExportOptions` properties were not assigned. The following values were logged from that instance immediately before and immediately after export; the two snapshots were identical.

| Property | Read-back value | What the output confirms |
|---|---|---|
| `FileVersion` | `Default` | Requested `ACADVersion.R2018`; the saved file header is `AC1032`, i.e. AutoCAD 2018 format |
| `TargetUnit` | `Millimeter` | Saved drawing `INSUNITS` is 4 (millimetres), `MEASUREMENT` is 1 (metric), and model extents read by AutoCAD are in millimetres |
| `SharedCoords` | `False` | Requested project internal coordinates; no independent shared-origin comparison was made. AutoCAD model extents are reported below |
| `ExportingAreas` | `True` | 17 closed room-boundary polylines and 17 room-label MTEXTs are present. The source contains 0 area elements, so no Area objects could be exported |
| `MergedViews` | `False` | One Revit view was selected and one DWG was produced |

The exact other logged read-backs were: `Colors=IndexColors`, `LayerMapping=[]`, `TextTreatment=Exact`, `ACAPreference=Object`, `ExportOfSolids=Polymesh`, `LineScaling=ViewScale`, `PropOverrides=ByEntity`, `NonplotSuffix=[]`, `MarkNonplotLayers=False`, `PreserveCoincidentLines=False`, `HideUnreferenceViewTags=True`, `HideReferencePlane=True`, `HideScopeBox=True`, `UseHatchBackgroundColor=False`, `HatchBackgroundColor=(255,255,255)`, `LinetypesFileName=[]`, `HatchPatternsFileName=[]`. The fresh options' export layer, pattern, linetype and font override tables each had count 0. No custom layer mapping was installed. Revit nevertheless applied its built-in defaults, and the native DWG report below shows the resulting default architectural layers such as `A-WALL-____-MCUT` and `A-AREA-BNDY-OTLN`. The machine-readable report lists every logged field and does not imply that fields not logged were exhaustively inspected.

No object or view modification was made for export, and the export ran on the upgraded copy rather than the preserved original. Revit also produced an uncommitted `.pcp` plot-configuration sidecar next to the DWG; only the DWG is submitted.

## What the DWG actually contains

### Independent container check

`dwg-rs 0.1.0-alpha.1` (`dwg-info --json --crc` and `dwg-convert --verify`) recognizes the artifact as version `AC1032`, release 2018, with 11 sections. All 11 sections verified, none failed, and the R2004 header CRC-32 is valid. The file is not an empty placeholder and not a renamed newer-format drawing.

### Native AutoCAD 2021 inspection

Autodesk AutoCAD 2021 Core Console (file version 24.0.47.0.0) opened a byte-identical copy headlessly. Its reported `ACADVER` is `24.0` (AutoCAD 2013+ drawing implementation reading this 2018-format file), `DWGCODEPAGE` is `ANSI_936`, `INSUNITS=4`, `MEASUREMENT=1`, `INSUNITSDEFSOURCE=4`, `INSUNITSDEFTARGET=4`, `LUNITS=2`, `LUPREC=4`. The layer table has 32 entries. AutoCAD read the model-space extents as:

- minimum: `(-7444.96, -11668.4, -0.177236)` mm
- maximum: `(12048.3, 15610.7, 1.5614)` mm

These are model-space drawing extents, about 19.5 m by 27.3 m in plan, consistent with a building floor plan. They are evidence against a unit-scaled export or an empty drawing; they are not a georeferencing or shared-coordinate check.

The model space contains 1,558 entities across 24 used layers:

| Entity type | Count | Relevant observation |
|---|---:|---|
| `LINE` | 1,126 | Architectural linework includes walls, columns, doors, stairs and annotation |
| `LWPOLYLINE` | 17 | All 17 are closed room boundaries on `A-AREA-BNDY-OTLN` |
| `MTEXT` | 28 | 17 room labels, 9 grid labels and 2 stair direction labels |
| `HATCH` | 205 | Wall/column/floor patterns; no area-boundary hatch substitute |
| `INSERT` | 70 | Blocks including door and glazing symbols |
| `ELLIPSE` | 93 | Annotation/geometry, including grid markers |
| `ARC` | 19 | Drawing geometry |

### Walls

Wall and column linework is present on the default architectural layers assigned by Revit. The counts below are native AutoCAD model-space entities on wall-related layers, not a semantic wall count.

| Layer | Native entities |
|---|---|
| `A-WALL-____-MCUT` | 610 `LINE` |
| `A-WALL-____-OTLN` | 23 `LINE`, 23 `HATCH` |
| `A-WALL-____-PATT` | 161 `HATCH` |
| `I-WALL-____-OTLN` | 2 `LINE` |
| `S-COLS-____-OTLN` | 137 `LINE`, 18 `HATCH` |
| `S-COLS-____-MCUT` | 59 `LINE` |

### Rooms and areas: what is and is not represented

There are **17 closed `LWPOLYLINE`s** on `A-AREA-BNDY-OTLN`, the default boundary layer, with vertex counts `5, 7, 8, 9, 10, 12, 13, 14, 16` (16 vertices occurs once and 8 vertices occurs seven times). All have the closed flag set. There are also **17 room-name `MTEXT` entities** on `A-AREA-____-IDEN`. No other model-space entity type appears on those two layers.

The 17 labels, normalized from the native formatted MTEXT strings, are:

`1 RELLANO`, `1DER-BAÑ`, `1DER-COC`, `1DER-DES`, `1DER-DIST`, `1DER-HAB1`, `1DER-HAB2`, `1DER-HAB3`, `1DER-SAL`, `1IZQ-BAÑ`, `1IZQ-COC`, `1IZQ-DES`, `1IZQ-DIST`, `1IZQ-HAB1`, `1IZQ-HAB2`, `1IZQ-HAB3`, `1IZQ-SAL`.

The raw strings, original handles and per-polyline vertex counts are in `validation/autocad-2021.json`; formatting codes were removed only for this normalized list. The native reader saw those entities directly inside the submitted DWG, so their existence does not depend on the Revit exporter alone.

This witness does **not** claim that the 17 closed polylines are polygonal or exact outlines of the room areas. In particular, the landed file is the result of the owner-approved, as-is export with `ExportingAreas=true`; it is not a conversion to area entities. Adding areas or rebuilding room boundaries would change the exported drawing rather than validate it.

## Validate from the committed files

`validation/autocad-2021.json` is the compact native-reader report: DWG header variables, model-space entity and layer counts, normalized and raw room-label text, closed flags, vertex counts and handles, wall-related layer counts, and the independent `dwg-rs` result. The preview PNG is the unaltered Revit output from the same view; opening it is a quick sanity check for the plan layout, walls, doors, stairs, grid and room labels, not a substitute for the native DWG inspection.

To repeat the basic integrity checks on the submitted artifact, any DWG-capable tool should agree that its length is 173,350 bytes, its SHA-256 is `f2ccfdf5fe875ce62f18fdf5f3961080c3f1354c9416566f8f1f4f952704e9be`, and its header version is AC1032. Re-running the native CAD report requires an AutoCAD installation and is outside the repository's test suite; this directory is evidence for the issue, not a fixture consumed by a test.

## Reproducing the export

1. Fetch the pinned depot bitstream and verify the archive size and SHA-256 in the table above.
2. Extract the pinned member without changing it, then verify its size and SHA-256 while it is still the unopened download. Keep those original bytes outside the repository. Never open the only downloaded copy for upgrade.
3. Work on a disposable copy. Open it locally in Revit 2019, let Revit upgrade the copy, and locate the Floor Plan named `P1 EA` with id `521855` and the `UniqueId` recorded above.
4. In a Revit API add-in, after the document is fully opened, export just that view via `Document.Export` with the options and identifiers shown above. Read the requested properties back after setting them and log the pre-export and post-export `DWGExportOptions` values. Do not alter the model or view.
5. Check the DWG header, units, closed polylines, labels and wall layer entities with a DWG reader. Hash the resulting artifact and preview and compare them with the values here.

The temporary add-in and raw logs used for this one-off export are deliberately not part of this repository. The settings and read-backs above, together with the output checks, are the reproducible evidence for this witness.

## Files

| Path | Role |
|---|---|
| `artifact/ald26-before-p1-ea.dwg` | The single verified AutoCAD 2018 DWG |
| `preview/ald26-before-p1-ea.png` | Revit-rendered preview of the exported view for visual sanity checking |
| `provenance.json` | Machine-readable source, approval, attribution, export settings, read-backs and artifact hashes |
| `validation/autocad-2021.json` | Native AutoCAD observations of the submitted drawing, plus independent header-level check |
| `.gitattributes` | Marks the DWG as binary at this directory without changing repository-wide attributes |

Source: BIM-Speed, Technische Universität Berlin, DepositOnce, DOI [10.14279/depositonce-16441](https://doi.org/10.14279/depositonce-16441), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). We upgraded a disposable copy and exported existing view `P1 EA`; the original model is unchanged.
