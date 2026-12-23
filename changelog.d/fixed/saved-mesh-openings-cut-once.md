- **A body drawn from its saved mesh has all its faces in the GLB and the viewer.** The mesh Revit saves has
  its openings already, and rvt-rs cut them out once more. That took away the faces inside a door or window
  opening, and the underside of a wall that stands over a curtain wall. The IFC export doesn't change.
