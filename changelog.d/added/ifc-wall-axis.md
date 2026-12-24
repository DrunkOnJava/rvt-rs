- **Walls have their `Axis` (RE-606) (#2367).** It's the line a wall is drawn along, which Revit's exports write beside
  its body, and which programs that lay walls out again read. It ends where Revit's does also where a wall has several
  layers and some of them go on past the line: the shape that Revit saved for each wall says how far it goes. On
  six projects that this wasn't made on, 139 of 156 walls have the same as in Revit's IFC4 export, five are within
  0.001 ft of it, one lies at another height and 11 have none, all 17 of them on one project. On the eleven files it was
  made on, 3,921 of 3,957 have the same, one has another and 35 have none. By @MadsHolten.
