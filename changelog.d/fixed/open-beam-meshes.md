- **A beam cut against a round column, at an angle or with a step ends where Revit's does (RE-581) (#1839).** Revit's
  saved mesh of such a beam often has slivers at the cut, so rvt-rs didn't trust it and drew the beam along its whole
  line. Now it does where the mesh covers the beam's whole section at both ends, and all its sides. Measured by
  @HWT-25 on a concrete frame, whose 16 such beams it's for.
