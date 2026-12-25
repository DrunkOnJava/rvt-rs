- **Rooms on Revit 2015 to 2023 saves have their `Qto_SpaceBaseQuantities.NetVolume` (#1158, RE-615, thanks to
  @WallanceLee).** Of these saves only those of 2023 had it, and only for rooms under a ceiling that steps or
  slopes. It's the volume of Revit's own room body, to 0.003 %, on `rac_advanced` of 2015 to 2020, `rac_basic`
  of 2016 to 2023 and a Revit 2018 project. A room of 2015 to 2022 under such a ceiling keeps the body of its
  outline, and has the volume of the mesh that Revit saved.
