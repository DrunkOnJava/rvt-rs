- **Doors and windows on Revit 2015 to 2023 saves have their placement
  axes (RE-616) (#1158).** The `IfcLocalPlacement` X axis was the model's
  +X on all 33 doors and windows of Autodesk's `rac_basic`; it now equals
  Revit 2019's, 2020's and 2023's own IFC exports on the 31 set in a wall. On
  Revit 2023 the four doors on flipped curtain walls take the 2024
  orientation; 2015 to 2022 keep the 2019/2020 orientation. On newer saves
  a curtain-wall door reverses only when exactly one of its two-flip
  difference and the wall flip is set. The two roof-hosted windows keep no
  axis, as on the 2024 save.
