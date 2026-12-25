- **Rooms on Revit 2015 to 2023 saves have their `Qto_SpaceBaseQuantities.NetVolume` (#1158, RE-615, thanks to
  @WallanceLee).** Of these saves only those of 2023 had it, and only for rooms under a ceiling that steps or
  slopes. On the same rooms as their height it's the volume of Revit's own body, to 0.003 %. A room of 2015 to
  2022 under such a ceiling keeps the body of its outline, and has the volume of the mesh that Revit saved.
