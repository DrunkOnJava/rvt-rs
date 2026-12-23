# RE-564: a wall can have layers that start or end at another height than it does

**Date:** 2026-12-23
**Issues:** #1194, #408 (walls); follows RE-521 (how layers end at a corner) and RE-562
**Artefacts:** Autodesk's `rac_advanced` (2026), the BIM4LCA housing and office (CC BY-SA 4.0) and Snowdon Towers Architectural, each against Revit's own export. Those of `rac_advanced` and Snowdon Towers are local only
**Probe:** `probes/examples/probe_re521_layer_corners.rs` (`extended`, `heights`). **Scorer:** `tools/re/wall_layer_heights_vs_ifc.py`
**Status:** Positive. On 104 walls of nine files whose layers start or end at different heights 362 layers are at Revit's heights, 48 are shorter in Revit's body, since a floor or a roof cuts them, 11 can't be told apart there and none is wrong. 42 more walls are Revit's as a whole, 37 counted once. No wall stops being Revit's and none is further from it. How the layers end at a corner where some are missing rests on few ends (section 3)

## 1. What is in the file

In Revit a wall type can unlock layers at its base or its top, and each wall of that type then says how far those go: a cladding that runs down over the edge of the floor, or one that starts at the ground while the core behind it goes on to the footing. rvt-rs drew every layer over the height of the wall's record box, which has all of them in it.

- **The wall** has the two distances among its own parameters (`ParamValueSetDouble`): -1012829 how far above its base those layers start, -1012828 how far above its top they end. Less than zero is below.
- **The type** says which layers: its `VerticalRegionsStructure` lists the regions of its section that are unlocked at the base and at the top (`m_extendableRegionIdsBottom`, `m_extendableRegionIdsTop`), and which layer each region belongs to (`m_regionToLayerMap`). A layer's number there is its position: on 577 of 588 regions of the 214 wall types in eight files a region lies exactly where that layer does. The other 11 are in two types that aren't a plain stack, one of them tapered.

Two kinds of distance do nothing. A wall can have one though its type unlocks nothing: four walls of Snowdon Towers do. And a wall whose top is joined to a roof or a floor has all its layers go up to that: 1534703 of the timber housing says 0.25 ft, and in Revit's body its other layers go as high, to 0.004 ft. That's the only wall at hand with both.

## 2. Where each layer starts and ends

The record box spans everything, so where the unlocked layers go below the wall, its own base is that much above the box's, and the same at the top. The other layers start at that base, the unlocked ones at the distance from it. Revit's export writes each layer as a solid of its own, so its heights can be read off:

| file | walls | layers right | cut | in one solid | wrong |
|---|---:|---:|---:|---:|---:|
| `rac_advanced`, 2026 (local only) | 12 | 48 | 0 | 0 | 0 |
| BIM4LCA housing, concrete, as built | 15 | 56 | 2 | 0 | 0 |
| the same, at permit | 4 | 12 | 2 | 0 | 0 |
| BIM4LCA housing, timber, as built | 12 | 48 | 0 | 0 | 0 |
| BIM4LCA office, concrete, as built | 10 | 40 | 0 | 7 | 0 |
| the same, at permit | 4 | 20 | 0 | 0 | 0 |
| BIM4LCA office, timber, as built | 31 | 77 | 26 | 2 | 0 |
| the same, at permit | 14 | 51 | 18 | 2 | 0 |
| Snowdon Towers, 2024 (local only) | 2 | 10 | 0 | 0 | 0 |

`cut` is a layer that's shorter in Revit's body since a floor or a roof takes some of it. Three walls are one solid in Revit's export, where the layers can't be told apart.

## 3. How the layers end where some are missing

At its ends a wall's layers stay as they are beside the missing ones (RE-521, RE-559), at a T joint, a mitre and a free end alike. At a butt joint of two walls there are two exceptions:

- **Below or above the wall itself,** where only the unlocked layers are, they all end together. Beside a wall that has all its layers there, that's at its far face where this one runs through, and at its near face where it stops. Where the other wall's layers are missing too, those of the wall that runs through go as far as the farthest of them, and those of the other stop with the nearest.
- **Where a wall's outer layers start higher than it does,** the rest of the wall that runs through goes as far as the farthest of what's left, if the other wall's outer layers are missing there too. Revit's two bodies overlap there by the thickness of a layer.

On 113 of the 115 ends that can be told, every layer that's there reaches as far as in Revit's body. The other two are one end of 3039425 of the timber office, in both its versions (section 5). Ten more ends are wrong where all the layers are too, and so say nothing about the missing ones: they're plain (RE-562), or three walls meet there.

Both exceptions rest on one building, the BIM4LCA housing, and were read off the walls they're checked on. `rac_advanced` has such joints too, but only one of its layers is unlocked, so its nearest and its farthest are the same. For a wall with all its layers there it's two ends: 1538935 stops at the near face of 1542256, and 1347200 of the office runs to the far face of 1494012. That one is plain over its whole height (RE-562), so it says little.

## 4. What it gives

Walls that are Revit's as a whole, by box (0.002 ft) and volume (0.1%):

| file | walls | right before | after |
|---|---:|---:|---:|
| `rac_advanced`, 2026 (local only) | 146 | 84 | 96 |
| BIM4LCA housing, concrete, as built | 369 | 309 | 323 |
| the same, at permit | 345 | 317 | 320 |
| BIM4LCA housing, timber, as built | 367 | 271 | 274 |
| BIM4LCA office, timber, as built | 611 | 457 | 467 |

On eight more files nothing changes: `rac_basic` and `rst_basic` of 2024 and Snowdon Towers (all three local only), RE1, the timber housing at permit, the concrete office in both versions and the timber office at permit. Each wall counted once, it's 12 more on `rac_advanced`, 15 on the housing and 10 on the office.

No wall stops being Revit's, and none gets further from Revit's volume by more than 0.1%.

## 5. What is left

- **The timber housing's cellar.** Seven of its walls have the right heights now and still aren't Revit's: they meet at mitres whose two lines cross 0.146 ft before their ends, and rvt-rs reads a mitre only where the lines end together.
- **Walls that a floor or a roof cuts too** keep their other layers' full height.
- **Three walls can't be checked layer by layer,** 1494012 and 3490650 of the concrete office and 1347200 of the timber one, since Revit's export has each as one solid. In the 0.49 ft at the top where one layer of 1494012 and of 1347200 goes on alone, their area in plan is Revit's to 2%: 23.0 ft² where Revit's is 22.6, and 67.8 where it's 67.5. They had 62.4 and 102.6 there.
- **3039425 of the timber office** runs through 3074316, which has all its layers where 3039425's outer three are missing. The outermost of what's left, 0.03 ft thick, goes 0.72 ft further in Revit's body than it does beside the three. So the second exception may hold beside such a wall too. It's the only end at hand. Its other end can't be told: something else cuts Revit's body 21 ft short there.
- **The GLB** has the same heights, layer by layer.

## Reproduce

```bash
cargo run --profile ci -p rvt-probes --example probe_re521_layer_corners -- MODEL.rvt > walls.jsonl
python3 tools/re/wall_layer_heights_vs_ifc.py walls.jsonl revit.ifc
```
