- **Doors and windows on older Revit saves get base quantities where their drawing symbol and type agree (RE-612) (#1158).**
  The older path had no `Qto_DoorBaseQuantities` or `Qto_WindowBaseQuantities`. It now reads the 32-bit
  type parameters on Revit 2016 to 2023 and gives the Width and Height only where the drawn symbol's
  extents equal the type's. Revit 2020's own export measured 800 x 2100 mm doors and 1010 x 1010 mm
  windows in the local fixture; its equal-size instances also get Area as their product.
