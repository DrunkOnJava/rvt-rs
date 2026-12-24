- **Every part of a body has its colour and transparency in the IFC file (RE-589) (#2112).** rvt-rs wrote a material's
  colour on the material alone, so nothing said which part of a door is glass. Now each item of a body has the surface
  style of its material, as in Revit's export. What's drawn from Revit's saved shape, such as a door, a chair or a
  lamp, is written in parts, one for each material, and a wall, floor or ceiling of several layers as a solid for each
  layer. On five projects 24,433 of 24,681 bodies have exactly the styles of Revit's export, where none had, and
  on others that it wasn't worked out on 4,220 of 4,234. On held-out ones it's HELDSAME of HELDALL: most of the rest
  has no colour there yet. The GLB and the browser viewer draw such parts in their own
  materials, too, on every release.
