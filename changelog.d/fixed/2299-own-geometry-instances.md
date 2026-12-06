- **Family instances that use their own geometry take their own type
  GlobalId wherever the file holds them so (#2299, RE-167 §5).** Revit writes
  an instance drawn from its own geometry as its own type, and rvt-rs read that
  from a slot near the end of the instance's `GElement` data object; on longer
  objects the slot sits inside other data, so on the BIM4LCA files 1,543 such
  columns, beams and furniture elements took their symbol's shared type. An
  instance whose object lists both a `GInstance` and a `Geometry` sub-object is
  now taken as using its own geometry: all 1,543 do, and no family instance
  whose type Revit shares does, on every model with a Revit export. Every
  element's verdict is the same on Autodesk's samples' 2024 to 2027 saves; only
  the 2024 files have Revit's export behind it.
