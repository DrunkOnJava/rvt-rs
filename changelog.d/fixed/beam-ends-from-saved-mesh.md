- **A beam ends where Revit cuts it, not at the end of its location line
  (#1839, RE-517).** Revit cuts a beam back where it meets a column or another
  beam, and rvt-rs drew it on to the column's centre. On Revit 2023 to 2027 its
  ends now come from the mesh Revit saved for it, where that mesh is complete.
  The beam keeps its line and its section, and its record says `BodyEndsSource`.
  Against Revit's own exports, the beams and members with Revit's exact extents
  go from 555 to 941 of 942 on Snowdon Towers Structural and from 216 to 340 of
  372 on `rst_basic` (both local only), and none of any model scored is further
  from Revit than before. A beam whose saved mesh has another section is drawn
  from the mesh. Reported by HWT-25 (#1829), whose runs on a model that can't
  leave their machine showed where the cut is kept. Not fixed: a rolled steel
  section is still written without its rounded corners, so its volume is a few
  percent low.
