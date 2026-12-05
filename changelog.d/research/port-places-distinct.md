- **`tools/re/port_places_vs_ifc.py` counts each of Revit's connectors once
  where its export writes a port name several times (#869).** Revit's export of
  Autodesk's Revit 2026 MEP sample writes 644 port names two to five times at
  the same place, and two of the scorer's groups counted each copy. No model
  behind an earlier figure repeats a name (RE1, the BIM4LCA offices), so those
  figures stand.
