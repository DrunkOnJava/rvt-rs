# RE-589: every item of a body carries its material's surface style, as in Revit's export

**Date:** 2026-12-23
**Issues:** #2112 (an element with a glass part is drawn in one alpha); follows RE-500, RE-546 and RE-555 (what a saved face names)
**Reference exports:** Revit's own of the eight BIM4LCA models, two buildings in four versions each (CC BY-SA 4.0). Local only: of Autodesk's Snowdon Towers Architectural 2024, `rac_advanced` 2026 and `rac_basic` 2024
**Reader:** `src/ifc/body_styles.rs`
**Scorer:** `tools/re/body_styles_vs_ifc.py`
**Status:** Positive, and written by default. On projects the rules weren't worked out on, 4,220 of 4,234 bodies have exactly the styles of Revit's export. On the held-out ones it's 1,904 of 2,880

## 1. Where a viewer looks for a colour

IFC4 has two places for a colour. An `IfcStyledItem` can point at an item of a body. Or it can hang on a material, in an `IfcMaterialDefinitionRepresentation`, and then it's meant for every element of that material.

Revit's export uses the first alone. On BIM4LCA's housing it has 3,254 styled items, each on an item of a body, and none on a material. rvt-rs used the second alone: 167, one for each material.

Both are valid. But a style that hangs on a material says nothing about parts. A door is a frame, a leaf, a handle and a pane, each of its own material, and rvt-rs wrote it as one mesh that nothing said the colours of. And a viewer made with files of the first form may not look for the second.

## 2. What Revit styles

On the five projects every item is styled on 24,394 of the 25,339 bodies whose element has a material, and the names of a body's styles are the names of the element's materials. The others are by category or `<Unnamed>`: a faucet, a toilet's seat. None of the 23,309 styles hangs on a material.

Openings, spaces, the site and grids carry no style. rvt-rs gives them none.

## 3. An element of one material

It has that material on each item. Elements that share a mesh share it only where they share the style, too: the style is on the mesh's items inside the `IfcRepresentationMap`, as in Revit's exports.

## 4. An element drawn from its saved mesh

Each face of a saved mesh names a render style, and that's the id of a material (RE-500, RE-546). Held to the area under each style in Revit's export, the faces themselves name exactly Revit's styles on 20,188 of the 20,740 such bodies of five projects.

Where they don't, the element's own set of materials decides, which rvt-rs reads separately (RE-525, RE-547):

- a face that names a material the element isn't made of, or names none, takes the opaque one of the element's materials that covers most of it. The office's 66 double doors have faces of plain steel, and Revit's export has their white steel there. A television's screen has the black of its case;
- where none of the element's materials is on any face, the faces keep what they name. Of 32,561 such bodies on eight projects that's so on 67, all glass panels of a curtain wall in Vitoria (Revit 2018), and Revit's export has what the faces name on each. Faces that name nothing have the element's single material;
- an element whose materials aren't known keeps what its faces name.

With all of this the names are Revit's on 21,603 of the 21,654 bodies that rvt-rs draws from a saved mesh on these five projects.

RE-500 had seen those steel faces and left all opaque faces alone for it. The element's own set wasn't as well known then.

The mesh is written as one `IfcCartesianPointList3D` and an `IfcTriangulatedFaceSet` for each material. Elements that have one mesh in different materials share its points.

A part of a mesh isn't closed. That's of no account to a viewer, unless it has to cut an opening out of it: IfcOpenShell cut three of Snowdon Towers' walls wrongly that way. So a body that has an opening cut out of it stays one mesh, in the material that covers most of it.

## 5. Layers

A wall, floor or ceiling of several layers that isn't drawn from a mesh is a solid for each layer in these exports of Revit's, on 1,822 of the 1,826 of the five projects. The other four are walls of the office that it writes as one, in the style of their first layer. A layer of no material has no style there. rvt-rs writes it so now, where its body is upright and the layers add up to it. The solids together are the body it had. A layer that the steps in a wall's plan cut into pieces is a solid for each piece.

That's the form of one view. Revit's exporter writes an item for each layer only in IFC4's Reference View (`ExporterUtil.CanExportParts` in Autodesk's open-source exporter revit-ifc). In a Coordination View or a Design Transfer View such a wall is one solid, in one style. The exports compared here say the same: every one in the Reference View has the layers, and none in another view. rvt-rs follows the Reference View, which shows most, though its own header names IFC4's Design Transfer View. The scorer sets a layered element of an export in another view apart.

A floor or roof with a layer set that's drawn from its saved mesh is one item in Revit's export, too, in the style of its top layer, whatever its faces name: on all 10 with two materials on their faces.

For a roof without a layer set rvt-rs departs from Revit's export. Of the 20 such roofs with two materials on their faces, that writes 12 as one item, in the style that covers most of it. On eight of Snowdon Towers' that's a vapour barrier, and the membrane on top has its colour nowhere. The other eight, whose top and bottom are parallel, it writes layer by layer. Here all 20 have what their faces name, so each has its top material on top.

## 6. Measured

Bodies whose every item Revit's export styles. Before, none of them had a style. A share is the same within 1 % of the body's surface. The rules weren't worked out on these projects:

| | styled in Revit's export | the same styles | each on the same share | a style that Revit's hasn't |
|---|---:|---:|---:|---:|
| `rme_basic` 2024 (local only) | 2,752 | 2,739 | 2,632 | 0 |
| Core Interior, Revit 2024 | 735 | 735 | 735 | 0 |
| `rst_basic` 2024 (local only) | 450 | 450 | 450 | 0 |
| puzzbobb's 24 small models, Revit 2025 | 238 | 238 | 238 | 0 |
| RE1, Revit 2025 | 59 | 58 | 58 | 0 |

