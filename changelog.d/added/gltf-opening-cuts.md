- **The GLB and the viewer cut each opening out of the element it voids.**
  A door's or window's hole, a wall's profile and cut openings and a floor's
  sketch void are open in the drawn wall or slab, as an IFC viewer draws the
  `IfcRelVoidsElement` the STEP file already writes; until now the glTF drew
  every host whole. Each opening is the one the STEP writer writes, in the
  same place, and the hole is lined with its reveals where it lies inside
  the body. Against Revit's own `Qto_WallBaseQuantities`, the walls of the
  BIM4LCA office drawn at Revit's `NetVolume` go from 18 to 46 of the 97
  Revit measures with openings (as-built) and from 13 to 30 of 85
  (building permit); no wall that matched before stops matching. Over 100
  local files of Revit 2008 to 2027, 1,767 bodies are cut (1,744 walls,
  23 slabs), on 45 files; no body grows, none is left open, and export time
  is unchanged. On Core Interior exactly the 93 walls Revit voids change,
  each losing its openings' volume. A body drawn in parts of several
  materials (#2112) is not cut, and an opening whose outline does not
  triangulate as it stands leaves its host whole. The work is bounded, since
  a hostile file sets how many openings there are: a body past a limit over
  100 times the most any measured body takes is drawn whole, its mesh's name
  says so, and `rvt-gltf` warns.
