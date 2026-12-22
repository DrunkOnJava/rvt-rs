- **Which way a door opens (RE-542).** A door's `IfcDoorType` has the `OperationType`
  Revit's own export gives it, such as `SINGLE_SWING_LEFT`, `DOUBLE_SWING_RIGHT` or
  `DOUBLE_DOOR_SLIDING`, from the swing its type draws in plan or the text on the type. It
  was `NOTDEFINED` on every door. On a file saved before Revit 2024 a type whose doors
  open differently still is.
