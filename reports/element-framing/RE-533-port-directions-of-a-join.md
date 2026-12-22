# RE-533: which side of a join decides its flow, and ports with no air through them

**Date:** 2026-12-22
**Issues:** #834 (a port's direction); corrects RE-371 §3 (an Exhaust Air port, and which side of a join decides); follows RE-212 (a connector's own direction)
**Artefacts:** Autodesk's sample projects, as `research/autodesk-sample-projects.tsv` pins them: `rme_basic` and `rme_advanced` (Revit 2024 saves), Snowdon Towers HVAC and Plumbing (Revit 2024)
**Reference exports:** IFC4 exports that Autodesk's cloud Revit made of those files, kept local: Revit 2024's of `rme_basic` and Plumbing, Revit 2026's of `rme_advanced` and HVAC
**Probes:** `probes/examples/probe_re212_connector_data.rs`, `probes/examples/probe_re533_flow_systems.rs`
**Status:** positive. The ports whose direction isn't Revit's go from 1,608 to 96 of 31,684. The rest are ones Revit works out again when it opens the file

## 1. What was wrong

RE-371 had one Revit export of ducts, Snowdon Towers HVAC's. All 1,004 Exhaust Air ports there are `SOURCEANDSINK`, so rvt-rs wrote every Exhaust Air port so. On the three exports made since, 1,186 Exhaust Air ports have a direction, all of them.

RE-371 also found that the direction of a join can't be told from the file. A join can have a duct's end with no direction of its own and a fitting with one. Revit writes some as `SOURCE` and `SINK` and others as `SOURCEANDSINK` on both. rvt-rs always wrote the fitting's.

## 2. Which side decides

revit-ifc's `ConnectorExporter` (CLEANROOM.md source 5; read, not copied) writes a join when it meets the first of its two elements, by that connector's own direction. It writes elements in the order of their ids. So the element with the lower id decides:

| on `rme_basic`, joins whose sides differ | Revit writes | joins |
|---|---|---:|
| the lower id has a direction, the other none | that direction | 84 of 84 |
| the lower id has none, the other has one | `SOURCEANDSINK` on both | 38 of 41 |

The three others are ducts whose end the file keeps without a direction and Revit's export gives one.

**A duct's or pipe's own direction stands first.** A terminal's family can name a direction (a vent cap says Out) while the file calculated the other (In), and its duct's end agrees with the calculation. On 34 of the 35 such joins Revit writes the duct's. The 35th is a tankless water heater. Where the duct has no direction, the family's stands, as for 6 sprinklers of `rme_advanced` and RE1's air handler (RE-212).

## 3. No air, no direction

Every one of HVAC's 1,004 Exhaust Air connectors has no flow (`m_dFlow` 0), and the ones in the other files have some. But a connector without flow isn't always written `SOURCEANDSINK`. What decides is its system:

| duct connectors with a direction and no flow | HVAC | `rme_basic`, `rme_advanced` |
|---|---:|---:|
| in a system that has some flow elsewhere | 219, all `SOURCEANDSINK` | 101 each, none |
| in a Supply Air system with none | 1,008, none | 4 each, none |
| in an Exhaust Air system with none | 1,004, all `SOURCEANDSINK` | 0 |
| in no system | 0 | 38 of 91 each, by section 2 |

The first row differs by a bit of the system's state: `RbsHvacSystem.m_systemState` has `0x20` set on all 148 systems of HVAC and on none of the `rme` files'. So:

- an Exhaust Air connector with no flow, in a system, is `SOURCEANDSINK`;
- so is any duct connector with no flow in a system that has some elsewhere and has that bit set.

What the bit means isn't known. It fits a system whose flow Revit works out again on opening.

## 4. What it gives

Ports of ducts and pipes that both exports hold, and those whose `FlowDirection` isn't Revit's:

| file | ports | before | after |
|---|---:|---:|---:|
| `rme_basic` | 6,629 | 307 | 6 |
| `rme_advanced` | 6,541 | 307 | 6 |
| Snowdon Towers HVAC | 5,180 | 266 | 48 |
| Snowdon Towers Plumbing | 13,334 | 728 | 36 |
| all | 31,684 | 1,608 | 96 |

Before, 414 of them had a direction that was the opposite of Revit's or none of Revit's; now 74. Every `PredefinedType` and `SystemType` is still Revit's. The 463 ports of the three RE1 MEP models and the 67 of the BIM4LCA office keep Revit's direction, all of them.

## 5. What is left

- **Joins that Revit turned round,** 14 on HVAC and 18 on Plumbing, all with flow and all in systems that have the bit set: the file's own direction is the other one on both sides.
- **10 more joins on HVAC,** in such systems too: 5 with flow that Revit writes `SOURCEANDSINK`, and 5 without that it gives a direction.
- **3 joins on each `rme` file** in no system, whose first element has no direction and Revit gives them one.
- **An electrical port's `Flow=Source` or `Flow=Sink`** (RE-197): no model read has one.
