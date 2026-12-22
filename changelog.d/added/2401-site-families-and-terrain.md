- **Site families and toposolids are exported (RE-524, #2401).** Benches, bike
  racks, tree grates and the other families of Revit's Site category, and the
  toposolids of Revit 2024 and later with their sub-divisions, were left out of
  every export. They are now written with Revit's GlobalIds, names and types: on
  the four BIM4LCA terrain files all 310 that rvt-rs lacked. A toposolid is an
  `IfcGeographicElement` `TERRAIN`. A site family follows its own "Export to IFC
  As" value, and one with none is an `IfcGeographicElement`, as Revit 2026 writes
  it; Revit 2024 writes a second `IfcSite` inside a storey, which IFC4 does not
  allow. 33 of the 82 toposolids have no body yet: the mesh Revit saved for them
  doesn't decode whole, and the box around one would bury what stands on it.
