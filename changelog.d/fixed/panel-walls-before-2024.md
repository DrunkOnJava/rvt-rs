- **A wall that fills the place of a curtain wall's panel is written on files from before Revit 2024, too (RE-625)
  (#1158).** It was left out, and the curtain wall around it was drawn wrong. Now it's an `IfcCurtainWall` with its own
  shape under that one, as in Revit's exports, and the wall that holds them has its opening. On BIM-Speed's Vitoria,
  the one building here with such walls, that's four. A curtain wall in a panel's place stays out, and its panels are
  written.
