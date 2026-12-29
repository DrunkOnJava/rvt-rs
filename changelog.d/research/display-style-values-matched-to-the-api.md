- **A view's visual style is the Revit API's `DisplayStyle` number (#1973).** The
  field behind `View::display_style` holds 0 undefined, 1 wireframe, 2 hidden
  line, 3 shading, 4 shading with edges, 5 rendering, 6 realistic, 7 flat
  colors, 8 realistic with edges and 9 textures. Reading it on the BIM4LCA
  office as-built, on Autodesk's `rac_advanced` 2018 and on `rac_basic` 2021
  gives 1, 2, 4, 7 and 8, and the names of the views agree on their own:
  "{3D}" holds 7, "Kitchen" holds 8, "Architectural Presentation 3D" holds 4,
  "Balcony View" holds 2. The name is not the style, though: "03 - Floor
  Public - Day Rendering" holds 4, and the `DBViewRendering` records hold 2.
  The number is not the whole style either: lighting, shadows, silhouettes,
  smooth edges, transparency and the view's own hidden elements, excluded
  categories and filters sit beside it in the file, and none of them is read
  yet. A viewer uses the number to pick its own style, and draws the edges
  from its own overlay rather than from Revit.
