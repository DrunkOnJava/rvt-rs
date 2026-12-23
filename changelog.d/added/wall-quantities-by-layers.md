- **More of a wall's quantities (RE-569) (#1016) (#1046).** A wall whose type has one layer gets its `GrossFootprintArea`
  wherever it has its side areas and its saved mesh confirms the plan it's drawn from, also a short one, and a wall with
  no hole in its faces gets its `GrossSideArea` and `GrossVolume`. On the reference models 1,194 of Revit's 1,442
  footprint areas are equal, where 386 were, and 3,070 of 3,756 gross side areas and volumes, where 2,957 were; none
  differs. A layered wall that had no areas still has none, since Revit writes them in one kind of export and not in
  another.
