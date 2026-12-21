# RE-512: a family instance of the Structural Foundations category is an `IfcSlab` `BASESLAB`, and a wall foundation an `IfcFooting` `STRIP_FOOTING`

**Date:** 2026-12-06
**Issues:** #2281; follows RE-457 (a floor of the category as `IfcSlab` `BASESLAB`, #1841) and RE-76 (the class an element's record names)
**Artefacts:** Autodesk's `rst_basic` sample, saves of 2015 to 2027, and Snowdon Towers' structural sample (2024), as `research/autodesk-sample-projects.tsv` pins them. The oracle is the three Revit IFC4 exports #2281 reads, made on Autodesk's cloud engines and kept locally by the maintainer: `rst_basic`'s 2024 save by Revit 2024 (24.3) and by Revit 2026 (26.5.0.14), and Snowdon Towers Structural by Revit 2026 (26.5.0.14). This report uses the issue's counts of them; it pairs nothing by Tag itself.

**Status:** positive, by the issue's counts. On a save whose records name their class (2024 to 2027), every family instance of the category is written as `IfcSlab` with `BASESLAB` (32 on `rst_basic`, 77 on Snowdon Towers Structural) and every wall foundation as `IfcFooting` with `STRIP_FOOTING` (4 and 9), the classes and predefined types the three exports give them. Nothing else of these elements changes but the two slab properties their new class writes, and no other element of 376 local files changes (§3). Saves of 2015 to 2023 are as before. No isolated pad footing is in any export read, and the rule writes one as a slab too (§4).

## 1. Before

`category_map` mapped the category `StructuralFoundation` to `IfcFooting` with no `PredefinedType`, and RE-457 took a floor of the category out of it, as `FOUNDATION_SLAB`. A family instance and a wall foundation (`ContFooting`) stayed `IfcFooting`, because no Revit export then held had a footing of any kind.

## 2. The exports, as #2281 reads them

| Kind | `RevitClass` (RE-76) | Revit's three exports | rvt-rs before |
|---|---|---|---|
| Family instance: `rst_basic`'s 17 steel pipe piles and 15 pile caps; Snowdon Towers Structural's 64 round foundations and 13 pile caps | `FamilyInstance` | `IfcSlab` `BASESLAB`, all 109 | `IfcFooting`, none |
| Wall foundation: 4 on `rst_basic`, 9 on Snowdon Towers Structural | `ContFooting` | `IfcFooting` `STRIP_FOOTING`, all 13 | `IfcFooting`, none |
| Floor of the category: Snowdon Towers Structural's 4 | `Floor` | `IfcSlab` `BASESLAB` | the same (RE-457) |

Revit 2024's and Revit 2026's exports of `rst_basic`'s 2024 save agree on every one of its 36. Autodesk's exporter source (revit-ifc, CLEANROOM.md source 5, cited and not quoted) sends only a `WallFoundation` to `FootingExporter` in `Exporter.cs`; any other element's class comes from Revit's export class table, which is not in that source, and the exports show the category's family instances as `IfcSlab` `BASESLAB`.

## 3. The rule, and what it moves

`category_map::lookup_for_record` maps an element of the category whose record names the class `FamilyInstance` to `FOUNDATION_SLAB`, as a `Floor` already was, and one that names `ContFooting` to the new `FOUNDATION_STRIP_FOOTING` (`IfcFooting`, `STRIP_FOOTING`). An element whose record names no class keeps the category's `IfcFooting`.

The records of a save of 2015 to 2023 name no class (RE-76 reads the class tag of the 2024 to 2027 records), so `rst_basic`'s saves of those releases write their 36 as before. Revit's export of an older save is not measured.

Every Revit file of 2015 to 2027 held locally, 376 distinct files (Autodesk's samples of each release, the Revit 2025 models, the BIM4LCA models and others), was exported by `main` (`09de17c6`) and by this change, and the two compared with the header's time lines left out. 363 are byte for byte the same, in export and diagnostics. The 13 that differ were paired product by product by GlobalId and compared by class, Name, Tag, representation and every property and quantity. On every one, the products that differ are exactly its Structural Foundations family instances and wall foundations, and nothing else moves:

| file | family instances, now `IfcSlab` | wall foundations, now `STRIP_FOOTING` | Revit export |
|---|---:|---:|---|
| `rst_basic` 2024, 2027 | 32 | 4 | the 2024 save (#2281) |
| Snowdon Towers Structural 2024 (two copies) | 77 | 9 | #2281 |
| `rac_basic` 2024 to 2027 (2025 in two copies) | 22 | 0 | none |
| `rst_advanced` 2027 | 294 | 0 | none |
| two other local models, Revit 2025 | 109 and 2 | 0 | none |

`rac_basic`'s 22 move on each of its saves of 2024 to 2027, so the 2025 save the same-project gate holds a 2026 or 2027 save to moves with them. `rst_advanced` was read on its 2027 save only; its records of 2024 to 2026 name their class too, so its saves of those releases move the same way. The 109 of the first local model include types named like pad footings and bored piles (`F1` to `F51A`, `φ800` to `φ1100`), the case §4 leaves unmeasured.

On the files #2281 measured:

- `rst_basic` 2024: of 457 products, 32 differ. Each is a pile or pile cap that goes from `IfcFooting` to `IfcSlab`, gains `BASESLAB` and an `IfcSlabType` with `BASESLAB` in place of its `IfcFootingType` `NOTDEFINED`, and gains `Pset_SlabCommon`'s `Reference` (its type's name) and `IsExternal` (`False`). Its body, placement, storey and every other property are unchanged. The 4 wall foundations gain `STRIP_FOOTING` and nothing else.
- `rst_basic` 2027: the same, except that a 2027 save writes a slab's `BASESLAB` on its type alone (RE-457, #1692), as Revit's export of a 2027 save writes it on the category's floors. The wall foundations keep `STRIP_FOOTING` on the occurrence: `IfcFooting` is not among the classes whose occurrence a 2027 save leaves without one, and no 2027 export of a footing is measured.
- Snowdon Towers Structural: 77 and 9, the same way.

## 4. Not settled

- **An isolated pad footing.** None is in the three exports. The rule writes every family instance of the category as a slab, as the exporter's source reads; a pad footing family would be written so too, and that is not measured.
- **The CHL model (#1829).** Its footings matched Revit's export as `IfcFooting`; what kind they are is not read here. If any is a family instance, Revit's exporters disagree with the exports above, and this rule would move it.
- **A family's own export class.** A family can set "Export to IFC As". Where an element carries a value rvt-rs recognises, it is still applied over the class mapping (#212); these samples' families are not read for one here.
- **None of the three exports is a desktop export.**
- **Saves of 2015 to 2023**, whose records name no class.

## 5. Reproduce

```bash
cargo build --profile ci --bin rvt-ifc
rvt-ifc rst_basic_sample_project.rvt -o rst.ifc     # and with main's rvt-ifc, -o rst.main.ifc
```

Every Structural Foundations element of `rst.ifc` by class, `PredefinedType`, `RevitClass` and type object gives §2's counts; the two exports differ in the products §3 lists and nowhere else.

## 6. Sources

The changes in this report are based on public byte observations of Autodesk's sample files and on the counts of Revit's own IFC exports of them that #2281 reports (CLEANROOM.md sources 1 and 5). Autodesk's open-source exporter is cited for which exporter writes a footing, not quoted. No Autodesk SDK source, ODA SDK source, leaked documentation, NDA material or decompiled Revit code was used, and no code was copied or translated from another implementation.
