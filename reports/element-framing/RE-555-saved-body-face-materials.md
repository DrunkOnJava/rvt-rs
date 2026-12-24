# RE-555: each part of a saved body draws in the material its face names, on Revit 2019 and 2020

**Date:** 2026-12-23
**Since then:** [RE-589](RE-589-styles-on-bodies.md) (2026-12-23) does this on every release, and in the IFC too.
**Issues:** #2426.
**Artefacts:** the two private projects of RE-546, not in the repository and not on Measure (paths omitted):
a Revit 2019 architectural model (sha256 `acfb7880ea58c10a9ac49015763ec03e3a7f056e21d4c0e96f25bc985efcc1b9`)
and a Revit 2020 project (sha256 `e3a9fbf31ed2ce9ba9cac903dccd7b43d25ea9e39d3a42b6d2acfcd97bd21240`); each with its
Revit exporter's database (the material name of every mesh primitive and its geometry) as the reference.
**Status:** positive on Revit 2019 and 2020. On the elements both sides have, the GLB's material set and its
area for each material now equal Revit's on 5,898 of 14,243 (2019; 1,811 before) and 513 of 792 (2020; 443
before); on the elements Revit gives more than one material, 3,379 of 3,854 (2019) and 31 of 62 (2020) match
where none did before. The GLB grows by 0.40% and 0.09%. The IFC export is unchanged.

## 1. What the change does

On a Revit 2019 or 2020 file a saved body whose face styles name materials is drawn part by part, each part in
the model material its face's render style names (`IfcModel::part_materials`, `PartRun`), on every kind of
element. It replaces the narrowing of RE-500 and RE-546 for these two releases: the element is no longer limited
to `IFCDOOR`, `IFCWINDOW` or `IFCLIGHTFIXTURE`, and a body is no longer limited to one that is both see-through
and opaque. A part whose style names no material (`-1`, an id no material resolves, or a material whose colour
the model did not read) keeps the element's material, as before; an element whose styles name none keeps one
material. Where every part of a body names the same material the body is one span in that material instead of
the element's own (`order_by_material`, #2112).

`PART_FACE_MATERIAL_REVIT_VERSIONS = &[2019, 2020]` in `saved_meshes.rs` is the release list; on 2024
`PART_STYLE_REVIT_VERSIONS` still reads styles but RE-500's rule is kept. RE-500 measured that on the 2024
measurement files a door's opaque parts name materials Revit's own export does not style that door with (steel
on 66 doors, pine on 11 windows), so "each part in its face's material" is not held there; RE-546 and #2439
established the style names for 2019 and 2020 (§2). RE-546's §3 material-name sets agree on 99.2% (2019) and
99.1% (2020) of the elements both sides have after #2439, and its §6 left per-material areas to this step.

