- **`rvt-info --site` reports a project's site (#2218, RE-505).** Its latitude and
  longitude, and where its internal coordinates sit in its shared ones (the
  internal origin's east, north and elevation in feet, and the turn of its x
  axis), read from the project's active `GeoLocation` and `GeoSite` records,
  each equal to Revit's own IFC export on the 23 models RE-505 measured. It is
  read only with `--site` (one file, text or JSON), since a real project's site
  gives its building's address away and reading it costs a pass over the file's
  records (on Measure's 101 models a median 71 ms, up to about 4 s on the
  largest); JSON then carries it as
  `site`, and `--redact` replaces it with `<redacted: site location>`. The library exposes it as
  `RevitFile::site_location` (`rvt::site::SiteLocation`). Families and releases
  before Revit 2023 report none, and the IFC export does not write it yet.
