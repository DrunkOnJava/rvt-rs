- **IFC4 files name an IFC4 view definition (#2253).** The header said
  `ViewDefinition [CoordinationView]`, IFC2X3's view, on every IFC4 file. It
  now says `ViewDefinition [DesignTransferView_V1.0]`, the label Revit's own
  IFC4 Design Transfer View export writes. Reference View would be wrong:
  buildingSMART's Reference View 1.2 has no Boolean operations, and rvt-rs
  writes `IfcBooleanResult` bodies. Only the header line changes; no entity
  moves.
