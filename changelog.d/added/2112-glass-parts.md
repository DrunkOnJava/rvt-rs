- **Glass drawn as glass in doors, windows and lamps.** In the GLB of a Revit
  2024 file, a door, window or lamp drawn from its saved graphics whose parts
  are of see-through and other materials draws its see-through parts in the
  material their render style names, at that material's alpha, and the rest
  opaque, in the element's material or, where that material is see-through as a
  window's is, in rvt-rs's own category colour, where the whole element took one
  material before (#2112). An element with no see-through part is not split. On the
  BIM4LCA files and Core Interior measured, every window and lamp Revit draws
  with both kinds, and 69 of 73 and 70 of 72 such doors on the office's two
  files, read within 10 per cent of the see-through area Revit's own export
  gives them. A door whose saved graphics are not read stays its record box in
  one material: 7 of the housing's 17 (its UO-5 doors, whose symbol's graphics
  pass the default graph value budget), so 9 of 17 there. The IFC export is
  unchanged.
