- **Non-straight walls in `OST_WALLS` (`FamilyInstance` and `FaceWall`,
  #2369).** `wall_instances_from_records_with_classes` (2024+) and the 2023
  record wall-join pass now skip the straight-wall bbox join-trim solver
  for `FamilyInstance` and `FaceWall` records. On Snowdon Towers Sample
  Architectural (2024), Parapet Cap Bandstand (`1996153`, `FamilyInstance`)
  is now drawn from its saved mesh (248 triangles) instead of an 8.09 m
  thick join-trimmed prism, and the 16 `FaceWall` trellis members
  (`2220542`..`2220557`) keep `BodySource = partition_element_record_bbox`
  with `SavedMeshRefusal = partial: unsupported surface HermiteSurf`
  instead of claiming `partition_element_record_join_trimmed`.
