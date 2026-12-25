- **Elements whose kind the project leaves open have the one Revit writes (RE-640).** On files of Revit 2024 to 2026 light
  fixtures, ducts, pipes and their fittings, air terminals, sprinklers, appliances, lifts and system furniture are
  `NOTDEFINED`, where they had no `PredefinedType`. On files of Revit 2022 to 2026 a basic wall's `IfcWallType`
  is `STANDARD`, with Revit's GlobalId; the exporters before and after write `NOTDEFINED`, as rvt-rs does. System
  furniture and slab edges have their types.
