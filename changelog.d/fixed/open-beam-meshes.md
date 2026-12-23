- **A beam's saved mesh with slivers in it can give the beam its body (RE-581) (#1839).** Revit's mesh of a beam that is
  cut against a round column, at an angle or with a step often doesn't quite close, so rvt-rs didn't trust it and drew the
  beam along its whole line. Now it takes the mesh where that covers the beam's whole section at both ends, and all its
  sides. It's for 16 beams of a concrete frame that @HWT-25 measured, and should end them where Revit does.
