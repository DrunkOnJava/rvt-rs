- **A wall of several layers has every cut that Revit gives it (RE-588) (#1194).** rvt-rs ends each layer at a corner
  where Revit does, but it didn't know of every roof, beam and wall that runs into a wall. It takes those cuts from
  Revit's saved shape of the wall now, layer by layer, and keeps the corners. LAYERSCHANGE
