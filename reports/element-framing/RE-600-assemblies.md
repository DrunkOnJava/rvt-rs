# RE-600: assemblies

**Date:** 2026-12-24
**Issue:** #1444; follows RE-537 (beam systems and trusses), RE-553 (elements on no Level) and RE-599 (model groups)
**File:** BIM-Speed's Vitoria `ALD26 Before` from Revit 2018 (CC BY 4.0), with its own IFC2X3 export and one that Revit 2024 made of it in Autodesk's cloud (local only)
**Reader:** `src/research/native_assemblies.rs`; `src/research/partition_schema_mvp/assemblies.rs` writes them
**Status:** Positive on one project: Vitoria's three assemblies are as Revit 2024 writes them. Exported by default

## 1. What the file stores

An assembly is any elements that a user put together. It's an `AssemblyInstance` record:

- `ElementIdIndexPairSet.m_data` lists its members, as a group's record does (RE-599).
- `m_namingCategoryId` is the category it's named by, one of its members'.

It doesn't name its type. That's in the file's one `AssemblyTracker`, whose `m_mapTypeInsts` lists the instances of each `AssemblyType`. The type's name is in its `SymbolInfo.m_name`.

## 2. What Revit writes

An `IfcElementAssembly` with no body, and its members under it through one `IfcRelAggregates`:

- **Name:** `<category> Assembly:<type>:<ElementId>`, such as `Structural Columns Assembly:Pilares estructurales 001:737286`. The first part is the family's name, which the file doesn't have. It's in the language of the Revit that exports, and rvt-rs writes the English one.
- **Kind:** `NOTDEFINED`, both for the place it was put together and for the assembly.
- **Type:** an `IfcElementAssemblyType` that's named after the type alone. A beam system and a truss have none (RE-537).
- **Storey:** the one at or below the bottom of its lowest member, 0.33 ft of reach included. That's the rule of RE-553 for an element that's on no Level. Its members are in no storey themselves.

Revit 2018's own export has all three on the lowest storey instead. Two of them stand on the storey above it, and Revit 2024 puts them there. rvt-rs does as the later version does.

## 3. Measured

Against Revit 2024's export of Vitoria:

| | Revit | rvt-rs |
|---|---:|---:|
| assemblies with Revit's GlobalId, name, kind, type and storey | 3 | 3 |
| parts in them | 21 | the same 21 |
| elements on another storey, of 1,317 in both files | | 0, where 19 were |

The 19 were 12 columns that go up through the storeys, and 7 pipes and fittings.

Autodesk's 33 sample projects at hand, Core Interior, RE1, Snowdon Towers and the BIM4LCA projects have no assembly.

Reading them costs no pass over the file. The one that reads beam systems reads assemblies, and now the model groups as well.

ASSEMBLYMEASURE

## 4. What rests on little

- One project, two categories: structural columns and pipes. An assembly that's named by a category which is part of another, such as a slab edge, gets no family name here, since Revit may write it another way.
- The members are columns, pipes and pipe fittings. The rule takes any element, as Autodesk's open-source exporter does (revit-ifc 24.3.40, `Exporter.cs` and `AssemblyInstanceCache.RegisterElements`). It leaves out what's already part of another element, like a flight of a stair.
- The opening that a member cuts and nothing fills isn't put under the assembly. No file here has one.

## Reproduce

```bash
cargo run --profile ci -p rvt-probes --example probe_export_ifc -- before.rvt before.ifc
python3 tools/re/assemblies_vs_ifc.py before.ifc revit.ifc
```
