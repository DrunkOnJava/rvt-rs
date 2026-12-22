- **A beam's Level on Revit 2015 to 2023 (#2395, #1980) (RE-544).** It's now the beam's
  `Reference Level`, read where 2024 to 2027 hold it: the second list of ids in the beam's
  own record, or, on 2015, the sketch plane it lies on. rvt-rs read the first list, which
  names the Levels of what the beam is joined to, or none. So a beam could be on another
  storey than Revit's, or on none. `Reference Level` is written for these beams too. A beam
  on a sketch plane that lies on no Level is on the Level at height 0 where that is the
  file's first, and has none otherwise: @WallanceLee's comparison with Revit 2019 showed
  that the list can't be relied on there, and which Level Revit has.
