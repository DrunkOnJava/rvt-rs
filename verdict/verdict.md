### Verdict

- Exports (`ifc.sha256`): **69 of 101 identical**; **32 differ**: nordic-housing-concrete-as-built, nordic-housing-concrete-permit, nordic-housing-terrain-concrete, nordic-housing-terrain-timber, nordic-housing-timber-as-built, nordic-housing-timber-permit, nordic-office-as-built, nordic-office-permit, nordic-office-timber-as-built, nordic-office-timber-permit, sample-2024-racadvancedsampleproject, sample-2024-racbasicsampleproject, sample-2024-rmeadvancedsampleproject, sample-2024-rmebasicsampleproject, sample-2024-rstbasicsampleproject, sample-2024-snowdon_towers_sample_architectural, sample-2024-snowdon_towers_sample_structural, sample-2025-racadvancedsampleproject, sample-2025-racbasicsampleproject, sample-2025-rmeadvancedsampleproject, sample-2025-rmebasicsampleproject, sample-2025-rstbasicsampleproject, sample-2026-racadvancedsampleproject, sample-2026-racbasicsampleproject, sample-2026-rmeadvancedsampleproject, sample-2026-rmebasicsampleproject, sample-2026-rstbasicsampleproject, sample-2027-racadvancedsampleproject, sample-2027-racbasicsampleproject, sample-2027-rmeadvancedsampleproject, sample-2027-rmebasicsampleproject, sample-2027-rstbasicsampleproject
- Diagnostics (`diagnostics.json`): **70 of 101 identical**; **31 differ**: nordic-housing-concrete-as-built, nordic-housing-concrete-permit, nordic-housing-terrain-concrete, nordic-housing-terrain-timber, nordic-housing-timber-as-built, nordic-housing-timber-permit, nordic-office-as-built, nordic-office-permit, nordic-office-timber-as-built, nordic-office-timber-permit, sample-2024-racadvancedsampleproject, sample-2024-racbasicsampleproject, sample-2024-rmeadvancedsampleproject, sample-2024-rmebasicsampleproject, sample-2024-rstbasicsampleproject, sample-2024-snowdon_towers_sample_structural, sample-2025-racadvancedsampleproject, sample-2025-racbasicsampleproject, sample-2025-rmeadvancedsampleproject, sample-2025-rmebasicsampleproject, sample-2025-rstbasicsampleproject, sample-2026-racadvancedsampleproject, sample-2026-racbasicsampleproject, sample-2026-rmeadvancedsampleproject, sample-2026-rmebasicsampleproject, sample-2026-rstbasicsampleproject, sample-2027-racadvancedsampleproject, sample-2027-racbasicsampleproject, sample-2027-rmeadvancedsampleproject, sample-2027-rmebasicsampleproject, sample-2027-rstbasicsampleproject
- Scorer differences: **198 lines in 55 files** beyond what only the head side writes; the first:

