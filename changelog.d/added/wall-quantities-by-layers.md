- **More of a wall's quantities (RE-569) (#1016) (#1046).** A wall whose type has one layer gets its `GrossFootprintArea`
  wherever it has its side areas and its saved mesh confirms the plan it's drawn from, also a short one, and a wall with
  no hole in its faces gets its `GrossSideArea` and `GrossVolume`. QUANTCHANGE A layered wall gets nothing new: Revit
  writes its areas in one kind of export and not in another.
