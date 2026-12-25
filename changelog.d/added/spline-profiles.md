- **Bodies drawn along a B-spline take Revit's saved shape (RE-311) (#2082) (#2547).** Signs, panels and other families
  with such a face were their bounding box. They're drawn where their mesh closes, and keep the box where it doesn't. On a
  family made and exported by Revit 2024 to 2027, every corner of Revit's body is within 0.001 mm of ours, and on six waste
  bins of a BIM4LCA office within 0.3 mm. @red1oon tried the reader on a building's signage: 51 more elements matched
  Revit's.
