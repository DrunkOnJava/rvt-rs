- **A site family's model lines as an IFC `FootPrint` (RE-552) (#2424).** With
  `rvt-ifc --site-lines` or `ExportOptions::with_site_lines(true)`, a site element that draws
  lines, such as the markings of a sports field, has them beside its `Body`: an
  `IfcGeometricSet` of `IfcIndexedPolyCurve` items with true arcs, in the lines' colour. It's
  off by default, like "Export 2D plan view elements" in Revit's own exporter. On a Revit 2019
  project both such families have the 10 curves of Revit's export. By @WallanceLee.
  **Breaking:** `IfcModel` has a new public field, `site_footprints`. A literal that names
  every field needs it, or `..Default::default()`.
