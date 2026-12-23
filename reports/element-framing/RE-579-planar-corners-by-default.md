# RE-579: a corner of three planes that the file records is closed, up to 0.03 mm

**Date:** 2026-12-23
**Issues:** #2259 (shifatrHtH's repair, landed as #2388 behind a switch), #1191 (bodies from saved meshes)
**Artefacts:** Autodesk's `rac_advanced` saved by Revit 2023 to 2027 (pinned in `research/autodesk-sample-projects.tsv`) and Revit 2026's own IFC4 export of its 2026 save (local only); the BIM4LCA housing in concrete, as built, with Revit's export (CC BY-SA 4.0)
**Reader:** `src/research/native_saved_mesh/planar_corner.rs`. **Scorers:** `tools/re/mesh_bodies_vs_ifc.py`, `tools/re/replay_planar_saved_corner.py`
**Status:** Positive, and on by default. All 23 beams of `rac_advanced` that it draws, one room of the BIM4LCA housing and one of the office are Revit's body.

## 1. The gap

A face of a saved solid lists its edges in its own plane's coordinates. On some solids of flat faces only, two edges that should meet at a corner end up to 0.03 mm apart. rvt-rs takes such a loop as open, so the whole solid was refused and the element kept a simpler body: a room its record's box, a beam a rectangle along its axis.

## 2. The rule

shifatrHtH's repair closes the corner where the file itself gives it:

- every face of the solid is a plane, and three of them meet at the corner,
- one edge's two stored sides both end within 1e-9 ft of the point where the three planes meet,
- every other stored end there is within 1e-4 ft (0.03 mm) of it,
- with the corners moved, the triangles of all faces form one closed shell, each edge used once in each direction.

If any of these fails the solid is refused as before. Nothing is closed by nearness alone. The bound is ten times the 0.003 mm that other joins of saved edges keep to (the maintainer, 2026-12-23).

## 3. Held to Revit's exports

| model | elements | before | with the corner closed |
|---|---|---|---|
| `rac_advanced` 2024 and 2026, each | 23 beams | a rectangle along the axis, 9.8 to 10.1 times Revit's volume | Revit's extents to 0.00001 ft, volume within 0.004 % |
| `rac_advanced` 2023 | 21 of them | the same | the same |
| BIM4LCA housing, concrete, as built | room 2000732 | its record's box, 2.9 times Revit's volume | Revit's extents and volume |

The beams of all three saves are held to Revit's export of the 2026 one, by Tag. `rac_basic` 2024 exports the same bytes with and without it. No export gains or loses an element.

[Measure run 51397914687](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51397914687) measured it together with #1158 and RE-577, which change nothing on a file from Revit 2023 or later. Of those files' exports seven move: `rac_advanced`'s five saves, the housing, and the BIM4LCA office as built, where one more room has Revit's body and volume. No class of element has fewer right bodies than before on any of the 66 models that can be held to a Revit export. With the saved bodies of #1158, 21 beams of `rac_advanced` 2019 are Revit's too.

The same-project check counted 29 of `rac_advanced`'s beams along their lines and 8 from saved meshes on every save of 2025 to 2027. It's 6 and 31 now, all equal to the 2024 save's. The check holds those, and passes on all three saves (the base side of [Measure run 51413828999](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51413828999)).

## Reproduce

```bash
cargo run --release -p rvt-probes --example probe_export_ifc -- rac_advanced.rvt rvt-rs.ifc
RVT_RESEARCH_PLANAR_CORNER=0 cargo run --release -p rvt-probes --example probe_export_ifc -- rac_advanced.rvt without.ifc
python3 tools/re/mesh_bodies_vs_ifc.py rvt-rs.ifc revit.ifc
```
