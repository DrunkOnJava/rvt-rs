- **Braces of stored structural usage 12 are written as `IfcMember`
  `BRACE`.** Revit's IFC4 exports of `rst_advanced`'s 2019 save, by Revit
  2024 and by Revit 2026, write its 22 framing instances whose stored usage
  is 12 as `IfcMember` with `BRACE` on the occurrence and its
  `IfcMemberType`, where rvt-rs wrote `IfcBeam`; by Tag they are exactly
  their 22 members. On a 2027 or later save only the type takes `BRACE`, as
  for every member. Only `rst_advanced` 2015 and 2019 and `rst_basic` 2015
  hold usage 12 among the models Measure reads (#2283).
