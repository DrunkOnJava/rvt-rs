- **Built-in parameters are named where Revit's own export names them
  (#1962, RE-515).** A saved value whose parameter id is negative has no
  definition in the file; 46 such ids are now named by pairing their values
  with Revit's IFC export with "Export Revit property sets", on puzzbobb's
  19 Revit 2025 models and, local only, Snowdon Towers HVAC and
  Architectural. `rvt-elements`, Python and the viewer list them by name,
  with the SI value of a length, area, volume or angle. A family type's
  built-in slots are read from the field that export showed: a window
  type's Width and Height from `m_value`, Revit's value on 88 and 93 types
  and none contradicted. Levels and phases an ElementId names get their
  name too. `rvt-ifc --revit-property-sets` writes the named ones in the
  set and on the IFC classes Revit's export showed them in: properties
  equal to Revit's on Snowdon Architectural 59,625 → 76,364, HVAC
  50,173 → 53,842, the R2025 models 2,502 → 3,086 (the 84 more that
  differ are Revit 2025's 1/304.8² lengths), with no value Revit's
  export contradicts or leaves out that `main` does not; the
  diagnostics count the values written under a name matched on Snowdon
  alone (`revit_property_sets_local_only_values`). The default export is
  unchanged. Ids Revit's export does not tell apart stay unnamed.
