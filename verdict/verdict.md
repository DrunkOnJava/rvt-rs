### Verdict

- Exports (`ifc.sha256`): **75 of 131 identical**; **56 differ**: core-interior, a left-out model, a left-out model, a left-out model, a left-out model, a left-out model, a left-out model, nordic-housing-concrete-as-built, nordic-housing-concrete-permit, nordic-housing-terrain-concrete, nordic-housing-terrain-timber, nordic-housing-timber-as-built, nordic-housing-timber-permit, nordic-office-terrain-concrete, nordic-office-terrain-timber, own-grounds-2024, own-grounds-2026, a left-out model, a left-out model, a left-out model, a left-out model, a left-out model, a left-out model, sample-2015-rac_advanced_sample_project, sample-2015-rac_basic_sample_project, sample-2015-rme_advanced_sample_project, sample-2015-rme_basic_sample_project, sample-2016-rac_advanced_sample_project, sample-2016-rac_basic_sample_project, sample-2017-rac_advanced_sample_project, sample-2017-rac_basic_sample_project, sample-2018-rac_advanced_sample_project, sample-2018-rac_basic_sample_project, sample-2019-rac_advanced_sample_project, sample-2019-rac_basic_sample_project, sample-2019-rme_advanced_sample_project, sample-2019-rme_basic_sample_project, sample-2020-racadvancedsampleproject, sample-2020-racbasicsampleproject, sample-2021-racadvancedsampleproject, and 16 more
- Diagnostics (`diagnostics.json`): **0 of 106 identical**; **106 differ**: core-interior, einhoven, nordic-housing-concrete-as-built, nordic-housing-concrete-permit, nordic-housing-terrain-concrete, nordic-housing-terrain-timber, nordic-housing-timber-as-built, nordic-housing-timber-permit, nordic-office-as-built, nordic-office-permit, nordic-office-terrain-concrete, nordic-office-terrain-timber, nordic-office-timber-as-built, nordic-office-timber-permit, own-door-window-2020, own-grounds-2024, own-grounds-2026, own-stairs-2024, r2025-00_Blank, r2025-01_Walls, r2025-02_1Slope, r2025-02_1Slope_Rafter2PlumbCut, r2025-02_1Slope_Rafter2SquareCut, r2025-02_1Slope_Rafter2SquareCut_Overhang, r2025-03_2Slope_Rafter2SquareCut, r2025-04_Gable, r2025-04_Gable_Swapped_Slopes, r2025-05_1Slope_ArrowDefined, r2025-06_1Slope_ArrowDefined_SetToSlope, r2025-07_1Slope_ArrowDefined_2Cut50mmFascia, r2025-08_LShapedHipRoof, r2025-09_LShapedHipRoof_1Edge300Offset, r2025-10_LShapedHipRoof_1Edge300Offset_Hole, r2025-11_RoofByExtrusion, r2025-12_Rooms_Door_Windows, r2025-13_Rooms_Stairs, r2025-14_Rooms_Stairs_endwithriserOFF, r2025-15_Rooms_Stairs_NoRisers, r2025-16_Rooms_Stairs_Monolithic, r2025-17_Rooms_Stairs_Spiral, and 66 more
- Scorer differences: **1107 lines in 123 files** beyond what only the head side writes; the first:

```diff
measure-head/core-interior/glb_see_through_vs_ifc.txt: +glb see-through: other IFCGEOGRAPHICELEMENT: 2 nodes, 2 primitives; Category IFCGEOGRAPHICELEMENT 2
measure-head/core-interior/ground_vs_ifc.txt: -  the site: 1 of 3 facts equal (Name 'Default Site', Revit's 'Surface:21971'; LongName 'Default Site', Revit's None); only Revit's has a body
measure-head/core-interior/ground_vs_ifc.txt: +  the site: 3 of 3 facts equal (all as in Revit's); Revit's corners are within 0.000 mm of our surface, ours within 0.000 mm of Revit's; area 43048.911 ft2, Revit's 43048.911
measure-head/core-interior/schema.txt: -sets 2668 on 1055 objects and types
measure-head/core-interior/schema.txt: +sets 2669 on 1056 objects and types
measure-head/core-interior/witness-magnetar-2024-core-interior-slim.json: -      "IFCCARTESIANPOINTLIST3D": 367,
measure-head/core-interior/witness-magnetar-2024-core-interior-slim.json: +      "IFCCARTESIANPOINTLIST3D": 369,
measure-head/core-interior/witness-magnetar-2024-core-interior-slim.json: -      "IFCPRODUCTDEFINITIONSHAPE": 1174,
measure-head/core-interior/witness-magnetar-2024-core-interior-slim.json: +      "IFCPRODUCTDEFINITIONSHAPE": 1175,
measure-head/core-interior/witness-magnetar-2024-core-interior-slim.json: -      "IFCPROPERTYSET": 6598,
measure-head/core-interior/witness-magnetar-2024-core-interior-slim.json: -      "IFCPROPERTYSINGLEVALUE": 28741,
measure-head/core-interior/witness-magnetar-2024-core-interior-slim.json: +      "IFCPROPERTYSET": 6599,
measure-head/core-interior/witness-magnetar-2024-core-interior-slim.json: +      "IFCPROPERTYSINGLEVALUE": 28742,
measure-head/core-interior/witness-magnetar-2024-core-interior-slim.json: -      "IFCRELDEFINESBYPROPERTIES": 7127,
measure-head/core-interior/witness-magnetar-2024-core-interior-slim.json: +      "IFCRELDEFINESBYPROPERTIES": 7128,
measure-head/core-interior/witness-magnetar-2024-core-interior-slim.json: -      "IFCSHAPEREPRESENTATION": 1540,
measure-head/core-interior/witness-magnetar-2024-core-interior-slim.json: +      "IFCSHAPEREPRESENTATION": 1541,
measure-head/core-interior/witness-magnetar-2024-core-interior-slim.json: -      "IFCTRIANGULATEDFACESET": 15,
measure-head/core-interior/witness-magnetar-2024-core-interior-slim.json: +      "IFCTRIANGULATEDFACESET": 17,
measure-head/core-interior/witness-magnetar-2024-core-interior-slim.json: -  "observation_hash_sha256": "d0597928f146ee565006bddae67c575186719a945747e9c14376f5409db3a317",
measure-head/core-interior/witness-magnetar-2024-core-interior-slim.json: +  "observation_hash_sha256": "2b715bb0e054e6260f5c461f1b7da29e44a9f8411ce06d73f6b4380dfb1f2176",
measure-head/core-interior/witness-magnetar-2024-core-interior-slim.json: -    "15 building storey name(s) came from partition Level records; all 970 element(s) reached their storey through the Level ElementId their own element record names (#219, RE-27; the base constraint where it names two, RE-59
measure-head/core-interior/witness-magnetar-2024-core-interior-slim.json: +    "15 building storey name(s) came from partition Level records; all 972 element(s) reached their storey through the Level ElementId their own element record names (#219, RE-27; the base constraint where it names two, RE-59
measure-head/core-interior/witness-magnetar-2024-core-interior.json: -      "IFCCARTESIANPOINTLIST3D": 367,
measure-head/core-interior/witness-magnetar-2024-core-interior.json: +      "IFCCARTESIANPOINTLIST3D": 369,
```
- Validation (IfcOpenShell and the EXPRESS rules) at head: both read on 131 of 131 exports
- Validation (IfcOpenShell and the EXPRESS rules) at base: both read on 131 of 131 exports

