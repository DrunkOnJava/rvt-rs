# RE-558: a door's or window's opening is the solid its family cuts

**Date:** 2026-12-23
**Issues:** #1194, #408 (walls); follows RE-215 (a symbol's cut loop) and RE-225 (its cut solid)
**Artefacts:** the BIM4LCA housing and office in their eight versions (CC BY-SA 4.0) and Autodesk's `rac_basic` (2024) against Revit 2024's own exports, and six more projects whose families all cut loops. Revit's exports of Autodesk's samples and Snowdon Towers are local only
**Probe:** `probes/examples/probe_re558_opening_solids.rs`. **Scorer:** `tools/re/opening_solids_vs_ifc.py`
**Status:** Positive. All 1,351 openings of this kind that Revit's exports have are the family's cut solid, corner for corner

## 1. What is in the file

A door or window family cuts its wall in one of two ways. Most cut an outline straight through (`FamilySymbol.m_pCutLoops`, RE-215). The others hold a solid (`m_complexCutGeoms`, RE-225): the sill of a window steps up behind the frame, or a door's reveal is wider on one side. RE-225 read that solid's box, and rvt-rs cut the box.

Revit's export cuts the solid itself. Placed by the instance's own transform (`InstanceInfo.m_Trf`), it's the body of the `IfcOpeningElement` that the door or window fills:

| file | doors and windows | cut a loop | cut a solid | Revit's opening is that solid | how much of its box it fills |
|---|---:|---:|---:|---:|---|
| BIM4LCA housing, concrete, as built | 136 | 58 | 65 | 65 | 0.826 to 0.998 |
| the same, at permit | 137 | 58 | 66 | 66 | 0.826 to 0.998 |
| BIM4LCA housing, timber, as built | 138 | 60 | 65 | 65 | 0.830 to 0.998 |
| the same, at permit | 139 | 60 | 66 | 66 | 0.830 to 0.998 |
| BIM4LCA office, concrete, as built | 537 | 187 | 280 | 276 | 0.752 to 0.998 |
| the same, at permit | 533 | 187 | 274 | 270 | 0.723 to 0.998 |
| BIM4LCA office, timber, as built | 530 | 185 | 274 | 270 | 0.745 to 0.998 |
| the same, at permit | 530 | 185 | 274 | 270 | 0.745 to 0.998 |
| `rac_basic`, 2024 | 33 | 23 | 3 | 3 | 0.772 |

"Is that solid" means that every corner of either lies on a corner of the other within 0.002 ft and the volumes agree within 0.1%. None fails it. The office's other four of each version are roof hatches, whose opening is in a roof and is written another way (#824).

The housing and the office are two buildings in four versions each, so most of these are the same window again. There are 346 different ones: 67 in the housing, 276 in the office and 3 in `rac_basic`.

Every one of these solids is closed. On Snowdon Towers 15 of 38 aren't, and Revit's export of that file has no opening for any of the 38.

## 2. What rvt-rs does

The opening's body is the solid, as an `IfcTriangulatedFaceSet` with `Closed` true, in the door's or window's own frame. Where the solid isn't closed, or isn't read, the opening stays the box. The GLB still cuts the box: its cutter works with straight cuts.

## 3. What it does for walls

WALLS558

## Reproduce

```bash
cargo run --profile ci -p rvt-probes --example probe_re558_opening_solids -- MODEL.rvt > openings.jsonl
python3 tools/re/opening_solids_vs_ifc.py openings.jsonl revit.ifc
```
