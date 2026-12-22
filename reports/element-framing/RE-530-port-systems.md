# RE-530: a pipe's or an electrical port's `SystemType`

**Date:** 2026-12-22
**Issues:** #834 (part 2, a port's `SystemType`); follows RE-371 (the `SystemType` of ducts' ports and of supply hydronic pipes), RE-212 (a connector's family parameters), RE-526 (the ports of conduits and cable trays)
**Artefacts:** Autodesk's sample projects, as `research/autodesk-sample-projects.tsv` pins them: `rme_basic` and `rme_advanced` (Revit 2024 saves), Snowdon Towers Electrical, HVAC and Plumbing (Revit 2024)
**Reference exports:** IFC4 exports that Autodesk's cloud Revit made of those files, kept local: Revit 2024's of `rme_basic` and Plumbing, Revit 2026's of the others. Also the BIM4LCA office's, by Revit 24.0.5
**Probe:** `probes/examples/probe_re212_connector_data.rs`
**Status:** positive for every classification those files hold

## 1. What was missing

A port of an IFC4 export says what its system carries: `SystemType`, an `IfcDistributionSystemEnum` value. rvt-rs wrote it for supply, return and exhaust air and for supply hydronic pipes. The rest had none because no IFC4 export with pipes or circuits was there to hold it to. On Snowdon Towers Plumbing that was 12,292 of the 12,985 ports both exports held.

## 2. Ducts and pipes

A connector's calculation holds its system's classification as a number, `m_eSystemType` (RE-371). For each connector of the two `rme` files, that number beside the name Revit gives the same port, by element and connector index:

| number | Revit's name | `rme_basic` | `rme_advanced` |
|---:|---|---:|---:|
| 0, none | `NOTDEFINED` | 14 | 14 |
| 1, 2, supply and return air | `VENTILATION` | 3,957 | 3,967 |
| 3, exhaust air | `EXHAUST` | 231 | 231 |
| 7, 8, supply and return hydronic | `HEATING` | 1,945 | 1,847 |
| 16, sanitary | `SEWAGE` | 191 | 191 |
| 19, domestic hot water | `DOMESTICHOTWATER` | 60 | 60 |
| 20, domestic cold water | `DOMESTICCOLDWATER` | 173 | 173 |
| 22, other pipe | `USERDEFINED` | 1 | 1 |
| 23, fire protection, wet | `FIREPROTECTION` | 57 | 57 |

Each number has one name on every port, with no exception. They are the names revit-ifc's `ConnectorExporter` gives these classifications (CLEANROOM.md source 5; read, not copied). It names others too (vent, storm, dry and pre-action sprinklers). No file here holds one, so those get no `SystemType`.

## 3. Electrical

An electrical connector's calculation holds no classification. Its family does, in the connector's own parameters: `-1140018`, its System Type, beside the Flow Direction RE-212 reads there. It is 30 or 31, balanced and unbalanced power, on every electrical connector of the `rme` files, and Revit writes `ELECTRICAL` on all 1,925 of their ports. On Snowdon Towers Electrical two families have 5, Data.

## 4. What it gives

Ports in both exports, by element and connector index, on `main` at `458cda09` and with this and RE-526:

| file | ports in both | the same `SystemType` before | now |
|---|---:|---:|---:|
| `rme_advanced` | 7,634 | 4,911 | 7,634 |
| `rme_basic` | 7,644 | 4,983 | 7,644 |
| Snowdon Towers Electrical | 3,180 | 0 | 3,180 |
| Snowdon Towers HVAC | 5,217 | 5,118 | 5,217 |
| Snowdon Towers Plumbing | 13,365 | 693 | 13,365 |

None differs, and none is left without one. The 2019 and 2023 saves of `rme_basic` give the same on the same 7,644 ports (Measure [50985356170](https://github.com/DrunkOnJava/rvt-rs/actions/runs/50985356170), with RE-532, which gives its heat pumps their type and so their ports).
