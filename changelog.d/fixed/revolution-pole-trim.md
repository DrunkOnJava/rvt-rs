- **A trim loop that runs along the pole of a surface of revolution is read.**
  Where a revolved profile touches its axis (a dome, a half-dome, a rounded
  end), every `u` at the axis is the same point, and a face's loop steps
  along the pole from one edge's end to the next edge's start, whose
  parameters differ by up to the face's angle. `loop_polygon` refused such
  a loop as `a trim loop does not close in the surface's parameters`; it now
  keeps both ends where the surface is a surface of revolution, both ends
  have the same `v`, and the profile's point there lies so near the axis
  that every point of the run is within `STRICT_JOIN` of every other. A
  seam, and any other kind of surface (a `HermiteSurf` among them), is still
  refused, and such a loop needs three distinct points in model coordinates.
  Contributed by oguzhanakk.
