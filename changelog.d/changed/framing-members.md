- **A framing element written as `IfcMember` takes a beam's line
  quantities, in the member's sets.** A Structural Framing element rvt-rs
  writes as `IfcMember` (a horizontal bracing, #1841) now gets the
  `Length`, `Span`, `Slope` and `Roll` a beam gets from its location line,
  and the base quantities a beam gets from its saved mesh, in
  `Qto_MemberBaseQuantities` and `Pset_MemberCommon`, and its type takes a
  beam type's `LoadBearing` in `Pset_MemberCommon`. Revit 2024's export of
  `rst_advanced` 2019 gives its 22 framing members and their types those
  sets, with the names it writes on its beams. No model Measure reads holds a framing
  element rvt-rs writes as a member, so no export it measures changes
  (#2283).
