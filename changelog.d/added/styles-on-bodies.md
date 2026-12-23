- **Every part of a body has its colour and transparency in the IFC file, where viewers look for them (RE-589) (#2357)
  (#2112).** rvt-rs wrote a material's colour on the material alone. Many viewers read it on the body, so glass could
  come out black and a door in one colour. Now each item of a body has the surface style of its material, as in Revit's
  export. What's drawn from Revit's saved shape, such as a door, a chair or a lamp, is written in parts, one for each
  material, and a wall, floor or ceiling of several layers as a solid for each layer. On five projects STYLESTOTAL bodies
  have exactly the styles of Revit's export, where none had. The GLB and the browser viewer draw such parts in their own
  materials too, on every release. Found through @Blogbotana's screenshots.
