# RE-659: a view's visual style, and a 3D view's section box

**Date:** 2026-12-29
**Issues:** #1973 (the visual style a view is drawn with), #1117 (the views of a model)
**Follows:** RE-2289 (a view's frame, its crop box and its camera)
**Files:** the BIM4LCA office as-built (Revit 2024), Autodesk's `rac_basic` of 2021 and `rac_advanced` of 2018
**Probe:** `probes/examples/probe_re659_view_styles.rs`
**Status:** Positive. Every `DBView3d` carries the visual style Revit draws it with, the numbers are the API's own, and the section box of a 3D view is read where it is on. What the number does not say is §5's

## 1. The question

A viewer that shows a Revit model wants to show it the way the model's own author saw it. That means two things: the visual style of the view (wireframe, hidden line, shaded, flat colors, realistic) and, for a 3D view, the box that cuts the model away. Does the file carry them, and can they be read without Revit?

## 2. Where they are in the file

A view's visual style sits in the `ViewDisplayMgr` of its viewer graph, in `m_model.m_surfaces`. It is a number, and it is the Revit API's own `DisplayStyle`:

| number | style |
|---:|---|
| 0 | undefined |
| 1 | wireframe |
| 2 | hidden line |
| 3 | shading |
| 4 | shading with edges |
| 5 | rendering |
| 6 | realistic |
| 7 | flat colors |
| 8 | realistic with edges |
| 9 | textures |

The record is the same in the three releases read here, 2018, 2021 and 2024.

A 3D view's section box is not a `ViewDisplayMgr` field: it is a `DBView3dCutter` in the same graph, whose pointer leads to a `BoundedSpace`. That space holds `m_isOn` (whether the box cuts at all), `m_orig` and `m_basis` (the box's own origin and axes in model feet) and `m_boundOffset` with `m_boundActive` (the six bounds and, side by side, which of them bound). The crop region is a `BoundedSpace` too, so the cutter's own pointer is followed and not the first space found.

## 3. What the three files hold

The office (195 views, 51 sheets):

| style | views |
|---:|---:|
| 1 wireframe | 94 |
| 2 hidden line | 89 |
| 4 shading with edges | 4 |
| 7 flat colors | 3 |
| 8 realistic with edges | 1 |
| none | 4 |

The four views with no style are the four `DBViewTypeAreaPlan` records, a class this reader does not name. Every `DBView3d` carries one: ten of them, four shaded with edges, three flat colors, two hidden line and one realistic with edges. The office has no section box at all.

Autodesk's `rac_basic` of 2021 (51 views, 9 of them 3D) holds 14 wireframe, 29 hidden line, 5 shading with edges, one flat colors and one realistic with edges; the one view with no style is again a `DBViewTypeAreaPlan`. Three of its 3D views carry a section box: 950806 and 959071 (shaded with edges) and 960621 (flat colors).

Autodesk's `rac_advanced` of 2018 (66 views, 8 of them 3D) holds 13 wireframe, 44 hidden line and 8 shading with edges, one view with no style (a `DBViewTypeAreaPlan`), and three section boxes: 168550, 233081 and 249634, all on shaded-with-edges views.

## 4. Held against the names of the views

The three files of §3 were read again with the probe of §6, which prints each view's name beside its number. What the names say agrees with the numbers, with one exception worth naming.

In `rac_advanced` of 2018, "Architectural Presentation 3D", "Building Courtyard", "{3D}", "From Parking Area" and the two "03 - Floor Public - … Rendering" views hold 4, while "Balcony View" and "Fly into Building" hold 2. In `rac_basic` of 2021, "Kitchen" holds 8, "{3D}" holds 7, "From Yard", "Living Room", "Approach", "Section Perspective" and "Solar Analysis" hold 4, and "Highlight Learning Content" and "3D View" hold 2. In the office, "3D-ortho", "3D-ortho2" and "{3D}" hold 7, "RENDI" holds 8, and the plain "3D View" names hold 4 or 2.

The exception: `rac_advanced`'s "03 - Floor Public - Day Rendering" and "… Night Rendering" hold 4, shading with edges, and not 5, rendering. The name says the author expected a rendering; the file says the view is shaded with edges. No view read here holds 5 at all, so the number 5 is not contradicted here — it is simply unseen.

The agreement is not one to one. A hidden line view may be called anything, and a shaded-with-edges view may be called "From Yard". No view in these three files is named after a wireframe view, so that case is not exercised here.

One more thing the names do not say: the class `DBViewRendering` is not the rendering style. Six such records are read — five in `rac_basic` of 2021, one in `rac_advanced` of 2018 — and all six hold 2, hidden line.

## 5. What the number does not say

The style is a number; the style itself is spread over the fields beside it in the file: `m_lighting` (the lighting style), `m_shadows.m_castShadows`, `m_enableSilhouettes`, `m_smoothEdges`, `m_bShowSurfacePatterns`, `m_transparency`, `m_edges`, `m_showHiddenLinesVal` and `m_hlr`, and, for what a view hides, `HiddenElementsViewSettings.m_hiddenElements`, the excluded categories of `IckyExcludedCategoriesSetPtrWrapper.m_categoryIds` and the `FilterOverrides.m_oaSettings`. None of them is read yet.

So a viewer can pick its own style from the number, and draw the edges from its own overlay rather than from Revit's; it cannot yet claim that it reproduces what Revit showed.

## 6. Reproduce

```bash
cargo run --profile ci -p rvt-probes --example probe_re659_view_styles -- MODEL.rvt
```

The probe prints each view's kind, its class, its style number and its name, and the frame and the six bounds of its section box, then the counts by style and by kind.
