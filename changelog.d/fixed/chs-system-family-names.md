- **System family names follow a `CHS` file's locale** (#2339). On one Revit
  2019 file saved in `CHS`, 2,193 walls, 145 floors and 9 curtain walls are
  `基本墙`, `楼板` and `幕墙` in the Revit API type name, where rvt-rs wrote
  `Basic Wall`, `Floor` and `Curtain Wall`. Files saved in other locales are
  unchanged.
