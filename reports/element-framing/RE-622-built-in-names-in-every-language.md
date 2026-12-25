# RE-622: what Revit calls its built-in families, in each of its languages

**Date:** 2026-12-25
**Issues:** #1829 (HWT-25's 102 names); follows RE-123 (the first names in Brazilian Portuguese), RE-457 (foundation slabs), RE-599 (model groups) and RE-600 (assemblies)
**Artefacts:** Autodesk's `rst_basic` samples of 2022, 2025 and 2027; the BIM4LCA office terrain (Revit 2024, CC BY-SA 4.0); Vitoria, a house saved by a Spanish Revit 2019
**Reference exports:** Vitoria's own IFC2X3 export (Revit 2019, in Spanish) and one of `rst_basic` 2025 by Revit 2025 in Spanish, both local only; the exports of the BIM4LCA models, of Snowdon Towers Structural and of `rac_basic`
**Status:** positive for all twelve languages besides English

## 1. The question

Revit names an element after its family and type, `Basic Wall:Interior:12345`. A loaded family's name is in the file. A built-in family's isn't: Revit gives it in the language it runs in, and the file says which that was when it was last saved (RE-123). rvt-rs knew three such names in Brazilian Portuguese and 17 in Chinese, from projects people reported on, and wrote English ones for everything else.

HWT-25 found the gap on a Spanish project (#1829): 88 wall foundations and 14 foundation slabs whose names aren't Revit's.

## 2. Asking Revit

Autodesk's Design Automation runs Revit in a language of choice (`/l ESP` on its command line). An add-in of ours opens a model there and lists each type that no loaded family brings, with its family's name, and then the names of elements. It also makes a group and some assemblies, to see what Revit calls them. Nothing is saved.

| Revit | model | languages |
|---|---|---|
| 2025 (25.5.20) | `rst_basic` 2025, the BIM4LCA office terrain, Vitoria | 13 |
| 2024 (24.3.60) | `rst_basic` 2022 | 13 |
| 2027 (27.x) | `rst_basic` 2027 | 13 |

YEARSRESULT

All 20 names that were known from people's projects, which Revit 2014 to 2025 saved, are among them, word for word.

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

## 6. Measured

RESULTS

## 7. Left as they were

- `--revit-property-sets` writes Revit's own sets and parameters (RE-210) by their English names. A Spanish Revit has `Cotas` for `Dimensions` and `Longitud` for `Length`.
- A category that's part of another, such as `Walls: Wall Sweeps`, names no assembly here.
- Fabric sheets and areas have rows of their own in Revit's lists. rvt-rs doesn't write those elements, so they aren't in the table.

## 8. Reproduce

```bash
python3 tools/re/names_vs_ifc.py ours.ifc revit.ifc
```

The table is `src/built_in_names.rs`.
