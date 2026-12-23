- **A wall of one layer with a door or window in it takes Revit's own saved shape, too (RE-584) (#1194).** Without an
  opening such a wall did already. The saved shape has the hole, so it's taken where nothing of the wall is left in any
  opening rvt-rs writes, and the openings stay beside it, as in Revit's export. ONELAYERCHANGE
