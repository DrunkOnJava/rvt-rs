- **A wall of one layer is the wall Revit saved (RE-520, #1474).** rvt-rs builds
  a wall from its line, its joins and its record, and some came out wrong: an end
  up to 0.94 ft past the wall it joins, a base up to 6.89 ft too low, a gable
  drawn to its full height. On Revit 2023 to 2027 such a wall now takes its ends,
  base and top from the mesh Revit saved for it, and its record says
  `BodyEndsSource`. On 2023 to 2025 one that is no straight block, and has no
  opening, is drawn from that mesh. Of 289 walls this changes on the BIM4LCA
  models, three of Autodesk's samples and thirteen Revit 2025 models, 221 become
  exactly Revit's, 58 were and stay so, and none is further from it. Walls of several layers keep the body they had: at a corner
  Revit's export cuts their layers one by one, which the mesh doesn't show.
