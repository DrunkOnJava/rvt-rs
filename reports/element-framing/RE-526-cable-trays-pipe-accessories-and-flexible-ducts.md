# RE-526: cable trays, flexible ducts, pipe accessories and plumbing equipment, held to Revit's own exports

**Date:** 2026-12-21
**Issues:** #2400 (WallanceLee's report); follows RE-319 (conduits, their fittings and gutters), RE-169 (which connectors get a port), RE-240 (a pipe's type from its own record)
**Artefacts:** Autodesk's sample projects, as `research/autodesk-sample-projects.tsv` pins them: `rme_advanced` and `rme_basic` (Revit 2024 saves), Snowdon Towers Electrical, HVAC and Plumbing (Revit 2024)
**Reference exports:** IFC4 exports that Autodesk's cloud Revit made of those files, kept local: Revit 2026's of `rme_advanced`, Electrical and HVAC, Revit 2024's of `rme_basic` and Plumbing
**Probe and scorers:** `probes/examples/probe_re526_mep_curve_types.rs`; `tools/re/class_sets_vs_ifc.py`, `names_vs_ifc.py`, `type_objects_vs_ifc.py`, `predefined_types_vs_ifc.py`, `storeys_vs_ifc.py`, `ports_vs_ifc.py`
**Status:** positive for five categories, held to Revit's exports element by element. Duct accessories and communication devices follow the counts of one Revit 2019 export that the reporter made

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

No model here with a Revit export holds a duct accessory or a communication device, the other two categories of the report. The reporter exported their own MEP project, of 97,545 elements, from Revit 2019 to IFC4 and counted them ([#2400](https://github.com/DrunkOnJava/rvt-rs/issues/2400#issuecomment-7938181866)): all 1,805 duct accessories and all 96 communication devices are `IfcBuildingElementProxy`, with no predefined type, as every proxy of that export is. Its 578 pipe accessories are `IfcValve`, as here. rvt-rs writes both as proxies. Which of their records are elements, their names and their ports are read by the rules of the other categories and are not held to an export.

Conduits, which were exported without a type or a `PredefinedType`, are `CONDUITSEGMENT` on all 569 of the three files that have them (19, 20 and 530).

Those are exports by Revit 2024. The reporter's, by Revit 2019 of a file of its own, sets no `PredefinedType` on any MEP element, its 810 cable trays among them ([#2400](https://github.com/DrunkOnJava/rvt-rs/issues/2400#issuecomment-7944088994)). So on a file saved before Revit 2024 rvt-rs leaves it out of a cable tray, a conduit and a flexible duct as well. Their type objects still state it.

## 3. Their types

A pipe's own record names its type (RE-240). So do a conduit's (`RbsConduitCurve`), a cable tray's (`CableTray`) and a flexible duct's (`RbsFlexDuctCurve`), in the same field, `m_idType`. The type's record tells the system family that Revit puts before the type's name:

- `m_bWithFitting` of a conduit's or a cable tray's type: `Conduit with Fittings` or `Conduit without Fittings`, `Cable Tray with Fittings`;
- the one sweep profile of a flexible duct's: `Flex Duct Round`.

A cable tray without fittings and a flexible duct of another shape are in no export measured, so they keep their type's name and get no family. The reporter's projects name a tray's family `带配件的电缆桥架` in Chinese.

## 4. Their ports

Revit gives a conduit and a cable tray a port at each end, and types each of them and of their fittings' `CABLECARRIER`, `CONVEYING`, `SOURCEANDSINK`. rvt-rs wrote none of them, 1,831 on the three files.

An end that meets equipment (a panel, a box) is another matter. A panel's connectors for conduits have no port in Revit's exports (RE-169), and neither has the conduit's end at one, nor is the join written. Such connectors are numbered 2001, 4001 and so on. Where the conduit meets the panel's electrical connector instead, Revit writes both ports and the join: once on Snowdon Towers Electrical, at panel 1415838. So the ports of conduits and trays are two each, less the ends at a connector with no port:

| file | conduits and trays | ends at a connector with no port | ports |
|---|---:|---:|---:|
| `rme_advanced` | 36 | 6 | 66 |
| `rme_basic` | 20 | 8 | 32 |
| Snowdon Towers Electrical | 530 | 57 | 1,003 |

So a join with equipment is written only where the equipment's connector has a port, which leaves those 71 out.

## 5. What it gives

Every element of the categories in section 2 has Revit's class, name, type, predefined type and storey.

Ports and connections, by element and connector index, on `main` at `458cda09` and with this:

| file | ports in Revit's export | of those here, before | now | connections in Revit's export | of those here, before | now |
|---|---:|---:|---:|---:|---:|---:|
| `rme_advanced` | 7,634 | 7,285 | 7,634 | 4,032 | 2,911 | 3,191 |
| `rme_basic` | 7,699 | 7,358 | 7,644 | 4,032 | 2,954 | 3,206 |
| Snowdon Towers Electrical | 3,180 | 1,532 | 3,180 | 989 | 0 | 646 |
| Snowdon Towers HVAC | 5,217 | 5,155 | 5,217 | 2,590 | 2,528 | 2,590 |
| Snowdon Towers Plumbing | 13,365 | 12,985 | 13,365 | 6,666 | 6,319 | 6,666 |

Every connection of a duct, a pipe or a conduit in the five exports is written, and none that they don't have. Every port in both has Revit's `PredefinedType`.

## 6. What is left

- **Circuits.** The connections of `rme_advanced`, `rme_basic` and Electrical that are missing (841, 826 and 343) are between electrical connectors.
- **55 ports of `rme_basic`** that Revit writes.
- **46 electrical ports that Revit doesn't write,** on lights, switches and sensors (3, 18 and 25 on the first three files). Others of the same families have one in Revit's exports, and nothing read so far tells them apart.
- **Six masses** of the `rme` files, which rvt-rs doesn't write (#864).
