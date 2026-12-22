# RE-548: the materials of stairs and railings, of trees and people, and of layers that don't fill their box

**Date:** 2026-12-22
**Issues:** follows RE-547 (a material's name and colour), RE-82 (a family type's material map), RE-57 (a floor's layers), RE-72 (a curtain panel that is a wall) and RE-202 (trees and people are `<Unnamed>`)
**Artefacts:** 19 projects with an IFC4 export of Revit's own, Vitoria's IFC2X3: Autodesk's `rac_basic` (2018 and 2024), `rac_advanced`, `rme_basic`, `rme_advanced`, `rst_basic` (2024 and 2026) and `rst_advanced` (2019), Snowdon Towers Architectural and Structural, the BIM4LCA office and housing, Core Interior, RE1 Architecture, 255ribeiro's four and BIM-Speed's Vitoria. The exports of Autodesk's samples and of Snowdon are local only
**Probe:** `probes/examples/probe_re548_part_materials.rs`, counts only. **Scorer:** `tools/re/element_materials_vs_ifc.py`
**Status:** Positive. Of 695 stair parts and railings 694 have Revit's materials, where 18 had. So do the trees and people, the walls that stand in curtain walls and nearly every floor.

## 1. What was missing

Elements that are in rvt-rs's export and in Revit's, and those whose set of material names is Revit's:

| | in both | before | after |
|---|---:|---:|---:|
| railings | 300 | 0 | 300 |
| supports of stairs | 212 | 0 | 212 |
| runs of stairs | 113 | 0 | 113 |
| landings of stairs | 70 | 18 | 69 |
| floors, pads and foundation slabs | 947 | 740 | 927 |
| trees and people, from Revit 2024 on | 45 | 0 | 45 |
| walls that stand in a curtain wall | 18 | 0 | 18 |

A stair part or a railing had no material, and one of a floor's or roof's layers were left out where they didn't add up to the height of its box.

## 2. Where the file says it

**A stair's part** is drawn in what its type says:

- a run's type (`StairsRunType`) has a tread, a riser and a body, each only where its own flag is set (`m_hasTread`, `m_hasRiser`, `m_hasMonolithicSupport`), with `m_treadMaterialId`, `m_riserMaterialId` and `m_runMaterialId`;
- a landing's (`StairsLandingType`) has a body, `m_landingMaterialId`, and a tread. With `m_useSameTriserAsRun`, set on every type here, the tread is that of the runs the landing joins (`StairsLanding.m_landingRisersMap`);
- a support's (`StairsSupportType`) has `m_materialId`.

**A railing** (`BaseRailing`) is drawn in what each of its parts is:

- its rails, which its type lists: from Revit 2019 on a `NonContinuousRailInfo.m_materialId` each, before that all in `RailStructure.m_materialIds`. One with none is in the material the object styles give the category of rails (`OST_StairsRailingRail`);
- its top rail and hand rails, which it names itself (`m_continuousRailIds`), each in its type's `m_materialId`;
- the supports each hand rail names (`m_supportIds`), and the balusters, posts and panels placed in the railing's symbol (`InstanceInfo.m_symbolId` of `BaseRailingSym`), each in its family type's material map.

What the type lists isn't enough. On Snowdon one railing is too short for the glass panel its type lists, and Revit's export gives it no glass. On the BIM4LCA office two types share a hand rail type with a support in aluminium. The 22 railings of one have hand rails, and aluminium. The 2 of the other have none, and no aluminium.

**A tree or a person** (`RPC` families) is `<Unnamed>` from Revit 2024 on, whether or not its type names a material. Revit 2018's own export of `rac_basic` gives its 10 none, and so they have none before 2024.

**A floor, roof or foundation slab** has its type's layers in its materials whether or not they add up to its box. They don't on a sloped one. The layers aren't placed there, so its glTF body isn't split. A floor's or pad's layer in its category's material, where the object styles give none, is `<Unnamed>`. Where the category's graphics styles name one (RE-206), it's that, now on Revit 2015 to 2023 too: the one plain wall of Einhoven (Revit 2023, with no export of Revit's own) is in "Default Wall".

**A roof whose layers slope has none before Revit 2024.** Revit 2018's own IFC4 export of `rac_basic` gives such a roof the material of its structural layer alone, and Revit 2024's gives the same roof all four. What the exporters between them do isn't known. On floors the two differ only in a membrane without thickness, which Revit 2018 lists on three and rvt-rs leaves out (RE-53).

**A wall that is a panel of a curtain wall** is an `IfcCurtainWall` in Revit's export, with a constituent for each layer of its wall type.

A part of a stair or railing whose material is unset is `<Unnamed>` in Revit's exports from 2024 on. No export of an older file at hand shows one, and it adds nothing there. Where the balusters, hand rails or supports of a railing have none and the object styles give their category one, what Revit writes isn't measured, and the railing is left without.

## 3. What it gives

The rule was found on six projects and holds on all 19, on releases from 2018 to 2026.

The full measurement covers this change with RE-547 and RE-550 and is in RE-550 §4.

Revit splits 16 roofs and 3 floors into pieces and gives each piece the material. rvt-rs draws them whole and gives it to the whole, so the scorer counts them as different. On 17 the pieces have exactly what rvt-rs gives the whole. On `rac_basic` 2018's they also have the roof's two membranes, which have no thickness, and one of the housing's has a type whose layers rvt-rs doesn't read. 9 of the 16 roofs had none before, as in Revit's export of the whole.

## 4. What is left

- One landing of the BIM4LCA office, whose tread Revit gives a material and whose runs aren't read.
- The stairs of `rme_basic` and `rme_advanced`, the same 8 in each, which are from before component stairs and hold no such parts.
- 20 walls of the BIM4LCA office with a layer in its category's material, where that has none. Revit gives them an `<Unnamed>` for it.
- A deck under a floor's layers with no thickness of its own (`modelo_bim`, one floor).
- Four sloped roofs of files from before Revit 2024: two of Vitoria and one each of `rac_basic` 2018 and `modelo_bim`.
