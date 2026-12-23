# RE-577: a component that depends on the view is no gap on older saves either

**Date:** 2026-12-23
**Issues:** #1158 (Revit 2015 to 2022: bodies from saved graphics); follows RE-224 (which diagnostics leave a mesh whole) and RE-342 (saved graphics before Revit 2023)
**Artefacts:** Autodesk's `rst_basic` saved by Revit 2016, 2019 and 2022, `rac_basic` by 2018 and `rac_advanced` by 2019 (pinned in `research/autodesk-sample-projects.tsv`), each against Revit's own IFC4 export of a later save of the same project: 2024 for the first two, 2026 for the last (local only)
**Status:** Positive. 38 of the 38 slabs that kept their record's box for this reason are Revit's body from their mesh, and 15 chairs are within 0.005 ft and 0.3 % of it.

## 1. The reason

A family's saved graphics can name a component whose visibility depends on its owner and the view (`GComponentRef`). rvt-rs doesn't read that condition, so it leaves the component out and notes `surface-bearing component requires qualified owner/view visibility`. RE-224 found that the mesh is whole without it, on 21 of 21 bodies of RE1 Electrical, and since then such a mesh is used on Revit 2023 to 2027. On older files it wasn't measured, so every such element kept its record's box.

It's the most frequent reason there that isn't a missing mesh: 9 elements of `rst_basic`, 11 of `rac_basic` 2018 and 15 of `rac_advanced` 2019.

## 2. Held to Revit's exports

| save | elements | before | from the mesh |
|---|---|---|---|
| `rst_basic` 2016, 2019 and 2022, each | 9 pile caps | 19.7 ft too deep, 21 times Revit's volume | Revit's extents and volume, 9 of 9 |
| `rac_basic` 2018 | 11 pile caps | the same | 11 of 11 |
| `rac_advanced` 2019 | 15 chairs | 42 times Revit's volume | within 0.005 ft and 0.3 %, 15 of 15 |

The chairs are held to a save seven years younger. Whether the 0.3 % is the project's or the mesh's isn't known.

## 3. What rvt-rs does

On Revit 2015 to 2022 a mesh with this note alone is whole, as on later releases. The other one that later releases tolerate, a nested detail family's filter, still leaves a mesh partial there. None of these files has it.

It lands with saved bodies as the default on those releases (#1158). The base of Measure run [51397914687](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51397914687) and the head of [51413828999](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51413828999) measure both together, with the corner repair of RE-579: on seven held-out projects of Revit 2018 to 2022 right bodies go from 885 to 1,953 of 4,017, where `--saved-meshes` gave 1,813 before this.

## Reproduce

```bash
cargo run --release -p rvt-probes --example probe_export_ifc -- model.rvt rvt-rs.ifc
python3 tools/re/mesh_bodies_vs_ifc.py rvt-rs.ifc revit.ifc
```
