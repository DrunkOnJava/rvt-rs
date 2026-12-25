- **A grid line that is in no grid is counted (RE-539) (#2547).** An `IfcGrid` needs lines of two directions, so a line that
  is left alone in its direction is in none, in Revit's export too. rvt-rs left it out without a word. The diagnostics and
  `rvt-ifc`'s summary name such lines now, and those that cross no storey.
