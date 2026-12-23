- **A material's appearance with its textures (RE-570) (#2469).** `rvt::research::native_appearance_assets` reads every
  property of a material's appearance asset by its name, and the textures connected to them: each one's image names, size,
  offset, turn and whether it repeats, on Revit 2015 to 2027. A file with a partition past the limits it was opened with
  is an error there. The images themselves aren't in a Revit file, and no export changes. WallanceLee asked for it, said
  where in the file it is and held it to their add-in's own table.
