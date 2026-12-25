- **Beams cut back to a column face get their gross and net areas and volumes on Revit
  2015–2023 saves (#1158).** On the 2019 `rst_basic_sample_project` save 9 beams had no
  `GrossSurfaceArea`, `NetSurfaceArea`, `GrossVolume` or `NetVolume`; their saved mesh is
  a closed prism whose values equal the 2024 save's, and the older save now gives the
  four from it. `CrossSectionArea` and `OuterSurfaceArea` are left out for cut beams on
  these saves, since Revit 2020's own export writes them unlike the 2024 one on five cut
  beams that nothing in the file tells from the others (RE-618).
