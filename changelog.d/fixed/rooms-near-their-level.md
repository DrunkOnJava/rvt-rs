- **A family instance with no stored room is looked up near the level it sits on (#2411).** When an instance has no room
  calculation point that could be read, the room is asked at the centre of its box. Revit asks the same question at a
  point pulled up to half a foot toward the level's elevation first, and a seat or a piece just under that level can
  belong to the room only there. On a Revit 2019 project this puts 24 seats and one pool in the rooms Revit reports, and
  takes two site elements that rvt-rs had wrongly placed out of rooms.
