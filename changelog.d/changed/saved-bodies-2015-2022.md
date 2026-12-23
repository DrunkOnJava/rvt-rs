- **Revit 2015 to 2022: bodies from the file's saved graphics by default (#1158).** An element that would be its record's
  bounding box is drawn from the mesh Revit saved for it, as on Revit 2023 to 2027 since 0.18.0. Until now it took
  `--saved-meshes`. OLDCHANGE Rooms, and the quantities of walls, stay as they were there. `--no-saved-meshes` keeps the boxes.
