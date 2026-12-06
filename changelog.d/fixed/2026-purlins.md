- **Purlins on a Revit 2026 save are `IfcMember` `PURLIN`.** A framing
  element whose stored structural usage is 5 was written as an `IfcBeam`
  `BEAM` on every release. Revit 2026's export of `rst_basic`'s 2026 save
  (made on Autodesk's cloud engine, not checked against desktop Revit) writes
  all 102 as `IfcMember` `PURLIN`, on the occurrence and its type, and rvt-rs
  now does the same on Revit 2026 saves. Their bodies are unchanged; their
  beam sets become member sets, and the beam-only
  `Pset_ReinforcementBarPitchOfBeam` is left off, as Revit leaves it off a
  member. Other releases keep `BEAM` (#2283, RE-507).
