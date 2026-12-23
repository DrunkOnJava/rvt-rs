# RE-558: a door's or window's opening is the solid its family cuts

**Date:** 2026-12-23
**Issues:** #1194, #408 (walls); follows RE-215 (a symbol's cut loop) and RE-225 (its cut solid)
**Artefacts:** the BIM4LCA housing and office in their eight versions (CC BY-SA 4.0) and Autodesk's `rac_basic` (2024) against Revit 2024's own exports, and six more projects whose families all cut loops. Revit's exports of Autodesk's samples and Snowdon Towers are local only
**Probe:** `probes/examples/probe_re558_opening_solids.rs`. **Scorer:** `tools/re/opening_solids_vs_ifc.py`
**Status:** Positive. All 1,379 openings of this kind that Revit's exports have are the family's cut solid, corner for corner

## 1. What is in the file

A door or window family cuts its wall in one of two ways. Most cut an outline straight through (`FamilySymbol.m_pCutLoops`, RE-215). The others hold a solid (`m_complexCutGeoms`, RE-225): the sill of a window steps up behind the frame, or a door's reveal is wider on one side. RE-225 read that solid's size, and rvt-rs cut a box of that size. It didn't always stand where the solid does: for 28 windows of the housing it was 0.82 ft off across the wall.

Revit's export cuts the solid itself. Placed by the instance's own transform (`InstanceInfo.m_Trf`), it's the body of the `IfcOpeningElement` that the door or window fills:

| file | doors and windows | cut a loop | cut a solid | Revit's opening is that solid | how much of its box it fills |
|---|---:|---:|---:|---:|---|
| BIM4LCA housing, concrete, as built | 136 | 58 | 72 | 72 | 0.826 to 0.998 |
| the same, at permit | 137 | 58 | 73 | 73 | 0.826 to 0.998 |
| BIM4LCA housing, timber, as built | 138 | 60 | 72 | 72 | 0.830 to 0.998 |
| the same, at permit | 139 | 60 | 73 | 73 | 0.830 to 0.998 |
| BIM4LCA office, concrete, as built | 537 | 187 | 280 | 276 | 0.752 to 0.998 |
| the same, at permit | 533 | 187 | 274 | 270 | 0.723 to 0.998 |
| BIM4LCA office, timber, as built | 530 | 185 | 274 | 270 | 0.745 to 0.998 |
| the same, at permit | 530 | 185 | 274 | 270 | 0.745 to 0.998 |
| `rac_basic`, 2024 | 33 | 23 | 3 | 3 | 0.772 |

"Is that solid" means that every corner of either lies on a corner of the other within 0.002 ft and the volumes agree within 0.1%. None fails it. The office's other four of each version are roof hatches, whose opening is in a roof and is written another way (#824).

The housing and the office are two buildings in four versions each, so most of these are the same window again. There are 358 different ones: 79 in the housing, 276 in the office and 3 in `rac_basic`.

Every one of these solids is closed. On Snowdon Towers 15 of 38 aren't, and Revit's export of that file has no opening for any of the 38.

## 2. What rvt-rs does

On Revit 2024 to 2027 the opening's body is the solid, as an `IfcTriangulatedFaceSet` with `Closed` true, in the door's or window's own frame. Where the solid isn't closed, or isn't read, the opening stays the box. The GLB still cuts the box: its cutter works with straight cuts.

## 3. What it does for walls

Walls that are Revit's as a whole, by box (0.002 ft) and volume (0.1%):

| file | walls | before | after |
|---|---:|---:|---:|
| BIM4LCA housing, concrete, as built | 369 | 270 | 295 |
| the same, at permit | 345 | 279 | 305 |
| BIM4LCA housing, timber, as built | 367 | 245 | 260 |
| the same, at permit | 355 | 234 | 247 |
| BIM4LCA office, concrete, as built | 607 | 544 | 545 |
| the same, at permit | 589 | 513 | 518 |
| BIM4LCA office, timber, as built | 611 | 447 | 450 |
| the same, at permit | 586 | 436 | 442 |
| `rac_basic`, 2024 (local only) | 47 | 23 | 23 |
| Snowdon Towers (local only) | 1,078 | 727 | 727 |

No wall stops being Revit's. Of the housing's 406 different walls 260 are right in every version that has them, where 247 were, and of the office's 777, 564 where 563 were. Most of the office's walls with these windows are drawn from their saved mesh, in which Revit made the cut already.

A wall that Revit writes as a set of faces is compared as written: Revit cut it already. Nine walls of the housing would otherwise count as wrong, since the opening Revit writes for the door `UO-5` slants through the wall while the wall itself is cut straight.

Two walls of `rac_basic` (430064 and 430859) are further from Revit's volume than before, though their openings are now exact. Each has a sliding door that runs into a pocket, and Revit cuts the pocket out of the wall as well. The larger box had made up for part of that.

The full measurement ([run](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51274307240)) has the openings' boxes on every model whose Revit export has them. On BIM4LCA's eight files 3,250 of 3,258 are Revit's within 0.001 ft, where 3,084 were. The other eight are two doors of the office in each of its four versions. A held-out house, scored as counts and never read for a rule, has all 19 that both exports have within 0.001 ft, where 13 were and six windows were up to a foot off. The volume of its walls is 21.47% off Revit's in all, where it was 21.21%: only 9 of its 59 walls are Revit's, before and after.

## Reproduce

```bash
cargo run --profile ci -p rvt-probes --example probe_re558_opening_solids -- MODEL.rvt > openings.jsonl
python3 tools/re/opening_solids_vs_ifc.py openings.jsonl revit.ifc
```
