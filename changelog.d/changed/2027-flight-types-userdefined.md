- **A Revit 2027 save's flight types left `NOTDEFINED` are `USERDEFINED`.**
  Revit's IFC exporter from 27.3 writes a stair flight type whose run style it
  cannot name as `USERDEFINED`, with `NOTDEFINED` as its `ElementType`, where
  earlier exporters wrote `NOTDEFINED`; three exports of a reporter's Revit 2027
  model by 27.3 and 27.4 show it. rvt-rs now writes those flight types the same
  way on Revit 2027 saves. On the 15 stair models scored, every flight's
  `PredefinedType` equals Revit's by Tag, and on that model the flights it
  leaves `NOTDEFINED` are the ones Revit writes `USERDEFINED`. An exporter
  older than 27.3 still writes `NOTDEFINED`, and the file doesn't say which
  exporter read it. Stair types are left as they are: on four BIM4LCA housing
  files rvt-rs writes no `HALF_TURN_STAIR` type and one more `NOTDEFINED` type
  than Revit's export (#2297) (#2110).
