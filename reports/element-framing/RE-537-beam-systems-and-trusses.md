# RE-537: a beam system or truss is one element holding its beams

**Date:** 2026-12-22
**Issues:** #1444, #2395; follows RE-350 (the element frames of categories no export held)
**Artefacts:** Autodesk's sample projects, as `research/autodesk-sample-projects.tsv` pins them: `rst_basic` (2019, 2023 and 2024 saves), `rst_advanced` (2019), `rac_advanced` (2019, 2023 and 2024), and Snowdon Towers Structural (Revit 2024)
**Reference exports:** IFC4 exports that Autodesk's cloud Revit made of `rst_basic` (2024 save), `rst_advanced` (2019), `rac_advanced` (2024) and Snowdon Towers Structural, kept local
**Probe:** `probes/examples/probe_native_records.rs --class JoistSystem --class TrussElement`
**Status:** positive. All 108 assemblies of the four projects have Revit's GlobalId, name, kind and parts, and Revit's storey where the project has storeys

## 1. What was missing

A beam system is a grid of joists that Revit lays out and keeps as one element. A truss is the same with chords and web. Revit's IFC4 exports write each as an `IfcElementAssembly` with its beams under it:

| project | beam systems | trusses | beams and members in them |
|---|---|---|---|
| `rst_basic` | 16 | | 198 |
| `rst_advanced` | 13 | 2 | 69 |
| `rac_advanced` | 1 | | 23 |
| Snowdon Towers Structural | 76 | | 578 |

rvt-rs wrote the 868 beams and members loose, each in a storey of its own. RE-350 had seen the element frames of both categories and left them, since no export then at hand held one.

It also wrote 40 of those beams in another storey than Revit's export. On `rac_advanced` Revit has the 23 joists of a roof on `01 - Entry Level`, through their system. rvt-rs had them on `03 - Floor`, the highest Level their records list. On Snowdon Towers Structural 17 were on the parapet's Level and not the roof's.

## 2. Where it is

A beam system is a `JoistSystem` record and a truss a `TrussElement`. Each names its beams:

- `JoistSystem.m_heldBeams`, an entry for each place in the grid: the beam there (`m_existingBeamId`, -1 where there is none) and the two ends of its line (`m_ends`);
- `TrussElement.m_heldElems`, an entry for each chord and web member (`m_elemId`).

These are the parts of Revit's assembly on all 108, with no beam more or less.

**Its type.** A beam system names a `JoistSystemAttr` (`m_symbolId`), whose name is in its `SymbolInfo`. Its family, "Structural Beam System", is a system family, so its name isn't in the file (RE-63). A truss keeps a family instance of its own (`FamilyInstanceKeeper.m_famInstId`) with its type and family.

**Its storey.** Neither record holds a Level a beam system is on: `m_assocLevelId` is -1 on all of them. Revit's is the highest storey Level at or below the lowest end of its beams' lines, 90 of 90 on the three projects with storeys (`rst_basic` has none, and Revit puts its systems in the site). A truss names the Level its line is drawn from, `TrussCurveDriver.m_refLevelId`, which is Revit's storey for both.

**A beam's own Level** isn't its assembly's. WallanceLee ran an earlier form of this change, which gave each beam its assembly's Level, on a Revit 2019 project with 566 truss members, and held it to what Revit itself says of each beam (#2414). 154 were right and 412 weren't: their trusses are drawn from one Level and they are on another. Their own records had given all 566 the right one. So a beam keeps its own, and one without any has its assembly's in the model. In the file every one is where its assembly is, as in Revit's exports.

## 3. What is written

An `IfcElementAssembly` with Revit's GlobalId and name (`Structural Beam System:<type>:<id>`), `AssemblyPlace` `NOTDEFINED`, `BEAM_GRID` or `TRUSS`, no body and no type object, as in Revit's exports. Its beams are its parts and are in no storey themselves. Its type's name is the `Reference` of `Pset_EnvironmentalImpactIndicators`. Revit's exports also write it in `Pset_ElementAssemblyCommon`, a set IFC4 doesn't define, so that one is written only with `--revit-set-placement` (RE-235).

A beam system on a file saved in another language keeps the English family name, as every system family but a few does (RE-123).

## 4. What it gives

rvt-rs's export of each file, held to Revit's by `Tag`, before and after. "Right storey" counts every `IfcBeam` and `IfcMember` both sides hold, through its assembly where it is in one.

| file | assemblies, Revit | with Revit's GlobalId, name, kind and parts | on Revit's storey | beams and members on the right storey, before | after |
|---|---|---|---|---|---|
| `rst_advanced` (2019) | 15 | 15 | 15 | 397 of 397 | 397 |
| `rac_advanced` (2024) | 1 | 1 | 1 | 3,290 of 3,313 | 3,313 |
| Snowdon Towers Structural (local only) | 76 | 76 | 76 | 925 of 942 | 942 |
| `rst_basic` (2024) | 16 | 16 | no storey | - | - |

The other saves of these projects have them too, from 2015 to 2027: 15 on `rst_advanced`, 1 on `rac_advanced`, and 16 on `rst_basic` (7 on its 2015 save, a smaller model). No other model of the full measurement holds one ([run](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51005749994)). No property value moves against Revit's in it, and it passes the gates between saves of one project.

## 5. What is left

- **`rst_basic` has no storey.** None of its Levels is a building storey, and Revit's exports of it hold no `IfcBuilding` either: everything is in the `IfcSite`. revit-ifc's source at versions 24.3.40 and 26.5.20.12 says so in as many words, and its current source writes the building again (`Exporter.cs`, CLEANROOM.md source 5). rvt-rs writes the building, as the current source does. That is so for every element of the file, not only these.
- **A beam system that holds no exported beam** isn't written.
- **The family's name in other languages** needs an export from a Revit in that language.
