### Verdict

- Exports (`ifc.sha256`): **123 of 127 identical**; **4 differ**: sample-2025-racadvancedsampleproject, sample-2025-rstbasicsampleproject, sample-2027-racadvancedsampleproject, sample-2027-rstbasicsampleproject
- Diagnostics (`diagnostics.json`): **100 of 102 identical**; **2 differ**: sample-2025-rstbasicsampleproject, sample-2027-rstbasicsampleproject
- Scorer differences: **59 lines in 5 files** beyond what only the head side writes; the first:

```diff
measure-head/sample-2025-rstbasicsampleproject/bodies_across_saves.txt: -beams and landings: compared 370 against the 2024 save (IfcBeam 370); left as boxes here, drawn in the 2024 save, not scored: 0
measure-head/sample-2025-rstbasicsampleproject/bodies_across_saves.txt: +beams and landings: compared 370 against the 2024 save (IfcBeam 268, IfcMember 102); left as boxes here, drawn in the 2024 save, not scored: 0
measure-head/sample-2025-rstbasicsampleproject/bodies_across_saves.txt: -  0 products are IfcMember PURLIN here and IfcBeam in the 2024 save, where 102 are declared (readers_across_saves.CLASS_BY_RELEASE)
measure-head/sample-2025-rstbasicsampleproject/bodies_across_saves.txt: -bodies across saves: FAIL (1 differences)
measure-head/sample-2025-rstbasicsampleproject/bodies_across_saves.txt: -exit 1
measure-head/sample-2025-rstbasicsampleproject/bodies_across_saves.txt: +declared class changes: 102 IfcMember PURLIN here and IfcBeam in the 2024 save, as declared
measure-head/sample-2025-rstbasicsampleproject/bodies_across_saves.txt: +bodies across saves: PASS
measure-head/sample-2025-rstbasicsampleproject/bodies_across_saves.txt: +exit 0
measure-head/sample-2025-rstbasicsampleproject/schema.txt: -  PredefinedType populated: IfcBeam=370, IfcColumn=30, IfcMember=2, IfcSlab=37, IfcWall=9
measure-head/sample-2025-rstbasicsampleproject/schema.txt: +  PredefinedType populated: IfcBeam=268, IfcColumn=30, IfcMember=104, IfcSlab=37, IfcWall=9
measure-head/sample-2025-rstbasicsampleproject/schema.txt: -sets 2477 on 887 objects and types
measure-head/sample-2025-rstbasicsampleproject/schema.txt: +sets 2376 on 888 objects and types
measure-head/sample-2026-rstbasicsampleproject/bodies_across_saves.txt: -properties: compared 594 values (not counting Areas) the release lists add on 817 paired elements against the 2025 save (equal 492, differ 0, only here 102, only there 102; doors' and windows' Areas, counted apart, equal: 0; Ta
measure-head/sample-2026-rstbasicsampleproject/bodies_across_saves.txt: +properties: compared 594 values (not counting Areas) the release lists add on 817 paired elements against the 2025 save (equal 594, differ 0, only here 0, only there 0; doors' and windows' Areas, counted apart, equal: 0; Tags s
measure-head/sample-2026-rstbasicsampleproject/bodies_across_saves.txt: -properties added by the lists: IfcMember Pset_BeamCommon.IsExternal: equal 0, differ 0, only here 0, only there 102
measure-head/sample-2026-rstbasicsampleproject/bodies_across_saves.txt: -properties not added by the lists, not scored: IfcMember Pset_BeamCommon.LoadBearing: equal 0, differ 0, only here 0, only there 102
measure-head/sample-2026-rstbasicsampleproject/bodies_across_saves.txt: -properties not added by the lists, not scored: IfcMember Pset_BeamCommon.Reference: equal 0, differ 0, only here 0, only there 102
measure-head/sample-2026-rstbasicsampleproject/bodies_across_saves.txt: -properties not added by the lists, not scored: IfcMember Pset_BeamCommon.Roll: equal 0, differ 0, only here 0, only there 102
measure-head/sample-2026-rstbasicsampleproject/bodies_across_saves.txt: -properties not added by the lists, not scored: IfcMember Pset_BeamCommon.Slope: equal 0, differ 0, only here 0, only there 102
measure-head/sample-2026-rstbasicsampleproject/bodies_across_saves.txt: -properties not added by the lists, not scored: IfcMember Pset_BeamCommon.Span: equal 0, differ 0, only here 0, only there 102
measure-head/sample-2026-rstbasicsampleproject/bodies_across_saves.txt: -properties added by the lists: IfcMember Pset_MemberCommon.IsExternal: equal 2, differ 0, only here 102, only there 0
measure-head/sample-2026-rstbasicsampleproject/bodies_across_saves.txt: -properties not added by the lists, not scored: IfcMember Pset_MemberCommon.LoadBearing: equal 0, differ 0, only here 102, only there 0
measure-head/sample-2026-rstbasicsampleproject/bodies_across_saves.txt: -properties not added by the lists, not scored: IfcMember Pset_MemberCommon.Reference: equal 0, differ 0, only here 102, only there 0
measure-head/sample-2026-rstbasicsampleproject/bodies_across_saves.txt: -properties not added by the lists, not scored: IfcMember Pset_MemberCommon.Roll: equal 0, differ 0, only here 102, only there 0
measure-head/sample-2026-rstbasicsampleproject/bodies_across_saves.txt: -properties not added by the lists, not scored: IfcMember Pset_MemberCommon.Slope: equal 0, differ 0, only here 102, only there 0
```
- Validation (IfcOpenShell and the EXPRESS rules) at head: both read on 127 of 127 exports
- Validation (IfcOpenShell and the EXPRESS rules) at base: both read on 127 of 127 exports

