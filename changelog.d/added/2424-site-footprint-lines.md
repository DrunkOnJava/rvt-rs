- **Site model lines as an IFC `FootPrint` representation (#2424).** The saved
  graphics of a site family's line-only branches are now read when
  `rvt-ifc --site-lines` (or `ExportOptions::with_site_lines(true)`) is set;
  the default is off. Each element that draws lines gets, beside its `Body`,
  one `FootPrint` representation: an `IfcGeometricSet` of
  `IfcIndexedPolyCurve` items whose arcs are `IfcArcIndex` segments, styled
  with an `IfcStyledItem` and `IfcCurveStyle` in the line's colour. No JSON
  property is added. On the measured Revit 2019 model both site families
  with model lines then carry the 10 curves Revit's own IFC export gives
  them; nothing changes without the option.
  **Breaking:** `IfcModel` gains the public field
  `site_footprints: BTreeMap<usize, Vec<SiteFootprint>>` (empty by default,
  serde default); an exhaustive `IfcModel { ... }` literal needs it, or
  `..Default::default()`.
