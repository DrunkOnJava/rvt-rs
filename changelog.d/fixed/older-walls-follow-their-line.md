- **The walls of Revit 2015 to 2023 files have Revit's shape far more often (RE-593) (#1158) (#1535).** Each was its
  record's box, or followed its line only where that box fitted. Now it follows its line, its layers end one by one at a
  corner, and roofs, floors and windows cut it as they cut the shape that Revit saved for it, as on newer files. OLDERCHANGE
  @WallanceLee's two Revit 2019 projects showed what was wrong, and test it.
- **A wall is also cut where two edges cross inside a layer, and ends where its saved shape does if no other wall is
  there (RE-593).** That's on files of every release. NEWERCHANGE
