# RE-503: Saved faces with no trim loop, which `native_empty_faces` recognises, never made a scored body wrong

**Date:** 2026-11-29
**Issues:** #2202; follows RE-224 (saved-mesh completeness) and RE-78 (saved display meshes)
**Run:** Measure [46339785579](https://github.com/DrunkOnJava/rvt-rs/actions/runs/46339785579) at `c5abdd13`: `probes/examples/probe_re224_saved_mesh_status.rs` with `tools/re/saved_mesh_status_vs_ifc.py`, `--saved-meshes`, `keep_ifc`, the twelve BIM4LCA models (VTT, CC BY-SA 4.0; Revit 2024), Core Interior, RE1 and puzzbobb's 24 Revit 2025 models.
**Status:** positive on every body it reaches: 73 of 73.

## 1. What the module reads

A saved display mesh is a graph of `Face` records. A face that tessellates gives triangles, and a face that does not counts as an unbounded face. `native_saved_scene` marks an element's saved graphics `partial_saved_graphics` when any face is unbounded or the decoder left a diagnostic (RE-224).

`native_empty_faces::is_observed_empty_trim_face` picks out one exact record shape among the faces that give no triangles:
- a `Face` whose `m_pFirstLoop` is null (no trim loop), with no face regions, no `m_pGFilling` or `m_oBackgroundFilling`, and `m_renderStyleId` -1;
- `m_GInfo.m_flags` `0x8204` and `m_faceFlags_v9` `6`;
- a `Plane` surface with an ordered, finite envelope;
- no edge naming it, except a retired edge that no link record reaches.

Such a face is counted as an empty-trim face (`GraphicsMeshes::empty_trim_faces`) instead of an unbounded one, so on its own it does not make the element partial. Its record stays in the native graph; no surface is made for it.

## 2. How often it matches

Over the run's 42 models, 14 hold such faces: 424 elements with 1,476 faces in all. Every BIM4LCA model holds some. So do RE1 Architecture (1 element) and one Revit 2025 model, `14_Rooms_Stairs_endwithriserOFF` (2 elements). Core Interior and the other 23 Revit 2025 models hold none.

On 156 of the 424 elements, the empty-trim faces are all that separates `decoded_saved_graphics` from `partial_saved_graphics`: the element has no unbounded face and no diagnostic. The other 268 have unbounded faces or diagnostics as well, and are partial either way.

## 3. Against Revit's export

The scorer compares each saved-mesh body rvt-rs writes with Revit's own export of the same element, to 0.001 ft. Each body was joined to its element's empty-trim count, on every model with a scored body that holds such a face:

| Bodies with empty-trim faces | Exact | Not exact |
|---|---:|---:|
| decoded only because they are not counted unbounded | **73** | **0** |
| partial anyway (unbounded faces or a diagnostic) | 64 | 188 |

All 73 of the first row are on the four BIM4LCA housing models (21, 18, 17 and 17). The office models have none. The 188 misses of the second row come with the faults that made those meshes partial; no body whose only gap is empty-trim faces misses.

So the classification holds where it is reached: such a face hides nothing of Revit's body.

## 4. Not covered

- Only bodies the export writes from their saved mesh are scored. On `main`, the saved-mesh pass keeps the record box for a mesh with a decoder diagnostic, so those elements' meshes are not compared here.
- The scorer samples `IfcMember` (300 of the office's 9,669, by the smallest CRC-32 of their Tag), so members beyond the sample are not scored.
- Of the 156 elements decoded thanks to the classification, 73 are scored; the other 83 are not among the scored bodies.
- No export reads `empty_trim_faces` or the scene's status: `ifc::saved_meshes` decides from decoder diagnostics alone. The classification decides only what `native_saved_scene` reports.
- The run's models are Revit 2024 and 2025; no earlier release was measured.

## 5. Reproduce

```bash
gh workflow run measure.yml --ref main -f ref=c5abdd13 -f base=none -f nordic=true -f r2025=true \
  -f keep_ifc=true -f ifc_flags=--saved-meshes \
  -f probe=probe_re224_saved_mesh_status -f probe_scorer=saved_mesh_status_vs_ifc
```

Each model's `probe.txt` gives an element's empty-trim count (its seventh field), and `probe_score.txt` gives each scored body's result (`body <tag> <class> exact=…`). Join them by Tag to get §3's table.
