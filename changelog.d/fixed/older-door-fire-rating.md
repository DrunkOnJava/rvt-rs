- **A door's or window's Fire Rating is written on saves from Revit 2015 to
  2020 when the type holds one in its built-in Fire Rating parameter slot
  (#1158, RE-647).** Before Revit 2024 that value sits in the type's family
  parameter slot (`BuiltInParameter.FIRE_RATING`, -1001206) rather than the
  type table, so it was not attached to the element. A locally authored Revit
  2020 save whose door type holds `WP17-SYMBOL-EI90` there exports that value as
  `Pset_DoorCommon.FireRating` on both doors and their type in Revit 2020's own
  IFC export, and now does so in `rvt-ifc` too. Revit 2019's own IFC export of
  `rac_advanced` writes `20 Minute` on ten doors' `Pset_DoorCommon` and no door
  type; `rvt-ifc` now writes those same ten element properties and no type
  property. Saves whose door and window types hold no such slot (for example
  `rac_basic`) are unchanged. Revit 2021 to 2023 are not changed: Revit 2021's
  export also writes `FireRating` in `Pset_ConcreteElementGeneral`, a set whose
  IFC4 definition does not apply to doors, so that release is left for a
  separate change. Releases 2015 to 2018 are read by the same path but have no
  local Revit-exported oracle holding a value.
