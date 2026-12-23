- **A family instance that draws nothing is left out, as in Revit's export (RE-557) (#2357) (#2358) (#1496).** A
  connection node made of plates and bolts that are families of their own draws nothing itself, and neither does an
  opening family that only cuts its host. rvt-rs wrote each as a box. On eight files with Revit's own export none of
  the 185 is in it. The parts of a node stay. The diagnostics count what's left out as `element_draws_nothing`. It
  applies where the saved graphics are read, by default from Revit 2023 on. A new `IfcEntity::LeftOut` stands in such
  an element's place in the model.
