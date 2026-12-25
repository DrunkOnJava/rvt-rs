- **A door's or window's Fire Rating is written on saves from Revit 2015 to
  2023 when the type holds one in its built-in Fire Rating parameter slot
  (#1158).** Before Revit 2024 that value sits in the type's family parameter
  slot (`BuiltInParameter.FIRE_RATING`, -1001206) rather than the type table,
  so it was not attached to the element. A locally authored Revit 2020 save
  whose door type holds `WP17-SYMBOL-EI90` there exports that value as
  `Pset_DoorCommon.FireRating` on both instances in Revit 2020's own IFC
  export, and now does so in `rvt-ifc` too. Saves whose door and window types
  hold no such slot (for example `rac_basic`) are unchanged. A public corpus
  save with a Fire Rating value before 2024 is still needed to hold the
  releases other than 2020 to Revit's export.
