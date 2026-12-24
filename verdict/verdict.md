### Verdict

- Exports (`ifc.sha256`): **9 of 13 identical**; **4 differ**: sample-2024-racbasicsampleproject, sample-2025-racbasicsampleproject, sample-2026-racbasicsampleproject, sample-2027-racbasicsampleproject
- Diagnostics (`diagnostics.json`): **9 of 13 identical**; **4 differ**: sample-2024-racbasicsampleproject, sample-2025-racbasicsampleproject, sample-2026-racbasicsampleproject, sample-2027-racbasicsampleproject
- Scorer differences: **20 lines in 7 files** beyond what only the head side writes; the first:

```diff
measure-head/sample-2024-racbasicsampleproject/schema.txt: -  placement composition: 214 swept solid(s) carry a Position distinct from their product placement, 0 pinned probe(s) matched
measure-head/sample-2024-racbasicsampleproject/schema.txt: +  placement composition: 212 swept solid(s) carry a Position distinct from their product placement, 0 pinned probe(s) matched
measure-head/sample-2025-racbasicsampleproject/bodies_across_saves.txt: -beams and landings: compared 0 against the 2024 save (none); left as boxes here, drawn in the 2024 save, not scored: 1 (IfcSlab 1)
measure-head/sample-2025-racbasicsampleproject/bodies_across_saves.txt: -stair runs: not applicable, the 2025 save is the reference of the later saves and this is the 2025 save (2 drawn here)
measure-head/sample-2025-racbasicsampleproject/bodies_across_saves.txt: +beams and landings: compared 0 against the 2024 save (none); left as boxes here, drawn in the 2024 save, not scored: 0
measure-head/sample-2025-racbasicsampleproject/bodies_across_saves.txt: +stair runs: not applicable, the 2025 save is the reference of the later saves and this is the 2025 save (0 drawn here)
measure-head/sample-2025-racbasicsampleproject/schema.txt: -  placement composition: 183 swept solid(s) carry a Position distinct from their product placement, 0 pinned probe(s) matched
measure-head/sample-2025-racbasicsampleproject/schema.txt: +  placement composition: 181 swept solid(s) carry a Position distinct from their product placement, 0 pinned probe(s) matched
measure-head/sample-2026-racbasicsampleproject/bodies_across_saves.txt: -beams and landings: compared 0 against the 2024 save (none); left as boxes here, drawn in the 2024 save, not scored: 1 (IfcSlab 1)
measure-head/sample-2026-racbasicsampleproject/bodies_across_saves.txt: -stair runs: compared 2 against the 2025 save (IfcStairFlight 2); left as boxes here, drawn in the 2025 save, not scored: 0
measure-head/sample-2026-racbasicsampleproject/bodies_across_saves.txt: +beams and landings: compared 0 against the 2024 save (none); left as boxes here, drawn in the 2024 save, not scored: 0
measure-head/sample-2026-racbasicsampleproject/bodies_across_saves.txt: +stair runs: compared 0 against the 2025 save (none); left as boxes here, drawn in the 2025 save, not scored: 0
measure-head/sample-2026-racbasicsampleproject/schema.txt: -  placement composition: 183 swept solid(s) carry a Position distinct from their product placement, 0 pinned probe(s) matched
measure-head/sample-2026-racbasicsampleproject/schema.txt: +  placement composition: 181 swept solid(s) carry a Position distinct from their product placement, 0 pinned probe(s) matched
measure-head/sample-2027-racbasicsampleproject/bodies_across_saves.txt: -beams and landings: compared 0 against the 2024 save (none); left as boxes here, drawn in the 2024 save, not scored: 1 (IfcSlab 1)
measure-head/sample-2027-racbasicsampleproject/bodies_across_saves.txt: -stair runs: compared 2 against the 2025 save (IfcStairFlight 2); left as boxes here, drawn in the 2025 save, not scored: 0
measure-head/sample-2027-racbasicsampleproject/bodies_across_saves.txt: +beams and landings: compared 0 against the 2024 save (none); left as boxes here, drawn in the 2024 save, not scored: 0
measure-head/sample-2027-racbasicsampleproject/bodies_across_saves.txt: +stair runs: compared 0 against the 2025 save (none); left as boxes here, drawn in the 2025 save, not scored: 0
measure-head/sample-2027-racbasicsampleproject/schema.txt: -  placement composition: 183 swept solid(s) carry a Position distinct from their product placement, 0 pinned probe(s) matched
measure-head/sample-2027-racbasicsampleproject/schema.txt: +  placement composition: 181 swept solid(s) carry a Position distinct from their product placement, 0 pinned probe(s) matched
```
- Validation (IfcOpenShell and the EXPRESS rules) at head: both read on 13 of 13 exports
- Validation (IfcOpenShell and the EXPRESS rules) at base: both read on 13 of 13 exports

