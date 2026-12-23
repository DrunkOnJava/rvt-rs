- **A mesh that several elements have is written once, in the IFC and in the GLB (#2357).** Two bolts, chairs or
  mullions of one type that stand the same way have the same mesh, and rvt-rs wrote it out for each. In the IFC it's
  now an `IfcRepresentationMap`, and each element's body an `IfcMappedItem` of it, the form Revit's own export uses.
  In the GLB, and so in the browser viewer, the elements share its buffer. No body moves or changes. SIZES
