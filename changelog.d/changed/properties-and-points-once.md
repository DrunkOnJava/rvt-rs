- **IFC files are 17 to 62% smaller** (#2547). A property such as `IsExternal` with the value `FALSE` was written
  again for every element that has it, and a mesh listed the corners of each of its faces, so a point where three faces
  meet was in the file three times. Each is written once now and named wherever it's needed, as in Revit's own exports.
  No element, value or body changes, except that a corner here and there moves by a millionth of a metre and triangles
  without an area are gone. Autodesk's `rme_advanced` 2024 takes 39 MB where it took 103, the BIM4LCA office 46 where it
  took 78, and Core Interior 3.0 where it took 5.2. A script that reads the IFC as text, rather than with an IFC
  library, now finds one `IfcPropertySingleValue` for many elements.
