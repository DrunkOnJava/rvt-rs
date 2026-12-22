# RE-526: cable trays, flexible ducts, pipe accessories and plumbing equipment, held to Revit's own exports

**Date:** 2026-12-21
**Issues:** #2400 (WallanceLee's report); follows RE-319 (conduits, their fittings and gutters), RE-169 (which connectors get a port), RE-240 (a pipe's type from its own record)
**Artefacts:** Autodesk's sample projects, as `research/autodesk-sample-projects.tsv` pins them: `rme_advanced` and `rme_basic` (Revit 2024 saves), Snowdon Towers Electrical, HVAC and Plumbing (Revit 2024)
**Reference exports:** IFC4 exports that Autodesk's cloud Revit made of those files, kept local: Revit 2026's of `rme_advanced`, Electrical and HVAC, Revit 2024's of `rme_basic` and Plumbing
**Probe and scorers:** `probes/examples/probe_re526_mep_curve_types.rs`; `tools/re/class_sets_vs_ifc.py`, `names_vs_ifc.py`, `type_objects_vs_ifc.py`, `predefined_types_vs_ifc.py`, `storeys_vs_ifc.py`, `ports_vs_ifc.py`
**Status:** positive for five categories. Duct accessories and communication devices stay out: no public model with a Revit export holds one

## 1. The report

`PipeAccessory`, `DuctAccessory`, `CableTray`, `CableTrayFitting` and `CommunicationDevice` were in none of the categories rvt-rs recovers. Three projects of the reporter's hold 42,680 elements of the five.

RE-319 had left cable trays out because no file with a Revit export held one. `rme_advanced` holds 17, and Revit 2026 exports it.

## 2. What Revit writes

The rule for which records are elements is the one every category keeps (RE-21): a placed instance with no container. By ElementId, against Revit's exports:

| category | Revit writes | file | Revit's | rvt-rs selects |
|---|---|---|---:|---:|
| cable trays | `IfcCableCarrierSegment` `CABLETRAYSEGMENT` | `rme_advanced` | 17 | the same 17 |
| cable tray fittings | `IfcCableCarrierFitting` `NOTDEFINED` | `rme_advanced` | 14 | the same 14 |
| flexible ducts | `IfcDuctSegment` `FLEXIBLESEGMENT` | `rme_advanced`, `rme_basic` (each) | 113 | the same 113 |
| | | Snowdon Towers HVAC | 31 | the same 31 |
| pipe accessories | `IfcValve` `NOTDEFINED` | Snowdon Towers Plumbing | 126 | the same 126 |
| plumbing equipment | `IfcBuildingElementProxy` `NOTDEFINED` | Snowdon Towers Plumbing | 35 | the same 35 |

The 126 pipe accessories hold water meters as well as valves: Revit goes by the category. The 35 pieces of plumbing equipment are 31 water heaters and 4 connections to the mains. The category was in nobody's report; those 35 were what Plumbing's export still lacked.

Conduits, which were exported without a type or a `PredefinedType`, are `CONDUITSEGMENT` on all 569 of the three files that have them (19, 20 and 530).

## 3. Their types

A pipe's own record names its type (RE-240). So do a conduit's (`RbsConduitCurve`), a cable tray's (`CableTray`) and a flexible duct's (`RbsFlexDuctCurve`), in the same field, `m_idType`. The type's record tells the system family that Revit puts before the type's name:

- `m_bWithFitting` of a conduit's or a cable tray's type: `Conduit with Fittings` or `Conduit without Fittings`, `Cable Tray with Fittings`;
- the one sweep profile of a flexible duct's: `Flex Duct Round`.

A cable tray without fittings and a flexible duct of another shape are in no export measured, so they keep their type's name and get no family. The reporter's projects name a tray's family `带配件的电缆桥架` in Chinese.

## 4. Their ports

Revit gives a conduit and a cable tray a port at each end, and types each of them and of their fittings' `CABLECARRIER`, `CONVEYING`, `SOURCEANDSINK`. rvt-rs wrote those that join two of them, 1,451 on the three files, with no type.

An end that meets equipment (a panel, a box) is another matter. A panel's connectors for conduits have no port in Revit's exports (RE-169), and neither has the conduit's end at one, nor is the join written. Such connectors are numbered 2001, 4001 and so on. Where the conduit meets the panel's electrical connector instead, Revit writes both ports and the join: once on Snowdon Towers Electrical, at panel 1415838. So the ports of conduits and trays are two each, less the ends at a connector with no port:

| file | conduits and trays | ends at a connector with no port | ports |
|---|---:|---:|---:|
| `rme_advanced` | 36 | 6 | 66 |
| `rme_basic` | 20 | 8 | 32 |
| Snowdon Towers Electrical | 530 | 57 | 1,003 |

rvt-rs wrote those 71 joins, which Revit doesn't have. Now it writes a join with equipment only where the equipment's connector has a port.

RESULT
