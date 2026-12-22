- **A railing whose saved mesh is not drawn is written with no body, no
  longer as its record box (#1635, RE-509).** The box around a railing's path
  and height held 0.04% to 3.5% of Revit's body on the 8 railings measured, and
  since #1626 it made the stair that holds it 66 to 277 times Revit's volume;
  those stairs are now 79% to 89% of it where their other parts are drawn. The
  railing keeps its placement, storey, stair and properties; its `BodySource`
  is `none_railing_record_box_withheld` and its `SavedMeshRefusal` says why
  the mesh was not drawn. Railings of Revit 2022 and earlier, whose saved
  graphics are not read, have no body either, and with `--no-saved-meshes` no
  railing has one. Nothing else in the export changes.
