- **Pipes, ducts and compound ceilings of a file saved in Simplified Chinese have
  their system family's name in Chinese** (#2339): `管道类型`, `矩形风管`,
  `圆形风管` and `复合天花板`, where rvt-rs wrote `Pipe Types`, `Rectangular Duct`,
  `Round Duct` and `Compound Ceiling`. On four local CHS projects from Revit 2019
  and 2020, these cover 26,828 names; all 31,251 generated system-family names in
  those files now follow the API. Files saved in other locales are unchanged. The
  map still covers only the families and locales measured; the rest stay in English.
