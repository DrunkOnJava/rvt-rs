- **`rvt::research::symbol_graphics`: a family symbol's saved graphics, for
  a sheet printer (#2288).** `read` gives each symbol's curves (`GLine`,
  `GArc`, `GEllipse`) as points and its solids as triangles grouped by face,
  in the symbol's frame, as flat arrays. Each primitive carries its graphics
  style (`m_GInfo.m_categoryId`), its flags, and the chain of `GFilter`
  conditions on its way as stored (`GConditionDir`, `GConditionInt`,
  `GConditionCut`), left for the caller to test against a view. A nested
  family instance is its symbol's id and transform, so a shared symbol is
  read once. `placements` gives each family instance's symbol and placement.
  Behind `unstable-research`.
