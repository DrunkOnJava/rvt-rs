- **Ramp flights carry their type's name.** The `IfcRampFlight` a container
  ramp's body moves to gets the `Reference` sets its entity takes, each holding
  the ramp type's name from the ramp's `Pset_RampCommon.Reference`:
  `Pset_RampFlightCommon` and `Pset_EnvironmentalImpactIndicators`, as Revit's
  export gives them (#2186). The flight's base quantities and Snowdon Towers'
  flight material are still not written.
