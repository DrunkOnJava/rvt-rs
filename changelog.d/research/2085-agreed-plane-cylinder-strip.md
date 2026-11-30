- **Matching oblique plane–cylinder boundaries (experimental).** With
  `unstable-research` and `RVT_AGREEING_STRIP_PLAN=1`, cylinder strip crossings
  go onto the shared analytic intersection when both saved samples agree.
  Both faces take the same ordered chain. It closes the gaps seen by the
  generated #2161 probe while leaving the default exporter unchanged (#2085).
  A scoped attachment enables it with `SavedMeshRecovery::SharedBoundaryWithAgreeingStrip`.
  Measured on `97c0cd95` with the strip plan alone turned on (Measure
  46482453385), 35 of
  120 exports differ: the six BIM4LCA office files, 4 of the 18 held-out
  files, Snowdon Towers Architectural and Autodesk's samples of 2023 to 2027.
  No body changes its source and no class's count against Revit's export
  moves; on the office as built, the 25 railings that move keep their count
  of vertices more than 0.001 ft from the other export's surface, both ways
  (Measure 46490128276; `research-tools/2222/` on
  `refs/archive/2026-11-30/2222-office-count`). `SharedBoundaryWithAgreeingStrip`
  also turns on the five other recovery switches, a combination not yet on Measure.
