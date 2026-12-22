# RE-509: Revit's body of a railing is its own saved mesh; a railing whose mesh is not drawn is written with no body instead of its record box

**Date:** 2026-12-06
**Issues:** #1635; follows RE-303 (a railing's saved mesh is about half of Revit's body), RE-390 (stair railings aggregated under their stair), RE-397 (the instances of a railing's saved graphics) and RE-460 (`HermiteSurf`)
**Probe and scorers:** `probes/examples/probe_1635_railing_meshes.rs` (each railing's saved mesh and those of the rails it names, §2); `tools/re/railing_meshes_vs_ifc.py` (§2); `tools/re/withheld_railings_vs_ifc.py` (§3)
**Artefacts:** the BIM4LCA office as built and at building permit (`ARK_NordicLCA_Office_Concrete_As-Built.rvt`, sha256 `747120005b4b…`; `..._BuildingPermit.rvt`, `1c12c2058128…`; Revit 2024) with Revit's IFC exports of both; the R2025 `17_Rooms_Stairs_Spiral` (`18040175103a…`) and `13_Rooms_Stairs` with Revit's exports (`research/r2025-models.tsv`); Autodesk's Snowdon Towers Sample Architectural 2025 (`8ac90a85bc3e…`) with Revit 2025's IFC4 export, local only; Autodesk's `rac_advanced_sample_project` saved by Revit 2019 (`3f6ec9f46507…`), which has no Revit export.

**Status:** positive. On `main` (`a408cb34`) 40 of the office's 41 railings are drawn from their saved mesh, and on 35 of them that mesh's volume is within 1% of Revit's body; adding the meshes of the rails a railing names doubles a stair railing's volume, so Revit's body is the railing's own mesh, which already places its rails (§2). The railings whose mesh is not drawn were still written as their record box, at 0.04% to 3.5% fill; they are now written with no body, so each stair that holds one is 79% to 89% of Revit's volume instead of 66 to 277 times it (§3), except where another part of the stair is a box. No other element changes (§4).

## 1. The question

#1635 asks that a railing's body be Revit's, or that a railing write no body where its saved mesh is not whole, and leaves open which: RE-303 §3 did not say why a railing's saved mesh lacked parts of Revit's body. Since then RE-397 read the instances a railing's saved graphics place (its rails, its balusters), and the issue's last count (2026-11-15) left 3 railings as boxes on the files with a Revit export, all for `partial: unsupported surface HermiteSurf`.

A railing names its rails: `BaseRailing.m_continuousRailIds` is a list of `{first, second}` whose `second` is the ElementId of a `TopRail` or `HandRail`, elements of their own with saved graphics of their own (office as built: 41 `BaseRailing`, 13 `TopRail`, 22 `HandRail`). Revit's export writes 41 `IfcRailing`s and no product for a rail. So the question this report answers first: is Revit's railing body its own mesh, or its mesh with its rails'?

## 2. Revit's body is the railing's own mesh

`probe_1635_railing_meshes MODEL.rvt` reads each `BaseRailing`'s rails from `m_continuousRailIds`, extracts the saved scene of the railings and rails (`native_saved_scene::extract`), and prints for each its status, the kinds of its diagnostics and its triangles in document feet. `railing_meshes_vs_ifc.py` sums volumes and areas and pairs them by Tag with Revit's bodies. Office as built:

| railings | count | own mesh / Revit's volume | own mesh with its rails' / Revit's volume |
|---|---:|---|---|
| all paired | 41 | median 1.005; 35 within 1% | — |
| naming at least one rail | 35 | 32 within 1% | 1.42 to 1.99, median 1.99 |
| `KJO-1` stair railings | 22 | 1.004 to 1.007 | 1.98 to 1.99 |
| `KAI-4` | 10 | 1.000 to 1.001 | 1.57 to 1.62 |

Adding the rails' meshes counts the rails twice: the railing's saved graphics already place them as instances (RE-397). The six that differ by more than 1% on their own mesh are `KAI-3` (2, 1.195 and 1.198), `KAI-5` (3: 1.184, 0.980, 0.980) and `KAI-6` (0.602, the one whose mesh is partial, below). `main` already draws the first five from their meshes, with bounding boxes within 0.1 ft of Revit's (#1635, 2026-11-15); why they differ in volume is not studied here.

So a railing's body is its own mesh, where it is whole. Nothing is left to add from the rails.

## 3. Where the mesh is not drawn

A railing whose mesh is partial keeps its record box: the box around its whole path and height, holding almost none of it. `main` writes these railings so on the files measured:

| file | railing | why the mesh is not drawn | box, ft³ | Revit's body, ft³ | fill |
|---|---|---|---:|---:|---:|
| office, as built and at permit | 3076853 `KAI-6` | partial: unsupported surface HermiteSurf | 905.85 | 1.236 | 0.14% |
| `17_Rooms_Stairs_Spiral` | 13680 | the same | 666.24 | 1.563 | 0.23% |
| `17_Rooms_Stairs_Spiral` | 13684 | the same | 15.17 | 0.523 | 3.45% |
| Snowdon Architectural | 1208950 `Pipe-Spiral` | the same | 449.75 | 0.732 | 0.16% |
| Snowdon Architectural | 1211585 `Pipe-Spiral` | the same | 540.83 | 0.903 | 0.17% |
| Snowdon Architectural | 1240640 `Glass Panel - Bottom Fill` | partial: unsupported surface HermiteSurf | 8,369.30 | 6.762 | 0.08% |
| Snowdon Architectural | 2153179 `Road Striping` | partial: shared curved edge leaves adjacent plane | 689.91 | 0.243 | 0.04% |
| Snowdon Architectural | 2153689 `Road Striping` | the same | 146.98 | 0.327 | 0.22% |

The issue's census of 109 railing boxes over 11 models in Measure gave a median fill of 0.001; these fit it. Reading `HermiteSurf` faces (RE-460, behind `RVT_2085_HERMITE_RECOVERY`) does not give Revit's body either: RE-460 §7 draws the office railing at 1.24 times Revit's volume and the spiral's at 1.03 and 1.06, with Revit's vertices up to 0.128 ft from every face drawn, because Revit's body holds geometry the symbol's faces do not.

`saved_meshes::withhold_railing_boxes` runs after the saved-mesh pass (and where no pass ran): every `IfcRailing` still drawn as its record box loses its body. It keeps its placement, storey, stair, type and properties and its `SavedMeshRefusal`, which says why the mesh was not drawn; its `BodySource` is `none_railing_record_box_withheld`. A railing of a release whose saved graphics are not read (2022 and earlier) has no body for the same reason, with `SavedMeshRefusal` `not_offered: release_outside_2023_to_2027`: the 22 railings of the 2019 `rac_advanced_sample_project`. None has a Revit export here; the issue's census over Measure's 11 models is the measure for them.

A stair's volume is the sum of its parts since #1626, so it carried the boxes. `withheld_railings_vs_ifc.py` before (`main`), after, and Revit's:

| file | stair | before, ft³ | after | Revit's |
|---|---|---:|---:|---:|
| office, as built and at permit | 3057027 | 911.85 | 6.00 | 7.24 |
| Snowdon Architectural | 1207539 | 455.74 | 5.99 | 6.71 |
| Snowdon Architectural | 1211584 | 548.20 | 7.37 | 8.26 |
| Snowdon Architectural | 1240635 | 8,393.20 | 23.90 | 30.30 |
| `17_Rooms_Stairs_Spiral` | 13535 | 1,365.10 | 683.69 | 58.88 |

The spiral stair keeps its flight's record box (`partial: unsupported parametric profile curve GCylindricalHelix`, 683.69 ft³), which this does not change. The stairs are below Revit's by what the railing's body held.

## 4. Nothing else changes

Each product of the exports of `main` and of this change, paired by GlobalId and compared by class, name, Tag, representation and every property and quantity: the office as built, 13,686 products, 1 differs; the office at permit, 1 of 13,714; `17_Rooms_Stairs_Spiral`, 2 of 35; `13_Rooms_Stairs`, 0 of 37; Snowdon Architectural, 5 of 6,963; `rac_advanced_sample_project` 2019, 22 of 5,776. Each is an `IfcRailing` that has lost its body and whose `BodySource` changed, and nothing else differs. The export's `exported.body_sources` counts the new value, `exported.bounding_box_bodies` no longer counts these railings, and `exported.saved_mesh_refusals` still says why their mesh was not drawn.

## 5. What is not done

- **A body for the railings left with none.** Their meshes need `HermiteSurf` and curved shared edges read as Revit draws them (RE-460 §7), or a railing rebuilt from its type and path; neither is done.
- **Railings of Revit 2022 and earlier** have no body at all now: no saved-mesh pass reads their releases.
- **The five office railings whose own mesh differs from Revit's by 2% to 20%** keep their mesh.

## 6. Reproduce

```bash
cargo build --profile ci -p rvt-probes --example probe_1635_railing_meshes
target/ci/examples/probe_1635_railing_meshes OFFICE.rvt > office.jsonl
python3 -I tools/re/railing_meshes_vs_ifc.py office.jsonl OFFICE_Revit.ifc
rvt-ifc MODEL.rvt -o after.ifc     # and with main's rvt-ifc, -o before.ifc
python3 -I tools/re/withheld_railings_vs_ifc.py before.ifc after.ifc MODEL_Revit.ifc
```

IfcOpenShell 0.9.0.post1, as `tools/ci/requirements-ifc.txt` pins.

## 7. Sources

The changes in this report are based on public byte observations of the files above and on Revit's own IFC exports of them (CLEANROOM.md sources 1 and 5). No Autodesk SDK source, ODA SDK source, leaked documentation, NDA material or decompiled Revit code was used, and no code was copied or translated from another implementation.
