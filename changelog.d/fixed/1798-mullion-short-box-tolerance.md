- **Curtain mullions whose own axes leave their box nearly undetermined get
  a box that feeds saved-mesh kept-end inference, adding `NetSurfaceArea`
  (#1798).** On all four BIM4LCA office exports, the lower mullion-box-solver
  floor adds Revit's value for 25 concrete mullions per model (50 over the
  two concrete outputs) and 28 timber mullions per model (56 over the two
  timber outputs). No existing value changes; only the mullion box solver
  uses 0.001, not every mullion geometry or quantity path, and other
  oriented boxes keep 0.05. Missing values per model are 107→82 concrete
  and 117→89 timber. The lowered floor directly admits 10 distinct boxes
  across the four files; the remaining gained areas are already-solved
  neighbour boxes unlocked by them, 28 distinct gained mullions by
  ElementId in all.
