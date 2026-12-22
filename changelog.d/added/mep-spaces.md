- **MEP spaces are exported (RE-528).** A Revit Space is recorded as a room is, in a
  category of its own, and was left out. Each is now an `IfcSpace` with its number,
  name, storey and outline, and `RvtElementRecordGeometry.SpaceKind` `mep_space`. On
  `rme_basic` and `rme_advanced` they are the 87 of Revit's own exports. A space that a
  linked model bounds, as in an MEP file that links its architecture, is left out as in
  Revit's exports and counted in the diagnostics. Elements still go into rooms alone.
