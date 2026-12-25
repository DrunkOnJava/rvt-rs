- **A plain wall embedded in a wall cuts its opening as Revit's export writes it
  (RE-613) (#1158).** On Revit 2020's `rac_basic_sample_project` a wall of Revit's
  `Wall - Timber Clad` type stands in another wall and cuts it as a curtain wall
  does. rvt-rs asked that the embedded wall have a plain rectangular outline,
  which it hasn't: four cutouts of its own are in it. The opening was left out, and
  is now written 0.507 m thick, 3.9 m high and 15.202 m along the host. rvt-rs's
  export of the sample has 34 openings where it had 33; the six profile openings
  Revit also has are still outside this change. An embedded wall whose sketched
  outline isn't a rectangle, or that turns a corner with a third wall, is counted
  instead (`embedded_wall_outline_not_a_rectangle`, `embedded_wall_joined_to_another_wall`),
  as Revit's opening differs there.
