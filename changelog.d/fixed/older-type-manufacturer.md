- **A family type's Manufacturer is written on saves from Revit 2016 to 2023,
  as Revit's exports have it (RE-646) (#1158).** Before Revit 2024 the value sits in
  the type's built-in parameter slot, which was not named or read; the 2024-and-later
  type table already was. On Autodesk's `rac_basic` sample every save from 2016 to 2023
  now writes 23 `Pset_ManufacturerTypeInformation` sets, where it wrote none, with the
  manufacturer of the 2024 export for each type: Caroma, Cooper Industries, Inc.,
  Kohler, Litecontrol, Miele Australia Pty.Ltd. and Miele Australia Pty. Ltd.,
  SolarWorld, TOTO and Tankworks. The 2024 to 2027 exports do not change. A type's
  door Fire Rating from before Revit 2024 is not covered: no local save has the
  parameter slot to check.
