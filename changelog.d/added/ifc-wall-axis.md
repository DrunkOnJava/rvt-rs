- **A wall is written with its `Axis`, the line Revit's export writes beside its `Body`.**
  Revit's IFC4 export gives a wall a second representation, `Axis` / `Curve3D`, in an
  `Axis` subcontext of the model context (`IfcGeometricRepresentationSubContext`,
  `GRAPH_VIEW`): an `IfcIndexedPolyCurve` of two points along the wall's local X. rvt-rs
  now writes the same for a wall with a rectangular body, along the longer side of its
  record box, centred on the wall's placement; a wall with any other profile gets none.
  Consumers that lay walls out from their location lines (outlines, joins, room bounds)
  read it instead of guessing the line from the body. Revit's export of Core Interior
  writes an `Axis` on all 360 of its walls, and rvt-rs now writes one on each of them,
  matched by `Tag`, the same length and the same two ends in the world, either way
  round, none different: the widest difference is 3.3e-6 ft against a tolerance of 1e-4
  ft, on the longest axis of 145.5 ft. `tests/wall_axis.rs` checks it on the corpus
  model. The export gains 360 `IfcIndexedPolyCurve`, 360 `IfcShapeRepresentation`, 360
  `IfcCartesianPointList3D` and one subcontext, and no other element or value moves.
