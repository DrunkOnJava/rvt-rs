- **Wall foundations are named and typed as Revit names them (#2318, RE-513).**
  A wall foundation's type is named only in its native record (a
  `ContFootingType`'s `SymbolInfo`), which rvt-rs didn't read, so each wall
  foundation was written `StructuralFoundation-<id>` with no type object and no
  `Reference`. It now takes the type's name and the family `Wall Foundation`,
  and the type's name as its `Pset_FootingCommon` `Reference`, as Revit's IFC4
  exports of Autodesk's `rst_basic` 2024 save write them
  (`Wall Foundation:Bearing Footing - 900 x 300:<id>`, typed by one
  `IfcFootingType`).
