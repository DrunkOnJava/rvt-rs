- **A Revit 2027 save's flight types left `NOTDEFINED` are `USERDEFINED`.**
  Revit's IFC exporter from 27.3 writes a stair flight type whose run style it
  cannot name as `USERDEFINED`, with `NOTDEFINED` as its `ElementType`, where
  earlier exporters wrote `NOTDEFINED`; three exports of a reporter's Revit 2027
  model by 27.3 and 27.4 show it. rvt-rs now writes those flight types the same
  way on Revit 2027 saves. Its flight types equal Revit's on all 15 stair
  models scored, and on that model's 9 typed flights. Stair types are left as
  they are: on four BIM4LCA housing files rvt-rs leaves one stair type
  `NOTDEFINED` that Revit names `HALF_TURN_STAIR` (#2110).
