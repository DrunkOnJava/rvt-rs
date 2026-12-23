- **A mesh that several elements have is written once in the IFC (#2357).** Two bolts, chairs or mullions of one type
  that stand the same way have the same mesh, and rvt-rs wrote it out for each. Now it's an `IfcRepresentationMap`, and
  each element's body an `IfcMappedItem` of it, the form Revit's own export uses. No body moves or changes. SIZES
