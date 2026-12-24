# Synthetic viewport fixture for issue #1117

This directory is an original, owned Revit project and its API oracle for
[rvt-rs #1117](https://github.com/DrunkOnJava/rvt-rs/issues/1117). It is input
evidence for making `rvt-views` report viewport centres, not a change to the
reader. The model was generated through the Revit API after the owner's
[2026-12-24 approval](https://github.com/DrunkOnJava/rvt-rs/issues/1117#issuecomment-8015860568).

## Files

| File | Contents |
| --- | --- |
| [`model.rvt`](model.rvt) | 404 KiB compact Revit 2020 project. One sheet, 14 placed viewports, no title block. |
| [`views.json`](views.json) | Output of current `rvt-views` for this model. Contains additional views/viewports created by Revit; the fixture rows are the 14 whose `sheet_id` is `2705`. |
| [`api-truth.json`](api-truth.json) | Direct Revit API observations beside the same model, in decimal feet. |
| [`provenance.json`](provenance.json) | Authorship, license, tool versions, file sizes and SHA-256 digests. |
| [`generator/`](generator/) | The original C# add-in that authored and measured the model. |
| [`LICENSE`](LICENSE) | Apache License 2.0 text. |

## Provenance and public safety

- **Author and copyright:** WallanceLee, 2026. The project metadata and
  `WallanceLee` public name are synthetic fixture labels.
- **Generator:** the committed C# add-in `RvtViews1117`, run in licensed
  Autodesk Revit 2020, version `2020`, build `20190327_2315(x64)`. The final
  observation is `2026-12-24T02:07:05.6147545Z`.
- **No template file:** it calls
  `Application.NewProjectDocument(UnitSystem.Imperial)` directly. No `.rte`
  or `.rvt` template is loaded. Revit itself supplies the blank document's
  default system types and views.
- **Original content:** the generator creates two levels (0 ft and 12 ft),
  four invented rectangular wall loops plus one interior wall (17 walls), four
  rectangular floors, and a small free-standing extrusion plinth. It duplicates
  one default system wall type and one default system floor type inside the
  new document, gives them `1117` names, and uses those types for the invented
  geometry. It creates original plan, section and elevation views, annotation
  text, and the viewports. It loads no family file, creates no family symbol,
  imports no CAD or image, opens no third-party document, and links no model.
- **No title block:** `ViewSheet.Create(doc, ElementId.InvalidElementId)` makes
  the sheet; `sheet.title_block_ids` is empty and `title_block_none` is true.
  Text notes on the sheet are original captions, not a title block. Viewport
  titles are hidden (read back as `false`) so they do not enlarge the measured
  viewport box.
- **Public-safe paths:** the final model was saved from, and Revit's scratch
  metadata was pointed at, `C:\Users\Public\Documents\rvt-rs-1117-viewports`.
  The committed RVT bytes were scanned for the contributor's local account
  name and workspace path; neither occurs. Original text is English and uses
  invented coordinates and project names. No real project, customer, site or
  employee data was used.
- **License:** original fixture content is offered under Apache-2.0
  (`SPDX-License-Identifier: Apache-2.0`; Copyright 2026 WallanceLee), the
  same license as this repository. The model was written using a licensed copy
  of Revit; no Autodesk sample/template/family content is redistributed.
  Autodesk and Revit are trademarks of Autodesk, Inc.; this independent
  research fixture is not affiliated with or endorsed by Autodesk.

## What is on the sheet

The sheet is `2705`, number `1117-S1`, name `1117 Viewport Observation Sheet`.
Its 14 viewports occupy five rows. Sheet coordinates are decimal feet.

| Case | Viewports (viewport / view id) | Purpose |
| --- | --- | --- |
| A | A1 `2710/2563`, A2 `2711/2573`, A3 `2712/2583` | Plans with active crop off-origin; 1:100, 1:50, 1:100. |
| B | B1 `2713/2594`, B2 `2714/2604`, B3 `2715/2614` | One real section view and two true `ElevationMarker` views; active crop, 1:100. |
| C | C1 `2716/2622`, C2 `2717/2632`, C3 `2718/2642` | Plans with crop region off; 1:100, 1:50, 1:75. |
| D | D1 `2719/2652`, D2 `2720/2662` | Plans turned Clockwise and Counterclockwise on the sheet; active crop, 1:100. |
| E | E1 `2721/2672`, E2 `2722/2682`, E3 `2723/2692` | Plans with annotation crop active; one wide side (LEFT 0.25 ft, RIGHT 0.35 ft, TOP 0.30 ft; other sides 0.04 ft), 1:100. |

The baseline A and B rows deliberately have generous crop rectangles, so all
visible graphics fall inside the crop and the API box centre is not displaced
by clipped annotations. E rows contain one original text note in the widened
margin. Case D has both rotations Revit exposes: enum codes `1` (Clockwise)
and `2` (Counterclockwise).

## Raw API truth

`api-truth.json` was captured while the new document was live, **before**
`SaveAs`. Its `document.title_at_observation` (`Project1`) and empty
`path_at_observation` therefore describe that unsaved moment; the saved file
is `model.rvt`. All values are direct reads in decimal feet:

- for every viewport: `GetBoxOutline()` as `MinimumPoint` and `MaximumPoint` in
  `GetBoxOutline`, plus `GetBoxCenter` / `GetBoxCenter_xy_ft`, `Rotation` and
  numeric `RotationCode`, `SheetId` as `sheet_id`, and `ViewId` as `view_id`;
- for its view: `ViewType`, `ViewName`, `Scale` (denominator), `CropBoxActive`,
  `CropBoxVisible`, `CropBox` (`Min`, `Max`, `Transform`), `Outline` (`Min`
  and `Max` as UV paper feet), model-space `ViewOrigin`, and the view
  direction vectors;
- for annotation cases: `AnnotationCropActive` (`0`/`1` read from the built-in
  parameter), `AnnotationCropOffsets` (`Left`, `Right`, `Top`, `Bottom` in
  paper feet), and `ViewportTitleVisible`.

`CropBox.Min`/`Max` are API coordinates in the `CropBox.Transform` frame.
`rvt-views` serializes its own crop representation, so the API oracle is the
authority for the specifically requested `GetBoxOutline`, `Rotation`, `Scale`,
`CropBoxActive`, `CropBox`, and `Outline` fields. `sheet.api_GetAllViewports`
lists the 14 viewport ids and matches the per-viewport records.

## Measured result: current main against the API

Observed with `rvt-views` at main commit
`f432727c4cda07efa844f3987cab64b2936fe426` (2026-12-23). The JSON has one
sheet, 19 views, and 35 viewports in total; 14 viewports have `sheet_id=2705`.
Values below are rounded for reading; use the two JSON files for exact doubles.

| Viewport | View | Scale | Rotation | Crop active | API `GetBoxOutline` min .. max, sheet ft | API box centre XY | `rvt-views` `center` | Agreement |
| --- | ---: | ---: | --- | --- | --- | --- | --- | --- |
| A1 | 2563 | 100 | None | true | (1.54, 7.615) .. (2.86, 8.385) | (2.2, 8.0) | (2.2, 8.0) | matches |
| A2 | 2573 | 50 | None | true | (3.737343, 7.14) .. (7.062658, 8.86) | (5.4, 8.0) | (5.4, 8.0) | matches |
| A3 | 2583 | 100 | None | true | (7.915, 7.625) .. (9.285, 8.375) | (8.6, 8.0) | (8.6, 8.0) | matches |
| B1 | 2594 | 100 | None | true | (1.09, 5.49) .. (3.31, 6.91) | (2.2, 6.2) | (2.2, 6.2) | matches |
| B2 | 2604 | 100 | None | true | (4.34, 5.64) .. (6.46, 6.76) | (5.4, 6.2) | (5.4, 6.2) | matches |
| B3 | 2614 | 100 | None | true | (7.54, 5.64) .. (9.66, 6.76) | (8.6, 6.2) | (8.6, 6.2) | matches |
| C1 | 2622 | 100 | None | false | (1.647917, 4.144167) .. (2.752083, 4.655833) | (2.2, 4.4) | null | API value omitted |
| C2 | 2632 | 50 | None | false | (3.120676, 3.919167) .. (7.679324, 4.880833) | (5.4, 4.4) | null | API value omitted |
| C3 | 2642 | 75 | None | false | (7.054009, 4.069167) .. (10.145991, 4.730833) | (8.6, 4.4) | null | API value omitted |
| D1 | 2652 | 100 | Clockwise (1) | true | (1.91, 2.009583) .. (2.49, 3.190417) | (2.2, 2.6) | null | API value omitted |
| D2 | 2662 | 100 | Counterclockwise (2) | true | (5.11, 1.999583) .. (5.69, 3.200417) | (5.4, 2.6) | null | API value omitted |
| E1 | 2672 | 100 | None | true | (1.771667, 0.59) .. (2.628333, 1.01) | (2.2, 0.8) | (2.2683333333, 0.8) | **+0.0683333333 ft in X** |
| E2 | 2682 | 100 | None | true | (4.929630, 0.59) .. (5.870370, 1.01) | (5.4, 0.8) | (5.2646292651, 0.8) | **-0.1353707349 ft in X** |
| E3 | 2692 | 100 | None | true | (8.265, 0.581667) .. (8.935, 1.018333) | (8.6, 0.8) | (8.6, 0.7416666667) | **-0.0583333333 ft in Y** |

The first two letter groups' six crop-on, non-annotated rows agree with direct
`GetBoxCenter()` to floating-point roundoff (at most `2e-15` ft). For C rows,
`rvt-views` reports both `center: null` and `crop: null` even though the API
reports `CropBoxActive=false` with a stored crop and a valid placed-viewport
centre. For D rows it reports `center: null` while retaining a crop; the API
still returns the centre for both rotations. For E rows `rvt-views` emits a
non-null centre, but it is not the API box centre: annotation-crop margins
shift the visible box without shifting the model crop centre used in the
reader's formula. These three cases fail by amounts visible in the table.

The reader's formula for a present centre is
`offset + scale * ((x_min + x_max) / 2, (y_min + y_max) / 2)` over its parsed
crop (`src/research/views.rs`). It is gated on an active, unrotated sheet
viewport. This model is intended to let a fix be checked against all five
groups without inferring API behaviour from another implementation.

One more observation from the same output: `sheets[0].viewport_ids` contains
only `[2707]`, not the 14 ids placed by the API. The 14 viewport records do
carry `sheet_id=2705` and their ids match `api_GetAllViewports`. Do not use
that stored sheet list as a complete viewport enumeration for this Revit 2020
file; filter `viewports[].sheet_id` instead.

## Reproduce

Requires Windows, .NET Framework 4.8 SDK, licensed Revit 2019 or 2020, and a
current rvt-rs checkout.

```powershell
dotnet build generator/RvtViews1117.csproj -c Release -p:RevitYear=2020
mkdir C:\Users\Public\Documents\my-1117-copy
copy generator\out\2020\RvtViews1117.dll C:\Users\Public\Documents\my-1117-copy\
$env:RVT_VIEWS_1117_ROOT = 'C:\Users\Public\Documents\my-1117-copy'
$env:TMP = "$env:RVT_VIEWS_1117_ROOT\tmp"
$env:TEMP = $env:TMP
& 'C:\Program Files\Autodesk\Revit 2020\Revit.exe' /language ENG
```

Copy [`generator/RvtViews1117.addin.template`](generator/RvtViews1117.addin.template)
to an add-ins folder as an `.addin` file, with a unique `AddInId`,
`FullClassName` `RvtViews1117.App`, and an absolute `<Assembly>` path. Accept
Revit's normal add-in prompts. On its first idle event the add-in builds the
model, writes `run-2020/api-truth.json` and `model.rvt`, then writes
`run-2020/done.txt` containing `SUCCESS`. Remove the manifest and stop Revit
when done. Setting `TMP`/`TEMP` and the output root to a public-safe,
throwaway folder avoids personal paths in Revit's saved metadata. The
generator uses the first supported Revit version running it; these committed
outputs came from Revit 2020.

From the rvt-rs checkout root:

```console
cargo run --release --features unstable-research --bin rvt-views -- research/1117-viewports/model.rvt > research/1117-viewports/views.json
```

No reader source was changed here. Revit generated two non-blocking
wall-overlap warnings while creating the invented geometry; the completed
add-in log ends in `DONE_SUCCESS`.
