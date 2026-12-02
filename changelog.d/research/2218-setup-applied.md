- **Each stored export setup applied by Revit itself (RE-505 §7, #2218).**
  Revit 2024, run on Autodesk's Design Automation with the BIM4LCA office
  as-built file's own setups, writes the same map-conversion numbers from its
  EPSG:3857 setup as the published EPSG:3879 export. Two independent signs tie
  the published export to the 3879 setup: its georeferencing (the code and the
  CRS strings) and its base quantities. That setup's own cloud export failed,
  and the cause is not read. rvt-rs still writes no `IfcMapConversion`.
