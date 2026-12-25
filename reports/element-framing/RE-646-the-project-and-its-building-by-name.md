# RE-646: the project, its site and its building are named by the project's information

**Date:** 2026-12-25
**Issues:** #35 (values as in Revit's export), #1158 (what files from before Revit 2024 still lack)
**Follows:** RE-277 §2 (the building's `Reference`), RE-622 (built-in names in every language), RE-643 (the ground in the `IfcSite`)
**Files:** PAIRFILES
**Scorer:** `tools/re/names_vs_ifc.py`, its lines `top of the tree`
**Status:** STATUSNAMES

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

**The `Reference`** in the building's `Pset_BuildingCommon`, and in the `Pset_SiteCommon` of a site without a ground, is `Project Information`: what Revit calls the element that holds all this. RE-277 left the building's out, because no export at hand said whether Revit translates it. It does. RE-622 asked Revit 2022 to 2027 for the names of elements in its 13 languages, and this one was among them: `Información de proyecto` in Spanish. It's the same in every release asked.

## 3. Where it is in the file

A project has one element of class `ProjectInfo`, and its texts are in the `ParamValueSetAString` of its record. The parameters are known there by their ids, so the language doesn't matter. The record is the same from Revit 2015 to 2027.

The `ProjectInformation` stream has the same texts, but under names in the language of the Revit that saved the file: `Building_Name` in one, `Nombre_del_edificio` in another. rvt-rs doesn't use it for this.

A family has no such element. It keeps the name of its file.

## 4. Held to Revit's exports

RESULTNAMES

## 5. What is left

- **The address.** Revit gives the building an `IfcPostalAddress`, made of the project's address and the place set for the project. rvt-rs writes nothing that says where a project is unless it's asked to (`--site`), and doesn't write this one yet.
- **A project without a building storey** has no `IfcBuilding` in the exports of Revit 2024 and 2026. The exporter's newer source writes it again, and so does rvt-rs (RE-537 §5).

## 6. Reproduce

```bash
gh workflow run measure.yml --repo DrunkOnJava/rvt-rs --ref main -f ref=SHANAMES -f base=main -f scorers=names_vs_ifc
python3 tools/re/names_vs_ifc.py <rvt-rs's export>.ifc <Revit's export>.ifc
```
