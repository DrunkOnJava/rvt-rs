- **An element hosted on an external one is external, as in Revit's export (RE-573).** A shade support bolted to a curtain
  wall, or a fitting on an outside wall's face, had `IsExternal` false. Revit asks the host where nothing on the element
  or its type says, and the host's host after it. On three of Autodesk's samples 147 building element proxies had the
  wrong value, and now all of them have Revit's.
