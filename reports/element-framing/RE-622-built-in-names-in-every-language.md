# RE-622: what Revit calls its built-in families, in each of its languages

**Date:** 2026-12-25
**Issues:** #2339, #1829 (HWT-25's 102 names); follows RE-123 (the first names in Brazilian Portuguese), RE-457 (foundation slabs), RE-599 (model groups) and RE-600 (assemblies)
**Artefacts:** Autodesk's `rst_basic` samples of 2022, 2025, 2026 and 2027 and Snowdon Towers Architectural of 2024 (local only); the BIM4LCA office terrain (Revit 2024, CC BY-SA 4.0); BIM-Speed's Vitoria `ALD26 Before`, a building saved by a Spanish Revit 2018 (CC BY 4.0); the rooms, furniture and links of `corpus/original-*`, saved by a Chinese Revit 2020
**Reference exports:** Vitoria's own IFC2X3 export (Revit 2018, in Spanish; CC BY 4.0) and one of `rst_basic` 2025 by Revit 2025 in Spanish (local only); the exports beside the files in `corpus/`; those of the BIM4LCA models, and of Snowdon Towers Structural and `rac_basic` (both local only)
**Status:** positive for all twelve languages besides English

## 1. The question

Revit names an element after its family and type, `Basic Wall:Interior:12345`. A loaded family's name is in the file. A built-in family's isn't: Revit gives it in the language it runs in, and the file says which that was when it was last saved (RE-123). rvt-rs knew three such names in Brazilian Portuguese and 17 in Chinese, from projects people reported on, and wrote English ones for everything else.

