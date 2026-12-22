# RE-520: a wall of one layer stands where the mesh Revit saved for it does

**Date:** 2026-12-21
**Issues:** #1474 (its two walls), #1194 (its wall ends, in part); follows RE-26 and RE-54 (a wall from its record and its line), RE-70 to RE-75 (joins), RE-71 (layers cut one by one), RE-388 (a wall's quantities from its mesh) and RE-517 (the same question on beams)
**Artefacts:** the eight large BIM4LCA models (Revit 2024, CC BY-SA 4.0), Autodesk's Snowdon Towers architectural sample (Revit 2024), its `rst_basic` and `rme_basic` samples saved by Revit 2023, 2024 and 2026, and `rac_advanced` saved by Revit 2026
**Reference exports:** Revit 24.0.5's published exports for BIM4LCA. For Autodesk's samples, exports kept local: Snowdon's IFC4 export, and for `rst_basic` and `rme_basic` those Autodesk's cloud Revit makes of the 2024 save (24.3), against which the 2023 save is read too, and of the 2026 save, `rac_advanced`'s with them
**Probe and scorers:** `probes/examples/probe_joined_meshes.rs` with `tools/re/joined_meshes_vs_ifc.py` for section 1, and `tools/re/bodies_by_class_vs_ifc.py` for section 3
**Status:** positive for walls of one layer; negative for walls of several, and from Revit 2025 for one kind of cut that Revit 2026's export leaves out (section 2)

## 1. One wall, two shapes

Revit saves a display mesh of each wall, joins cut, and writes a body when it exports. Held against each other on the walls whose mesh closes:

- **One layer:** the mesh is the exported body. On the nine 2024 models below, the mesh and rvt-rs's body have different extents on 222 such walls, and the mesh's are Revit's on all 222.
- **Several layers:** often not. At a corner the export cuts each layer at its own place, and the mesh ends flat. On Snowdon, of the 301 walls that stand more than 5 cm from their mesh, rvt-rs's body is Revit's on 190 and the mesh is on 30.

So the mesh can say where a one-layer wall stands, and not where a layered one does.

The November census on #1474 found the second line's trouble without its cause: a wall's saved mesh was Revit's body on 1,187 walls Revit writes tessellated and 341 not, and on 1,191 it writes as extrusions and 1,536 not, and no value in the file was known to tell them apart. The number of layers does.

## 2. The rule

For a wall whose type has one layer and that is drawn from its record or its line (`partition_element_record_join_trimmed`, `partition_wall_centreline`), where the mesh is one closed piece between the two faces of the wall's own box. The type's own layers say it has one, whether or not the wall's line is read: on the timber office at permit 177 of the 586 walls have no layer set written, since their line isn't read.

- **A mesh with upright sides and straight ends** stands the wall where it does (Revit 2023 to 2027): each end on the mesh's end, square or slanted, and the base and the top at the mesh's. The wall stays an extrusion and keeps its placement, which its openings are placed by. Its record says `BodyEndsSource` `saved_graphics_mesh`. Where an opening is written in the wall, an end moves only if the mesh ends there in one whole face. Where none is, the extrusion must have the mesh's volume too.
- **Any other mesh** (a sloped top, a stepped end, a cut nothing explains) is the wall's body, and the wall is drawn from it, `BodySource` `saved_graphics_mesh`. A body of the same shape but in several pieces is drawn from it too. Not where an opening is written in the wall: the mesh has that hole already.
- **Except, on Revit 2025 to 2027, a wall with a cut that goes square through its whole thickness and out of one of its ends** while its base and top are whole, as where a floor runs into the wall's end. Revit 2026's export leaves such a cut out, so the wall keeps the body it has.

Of the nine walls of `rme_basic` and `rac_advanced` that the mesh would draw on a 2026 save, Revit 2026 writes six as the mesh and three not: 573592 and 573593 have one such cut each and are written uncut, and 573663 is written with one of its two cuts, without the one of that kind. Of the six, 573317, 573318 and 573378 have a cut that takes the whole thickness over a part of its length and half of it over the rest, 573324 and `rac_advanced`'s 144344 have a stepped top or base, and 573387 has no such cut. The exception, replayed on the nine, picks the three and none of the six. Revit 2024 writes all of `rme_basic`'s eight as the mesh. No Revit 2025 export measured has such a wall: 2025 is held with 2026 and 2027 because a project has to be drawn alike on its saves of those years.

The whole face matters because the extents alone hide a cut that takes only a part of an end's height. By extents alone one wall would have moved off a body that is Revit's today, and another further away.

