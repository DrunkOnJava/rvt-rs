- **A beam drawn along its line says why Revit's saved mesh of it isn't used** (#2282, #1839). Such a beam kept its drawn
  section without a word where its mesh was only partly readable, was open, or wasn't in the file at all. Now it has a
  `SavedMeshRefusal`, as every element drawn as a box has, and `exported.saved_mesh_refusals` counts it. No body changes.
