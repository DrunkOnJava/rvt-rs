- **Saved planar boundary restoration and cylinder trim crossings (#2357).**
  `retain_boundary_points_within` now checks whether an omitted boundary
  point lies on a triangle edge before scanning all original boundary edges
  and charging them to the planar work budget, preventing complex framing
  and truss faces from falling back to boxes. `strip_crossings` now uses a
  half-open interval `[lo, hi)` at each strip midpoint so a trim vertex
  landing on a narrow strip's midpoint is counted once instead of dropped by
  both incident edges.
