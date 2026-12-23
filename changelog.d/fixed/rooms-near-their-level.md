- **A family instance with no stored room is looked up near the level it sits on (RE-551) (#2411).** When an instance has
  no room calculation point that could be read, the room was asked at the centre of its box. For a family that takes no
  host Revit asks at a point pulled up to half a foot toward the level's elevation, and a seat or a piece just under
  that level can belong to the room only there. On @WallanceLee's Revit 2019 project this puts 24 seats and one pool in
  the rooms Revit reports, and takes two site elements that rvt-rs had wrongly placed out of rooms. On Autodesk's
  `rme_advanced` it puts five fittings in Revit's space. It also takes the place of two rules that rvt-rs had for
  fittings. Of those the one for another Level stays only where a room is read as no more than its outline.
