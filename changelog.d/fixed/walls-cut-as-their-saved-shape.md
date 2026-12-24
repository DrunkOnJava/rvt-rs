- **A wall takes every cut from the shape Revit saved for it (RE-584 to RE-588) (#1194) (#408).** rvt-rs makes a wall of
  several layers itself, since each of them ends at its own place at a corner. It didn't know of every roof, beam and
  wall that cuts into one, so some stood up to 27 ft too high. Now the cuts come from the saved shape, layer by layer,
  and the corners stay. A wall of one layer with a door or window is drawn from it, as one without was, and a curved
  wall ends where it meets another. On Snowdon Towers 900 of 1,078 walls have Revit's body, where 779 had, and on the
  two buildings of the BIM4LCA models 1,079 of 1,183 in every version, where 1,023 had. No wall that had it loses it.
  On held-out projects one house gains three walls, and nothing else moves: most of them are from before Revit 2023,
  where a wall doesn't take its shape from the saved one yet.
