- **Reinforcing bars (RE-543, #1444).** Each bar is an `IfcReinforcingBar` along its own
  centre line, bends and all, with its type, shape name, length, material and Revit's
  GlobalId, and an `IfcGroup` holds the bars of a set or area reinforcement. From Revit
  2025 on a set is one element, as in Revit's exports. All 3,680 bars of `rst_basic` are
  Revit's. Files from before Revit 2023 don't save a bar's line: their bars are left out
  and counted.
