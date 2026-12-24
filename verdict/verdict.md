### Verdict

- Exports (`ifc.sha256`): **6 of 127 identical**; **121 differ**: a left-out model, core-interior, einhoven, a left-out model, a left-out model, a left-out model, a left-out model, a left-out model, a left-out model, a left-out model, a left-out model, a left-out model, a left-out model, a left-out model, a left-out model, a left-out model, a left-out model, a left-out model, a left-out model, a left-out model, a left-out model, nordic-housing-concrete-as-built, nordic-housing-concrete-permit, nordic-housing-terrain-concrete, nordic-housing-terrain-timber, nordic-housing-timber-as-built, nordic-housing-timber-permit, nordic-office-as-built, nordic-office-permit, nordic-office-terrain-concrete, nordic-office-terrain-timber, nordic-office-timber-as-built, nordic-office-timber-permit, r2025-01_Walls, r2025-02_1Slope, r2025-02_1Slope_Rafter2PlumbCut, r2025-02_1Slope_Rafter2SquareCut, r2025-02_1Slope_Rafter2SquareCut_Overhang, r2025-03_2Slope_Rafter2SquareCut, r2025-04_Gable, and 81 more
- Diagnostics (`diagnostics.json`): **6 of 102 identical**; **96 differ**: core-interior, einhoven, nordic-housing-concrete-as-built, nordic-housing-concrete-permit, nordic-housing-terrain-concrete, nordic-housing-terrain-timber, nordic-housing-timber-as-built, nordic-housing-timber-permit, nordic-office-as-built, nordic-office-permit, nordic-office-terrain-concrete, nordic-office-terrain-timber, nordic-office-timber-as-built, nordic-office-timber-permit, r2025-01_Walls, r2025-02_1Slope, r2025-02_1Slope_Rafter2PlumbCut, r2025-02_1Slope_Rafter2SquareCut, r2025-02_1Slope_Rafter2SquareCut_Overhang, r2025-03_2Slope_Rafter2SquareCut, r2025-04_Gable, r2025-04_Gable_Swapped_Slopes, r2025-05_1Slope_ArrowDefined, r2025-06_1Slope_ArrowDefined_SetToSlope, r2025-07_1Slope_ArrowDefined_2Cut50mmFascia, r2025-08_LShapedHipRoof, r2025-09_LShapedHipRoof_1Edge300Offset, r2025-10_LShapedHipRoof_1Edge300Offset_Hole, r2025-11_RoofByExtrusion, r2025-12_Rooms_Door_Windows, r2025-13_Rooms_Stairs, r2025-14_Rooms_Stairs_endwithriserOFF, r2025-15_Rooms_Stairs_NoRisers, r2025-16_Rooms_Stairs_Monolithic, r2025-17_Rooms_Stairs_Spiral, r2025-18_WallJoins, r2025-20_T_U_Roof, re1-architecture, sample-2015-rac_advanced_sample_project, sample-2015-rac_basic_sample_project, and 56 more
- Scorer differences: **217 lines in 64 files** beyond what only the head side writes; the first:

```diff
measure-head/core-interior/wall_axes_vs_ifc.txt: -wall axes: of 360 walls in both files, Revit gives 360 an Axis and rvt-rs 0; only Revit 360, only rvt-rs 0
measure-head/core-interior/wall_axes_vs_ifc.txt: +wall axes: of 360 walls in both files, Revit gives 360 an Axis and rvt-rs 360; only Revit 0, only rvt-rs 0
measure-head/core-interior/wall_axes_vs_ifc.txt: +wall axes: line, the same: 360
measure-head/core-interior/witness-magnetar-2024-core-interior-slim.json: -      "IFCCARTESIANPOINTLIST3D": 7,
measure-head/core-interior/witness-magnetar-2024-core-interior-slim.json: +      "IFCCARTESIANPOINTLIST3D": 367,
measure-head/core-interior/witness-magnetar-2024-core-interior-slim.json: +      "IFCGEOMETRICREPRESENTATIONSUBCONTEXT": 1,
measure-head/core-interior/witness-magnetar-2024-core-interior-slim.json: -      "IFCINDEXEDPOLYCURVE": 30,
measure-head/core-interior/witness-magnetar-2024-core-interior-slim.json: +      "IFCINDEXEDPOLYCURVE": 390,
measure-head/core-interior/witness-magnetar-2024-core-interior-slim.json: -      "IFCSHAPEREPRESENTATION": 1180,
measure-head/core-interior/witness-magnetar-2024-core-interior-slim.json: +      "IFCSHAPEREPRESENTATION": 1540,
measure-head/core-interior/witness-magnetar-2024-core-interior-slim.json: -  "observation_hash_sha256": "32105489f9c3843480abf57cf433f6155791d743cfb32e024caae3f10bc66efd",
measure-head/core-interior/witness-magnetar-2024-core-interior-slim.json: +  "observation_hash_sha256": "d9710a4476ae41e37dd0bc822736615d22942bcc8662a254c7bbf8e71f86e093",
measure-head/core-interior/witness-magnetar-2024-core-interior.json: -      "IFCCARTESIANPOINTLIST3D": 7,
measure-head/core-interior/witness-magnetar-2024-core-interior.json: +      "IFCCARTESIANPOINTLIST3D": 367,
measure-head/core-interior/witness-magnetar-2024-core-interior.json: +      "IFCGEOMETRICREPRESENTATIONSUBCONTEXT": 1,
measure-head/core-interior/witness-magnetar-2024-core-interior.json: -      "IFCINDEXEDPOLYCURVE": 30,
measure-head/core-interior/witness-magnetar-2024-core-interior.json: +      "IFCINDEXEDPOLYCURVE": 390,
measure-head/core-interior/witness-magnetar-2024-core-interior.json: -      "IFCSHAPEREPRESENTATION": 1180,
measure-head/core-interior/witness-magnetar-2024-core-interior.json: +      "IFCSHAPEREPRESENTATION": 1540,
measure-head/core-interior/witness-magnetar-2024-core-interior.json: -  "observation_hash_sha256": "32105489f9c3843480abf57cf433f6155791d743cfb32e024caae3f10bc66efd",
measure-head/core-interior/witness-magnetar-2024-core-interior.json: +  "observation_hash_sha256": "d9710a4476ae41e37dd0bc822736615d22942bcc8662a254c7bbf8e71f86e093",
```
- Validation (IfcOpenShell and the EXPRESS rules) at head: both read on 127 of 127 exports
- Validation (IfcOpenShell and the EXPRESS rules) at base: both read on 127 of 127 exports

