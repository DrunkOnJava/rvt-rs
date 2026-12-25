- **Curtain walls keep their `Constraints.Top Constraint` on files from before Revit 2024 (#1158).** They had none, as
  only walls still called walls were looked up. The nine curtain walls of Autodesk's `rac_basic` have the same value now
  on its older saves as on its 2024 one.
