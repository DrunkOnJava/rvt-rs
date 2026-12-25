- **Walls of several layers have their `Length` and their `GrossFootprintArea` (RE-621) (#1046) (#1584).** Revit's
  exports give two different lengths there, by the kind of export. rvt-rs writes the one of the wall itself, cut back where
  it meets others, which is also how long its `Axis` is. On the BIM4LCA office 225 of 304 layered walls have one now, where
  7 had. A Reference View from Revit has the whole location line's length instead, which goes on into the walls it joins.
- **`--revit-property-sets` writes a wall's `Length` in its `Dimensions` (RE-621).** It's the length that Revit shows for
  the wall, that of its whole location line. A curtain wall has it too.
