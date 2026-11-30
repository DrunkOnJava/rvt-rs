- **Correction to 0.26.0's Hermite spline entry (#2186, RE-492): on the
  BIM4LCA terrain files the ramp flight 1386050 is drawn within 0.004776 ft
  of Revit's body, not 0.00088 ft.** The 0.00088 ft came from a scorer that
  tested at most 400 of a body's vertices. Tested on every vertex, Revit's
  vertices are within 0.0008773 ft of rvt-rs's surface, and rvt-rs's reach
  0.004776 ft from Revit's. What rvt-rs draws has not changed. Its faces
  meet within 0.000001 ft, but its mesh is left open at 1,388 edges; closing
  those openings could move its volume by at most 2e-13 of it, so it now
  carries `NetVolume` (RE-501).
