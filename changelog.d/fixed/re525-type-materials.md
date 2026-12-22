- **Fittings, terminals and fixtures no longer get a material they don't have
  (RE-525).** On Autodesk's MEP samples every duct fitting, pipe fitting and air
  terminal was "Wood - Laminated", or on older saves "Damp-proofing" or
  "Tarmacadam". rvt-rs searched a family type's data for a material's id, and in a
  project made from a template those ids are small numbers that turn up by chance.
  The type's own record now decides, on Revit 2015 to 2027. On three samples 5,284
  elements get exactly the material of Revit's export, as 43 of the BIM4LCA timber
  office do, and none that was right changes. Before Revit 2024 such an element is
  written with no material rather than a wrong one.
