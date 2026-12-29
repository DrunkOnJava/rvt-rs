# RE-659: a view's visual style, and a 3D view's section box

**Date:** 2026-12-29
**Issues:** #2289 (the views reader this extends), #2331 (which fields move out of research into the stable API)
**Follows:** RE-2289 (a view's frame, its crop box and its camera)
**Related:** #1973 (the overrides a view sets on elements) is not read, and neither is anything else beside the number
**Files:** 48 files: Autodesk's `rac_basic`, `rac_advanced`, `rme_basic`, `rme_advanced`, `rst_advanced` and `rst_basic` of 2018 to 2027, the five Snowdon Towers models of 2024, and the BIM4LCA office as-built of 2024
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

The field is read the same way in every release read here, 2018 to 2027.

A 3D view's section box is not a `ViewDisplayMgr` field: it is a `DBView3dCutter` in the same graph, whose pointer leads to a `BoundedSpace`. That space holds `m_isOn` (whether the box cuts at all), `m_orig` and `m_basis` (the box's own origin and axes in model feet) and `m_boundOffset` with `m_boundActive` (the six bounds and, side by side, which of them bound). The crop region is a `BoundedSpace` too, so the cutter's own pointer is followed and not the first space found.

## 3. What the corpus holds

Forty-eight files, 4974 views, of which 676 are 3D views. Every one of the 676 carries a style. Five numbers are met over the whole corpus: 1 wireframe, 2 hidden line, 4 shading with edges, 7 flat colors and 8 realistic with edges. The five other numbers of the enumeration are not met.

The only views that carry no style are the 37 `DBViewTypeAreaPlan` records, a class this reader does not name.

The section box is read on 185 views over the corpus: 121 of them shaded with edges, 47 hidden line, 16 flat colors and one realistic with edges. Which files hold them is a property of the model, not of the release:

| file | views | styles (1 / 2 / 4 / 7 / 8) | section boxes |
|---|---:|---|---:|
| `rac_basic` 2018, 2019, 2020 | 51 | 14 / 29 / 5 / 1 / 1 | 3 |
| `rac_basic` 2021 to 2027 | 51 | 14 / 29 / 5 / 1 / 1 | 3 |
| `rac_advanced` 2018, 2019, 2020 | 66 | 13 / 44 / 8 / – / – | 3 |
| `rac_advanced` 2021 to 2027 | 67 | 13 / 45 / 8 / – / – | 3 |
| `rst_basic` 2018 to 2027 | 84 | 25 / 43 / 2 / 10 / 3 | 1 |
| `rst_advanced` 2019 | 65 | 24 / 36 / 3 / 2 / – | 0 |
| `rme_basic` 2019, 2023 to 2027 | 162 | 24 / 110 / 28 / – / – | 9 |
| `rme_advanced` 2019, 2024 to 2027 | 165 | 24 / 114 / 27 / – / – | 10 |
| Snowdon Towers architectural 2024 | 409 | 157 / 215 / 2 / 29 / 4 | 4 |
| Snowdon Towers electrical 2024 | 143 | 65 / 73 / 4 / 1 / – | 1 |
| Snowdon Towers hvac 2024 | 86 | 40 / 45 / 1 / – / – | 0 |
| Snowdon Towers plumbing 2024 | 146 | 61 / 65 / 20 / – / – | 0 |
| Snowdon Towers structural 2024 | 116 | 50 / 52 / – / 13 / – | 6 |
| BIM4LCA office as-built 2024 | 195 | 94 / 89 / 4 / 3 / 1 | 0 |

The three boxes of `rac_basic` are on the views 950806 (shaded with edges), 959071 (shaded with edges) and 960621 (flat colors); the three of `rac_advanced` are on 168550, 233081 and 249634, all shaded with edges. The office has none.

## 4. Held against the names of the views

The names of the views do not lead to their numbers. The same name carries a different number from one file to the next: "{3D}" holds 7 in `rac_basic`, 4 in `rac_advanced`, 8 in `rst_basic` and 7 in the office. A name may also promise a style the file does not carry: Snowdon Towers' "Architectural Presentation 3D (No Shadows)" holds 7, flat colors, where `rac_advanced`'s "Architectural Presentation 3D" holds 4, shading with edges; and "03 - Floor Public - Day Rendering" holds 4, shading with edges, and not 5, rendering. No view read here holds 5 at all, so that number is not contradicted, it is simply unseen.

A plain name says nothing either: in the office, "3D View 1" and "3D View 2" hold 4 while "3D View 3" and "3D View 4" hold 2, where the "3D View 1..4" of `rst_basic` all hold 2. In `rac_basic`, "Kitchen" holds 8, "{3D}" holds 7, "From Yard", "Living Room", "Approach", "Section Perspective" and "Solar Analysis" hold 4, and "Highlight Learning Content" and "3D View" hold 2. In `rst_basic`, "Structure (Complete)" holds 8, "Analytical Model" holds 7 and "Structural Model & Analytical Combined" holds 1.

One more thing the names do not say: the class `DBViewRendering` is not the rendering style. Seventy-five such records are read over the corpus, in `rac_basic` (five), `rac_advanced` (one) and `rst_basic` (one) among others, and all seventy-five hold 2, hidden line.

## 5. What the number does not say

The style is a number; the style itself is spread over the fields beside it in the file: `m_lighting` (the lighting style), `m_shadows.m_castShadows`, `m_model.m_enableSilhouettes`, `m_model.m_smoothEdges`, `m_model.m_bShowSurfacePatterns`, `m_model.m_transparency`, `m_edges`, `m_showHiddenLinesVal` and `m_hlr`, and, for what a view hides, `HiddenElementsViewSettings.m_hiddenElements`, the excluded categories of `IckyExcludedCategoriesSetPtrWrapper.m_categoryIds` and the `FilterOverrides.m_oaSettings`. None of them is read yet, though the probe prints the first ones beside the number.

They are what tells two views apart. In `rac_advanced` of 2024, "Architectural Presentation 3D" holds 4 with lighting and shadows on and silhouettes on, and "{3D}" holds 4 with lighting on and shadows off. In Snowdon Towers, "Architectural Presentation 3D" holds 7 with shadows on and smooth edges on, and no lighting, where the same name in `rac_advanced` holds 4 with lighting and shadows on and smooth edges off.

The shape of these fields is not the same in every release: the records of 2018 to 2020 carry `m_bShowSurfacePatterns` and `m_normals`, those of 2021 to 2023 carry `m_bShowSurfacePatterns` alone, and those of 2024 to 2027 carry neither. What reads is what the release writes.

So a viewer can pick its own style from the number, and draw the edges from its own overlay rather than from Revit's; it cannot yet claim that it reproduces what Revit showed.

## 6. Reproduce

```bash
cargo run --profile ci -p rvt-probes --example probe_re659_view_styles -- MODEL.rvt
```

The probe prints each view's kind, its class, its style number and its name, the frame and the six bounds of its section box, the fields that sit beside the style number, then the counts by style and by kind.
