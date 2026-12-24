- **Walls of Revit 2015 to 2022 files have their areas and volumes (RE-596) (#1158).** They come from the shape Revit saved
  for each wall, as on newer files. On a Revit 2018 project 225 of 247 walls have a `NetVolume`, and it's Revit's on all of
  them. Revit 2019's own exporter writes the net area and volume under the names for gross ones. rvt-rs names them as
  Revit does today.
