# RE-520: a wall of one layer stands where the mesh Revit saved for it does

**Date:** 2026-12-21
**Issues:** follows RE-26 and RE-54 (a wall from its record and its line), RE-70 to RE-75 (joins), RE-71 (layers cut one by one), RE-388 (a wall's quantities from its mesh) and RE-517 (the same question on beams)
**Artefacts:** the eight large BIM4LCA models (Revit 2024, CC BY-SA 4.0), Autodesk's Snowdon Towers architectural sample (Revit 2024) and its `rst_basic` and `rme_basic` samples saved by Revit 2023, 2024 and 2026
**Reference exports:** Revit 24.0.5's published exports for BIM4LCA. For Autodesk's samples, exports kept local: Snowdon's IFC4 export, and for `rst_basic` and `rme_basic` those Autodesk's cloud Revit makes of the 2024 save (24.3), against which the 2023 save is read too, and of the 2026 save
**Probe and scorer:** `probes/examples/probe_joined_meshes.rs` and `tools/re/joined_meshes_vs_ifc.py`
**Status:** positive for walls of one layer; negative for walls of several

## 1. One wall, two shapes

Revit saves a display mesh of each wall, joins cut, and writes a body when it exports. Held against each other on the walls whose mesh closes:

- **One layer:** the mesh is the exported body. On the nine 2024 models below, the mesh and rvt-rs's body have different extents on 222 such walls, and the mesh's are Revit's on all 222.
- **Several layers:** often not. At a corner the export cuts each layer at its own place, and the mesh ends flat. On Snowdon, of the 301 walls that stand more than 5 cm from their mesh, rvt-rs's body is Revit's on 190 and the mesh is on 30.

So the mesh can say where a one-layer wall stands, and not where a layered one does.

## 2. The rule

For a wall whose type has one layer and that is drawn as a plain box from its record or its line (`partition_element_record_join_trimmed`, `partition_wall_centreline`), on the releases whose meshes are read (2023 to 2027), where the mesh is one closed piece, all its faces upright or level, between the box's own two faces, with straight ends:

- each end goes to the mesh's end, square or slanted, and the base and the top to the mesh's;
- **an end moves only where the mesh ends in one whole face,** over the wall's full thickness and height.

The second condition is there because of what the extents alone hide. Cut level at five heights, 27 walls end in a face that doesn't cover the whole end. Moving those by their extents would make 4 of them Revit's and bring 12 nearer, but it would take one further from Revit's body and one off a body that is Revit's today. They stay as they are.

The wall keeps its placement, which its openings are placed by. Its quantities don't change: they come from the mesh already (RE-388). Its record says `BodyEndsSource` `saved_graphics_mesh`.

## 3. What it changes

Each wall's body before and after, against Revit's body cut level at five heights and read at nine places across its thickness:

| model | one-layer walls drawn as a box | moved | now Revit's | nearer | alike | further |
|---|---:|---:|---:|---:|---:|---:|
| BIM4LCA housing, concrete, as built | 167 | 19 | 19 | 0 | 0 | 0 |
| BIM4LCA housing, concrete, at permit | 209 | 21 | 21 | 0 | 0 | 0 |
| BIM4LCA housing, timber, as built | 112 | 8 | 8 | 0 | 0 | 0 |
| BIM4LCA housing, timber, at permit | 124 | 13 | 13 | 0 | 0 | 0 |
| BIM4LCA office, concrete, as built | 300 | 16 | 15 | 1 | 0 | 0 |
| BIM4LCA office, concrete, at permit | 286 | 58 | 47 | 0 | 11 | 0 |
| BIM4LCA office, timber, as built | 96 | 10 | 10 | 0 | 0 | 0 |
| BIM4LCA office, timber, at permit | 36 | 3 | 3 | 0 | 0 | 0 |
| Snowdon Towers Architectural 2024 (local only) | 135 | 32 | 30 | 0 | 2 | 0 |
| `rst_basic` 2023, 2024 and 2026 (local only) | 25 | 10 | 10 | 0 | 0 | 0 |
| `rme_basic` 2023, 2024 and 2026 (local only) | 396 | 18 | 17 | 0 | 1 | 0 |
| **all** | **1,886** | **208** | **193** | **1** | **14** | **0** |

An `alike` wall is one that Revit's body doesn't reach the end of at one of the five heights, before or after: a door or an opening stands at its end.

`tests/wall_ends.rs` holds four walls of the concrete housing: two that ran up to 0.94 ft past the wall they join, one whose base stood 6.89 ft too low, and one with both.

## 4. What is still wrong

- **Layered walls.** On Snowdon 328 of the 476 wall ends that aren't Revit's are on them, and on 225 Revit cuts each layer at its own place where rvt-rs ends flat. The mesh can't say where. It needs the order Revit gives the layers of two different walls at a corner.
- **Walls whose layers aren't read:** 118 of the 476.
- **One-layer walls the rule leaves alone:** those whose mesh isn't one closed piece (81 of the 1,886), has a sloped face (39), more corners (11) or an end that isn't one whole face (27), or didn't decode whole (11).

## Reproduce

The probe writes each wall's mesh and body, and the scorer holds both to Revit's export, counts only. On the BIM4LCA models:

```bash
gh workflow run measure.yml --ref main -f ref=ff5095c6972a397730b0ee2c2d745afdd1789658 -f base=none -f nordic=true -f models="nordic-*" -f scorers=none \
  -f probe=probe_joined_meshes -f probe_scorer=joined_meshes_vs_ifc
```

The table's cut at five heights is a local script over the probe's second output, the shapes themselves.
