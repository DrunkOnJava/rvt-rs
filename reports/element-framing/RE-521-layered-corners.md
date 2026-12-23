# RE-521: which layer meets which where two layered walls make a corner

**Date:** 2026-12-21
**Issues:** #1194 (its wall ends, in part); #1495 and #1814 describe ends of this kind; follows RE-71 (the staircase of a layered corner), RE-223 (a wall type's core), RE-322 (the record's join order at a corner) and RE-488 (an end left flat)
**Artefacts:** the eight large BIM4LCA models (Revit 2024, CC BY-SA 4.0, `research/bim4lca-measure.tsv`), which are two buildings, one of housing and one of offices, each in concrete and in timber, at permit and as built, and Autodesk's Snowdon Towers Architectural sample saved by Revit 2024 (local only)
**Reference exports:** Revit's own IFC4 export of each
**Probe:** `probes/examples/probe_re521_layer_corners.rs`. **Scorer:** `tools/re/wall_layer_corners_vs_ifc.py`
**Status:** positive

## 1. What was left

RE-71 found that Revit cleans a corner of two layered walls layer by layer, the layers nesting like concentric Ls, and read it where both walls show the same layer functions in the same order and have the same base and top. It left the rest: "Where the layer sequences differ, layers pair by function around the core rather than rank for rank. That pairing is not modelled." And where the heights differ, some ends came out as clean butts, with nothing to tell them by.

On Snowdon Towers those are most of the wrong wall ends: of 700 ends at such corners rvt-rs had 172 wrong.

## 2. The rule

Count both walls' layers from the outside of the corner. The two lists merge into one order:

1. **By shell.** The layers outside one wall's core go with those outside the other's, the core with the core, and the layers inside with those inside.
2. **By function, strongest first.** Within each, the strongest function that both walls have pairs up (1 structure, 2 substrate, 3 thermal or air, 4 and 5 finishes), one layer to one from the inside. What one wall has more of joins the outermost pair. Then what lies outside that pair is ordered the same way, and what lies inside it.
3. **In a pair, the wall that runs through goes first.** So its layer reaches the outer edge of its partner, and the partner stops at its inner edge.
4. **A layer without a partner** keeps its place between the pairs around it. Where neither wall has one there, the stronger function goes first.

A layer then reaches the other wall's layer boundary that lies after the other wall's layers before it. On two walls of one type this is RE-71's rule, rank for rank.

**Example.** A wall of finish 2, finish 1, structure, finish 1, finish 2 stops at one of finish 2, finish 1, structure, structure, substrate, structure, finish 1, finish 2. Its layers end after the other's layers 1, 2, 6, 7 and 8: its structure passes all of the other's core. All 6 such ends on Snowdon Towers are so.

**The core counts, not only the functions.** On the BIM4LCA office every layer of the partition types is marked structure, so the functions alone look alike. Type 460609 has a layer outside its core on each side and type 3347182 has none, and Revit's bodies follow the cores.

**Only over the shared height.** Where one wall goes on above or below the other, its end is flat there: at the other's far face if it runs through, at its near face if it stops. That is what RE-71 took for clean butts. Of 181 ends measured above or below the other wall, 124 are flat, 55 have no wall there (something else cuts it), and 2 are cleaned layer by layer.

**Which wall runs through.** RE-70's join lists say so for most corners. The join in the wall's native record lists its walls in an order, and the first runs through: that agrees with the join lists on all 657 ends of two-wall corners that they decide on Snowdon Towers. So where they decide nothing, the order does.

**An opening that takes the wall's end.** Where a wall stops at another, its layers go on past its square end, which is where the shortest of them stops. They do so only where that end is. An opening that passes it leaves nothing beyond: 4 of 4, by 0.09 to 1.57 ft. One that stops short of it, even by 0.013 ft, leaves every layer.

**A third wall.** Where a wall that continues this one across the joint is listed before the walls that cross it, both end flat at the joint. RE-322 read that for walls of one layer. It holds for layered ones too: 33 of 39 ends, and the other 6 only cut further by something else.

## 3. Against Revit's bodies

First the rule itself, worked out by the scorer from the probe's data. Each layer's end, at five heights of what the two walls share, within 0.002 ft. `cut` is an end that is the rule's at one height or more and shorter at the others, where a slab, a beam or an opening also cuts the wall.

