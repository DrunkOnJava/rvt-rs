- **A Revit 2027 save's flight types for sketched runs are `USERDEFINED`.**
  Revit's IFC exporter from 27.3 writes a stair flight type whose run style it
  cannot name as `USERDEFINED`, with `NOTDEFINED` as its `ElementType`, where
  earlier exporters wrote `NOTDEFINED`; three exports of a reporter's Revit 2027
  model by 27.3 and 27.4 show it. rvt-rs now writes a flight type that way on a
  Revit 2027 save where every flight it types is a sketched run, read from the
  run cell its native record holds (RE-217 §14). On the 15 stair models with a
  Revit export, each run's cell matches Revit's flight type by Tag: straight
  runs `STRAIGHT`, spiral ones `SPIRAL`, and the two sketched runs, on one
  building, `NOTDEFINED`. Winder runs, which Revit names `WINDER`, and runs whose
  record isn't read stay `NOTDEFINED`; no model rvt-rs is measured on has a
  winder run. An exporter older than 27.3 still writes `NOTDEFINED`, and the
  file doesn't say which exporter read it. Stair types are taken only by the
  narrower rule of the next entry: the `NOTDEFINED` stair types on the models
  scored include floors and ladders written as `IfcStair`, which have no runs.
  `IfcModel` gains
  `sketched_runs`: code that builds an `IfcModel` with a struct literal
  naming every field adds it, or uses `..Default::default()` (#2110).
