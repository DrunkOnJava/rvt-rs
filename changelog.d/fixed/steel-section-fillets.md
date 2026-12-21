- **Rolled steel beams and columns have their rounded corners (RE-519).** The I
  section of a type is written with the radius of the fillets between web and
  flanges, `FilletRadius`, which the type's record holds, and the glTF draws
  them. With square corners a section was 1 to 13% short: on Snowdon Towers
  Structural (local only) the volume of a W8x10 was 0.874 of Revit's, and is now
  0.999. `ProfileDef::IShape` has a new field, `fillet_radius_feet`, so code
  that builds the variant has to name it, or use `Extrusion::i_shape`, which is
  unchanged.
