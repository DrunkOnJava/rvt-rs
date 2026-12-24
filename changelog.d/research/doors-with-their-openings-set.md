- **Why some doors and windows have no `Reference` in Revit 2021's exports (RE-602) (#2053).** A door that cuts two
  walls has a second opening there, and both get one property set: the opening's if that wall has a lower ElementId than
  the door, the door's if it's higher. That holds for all 27 such openings of one project and all 6 of another, and
  Revit 2024 does it on none of 173. rvt-rs writes the door's own set, and the census counts these elements apart now.
  @WallanceLee's exports led to it.
