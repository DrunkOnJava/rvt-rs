- **On a Revit 2015 to 2023 save, a family instance of the Structural
  Foundations category is an `IfcSlab` `BASESLAB` and a wall foundation an
  `IfcFooting` `STRIP_FOOTING`, as from 2024 (#2281).** Those saves' element
  records name no class, so every foundation was written as an `IfcFooting`
  with no predefined type; the class now comes from the element's native
  record (RE-514). On the one held-out project saved in Revit 2023, whose
  export is Revit 2023's own, its 4 foundations equal Revit's by Tag, with
  their `Reference`. On `rst_advanced`'s 2019 save all 294 equal Revit 24.3's
  and 26.5's exports of it by Tag, but both upgrade the file on opening, so
  2015 to 2022 rest on those and on the exporter's source. A wall foundation on a 2015
  to 2022 save still has no type and a generic name (#2333), and
  `IsExternal` is not written on these slabs.
