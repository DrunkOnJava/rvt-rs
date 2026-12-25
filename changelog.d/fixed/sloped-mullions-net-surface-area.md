- **Curtain mullions that slope have Revit's `NetSurfaceArea` (RE-644) (#1158).** Where a mullion goes on in a straight
  line, Revit leaves the two end faces out of the area, but not along a gable. rvt-rs left them out there too, on ten
  mullions of Autodesk's `rac_advanced` by up to 3%.
