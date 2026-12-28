- **A door's Mark is read (RE-651).** Revit keeps it as the door's number, in a part of the record that rvt-rs skipped, so
  only doors in curtain walls had one. `rvt-elements`, Python and `rvt-ifc --revit-property-sets` have it now. All 258
  marks compared with Revit's exports are equal.
