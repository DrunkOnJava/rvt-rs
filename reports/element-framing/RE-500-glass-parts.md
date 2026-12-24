# RE-500: A door's, window's or lamp's see-through saved parts are drawn in the material their render style names, so its glass is see-through and the rest is not

**Date:** 2026-11-28
**Since then:** [RE-589](RE-589-styles-on-bodies.md) (2026-12-23) draws every part in its face's material, opaque ones too, held to the materials the element is made of, on every release.
**Issues:** #2112 (#2109).
**Artefacts:** the BIM4LCA office and housing files (VTT, CC BY-SA 4.0; Revit 2024) and Core Interior (`magnetar-io/revit-test-datasets`, MIT; Revit 2024), each with Revit's own IFC4 export, on Measure; Autodesk's 2024 sample projects, which have no Revit export on Measure.
**Status:** positive on windows and lamps on every file measured and on the BIM4LCA office's doors; not met on the BIM4LCA housing's doors, 9 of 17, where 7 are record boxes; GLB only, the IFC export unchanged. Revit 2024 only.

## 1. What the file holds

Each saved part (primitive) of a family instance's mesh holds `m_renderStyleId` (`native_saved_mesh::Primitive::render_style_id`). On the BIM4LCA office it is a `MaterialElem`'s ElementId on 42,020 of the 42,068 parts of its doors, windows and lamps, and on every part of Snowdon Towers', and the glass parts name glass materials ("M31.60 Lasilevyt, ikkunat", "Lasi - kirkas", "Glass"); `probe_2112_render_styles`, #2112 [issuecomment-7230085102](https://github.com/DrunkOnJava/rvt-rs/issues/2112#issuecomment-7230085102). The file names its materials by ElementId and the model holds each material's colour and transparency by name.

## 2. What rvt-rs writes

On Revit 2024 (`saved_meshes::PART_STYLE_REVIT_VERSIONS`), the saved-mesh pass reads each part's render style as a material and records, for a door, window or light fixture whose parts are of a see-through material (an alpha below 1 in f32) and of another, each part's triangles and, for a see-through part, the model material its style names (`IfcModel::part_materials`, `PartRun`). A part takes a model material only where the model read that material's colour, as the glTF writer takes a type's one material. The glTF writer then orders that body's triangles by material and draws one node per material over the body's positions, applied to both windings of a two-sided face set, each node carrying the element's identity as a layered element's do. The opaque parts, and a see-through part whose style names no such material, keep the element's material, drawn opaque in its category's colour where that material is see-through. An element with no see-through part is not split.

