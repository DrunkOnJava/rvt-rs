- **`SavedMeshFidelity` and `for_each_element_mesh`: a front end can ask
  for the rendered content Revit draws.** `ExportOptions` gains
  `with_saved_mesh_fidelity`; its default is the export as it was, byte for
  byte (the `.ifc`, apart from its header's time, and the `.glb` of Snowdon
  Towers Architectural 2026, Snowdon Towers Site 2026 and
  `rac_advanced_sample_project` are unchanged). `SavedMeshFidelity::viewer()`
  reads the planting and entourage candidates whose detail-3 graphics draw
  nothing, which the export keeps as their record's box: first again at
  detail 3 keeping the shapes beside their `GImposter` filters (RE-300),
  which is the silhouette Revit draws at Fine, then at detail 1 for those
  still empty, each such body tagged `SavedMeshDetail` = `coarse`. On
  Snowdon Towers Architectural 2026 all 127 (17 trees, 100 shrubs, 10
  people) are drawn from their saved mesh, 120,390 triangles, where the
  default draws 127 boxes; on that route only, `FacetedTopology8` is read
  under normal binding 2 where every stored normal follows the winding
  (RE-342), which the shrubs and the people need. `rvt::ifc::element_meshes`
  visits each mesh the glTF writer draws (entity, matrix, triangles, base
  colour), so a renderer reads them without building a `.glb`.
