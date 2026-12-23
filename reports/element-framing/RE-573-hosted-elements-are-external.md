# RE-573: an element hosted on an external one is external

**Date:** 2026-12-23
**Issues:** #35 (each element's `IsExternal`); follows RE-193 (Revit's rule for it), RE-269 (a defect of older exporters) and RE-245 (the host in a family instance's record)
**Artefacts:** Revit's own IFC4 exports of `rac_advanced` 2026 (exporter 26.5.0.14), `rac_basic` 2024 (24.3.60.12 and 26.5.0.14), `rme_basic` 2024 (24.3.60.12) and Snowdon Towers Architectural 2024 (24.0.20.20 and 26.5.0.14), all local only; six of puzzbobb's Revit 2025 models (25.0.2.419, Apache-2.0); the BIM4LCA housing and office (24.0.5.432, CC BY-SA 4.0)
**Reader:** `rvt::research::native_hosts`. **Scorer:** `tools/re/is_external_vs_ifc.py`
**Status:** Positive for building element proxies, the only elements measured. A proxy placed on an external element is external in every export of exporters 24.3.60 and 26.5, 206 of 206. A part nested in another family never is, 214 of 214.

## 1. The step that was left out

revit-ifc's `CategoryUtil.IsElementExternal` asks in this order: a parameter named for it on the element or its type, the type's Function, whether it's a roof, and for a family instance its host, by the same rule. Only then is the answer no (RE-193, section 2). rvt-rs went from the roof straight to no.

## 2. Where the file says it

A `FamilyInstance`'s record names its host in `m_hostId`. One placed on a face names a `SketchPlane`, and the plane's `GeomOnPlaneRef.m_geomRef.m_elemId` is the element whose face it lies on. So `rac_advanced`'s shade supports name the mullions and panels they're bolted to, and those are external as their curtain wall is.

A part nested in another instance, such as a window's trim, names that instance in `m_superInstanceId`. Its record has the window's host in `m_hostId`, too, but the exporter doesn't see one.

## 3. Held to Revit's exports

Every building element proxy that Revit's export gives an `IsExternal`:

| the proxy | what its record names as host | proxies | Revit's value |
|---|---|---:|---|
| placed by itself | an element that's external | 40 (`rac_advanced`), 107 (`rme_basic`), 59 (Snowdon) | external on all 206 |
| | an element that isn't | 5, 3, 130, and 21 of `rac_basic` | not external on all 159 |
| | the ground, or an object without a value | 57, 494, 2, 31 | not external on all 584 |
| | nothing | 14, 50, 486, 14, and 29 of BIM4LCA | not external on all 593 |
| nested in another instance | an element that's external | 160 (Snowdon), 54 (the Revit 2025 models) | not external on all 214 |
| | anything else or nothing | 158 (Snowdon) | not external on all 158 |

Snowdon's values are those of exporter 26.5.0.14. The 54 are the same nine window trims and muntins in each of six models.

- **Columns, beams and structural members** in these have no host or one without a value. The exporter's rule is the same for them, but nothing here tests it, so rvt-rs applies it only to what it writes as a proxy.
- **Two stairs that are family instances** (1857214 and 1865267 of the BIM4LCA timber housing, of one type) stand on an external element. The export, by exporter 24.0.5.432, has the first as external and the second not, which is section 4's defect. Written as `IfcStair`, they're left as they were.
- **Doors and windows** have their type's Function, which comes first: 131 doors in an external wall aren't external themselves.
- **Curtain panels and mullions** have their own rule (RE-269).

A first version made no exception for nested parts. The full measurement showed it: 54 values of the Revit 2025 models and 352 of two held-out projects' four saves each went from right to wrong ([Measure run 51363584030](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51363584030)).

## 4. An older exporter says otherwise, by a defect

Exporter 24.0.20.20 gives the same Snowdon file 6 external proxies where 26.5.0.14 gives it 59. The 6 are the first in the file of each of 6 types. That's RE-269's defect. The exporter keeps "not external" for a type once its first element is written, and every later element of the type reads that before it gets to its host. Autodesk removed it in revit-ifc 24.2.20.

An early exporter of Revit 2025 has it as well, 25.0.2.419: of the three windows of one type in puzzbobb's model 12_Rooms_Door_Windows, all in an external wall, only the first is external. Exporters 24.3.60 and 26.5 have all 109 windows of `rac_advanced`, `rac_basic` and Snowdon Towers as external.

For curtain panels and mullions the maintainer chose the later exporters' value (2026-10-30, RE-269), and for every other element that takes its host's value too (2026-12-23). Where an early exporter of Revit 2024 or 2025 wrote a value wrong by a defect that Autodesk has fixed since, rvt-rs writes what the later ones write. Any other difference between exporters still means that the value is left out.

The newer exports close what RE-269 left open, too. No export of a later exporter with an external curtain wall was at hand then. Now there are three: on `rac_advanced` all 4,463 panels and mullions on external curtain walls are external, on `rme_basic` all 2,078, and on Snowdon all 1,905.

With this rule each `IsExternal` rvt-rs writes on Snowdon is exporter 26.5.0.14's.

## 5. What rvt-rs writes

A proxy placed by itself that would be not external only because nothing says otherwise takes its host's value, on Revit 2024 to 2027. The host's host counts where that one has no value of its own either. Where the host has no value the answer stays no, as Revit's.

[Measure run 51398773600](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51398773600) measured this together with RE-576, over 127 models. No proxy's value moves on a model that can be held to a Revit export there, since none of those has one placed on an external element, and nothing else differs that didn't before. `ifcopenshell.validate` has no finding on 306 checks.

## Reproduce

```bash
cargo run --release -p rvt-probes --example probe_native_records -- model.rvt <ids of the proxies>
python3 tools/re/is_external_vs_ifc.py rvt-rs.ifc revit.ifc
```
