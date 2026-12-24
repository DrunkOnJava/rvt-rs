- **Walls of one layer have their `Length` (RE-601) (#1584) (#1046).** Revit's exports give a wall one of two lengths, and
  rvt-rs wrote it only where both are the same. Now it's known what decides: a wall of one layer that has
  a `Height` has the length of its line as cut back at its corners. On the BIM4LCA office 244 of 607 walls have a `Length` now, where 93 had, and
  each is Revit's. @WallanceLee's report of a project whose lengths were missing led to it.
