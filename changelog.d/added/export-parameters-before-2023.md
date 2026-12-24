- **`IfcExportAs` and `IfcExportType` count on Revit 2015 to 2022 (RE-591) (#1695).** Before Revit 2023 these are shared
  parameters of the user's own, and rvt-rs didn't read them. Now an element takes the class and the predefined type
  they set, on it or on its type. Furniture, railings and roofs without one get `NOTDEFINED`, as in Revit's export.
