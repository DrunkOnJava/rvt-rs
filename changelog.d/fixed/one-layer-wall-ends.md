- **A wall of one layer stands where Revit's does (RE-520).** rvt-rs builds a
  wall from its line, its joins and its record, and some joins came out wrong: an
  end up to 0.94 ft past the wall it joins, or a base up to 6.89 ft too low, on
  the BIM4LCA concrete housing. On Revit 2023 to 2027 such a wall now takes its
  ends, base and top from the mesh Revit saved for it, where that mesh is
  complete and ends in whole faces, and its record says `BodyEndsSource`. Of the
  208 walls this moves on the BIM4LCA models and three of Autodesk's samples, 193
  are now exactly Revit's and none is further from it. Walls of several layers
  keep the body they had: Revit's export cuts their layers one by one at a
  corner, which the mesh doesn't show.
