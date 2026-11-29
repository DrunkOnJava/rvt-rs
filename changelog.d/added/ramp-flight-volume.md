- **Ramp flights carry their volume.** The `IfcRampFlight` a container ramp's
  body moves to gets `Qto_RampFlightBaseQuantities.NetVolume`, the volume of
  its body where that body is a closed mesh (#2186). Any other body, and a
  mesh that does not close, gets none.
