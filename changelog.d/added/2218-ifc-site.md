- **`rvt-ifc --site` writes the project's site (#2218, RE-505).** `IfcSite`
  carries the latitude and longitude as Revit's export writes them (degrees,
  minutes, seconds and millionths of a second, each cut toward zero and
  signed), and its placement is turned as Revit's export turns it, with north
  as +y, so a map that places the file by its site gets which way the
  building faces. Each is equal to Revit's own IFC export on the 17 reference
  models (four sites, two of them turned) and on the 11 held-out models whose
  site it reads. The placement stays at the internal origin, and that is not
  compared: on a project whose internal origin sits away from its shared one,
  Revit's shared-coordinates export moves the site by that offset (measured on
  two local files) and this does not, so the building lands that far from
  where that export places it. Three of Autodesk's five sample projects have
  such an offset in their Revit 2025 to 2027 saves, 17 to 27 m (Measure run
  46568211324); writing it is #2218's next step. Off by default, as `rvt-info --site` is, since a real
  project's site gives its building's address away; without it the export is
  unchanged, byte for byte. `RefElevation` is not written: Revit's export
  writes 0 on every model measured, whose internal origins all sit at zero.
  The library takes it as `ExportOptions::with_site`, and `IfcModel` gains
  `site_reference` (`SiteReference`).
