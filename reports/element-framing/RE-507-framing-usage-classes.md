# RE-507: which framing Revit's exports write as `IfcMember`, by stored structural usage

**Date:** 2026-12-06
**Issues:** #2283; follows RE-457 (the usage field, and usage 8 as a horizontal bracing) and #1841
**Artefacts:** Autodesk's structural samples `rst_basic` (2015 to 2027) and `rst_advanced` (2015, 2019), and Snowdon Towers' structural sample (2024, counts only). Five Revit IFC4 exports of them, made on Autodesk's cloud engines through the ADN IFC exporter app bundle and kept locally (not redistributable). None has been checked against an export made in desktop Revit:

| File | Engine (exporter in its header) | Bundle | Upgraded |
| --- | --- | --- | --- |
| `rst_basic` 2024 | Revit 2024 (IFC 24.3.60.12) | v1.0.0 | no |
| `rst_basic` 2024 | Revit 2026 (26.5.0.14) | v1.2.0 | yes |
| `rst_basic` 2026 | Revit 2026 (26.5.0.14) | v1.2.0 | no (same release: its document-upgrade time, 0.2 s, is in the range same-release opens show here, 0.2 to 2.0 s, against 3.1 s for the 2024 save) |
| `rst_advanced` 2019 | Revit 2024 (IFC 24.3.60.12) | v1.0.0 | no |
| `rst_advanced` 2019 | Revit 2026 (26.5.0.14) | v1.2.0 | yes |

Snowdon Towers' structural sample was also exported by Revit 2026 (26.5.0.14, upgraded); it is read by count only.

