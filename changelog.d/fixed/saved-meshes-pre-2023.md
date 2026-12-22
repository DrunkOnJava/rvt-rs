- **`rvt-ifc --saved-meshes` now draws a Revit 2015 to 2022 file's boxed
  bodies from their saved graphics, as the switch's documentation says.**
  The switch sets `SavedMeshScope::All`, but the saved-graphics reader gate
  still named 2023 to 2027 (`Options::releases`), so on an older file the
  switch changed nothing: every body stayed its record's box. The scope now
  reads the releases it names (`NATIVE_RELEASES`, 2015 to 2027); the default
  scope is still 2023 to 2027. On a file older than 2023 every decoder
  diagnostic makes a mesh partial (RE-342 §5.6: 271 owners of 24 older files
  stop at a view-resolved instance), so a mesh that does not decode whole
  keeps its box. On a Revit 2019 project measured here `--saved-meshes` now
  draws 11,140 of 11,299 boxed bodies (10,957,131 triangles); 147 keep
  their box, 3 have no saved mesh (#1158, #2396). Against Revit's own exports of
  seven held-out projects of Revit 2018 to 2022, 1,813 of 4,017 bodies are exactly
  Revit's with the switch, where 868 were.
