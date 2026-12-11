- **Saved meshes for framing with nested components (#2357).** Framing whose
  saved graphics point to its nested instances in document coordinates can
  draw the nested surfaces in its body once both sides' native records agree
  on ownership. Parts already drawn in the IFC retain their own geometry.
  This recovers 13 framing boxes in the reported Revit 2024 model.
- **Cylinder trim vertices at strip midpoints (#2357).** Count one incident
  edge when a saved trim vertex falls exactly at a strip midpoint. This
  recovers one further framing box with a graph budget of 1,200,000 values.
