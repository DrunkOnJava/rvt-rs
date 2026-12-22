- **Lights, terminals, fittings and furniture are in the room or MEP space of Revit's own
  export (RE-551) (#2411) (#2430).** Many elements store their room in their own record,
  and rvt-rs reads it. For the others it's the room around the centre of their box, on any
  storey. Before, only some classes were looked for, in rooms on their own Level. On eight
  projects 5,405 elements are where Revit's export has them, 1,829 before, and none is in
  another room, 326 before, or in one where Revit has none, 20 before. Revit 2015 to 2023 files have it too. Found with
  @WallanceLee's counts on a Revit 2019 project.
