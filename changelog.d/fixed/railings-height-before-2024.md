- **Railings on Revit 2016 to 2023 saves now carry their type's height in `Pset_RailingCommon.Height` (#1158).**
  Older saves wrote the railing's type and reference but omitted the height. They now read the top rail
  height from the railing type's native record, as 2024 and later saves already did. All ten railings of
  Autodesk's `rac_basic` get 1.1 m on each measured older save, equal to its 2024 export.
