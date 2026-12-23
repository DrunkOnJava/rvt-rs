- **Revit 2015 to 2022: bodies from the file's saved graphics by default (#1158).** An element that would be its
  record's bounding box is drawn from the mesh Revit saved for it, as on Revit 2023 to 2027 since 0.18.0. Until now
  it took `--saved-meshes`. With the corners that RE-579 closes, right bodies go from 885 to 1,953 of 4,017 on seven
  held-out projects. Rooms, and the quantities of walls, stay as they were there. Exports grow, `rac_basic`'s from 2
  to 23 MB. `--no-saved-meshes` keeps the boxes.
