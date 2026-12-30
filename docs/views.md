# Views, sheets and placed viewports

`rvt::research::views::read` lists a project's views from the file's own
records, `rvt-views` prints the catalog as JSON, and
`probes/examples/probe_1117_views.rs` prints its counts, sheets, placed
viewports and 3D cameras. It is the reader behind #1117: before
it, a view's name, a sheet's number and a viewport's position on its sheet
could not be read through the API. It is a research module, behind the
`unstable-research` feature, so it can still change between releases.

## What is read

A view is a `DBView*` record on channel 102. The catalog carries its ElementId,
class, kind (`plan`, `three_d`, `section`, `drafting`, `sheet`, `legend`,
`schedule` or `other`), name, description, scale, view plane (`m_origin`,
`m_horzDir`, `m_vertDir`, `m_viewDir`), view range (plans), template and
whether it is a template. A 3D view also carries its `Viewer`'s camera: eye
(`m_boundedSpace.m_orig`), up and looking direction (`m_basis`), and the
stored target where that target lies on the looking axis. The camera is
accepted only when the basis is orthonormal and agrees with the view plane's
own axes, so a set of fields that does not describe one frame is not reported
as one.

Every view whose `Viewer` stores a bounded space, plans, sections and
elevations as well as 3D views, also carries that frame as stored
(`ViewFrame`): `m_orig` and the rows of `m_basis`, the view's right, up and
looking directions. The crop box is in its coordinates. The crop box keeps
each of its six sides' own `m_boundActive` flag (`CropBox::active`): a side
that is not active does not bound the view, and a section whose far clip is
off has `z_max` inactive. Where the annotation crop is on, the view carries its
four margins (`Viewer::annotation_crop`), in feet on the sheet.

A sheet is a `DBViewDrafting` record with an `m_sheetNumber`: its number, name,
date, drawn-by, checked-by, designed-by, approved-by and issue-date fields,
whether it is scheduled, the ids of the viewports placed on it, the revisions
set on it (`m_explicitlyPresentRevisionIds`), and its project and shared
parameters that hold text or an integer (a Yes/No is an integer): the
`m_paramSet` entries of its graph's `ParamValueSetAString` and
`ParamValueSetInt` whose parameter id is an element's (positive). Built-in
parameters and values with units are not read. The sheet's own record isn't
where the viewports come from: its `m_sheetViewportElemId` or
`m_sheetViewportElemIds` names the sheet's internal viewport alone, on 31
saves of six of Autodesk's sample projects, from 2015 to 2027.

