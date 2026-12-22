- **A plumbing fixture whose family names no IFC class is an `IfcFlowTerminal`, as
  Revit writes it (RE-531, #792).** It was an `IfcSanitaryTerminal`. In Revit's own
  exports of six files all 345 such fixtures are `IfcFlowTerminal`, typed by an
  `IfcDistributionElementType`. A fixture with an "Export to IFC As" value of its own
  or its type's keeps that class. If you look for `IfcSanitaryTerminal` in an export,
  look for `IfcFlowTerminal` too, as you would in Revit's.
