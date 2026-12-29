- **A view's visual style is the Revit API's `DisplayStyle` number (#2289).** The
  field behind `View::display_style` holds 0 undefined, 1 wireframe, 2 hidden
  line, 3 shading, 4 shading with edges, 5 rendering, 6 realistic, 7 flat
  colors, 8 realistic with edges and 9 textures. Reading it on 48 files —
  Autodesk's `rac_basic`, `rac_advanced`, `rme_basic`, `rme_advanced`,
  `rst_advanced` and `rst_basic` of 2018 to 2027, the five Snowdon Towers
  models of 2024 and a BIM4LCA office as-built of 2024 — gives 1, 2, 4, 7 and
  8, and the five other numbers of the enumeration are not met. The name of a
  view does not lead to its number: "{3D}" holds 7 in `rac_basic`, 4 in
  `rac_advanced` and 8 in `rst_basic`, and "03 - Floor Public - Day Rendering"
  holds 4 and not 5. The number is not the whole style either: lighting,
  shadows, silhouettes, smooth edges, transparency and the view's own hidden
  elements, excluded categories and filters sit beside it in the file, and none
  of them is read yet. A viewer uses the number to pick its own style, and
  draws the edges from its own overlay rather than from Revit.
