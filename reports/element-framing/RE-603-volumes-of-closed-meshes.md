# RE-603: the volumes of solids that touch, and of floors, landings and stair flights

**Date:** 2026-12-24
**Issues:** #2213 (edges used twice the same way), #1208 and #1016 (the `NetVolume` of floors and landings); follows RE-387 (a body of flat faces has Revit's `NetVolume`) and RE-214 (a landing's underside)
**Files:** the BIM4LCA office and housing, as built, in concrete and in timber (CC BY-SA 4.0); BIM-Speed's Vitoria `ALD26 Before` (Revit 2018, CC BY 4.0) and Autodesk's `rac_basic` of 2024, each with an export that Revit 2024 made in Autodesk's cloud (local only)
**Reader:** `solids_volume` (`src/ifc/mesh_volume.rs`), `add_mesh_volumes` (`src/ifc/saved_meshes.rs`), `add_landing_volumes` (`src/ifc/export_content/landing_soffit.rs`)
**Status:** positive, written by default

## 1. Edges that are used more than once

RE-387 gives an element the volume of the mesh that Revit saved for it, if the mesh closes. It took a mesh as closed only if each edge was used once each way. On 19,824 of 134,952 bodies an edge is used twice the same way, so they got no volume (#2213).

@WallanceLee found what those are. In the 35 models of that census each such edge is used as often one way as the other. And in Revit's own export of `rac_basic`, 75 of the 76 elements that have one are several solids. Solids that touch along an edge each use it both ways. What the triangles add up to is then the sum of their volumes, and Revit's `NetVolume` is that sum, too.

So a mesh closes for a volume if each edge is used as often one way as the other. In three cases such a body still has none:

- **The same triangle is there twice.** @WallanceLee names this risk: a solid that's drawn twice counts twice. Autodesk's published exporter adds up every solid it finds and doesn't look for copies (revit-ifc, `NetVolumeCalculator`), so that might even be right. But no file here has such a body with a volume from Revit to compare.
- **A face has no solid behind it.** Then a part is wound inwards, and the sum takes it away, or a sheet is drawn from both sides. The check looks just behind the middle of each triangle and adds up the angles that all the triangles take up from there: once round or more is inside.
- **It has more than 5,000 triangles.** The work of that check grows with the square of their number, so it isn't done.

`probe_2186_flight_crack_checks` tells the cases apart now. In 54 files (33 of them are saves of Autodesk's samples) Revit saved 144,962 bodies:

| | bodies |
|---|---:|
| closed, no edge shared | 119,830 |
| closed, some edge shared, a solid behind each face | 4,905 |
| the same, but too large for that check | 56 |
| open, with gaps too small to matter (#2186) | 2,938 |
| open, with larger gaps | 4,594 |
| the same triangle twice | 8,732 |
| an edge shared, and gaps | 1,688 |
| an edge used more often one way than the other | 2,219 |

The second row is what has a volume now. No closed body that shares an edge has a face without a solid behind it here, so that check refuses nothing but the 56 that are too large for it. Copies and uneven edges are nearly all in seven saves of Autodesk's two samples for building services: 8,695 of the 8,732 bodies with a triangle twice, and 2,018 of the 2,219 uneven ones. In the 2024 save of `rme_basic` it's 1,281 and 262 of 5,543 bodies.

24 elements gain a `NetVolume` by this on four of the files, and each is Revit's:

| file | building element proxies | spaces |
|---|---:|---:|
| `rac_basic` | 12 | 0 |
| office, concrete | 4 | 1 |
| office, timber | 5 | 1 |
| housing, timber | 0 | 1 |

What else is read off a mesh, such as a panel's width or a mullion's surface, is read as before, only where no edge is shared.

## 2. Floors, landings and stair flights

The volume was written on members, plates, columns, proxies and spaces alone. It's Revit's on slabs and stair flights, too, where they're drawn from a closed mesh of flat faces. Two kinds of landing aren't drawn from a mesh, and get the volume of the solid that rvt-rs builds:

- one whose underside follows its flights (RE-214)
- one that's a single tread (#824): the area of its outline, arcs included, times its thickness

The new values, each equal to Revit's:

| | housing, concrete | housing, timber | office, concrete | office, timber | `rac_basic` | Vitoria |
|---|---:|---:|---:|---:|---:|---:|
| floors and base slabs | 0 | 0 | 0 | 0 | 12 | 8 |
| roofs that are written as slabs | 1 | 0 | 1 | 1 | 0 | 0 |
| landings | 6 | 3 | 22 | 18 | 0 | 0 |
| stair flights | 2 | 8 | 0 | 0 | 2 | 6 |

## 3. Measured

All quantities of each file, by `tools/re/qtos_vs_ifc.py`. Equal is within 1e-5 of the value:

| file | Revit writes | equal before | equal now | different | written that Revit doesn't |
|---|---:|---:|---:|---:|---:|
| housing, concrete | 5,557 | 4,329 | 4,338 | 0 | 1 |
| housing, timber | 6,180 | 4,773 | 4,785 | 0 | 2 |
| office, concrete | 40,373 | 38,357 | 38,385 | 1 | 0 |
| office, timber | 34,443 | 32,438 | 32,463 | 1 | 3 |
| `rac_basic` | 1,515 | 830 | 856 | 6 | 4 |
| Vitoria | 5,318 | 1,804 | 1,818 | 132 | 0 |

The last two columns are as they were before, and nothing but these volumes changes in the six exports.

On the full Measure ([51560185953](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51560185953), commit `d7611c71d`, which has RE-604's stairs as well) 169 more quantities are Revit's on 12 models, and none differs. 18 of them are on four held-out projects, of which only the counts were read. Two IFC2X3 exports whose setup leaves these quantities out get 20 and 69 more that aren't in them.

## 4. What still has none

24 slabs and 4 flights of these files have a `NetVolume` in Revit's export and none here:

- **Curved faces:** 11 round piles of `rac_basic`, and a roof of the timber office with arcs in its outline. A mesh only comes near such a solid: the piles' is 0.2 % smaller.
- **Meshes with gaps or uneven edges:** a second roof and two flights of the timber office, and a floor of Vitoria. Their volumes are within 1e-5 of Revit's, so the check that rvt-rs makes for ramp flights (#2186) could serve them.
- **Floors drawn as their record's box:** seven on the housing files and two on `rac_basic`.
- **The spiral flight** of both offices, which rvt-rs writes tread by tread, and a landing of `rac_basic`.

One flight of `rac_basic`, 513309, had a wrong `NetVolume` before this, 0.7101 where Revit has 0.7397 m³. Its precast stair has a notch at the top, a strip of 0.1 by 0.1 m that rests on the floor above, and rvt-rs draws the flight without it.

## Reproduce

```bash
cargo run --profile ci -p rvt-probes --example probe_export_ifc -- model.rvt model.ifc
python3 tools/re/qtos_vs_ifc.py model.ifc revit.ifc
cargo run --profile ci -p rvt-probes --example probe_2186_flight_crack_checks -- model.rvt
gh workflow run measure.yml --ref main -f ref=d7611c71da62a81ed870112af54577a191e97ab8 -f base=ec3775b6d03c2c6ecbd5f107365c2460e3fce218 \
  -f nordic=true -f r2025=true -f samples=true -f holdout=true -f racadv=true -f bimcollab=true
```
