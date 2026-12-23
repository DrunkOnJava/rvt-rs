- **A beam's saved mesh with slivers in it can give the beam its body (RE-581) (#1839).** Revit's mesh of a beam that is
  cut against a round column, at an angle or with a step often doesn't quite close, so rvt-rs didn't trust it and drew the
  beam along its whole line. Now it takes the mesh where that covers the beam's whole section at both ends, and all its
  sides. On a concrete frame of @HWT-25's, all 895 beams with a saved mesh end where Revit's do.
- **A sloping steel tube that's cut square is hollow (RE-581) (#1839).** It was drawn as a solid bar, where a level one
  was drawn from Revit's mesh already. Found by @HWT-25. Measured on no file of the project's own: none has one.
