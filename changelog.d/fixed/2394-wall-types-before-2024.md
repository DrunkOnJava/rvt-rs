- **A wall in a Revit 2015 to 2023 file has the type its own record names**
  (#2394) (RE-523). rvt-rs picked it by name among the elements the wall refers
  to. That gave curtain walls no type, some walls a material's name, and on one
  Revit 2019 project 48 walls a name of unrelated characters: a list of element
  ids read as text. On three held-out projects of Revit 2018, 2020 and 2021 all 834
  walls now have the type name Revit's own export gives them, where 667 had, and
  with it their layers. Reported by WallanceLee.
