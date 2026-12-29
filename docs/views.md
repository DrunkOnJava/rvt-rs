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

A 3D view whose section box is on also carries it (`Viewer::section_box`): the
`BoundedSpace` its `DBView3dCutter` points to, with its own origin, axes and
six bounds in model feet. It isn't the crop region, which is the `Viewer`'s own
bounded space. A view's visual style is `View::display_style`
(`ViewDisplayMgr.m_model.m_surfaces`). Its numbers are the Revit API's public
`ViewDisplayStyle`: 0 undefined, 1 wireframe, 2 hidden line, 3 shading,
4 shading with edges, 5 rendering, 6 realistic, 7 flat colors, 8 realistic with
edges, 9 textures. Reading the field on Autodesk's `rac_basic`,
`rac_advanced`, `rme_basic`, `rme_advanced` and `rst_basic` of 2018 to 2027, on
the five Snowdon Towers models of 2024 and on a BIM4LCA office of 2024 gives
1, 2, 4, 7 and 8. The five other numbers of the enumeration are not met in
these files.

A view's name is not a guide to its number. The same name holds different
numbers from one file to the next: "{3D}" holds 7 in `rac_basic`, 4 in
`rac_advanced` and 8 in `rst_basic`. A name may also promise a style the file
does not carry: Snowdon Towers' "Architectural Presentation 3D (No Shadows)"
holds 7, flat colors, where `rac_advanced`'s "Architectural Presentation 3D"
holds 4, shading with edges; and "03 - Floor Public - Day Rendering" holds 4,
shading with edges, and not 5, rendering. And a plain name says nothing at
all: in the office, "3D View 1" and "3D View 2" hold 4 while "3D View 3" and
"3D View 4" hold 2, where the "3D View 1..4" of `rst_basic` all hold 2. The
number is the thing to read.

That number is not the whole style. The same `m_surfaces` value covers views
that look different: `rac_advanced`'s "Architectural Presentation 3D" holds 4
with lighting and shadows on and silhouettes on, its "{3D}" holds 4 with
lighting on and shadows off. The fields that tell them apart sit beside it in
the same record, and none of them is read: lighting (`m_lighting`), shadows
(`m_shadows.m_castShadows`), silhouettes (`m_model.m_enableSilhouettes`),
smooth edges (`m_model.m_smoothEdges`), surface patterns
(`m_model.m_bShowSurfacePatterns`) and transparency (`m_model.m_transparency`).
The probe `probes/examples/probe_re659_view_styles.rs` prints them beside the
number. The same holds for a view's own graphics and
visibility: the hidden elements, the excluded categories and the filters are in
the file, in `HiddenElementsViewSettings`, `IckyExcludedCategoriesSetPtrWrapper`
and `FilterOverrides`, and none of them reaches the reader.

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
- Not read: the rest of a view's own display settings — lighting
  (`m_lighting`), shadows (`m_shadows.m_castShadows`), silhouettes
  (`m_enableSilhouettes`), smooth edges (`m_smoothEdges`), surface patterns
  (`m_bShowSurfacePatterns`), transparency (`m_transparency`), the edge and
  hidden-line flags (`m_edges`, `m_showHiddenLinesVal`, `m_hlr`), the hidden
  elements (`HiddenElementsViewSettings.m_hiddenElements`), the excluded
  categories (`IckyExcludedCategoriesSetPtrWrapper.m_categoryIds`) and the
  filters (`FilterOverrides.m_oaSettings`). They are all in the file and can be
  read; what is missing is the transport — the scene layer and the wasm build
  don't carry them to the viewer. Per-view filters and view graphics remain
  the open upstream work (#1973).
- Also not read: the view title's printed position, how far a view's
  annotation reaches, the uncropped view's extent, sheet size, and anything
  that needs Revit to print. The browser viewer, Python bindings and MCP
  server do not expose the catalog yet.
