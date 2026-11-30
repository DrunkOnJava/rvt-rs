- **Ramp flights carry their volume.** The `IfcRampFlight` a container ramp's
  body moves to gets `Qto_RampFlightBaseQuantities.NetVolume`, the volume of
  its body where that body is a closed mesh, or one whose openings cannot
  move its volume by more than 1e-5 of it (#2186). That is now all 20 flights
  of the BIM4LCA files, each equal to Revit's. Any other body gets none, and
  so does a mesh whose openings could move it further.
