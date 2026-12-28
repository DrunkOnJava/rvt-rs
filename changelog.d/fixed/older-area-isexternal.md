- **Areas on Revit 2015–2023 saves get their `Pset_SpaceCommon.IsExternal`
  (#1158).** After the steps that attach `IsExternal`, they were left out of the
  older-schema groups, so Autodesk's `rac_advanced` wrote no value for 25 of
  116 spaces on its 2019 and 2022 saves; those 25 are areas, not rooms. The 2024
  save writes false for all 116, and the two older saves now have the same map
  of 116 values. Rooms with values keep them, and exports on 2024–2027 saves
  are unchanged.
