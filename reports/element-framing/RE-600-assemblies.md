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
- **Storey:** the highest one at or below the bottom of its lowest member, or the lowest storey of all (section 4). Its members are in no storey themselves.

Revit 2018's own export has all three on the lowest storey instead. Two of them stand on the storey above it, and Revit 2024 puts them there. rvt-rs does as the later version does.

## 3. Measured

Against Revit 2024's export of Vitoria:

| | Revit | rvt-rs |
|---|---:|---:|
| assemblies with Revit's GlobalId, name, kind, type and storey | 3 | 3 |
| parts in them | 21 | the same 21 |
| elements on another storey, of 1,317 in both files | | 0, where 19 were |

The 19 were 12 columns that go up through the storeys, and 7 pipes and fittings.

No other project here has an assembly. 53 more files were searched for `AssemblyInstance` records, also for ones that can't be read, and have none: 33 saves of Autodesk's sample projects, the eight BIM4LCA models, Core Interior, Einhoven, RE1's four, Snowdon Towers' five and a contributor's steel truss.

Reading them costs no pass over the file. The one that reads beam systems reads assemblies, and now the model groups as well.

In the full Measure (run [51545548906](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51545548906)) two of 127 exports change. One is this file. The other is `ALD26 Project`, the same building with the works done. It's held out, so only counts were read: it has three assemblies as well, each with Revit's GlobalId and all with the same 21 parts.

## 4. What rests on little

- One project, two categories: structural columns and pipes. An assembly that's named by a category which is part of another, such as a slab edge, gets no family name here, since Revit may write it another way.
- The members are columns, pipes and pipe fittings. The rule takes any element, as Autodesk's open-source exporter does (revit-ifc 24.3.40, `Exporter.cs` and `AssemblyInstanceCache.RegisterElements`). It leaves out what's already part of another element, like a flight of a stair.
- The storey. All three stand on the two lowest of seven, two of them at a storey's height and one 0.1 ft below the lowest. So the nearest storey would fit them as well. That it's the one at or below comes from the exporter's source (`LevelInfoCache.GetLevelIdOfObject`). Its search ends before the topmost storey, so an assembly up there may be placed another way. An element that's on no Level can be on a storey up to 0.33 ft above its bottom (RE-553). The source doesn't do that for an assembly, and no file here can say.
- Its lowest member is the lowest one that rvt-rs writes and knows the bottom of. If there's a lower one, the storey can be another than Revit's.
- The opening that a member cuts and nothing fills isn't put under the assembly. No file here has one.

Where two storeys share the height, the assembly gets none. And one whose copies in several partitions don't say the same isn't written.

## Reproduce

```bash
cargo run --profile ci -p rvt-probes --example probe_export_ifc -- before.rvt before.ifc
python3 tools/re/assemblies_vs_ifc.py before.ifc revit.ifc
cargo run --profile ci -p rvt-probes --example probe_native_records -- model.rvt --class AssemblyInstance
```
