- **A trim loop that runs along the pole of a surface of revolution is read.**
  Where a revolved profile touches its axis (a dome, a half-dome, a rounded
  end), every `u` at the axis is the same point, and a face's loop steps
  along the pole from one edge's end to the next edge's start, whose
  parameters differ by up to the face's angle. `loop_polygon` refused such
  a loop as `a trim loop does not close in the surface's parameters`; it now
  keeps both ends where the straight run between them in the parameters is
  one point in model coordinates (nine samples within `STRICT_JOIN`), so a
  seam is still not taken for a pole.
