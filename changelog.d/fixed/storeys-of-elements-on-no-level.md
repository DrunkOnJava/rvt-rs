- **An element that's on no Level is on the storey of Revit's own export (RE-553) (#2395).**
  Ramps, wall foundations, slab edges, skylights, balconies and other families on a face or a
  work plane are on none, and Revit places them by the height of their bottom. rvt-rs does
  too now. Before, a ramp was on its Base Level's storey, which can be far below it, and many
  of the others were on no storey. All 281 on 19 projects are where Revit's exports have them.
