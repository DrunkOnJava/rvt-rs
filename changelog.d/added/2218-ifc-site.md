- **`rvt-ifc --site` writes the project's site (#2218, RE-505).** `IfcSite`
  carries the latitude and longitude as Revit's export writes them (degrees,
  minutes, seconds and millionths of a second, each cut toward zero and
  signed), and its placement is turned as Revit's export turns it, with north
  as +y, so a map that places the file by its site gets both where the
  building is and which way it faces. Each is equal to Revit's own IFC export
  on the 17 reference models (four sites, two of them turned) and on the 11
  held-out models saved in Revit 2023 or later. The placement stays at the
  internal origin: on a project whose internal origin sits away from the
  shared one, Revit's shared-coordinates export also moves the site, which
  this does not. Off by default, as `rvt-info --site` is, since a real
  project's site gives its building's address away; without it the export is
  unchanged, byte for byte. `RefElevation` is not written: Revit's export
  writes 0 on every model measured, whose internal origins all sit at zero.
  The library takes it as `ExportOptions::with_site`, and `IfcModel` gains
  `site_reference` (`SiteReference`).
