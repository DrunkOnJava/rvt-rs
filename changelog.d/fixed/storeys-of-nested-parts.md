- **A part of a nested family is on the storey of the family it's directly in (RE-598) (#2358).** That holds for a part of a
  beam, brace or truss member, and of an instance on a work plane, as in Revit's exports. It was on the storey its height
  gives. On a contributor's steel project 255 parts were a storey too high.
- **A column or wall is on the Level its own record names (RE-598).** Of the two Levels its element record lists, rvt-rs took
  one by height, which was wrong for two columns that start 8 m above their Base Level.