A viewport is a `Viewport` record. Every view carries one internally; a
viewport placed on a sheet also carries `m_ownerDBViewId` (the sheet's view)
and `m_dbViewId` (the view it shows). The catalog reports its detail number,
offset, scale, orientation, label origin and length, the view's crop box, the
title settings of its `ViewportAttributes` type (whether the title shows,
whether its extension line does, and the view title family `m_familyTagId`,
none where the type has none), and where the middle of the crop region lands.

`Viewport::on_sheet` gives where any point of the view lands on the sheet, in
the crop box's coordinates:

```text
sheet = m_offset + turn(m_scale * point)

m_viewportOrientation   turn(x, y)
0  upright              ( x,  y)
1  clockwise            ( y, -x)
2  counterclockwise     (-y,  x)
```

`center` is that of the crop region's middle. It's `null` where the crop
region is off.

**`center` isn't always `Viewport.GetBoxCenter()`.** That one is where the
middle of the view's `Outline` lands, and the outline takes in the annotation
that reaches past the crop region. Revit seems to work the outline out from
what's drawn: none of its values that go past a crop region was found in the
file. So the two are the same where annotation reaches past the crop region as
far on one side as on the other, or not at all.

## Usage

```rust
// Cargo.toml: rvt = { version = "...", features = ["unstable-research"] }
use rvt::RevitFile;
use rvt::research::views::ViewCatalog;

let mut file = RevitFile::open("project.rvt")?;
let catalog = ViewCatalog::read(&mut file)?;
for sheet in &catalog.sheets {
    println!("{} {}", sheet.number, sheet.name);
    for viewport in catalog.viewports_on(sheet.id) {
        println!("  view {} at {:?}", viewport.view_id, viewport.center);
    }
}
```

```bash
cargo install rvt --features unstable-research
rvt-views project.rvt
rvt-views large-project.rvt --large-model > views.json
```

`probes/examples/probe_1117_views.rs` prints the same catalog as counts and
one line per sheet, placed viewport and 3D camera:

```bash
cargo run --profile ci -p rvt-probes --example probe_1117_views -- project.rvt
```

## Evidence boundary

- Where a view lands is measured against the Revit API on the 14 viewports of
  [`research/1117-viewports`](../research/1117-viewports/README.md), a project
  that WallanceLee made with Revit 2020 for #1117: the API's box centre is where
  the middle of its `Outline` lands on all 14, two turned ones among them.
  `tests/viewports_against_api.rs` holds the reader to it, to the views' scales,
  crop boxes and annotation crops, and to the sheet's list. `center` is the
  API's box centre on six of the 14, is 0.06 to 0.14 ft from it on five with
  annotation past the crop region, and is `null` on the three whose crop region
  is off. On one viewport of a Revit 2024 project it agreed to the five decimals
  compared.
- The reader is measured on a local Revit 2024 project (`rmeadvancedsampleproject`):
  165 views (75 plans, 39 sections, 19 3D views, 14 schedules, 8 sheets,
  7 legends, 2 drafting views and 1 report), 8 sheets, 161 viewport records,
  22 of them placed on sheets. Seven placed viewports have an active crop and
  a centre; the others are uncropped, schedules or legends. Twelve 3D views
  have a camera; nine have a stored target on the looking axis. On all twelve
  the `Viewer` basis equals the view plane's `m_horzDir`, `m_vertDir` and
  reversed `m_viewDir`.
- Revit 2015, 2018 and 2020 projects were opened for views with the same
  reader; the 2020 and 2018 projects read their view records and no sheets.
  The reader follows the native record framing on 2015 to 2027; the element
  data around it is only measured on 2023 to 2025.
- #2289 compared the catalog field by field with an independent Python
  reader of the same records, the sheet printer `rvt-prt`, on Autodesk's
  Snowdon Towers (seven Revit 2025 models), the three BIM4LCA models,
  Autodesk's `rac_advanced` of 2017, 2019, 2021, 2026 and 2027, `rac_basic`
  of 2023 and 2024, `rst_basic` of 2021, and two models with no sheets
  (Einhoven 2023, Core Interior 2024): 20 files. Every view,
  sheet and placed viewport both read agrees: names, scales, view planes and
  ranges, templates, sheet fields, revisions and parameters, viewport
  placement and title settings, each placed view's frame, reflection, crop
  sides and depth. Where they differ, the views are not the same set: the
  catalog leaves out `DBViewProject` (the project's own view record), and
  `rvt-prt` also reads elements the file's element index no longer holds
  (eleven plans and one viewport of the BIM4LCA office's building-permit
  model, six plans and a section of its housing model, kept in older
  partitions); the catalog reads only current records. No sheet lists those
  viewports.
- The synthetic `corpus/tier1/` files are writer-generated and hold no native
  partition records, so `read` returns their stream error rather than an empty
  catalog. A test uses the office model under `RVT_NORDIC_LCA_DIR` instead.
- Not read: view graphics and visibility overrides (#1973), per-view filters,
  the view title's printed position, how far a view's annotation reaches, the
  uncropped view's extent, sheet size, and anything that needs Revit to
  print. The browser viewer, Python bindings and MCP server do not expose the
  catalog yet.

## Proposed stable fields (#2331)

A proposal, not a decision: `rvt::research::views` stays behind
`unstable-research` until [`RELEASE.md`](../RELEASE.md#what-10-keeps-stable)
names it. Of the 42 fields of `ViewCatalog`, `View`, `Sheet` and `Viewport`,
37 are proposed as candidates and 5 stay in `research`.

The evidence, by letter:

- **A**, the Revit API: the 14 viewports of
  [`research/1117-viewports`](../research/1117-viewports/README.md), one Revit
  2020 project (`tests/viewports_against_api.rs`).
- **P**, `rvt-prt`'s reader: every value agrees on the 20 files of #2289, saved
  by Revit 2017, 2019, 2021 and 2023 to 2027. It's a second reader of the same
  records, so it shows that the record is read right, and not what Revit shows.
- **C**, a count of the catalog alone, on eight files: Autodesk's `rac_advanced`
  of 2019, 2026 and 2027, `rac_basic` of 2024 and `rme_advanced` of 2027, Snowdon
  Towers Architectural of 2024, the BIM4LCA concrete office as built, and the
  project of A. They hold 1,039 views, 127 sheets and 285 placed viewports.

### Before any of them moves

1. **Mark the structs and enums `#[non_exhaustive]`.** None is. Without it each
   field added later is a breaking change, and #2323 and #2503 both added some.
2. **Give the two `look` fields one meaning, or two names.** `ViewPlane::look` is
   `m_viewDir`, which points at the viewer. `ViewFrame::look` and `Camera::look`
   point into the model. They're opposite on all 873 views that have both a plane
   and a frame (C), where `right` and `up` are the same.
3. **Give `Viewport::orientation` an enum** in place of the stored 0, 1 and 2.
4. **Settle where area plans go.** `ViewKind::Plan`'s documentation says it covers
   them, but the 10 `DBViewTypeAreaPlan` views of C are `Other`.
5. **Say where `scale` isn't a drawing scale.** On 91 placed viewports it differs
   from the view's (C). 76 are schedules, where the viewport's is 0. The other 15
   are the 3D views whose `projection_method` is 2, which look like the
   perspective ones: 14 have 0, and one has 0.0104 where its view has 24.9.
   `Viewport::on_sheet` isn't checked on any of these, and with a scale of 0 it
   puts every point at `offset`.

### Field by field

| Field | Proposal | Evidence or reason |
|---|---|---|
| `ViewCatalog::views`, `sheets` | candidate | P. `DBViewProject` is left out on purpose |
| `ViewCatalog::viewports` | candidate | A, P for the placed ones. It also lists the internal ones, whose `sheet_id` is `None` |
| `View::id`, `name` | candidate | P |
| `View::kind` | candidate, after 1 and 4 | from the record's class. Not compared with another reader |
| `View::class` | research | the file's own spelling of what `kind` says |
| `View::description`, `template_id`, `is_template` | candidate | P |
| `View::scale` | candidate, after 5 | A through the viewport, P. The reciprocal: 0.01 is 1:100, where the API's `Scale` is 100 |
| `View::plane` | candidate, after 2 | P |
| `View::view_range` | candidate | P |
| `View::viewer` | candidate, in part | see the next table |
| `View::sheet_number` | research | repeats `Sheet::number` on all 127 sheets (C) |
| `Sheet::id`, `number`, `name` | candidate | P |
| `Sheet::date`, `drawn_by`, `checked_by`, `designed_by`, `approved_by`, `issue_date` | candidate | P |
| `Sheet::scheduled` | candidate | P |
| `Sheet::viewport_ids` | candidate | A, the 14 of one sheet. Its source changed in #2503, after P |
| `Sheet::revision_ids` | candidate | P. Only the revisions set on the sheet by hand, which the name should say |
| `Sheet::parameters` | research | P for what it reads, but built-in parameters and values with units are missing, and `ParameterValue` has to grow for them |
| `Viewport::id`, `sheet_id`, `view_id` | candidate | A, P |
| `Viewport::detail_number` | candidate | P |
| `Viewport::offset` | candidate | A: with `scale` and `orientation` it places all 14. P |
| `Viewport::scale` | candidate, after 5 | A, P. The view's own on 194 of the 285 placed viewports (C) |
| `Viewport::orientation` | candidate, after 3 | A, both turns among them |
| `Viewport::label_origin`, `label_length` | candidate | P. Where the title prints isn't read |
| `Viewport::title_visible`, `extension_line`, `title_family` | candidate | P |
| `Viewport::center` | research | the crop region's middle and not `GetBoxCenter()`: 0.06 to 0.14 ft away on 5 of the 14 (A). `on_sheet` gives the same point from the view's crop |
| `Viewport::crop` | research | repeats the view's own `Viewer::crop` on all 285 (C) |

`View::viewer` carries the fields of `Viewer`, which would move apart:

| Field | Proposal | Evidence or reason |
|---|---|---|
| `Viewer::frame` | candidate, after 2 | P, on placed views |
| `Viewer::crop`, with `CropBox::active` | candidate | A for the rectangle, on the 11 viewports with a crop region. P for the sides' flags and the depth |
| `Viewer::reflected` | candidate | P, on placed views |
| `Viewer::annotation_crop` | research | A, but on only 3 viewports of one file. #2289's comparison is older than the field |
| `Viewer::camera` | research | checked only against the view's own frame, and its projection is a stored number with no name |
| `Viewer::crop_center` | research | repeats the middle of `crop` on all 341 (C) |

`Viewport::on_sheet` would move with `offset`, `scale` and `orientation`.

**What the evidence doesn't cover.** No file saved by Revit 2015, 2016, 2018 or
2022 is in A, P or C. Only A holds the reader to Revit itself, on one project.
Its two turned viewports are the only check of `orientation`.
