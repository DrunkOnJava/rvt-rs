- **Foundation family instances are `IfcSlab` `BASESLAB`, and wall
  foundations `IfcFooting` `STRIP_FOOTING`.** Every element of the
  Structural Foundations category that was not a floor was written as an
  `IfcFooting` with no `PredefinedType`. Three Revit IFC4 exports of
  Autodesk's `rst_basic` and Snowdon Towers Structural samples (made on
  Autodesk's cloud engines) write all 109 piles, round foundations and pile
  caps as `IfcSlab` `BASESLAB` and all 13 wall foundations as `IfcFooting`
  `STRIP_FOOTING`, and rvt-rs now does the same on saves of 2024 to 2027,
  whose records name their class. Their bodies are unchanged; a slab gains
  `Pset_SlabCommon`'s `Reference` and `IsExternal`, and on a 2027 save its
  `BASESLAB` is on its type only, as for other slabs. Saves of 2015 to 2023
  are as before (#2281, RE-512).
