- **Glass drawn see-through, part by part.** In the GLB of a Revit 2024 file, a door,
  window or lamp drawn from its saved graphics whose parts are of glass and of
  other materials draws its glass at the glass material's alpha and the rest
  opaque, where the whole element took one alpha before (#2112). On the BIM4LCA
  files measured, every window and lamp Revit draws with both kinds, and 69 of
  73 and 70 of 72 such doors on the office's two files, read within 10 per cent
  of the see-through area Revit's own export gives them; a door with no saved
  parts, as 7 of the housing's 17 are, keeps one alpha (9 of 17 there). The
  IFC export is unchanged.
