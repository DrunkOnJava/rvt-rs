# RE-564: a wall can have layers that start or end at another height than it does

**Date:** 2026-12-23
**Issues:** #1194, #408 (walls); follows RE-521 (how layers end at a corner) and RE-562
**Artefacts:** Autodesk's `rac_advanced` (2026), the BIM4LCA housing and office (CC BY-SA 4.0) and Snowdon Towers Architectural, each against Revit's own export. Those of `rac_advanced` and Snowdon Towers are local only
**Probe:** `probes/examples/probe_re521_layer_corners.rs` (`extended`, `heights`). **Scorer:** `tools/re/wall_layer_heights_vs_ifc.py`
**Status:** Positive. HEIGHTSTATUS

## 1. What is in the file

In Revit a wall type can unlock layers at its base or its top, and each wall of that type then says how far those go: a cladding that runs down over the edge of the floor, or one that starts at the ground while the core behind it goes on to the footing. rvt-rs drew every layer over the height of the wall's record box, which has all of them in it.

- **The wall** has the two distances among its own parameters (`ParamValueSetDouble`): -1012829 how far above its base those layers start, -1012828 how far above its top they end. Less than zero is below.
- **The type** says which layers: its `VerticalRegionsStructure` lists the regions of its section that are unlocked at the base and at the top (`m_extendableRegionIdsBottom`, `m_extendableRegionIdsTop`), and which layer each region belongs to (`m_regionToLayerMap`). A layer's number there is its position: on 577 of 588 regions of the 214 wall types in eight files a region lies exactly where that layer does. The other 11 are in two types that aren't a plain stack, one of them tapered.

Two kinds of distance do nothing. A wall can have one though its type unlocks nothing: four walls of Snowdon Towers do. And a wall whose top is joined to a roof or a floor has all its layers go up to that: 1534703 of the timber housing says 0.25 ft, and in Revit's body its other layers go as high, to 0.004 ft. That's the only wall at hand with both.

## 2. Where each layer starts and ends

The record box spans everything, so where the unlocked layers go below the wall, its own base is that much above the box's, and the same at the top. The other layers start at that base, the unlocked ones at the distance from it. Revit's export writes each layer as a solid of its own, so its heights can be read off:

HEIGHTTABLE

`cut` is a layer that's shorter in Revit's body since a floor or a roof takes some of it.

## 3. How the layers end where some are missing

At its ends a wall's layers stay as they are beside the missing ones (RE-521, RE-559), at a T joint, a mitre and a free end alike. At a butt joint of two walls there are two exceptions:

- **Below or above the wall itself,** where only the unlocked layers are, they all end together. Those of the wall that runs through go as far as the farthest of them. Those of the other stop with the nearest, or at the near face of a wall that has all its layers there.
- **Where a wall's outer layers start higher than it does,** the rest of the wall that runs through goes as far as the farthest of what's left, if the other wall's outer layers are missing there too. Revit's two bodies overlap there by the thickness of a layer.

ENDSTEXT

Both exceptions rest on one building, the BIM4LCA housing, and were read off the walls they're checked on. `rac_advanced` has such joints too, but only one of its layers is unlocked, so its nearest and its farthest are the same. The near face of a wall with all its layers there is one end: 1538935 at 1542256.

## 4. What it gives

Walls that are Revit's as a whole, by box (0.002 ft) and volume (0.1%):

WALLHEIGHTS

No wall stops being Revit's.

## 5. What is left

- **The timber housing's cellar.** Seven of its walls have the right heights now and still aren't Revit's: they meet at mitres whose two lines cross 0.146 ft before their ends, and rvt-rs reads a mitre only where the lines end together.
- **Walls that a floor or a roof cuts too** keep their other layers' full height.
- **The GLB** has the same heights, layer by layer.

## Reproduce

```bash
cargo run --profile ci -p rvt-probes --example probe_re521_layer_corners -- MODEL.rvt > walls.jsonl
python3 tools/re/wall_layer_heights_vs_ifc.py walls.jsonl revit.ifc
```
