- **MEP spaces are exported (RE-528).** A Revit Space is recorded as a room is, in a
  category of its own, and was left out. Each is now an `IfcSpace` with its number,
  name, storey and outline, and `RvtElementRecordGeometry.SpaceKind` `mep_space`. On
  `rme_basic` and `rme_advanced` they are the 87 of Revit's own exports. Elements
  still go into rooms alone.
