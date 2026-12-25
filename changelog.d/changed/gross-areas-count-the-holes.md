- **The gross area of a floor or ceiling counts its holes (RE-620) (#1016).** IFC4 defines it so, and Revit's exporters
  write it so since 22.7, 23.4 and 24.2. Revit 24.0's took the holes off, and rvt-rs had followed that. The `GrossVolume`
  goes with it, and `NetVolume` stays as it was.
- **A wall with a recess in one side has no `GrossSideArea` and no `GrossVolume` (RE-620) (#1046).** Revit's exporters
  disagree there: the newer ones count the recess twice.
