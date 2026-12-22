- **MEP systems are written as Revit writes them (RE-538).** Each duct system, pipe
  system and circuit is an `IfcDistributionSystem` with Revit's GlobalId, its type's
  name, its `PredefinedType` (`VENTILATION`, `SEWAGE`, `ELECTRICAL` and so on) and its
  ports beside its elements. It was an `IfcSystem` with a name alone. Files of Revit 2015
  to 2023 have their systems too, and a name may be in any script.
