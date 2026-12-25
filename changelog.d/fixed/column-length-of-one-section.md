- **A column whose section changes has no `Length` (RE-645) (#1158).** Revit's export takes it from a column's one
  extrusion, and gives none to the round column with drop caps of Autodesk's `rac_basic`. rvt-rs wrote the height of its
  box. Columns with a pedestal lose theirs by the same rule.
