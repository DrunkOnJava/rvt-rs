### Verdict

- Exports (`ifc.sha256`): **4 of 127 identical**; **123 differ**: a left-out model, core-interior, einhoven, a left-out model, a left-out model, a left-out model, a left-out model, a left-out model, a left-out model, a left-out model, a left-out model, a left-out model, a left-out model, a left-out model, a left-out model, a left-out model, a left-out model, a left-out model, a left-out model, a left-out model, a left-out model, nordic-housing-concrete-as-built, nordic-housing-concrete-permit, nordic-housing-terrain-concrete, nordic-housing-terrain-timber, nordic-housing-timber-as-built, nordic-housing-timber-permit, nordic-office-as-built, nordic-office-permit, nordic-office-terrain-concrete, nordic-office-terrain-timber, nordic-office-timber-as-built, nordic-office-timber-permit, r2025-01_Walls, r2025-02_1Slope, r2025-02_1Slope_Rafter2PlumbCut, r2025-02_1Slope_Rafter2SquareCut, r2025-02_1Slope_Rafter2SquareCut_Overhang, r2025-03_2Slope_Rafter2SquareCut, r2025-04_Gable, and 83 more
- Diagnostics (`diagnostics.json`): **102 of 102 identical**
- Scorer differences: **5785 lines in 197 files** beyond what only the head side writes; the first:

```diff
measure-head/core-interior/bodies_by_class_vs_ifc.txt: -IfcSlab                           80      79   98.8%       1       0       0       0       0    0.00%
measure-head/core-interior/bodies_by_class_vs_ifc.txt: +IfcSlab                           80      80  100.0%       0       0       0       0       0    0.00%
measure-head/core-interior/bodies_by_class_vs_ifc.txt: -total                            854     784   91.8%       1       0      69       0       0    0.14%
measure-head/core-interior/bodies_by_class_vs_ifc.txt: +total                            854     785   91.9%       0       0      69       0       0    0.14%
measure-head/core-interior/bodies_by_class_vs_ifc.txt: -split IfcSlab 22756 box 0.000 volume 19624.500 19624.500 area 26874.000 53040.000
measure-head/core-interior/body_styles_vs_ifc.txt: -IfcWall                        360       0     360       0       0       0       0       0
measure-head/core-interior/body_styles_vs_ifc.txt: -IfcColumn                      256       0     149       0       0       0       0       0
measure-head/core-interior/body_styles_vs_ifc.txt: -IfcDoor                        132       0     132       0       0       0       0       0
measure-head/core-interior/body_styles_vs_ifc.txt: -IfcSlab                         80       0      68       0       0       0       0       0
measure-head/core-interior/body_styles_vs_ifc.txt: -IfcShadingDevice                20       0      20       0       0       0       0       0
measure-head/core-interior/body_styles_vs_ifc.txt: -IfcWindow                        6       0       6       0       0       0       0       0
measure-head/core-interior/body_styles_vs_ifc.txt: -total                          854       0     735       0       0       0       0       0
measure-head/core-interior/body_styles_vs_ifc.txt: +IfcWall                        360       0     360     360     360     360       0       0
```
- Validation (IfcOpenShell and the EXPRESS rules) at head: both read on 127 of 127 exports
- Validation (IfcOpenShell and the EXPRESS rules) at base: both read on 127 of 127 exports

