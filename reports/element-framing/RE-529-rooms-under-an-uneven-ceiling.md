# RE-529: a room under a ceiling that steps or slopes

**Date:** 2026-12-22
**Issues:** #1207 (stepped rooms' `NetVolume`); follows RE-101 (a room's outline from its stored solid), RE-296 (which rooms are prisms of their outline), RE-313 and RE-316 (outlines measured, and resolved), #1191 (bodies from the meshes Revit saves)
**Artefacts:** the BIM4LCA office and housing (Revit 2024, CC BY-SA 4.0), four models of each; Autodesk's `rme_basic` (2024 save)
**Reference exports:** Revit 24.0.5's published exports for BIM4LCA; for `rme_basic` one Autodesk's cloud Revit 2024 made, kept local
**Scorer:** `tools/re/space_profiles_vs_ifc.py`, which now compares volume and surface too
**Status:** positive for rooms whose saved mesh decodes whole

## 1. What was wrong, and why nothing said so

rvt-rs draws a room as its outline extruded to the height of its box. RE-296 found that 54 of the BIM4LCA office's rooms aren't that: part of their ceiling is lower. It wrote those rooms no `NetVolume` and drew them all the same.

The room score held their plan area, their outline and their lowest and highest point to Revit's. A room under a stepped ceiling has all three right, and is too big: by 10% on `rme_basic`'s rooms under a sloped roof, and by up to 40% on its MEP spaces there.

## 2. What the file holds

Revit saves a display mesh of a room, as it does of other elements. rvt-rs drew from it the rooms with no outline (#1191). On the four office files and the four of the housing the mesh is the body Revit's export writes, stepped ceiling included.

## 3. The rule

A room's stored solid says where its walls run from and to (RE-296). On Revit 2023 to 2027 a room is drawn from its saved mesh where a wall of the solid stops short of the box's floor or ceiling, a face slopes, or a face lies level between the two. So is a room whose outline is only approximate (`stored_solid_approximate`, RE-316), and only from a closed mesh: the mesh of room 2302311 of the permit office lacks the notch of a column that its approximate outline has, as Revit's body does.

- `BodySource` is then `saved_graphics_mesh`. `SpaceOutlineSource` stays what it was where the outline is exact, since the plan area is still the outline's, and is `saved_mesh` where it was approximate.
- `Qto_SpaceBaseQuantities.NetVolume` is the mesh's volume, where its faces are flat and it closes.
- A room whose mesh doesn't decode whole stays the straight block, and `SavedMeshRefusal` says why.
- A room that is a prism of its outline doesn't change.

## 4. What it changes

`right` is a volume and a surface area within 0.1% of Revit's.

| BIM4LCA model | rooms in both | right before | right after | `NetVolume` equal before | after |
|---|---:|---:|---:|---:|---:|
| office, concrete, as built | 306 | 248 | 298 | 167 of 278 | 212 |
| office, concrete, permit | 308 | 248 | 293 | 178 of 278 | 220 |
| office, timber, as built | 305 | 247 | 305 | 168 of 275 | 229 |
| office, timber, permit | 305 | 246 | 305 | 166 of 275 | 229 |
| housing, concrete, as built | 145 | 139 | 144 | 76 of 125 | 82 |
| housing, concrete, permit | 144 | 140 | 144 | 76 of 124 | 82 |
| housing, timber, as built | 142 | 135 | 142 | 76 of 127 | 84 |
| housing, timber, permit | 125 | 117 | 125 | 74 of 125 | 82 |
| all | 1,780 | 1,520 | 1,756 | | |

The room score is from run [50997889718](https://github.com/DrunkOnJava/rvt-rs/actions/runs/50997889718), the volumes from the full run [50987419654](https://github.com/DrunkOnJava/rvt-rs/actions/runs/50987419654), where 93 of 120 exports are identical and no quantity differs from Revit's that didn't before. The office's two terrain files gain 5 more equal volumes.

One room of the as-built office has its area and outline as before, but its plan boundary is now more than 0.01 ft from Revit's.

## 5. What is left

24 rooms, all in the concrete buildings. Most have an approximate outline and a mesh that lacks a notch of it, so they stay the straight block. The largest is a hall of the office with columns and shafts in it, whose outline takes in five times Revit's floor area.
