- **Each pipe has the `Constraints` Revit's export writes with its property sets (RE-610) (#96).**
  Its Start, End and Middle Elevation, each end's Centerline, Bottom, Top, Invert and Obvert
  Elevation, its justification and its `Slope` come from its own record, as a duct's do. On
  Snowdon Towers Plumbing (Revit 2025) all 16 values are Revit's on 3,051 of 3,051 pipes, and
  `Slope` on 1,963 of 1,963. Before, a pipe had at most its `Reference Level`.
