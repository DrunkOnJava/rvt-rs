- **A wall stops at the column that stands in it** (#1194) (RE-522). Where a
  wall's own record says that a joined column cuts it, Revit's export takes the
  column out of the wall, and rvt-rs drew the wall straight through. On the BIM4LCA
  office's four files 318 walls change: 193 take Revit's shape, 120 come nearer,
  and the other five are cut where Revit cuts them. The wall's record says what was
  cut in `BodyCutSource` and `CutByElementIds`. Revit 2024 only, the release it is
  measured on.
