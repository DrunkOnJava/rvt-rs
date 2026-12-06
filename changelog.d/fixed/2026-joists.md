- **Joists on a Revit 2026 save are `IfcBeam` `JOIST`.** A framing element
  whose stored structural usage is 4 was written `BEAM` on every release. A file
  saved by Revit 2026 can be exported only by Revit 2026 or later, and Revit
  2026's export of `rst_basic`'s 2026 save (made on Autodesk's cloud engine,
  not checked against desktop Revit) writes all 198 of its usage-4 framing as
  `JOIST`, on the occurrence and its type; rvt-rs now does the same
  on Revit 2026 saves, and 23 bar joists of `rac_advanced`'s 2026 save, which
  no Revit export here holds, move with them. Other releases keep `BEAM`, and
  Revit 2027 saves are not taken until a Revit 2027 export's framing is
  measured (#2283, RE-507).