**Probe and scorer:** `probes/examples/probe_2283_framing_usage_by_tag.rs` (each framing element's Tag and stored `m_structUsage`), `tools/re/framing_usage_vs_ifc.py` (the join with an export by Tag); `probes/examples/probe_1841_framing_usage.rs` for counts only
**Runs:** Measure [47593676698](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47593676698) (the probe on `rst_basic` 2024 and `rst_advanced` 2019), [47604623962](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47604623962) (the probe on `rst_basic` 2026), [47594418117](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47594418117) (the census, counts only), [47595230432](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47595230432) (the scorer on every model with a Revit export in Measure)
**Status:** measured. Usage 12 is written as `IfcMember` `BRACE` from #2283's change; usage 4, 5 and 11 are left as they are, because Revit 2024 and Revit 2026 disagree on them.

## 1. The reading

By Tag, every framing element of each file pairs one to one with a beam or member of each export, and the reverse holds too. The only Tags two elements share in these exports are rebar sets'. In every export, each beam's and member's `PredefinedType` is its type's.

| File | Usage | Elements | Revit 2024 | Revit 2026 |
| --- | ---: | ---: | --- | --- |
| `rst_basic` 2024 (2026: its own save, and the upgraded 2024 save) | 3 | 5 | `IfcBeam` `BEAM` | `IfcBeam` `BEAM` |
| | 4 | 198 | `IfcBeam` `BEAM` | `IfcBeam` `JOIST` |
| | 5 | 102 | `IfcBeam` `BEAM` | `IfcMember` `PURLIN` |
| | 6 | 65 | `IfcBeam` `BEAM` | `IfcBeam` `BEAM` |
| `rst_advanced` 2019 | 3 | 344 | `IfcBeam` `BEAM` | `IfcBeam` `BEAM` |
| | 4 | 26 | `IfcBeam` `BEAM` | `IfcBeam` `JOIST` |
| | 6 | 1 | `IfcBeam` `BEAM` | `IfcBeam` `BEAM` |
| | 11 | 4 | `IfcBeam` `BEAM` | `IfcMember` `CHORD` |
| | 12 | 22 | `IfcMember` `BRACE` | `IfcMember` `BRACE` |

`rst_basic`'s 2 stringers have no usage, and every export writes them as `IfcMember` `STRINGER`. Revit 2026 writes the same classes for `rst_basic`'s own 2026 save as for the upgraded 2024 save, so the upgrade from 2024 isn't what moves them. Snowdon Towers' Revit 2026 export writes 315 `IfcBeam` `BEAM`, 602 `IfcBeam` `JOIST` and 25 `IfcMember` `PURLIN`, against RE-457's counts of its framing by usage: 313 with 3, 602 with 4, 25 with 5 and 2 with 6. That matches by count only; no probe runs on Snowdon (#2232).

## 2. Where the values appear

The census read 101 files with no failure: the default reference models, the BIM4LCA models, the Revit 2025 models and Autodesk's sample projects of every release. Snowdon Towers' five were skipped, and the held-out and BIMcollab models weren't read.

- **Usage 5:** only `rst_basic`, the same 5, 198, 102 and 65 with usage 3, 4, 5 and 6 on every save from 2016 to 2027.
- **Usage 11 and 12** (4 and 22): only `rst_advanced` 2015 and 2019 and `rst_basic` 2015.
- **Usage 8** (RE-457's horizontal bracing): none of these files.

None of the models read that has a Revit IFC4 export in Measure holds usage 4, 5, 11 or 12. On the BIM4LCA models, the scorer pairs usage 6 one to one with `IfcBeam` `BEAM`.

## 3. What the two routes differ in

- **Settings.** The stored setups differ in one switch, base quantities, and neither holds a class table. The routes apply them differently:
  - Revit 2024 through v1.0.0 wrote base quantities and dropped the map settings.
  - Revit 2026 through v1.2.0 wrote the map settings and no base quantities.
  - v1.2.0 declares a `CategoryMapping` setting these setups don't set. How the bundle passes it isn't read.
- **Exporter source** (revit-ifc, CLEANROOM.md source 5, cited, not quoted). `ExporterUtil.GetSpecificCategoryForElement` swaps a family instance's category for the sub-category of its structural usage. It is in `Source/Revit.IFC.Export/Utility/ExporterUtil.cs` at the tags `IFC_v25.2.0` to `IFC_v26.4.1` read and on the default branch (7fe314fd), and not at `IFC_v24.3.40` or on `Release_24.x.x` (887c3d3e). There the class comes from a native call (`ExporterIFCUtils.GetIFCClassName`) that isn't open source. The mapping rows for the sub-categories were not found in that source (two searches of the default branch). No tag covers the exporters that ran (24.3.60, 26.5.0.14).

So the newer exporter writes framing by usage, and how Revit 2024 picks the 22 braces isn't read.

## 4. The rule

Usage 12 (`category_map::BRACE_USAGE`) is written as `IfcMember` `BRACE`, with `BRACE` on the occurrence and on its `IfcMemberType`. On a 2027 or later save only the type takes it, as for every member. Both engines write the 22 so, and the census finds usage 12 nowhere but on the three files that hold the 22. It stands in for what Revit reads, which for Revit 2024 isn't open.

Measured on #2283's change, by Tag against `main` (Measure [47604802760](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47604802760), exports kept; the unfiltered run is cited in that change):

- **What moves:** exactly 22 elements on each of `rst_advanced` 2015 and 2019 and `rst_basic` 2015, and nothing else in the three files.
- **What carries over:** every value of their beam sets reappears in their member sets, unchanged. `Pset_ReinforcementBarPitchOfBeam`, a beam's set in IFC4 that holds only `Reference`, is left off them, as Revit 2024's export leaves it off its members; their `Pset_MemberCommon.Reference` holds the same value. Bodies and placements are identical, and the member types take `Pset_MemberCommon.LoadBearing` as Revit's do.
- **Against Revit 2024's export:** `IsExternal`, `LoadBearing` and `Reference` are equal on all 22. `Length` and `Span` are equal on 8 and within 0.03% on 14. `Slope` is equal on the 12 sloped braces, and 90 degrees against Revit's 0 on the 10 vertical ones (#2285). (2026-12-06: since #2285's change, those 10 get no `Slope`; RE-428 §8.) Those 10 are vertical in Revit's own export too: each body's principal axis stands at 90.0 degrees. `Roll` and the mesh quantities aren't written for these braces, as on `main` before the move.

Usage 4, 5 and 11 stay `IfcBeam` `BEAM`, which Revit 2024's exports write. The two engines disagree on them. Whether a rule follows each file's release, and from which release, is open: no Revit 2025 export of these samples is here, and the Revit 2025 models' exports in Measure came from Revit 25.0.2 (RE-266), which no tag covers.

## 5. Reproduce

```bash
gh workflow run measure.yml --ref main -f ref=504d308d -f base=none -f samples=true -f sample_years="2019 2024 2026" -f models="sample-2024-rst* sample-2026-rst* sample-2019-rst_adv*" -f probe=probe_2283_framing_usage_by_tag -f scorers=none
python3 tools/re/framing_usage_vs_ifc.py <the run's probe.txt> <a Revit export of the same save>
```

`504d308d` is #2284's landing, which holds the probe and the scorer. On it the probe's rvt-rs column shows usage 12 as `IfcBeam`, the class before this rule; the reading uses only the usage and the exports' classes.
