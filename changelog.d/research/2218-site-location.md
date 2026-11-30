- **A project's site location and its turn, read by structure (RE-505).** The
  probe `probe_2218_geo_site` reads the active `GeoLocation` (through
  `ActiveGeoLocationTrackingElement`), its transform and its `GeoSite` with the
  crate's existing reader, and `tools/re/geo_site_vs_ifc.py` compares them with
  Revit's export: latitude, longitude and the site's turn are equal on all 14
  models measured (2024 Core Interior, RE1 Architecture and the 12 BIM4LCA
  files), the turn within 1.5e-14°. Offsets, elevation and where a map
  conversion's CRS comes from are not read yet (#2218). Nothing is written to
  the IFC export yet.
