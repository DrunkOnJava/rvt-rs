- **Matching oblique plane–cylinder boundaries (experimental).** With
  `unstable-research` and `RVT_AGREEING_STRIP_PLAN=1`, cylinder strip crossings
  go onto the shared analytic intersection when both saved samples agree.
  Both faces take the same ordered chain. It closes the gaps seen by the
  generated #2161 probe while leaving the default exporter unchanged (#2085).
  A scoped attachment enables it with `SavedMeshRecovery::SharedBoundaryWithAgreeingStrip`.
