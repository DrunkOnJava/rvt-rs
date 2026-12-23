# RE-574: a curtain part's owner comes before grids, lists and boxes

**Date:** 2026-12-23
**Issues:** #2468 (WallanceLee: 14 panels of a glazed roof in the curtain wall beside it), #1865; follows RE-571 (the owner in `Global/ElemTable`), RE-46, RE-62, RE-72 and RE-449 (the older rules)
**Artefacts:** the seven projects of RE-571's section 3 with Revit's own IFC4 exports of them, and the BIM4LCA housing in concrete and the office in timber, as built
**Reader:** `partition_schema_mvp::curtain_owners`. **Scorer:** `tools/re/aggregates_vs_ifc.py`
**Status:** Positive, and it changes nothing on the files here: the owner and the older rules agree on all of them. On the project it's for, the older rules left 14 panels in the wrong whole. That file isn't public, so WallanceLee has the branch to try.

## 1. What was wrong

RE-571 gives a panel or mullion its owner only where the older rules leave it without a whole. On the Revit 2019 project of #2468 that leaves 14 of the 75 panels of roof 5342783 in curtain wall 5304635 ([WallanceLee's comparison](https://github.com/DrunkOnJava/rvt-rs/issues/2468#issuecomment-7997370219)). Their add-in, the owner in the file and Revit's own export all have them in the roof.

The older rules read what a part's record names: a grid, a wall, or neither. For neither, RE-62 takes the one curtain wall whose record box holds the part's own box. A panel of a glazed roof can lie inside the box of a tall or an angled curtain wall next to it, so that's the likely cause. The file isn't here to confirm it.

## 2. The owner against Revit's whole

Every panel, mullion, door and window of a curtain wall or a glazed roof in Revit's export, for the six of the seven projects whose list of elements was at hand:

| | parts | the owner is Revit's whole | the owner's owner is | neither |
|---|---:|---:|---:|---:|
| `rac_advanced` 2026 | 4,642 | 4,642 | 0 | 0 |
| `rac_basic` 2024 | 193 | 193 | 0 | 0 |
| Snowdon Towers Architectural | 1,893 | 1,804 | 89 | 0 |
| RE1 Architecture | 13 | 13 | 0 | 0 |
| BIM4LCA office, concrete, as built | 10,330 | 10,330 | 0 | 0 |
| BIM4LCA housing, timber, as built | 522 | 522 | 0 | 0 |

The 89 are the mullions of Snowdon's solar panels. RE-571 found that their owner is a wall Revit's export doesn't have. That wall is a panel of curtain wall 1054769, which owns it, and Revit puts the mullions there.

## 3. What rvt-rs does now

A panel or mullion is part of its owner, where that's a curtain wall or a glazed roof. Where it isn't, its owner's owner is tried the same way. A door or window takes only its own owner. The older rules decide what's left.

The exports of nine files of seven projects (the six above, `rme_basic` 2024, the housing in concrete and the office in timber) are the same byte for byte as before, but for the time they were written.

[Measure run 51373783425](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51373783425), which also held a change to `IsExternal`, has no part under another whole than before in any of 127 exports, held to Revit's exports and to the same projects' other saves.

## Reproduce

```bash
cargo run --release -p rvt-probes --example probe_2468_every_element -- model.rvt --json > elements.jsonl
cargo run --release -p rvt-probes --example probe_export_ifc -- model.rvt rvt-rs.ifc
python3 tools/re/aggregates_vs_ifc.py rvt-rs.ifc revit.ifc
```
