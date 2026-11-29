- **Doors, windows and lamps drawn part by part.** In the GLB of a Revit 2024
  file, a door, window or lamp drawn from its saved graphics whose parts are of
  see-through and other materials draws each part in the material its render
  style names, the glass at that material's alpha, where the whole element took
  one material before (#2112). Only such an element is split: one with no
  see-through part keeps one material. On the BIM4LCA files measured, every
  window and lamp Revit draws with both kinds, and 69 of 73 and 70 of 72 such
  doors on the office's two files, read within 10 per cent of the see-through
  area Revit's own export gives them. A door whose saved graphics are not read
  stays its record box in one material: 7 of the housing's 17 (its UO-5 doors,
  whose symbol's graphics pass the default graph value budget), so 9 of 17
  there. The IFC export is unchanged.
