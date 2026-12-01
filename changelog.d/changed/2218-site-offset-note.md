- **`rvt-ifc --site` says when it leaves the site short of Revit's placement
  (#2218).** On a project whose internal origin sits away from its shared one,
  Revit's shared-coordinates export moves the site by that offset, and
  `--site` does not yet; the export now notes it (`ExportNote::SiteOffsetNotWritten`,
  which carries no value). Measure's `site_vs_ifc` compares the site's
  position too, so such a project reads one line DIFFERENT instead of passing.