The glTF writer draws one node per material span, each with its own alpha, using the model material's name,
colour and transparency (RE-546, #2439). Only the glTF writer reads `part_materials`. The IFC export is
unchanged: running `rvt-ifc --large-model` on both models with and without the change gives files equal line
for line after their two timestamps (`FILE_NAME`'s date and `IFCOWNERHISTORY`'s creation epoch) are
normalised — 864,031 lines on 2019, 45,891 on 2020.

## 2. Releases

- **2019, 2020:** a saved part's `m_renderStyleId` is a `MaterialElem`; `part_style_materials` reads its name
  through `scan_materials_32` (2019, 2020) and since #2439 each material's name, colour and transparency come
  from the material's own record (RE-547). The name set equals Revit's exported name set on 13,997 of 14,824
  elements on 2019 and 799 of 806 on 2020 before #2439 (RE-546 §3).
- **2024:** RE-500 holds only see-through parts to their style's material; opaque parts keep the element's.
- **Other releases:** no style is read (`PART_STYLE_REVIT_VERSIONS = &[2019, 2020, 2024]`).

## 3. Measured from the GLB against Revit's exporter

Method: `rvt-gltf --saved-meshes --large-model` on each model with the change reverted (a build of `main`
`6121deef`, the tree this PR applies to plus the docs-only #2448) and with it. The GLB is read without a
renderer: for every node that names an ElementId, each triangle of its primitives is placed in the element's
world (the node's matrix) and its area summed by the material name its primitive names; a two-sided face set
counts each undirected triangle once. Revit's side is the exporter database's `mesh_primitives`: each row's
`material_name` and triangulated geometry (`geometry_blob`), the same way. An element is in the comparison when
both sides have it. A material's area is equal at 0.1% relative tolerance.

| | 2019 before | 2019 after | 2020 before | 2020 after |
| --- | ---: | ---: | ---: | ---: |
| elements with geometry both sides | 14,243 | 14,243 | 792 | 792 |
| elements whose every material area equals Revit's | 1,811 (12.7%) | **5,898 (41.4%)** | 443 (55.9%) | **513 (64.8%)** |
| ... of the 3,854 / 62 elements Revit gives more than one material | 0 | **3,379 (87.7%)** | 0 | **31 (50.0%)** |
| (element, material) areas equal, of Revit's pairs | 1,870 / 18,722 (10.0%) | **9,917 (53.0%)** | 456 / 887 (51.4%) | **568 (64.0%)** |
| element total area equal | 12,019 | 12,019 | 577 | 577 |
| material totals over the file equal, of Revit's materials | 1 / 64 | 40 / 64 | 3 / 48 | 17 / 48 |

- No element's total area changed between the two runs (0 of 14,243 and 0 of 792), and no element that matched
  before fails after (0 regressions): on these two files the change moves area between a body's materials only.
  It isn't so on every file (§6).
- Of the 2019 elements Revit gives one material, 1,811 to 2,519 now equal it (the body is one span in that
  material); 2020 443 to 482.
- The file-wide area of the large materials now equals Revit's: e.g. 2019 `Z_水泥砂浆` 0 to 1,137,101 against
  Revit's 1,137,099, `HNT_X` 48 to 669,392 against 823,950; 2020 `艺术地坪` 774 to 12,363 against 12,345,
  `钢筋混凝土` 694 to 12,188 against 12,181.
- What remains is not this writer: leading remaining material-map misses on 2019 are an extra name
  `金属 - 钢 - 345 MPa` (2,583 elements), `Layer c0c0c0` (1,764), `Category IFCBEAM` (1,712) and same-name
  areas off by more than 0.1% (629); on 2020 same-name areas off (194) and `Category IFCBUILDINGELEMENTPROXY`
  (36), `Layer 92928f` (27). Layers, category fallbacks (a style that names no material) and geometry
  differences are outside this change.

## 4. File size and nodes

| | 2019 | 2020 |
| --- | ---: | ---: |
| GLB bytes before | 468,118,948 | 28,853,452 |
| GLB bytes after | 469,969,600 | 28,880,340 |
| change | +1,850,652 (+0.40%) | +26,888 (+0.09%) |
| nodes | 16,200 → 20,273 | 847 → 907 |
| meshes | 15,783 → 19,856 | 820 → 880 |
| materials | 205 → 205 | 324 → 325 |

The extra nodes and meshes are the additional material spans of the bodies that used to be one node.

## 5. Not measured

- Releases other than 2019 and 2020: 2024 keeps RE-500's rule by `PART_FACE_MATERIAL_REVIT_VERSIONS`, and
  earlier and later releases read no style.
- A 2024 file under this change (no style run changes on 2024).
- Any other field of a split element's node (name, transform, extension): only their material index, the
  spans' triangles and the file size were read.
- The two private files are not on Measure.

## 6. On Autodesk's 2019 sample

Checked by the maintainer on `765702ee` against `6121deef`, with a file anyone can download:
`rac_advanced_sample_project.rvt` as saved by Revit 2019 (sha256
`3f6ec9f4650766b84c99c8d36db54b79d35ee3e570016a64461b2859cceff7f8`), and an IFC2X3 export of that sample by
Revit. Both GLBs are written with `--saved-meshes`. 342 of the 5,597 elements are drawn in other materials, the
file grows by 0.19 %, and every material was in the model already.

These are names, not areas. In an IFC2X3 export the one extrusion of a wall, floor or ceiling has one style for all
its faces, so there the names are held to the element's own layers in Revit's export too.

| in Revit's export | elements | the names in the GLB |
| --- | ---: | --- |
| doors 100, windows 24, furniture 76, proxies 10, floors 15 | 225 | exactly Revit's styles |
| lamps | 41 | all among Revit's, which also has one for the light source |
| ceilings 65, floors 3, roof 1 | 69 | the element's own layers, such as a floor's carpet above and its concrete below. Revit's one style is among them on 67; two floors have `Default Floor`, which is none of their layers |
| stair flights | 5 | Revit's two, and the element's own on a part whose style names none |
| walls | 2 | Revit's one on both sides, and `Default Wall` on the top, the underside, the ends and inside the openings |

**Two walls gain surface** (144180 by 1.3 %, 162381 by 1.6 %): the faces inside their door openings. A saved mesh has
its openings already, and `main` cut it at them once more, which took those faces away. A body drawn in parts isn't
cut, so with this change both have the surface of Revit's body. Bodies drawn in one material are still cut twice; that
is a defect of `main`, and its fix is a change of its own.

## 7. Reproduce

```sh
cargo run --profile ci --bin rvt-gltf -- --saved-meshes --large-model -o MODEL.glb MODEL.rvt
```

Read the GLB's JSON and BIN chunks: walk `nodes` whose name ends in the ElementId, transform their mesh
primitive triangles by the node's matrix, count each undirected triangle once (a two-sided face set repeats it
reversed), and group their areas by the primitive's `material.name`. Compare with the exporter database's
`mesh_primitives` rows for that element: `material_name`, and the geometry in `geometry_blob` (zstd) followed by
its triangle area.
