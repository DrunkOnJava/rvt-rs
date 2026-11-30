- **A project's site location and position, read by structure (RE-505).** The
  probe `probe_2218_geo_site` reads the active `GeoLocation` (through
  `ActiveGeoLocationTrackingElement`), its transform and its `GeoSite` with the
  crate's existing reader, and `tools/re/geo_site_vs_ifc.py` compares them with
  Revit's export. Latitude, longitude, the site's turn and its position (both
  offsets and the elevation) are equal on all 23 models with an export read
  (eight projects, Revit 2023 to 2026);
  on the two whose position is not zero, one fixed the convention and a
  held-out model, predicted first, confirmed it exactly. Where a map
  conversion's CRS comes from is not read yet (#2218). Nothing is written to
  the IFC export yet.
