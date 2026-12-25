- **Curtain mullions along a gable have Revit's `NetSurfaceArea` (RE-644) (#1158).** Where a mullion goes on in a straight
  line, Revit leaves the two end faces out of the area, but not where it slopes. rvt-rs left them out there too: ten
  mullions of Autodesk's `rac_advanced` were 1% to 4% short.
