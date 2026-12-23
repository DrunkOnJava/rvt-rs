- **A material's appearance with its textures (RE-570) (#2469).** `rvt::research::native_appearance_assets` reads every
  property of a material's appearance asset by its name, and the textures connected to them: each one's image names, size,
  offset, turn and whether it repeats, on Revit 2015 to 2027. The images themselves aren't in a Revit file, and no export
  changes. WallanceLee asked for it and said where in the file it is.
