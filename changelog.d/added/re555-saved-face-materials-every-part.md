- **Each part of a saved body in its face's material on Revit 2019 and 2020.** A glTF export of a Revit 2019
  or 2020 file now draws every part of a saved body in the material its face's render style names, on every
  kind of element, where before only a door, window or lamp with both see-through and opaque parts did
  (#2426, Option 2, RE-555). An element whose style names no material keeps one material. Against Revit's
  own per-primitive material areas, the elements whose every material area matches go from 1,811 to 5,898
  (2019) and 443 to 513 (2020), and the GLB grows by 0.40% and 0.09%. Revit 2024 keeps the rule of #2112;
  the IFC export is unchanged.
