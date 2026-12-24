- **Walls have their `Axis` (RE-606) (#2367).** It's the line a wall is drawn along, which Revit's exports write beside
  its body, and which programs that lay walls out again read. It ends where Revit's does also where a wall has several
  layers and some of them go on past the line: the shape that Revit saved for each wall says how far it goes. AXCHANGE
  By @MadsHolten.
