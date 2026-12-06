- **`rvt::research::views` reads ids on Revit 2015 to 2023 files, every
  viewer, and large schedules (#2289).** An `ElementId` before Revit 2024 is
  stored as `m_id.m_id`, and the reader read only 2024's `m_id.m_id64`: on
  those files no viewport named its view or sheet and no view its template
  or viewer. A view whose `Viewer` has a higher id than its own was given no
  crop or camera (17 of the BIM4LCA office's 21 placed views). A schedule
  whose record holds more than 100,000 values was left out of the catalog
  (14 on Snowdon Towers Architectural and the BIM4LCA office files); the
  reader's budget is now the saved-mesh reader's 1,000,000.
- **`rvt::research::views` gives what a sheet printer reads (#2289).** Each
  view's `Viewer` frame (`ViewFrame`: `m_boundedSpace`'s `m_orig` and
  `m_basis`) for plans, sections and elevations as well as 3D views; each
  side of the crop box's own active flag (`CropBox::active`); a sheet's
  revisions (`m_explicitlyPresentRevisionIds`) and its project and shared
  parameters with a text or integer value; and a viewport type's view title
  family (`ViewportAttributes.m_familyTagId`). Behind `unstable-research`.
