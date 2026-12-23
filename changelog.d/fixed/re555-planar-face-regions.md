- **A saved planar face draws its regions in their own materials when they split it.** On Revit 2019 and 2020,
  when the regions of a saved planar face have render styles other than the face's own and tile it, the exporter
  now draws each region as its own part with its own render style instead of drawing the whole face once in the
  parent's style (#2426, RE-555). A face whose regions overlap, leave a gap or do not tile it is still refused.
  On a 2019 model element, the saved graphics go from 96 triangles in three render styles to 168 in four, matching
  the add-in's mesh for that element; this is one element in one file, not a measured corpus total.
