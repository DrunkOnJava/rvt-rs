- **An element that stores its own GlobalId keeps it (RE-540).** Revit can save an
  element's IFC GUID on the element and writes that one when it exports. rvt-rs always
  worked one out. On three of Autodesk's MEP samples 121 split pipes, ducts and conduits
  now have Revit's GlobalId, and so has every other element both exports hold. Revit 2024
  and later.
