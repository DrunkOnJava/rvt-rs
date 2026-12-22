- **A wall in a Revit 2015 to 2023 file has the type its own record names**
  (#2394) (RE-523). rvt-rs picked it by name among the elements the wall refers
  to. That gave curtain walls no type, some walls a material's name, and on one
  Revit 2019 project 48 walls a name of unrelated characters: a list of element
  ids read as text. In 33 old saves of Autodesk's samples 3,031 of 3,032 walls now
  have the type name their project's 2024 save gives, where 2,524 had, and the
  last was edited between the saves. Reported by WallanceLee.
