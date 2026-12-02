# RE-504: Two curved faces take the points where their surfaces meet

**Date:** 2026-11-30
**Issues:** #2104 (step 2), #2214 (this change); follows RE-495 (step 1, two cylinders, #2107) and RE-496 (the half chord, #2116).
**Artefacts:** the BIM4LCA office and housing files (VTT, CC BY-SA 4.0; Revit 2024), each with Revit's own IFC4 export; RE1 Architecture (Revit 2025, MIT); the held-out models; Autodesk's sample projects of Revit 2015 to 2027 and Snowdon Towers' 2024 samples, which have no Revit export in Measure.
**Probes:** `probe_2098_face_cracks`, at `6e5b76bf` (`refs/archive/2026-11-30/research-2104-step2-census`) and `e8726b50` (`refs/archive/2026-11-30/research-2104-edge-qualify`). It reads every body where a curved face shares an edge with a plane, a cylinder or another curved face, and that edge crosses both of the curved face's parameters. For each, it counts the boundary vertices farther than a bound from every other face.
**Status:** negative; not landed. Where a surface of revolution, a ruled face or a cone shares a crossing edge with another curved face, giving both faces the points where their surfaces meet closes the census's 2,655 vertices past 0.001 ft to 400 (§2). But it moves bodies it does not improve, and on the BIM4LCA housing it raises the count of Revit's vertices more than 0.001 ft from rvt-rs's surface on the `HLV-3.ST70` downpipes from 29 to 35 (§4). Narrowing it to the spans where the two faces part was measured two ways: the first distance overstated and was dropped before its test was read, the second failed its registered test, and the last variant, gated on that second distance, failed its registered outcome: the census holds 580 vertices past 0.001 ft, against main's 2,655 and the ungated rule's 400 (§4). Neither version lands (#2214 closed); #2104 stays open.

## 1. The rule

The rule as tried. Its code (`shared_curved_edge` and the gate, with their two call sites) is at `refs/archive/2026-11-30/feat-2104-curved-pair-edges`; none of it is on `main`.

Where two curved faces share an edge, at least one of them a surface of revolution, a ruled face or a cone, and both faces' saved samples run across both their parameters, `native_saved_mesh::shared_curved_edge` gives both faces one list of points.

- **Side 0** is bisected between its saved samples in its own parameters. Each new point is solved onto the side 1 surface with step 1's `bisect_crossing_edge`, until the chord between neighbours is within half the cylinder's chord of the edge (RE-496).
- **The distance to a curved surface** is its projection plus its normal. A cylinder uses its own inverse. A surface of revolution, a ruled face or a cone uses Gauss-Newton, held to its envelope and started from the edge's saved samples on that face.
- **Side 1** takes the same points in its own parameters.
- **Kept and left out.** The saved samples stay as stored on both sides. A new point beyond either face's envelope is left out by both.

The cylinder side takes the list in `refined_curved_edge` and the parametric mesher in `loop_segments`. Each face keeps its own steps between the shared points, as step 1's cylinders do. A refinement that fails keeps the stored samples.

A first version also kept the edge's spans as chords in the parametric mesher. Measured against this one (§2), it closed the same gaps with 1,233 more triangles and the same drift, so it was dropped.

## 2. Measured

