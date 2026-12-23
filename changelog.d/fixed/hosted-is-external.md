- **What's fixed to an external element is external, as in today's Revit (RE-573).** A shade support bolted to a curtain
  wall, or a fitting on an outside wall's face, had `IsExternal` false. Revit asks the host where nothing on the element
  or its type says, and the host's host after it. On three of Autodesk's samples 206 building element proxies had the
  wrong value, and now all of them have the one of Revit 2026's exporter. A part nested in another family, such as a
  window's trim, stays not external, as Revit writes it.
