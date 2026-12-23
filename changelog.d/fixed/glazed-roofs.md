- **A roof of sloped glazing is its panels and mullions, as in Revit's export (RE-571) (#2468).** Revit's Sloped Glazing
  is a roof with a curtain grid. rvt-rs drew it as a solid roof and left its panels and mullions beside it, without
  anything above them. It's now an `IfcRoof` with no body of its own, with its name, its type and its panels and mullions
  as its parts, and those are external. On Autodesk's `rac_advanced` the three such roofs have exactly the 162 parts of
  Revit's export. One without an element record is added from its own record, as on a held-out Revit 2022 project.
- **A corner mullion between two curtain walls is part of the one that owns it (RE-571).** Where neither the grids nor
  the reference lists choose between the walls, `Global/ElemTable` names the owner, and that's Revit's choice too.
