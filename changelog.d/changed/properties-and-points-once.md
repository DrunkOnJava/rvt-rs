- **IFC files are 21 to 63% smaller, with fewer triangles on curved faces** (#2547). A property such as `IsExternal`
  with the value `FALSE` was written again for every element that has it, a mesh listed the corners of each of its
  faces so shared corners appeared three times or more, and cylinders, cones and ruled faces were cut along their
  straight lines even where untwisted. Shared properties, directions and mesh corners are now written once and
  referenced as in Revit's own exports (in GLB too), and straight-line generators take one step unless twisted or
  meeting a curved neighbour across the grid. Autodesk's `rme_advanced` 2025 drops from 100 MB to 37 MB (−63%),
  `rac_advanced` 2025 from 41 MB to 19 MB (−53%, −42% triangles), `rac_basic` 2024 from 24 MB to 18 MB (−27%), and
  Core Interior from 5.2 MB to 3.0 MB (−43%). A script that reads the IFC as text, rather than with an IFC library,
  now finds one `IfcPropertySingleValue` for many elements.
