# RE-575: the first two walls of the join's list make the mitre

**Date:** 2026-12-23
**Issues:** #1194 (wall bodies against Revit's); follows RE-322 (the order a join lists its walls in, and the mitre), RE-556 (mitres of layered walls) and RE-565 (where three walls or more meet)
**Artefacts:** the BIM4LCA housing in timber, as built and at permit, and in concrete as built (Revit 2024, CC BY-SA 4.0), each against Revit's own IFC4 export
**Probe and scorer:** `probes/examples/probe_re521_layer_corners.rs`, `tools/re/wall_layer_corners_vs_ifc.py`
**Status:** Positive, on one building: of the files compared, only the housing's layered walls change. All 80 mitred ends of its layered walls follow the rule in Revit's export, and 15 more of its walls have Revit's body, each version counted.

## 1. What was read

RE-322 and RE-556 read a mitre (`m_wallJoinType` 1) where exactly one other wall's line ends at the same point as this one's, and both are as high. Of the three files' 80 mitred ends of layered walls that left out those where

- the two lines end beside the corner. On four corners of the timber housing's lower storey both stop 45 mm past the point where they cross;
- one of the two walls is higher than the other;
- a third layered wall meets them there;
- a wall of the list has no line in the file, or something else than a wall cuts this one.

## 2. The list decides here too

At each height, of the walls that stand there, the first two in the join's list make the mitre. A later one runs into them and stops. That's RE-565's rule for a butt join.

| the end, by the walls that stand at its height | ends | in Revit's body |
|---|---:|---|
| one of the first two in the list | 76 | on the mitre's line, 76. On 7 something else cuts the wall too at some of the heights read |
| after them | 4 | flat at the near face of the one of the two it runs into, 4 |

- **The mitre's line** goes through the point where the two centrelines cross, whether or not they end there. So each layer ends as far from that point, along the wall, as it lies to the side of the centreline.
- **Its height:** on 1424143, 0.54 ft higher than its partner, the mitre goes on to the top. No other wall here is higher than its partner. rvt-rs reads a wall that stands up to 0.6 ft above or below it.
- **What else cuts the wall** doesn't change its mitre. A floor cuts 1346757.
- **Walls of one layer** keep the end they had. The housing has 31 mitred ends of such walls (27 in concrete and 4 in timber), 30 of them on walls with Revit's body. The rule holds on them as well, but such a wall takes its ends from its saved mesh where it's drawn as a box (RE-520), and a mitre of its own takes that away from its other end. On `rac_basic` 2024 a first version lost a wall that way, 493697, whose other end is slanted by its mesh.

## 3. What rvt-rs does now

`element_record_wall_joins::mitred_end` reads the end between each two heights at which a wall of the list starts or ends, and takes it where it's the same at all of them. It leaves the end alone where one of the first two isn't square to the wall, has other layers, or has no line in the file. For a wall of one layer it's still read only between two walls as high as each other whose lines end at one point.

Walls with Revit's body, by box and by volume, on local exports:

| | walls | before | now |
|---|---:|---:|---:|
| BIM4LCA housing, timber, as built | 367 | 316 | 329 |
| BIM4LCA housing, concrete, as built | 369 | 336 | 338 |
| the six other BIM4LCA models, Snowdon Towers, `rac_advanced` 2026 and `rac_basic` 2024 | 4,364 | 3,701 | 3,701 |

No wall loses it. In the two housing models four more walls get closer to Revit's body: 1346777, whose top steps under a floor, and 1674637, 1675166 and 1675194, which have something else wrong with them as well. In the others nothing moves. Over the BIM4LCA models' two buildings 1,023 of 1,183 different walls have Revit's body in every version they're in, where 1,011 had.

[Measure run 51381101402](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51381101402) measured this on top of RE-572. Compared with RE-572's own run, the four housing models are the only exports of 127 that move. No property or quantity differs from Revit's that didn't before, `ifcopenshell.validate` has no finding on 306 checks, and the same-project gates pass.

## 4. What is left

- **Walls whose top steps under a floor** (RE-320) have no layered ends yet, so 1346777's mitre isn't drawn.
- **Mitres of walls with different layers.** The housing has none among the first two.

## Reproduce

```bash
cargo run --profile ci -p rvt-probes --example probe_re521_layer_corners -- MODEL.rvt > corners.jsonl
python3 tools/re/wall_layer_corners_vs_ifc.py corners.jsonl revit.ifc rvt-rs.ifc
```
