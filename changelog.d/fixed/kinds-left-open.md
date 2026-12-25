- **Elements whose kind the project leaves open have the one Revit writes (RE-640).** On files of Revit 2024 to 2026 light
  fixtures, ducts, pipes and their fittings, air terminals, sprinklers, appliances, lifts and system furniture are
  `NOTDEFINED`, where they had no `PredefinedType`. A basic wall's `IfcWallType` is `STANDARD`, with Revit's GlobalId,
  on files of every release but Revit 2027, whose exporter writes `NOTDEFINED`. System furniture and slab edges have
  their types.
