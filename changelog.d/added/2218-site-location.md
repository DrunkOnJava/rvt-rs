- **`rvt-info` reports a project's site (#2218, RE-505).** Its latitude and
  longitude, and where its internal coordinates sit in its shared ones (the
  internal origin's east, north and elevation in feet, and the turn of its x
  axis), read from the project's active `GeoLocation` and `GeoSite` records,
  each equal to Revit's own IFC export on the 23 models RE-505 measured. JSON
  carries it as `site`; `--redact` replaces it with `<redacted: site location>`,
  since a real project's site gives its address away. The library exposes it as
  `RevitFile::site_location` (`rvt::site::SiteLocation`). Families and releases
  before Revit 2023 report none, and the IFC export does not write it yet.
