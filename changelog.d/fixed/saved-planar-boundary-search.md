- **Saved meshes for cold-formed steel framing (#2357).** The planar mesh
  reader checks whether a triangle edge contains a missing boundary point
  before searching the original face boundary. This restores the saved mesh
  of 16 framing elements that fell back to rectangular boxes in the reported
  Revit 2024 model. With `--saved-mesh-graph-values 1200000`, the number of
  recovered boxes rises to 29.
