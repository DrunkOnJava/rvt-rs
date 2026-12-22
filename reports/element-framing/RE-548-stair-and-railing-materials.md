# RE-548: the materials of stairs and railings, of trees and people, and of layers that don't fill their box

**Date:** 2026-12-22
**Issues:** follows RE-547 (a material's name and colour), RE-82 (a family type's material map), RE-57 (a floor's layers), RE-72 (a curtain panel that is a wall) and RE-202 (trees and people are `<Unnamed>`)
**Artefacts:** 18 projects with an IFC4 export of Revit's own, Vitoria's IFC2X3: Autodesk's `rac_basic`, `rac_advanced`, `rme_basic`, `rme_advanced`, `rst_basic` (2024 and 2026) and `rst_advanced` (2019), Snowdon Towers Architectural and Structural, the BIM4LCA office and housing, Core Interior, RE1 Architecture, 255ribeiro's four and BIM-Speed's Vitoria. The exports of Autodesk's samples and of Snowdon are local only
**Probe:** `probes/examples/probe_re548_part_materials.rs`, counts only. **Scorer:** `tools/re/element_materials_vs_ifc.py`
**Status:** Positive. Of 681 stair parts and railings 680 have Revit's materials, where 18 had. So do the trees and people and nearly every floor. No element lost them.

## 1. What was missing

Elements that are in rvt-rs's export and in Revit's, and those whose set of material names is Revit's:

| | in both | before | after |
|---|---:|---:|---:|
| railings | 290 | 0 | 290 |
| supports of stairs | 212 | 0 | 212 |
| runs of stairs | 110 | 0 | 110 |
| landings of stairs | 69 | 18 | 68 |
| floors, pads and foundation slabs | 914 | 843 | 900 |
| trees and people | 45 | 0 | 45 |
| walls that stand in a curtain wall | 18 | 0 | PANELWALLS |

A stair part or a railing had no material, and one of a floor's or roof's layers were left out where they didn't add up to the height of its box.

## 2. Where the file says it

**A stair's part** is drawn in what its type says:

- a run's type (`StairsRunType`) has a tread, a riser and a body, each only where its own flag is set (`m_hasTread`, `m_hasRiser`, `m_hasMonolithicSupport`), with `m_treadMaterialId`, `m_riserMaterialId` and `m_runMaterialId`;
- a landing's (`StairsLandingType`) has a body, `m_landingMaterialId`, and a tread. With `m_useSameTriserAsRun`, set on every type here, the tread is that of the runs the landing joins (`StairsLanding.m_landingRisersMap`);
- a support's (`StairsSupportType`) has `m_materialId`.

**A railing** (`BaseRailing`) is drawn in what each of its parts is:

- its rails, `NonContinuousRailInfo.m_materialId` of its type. One with none is in the material the object styles give the category of rails (`OST_StairsRailingRail`);
- its top rail and hand rails, which it names itself (`m_continuousRailIds`), each in its type's `m_materialId`;
- the supports each hand rail names (`m_supportIds`), and the balusters, posts and panels placed in the railing's symbol (`InstanceInfo.m_symbolId` of `BaseRailingSym`), each in its family type's material map.

What the type lists isn't enough. On Snowdon one railing is too short for the glass panel its type lists, and Revit's export gives it no glass. On the BIM4LCA office two types share a hand rail type with a support in aluminium. The 22 railings of one have hand rails, and aluminium. The 2 of the other have none, and no aluminium.

**A tree or a person** (`RPC` families) is `<Unnamed>` on every release, not on 2024 alone.

**A floor, roof or foundation slab** has its type's layers in its materials whether or not they add up to its box. They don't on a sloped one. The layers aren't placed there, so its glTF body isn't split. A floor's or pad's layer in its category's material, where the object styles give none, is `<Unnamed>`.

**A wall that is a panel of a curtain wall** is an `IfcCurtainWall` in Revit's export, with a constituent for each layer of its wall type.

A part whose material is unset is `<Unnamed>` in Revit's exports. Where the balusters, hand rails or supports of a railing have none and the object styles give their category one, what Revit writes isn't measured, and the railing is left without.

## 3. What it gives

The rule was found on six projects and holds on all. By project, railings and stair parts together: Snowdon 379, `rac_advanced` 73, the BIM4LCA housing 62 and office 97 of 98, `rme_basic` and `rme_advanced` 14 each, `rac_basic` 14, Vitoria 20, `rst_basic` 3 in each of its two saves and RE1 Architecture 1.

FULLRUN

Revit splits 13 of these roofs and 3 floors into pieces and gives each piece the material. rvt-rs draws them whole and gives it to the whole, so the scorer counts them as different.

## 4. What is left

- One landing of the BIM4LCA office, whose tread Revit gives a material and whose runs aren't read.
- The 4 stairs of `rme_basic` from before component stairs, which hold no such parts.
- A deck under a floor's layers with no thickness of its own (`modelo_bim`, one floor).