The wall's quantities don't change: they come from the mesh already (RE-388).

## 3. What it changes

Every wall of the public models against Revit's own body: `right` is a box within 0.002 ft on every side and a volume and a surface area within 0.1% (`bodies_by_class_vs_ifc`, Measure [50945524135](https://github.com/DrunkOnJava/rvt-rs/actions/runs/50945524135), against `main` at 986791aa):

| model | walls | right before | right after |
|---|---:|---:|---:|
| BIM4LCA housing, concrete, as built | 369 | 176 | 208 |
| BIM4LCA housing, concrete, at permit | 345 | 179 | 206 |
| BIM4LCA housing, timber, as built | 367 | 115 | 130 |
| BIM4LCA housing, timber, at permit | 355 | 107 | 123 |
| BIM4LCA office, concrete, as built | 607 | 257 | 288 |
| BIM4LCA office, concrete, at permit | 589 | 214 | 270 |
| BIM4LCA office, timber, as built | 611 | 63 | 86 |
| BIM4LCA office, timber, at permit | 586 | 59 | 82 |
| Thirteen Revit 2025 roof models (puzzbobb's R2025) | 71 | 44 | 71 |

- **250 walls become Revit's, one comes nearer, and none that was right stops being so.** No element of any other class changes.
- **Most of the rest are layered.** Revit writes each layer as a solid of its own and rvt-rs one solid for them all, so a layered wall of the right shape has another surface area and is not `right` here. By box and volume alone 2,607 of the 4,359 walls of all the public models were Revit's before and 2,809 are after.
- **On the Revit 2025 models** the walls had Revit's shape already or nearly, each in 2 to 15 pieces along its sloped top. Now each is one mesh, as Revit's export writes it.
- **#1474's two walls,** 2056705 and 2056770, are Revit's on all four office files. Before, they were at permit on the concrete office only. As built they stood 2.6% too big there and 5.7% on the timber office, which their boxes don't show: the profile's cut-outs are in the wall's own body, and an empty opening named for them kept the wall from its mesh.
- **On Autodesk's samples,** against exports kept local, 46 walls of Snowdon Towers Architectural become Revit's, 15 of `rme_basic`'s 2024 save, 19 of its 2023 save and 4 of its 2026 save, and one of `rst_basic`'s 2023 save. Three of that sample's nine come nearer on each of its saves of 2023, 2024 and 2026. None is further from Revit's (the 2023 saves are held to the 2024 exports).
- **On `rac_basic`,** which played no part in finding the rule, all nine walls it changes on the 2024 save become Revit's, held to an export Revit 2026 makes of that file.
- **On Revit 2026 saves,** against Revit 2026's own exports: the 3 walls of `rst_basic` and 4 of `rme_basic` that stand where their mesh does are all Revit's, and so are the 5 of `rme_basic` and the one of `rac_advanced` drawn from it. The three with the cut Revit leaves out keep their bodies.

`tests/wall_ends.rs` holds four walls of the concrete housing to Revit's boxes: two that ran up to 0.94 ft past the wall they join, one whose base stood 6.89 ft too low, and one with both.

## 4. What is still wrong

- **Layered walls.** On Snowdon 328 of the 476 wall ends that weren't Revit's are on them, and on 225 Revit cuts each layer at its own place where rvt-rs ends flat. The mesh can't say where. It needs the order Revit gives the layers of two different walls at a corner.
- **Walls whose layers aren't read:** 118 of the 476.
- **One-layer walls the rule leaves alone:** those whose mesh isn't one closed piece, and those with an opening whose mesh is no straight prism.
- **573663 on 2025 to 2027:** it keeps its uncut body, where Revit 2026 writes the other of its two cuts.

## Reproduce

The table:

```bash
gh workflow run measure.yml --ref main -f ref=6891fbae8751eb2c1f5b9ef0bc59950637842922 -f base=986791aaacc52e6bfc31ebb9b97314e371d13a68 -f nordic=true -f r2025=true \
  -f scorers=bodies_by_class_vs_ifc
```

Section 1's probe writes each wall's mesh and body, and its scorer holds both to Revit's export, counts only. On the BIM4LCA models:

```bash
gh workflow run measure.yml --ref main -f ref=ff5095c6972a397730b0ee2c2d745afdd1789658 -f base=none -f nordic=true -f models="nordic-*" -f scorers=none \
  -f probe=probe_joined_meshes -f probe_scorer=joined_meshes_vs_ifc
```
