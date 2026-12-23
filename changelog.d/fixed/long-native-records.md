- **An element with a long native record is read whole (RE-561) (#2357).** The record holds the history of what cut the
  element, so a purlin with many bolt holes has several hundred thousand values. Most readers stopped at 100,000 and
  lost all of it, its structural usage and location line too. The limit now grows with the record's length, up to
  1,000,000. On a contributor's roof truss 13 braces are `IfcMember` as in
  Revit's export, where they were `IfcBeam`, and seven doors of the BIM4LCA housing have Revit's overall size.
