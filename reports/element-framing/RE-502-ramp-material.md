# RE-502: A ramp's material is its type's parameter -1008308, which Revit's export associates with the ramp or its flight

**Date:** 2026-11-29
**Issues:** #2186 (RE-499, RE-501).
**Artefacts:**
- The twelve BIM4LCA models (VTT, CC BY-SA 4.0; Revit 2024), each with Revit's own IFC4 export, on Measure (rows of `research/bim4lca-models.tsv`).
- Autodesk's Snowdon Towers Architectural 2024 sample and its Revit IFC4 export (local only, `_corpus_candidates/snowdon/`).

**Status:** positive on all 22 ramp flights whose material Revit's export writes: 20 on the BIM4LCA models, 2 on Snowdon. The writer's figures are in §4.

## 1. What Revit's export writes

Each `IfcRampFlight` Revit's export writes under a container ramp (RE-499) is associated with one material. Each plain `IfcRamp`, a ramp with no flight, is associated with one material too: four on each office model and one on each office terrain model. `tools/re/element_materials_vs_ifc.py` pairs elements by Tag, and a flight shares its ramp's Tag, so until this change it set the flights aside as "not compared". The scorer now also pairs an element of another entity than its Tag's first element by Tag and entity, and lists each such pair's material names.

## 2. Where a ramp holds its material

A ramp's own record (`Ramp`) holds no ElementId parameter: its `m_pParamValueSetElementId` is null. Its type is the record its `m_rampAttrId` names, of class `RampAttributes`, whose `ParamValueSetElementId` holds built-in parameter -1008308: a `MaterialElem`'s ElementId, or -1 where the type sets none (`probe_2186_ramp_type_material`, Measure run [46312614651](https://github.com/DrunkOnJava/rvt-rs/actions/runs/46312614651) at `1f26a5af`):

- Snowdon: the wood ramp 1501264's type 1565036 names 18959, `Oak Flooring`; the ramp 832422's type 9955 holds -1.
- BIM4LCA: the housing types name `M21.30 Paikallavalubetonit`, or `M15.10 Asfalttipäällysteet, määrittelemätön` on the terrain models; the office types name `Luonnosmateriaali - yleinen`; the office terrain types hold -1.

## 3. The rule, against Revit's export

Each flight's Revit material, read with the scorer's new listing (Measure run [46328472904](https://github.com/DrunkOnJava/rvt-rs/actions/runs/46328472904), and the local Snowdon export), against its ramp type's -1008308. Rows written before the run was read:

1. A type that names a material: the flight carries that material. **10 of 10**: 4 housing flights `M21.30 Paikallavalubetonit`, 2 `M15.10 Asfalttipäällysteet, määrittelemätön`, 4 office flights `Luonnosmateriaali - yleinen`; and Snowdon's wood ramp flight `Oak Flooring`.
2. A type that holds -1: the flight carries `<Unnamed>`. **10 of 10** on the office terrain models, and Snowdon's 832422.

rvt-rs wrote no material on any of them.

## 4. Measured

The export gives each `Ramp` element its type's material (`partition_schema_mvp::stairs::attach_ramp_materials`, through `TYPE_MATERIAL_FIELD`), or `<Unnamed>` for -1, and a container ramp's flight takes the ramp's materials with its body (`ifc::ramp_flights::attach`). A material whose name was not read gives nothing.

Measure [46330203243](https://github.com/DrunkOnJava/rvt-rs/actions/runs/46330203243) at `374aa19d` against `main`, with `nordic`, `r2025`, `samples` and `holdout`: FIGURES

## 5. Reproduce

```bash
gh workflow run measure.yml --ref main -f ref=1f26a5af -f base=none -f samples=true -f sample_years="2024" -f nordic=true \
  -f probe=probe_2186_ramp_type_material -f probe_scorer=- -f scorers=none
gh workflow run measure.yml --ref measure/2186-flight-materials -f ref=<main> -f base=none -f nordic=true -f scorers="element_materials_vs_ifc"
```

## 6. Not covered

- Snowdon's flights cannot be scored on Measure, whose models do not include Snowdon's Revit export; they were read against the local export only.
- Ramps of other releases are not read (RE-499: Revit 2024 only).
- No held-out model holds a ramp this reaches (RE-499).