HWT-25 found the gap on a Spanish project (#1829): 88 footings and 14 slabs whose names aren't Revit's. A held-out project had it too (#2339).

## 2. Asking Revit

Autodesk's Design Automation runs Revit in a language of choice (`/l ESP` on its command line). An add-in of ours opens a model there and lists each type that no loaded family brings, with its family's name, and then the names of elements. It also makes a group and some assemblies, to see what Revit calls them. Nothing is saved.

| Revit | model | languages |
|---|---|---|
| 2024 (24.3.60) | `rst_basic` 2022, Snowdon Towers Architectural 2024 | 13 |
| 2025 (25.5.20) | `rst_basic` 2025, the BIM4LCA office terrain | 13 |
| 2026 (26.5.0) | `rst_basic` 2026 | 13 |
| 2027 (27.2.0) | `rst_basic` 2027 | 13 |

The families that all four releases list, 36 of them, give 1,728 names in the twelve languages, and the 55 categories 2,640. Eleven changed from one release to another, such as `Cristalera inclinada`, sloped glazing in Spanish, to `Acristalamiento inclinado` from 2027. The table has both, each for its releases. Before 2024 a name is taken to be that of 2024.

All 20 names that were known from people's own projects are among them, word for word.

An export has these names in the language of the Revit that makes it. rvt-rs has only the file, and takes that of the Revit that last saved it.

## 3. More than families

These words are in the file's language too:

| in English | where | in Spanish |
|---|---|---|
| `Stair` | `Assembled Stair:Stair:513254`, and its flights and landings | `Escalera` |
| `Shape` | `Rebar Bar:Structural Rebar 1 : Shape T1:1372293` | `Forma` |
| `Model Group`, `(members excluded)` | an `IfcGroup` | `Grupo de modelo`, `(elementos excluidos)` |
| `Walls Assembly` | an assembly, by the category that names it | `Montaje Muros` |
| `Sub-Division` | a part of a toposolid, and its `Reference` | `Subdivisión` |
| `Level` | a storey's `ObjectType` | `Nivel` |

`Run 1`, `Landing 1` and `Stringer 1` stay English: the exporter adds those.

## 4. Names that were wrong in English

- **Foundation slabs.** RE-457 gave a floor of the Structural Foundations category the family `Floor`, "as Revit names a floor". Revit's exports name the 4 of Snowdon Towers Structural and the one of `rac_basic` `Foundation Slab`, and its API has a family of that name for the types of the category. All 5 are named so now.
- **Gutters** had no type and were named `Gutter-1567789`. Their record, a `SweepHost`, names a `GutterAttr` in `m_typeId`, whose name is the type's. The 3 of each BIM4LCA house are `Gutter:HLV-1.125:1567789` in Revit's export.

## 5. A storey's `ObjectType`

Revit's exports give each storey its Level's type, `Level:8mm Head`, which rvt-rs reads for `Pset_BuildingStoreyCommon.Reference` (RE-275) and didn't write there. It does now, up to Revit 2025. Revit writes none from 2026 on, as for elements (#1472).

The first exporter of Revit 2019 (19.0.0.405), whose exports are beside the walls and storeys in `corpus/`, writes none either, and nor does the export of BIMcollab's Revit 2015 structure. In February 2019 Autodesk's open-source exporter began to give every object without one its family and type (revit-ifc `bd8b9066`, `IFCInstanceExporter.SetObject`), and each later export here up to 26.2 has it, that of 18.4 included. So rvt-rs writes it on a 2019 file too, as it does a wall's.

## 6. Measured

The names of elements that are in both files, by ElementId, before and now:

| | equal before | equal now | different now |
|---|---:|---:|---:|
| Vitoria (Spanish, Revit 2018) | 771 | 1,317 | 0 |
| BIM4LCA house, concrete, as built | 1,428 | 1,431 | 3 |
| `rac_basic` 2024 | 452 | 453 | 0 |
| Snowdon Towers Structural 2024 | 1,293 | 1,297 | 149 |

The 3 are later copies of a multistory element, to whose name Revit adds `:2`. The 149 are rebar sets that Revit's 26.5 exporter writes as one element each, where rvt-rs writes each bar.

Vitoria's model groups, its element types and its seven storeys have Revit's names and types too, all but the type of its gutters, which rvt-rs names as it names other types.

In the Spanish export of `rst_basic` 2025, a file saved in English, 384 elements that rvt-rs writes have a built-in family. Put through the table, all 384 names are the export's.

[Measure 51737536944](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51737536944) counts the names of elements and storeys on every model with an export of Revit's. None that was Revit's before is lost. On the models that nobody has looked at while this was made, and whose names changed:

| | names equal before | now | of | `ObjectType` equal before | now |
|---|---:|---:|---:|---:|---:|
| Warmond, Revit 2021 | 258 | 539 | 539 | 250 | 539 |
| Vitoria, after its renovation, Revit 2018 | 783 | 1,450 | 1,451 | 776 | 1,451 |
| BIM Whale's advanced project, Revit 2021 | 1,702 | 1,702 | 1,716 | 1,703 | 1,713 |
| Frigento, Revit 2020 | 154 | 154 | 155 | 150 | 154 |

The storeys' `ObjectType` is Revit's on every model but BIMcollab's (§5), where five have one that the export lacks.

On one held-out project, Gdynia (Revit 2021), 139 elements and storeys still differ. Its file was last saved by an English Revit, and its export was made by a Polish one: each of the 139 has the same family there, by the Polish name in Revit's list. `names_vs_ifc.py` counts such pairs of languages.

`tests/names_in_the_files_language.rs` holds the walls and the storey of a Chinese project to Revit's names.

## 7. Left as they were

- `--revit-property-sets` writes Revit's own sets and parameters (RE-210) by their English names. A Spanish Revit has `Cotas` for `Dimensions` and `Longitud` for `Length`.
- A category that's part of another, such as `Walls: Wall Sweeps`, names no assembly here.
- Fabric sheets and areas have rows of their own in Revit's lists. rvt-rs doesn't write those elements, so they aren't in the table.

## 8. Reproduce

```bash
python3 tools/re/names_vs_ifc.py ours.ifc revit.ifc
```

The table is `src/built_in_names.rs`.