| model | corner ends | right before | the rule: right | cut | wrong | left alone |
|---|---:|---:|---:|---:|---:|---:|
| BIM4LCA housing, concrete, as built | 39 | 30 | 30 | 0 | 6 | 3 |
| BIM4LCA housing, concrete, at permit | 134 | 79 | 84 | 24 | 20 | 6 |
| BIM4LCA housing, timber, as built | 176 | 90 | 115 | 37 | 23 | 1 |
| BIM4LCA housing, timber, at permit | 170 | 86 | 109 | 29 | 31 | 1 |
| BIM4LCA office, concrete, as built | 158 | 96 | 111 | 30 | 13 | 4 |
| BIM4LCA office, concrete, at permit | 145 | 82 | 102 | 27 | 11 | 5 |
| BIM4LCA office, timber, as built | 314 | 152 | 221 | 43 | 49 | 1 |
| BIM4LCA office, timber, at permit | 242 | 121 | 177 | 29 | 36 | 0 |
| Snowdon Towers Architectural 2024 (local only) | 724 | 528 | 678 | 3 | 13 | 30 |
| **all** | **2,102** | **1,264** | **1,627** | **222** | **202** | **51** |

The 202 it misses are mostly not corners in Revit's body: on the timber models a column stands in the corner and cuts both walls back, evenly in every layer, and on the concrete ones a door or a whole opening starts there. On Snowdon Towers, where nothing else cuts them, 13 of 694 are missed. Nine of those are clean butts, RE-71 §3's six among them, and still nothing measured tells them apart.

Left alone: 26 ends at a tapered wall, 23 where one of the two walls has a single layer (RE-73 has those), and 2 of a type whose core isn't read.

What rvt-rs's own exports give, before and after: each end whose body moves, against Revit's body at nine heights, and each whole wall by its net volume (0.1 %) and box (2 mm).

| model | ends that move | now Revit's | nearer | further | walls with Revit's body before | now | of |
|---|---:|---:|---:|---:|---:|---:|---:|
| BIM4LCA housing, concrete, as built | 0 | 0 | 0 | 0 | 239 | 239 | 369 |
| BIM4LCA housing, concrete, at permit | 28 | 14 | 14 | 0 | 259 | 262 | 345 |
| BIM4LCA housing, timber, as built | 44 | 30 | 14 | 0 | 189 | 203 | 367 |
| BIM4LCA housing, timber, at permit | 49 | 30 | 17 | 2 | 194 | 207 | 355 |
| BIM4LCA office, concrete, as built | 27 | 27 | 0 | 0 | 510 | 526 | 607 |
| BIM4LCA office, concrete, at permit | 23 | 21 | 1 | 1 | 478 | 492 | 589 |
| BIM4LCA office, timber, as built | 82 | 69 | 9 | 4 | 364 | 408 | 611 |
| BIM4LCA office, timber, at permit | 51 | 47 | 3 | 1 | 305 | 335 | 586 |
| **all** | **304** | **238** | **58** | **8** | **2,538** | **2,672** | **3,829** |

No wall that had Revit's body loses it. Of the 8 ends that get further, 3 are readings that jump to the other end where a stub of 0.3 ft is gone (1478932 and, twice, 2984610; those walls get nearer), and 1693193 is off by 0.12 ft where it was off by 0.04. The other four are at two corners that Revit leaves plain:

- **1347200** (office, timber, as built): a column stands in the corner, inside the wall, and Revit keeps the end of the wall beyond it.
- **1542256** (housing, timber, at permit): a joint of five walls on several storeys, of which only two share a height.

In both the wall runs through, and Revit staggers the other wall as the rule says. What was tried and doesn't tell such corners apart: the kinds of history in the wall's `JoinEndGStep` and its `m_exposedFaceMap` (the same on plain and staggered ends, 94 and 970 of them on Snowdon Towers), how many walls the joint lists, a third wall's `m_omittedTarget`, and whether rvt-rs staggers the other wall too (55 such ends are right).

## 4. What rvt-rs does

- `element_record_wall_joins::layer_reaches` gives each layer's reach by the rule, from the type's functions and its core (`WallLine::shells`). Without both cores it reads only walls whose functions are alike, as before.
- `butt_joins` takes the wall that runs through from the native record's join where the join lists decide nothing and both walls are layered.
- `corner_joins` ends a layered wall flush where another continues it.
- A wall that goes on above or below the other is drawn as pieces standing on each other, one for each stretch of its height (`wall_corner_bands`). Its record says `LayerJoinHeightSource` `wall_corner_shared_height`.
- `wall_columns::end_layers_at_openings` ends the layers at an opening that takes the wall's end (`wall_end_at_opening`).

## 5. Not covered

- A corner where a column stands, on the timber models, but for what RE-522 cuts.
- The clean butts of §3.
- A corner of three layered walls where none continues another, and corners that aren't square.
- A wall with an edited elevation profile, whose end is the profile's.

## Reproduce

```bash
cargo run --profile ci -p rvt-probes --example probe_re521_layer_corners -- MODEL.rvt > walls.jsonl
python3 tools/re/wall_layer_corners_vs_ifc.py walls.jsonl REVIT_EXPORT.ifc rvt-rs.ifc
```
