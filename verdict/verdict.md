### Verdict

- Exports (`ifc.sha256`): **108 of 129 identical**; **21 differ**: a left-out model, a left-out model, a left-out model, a left-out model, a left-out model, re1-electrical, sample-2015-rac_advanced_sample_project, sample-2015-rac_basic_sample_project, sample-2015-rme_advanced_sample_project, sample-2015-rme_basic_sample_project, sample-2016-rac_advanced_sample_project, sample-2016-rac_basic_sample_project, sample-2017-rac_advanced_sample_project, sample-2017-rac_basic_sample_project, sample-2018-rac_advanced_sample_project, sample-2018-rac_basic_sample_project, sample-2021-racadvancedsampleproject, sample-2021-racbasicsampleproject, sample-2022-racadvancedsampleproject, sample-2022-racbasicsampleproject, spent-bimspeed-vitoria-before-2018
- Diagnostics (`diagnostics.json`): **88 of 104 identical**; **16 differ**: re1-electrical, sample-2015-rac_advanced_sample_project, sample-2015-rac_basic_sample_project, sample-2015-rme_advanced_sample_project, sample-2015-rme_basic_sample_project, sample-2016-rac_advanced_sample_project, sample-2016-rac_basic_sample_project, sample-2017-rac_advanced_sample_project, sample-2017-rac_basic_sample_project, sample-2018-rac_advanced_sample_project, sample-2018-rac_basic_sample_project, sample-2021-racadvancedsampleproject, sample-2021-racbasicsampleproject, sample-2022-racadvancedsampleproject, sample-2022-racbasicsampleproject, spent-bimspeed-vitoria-before-2018
- Scorer differences: **39 lines in 8 files** beyond what only the head side writes; the first:

```diff
measure-head/nordic-office-permit/mesh_bodies_vs_ifc.txt: -  reading 2607843 IfcSanitaryTerminal '76115-01:WC-2': volume ratio 1.0914, other: equal 3, other 3 (volume ratio 0.9023..1.1168, end-face area ratio 1.0000..1.0000: no round end face in rvt-rs's shell; the volume ratio is not the end faces'
measure-head/nordic-office-permit/mesh_bodies_vs_ifc.txt: +  reading 2607843 IfcSanitaryTerminal '76115-01:WC-2': volume ratio 1.0914, other: equal 3, other 3 (volume ratio 0.9023..1.1168, end-face area ratio 1.0000..1.0000: a round end face of rvt-rs's has no inscribed polygon in Revit's; the volum
```
- Validation (IfcOpenShell and the EXPRESS rules) at head: both read on 129 of 129 exports
- Validation (IfcOpenShell and the EXPRESS rules) at base: both read on 129 of 129 exports

