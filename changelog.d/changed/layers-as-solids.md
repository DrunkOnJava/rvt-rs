- **A wall, floor or ceiling of several layers has several items in its IFC body (RE-589).** It's a solid for each layer
  now, as in Revit's export in the Reference View, where it was one for the whole. Together they're the body it had. A program that reads only
  the first item of a `Body` gets one layer. An element that's drawn from Revit's saved shape has an item for each
  material in the same way.
