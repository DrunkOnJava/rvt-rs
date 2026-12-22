- **On Revit 2015 to 2020 an element that holds an add-in's data is read again
  (RE-527, #2394, #2395).** Its own record was skipped, and with it what rvt-rs takes
  from there: the type of a door or window, a duct or pipe fitting's connections and
  the direction of their flow. On Autodesk's 2015 and 2019 MEP samples that adds 457
  connections, all of them in Revit's own export of the same projects. Reported by
  WallanceLee, whose 123 doors and windows have their types back.
