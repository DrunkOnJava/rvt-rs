- **A Revit 2023 save's wall foundations are named from their native record,
  as from 2024 (#2333).** Recovery reads 2015 to 2023 saves in a branch of its
  own, which ran none of the steps that name types; it now runs the native one,
  whose reader keeps its default releases, so it names 2023's alone. On
  `rst_basic`'s 2023 save the 4 wall foundations take `Wall Foundation:<type>`,
  their type and `Pset_FootingCommon.Reference`, equal by Tag to Revit 24.3's
  export of the project's 2024 save; no other export moves. Saves of 2015 to
  2022 stay unnamed.
