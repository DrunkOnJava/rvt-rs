- **`IsExternal` and `LoadBearing` on files from Revit 2015 to 2023, as on 2024 (RE-582) (#1158) (#35).** A door, window,
  floor, roof, stair, railing, room or covering says whether it's external there, and a wall or floor whether it's load
  bearing. rvt-rs works them out as Revit's exporter does, from the type's Function, the host and the Structural box. On
  seven saves of five projects they're the values of Revit's own exports. On every release a building pad is not
  external now, where it had no value, and a foundation slab is load bearing by its box.
