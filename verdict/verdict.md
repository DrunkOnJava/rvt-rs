### Verdict

- Exports (`ifc.sha256`): **31 of 127 identical**; **96 differ**: a left-out model, core-interior, a left-out model, a left-out model, a left-out model, a left-out model, a left-out model, a left-out model, a left-out model, a left-out model, a left-out model, a left-out model, a left-out model, a left-out model, a left-out model, a left-out model, a left-out model, a left-out model, a left-out model, nordic-housing-concrete-as-built, nordic-housing-concrete-permit, nordic-housing-terrain-concrete, nordic-housing-terrain-timber, nordic-housing-timber-as-built, nordic-housing-timber-permit, nordic-office-as-built, nordic-office-permit, nordic-office-timber-as-built, nordic-office-timber-permit, r2025-02_1Slope_Rafter2PlumbCut, r2025-02_1Slope_Rafter2SquareCut, r2025-18_WallJoins, a left-out model, a left-out model, a left-out model, a left-out model, a left-out model, a left-out model, re1-architecture, sample-2015-rac_advanced_sample_project, and 56 more
- Diagnostics (`diagnostics.json`): **70 of 102 identical**; **32 differ**: nordic-housing-concrete-as-built, nordic-housing-concrete-permit, nordic-housing-terrain-concrete, nordic-housing-terrain-timber, nordic-housing-timber-as-built, nordic-housing-timber-permit, nordic-office-timber-as-built, sample-2015-rac_advanced_sample_project, sample-2015-rme_advanced_sample_project, sample-2015-rme_basic_sample_project, sample-2015-rst_basic_sample_project, sample-2016-rac_advanced_sample_project, sample-2017-rac_advanced_sample_project, sample-2018-rac_advanced_sample_project, sample-2019-rac_advanced_sample_project, sample-2019-rme_advanced_sample_project, sample-2019-rme_basic_sample_project, sample-2020-racadvancedsampleproject, sample-2021-racadvancedsampleproject, sample-2022-racadvancedsampleproject, sample-2023-racadvancedsampleproject, sample-2023-rmebasicsampleproject, sample-2024-rmeadvancedsampleproject, sample-2024-rmebasicsampleproject, sample-2024-snowdon_towers_sample_architectural, sample-2024-snowdon_towers_sample_structural, sample-2025-rmeadvancedsampleproject, sample-2025-rmebasicsampleproject, sample-2026-rmeadvancedsampleproject, sample-2026-rmebasicsampleproject, sample-2027-rmeadvancedsampleproject, sample-2027-rmebasicsampleproject
- Scorer differences: **1286 lines in 124 files** beyond what only the head side writes; the first:

```diff
measure-head/core-interior/qtos_vs_ifc.txt: -Revit's export writes no base quantities (its setup's Export base quantities off, RE-242): rvt-rs writes 4393, which rvt-ifc --no-base-quantities leaves out
measure-head/core-interior/qtos_vs_ifc.txt: +Revit's export writes no base quantities (its setup's Export base quantities off, RE-242): rvt-rs writes 4396, which rvt-ifc --no-base-quantities leaves out
measure-head/core-interior/qtos_vs_ifc.txt: -  Qto_WallBaseQuantities.GrossFootprintArea: 343
measure-head/core-interior/qtos_vs_ifc.txt: +  Qto_WallBaseQuantities.GrossFootprintArea: 345
measure-head/core-interior/qtos_vs_ifc.txt: -  Qto_WallBaseQuantities.Length: 344
measure-head/core-interior/qtos_vs_ifc.txt: +  Qto_WallBaseQuantities.Length: 345
measure-head/core-interior/qtos_vs_ifc.txt: -walls rvt-rs gives a Length and Revit's export does not, against the length of Revit's Axis (within 1e-4 ft): equal 344; differ 0; no Axis 0
measure-head/core-interior/qtos_vs_ifc.txt: +walls rvt-rs gives a Length and Revit's export does not, against the length of Revit's Axis (within 1e-4 ft): equal 345; differ 0; no Axis 0
measure-head/core-interior/witness-magnetar-2024-core-interior-slim.json: -      "IFCQUANTITYAREA": 1457,
measure-head/core-interior/witness-magnetar-2024-core-interior-slim.json: -      "IFCQUANTITYLENGTH": 1752,
measure-head/core-interior/witness-magnetar-2024-core-interior-slim.json: +      "IFCQUANTITYAREA": 1459,
```
- Validation (IfcOpenShell and the EXPRESS rules) at head: both read on 127 of 127 exports
- Validation (IfcOpenShell and the EXPRESS rules) at base: both read on 127 of 127 exports