An opaque part keeps the element's material, not its own, because its own is often not what Revit's export draws: on the per-part head (`b1124037`, Measure [46209552027](https://github.com/DrunkOnJava/rvt-rs/actions/runs/46209552027)), of the part materials of split elements, 219 of 292 on the office's as-built doors were style names Revit's export gives that door ("Metalli - teräs" on 66 doors was not), and 161 of 172 on the housing's windows ("Mänty" on 11 was not), while every see-through part's material on the office's windows and lamps was. Why Revit's export styles those parts otherwise is not read. Row 6 was first set over every part's material, missed as above, and was restricted to see-through parts when the writer was narrowed; row 7 was set after that.

On every split element measured across the five files (Measure [46212306592](https://github.com/DrunkOnJava/rvt-rs/actions/runs/46212306592)), the opaque parts draw in rvt-rs's category colour rather than a file material: every split door (165 of 165: housing concrete 10, housing timber 10, office as built 73, office timber permit 72) and lamp (87 of 87: office as built 43, office timber permit 44) draws its opaque parts in rvt-rs's category colour as `main` draws the element, and every split window (668 of 668: Core Interior 6, housing concrete 64, housing timber 64, office as built 269, office timber permit 265) draws its opaque parts in that category colour at full alpha (`Category IFCWINDOW opaque`), which is new because a window's category colour is translucent. Neither is a colour from the file. The IFC export is unchanged.

## 3. Measured

Rows set before the writer's first run: (1) per element Revit's export draws with both a see-through and an opaque surface style, the GLB's see-through area is within 10 per cent of Revit's on at least 90 per cent of each category; (2) per element Revit draws opaque only, the GLB draws none of it see-through; (3) the IFC exports and their diagnostics are identical to `main`'s; (4) no other class's GLB nodes, primitives or materials move; and, set after the writer's first run, (5) `glb_material_colours_vs_ifc` gains no element whose name or colour differs from Revit's; (6) on a split element, each see-through part's material is a style name Revit's export gives that element; and (7) every node of a split element carries one identity, the element's own entity index and class, which is what the viewer picks and tints by (`userData.entityIndex`). `tools/re/glb_see_through_vs_ifc.py` reads the GLB (each two-sided triangle counted once) and IfcOpenShell's triangles per style.

Measure [46210609533](https://github.com/DrunkOnJava/rvt-rs/actions/runs/46210609533) at `2157c9e0`, against `main`:

| File | Row 1, windows | Row 1, lamps | Row 1, doors | Row 2, doors | Row 6, see-through part materials | Row 7, split elements |
| --- | --- | --- | --- | --- | --- | --- |
| Core Interior | 6 of 6 | none | none Revit draws with both | 132 of 132 | 6 of 6 | 6 of 6 |
| BIM4LCA office, as built | 269 of 269 | 43 of 43 | 69 of 73 | 195 of 195 | 471 of 471 | 385 of 385 |
| BIM4LCA office, timber permit | 265 of 265 | 44 of 44 | 70 of 72 | 193 of 193 | 469 of 469 | 381 of 381 |
| BIM4LCA housing, concrete as built | 64 of 64 | none | 9 of 17 | 55 of 55 | 74 of 74 | 74 of 74 |
| BIM4LCA housing, timber as built | 64 of 64 | none | 9 of 17 | 57 of 57 | 74 of 74 | 74 of 74 |

On `main` every row 1 reads 0: a window is drawn whole in a translucent colour, a door whole in one material. Row 3 holds on these five files (Measure [46210609533](https://github.com/DrunkOnJava/rvt-rs/actions/runs/46210609533) and [46212306592](https://github.com/DrunkOnJava/rvt-rs/actions/runs/46212306592)) and across all 101 models of the unfiltered Measure run with `samples=true` on `23096580` ([46213433378](https://github.com/DrunkOnJava/rvt-rs/actions/runs/46213433378): 101 of 101 `ifc.sha256` and `diagnostics.json` identical, 99 of 101 validated identically with the same 2 Snowdon files over 120 MB skipped, every same-project gate passing, and only `glb_see_through_vs_ifc.txt` and `glb_material_colours_vs_ifc.txt` moving on the nine architectural benchmarks, 340 lines across 18 files). Row 4 holds. Row 5 holds, but by construction: `glb_material_colours_vs_ifc` puts every element Revit draws in several styles, as every split element is, in a count it does not compare, so a part's material cannot fail it; that count moves (the office as built 282 to 484 nodes on the narrowed writer, Measure [46210180619](https://github.com/DrunkOnJava/rvt-rs/actions/runs/46210180619)) and its name and colour rows do not. Row 6 holds: every see-through part's material on every split element is a style name Revit's export gives that element. Row 7 holds: every node of every split element carries the element's own entity index and class. These files hold no window or lamp Revit draws opaque, so row 2 is measured on doors only.

**The misses.** The housing's 17 doors include 7 (1526131, 1666619, 2138273, 2138730, 2138733, 2138746, 2138747, its UO-5 doors) that are record boxes in rvt-rs's export: their symbol's saved graphics pass the default graph value budget while decoding (`partial: current symbol graphics ... native field value budget exceeded`, read on the concrete file), so they keep one material. The other misses are doors 1555223 (housing) and 1382481, 1623922, 3444654 and 3448563 (office), whose glass Revit's export styles on an `IfcExtrudedAreaSolid` that IfcOpenShell meshes to no triangles: there the writer draws 27 to 39 ft² of glass where Revit's side reads 0. Why that extrusion meshes to nothing is not read.

**Where no Revit export checks it.** On Autodesk's 2024 sample projects (Measure [46211523641](https://github.com/DrunkOnJava/rvt-rs/actions/runs/46211523641), `probe_2112_part_runs`), the writer splits 1,289 elements on six of the ten, each element's runs covering its body: `rac_advanced` 81, `rac_basic` 22, `rme_advanced` and `rme_basic` 149 lamps each, Snowdon Towers Architectural 443 and Electrical 445; `rst_basic` and Snowdon's HVAC, Plumbing and Structural none.

## 4. Not measured

- Any release but 2024: a part's render style was read as a material on 2024 files only.
- Lamps on any project but the BIM4LCA office: Lamps are scored on the BIM4LCA office alone, where they are 43 and 44 per file, while 1,133 of the 1,289 elements split on the unscored samples are lamps (`docs/one-project-rules.md`).
- A see-through part's material beyond its name and area: no scorer compares its colour with Revit's style part by part.
- The opaque parts' colour: they take the element's material or rvt-rs's category colour, neither checked against Revit's styles for those parts.
- The five doors whose glass Revit's side meshes to nothing.
- How the parts look in the viewer. That a click on any part selects its element rests on row 7 (each node carries the identity the viewer picks by), not on a click in a browser: the viewer exposes no hook to its scene for a test to click a given part.

## 5. Reproduce

```sh
# rows 1 to 7 on the five files (the scorers come from --ref; on main once this lands)
gh workflow run measure.yml --ref main -f ref=2157c9e0f708b765bb5217024b7a5048990889f3 -f base=main -f nordic=true -f models="core-interior nordic-office-as-built nordic-office-timber-permit nordic-housing-concrete-as-built nordic-housing-timber-as-built" -f scorers="glb_see_through_vs_ifc glb_material_colours_vs_ifc gltf"
# what the writer splits on the 2024 samples
gh workflow run measure.yml --ref main -f ref=2157c9e0f708b765bb5217024b7a5048990889f3 -f base=none -f samples=true -f sample_years="2024 2024" -f models=- -f scorers=none -f probe=probe_2112_part_runs
```
