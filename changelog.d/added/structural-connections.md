- **Structural connections are exported (RE-560) (#2357).** The bolts, washers, embeds and studs of Revit's Structural
  Connections category are each an `IfcBuildingElementProxy` with its body, as in Revit's own exports of two buildings,
  which have 5,562 of them. rvt-rs left them all out, and an export didn't say so. A connection placed with Revit's own steel
  tools is counted as `element_record_steel_connection` and not written: no export at hand shows what Revit writes for
  one.
