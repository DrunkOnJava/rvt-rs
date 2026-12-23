- **More of a wall's quantities (RE-569) (#1016) (#1046).** A wall whose type has several layers gets its `NetSideArea`,
  `GrossSideArea`, `GrossVolume` and `Height` from its saved mesh, however many faces that has. Every wall of one layer that
  has the areas gets its `GrossFootprintArea`, also a short one. On the four versions each of BIM4LCA's housing and office
  and on Autodesk's `rac_basic`, 1,112 of Revit's 1,362 footprint areas are written where 342 were, and 200 to 280 more of
  each of the others. All are Revit's. One layered wall in ten is left out: a large face between its sides can mean that
  Revit adds a second solid's area.
