# RE-520: a wall of one layer stands where the mesh Revit saved for it does

**Date:** 2026-12-21
**Issues:** #1474 (settled), #1194 (its wall ends, in part); follows RE-26 and RE-54 (a wall from its record and its line), RE-70 to RE-75 (joins), RE-71 (layers cut one by one), RE-388 (a wall's quantities from its mesh) and RE-517 (the same question on beams)
**Artefacts:** the eight large BIM4LCA models (Revit 2024, CC BY-SA 4.0), Autodesk's Snowdon Towers architectural sample (Revit 2024) and its `rst_basic` and `rme_basic` samples saved by Revit 2023, 2024 and 2026
**Reference exports:** Revit 24.0.5's published exports for BIM4LCA. For Autodesk's samples, exports kept local: Snowdon's IFC4 export, and for `rst_basic` and `rme_basic` those Autodesk's cloud Revit makes of the 2024 save (24.3), against which the 2023 save is read too, and of the 2026 save
**Probe and scorer:** `probes/examples/probe_joined_meshes.rs` and `tools/re/joined_meshes_vs_ifc.py`
**Status:** positive for walls of one layer; negative for walls of several, and on Revit 2026 saves for the walls that are no straight prism

## 1. One wall, two shapes

Revit saves a display mesh of each wall, joins cut, and writes a body when it exports. Held against each other on the walls whose mesh closes:

- **One layer:** the mesh is the exported body. On the nine 2024 models below, the mesh and rvt-rs's body have different extents on 222 such walls, and the mesh's are Revit's on all 222.
- **Several layers:** often not. At a corner the export cuts each layer at its own place, and the mesh ends flat. On Snowdon, of the 301 walls that stand more than 5 cm from their mesh, rvt-rs's body is Revit's on 190 and the mesh is on 30.

So the mesh can say where a one-layer wall stands, and not where a layered one does.

The November census on #1474 found the second line's trouble without its cause: a wall's saved mesh was Revit's body on 1,187 walls Revit writes tessellated and 341 not, and on 1,191 it writes as extrusions and 1,536 not, and no value in the file was known to tell them apart. The number of layers does.

## 2. The rule

For a wall whose type has one layer and that is drawn from its record or its line (`partition_element_record_join_trimmed`, `partition_wall_centreline`), where the mesh is one closed piece between the two faces of the wall's own box:

- **A mesh with upright sides and straight ends** stands the wall where it does (Revit 2023 to 2027): each end on the mesh's end, square or slanted, and the base and the top at the mesh's. The wall stays an extrusion and keeps its placement, which its openings are placed by. Its record says `BodyEndsSource` `saved_graphics_mesh`. Where an opening is written in the wall, an end moves only if the mesh ends there in one whole face. Where none is, the extrusion must have the mesh's volume too.
- **Any other mesh** (a sloped top, a stepped end, a cut nothing explains) is the wall's body, and the wall is drawn from it, `BodySource` `saved_graphics_mesh` (Revit 2023 to 2025). A body of the same shape but in several pieces is drawn from it too. Not where an opening is written in the wall: the mesh has that hole already.

The whole face matters because the extents alone hide a cut that takes only a part of an end's height. By extents alone one wall would have moved off a body that is Revit's today, and another further away.

The wall's quantities don't change: they come from the mesh already (RE-388).

## 3. What it changes

Every wall that changes, before and after, against Revit's body: its extents, and level cuts at five heights read at nine places across its thickness, all within 0.001 ft. From the exports of Measure [50917236018](https://github.com/DrunkOnJava/rvt-rs/actions/runs/50917236018) (kept in the run, scored here):

| model | walls | changed | now Revit's | was and is | nearer | alike | further |
|---|---:|---:|---:|---:|---:|---:|---:|
| BIM4LCA housing, concrete, as built | 369 | 25 | 22 | 3 | 0 | 0 | 0 |
| BIM4LCA housing, concrete, at permit | 345 | 27 | 24 | 3 | 0 | 0 | 0 |
| BIM4LCA housing, timber, as built | 367 | 10 | 10 | 0 | 0 | 0 | 0 |
| BIM4LCA housing, timber, at permit | 355 | 16 | 16 | 0 | 0 | 0 | 0 |
| BIM4LCA office, concrete, as built | 607 | 30 | 25 | 5 | 0 | 0 | 0 |
| BIM4LCA office, concrete, at permit | 589 | 54 | 48 | 5 | 0 | 1 | 0 |
| BIM4LCA office, timber, as built | 611 | 15 | 10 | 5 | 0 | 0 | 0 |
| BIM4LCA office, timber, at permit | 586 | 3 | 3 | 0 | 0 | 0 | 0 |
| Snowdon Towers Architectural 2024 (local only) | 1,078 | 44 | 41 | 1 | 0 | 2 | 0 |
| `rme_basic` 2023, against the 2024 export (local only) | 133 | 19 | 8 | 6 | 3 | 2 | 0 |
| `rme_basic` 2024 (local only) | 133 | 12 | 5 | 5 | 0 | 2 | 0 |
| `rst_basic` 2023, against the 2024 export (local only) | 9 | 4 | 4 | 0 | 0 | 0 | 0 |
| `rst_basic` 2024 (local only) | 9 | 3 | 3 | 0 | 0 | 0 | 0 |
| Thirteen Revit 2025 roof models (puzzbobb's R2025), against Revit 2025's exports | 71 | 27 | 2 | 25 | 0 | 0 | 0 |

- **On the Revit 2025 models** all 27 walls that change are drawn from the mesh (Measure [50922154200](https://github.com/DrunkOnJava/rvt-rs/actions/runs/50922154200)). 25 were Revit's shape already, each in 2 to 15 pieces along its sloped top; now each is one mesh, as Revit's export writes it.
- **By volume** (within 0.1%) 282 of these 289 walls are Revit's after, where 47 were before. The rest: 6 walls of `rst_basic` that Revit writes as two stacked parts, 2% smaller than the mesh, all nearer than before; and one office wall no nearer and no further.
- **#1474's two walls,** 2056705 and 2056770, are Revit's on all four office files that hold them.
- **On Revit 2026 saves** the first half holds: 3 walls of `rst_basic` and 4 of `rme_basic`, all Revit's against Revit 2026's own exports. The second doesn't always. Of the 8 walls of `rme_basic` that it would draw from the mesh, Revit 2026 writes 5 as the mesh and 3 as their uncut box, where Revit 2024 writes all 8 as the mesh. So a 2026 or 2027 save keeps those walls as they were.

`tests/wall_ends.rs` holds four walls of the concrete housing to Revit's boxes: two that ran up to 0.94 ft past the wall they join, one whose base stood 6.89 ft too low, and one with both.

## 4. What is still wrong

- **Layered walls.** On Snowdon 328 of the 476 wall ends that weren't Revit's are on them, and on 225 Revit cuts each layer at its own place where rvt-rs ends flat. The mesh can't say where. It needs the order Revit gives the layers of two different walls at a corner.
- **Walls whose layers aren't read:** 118 of the 476.
- **One-layer walls the rule leaves alone:** those whose mesh isn't one closed piece, and those with an opening whose mesh is no straight prism.

## Reproduce

The probe writes each wall's mesh and body, and the scorer holds both to Revit's export, counts only. On the BIM4LCA models:

```bash
gh workflow run measure.yml --ref main -f ref=ff5095c6972a397730b0ee2c2d745afdd1789658 -f base=none -f nordic=true -f models="nordic-*" -f scorers=none \
  -f probe=probe_joined_meshes -f probe_scorer=joined_meshes_vs_ifc
```

The table's cuts are a local script over both sides' exports.
