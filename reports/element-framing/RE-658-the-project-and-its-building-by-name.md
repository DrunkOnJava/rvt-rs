# RE-658: the project, its site and its building are named by the project's information

**Date:** 2026-12-25
**Issues:** #35 (values as in Revit's export), #1158 (what files from before Revit 2024 still lack)
**Follows:** RE-277 §2 (the building's `Reference`), RE-622 (built-in names in every language), RE-643 (the ground in the `IfcSite`)
**Files:** 27 pairs of a file and Revit's own export of it. Public: Core Interior, RE1 Architecture, the eight BIM4LCA models, BIM-Speed's Vitoria "before" (Revit 2018), our own two of `corpus/original-grounds-2024-2026`, `rac_basic` by Revit 2017 (RE-326 §5) and `rac_advanced` by Revit 2021. Local only: the exports of Autodesk's samples by Revit 2024 and 2026, of Snowdon Towers' four files, of Vitoria by Revit 2024, and a contributor's truss
**Scorer:** `tools/re/names_vs_ifc.py`, its lines `top of the tree`
**Status:** Positive. The five texts of the project, and the four each of the site and the building, are Revit's on 25 of the 27. On the other two the site differs, for reasons that §4 gives

## 1. The question

The first thing an IFC viewer shows is the project, its site and its building. rvt-rs called them by the file's name, `Default Site` and `Default Building`. Revit's export calls them by what the project's information says.

## 2. What Revit writes

| in the IFC | is | parameter |
|---|---|---|
| `IfcProject.Name` | the project's number | `PROJECT_NUMBER` (−1006316) |
| `IfcProject.LongName` | its name | `PROJECT_NAME` (−1006317) |
| `IfcProject.Phase` | its status | `PROJECT_STATUS` (−1006320) |
| `IfcBuilding.Name`, `LongName` | the building's name | `PROJECT_BUILDING_NAME` (−1019006) |
| `IfcSite.Name` | the ground that names it (RE-643), or else `Default` | |

A text that isn't filled in is empty (`''`), not absent. None of the three has a `Description` or an `ObjectType`, and the site has no `LongName`.

**The `Reference`** in the building's `Pset_BuildingCommon`, and in the `Pset_SiteCommon` of a site without a ground, is `Project Information`: what Revit calls the element that holds all this. RE-277 left the building's out, because no export at hand said whether Revit translates it. It does. RE-622 asked Revit 2024 to 2027 for the names of elements in its 13 languages, and this one was among them: `Información de proyecto` in Spanish. It's the same in every release asked.

## 3. Where it is in the file

A project has one element of class `ProjectInfo`, and its texts are in the `ParamValueSetAString` of its record. The parameters are known there by their ids, so the language doesn't matter. The record is the same from Revit 2015 to 2027.

The `ProjectInformation` stream has the same texts, but under names in the language of the Revit that saved the file: `Project_Name` in one, `Nombre_de_proyecto` in another. rvt-rs doesn't use it for this.

A family has no such element. Its project keeps the title of the family's `PartAtom`, or the name of the file. A project whose `ProjectInfo` decodes with a null `m_pParamValueSetAString` pointer has no string parameters saved and writes empty texts, as Revit's export does; a record that fails to decode or whose non-null string parameter set can't be read falls back to the file's name and notes `ProjectNamesSkipped`.

## 4. Held to Revit's exports

`Name`, `Description`, `ObjectType` and `LongName` of all three, and the project's `Phase`, are the same as in Revit's export on 25 of 27 pairs. The exports are by Revit 2017, 2018, 2021, 2024 and 2026. Where Revit's export has no building (`rst_basic`, §5), there is none to compare.

Two blanks that are equal prove little, so here is how many different projects have a text of their own, neither empty nor what the template says (`Project Name`):

| text | projects | which |
|---|---:|---|
| the project's number | 6 | Snowdon Towers, `rac_basic` and `rst_basic` (one house), `rst_advanced`, RE1, the BIM4LCA housing and office |
| its name | 5 | the same but RE1 |
| its status | 2 | Snowdon Towers (`Construction Documents`, `Design Development`), `rst_advanced` (`Initial Draft`) |
| the building's name | 2 | Snowdon Towers, `rac_basic` (`Samuel Macalister sample house design`, where the project is `Sample House`) |

Two sites differ:

- **`rac_basic` by Revit 2017** has an empty `ObjectType` on the site, where every later export at hand has none.
- **`rac_advanced` by Revit 2021** is IFC2X3. There the ground's surfaces are `IfcBuildingElementProxy`s and no part of the site, so the site keeps the name `Default`. In IFC4, which rvt-rs writes, the ground names it (RE-643).

The held-out pairs are counted in Measure by the same lines, and nothing else of them is read.

## 5. What is left

- **A linked building with a name.** In Revit's merged exports at hand the linked project has no building name. rvt-rs gives each linked building the name in its own file: with `rac_basic` as the linked file it's `Samuel Macalister sample house design`.
- **The address.** Revit gives the building an `IfcPostalAddress`, made of the project's address and the place set for the project. rvt-rs writes nothing that says where a project is unless it's asked to (`--site`), and doesn't write this one yet.
- **A project without a building storey** has no `IfcBuilding` in the exports of Revit 2024 and 2026. The exporter's newer source writes it again, and so does rvt-rs (RE-537 §5).

## 6. Reproduce

```bash
gh workflow run measure.yml --repo DrunkOnJava/rvt-rs --ref main -f ref=905eae7e2373fdfc86037f9174d29eecf9c2d661 -f base=main -f scorers=names_vs_ifc
python3 tools/re/names_vs_ifc.py <rvt-rs's export>.ifc <Revit's export>.ifc
```