```diff
measure-head/nordic-housing-concrete-as-built/predefined_types_vs_ifc.txt: -IfcBeamType PredefinedType: rvt-rs {'BEAM': 3}, Revit {'BEAM': 22}
measure-head/nordic-housing-concrete-as-built/predefined_types_vs_ifc.txt: +IfcBeamType PredefinedType: rvt-rs {'BEAM': 22}, Revit {'BEAM': 22}
measure-head/nordic-housing-concrete-as-built/predefined_types_vs_ifc.txt: -IfcColumnType PredefinedType: rvt-rs {'COLUMN': 4}, Revit {'COLUMN': 6}
measure-head/nordic-housing-concrete-as-built/predefined_types_vs_ifc.txt: +IfcColumnType PredefinedType: rvt-rs {'COLUMN': 6}, Revit {'COLUMN': 6}
measure-head/nordic-housing-concrete-as-built/schema.txt: -sets 3639 on 1654 objects and types
measure-head/nordic-housing-concrete-as-built/schema.txt: +sets 3658 on 1673 objects and types
measure-head/nordic-housing-concrete-as-built/type_objects_vs_ifc.txt: -  global_id agrees: 1339 of 1383
measure-head/nordic-housing-concrete-as-built/type_objects_vs_ifc.txt: +  global_id agrees: 1365 of 1383
measure-head/nordic-housing-concrete-as-built/type_objects_vs_ifc.txt: -disagreements: {('name', 'IfcBuildingElementProxy'): 3, ('name', 'IfcWall'): 369, ('name', 'IfcDoor'): 74, ('name', 'IfcColumn'): 7, ('name', 'IfcSlab'): 44, ('name', 'IfcStair'): 38, ('name', 'IfcStairFlight'): 11, ('name', 'If
measure-head/nordic-housing-concrete-as-built/type_objects_vs_ifc.txt: +disagreements: {('name', 'IfcBuildingElementProxy'): 3, ('name', 'IfcWall'): 369, ('name', 'IfcDoor'): 74, ('name', 'IfcColumn'): 7, ('name', 'IfcSlab'): 44, ('name', 'IfcStair'): 38, ('name', 'IfcStairFlight'): 11, ('name', 'If
measure-head/nordic-housing-concrete-as-built/type_objects_vs_ifc.txt: -type objects in ours: 441
measure-head/nordic-housing-concrete-as-built/type_objects_vs_ifc.txt: +type objects in ours: 462
measure-head/nordic-housing-concrete-permit/predefined_types_vs_ifc.txt: -IfcBeamType PredefinedType: rvt-rs {'BEAM': 3}, Revit {'BEAM': 22}
measure-head/nordic-housing-concrete-permit/predefined_types_vs_ifc.txt: +IfcBeamType PredefinedType: rvt-rs {'BEAM': 22}, Revit {'BEAM': 22}
measure-head/nordic-housing-concrete-permit/predefined_types_vs_ifc.txt: -IfcColumnType PredefinedType: rvt-rs {'COLUMN': 5}, Revit {'COLUMN': 7}
measure-head/nordic-housing-concrete-permit/predefined_types_vs_ifc.txt: +IfcColumnType PredefinedType: rvt-rs {'COLUMN': 7}, Revit {'COLUMN': 7}
measure-head/nordic-housing-concrete-permit/schema.txt: -sets 3515 on 1608 objects and types
measure-head/nordic-housing-concrete-permit/schema.txt: +sets 3534 on 1627 objects and types
measure-head/nordic-housing-concrete-permit/type_objects_vs_ifc.txt: -  global_id agrees: 1297 of 1339
measure-head/nordic-housing-concrete-permit/type_objects_vs_ifc.txt: +  global_id agrees: 1322 of 1339
measure-head/nordic-housing-concrete-permit/type_objects_vs_ifc.txt: -disagreements: {('name', 'IfcBuildingElementProxy'): 3, ('name', 'IfcWall'): 345, ('name', 'IfcDoor'): 74, ('name', 'IfcColumn'): 7, ('name', 'IfcSlab'): 40, ('name', 'IfcStair'): 38, ('name', 'IfcStairFlight'): 11, ('name', 'IfcM
measure-head/nordic-housing-concrete-permit/type_objects_vs_ifc.txt: +disagreements: {('name', 'IfcBuildingElementProxy'): 3, ('name', 'IfcWall'): 345, ('name', 'IfcDoor'): 74, ('name', 'IfcColumn'): 7, ('name', 'IfcSlab'): 40, ('name', 'IfcStair'): 38, ('name', 'IfcStairFlight'): 11, ('name', 'IfcM
measure-head/nordic-housing-concrete-permit/type_objects_vs_ifc.txt: -type objects in ours: 421
measure-head/nordic-housing-concrete-permit/type_objects_vs_ifc.txt: +type objects in ours: 442
measure-head/nordic-housing-terrain-concrete/predefined_types_vs_ifc.txt: -IfcBeamType PredefinedType: rvt-rs {'BEAM': 1}, Revit {'BEAM': 8}
```
- Validation (IfcOpenShell and the EXPRESS rules) at head: both read on 99 of 101 exports; **2 skipped for size (over 120 MB)**: sample-2024-snowdon_towers_sample_architectural, sample-2024-snowdon_towers_sample_plumbing
- Validation (IfcOpenShell and the EXPRESS rules) at base: both read on 99 of 101 exports; **2 skipped for size (over 120 MB)**: sample-2024-snowdon_towers_sample_architectural, sample-2024-snowdon_towers_sample_plumbing

