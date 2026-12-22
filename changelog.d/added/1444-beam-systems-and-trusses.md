- **Beam systems and trusses (#1444) (RE-537).** Each is an `IfcElementAssembly`
  (`BEAM_GRID` or `TRUSS`) with Revit's GlobalId, name and storey, and holds its beams, as
  Revit's IFC4 exports write them. Its beams were loose, some in another storey than
  Revit's: 23 joists of Autodesk's `rac_advanced` sample were two floors up. Revit 2015
  to 2027.
