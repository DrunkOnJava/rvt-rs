- **A vertical framing element gets no `Slope`.** rvt-rs wrote the angle of
  its location line, 90 degrees, in its common set. Both IFC4 exports of
  `rst_advanced`'s 2019 save, by Revit 2024 and by Revit 2026, write 0 on its
  10 vertical members, and the line's angle on its 12 sloped ones. Where
  Revit's 0 comes from isn't read, so the value is left out (#2285).
