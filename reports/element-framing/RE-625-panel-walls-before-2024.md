# RE-625: a wall that fills a curtain wall's panel is written on files from before Revit 2024, too

**Date:** 2026-12-25
**Issues:** #1158 (what older files still lack), #439; closes what RE-315 §5 and §9 left open
**Files:** BIM-Speed's Vitoria `ALD26 Before.rvt` (Revit 2018, sha256 `d3e5b046…ff6f`, CC BY 4.0, `research/holdout-archive-models.tsv`), with its own IFC2X3 export and one by Revit 2024 (24.3.60) made in Autodesk's cloud (local only)
**Status:** positive. All four such walls of the file are written. Their GlobalId, name, type name and parent are those of the file's own export, and their class and body those of Revit 2024's.

## 1. What was missing

Revit lets a basic wall fill the place of a curtain wall's panel. People use that to set a piece of thinner wall into another one. Revit's exports write such a wall as an element of its own under the curtain wall: as an `IfcCurtainWall` today (RE-72, all 18 of Snowdon Towers), and as an `IfcWallStandardCase` in Revit 2018's IFC2X3.

rvt-rs did so on files from Revit 2024 on. On older ones it left the wall out and drew the curtain wall around it from that one's own saved graphics, which aren't the wall.

RE-315 had seen why. In Vitoria 102 frames of the panel category open with a count, where the others open with `ff ff ff ff`. 96 of them belong to 64 elements that Revit's export doesn't write, and 6 to the 4 walls. No field of the frame told the two apart, so all 102 were left without an id.

## 2. What tells them apart

The record of each is a wall's (`SWall`), and holds a `HostPanelInfo` that names the panel it fills. The file has 100 such walls. The difference is their type (`m_WallAttributesId`):

| the type's own record | walls | in Revit's exports |
|---|---:|---:|
| `NewCurtainWallType` | 96 | 0 |
| `BasicWallType` | 4 | 4 |

So the 96 are curtain walls in a panel's place. 64 of them are the elements above that have such frames: the one after each is an `IfcPlate` in Revit's export, and rvt-rs writes all 67 plates that Revit does.

`rac_advanced` 2019 and 2023, `rac_basic` 2022 and 2023 and `rme_basic` 2023 have no wall with a `HostPanelInfo`.

## 3. The rule

A frame of the panel category that opens with a count is an element where the record around it is a wall's with a `HostPanelInfo` and its type is a `BasicWallType`. It's exported as from Revit 2024 on (RE-64, RE-72): an `IfcCurtainWall` under the curtain wall whose panel it fills, with its type's name and its layers' materials, drawn from its saved shape.

The walls' records are read in the pass that reads the file's other walls, so there's no pass more.

## 4. Measured

Against the file's own export, by a Spanish Revit 2018, all four have Revit's GlobalId, name (`Muro básico:LKS_T4B 15.8cm:643779`), `ObjectType`, type name and parent. That one is IFC2X3 and has them as `IfcWallStandardCase` with an `IfcWallType`, where rvt-rs writes an `IfcCurtainWallType`, as Revit does today. Its `Reference` is the type of the curtain wall they're in (`LKS-INCRUSTADO`). Revit 2024's is their own (`LKS_T4B 15.8cm`), and so is rvt-rs's.

Revit 2024 makes an IFC4 one, in English. There they have the class, GlobalId, parent, `Reference` and `IsExternal` that rvt-rs writes, and this body:

| Wall | Volume, ft³: rvt-rs / Revit | Area, ft² | In |
|---|---|---|---|
| 643779 | 2.3228 / 2.3227 | 16.390 / 16.390 | 643672 |
| 647385 | 3.0130 / 3.0130 | 16.727 / 16.727 | 647383 |
| 647580 | 3.7701 / 3.7701 | 22.013 / 22.013 | 647578 |
| 1823393 | 0.1203 / 0.1203 | 3.607 / 3.607 | 1823391 |

What else changes in the file is as in Revit 2024's export, too:

- The four curtain walls have no body of their own any more.
- Walls 554748 and 554960 have the opening that the curtain wall in them cuts. With it 554748 has its `Height`, `GrossSideArea`, `NetSideArea` and `GrossVolume` (3.0, 19.170, 15.793 and 3.0289 in metres).
- The three windows in these walls (644052, 647581 and 1823394) have `IsExternal`.

[Measure run 51754983867](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51754983867) compares every reference model with and without this. NEXPORTS of the exports don't change by a byte. The other two are Vitoria's two saves. The later one, after the building's renovation, is held out: three walls more are written there, and all three have the shape in that file's own export, as have the three curtain walls around them now. So this rests on one building, in two states.

## 5. What's left

- The openings that those three windows cut in the panel walls. Revit writes one for each.
- The panel walls' `Axis`, `Qto_CurtainWallQuantities` and `ThermalTransmittance`.

## Reproduce

```bash
gh workflow run measure.yml --ref main -f ref=<sha> -f base=main -f holdout=true -f models="spent-*"
cargo run --profile ci -p rvt-probes --example probe_native_records -- "ALD26 Before.rvt" 643779 1644284
```
