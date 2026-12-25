### Verdict

- Exports (`ifc.sha256`): **0 of 1 identical**; **1 differ**: a left-out model
- Diagnostics (`diagnostics.json`): none kept by this run
- Scorer differences: **6 lines in 1 files** beyond what only the head side writes; the first:

```diff
```
- Validation (IfcOpenShell and the EXPRESS rules) at head: both read on 0 of 1 exports; 1 not validated (the families, which are not validated, a run without the `schema` step, or no export): a left-out model
- Validation (IfcOpenShell and the EXPRESS rules) at base: both read on 0 of 1 exports; 1 not validated (the families, which are not validated, a run without the `schema` step, or no export): a left-out model

