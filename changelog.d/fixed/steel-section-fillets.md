- **Rolled steel beams and columns have their rounded corners (RE-519).** The I
  section of a type is written with the radius of the fillets between web and
  flanges, `FilletRadius`, which the type's record holds, and the glTF draws
  them. With square corners a section was up to 13% short. Against Revit's own
  exports the volume of 462 of 463 such members on Autodesk's `rst_basic` and
  Snowdon Towers Structural samples (local only) is now Revit's to four decimals,
  and 2 were within half a percent before. `ProfileDef::IShape` has a new field,
  `fillet_radius_feet`, so code that builds the variant has to name it, or use
  `Extrusion::i_shape`, which is unchanged.
