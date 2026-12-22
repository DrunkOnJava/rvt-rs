# RE-538: an MEP system's name, type, class and members, from its own record

**Date:** 2026-12-22
**Issues:** #528, #834; follows RE-162 (systems and their members, Revit 2024 on), RE-530 (a port's `SystemType`)
**Artefacts:** Autodesk's sample projects, as `research/autodesk-sample-projects.tsv` pins them: `rme_basic` and `rme_advanced` (2015, 2019, 2023 to 2027 saves), Snowdon Towers Electrical, HVAC and Plumbing (Revit 2024)
**Reference exports:** IFC4 exports that Autodesk's cloud Revit made of those files, kept local: Revit 2024's of `rme_basic` and Plumbing, Revit 2026's of the others
**Probe:** `probes/examples/probe_native_records.rs --class RbsHvacSystem` (and the other classes below)
**Status:** positive. All 1,145 systems of the five exports are Revit's in every value, with their elements and ports

## 1. What was missing

Revit's IFC4 exports write each duct system, pipe system and circuit as an `IfcDistributionSystem`: 1,145 of them on the five files. rvt-rs wrote as many, with the same names, but as a plain `IfcSystem`, with a GlobalId of its own and nothing else. Two of `rme_advanced`'s air systems held a curtain wall, two stairs and a duct that Revit's don't. RE-162 was measured on IFC2X3 exports, which have no such class. On files of Revit 2015 to 2023 it wrote none.

A name was also read by a pattern, the first ASCII text in the system's data. A system named in another script had none.

## 2. Where it is

Each system is a record, and names all of it by member:

| | duct or pipe system (`RbsHvacSystem`, `RbsPipingSystem`) | circuit (`RbsElectricalSystem`) |
|---|---|---|
| its name | `m_strName` | `m_number`, or `<unnamed>` where it is empty (RE-162) |
| its type | `m_typeId`, an `RbsHvacSystemType` or `RbsPipingSystemType` with a `SymbolInfo.m_name` | none |
| its class | the type's `m_basicSystemType` | `m_systemType`, 6 a power circuit |
| its elements | those with a connector whose `m_idSystem` is the system | those its own connectors refer to (`Connector.m_arrRefs`) |
| its ports | those connectors | none |

Held to Revit's groups on `rme_advanced`, HVAC, Plumbing and Electrical, the 270 duct and pipe systems hold the same elements and ports as Revit's, and the 637 circuits the same elements and no port.

`m_basicSystemType` is numbered as a connector's own class is (RE-530), and gives the same `PredefinedType`: 1 and 2 `VENTILATION`, 3 `EXHAUST`, 7 and 8 `HEATING`, 16 `SEWAGE`, 19 `DOMESTICHOTWATER`, 20 `DOMESTICCOLDWATER`, 23 `FIREPROTECTION`. A class no system of these files has (vents, storm water, dry sprinklers, "Other") gets none, and so does a circuit that isn't a power circuit.

## 3. What is written

- `IfcDistributionSystem` with the system's own GlobalId, its name, its type's name as `ObjectType` and its `PredefinedType`;
- `Pset_DistributionSystemCommon.Reference`: the type's name, or a circuit's number, which has no type. Revit writes the same on all 1,145;
- the elements and ports in one `IfcRelAssignsToGroup`, and the building it serves.

## 4. What it gives

Each system by GlobalId (`tools/re/systems_vs_ifc.py`, in every Measure run from now on). "The same" is its class, name, `ObjectType`, `PredefinedType`, `Reference`, elements and ports, all of them:

| file | systems, Revit | the same | elements in them | ports in them |
|---|---:|---:|---:|---:|
| `rme_basic` | 238 | 238 | 3,640 | 5,011 |
| `rme_advanced` | 240 | 240 | 3,624 | 4,918 |
| Snowdon Towers Electrical (local only) | 448 | 448 | 1,845 | 0 |
| Snowdon Towers HVAC (local only) | 148 | 148 | 2,738 | 5,180 |
| Snowdon Towers Plumbing (local only) | 71 | 71 | 6,737 | 13,332 |

`rme_basic`'s 2023 save gives the same 238, all of them Revit's.

RE1's exports are IFC2X3, which has no such class. Their 26 systems have Revit's GlobalId, name, `ObjectType` and elements, and all but 2 its ports: a tank of RE1 Plumbing has two connectors that Revit's export leaves out (RE-171).

Two more models had no part in the rule ([run](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51005749994)):

- the BIM4LCA office, whose 12 systems are Revit's in every value on each of its four files;
- a project saved by Revit 2018 and exported to IFC2X3, whose 45 systems have Revit's GlobalId, name, `ObjectType` and elements, on both of its saves. rvt-rs wrote none of them before. They hold as many ports as Revit's, 136 and 532, but no port has the same GlobalId on both sides, so those aren't compared one by one.

No property value moves against Revit's in that run, and it passes the gates between saves of one project.

## 5. What is left

- **Zones.** Revit writes `rme_basic`'s 51 HVAC zones as `IfcZone` (RE-541).
- **Circuits other than power** (data, telephone, fire alarm): no file here has one, so their `PredefinedType` isn't known.
