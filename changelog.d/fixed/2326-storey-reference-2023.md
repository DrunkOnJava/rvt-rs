- **A Revit 2023 save's storeys take their Level type's name as
  `Pset_BuildingStoreyCommon.Reference`, as from Revit 2024 (#2326).** The
  shared native reader of an `ElementId` read only Revit 2024's `m_id.m_id64`;
  it now reads the older `m_id.m_id` too. On the one held-out project saved in
  Revit 2023 with Revit's own export, all 4 storeys equal Revit's; on Autodesk's
  2023 samples, all 15 storeys of the three whose exports have storeys equal
  the same project's 2024 save (`rst_basic`'s 2023 export has none). Einhoven's
  one storey gains it too, with no Revit export to check.
  The walls reader keeps reading only the 2024 shape: reading the older one
  moved `rme_basic`'s walls to a flat cover where its 2024 save steps them, as
  #1584 had measured.
