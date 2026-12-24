- **Walls of one layer have their `Length` (RE-601) (#1584) (#1046).** Revit's exports give a wall one of two lengths, and
  rvt-rs wrote it only where both are the same. Now it's known what decides: a wall of one layer always has the length
  of its line as cut back at its corners. LENCHANGE @WallanceLee's report of a project whose lengths were missing led to it.
