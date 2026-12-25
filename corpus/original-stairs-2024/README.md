# Stairs that repeat, made and exported by Revit 2024

A project with two stairs that Revit repeats on other storeys ("multistory stairs"), and Revit's own IFC4 export of it. No other model that Measure can fetch has one with Revit's export beside it, but for a held-out building of which only counts are read ([#1977](https://github.com/DrunkOnJava/rvt-rs/issues/1977), [RE-642](../../reports/element-framing/RE-642-where-a-stair-repeats.md)).

## What's in it

Seven Levels, made in this order: `Level 1` at 0 ft, then `At 10`, `At 40`, `At 20`, `At 50`, `At 30` and `At 65`. Each stair is one straight flight with two stringers and two railings.

| Stair | Drawn on | Also stands on |
|---|---|---|
| 2755 | `Level 1` | `At 10`, `At 20`, `At 30`, `At 40` |
| 2772 | `At 20` | `At 10` (below it), `At 30`, `At 40` |
| 2788 | `At 50`, whose storey is higher than the others, so Revit made it a stair of its own | nowhere else |

Revit's export writes each as many times as it stands: ten `IfcStair`, each with an `IfcStairFlight`, two `IfcMember` and two `IfcRailing`. It numbers the copies in the order in which the Levels were made, not by height.

## How it was made

- **Author and copyright:** Griffin Long, 2026. **Licence:** Apache-2.0 for every file here ([corpus/LICENSE](../LICENSE)).
- [`builder/RepeatedStairs.cs`](builder/RepeatedStairs.cs) builds the project with Revit's API, from `Application.NewProjectDocument(UnitSystem.Metric)`. There's no template and no loaded family: the stair, stringer and railing types are those Revit puts in every new project.
- It ran in Revit 2024 (24.3.60.12) in Autodesk's cloud (Automation API). The file's one user name, `acesuser`, and the one path in it are the cloud job's.
- `stairs-that-repeat.rvt` is as Revit saved it (`SaveAsOptions.Compact`).
- `stairs-that-repeat.ifc` is the same Revit's export (exporter 24.3.60.12) with `IFCVersion.IFC4RV`, base quantities and the common property sets. Its line endings are LF here, as in all text files of this repository. As exported it had 166,137 bytes, SHA-256 `1134583207e622be194b3ead2849050c243e53869e1b57413281c4d7d78292a1`.

| File | Bytes | SHA-256 |
|---|---:|---|
| `stairs-that-repeat.rvt` | 610,304 | `8bacf9db14bd004f9327a3cb619b5583466bf605c4aa5d4eee5dd44b1cf3f20b` |
| `stairs-that-repeat.ifc` | 164,108 | `b8b1d5045bdd2381a73d984637c14750b9e492417eba403cc10e34838b491e48` |

Measure exports it in every run and holds the copies to Revit's: how many there are, every GlobalId, and the last copy's name, storey and stair (`tools/re/multistory_copies_vs_ifc.py`, model `own-stairs-2024`).
