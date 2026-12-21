- **Saved meshes for cold-formed steel framing (#2357).** The planar mesh
  reader checks whether a triangle edge contains a missing boundary point
  before searching the original face boundary. This restores the saved mesh
  of 16 framing elements that fell back to rectangular boxes in the reported
  Revit 2024 model. With `--saved-mesh-graph-values 1200000`, the number of
  recovered boxes rises to 29. Contributed by
  Blogbotana (#2358); puzzbobb found the same fix independently (#2371).
- **Cylinder trim vertices at strip midpoints (#2357).** A saved trim vertex
  that falls exactly at a strip's midpoint is now counted once, where both
  of its edges skipped it. This recovers one further framing box in the
  reported model with a graph budget of 1,200,000 values. Contributed by
  Blogbotana (#2358); puzzbobb found the same fix independently (#2371).
