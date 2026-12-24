- **Pipes, ducts and compound ceilings of a file saved in Simplified Chinese have
  their system family's name in Chinese** (#2339, #2518): `管道类型`, `矩形风管`,
  `圆形风管` and `复合天花板`, where rvt-rs wrote `Pipe Types`, `Rectangular Duct`,
  `Round Duct` and `Compound Ceiling`. Revit's own IFC4 export of two of the files has the
  pipes' and ducts' names, too. They were the last 26,828 of 31,251 system-family names in four
  projects from Revit 2019 and 2020 that weren't in Chinese yet. Other files don't change. By @WallanceLee.
