- **Ramp flights.** A Revit 2024 ramp that Revit's export writes as a container
  is written the same way: an `IfcRamp` with no body of its own, whose first part
  is an `IfcRampFlight` carrying the ramp's body, with Revit's own
  GlobalId, and whose other parts are the railings the ramp generated (#2007,
  RE-499). Which ramps are containers is read from each ramp's runs: a ramp with
  a run missing a side boundary, or with no run, stays a plain `IfcRamp`, as in
  Revit's export. The plain side rests on one project (the BIM4LCA office), and
  the flight's `Reference` sets and width follow, and its volume where its
  body is a closed mesh (#2186).