These are held out, so only the counts are known. The Revit 2027 pair was exported in the Reference View. The others were in a Coordination View or a Design Transfer View, where the scorer sets layered elements apart:

| | styled in Revit's export | the same styles | each on the same share | a style that Revit's hasn't |
|---|---:|---:|---:|---:|
| BIM Whale's project, Revit 2021 | 1,428 | 1,097 | 979 | 6 |
| Vitoria `ALD26 Project`, Revit 2018 | 586 | 239 | 235 | 10 |
| BIMcollab's example, Revit 2015 (through another tool) | 237 | 0 | 0 | 237 |
| Warmond, Revit 2021 (through another tool) | 216 | 205 | 205 | 10 |
| a pair of Revit 2027 | 156 | 156 | 156 | 0 |
| Gdynia, Revit 2021 | 95 | 87 | 87 | 8 |
| a house of Revit 2026 | 60 | 40 | 40 | 0 |
| Frigento, Revit 2020 | 60 | 40 | 40 | 12 |
| `modelo_bim`, Revit 2023 | 37 | 36 | 36 | 1 |
| `teste_export_2025`, Revit 2025 | 5 | 4 | 4 | 1 |

The Revit 2027 pair counts once here. Saved by Revit 2024 to 2026 it has the same styles on all 156 bodies too, and saved by Revit 2022 on 64 of 67.

BIMcollab's file shares not one style name with rvt-rs's export, and why isn't known. Of the other 739 that aren't the same, 691 have no style in rvt-rs's export at all, and 48 have one that Revit's hasn't. On Vitoria's other file, `ALD26 Before`, which may be looked at, 239 of 508 have the same styles, and 260 have none:

- 206 are mullions that have no material in either file and whose saved faces name none. Revit's export has all of them in a glass's style. Neither the mullion, its types, its curtain wall nor its category's graphics style names that one, so where it comes from isn't known.
- 54 are walls whose layers aren't placed. In that view Revit's export has one style on each.

These five are what the rules were worked out on:

| | styled in Revit's export | the same styles | each on the same share | a style that Revit's hasn't |
|---|---:|---:|---:|---:|
| BIM4LCA office, as built | 12,013 | 11,963 | 11,906 | 4 |
| Snowdon Towers (local only) | 5,584 | 5,442 | 5,232 | 10 |
| `rac_advanced` 2026 (local only) | 5,467 | 5,456 | 5,453 | 1 |
| BIM4LCA housing, as built | 1,207 | 1,173 | 1,138 | 4 |
| `rac_basic` 2024 (local only) | 410 | 399 | 380 | 1 |
| together | 24,681 | 24,433 | 24,109 | 20 |

No style that both files have differs in colour or transparency.

**Everything else stays.** [Measure run 51470005593](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51470005593) holds it to v0.31.0 on every model: no quantity, property, type or storey moves, and the same-project gates pass. Nor does a body change its shape. The scorer that compares bodies with Revit's calls one right where box, volume and surface agree, and split where only the surface doesn't, as with the same wall in layers and in one piece. The two together are the same count on every model that has an export of Revit's, and so is the sum of what the volumes are off by. A few near misses move between close and wrong for the same reason. What moves is which of the two it is, and that depends on the view of Revit's export:

| walls | view | right before | now |
|---|---|---:|---:|
| BIM4LCA office, as built | Reference | 294 of 607 | 520 |
| BIM4LCA housing, as built | Reference | 208 of 369 | 317 |
| `rac_advanced`, IFC2X3 exports for each of six saves | Coordination | 118 of 140 | 10 |
| Vitoria, Revit 2018 | Coordination | 90 of 239 | 4 |
| Warmond, Revit 2021 (held out) | Coordination | 130 of 265 | 13 |

[Run 51483450553](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51483450553) measured the last two changes, the copies of a stair and faces that keep their own material. Three models moved, in their styles alone. [Run 51495341425](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51495341425) scored that code again after two faults of the new scorer were put right: it took areas in a file in millimetres for a million times too large, and stopped at an `IfcAdvancedBrep`. No total changed, and Frigento and `modelo_bim`, where it had stopped, got theirs.

**On older saves,** ten of 2015 to 2023 against Revit's later exports of the same projects (local only), 17,020 of 17,107 bodies have the same styles. The files get up to 2.2 % larger.

## 7. What's left

- An element of several materials that's drawn as its record's box has no style, since nothing says which part is which: 17 plumbing fixtures and seven doors of the housing, and 12 plumbing fixtures of the office.
- A layer that has no material of its own has none here. Revit's export gives it another layer's style, the same one for every element of a type: 32 bodies of six types, on the housing and the office. Which layer that is depends on its function (the structural one, it seems), which isn't carried this far yet.
- A wall whose layers aren't placed has no style: 14 of Snowdon Towers' walls lean on one side, and others are drawn as their record's box.
- Snowdon Towers has 18 walls inside curtain walls. Revit's export writes their layers, and here they have the two materials on their faces.
- On saves from before 2024 a floor drawn from its saved mesh has the style of its top layer alone: 13 of the 21 of `rme_basic` 2023. Four stairs of that project and five of `rac_advanced` 2019 have about a quarter of their surface without a style.
- Two chairs of `rac_basic` have materials without a colour in the file.
- The other way round, Revit's export leaves some items without a style on 22 railings of the office, nine of Snowdon Towers and eight lamps of `rac_basic`. Here every item of those has one.

## Reproduce

```bash
cargo run --release -p rvt-probes --example probe_export_ifc -- model.rvt rvt-rs.ifc
python3 tools/re/body_styles_vs_ifc.py rvt-rs.ifc revit.ifc
cargo run --release -p rvt-probes --example probe_re589_face_areas -- model.rvt
```
