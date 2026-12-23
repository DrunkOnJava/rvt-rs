- **A mesh that several elements have is written once, in the IFC and in the GLB (#2357).** Two bolts, chairs or
  mullions of one type that stand the same way have the same mesh, and rvt-rs wrote it out for each. In the IFC it's
  now an `IfcRepresentationMap`, and each element's body an `IfcMappedItem` of it, the form Revit's own export uses.
  In the GLB, and so in the browser viewer, the elements share its buffer. No body moves or changes. The BIM4LCA
  office goes from 123 to 77 MB as IFC and from 69 to 35 MB as GLB, its housing from 31 to 22 MB and from 22 to 15,
  and a steel truss with its 5,512 bolts and washers from 191 to 60 MB and from 128 to 22.