**The crack census.** Main is [Measure 46391857048](https://github.com/DrunkOnJava/rvt-rs/actions/runs/46391857048); this change is [Measure 46409534267](https://github.com/DrunkOnJava/rvt-rs/actions/runs/46409534267), at `4cc93717`. Both cover 101 models with `nordic`, `r2025` and `samples`: the same 2,730 bodies, 674 of them refused on both sides. Boundary vertices more than 0.001 ft from every other face:

| Faces meeting | `main` | this change |
|---|---:|---:|
| two surfaces of revolution | 1,176 | 0 |
| a ruled face and a cone | 610 | 0 |
| a cylinder and a two-loop surface of revolution | 315 | 0 |
| a two-loop and a plain surface of revolution | 84 | 0 |
| a cylinder and a two-loop ruled face | 80 | 10 |
| a cylinder and a surface of revolution | 386 | 386 |
| a ruled face and a two-loop plane | 4 | 4 |
| **all** | **2,655** | **400** |

Past 0.0015 ft the count falls from 380 to 10. The census's triangles rise from 9,572,058 to 9,919,575 (3.6 per cent). No over-the-bar vertex on `main` is a saved sample both faces hold, so keeping the samples as stored blocks no closure.

**Against Revit's exports** ([Measure 46409530221](https://github.com/DrunkOnJava/rvt-rs/actions/runs/46409530221), `4cc93717` against `main` with `nordic`, `r2025`, `samples` and `holdout`):
- Exports move on the ten BIM4LCA office and housing files and on Autodesk's basic and advanced samples. No held-out export moves, and diagnostics are identical.
- In `mesh_bodies_vs_ifc`, no class's count within 0.01 ft or 0.001 ft of Revit's export changes.
- The same-project gates pass.
- That run's base already held #2212, which this branch then predated, so the two office terrain files and their `NetVolume` lines differ there for that reason alone.

## 3. Not claimed

- **A cylinder and a surface of revolution (386).** On the BIM4LCA housing, 344 to 358 such edges a file keep one parameter fixed on both sides: circles where a pipe meets an elbow ([run 46411092632](https://github.com/DrunkOnJava/rvt-rs/actions/runs/46411092632)). Only 18 to 20 a file cross both. Like step 1 and RE-492, this rule leaves fixed edges alone. Closing them is a further rule. Whether the 18 to 20 crossing edges refine, or fall back to their stored samples, is not counted.
- **The drift.** The scorer lists only bodies with a Revit vertex more than 0.001 ft from rvt-rs's surface. Of those, the 78 that move all sit slightly farther from Revit's export than on `main`:
  - 18 downpipe coverings, by 0.00016 ft from 0.0031 ft;
  - 60 WC terminals, by 0.000015 ft from 0.0050 ft.

  The version with chord spans moves them by exactly the same, so the shared points cause it. Bodies that move within 0.001 ft are not listed, so whether any came nearer is not read.
- **Bodies moved with no gap closing.** On `nordic-housing-concrete-as-built`, the census reads 54 bodies. 15 change their triangles, and 13 of those close gaps. The other two, owners 1764841 and 1764866, go from 3,074 to 3,212 triangles while their 91 vertices past 0.0001 ft and their largest gap (0.00092 ft) stay as they were. In the kept export of that file ([Measure 46419333619](https://github.com/DrunkOnJava/rvt-rs/actions/runs/46419333619)) both are downpipes of type `Syöksytorvi:HLV-3.ST70`; the 18 drifting downpipes are `HLV-2.ST120`, a different type. Those `HLV-2.ST120` bodies (1765803 and four more on that file) keep their 14 vertices past 0.001 ft and their largest gap, 0.001423 ft, while their vertices past 0.0001 ft fall from about 178 to 169 and their triangles rise by about 730: they move for almost no gain. The WCs (1567091 and the others of `WC-istuin:WC-1`) close every vertex past 0.001 ft (6 to 0 a body; largest 0.001236 to 0.000935 ft) for their 0.000015 ft drift. Over all 101 models, 314 bodies change their triangles and 9 do so with no gap count falling: those two owners on each of the four housing files, and Snowdon Towers Architectural's 2181762. RE-493 already named that last one as meeting no better under the plane rule. Railing 176909 is among the bodies that close gaps. On each 2023 to 2027 advanced sample, its 20 crossing edges meet a surface of revolution, and its largest gap falls from 0.00096 to 0.00024 ft and its vertices past 0.0001 ft from 226 to 88, all under 0.001 ft on both sides. Its volume moves 0.08 per cent with that, and which volume is nearer the railing is not read.
- **Autodesk's samples have no Revit export in Measure.** On the advanced samples, railing 176909's volume falls from 0.0278656 to 0.0278430 m³ (0.08 per cent) in each 2023 to 2027 save. The 2015 to 2020 saves, which Measure does score against an export, do not move. Which value is nearer the railing is not read.
- **A ruled face and a two-loop plane (4)** is outside this rule.

## 4. Narrowing it: a measured negative

Each way of narrowing named its bound before its run: a span is refined only where the two faces part by more than half the cylinder's chord, 0.0005 ft (RE-496). The test, also named first: the bodies that closed gaps (the housing WCs, railing 176909, Snowdon's toilets, the basic sample's 420270) keep at least one such span, and the downpipes that move for nothing (`HLV-2.ST120`, `HLV-3.ST70`) have none.

- **The two surfaces at the middle of each face's own samples** ([run 46420489364](https://github.com/DrunkOnJava/rvt-rs/actions/runs/46420489364), probe at `27e44740`, `refs/archive/2026-11-30/research-2104-mid-parting`). It overstates, as it counts slide along the edge, which opens no gap: on the 2024 basic sample, graph 785282's two surfaces of revolution part by up to 0.0124 ft on all 144 spans, and no body on that file has a gap between two such faces. Dropped before the test was read.
- **Each face's mid-span point's distance from the other face's surface** ([run 46429674078](https://github.com/DrunkOnJava/rvt-rs/actions/runs/46429674078), `refs/archive/2026-11-30/research-2104-span-distance`, read through the rule's own qualification; no edge failed to read):

| Body | Should | Largest distance (ft) | Spans past 0.0005 ft |
|---|---|---:|---:|
| downpipes `HLV-2.ST120` (1765803 and others) | none | 0.000612 | 3 of 18 |
| downpipes `HLV-3.ST70` (1764841, 1764866) | none | 0.000302 | 0 of 18 |
| railing 176909 | some | 0.000228 | 0 of 180 |
| WCs (1567091 and others) | some | 0.003054 | 26 of 26 |
| Snowdon's toilets (908381 and others) | some | 0.001267 | 37 of 37 |
| the basic sample's 420270 | some | 0.001785 | 26 of 48 |

The railing closes its gaps at a smaller distance than the `HLV-2.ST120` downpipes reach, so no bound on this distance both keeps the railing's closures and spares those downpipes. The bound stays as named; no third measure is tried.

**What the count showed afterwards.** Revit's vertices more than 0.001 ft from rvt-rs's surface, counted body by body as on Snowdon (RE-495's row 6), on the housing's two as-built files: Revit's own exports from VTT's archive, against the exports [Measure 46419333619](https://github.com/DrunkOnJava/rvt-rs/actions/runs/46419333619) kept of `main` and of the ungated rule. Of the 15 bodies that move on each file, the count rises on 2, both `HLV-3.ST70` downpipes (1764841 and 1764866, 2206034 and 2206035 on timber), from 29 to 35 each; it holds on the seven `HLV-2.ST120` downpipes (17 or 13), whose farthest point drifts from 0.0031 to 0.0033 ft, and on the six WCs (96). The two permit files, whose Revit exports in the archive are as full (80 MB and 85 MB), were not read in this count; the gated version's count reads all four. The rise is not the bar's. Counted again at 0.0012 ft and at 0.0015 ft on the two as-built files, the `HLV-3.ST70` downpipes go from 28 to 34 and from 13 to 19: six more of Revit's vertices a body past each bar, while their farthest point, 0.0019 ft, does not move. On 0.26.0's step 1, by contrast, RE-495 put the count's move on a bar equal to the chord bound. The counts between the bars do not change (1 between 0.001 and 0.0012 ft, 15 between 0.0012 and 0.0015 ft, on both sides), so the six more are all past 0.0015 ft and under the unchanged farthest point: the net move is six of Revit's vertices a body from within 0.001 ft of rvt-rs's surface to past 0.0015 ft, at least 0.0005 ft each if the same vertices moved (the band counts alone cannot say which did). That is as large as the half chord the refinement aims for, and it is where the unread cause would start.

So the test above named the wrong bodies. The count rises only on `HLV-3.ST70`, none of whose spans the second distance puts past the bound; the `HLV-2.ST120` downpipes keep their counts; and the railing's gaps were under 0.001 ft before and after, so they never counted in §2's census. The second distance's gate is therefore run once, as the last variant, with its outcomes registered before the run: those four Tags' bodies as on `main`, the railing as on `main`, no body's count rising on the four housing building files or on Snowdon, the census at 400, and the WCs' drift stated. If any fails, this change stays off `main`, and the ungated rule does not land either. From the probe's own figures, 13 bodies go back to `main` (the railing on five saves and the eight `HLV-3.ST70` downpipes), none of which had a vertex past 0.001 ft; 217 bodies have every span past the bound and are unchanged; 84 have some spans past and some not.

**The last variant's result** ([census 46441147292](https://github.com/DrunkOnJava/rvt-rs/actions/runs/46441147292) and [Measure 46441153632](https://github.com/DrunkOnJava/rvt-rs/actions/runs/46441153632), `17b140a9`, `refs/archive/2026-11-30/feat-2104-curved-pair-edges`):
- Outcome 1 holds: the 13 bodies the probe sent back (the railing on five saves and the eight `HLV-3.ST70` downpipes) are drawn as `main` draws them.
- Outcome 4 fails: the census holds 580 vertices past 0.001 ft, against `main`'s 2,655 and the ungated rule's 400. The 180 more are on the basic sample's body 420270, a cone beside a ruled face, which holds 38 on each 2023 to 2027 save against `main`'s 138 and the ungated rule's 2: on spans the gate leaves as stored, because each face's mid-span point lies within 0.0005 ft of the other face's surface, the faces still gap past 0.001 ft. That distance does not tell where the faces gap.
- Outcome 2 holds: on the 2024 to 2027 advanced samples, railing 176909 is drawn as on `main` (its face sets identical in the kept exports; the 2023 save, in the other shard, was not read). Those saves' exports still differ, through bodies 235333 to 235342, whose spans are partly past the bound.
- Outcome 3 holds: Revit's vertices more than 0.001 ft from rvt-rs's surface, counted body by body against Revit's own exports, rise on no body of the four housing building files (13 move on each: six WCs and seven `HLV-2.ST120` downpipes, whose farthest point still drifts from 0.0031 to 0.0033 ft) or on Snowdon Towers Architectural (21 toilets, 316 each, unchanged).

By the rule registered before the run, neither the gated rule nor the ungated one lands, and no further variant is tried.

**Not read.** Why the points where the two surfaces meet move the `HLV-3.ST70` downpipes' surfaces further from Revit's vertices (29 to 35 a body) is not read; each narrowing gated on a proxy for it, and none read the cause. A rule for #2104's step 2 would start there.

## 5. Reproduce

The per-body counts against Revit's exports (§4) were made with `research-tools/2104/` on `refs/archive/2026-11-30/re-504-tools` (`faa04c11`), the same count as RE-495's row 6 with `mesh_bodies_vs_ifc`'s meshing; its README says which outputs were kept.

```text
gh workflow run measure.yml --ref main -f ref=4cc93717467826fa7885f9b706d37823789806a1 -f base=main -f nordic=true -f r2025=true -f samples=true -f holdout=true
gh workflow run measure.yml --ref main -f ref=4cc93717467826fa7885f9b706d37823789806a1 -f base=none -f nordic=true -f r2025=true -f samples=true -f scorers=none -f probe=probe_2098_face_cracks -f probe_scorer=-
gh workflow run measure.yml --ref main -f ref=27e44740f5c574ee53f51ee15417c8e351837092 -f base=none -f nordic=true -f r2025=true -f samples=true -f scorers=none -f probe=probe_2098_face_cracks -f probe_scorer=-
gh workflow run measure.yml --ref main -f ref=8d09ae96cf85325a56752c83a161cef90019c6ba -f base=none -f nordic=true -f r2025=true -f samples=true -f scorers=none -f probe=probe_2098_face_cracks -f probe_scorer=-
```
