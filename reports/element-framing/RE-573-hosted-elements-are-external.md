# RE-573: an element hosted on an external one is external

**Date:** 2026-12-23
**Issues:** #35 (each element's `IsExternal`); follows RE-193 (Revit's rule for it), RE-269 (a defect of older exporters) and RE-245 (the host in a family instance's record)
**Artefacts:** Autodesk's `rac_advanced` 2026, `rac_basic` 2024 and `rme_basic` 2024 against Revit's own IFC4 exports of them, by exporters 26.5.0.14, 24.3.60.12 and 24.3.60.12, and Snowdon Towers Architectural 2024 against the export by exporter 24.0.20.20 (all local only)
**Reader:** `rvt::research::native_hosts`. **Scorer:** `tools/re/is_external_vs_ifc.py`
**Status:** Positive for building element proxies, the only elements measured, with the exporters from 24.2.20 on. All 176 whose host has a value have Revit's, where 147 of them had the opposite one. HOSTSTATUS

## 1. The step that was left out

revit-ifc's `CategoryUtil.IsElementExternal` asks in this order: a parameter named for it on the element or its type, the type's Function, whether it's a roof, and for a family instance its host, by the same rule. Only then is the answer no (RE-193, section 2). rvt-rs went from the roof straight to no. On the BIM4LCA models nothing shows it: their proxies have no host.

## 2. Where the file says it

A `FamilyInstance`'s record names its host in `m_hostId`. One placed on a face names a `SketchPlane`, and the plane's `GeomOnPlaneRef.m_geomRef.m_elemId` is the element whose face it lies on. So `rac_advanced`'s shade supports name the mullions and panels they're bolted to, and those are external as their curtain wall is.

## 3. Held to Revit's exports

Every building element proxy that Revit's export gives an `IsExternal`, by what it's hosted on:

| hosted on | `rac_advanced` | `rac_basic` | `rme_basic` | Revit's value |
|---|---:|---:|---:|---|
| an element that's external | 40 | 0 | 107 | external on all 147 |
| an element that isn't | 5 | 21 | 3 | not external on all 29 |
| the ground, a sketch plane on nothing or another object without a value | 57 | 31 | 494 | not external on all 582 |
| nothing | 14 | 14 | 50 | not external on all 78 |

Of the 147, 4 are on a proxy that's external through its own host.

- **Columns, beams and structural members** in these three have no host or one without a value, and Revit has all of them as not external. The rule is the same for them and isn't tested.
- **Doors and windows** have their type's Function, which comes first: 131 doors in an external wall aren't external themselves.
- **Curtain panels and mullions** have their own rule (RE-269).

## 4. An older exporter says otherwise, by a defect

Snowdon's export has 219 proxies on external walls, of 12 types, and only 6 of them are external: the first in the file of each of 6 types. That's RE-269's defect. Before revit-ifc 24.2.20 the exporter keeps "not external" for a type once its first element is written, and every later element of the type reads that before it gets to its host. Autodesk removed it.

For curtain panels and mullions the maintainer chose the later exporters' value (2026-10-30, RE-269), and it's the same question here.

These exports close what RE-269 left open, too. No export of a later exporter with an external curtain wall was at hand then. On `rac_advanced` (26.5.0.14) all 4,463 panels and mullions on external curtain walls are external, and on `rme_basic` (24.3.60.12) all 2,078.

## 5. What rvt-rs writes

A family instance that would be not external only because nothing says otherwise takes its host's value, on Revit 2024 to 2027. The host's host counts where that one has no value of its own either. Where the host has no value the answer stays no, as Revit's.

HOSTRESULT

## Reproduce

```bash
cargo run --release -p rvt-probes --example probe_native_records -- model.rvt <ids of the proxies>
python3 tools/re/is_external_vs_ifc.py rvt-rs.ifc revit.ifc
```
