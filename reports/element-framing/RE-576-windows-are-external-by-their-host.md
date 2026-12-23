# RE-576: a window is external where its wall or roof is

**Date:** 2026-12-23
**Issues:** #35 (each element's `IsExternal`); follows RE-573 (the host of a family instance), RE-193 (Revit's rule) and RE-269 (a defect of some exporters)
**Artefacts:** Revit's own IFC4 exports of `rac_advanced` 2026 (exporter 26.5.0.14), `rac_basic` 2024 (24.3.60.12 and 26.5.0.14) and Snowdon Towers Architectural 2024 (24.0.20.20 and 26.5.0.14), all local only; puzzbobb's 12_Rooms_Door_Windows (25.0.2.419, Apache-2.0); the BIM4LCA housing and office (24.0.5.432, CC BY-SA 4.0)
**Reader:** `rvt::research::native_hosts`. **Scorer:** `tools/re/is_external_vs_ifc.py`
**Status:** Positive with the exporters that don't have RE-269's defect: all 109 windows of the three Autodesk samples are external, as their walls and roofs are. With this rule every `IsExternal` rvt-rs writes on Snowdon Towers, 4,931 of them, is the one of exporter 26.5.0.14.

## 1. Why a window had none

A door's type has a Function and a window's has none, so revit-ifc's `CategoryUtil.IsElementExternal` goes on to the window's host. rvt-rs left the value out. On puzzbobb's six Revit 2025 models with windows the host's value was Revit's on 6 of 18, and that looked like another rule. It's the defect: exporter 25.0.2.419 has the first window of the type as external and the two after it as not, in each of the six.

## 2. Held to Revit's exports

| export | exporter | windows | the host's value is Revit's |
|---|---|---:|---:|
| `rac_advanced` 2026 | 26.5.0.14 | 24 | 24 |
| `rac_basic` 2024 | 26.5.0.14 and 24.3.60.12 | 17 | 17 |
| Snowdon Towers 2024 | 26.5.0.14 | 68 | 68 |
| BIM4LCA housing, timber, as built | 24.0.5.432 | 64 | 64 |
| BIM4LCA office, concrete, as built | 24.0.5.432 | 269 | 269 |
| Snowdon Towers 2024 | 24.0.20.20 | 68 | 6 |
| puzzbobb's 12_Rooms_Door_Windows | 25.0.2.419 | 3 | 1 |

- Two of `rac_basic`'s windows stand in a roof, which is external.
- The last two exporters have the defect: the 6 and the 1 are the first of their types.
- On the BIM4LCA models a parameter named for the value says the same, and rvt-rs has it from there.

## 3. What rvt-rs writes

A window with no value of its own takes its host's, on Revit 2024 to 2027. On local exports the 109 windows have Revit's value, where they had none, and no other value changes. On puzzbobb's model two of the three differ from its export, by the defect.

[Measure run 51398773600](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51398773600) gives more windows Revit's value, and none another. On four held-out projects it's 37 windows, 103 where each save of a project is counted; on puzzbobb's six models the first window of each. The other 12 there are the defect's, and the scorer sets them apart since. In both versions of the BIM4LCA timber housing one door gains it too: a window in Revit that's exported as a door. No value differs that didn't before, and no other property moves. `ifcopenshell.validate` has no finding on 306 checks.

## Reproduce

```bash
cargo run --release -p rvt-probes --example probe_native_records -- model.rvt <window ids>   # m_hostId
python3 tools/re/is_external_vs_ifc.py rvt-rs.ifc revit.ifc
```
