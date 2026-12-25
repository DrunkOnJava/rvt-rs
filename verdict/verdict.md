### Verdict

- Exports (`ifc.sha256`): **1 of 2 identical**; **1 differ**: core-interior
- Diagnostics (`diagnostics.json`): **2 of 2 identical**
- Scorer differences: **2 lines in 1 files** beyond what only the head side writes; the first:

```diff
measure-head/core-interior/predefined_types_vs_ifc.txt: -IfcWallType PredefinedType: rvt-rs {'NOTDEFINED': 4}, Revit {'STANDARD': 4}
measure-head/core-interior/predefined_types_vs_ifc.txt: +IfcWallType PredefinedType: rvt-rs {'STANDARD': 4}, Revit {'STANDARD': 4}
```
- Validation (IfcOpenShell and the EXPRESS rules) at head: both read on 0 of 2 exports; 2 not validated (the families, which are not validated, a run without the `schema` step, or no export): core-interior, own-stairs-2024
- Validation (IfcOpenShell and the EXPRESS rules) at base: both read on 0 of 2 exports; 2 not validated (the families, which are not validated, a run without the `schema` step, or no export): core-interior, own-stairs-2024

