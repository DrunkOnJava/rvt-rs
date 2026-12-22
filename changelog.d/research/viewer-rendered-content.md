- **Rendered content in the Saved mesh export (experimental).** With
  `unstable-research`, `SavedMeshFidelity::rendered_content` (set by
  `ExportOptions::with_saved_mesh_fidelity`,
  `attach_scoped_with_limits_recovery_fidelity_and_control`, or
  `RVT_RESEARCH_RENDERED_ASSETS=1` on any export) reads again the Planting
  and Entourage elements whose detail-3 graphics draw nothing, with the
  rendered-asset reading on: the display mesh beside a named type-5 library
  asset, as Revit draws it at Fine. A body the ordinary pass draws is never
  read again, a partial one keeps its own refusal, and the default export is
  unchanged. On Snowdon Towers Architectural 2026, all 127 such boxes
  (17 trees, 100 shrubs, 10 people) become meshes, 120,390 triangles.
