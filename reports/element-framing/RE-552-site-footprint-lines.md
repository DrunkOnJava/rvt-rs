# RE-552: site model lines as an IFC `FootPrint` representation, behind an option

**Date:** 2026-12-22
**Issues:** #2424.
**Artefacts:** a private Revit 2019 architectural model (sha256 `acfb7880ea58c10a9ac49015763ec03e3a7f056e21d4c0e96f25bc985efcc1b9`, local only) and its Revit 2019 IFC4 export after turning "Export 2D plan view elements" on (sha256 `b43620d009c80146c26478211c87ce31c998735ebd678b4ab4158181aa8e4049`, 158,110,153 bytes, Creation date 2026-12-22 22:39:35, local only). Both are private and not on Measure; only counts and geometry are reported here.
**Probe:** `probes/examples/probe_re552_site_lines.rs`, counts only
**Status:** positive on this model. With `--site-lines` on, both `OST_SITE` saved-graphics elements that carry model lines get a `FootPrint` representation: one `IfcGeometricSet` of 10 `IfcIndexedPolyCurve` items (6 arcs as one `IfcArcIndex` each, one full circle as two half-circle `IfcArcIndex`es, 3 lines). Revit's own export gives the same two instances 10 items each (6 `IfcTrimmedCurve`, 1 `IfcCircle`, 3 `IfcPolyline`): the 3 lines are identical, the 6 trimmed arcs agree in centre (worst 1.471e-6 m), radius (worst 1.040e-6 m) and endpoints (worst sum 8.704e-14 m), and our two half-arcs draw the radius-3 full circle at the origin. With the option off (default) nothing is emitted for these elements.

## 1. What the file holds

The saved graphics of a site family instance can be a family of annotated model lines beside (or without) triangles. The graph's `GLine` and `GArc` leaves are read only when the element belongs to `OST_SITE`, the leaf's `m_GInfo.m_tag >= 0`, `m_flags & 0x200` is set, and `m_GInfo.m_categoryId` names a positive style ElementId (the rules the local site-families patch measured, issue #2424); a path is kept when it has at least 2 finite points on one Z.

- `GLine`: `m_origin + t * m_dirVec` for the two `m_endParams`.
- `GArc`: `m_center + m_radius * (cos(a) * m_xVec + sin(a) * m_yVec)`, with a zero `m_endParams` range read as a full turn. 24 steps of 4 points (97 points) are sampled so the first, middle and last point of every arc (and every quarter of a full circle) are on the analytic curve.
- Style: the `GStyleElem` record with `m_id` = the ElementId, `m_categoryId` = `OST_SITE`, `m_gstyleType` = 1, exactly one `GStyle` child, whose `m_color` is a 24-bit `0x00BBGGRR`.

## 2. What rvt-rs writes

`ExportOptions::with_site_lines(true)` / `rvt-ifc --site-lines` (default off) asks the saved-mesh pass to sample those curves for the `OST_SITE` candidates, and only while the option is on. The saved points are turned into the element's own frame (subtract the element origin, subtract the placement turn about Z), kept only inside the element's decoded mesh bounds with a 0.01 ft margin, and capped at 500,000 points. An element with more than 4,096 curves has none.

The writer adds, beside the element's `Body` and in the same `IfcProductDefinitionShape`, one `FootPrint` `IfcShapeRepresentation` (type `GeometricSet`) with an `IfcGeometricSet` per colour, of `IfcIndexedPolyCurve` items: an `IfcLineIndex` for a line, one `IfcArcIndex` for an arc, and two `IfcArcIndex`es for a full circle (5 points, 2 half arcs). An `IfcStyledItem` on the set names an `IfcCurveStyle` whose `IfcColourRGB` is the style's RGB. No JSON property is added; the curves are IFC geometry only.

## 3. Measured on the 2019 model

| | 4562043 | 4562212 |
| --- | ---: | ---: |
| Revit `FootPrint` items | 10 (6 arc + 3 line + 1 circle) | 10 (same) |
| rvt-rs `FootPrint` items with `--site-lines` | 10 `IfcIndexedPolyCurve` | 10 `IfcIndexedPolyCurve` |
| lines matched (endpoint difference) | 3 / 3, 0 m | 3 / 3, 0 m |
| trimmed arcs matched (centre / radius / endpoints) | 6 / 6, 1.471e-6 m / 1.040e-6 m / 8.704e-14 m | 6 / 6, same |
| full circle | centre (0,0), radius 3 m, two half-arches | centre (0,0), radius 3 m, two half-arches |
| colour | black: `IfcColourRGB` (0,0,0) from the style's `m_color` 0 | black |
| Revit placement turn | 90 deg | 180 deg |

Revit's own `FootPrint` items are `IfcTrimmedCurve` on `IfcCircle`, `IfcCircle` and `IfcPolyline` in millimetres; ours are `IfcIndexedPolyCurve` (points in metres) per the requested shape. Revit 2019 writes no `IfcCurveStyle` for this `FootPrint`; the colour comes from the style record in our read, and an explicit style with RGB (0,0,0) is emitted. Both instances get their own `IfcGeometricSet` under one `FootPrint` representation. The baseline export (`--saved-meshes` without `--site-lines`, this branch and upstream main) carries no `FootPrint` for either element and its byte count/size is unchanged by this code with the switch off.
