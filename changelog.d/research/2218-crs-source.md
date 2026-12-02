- **Where a Revit export's map conversion takes its CRS from (RE-505, #2218).**
  revit-ifc takes the EPSG code from the export setup, and from the site's
  coordinate-system definition only when the setup names none. The probe
  `probe_2218_crs_source` finds, on all 12 BIM4LCA files, a stored setup
  naming the code their exports write (EPSG:3879), ten of them a second setup
  naming another (EPSG:3857), and no site CRS definition in any partition.
  Which stored setup an export used is not in the file, so rvt-rs writes no
  `IfcMapConversion`.
