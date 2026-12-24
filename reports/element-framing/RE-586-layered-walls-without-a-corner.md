# RE-586: a layered wall with no corner to lose is its saved mesh

**Date:** 2026-12-23
**Issues:** #1194 (walls with Revit's body); follows RE-520 and RE-584 (one-layer walls)
**Reference exports:** Revit's own of the eight BIM4LCA models, two buildings in four versions each (CC BY-SA 4.0). As checks, local only: Autodesk's Snowdon Towers Architectural 2024, `rac_advanced` 2026 and `rac_basic` 2024, with Revit's exports of them
**Reader:** `src/ifc/mesh_wall_ends.rs` (`shows_a_cut`)
**Status:** Positive on three projects: 23 walls become Revit's and none gets worse.

## 1. Why a layered wall isn't its mesh

Revit's export ends each layer of a wall at its own place at a corner. The mesh Revit saves ends flat there. So for a wall of several layers rvt-rs makes the body itself, and on the two buildings as built 397 of 450 have Revit's, where the mesh has it on 157.

What rvt-rs can't make is a cut it doesn't know of: a roof through the wall's side, a beam, another wall. The mesh has every one.

## 2. The walls that have no corner

A wall that's drawn with flat ends has no corner of layers. But the drawn ends could be wrong, so the mesh is asked, too: at a mitre one of its two faces is shorter than the other. Where both faces of the mesh run from one drawn end to the other, there's nothing to lose.

On five projects 43 layered walls are like that and lack something the mesh has cut. None of them had Revit's body, and the mesh is it on 39.

The first form of this rule asked less: that the mesh lacks more in the middle of the wall than the two differ by at its ends. That gave more walls the right volume, and took a right corner from some of them, by up to 1.1 ft. RE-588 has the walls with a corner now.

## 3. The rule

A wall of several layers is drawn from its mesh where

- it's drawn with flat ends, and both long faces of the mesh run from one to the other,
- the mesh is one closed piece that holds over 0.1 % less than the drawn wall less its openings,
- cutting the openings out of the mesh again leaves it as it is (RE-584).

A wall under one sloping plane has Revit's own body by RE-585 and isn't asked. Neither is one that gives way to columns (RE-522).

## 4. Measured

Different walls, each counted once, that become Revit's (volume within 0.1 %, box within 2 mm) in at least one version of the building:

| | walls that become Revit's | nearer | further |
|---|---:|---:|---:|
| BIM4LCA office, 777 walls in four versions | 2 | 1 | 0 |
| Snowdon Towers, 1,078 walls (local only) | 19 | 3 | 0 |
| `rac_basic` 2024, 47 walls (local only) | 2 | 1 | 0 |
| BIM4LCA housing and `rac_advanced` 2026, 552 walls | 0 | 0 | 0 |

One wall of `rac_basic` pays for it. Wall 428745 was drawn as its six layers, each in its own style, with 6.8 % too much volume. Its mesh is 0.6 % off. But with six openings in the wall that mesh is written whole, in the one style that covers most of it (RE-589), where Revit's export has the six layers.

RE-588 has the total of RE-584 to RE-588 together.

## Reproduce

```bash
cargo run --release -p rvt-probes --example probe_export_ifc -- model.rvt rvt-rs.ifc
python3 tools/re/mesh_bodies_vs_ifc.py rvt-rs.ifc revit.ifc
```
