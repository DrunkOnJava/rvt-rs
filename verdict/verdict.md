### Verdict

- Exports (`ifc.sha256`): **124 of 127 identical**; **3 differ**: a left-out model, sample-2024-snowdon_towers_sample_architectural, spent-bimspeed-vitoria-before-2018
- Diagnostics (`diagnostics.json`): **102 of 102 identical**
- Scorer differences: **10 lines in 3 files** beyond what only the head side writes; the first:

```diff
measure-head/spent-bimspeed-vitoria-before-2018/body_styles_vs_ifc.txt: -IfcPlate                        67       0      67      67       0       0      67       0
measure-head/spent-bimspeed-vitoria-before-2018/body_styles_vs_ifc.txt: +IfcPlate                        67       0      67      67      67      67       0       0
measure-head/spent-bimspeed-vitoria-before-2018/body_styles_vs_ifc.txt: -total                         1299     151     508     248     172     168      76      65
measure-head/spent-bimspeed-vitoria-before-2018/body_styles_vs_ifc.txt: +total                         1299     151     508     248     239     235       9      65
measure-head/spent-bimspeed-vitoria-before-2018/glb_see_through_vs_ifc.txt: -glb see-through: other IFCPLATE: 67 nodes, 67 primitives; LKS VIDRIO MURO CORTINA 67
measure-head/spent-bimspeed-vitoria-before-2018/glb_see_through_vs_ifc.txt: +glb see-through: other IFCPLATE: 67 nodes, 67 primitives; LKS-Cristal 67
```
- Validation (IfcOpenShell and the EXPRESS rules) at head: both read on 127 of 127 exports
- Validation (IfcOpenShell and the EXPRESS rules) at base: both read on 127 of 127 exports

