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
**Runs:** Measure [47593676698](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47593676698) (the probe on `rst_basic` 2024 and `rst_advanced` 2019), [47604623962](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47604623962) (the probe on `rst_basic` 2026), [47594418117](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47594418117) (the census, counts only), [47595230432](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47595230432) (the scorer on every model with a Revit export in Measure); for §6, [47613416439](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47613416439), [47614342671](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47614342671) and [47614348542](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47614348542)
**Status:** measured. Usage 12 is written as `IfcMember` `BRACE` from #2283's change. On a Revit 2026 save, usage 4 is written as `IfcBeam` `JOIST` (§6) and usage 5 as `IfcMember` `PURLIN` (§7), from 2026-12-06; on 2025 and 2027 saves too from 2026-12-24 (§8), after desktop Revit 25.4's export of a 2025 save wrote them so. On 2025 to 2027 saves usage 11 is written as `IfcMember` `CHORD` (§9), from 2026-12-24. Usage 4, 5 and 11 on 2024 and earlier saves are left as they are, because Revit 2024 and Revit 2026 disagree on them.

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

Usage 4, 5 and 11 stay `IfcBeam` `BEAM`, which Revit 2024's exports write. The two engines disagree on them. (2026-12-06: on a Revit 2026 save, usage 4 is `JOIST` and usage 5 an `IfcMember` `PURLIN`; §6 and §7.) Whether a rule follows each file's release, and from which release, is open: no Revit 2025 export of these samples is here, and the Revit 2025 models' exports in Measure came from Revit 25.0.2 (RE-266), which no tag covers.

## 5. Reproduce

```bash
gh workflow run measure.yml --ref main -f ref=504d308d -f base=none -f samples=true -f sample_years="2019 2024 2026" -f models="sample-2024-rst* sample-2026-rst* sample-2019-rst_adv*" -f probe=probe_2283_framing_usage_by_tag -f scorers=none
python3 tools/re/framing_usage_vs_ifc.py <the run's probe.txt> <a Revit export of the same save>
```

`504d308d` is #2284's landing, which holds the probe and the scorer. On it the probe's rvt-rs column shows usage 12 as `IfcBeam`, the class before this rule; the reading uses only the usage and the exports' classes.

## 6. Revit 2026 saves: usage 4 as `JOIST` (2026-12-06)

A file saved by Revit 2026 can be opened, and so exported, only by Revit 2026 or later: Autodesk's support article ["Backward compatibility of Revit with earlier releases of the software"](https://www.autodesk.com/support/technical/article/caas/sfdcarticles/sfdcarticles/Backwards-compatibility-of-Revit-with-earlier-releases-of-the-software.html) says an earlier release can't work with a later release's file format. No run here opened a 2026 save in an earlier Revit. So Revit 2026's export is the one its users get. On a Revit 2026 save, framing of usage 4 is written as `IfcBeam` `JOIST`, on the occurrence and on its `IfcBeamType`, as Revit 2026's export of `rst_basic`'s own 2026 save writes all 198 of them. Saves of every other release keep §4's `IfcBeam` `BEAM`. Revit 2027 saves are not taken: of the Revit 2027 exports Measure holds, two held-out models, neither has been read for how it writes framing (RE-461). In the code, `framing.rs` marks a 2026 save's framing with `fields::USAGE_CLASS_RELEASE_FIELD` (the releases are `fields::USAGE_CLASS_REVIT_VERSIONS`), and the exporter maps usage 4 to `category_map::JOIST_BEAM` only where that mark is set.

Measured on the change, each registered before its run:

- **What moves** (Measure [47613416439](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47613416439) on `3acdbbca` against `main`, the 2024 to 2027 saves of `rst_basic` and `rac_advanced`, exports kept): only the two 2026 saves' exports, and no `diagnostics.json`. By Tag, exactly 198 framing elements on `rst_basic` 2026 (106 `Timber_50x200`, 65 `Timber_50x150`, 27 `TJL 356mm`) and 23 bar joists on `rac_advanced` 2026 move from `BEAM` to `JOIST`, on the occurrence and its type. No occurrence GlobalId or type assignment changes, and the type objects' GlobalIds are the same set.
- **Against Revit 2026's export** of `rst_basic`'s 2026 save (a cloud export, not checked against desktop Revit), by Tag: class, `PredefinedType`, type and type GlobalId are equal on all 198. No Revit export of `rac_advanced`'s 2026 save is here, so its 23 are unchecked.
- **Everything else** (Measure [47614342671](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47614342671) on `99828acf`, unfiltered against `main`, with the samples, the BIM4LCA models and the Revit 2025 set): 99 of 101 exports identical, the two that differ being those saves, every `diagnostics.json` identical, and the same-project gates pass. The held-out and BIMcollab models ([47614348542](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47614348542)): 26 of 26 identical, none of them a 2026 save.

Usage 5 is §7's. Usage 11 stays as §4 says on every release (#2283); 2026-12-24: on 2025 to 2027 saves it no longer does (§9).

## 7. Revit 2026 saves: usage 5 as `IfcMember` `PURLIN` (2026-12-06)

On a Revit 2026 save, for §6's reason, framing of usage 5 is written as an `IfcMember` `PURLIN`, on the occurrence and on its `IfcMemberType`, as Revit 2026's export of `rst_basic`'s own 2026 save writes all 102 of them. A member's sets follow #2284: the beam's line and mesh values go in `Pset_MemberCommon` and `Qto_MemberBaseQuantities`, and `Pset_ReinforcementBarPitchOfBeam`, a beam's set in IFC4, is left off, as Revit leaves it off its members. In the code, usage 5 (`category_map::PURLIN_USAGE`) maps to `category_map::PURLIN_MEMBER` where §6's release mark is set.

Measured on the change:

- **What moves**, #2295's 2026 export of `rst_basic` (Measure [47613416439](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47613416439) on `3acdbbca`, exports kept) against this change's (Measure [47613473855](https://github.com/DrunkOnJava/rvt-rs/actions/runs/47613473855) on `10cbe363`, exports kept), by Tag: of 454 tagged products, exactly 102 differ, each from `IfcBeam` `BEAM` to `IfcMember` `PURLIN`. Their only set difference is `Pset_ReinforcementBarPitchOfBeam.Reference`; every other value carries over; their bodies are identical vertex for vertex. No other product differs in class, `PredefinedType`, `Name`, type, placement or sets.
- **Against Revit 2026's export** of that save (a cloud export, not checked against desktop Revit), by Tag, on 47613473855's export: class and `PredefinedType` are equal on all 372 framing elements (70 `BEAM`, 198 `JOIST`, 102 `PURLIN`, 2 `STRINGER`), and the type's class and `PredefinedType` on all. Type GlobalIds are equal on 96 of the 102 purlins; the other 6 share one `88.9x5.0CHS` type, which Revit 2026 writes twice, as an `IfcBeamType` and as an `IfcMemberType` with a GlobalId of its own, and rvt-rs's member type takes a hashed GlobalId. In `Pset_MemberCommon`, `IsExternal`, `LoadBearing`, `Reference`, `Slope` and `Span` are equal on all 102. `Roll` is equal on 6 and missing on 96, since rvt-rs writes `Roll` only where the rotation reads 0. The 2026 route writes no base quantities, so those are unchecked.
- **The same-project gate** holds a 2026 save to its 2024 and 2025 saves, where these 102 are `IfcBeam`. Griffin allowed exactly these on 2026-12-06: `CLASS_BY_RELEASE` in `tools/re/readers_across_saves.py` names `rst_basic`'s 2026 save, the change from `IfcBeam` to `IfcMember` `PURLIN`, and the count 102, and every other field of each is still compared. `tools/ci/check_same_project_projects.py` fails on any entry, change or count beyond it. Replayed on the kept exports: this change's 2026 export passes; #2295's (the purlins still `IfcBeam`) fails; a list declaring 101 fails; the 2027 save passes. The purlins' values stay scored: the gate's property check compares 562 values on the 2026 save, against 460 with the purlins as beams. Their `IsExternal` is compared under the beam set's name, equal on all 102, and the 102 names the lists compare on members are new. The only value no longer compared is `Pset_ReinforcementBarPitchOfBeam.Reference`, which no list scores and Revit leaves off members.

## 8. Revit 2025 and 2027 saves: usage 4 and 5 as on 2026 (2026-12-24)

§4 left the question open for Revit 2025: no Revit 2025 export of a sample with framing was here. One is now, made in desktop Revit, not on the cloud engines of the table above:

| File | Exporter in its header | SHA-256 |
| --- | --- | --- |
| Snowdon Towers Sample Structural, 2025 edition | | `489d936482c2f9bc8a02787a1036ad6fce480724d924a3da82227c11f153dc6c` |
| Its IFC4 export, desktop Revit 25.4.60.9 | IFC 25.4.50.6 | `f21f67fd94fa4253f20dbf8c4a8026c2e4c808ffe2e8ae114b04aa625e93fa1a` |
| `rst_basic` 2025 (Autodesk's 2025 sample) | | `5089b2c661573cef8fd0741d044535497ae8f52bdb76973ceb47626483131acb` |
| Its IFC4X3 export, desktop Revit 25.4.60.9 | IFC 25.4.50.6 | `0ca321d47f2f895268ba1da0694e34e480fa512688e5713c0603b47642070a27` |

The Snowdon files are local only (#2232): the probe's ElementIds stay with them, and what is given here is counts.

**What Revit 2025 writes.** `probe_2283_framing_usage_by_tag` on the 2025 save, scored by `framing_usage_vs_ifc.py` against that export: `framing written=942 read=942 without_usage=0`, every element paired by Tag, none of the export's beams or members left unprinted and no Tag shared.

| usage | count | Revit 25.4 |
| --- | ---: | --- |
| 3 | 313 | `IfcBeam` `BEAM` |
| 4 | 602 | `IfcBeam` `JOIST` |
| 5 | 25 | `IfcMember` `PURLIN` |
| 6 | 2 | `IfcBeam` `BEAM` |

That is §6's and §7's reading of Revit 2026, on another release, another project and a desktop export. Revit 25.4's export of `rst_basic`'s own 2025 save writes the same 372 framing elements as Revit 2026's export of its 2026 save (§6, §7): 198 `IfcBeam` `JOIST`, 102 `IfcMember` `PURLIN`, 70 `IfcBeam` `BEAM` and 2 `IfcMember` `STRINGER`, and by Tag this change's export of that 2025 save has Revit's class, `PredefinedType` and type on all 372, against 72 on `main`'s. Occurrence GlobalIds are equal on all 372, and type GlobalIds on 366 on both: the other 6 are §7's purlins of the `88.9x5.0CHS` type Revit writes twice. The counts are those §1 gives for Snowdon's Revit 2026 export (315 `BEAM`, 602 `JOIST`, 25 `PURLIN`), now by Tag.

**The change.** `fields::USAGE_CLASS_REVIT_VERSIONS` is 2025, 2026 and 2027. A 2025 save, like a 2026 one, can only be opened by its own release or a later one, so Revit 2024's `BEAM` is never its export. 2027 is taken with them: Revit 2025 and Revit 2026 agree, and so do Revit 2027's own exports, below. On a 2027 save only the type takes the `PredefinedType`, as for every member (§4).

Measured on the change against `main` (`190ad580`), locally, by Tag, on every save here with framing (Snowdon Towers Structural 2024 and 2025, `rst_basic` 2024 and 2027, `rac_advanced` 2026 and 2027, `rst_advanced` 2027, `rac_basic` 2025):

- **What moves:** Snowdon 2025's 602 usage-4 elements, `IfcBeam` `BEAM` to `JOIST` on the occurrence and its type, and its 25 usage-5 elements, `IfcBeam` `BEAM` to `IfcMember` `PURLIN`; `rst_basic` 2027's 198 to `JOIST` and 102 to `IfcMember`, the type `PURLIN`; 23 joists of `rac_advanced` 2027 and 26 of `rst_advanced` 2027 to `JOIST` types. No GlobalId changes. The members' only set difference is `Pset_ReinforcementBarPitchOfBeam.Reference`, left off as in §7. Every other export is identical but for its timestamp, and its `diagnostics.json` identical.
- **Against Revit 25.4's export** of Snowdon's 2025 save, by Tag: class, `PredefinedType`, type class and type `PredefinedType` equal on all 942 framing elements (315 before), and occurrence and type GlobalIds on all 627 that move. In `Pset_MemberCommon`, `IsExternal`, `LoadBearing`, `Reference`, `Roll`, `Slope` and `Span` are equal on all 25 purlins (`Slope` in each file's own angle unit), and `Qto_MemberBaseQuantities.Length` on all 25; the six other quantities Revit writes there rvt-rs writes on none, as it wrote none of them while they were beams. `bodies_by_class_vs_ifc.py`: `IfcMember` 25 of 25 right, `IfcBeam` 913 of 917 right and 4 close (channels Revit writes as a face set), as before.
- **The same-project gate.** The beams in `bodies_across_saves.py` are held to the 2024 save and the readers in `readers_across_saves.py` to the 2025 save, and both read `CLASS_BY_RELEASE`. With 2025, 2026 and 2027 alike, `rst_basic`'s 102 purlins move against the 2024 save on each of the three saves and against the 2025 save on none. So each entry now names the earlier save it is held to, `(project, year, earlier year)`, and each gate reads its own: `("rstbasicsampleproject", 2026, 2024)` is Griffin's entry of 2026-12-06, and `(…, 2025, 2024)` and `(…, 2027, 2024)` (the latter `IfcMember` with no `PredefinedType` on the occurrence) are added, the same 102. `bodies_across_saves.py` also finds a purlin by its type's `PredefinedType`, as a 2027 save writes it. Replayed locally with this change's exports: `rst_basic` 2025 against 2024 passes, the 102 as declared; `rst_basic` 2027 against 2024 and 2025 passes, the 102 as declared against 2024 and, against 2025, 594 values compared and equal, the 104 members' `Pset_MemberCommon.IsExternal` among them. `rst_basic` 2026 (`e7cf23a9627d3ee9…`, whose export this change leaves as it was) against 2024 and 2025 passes, the 102 as declared against 2024 and, against 2025, 594 values equal of 594. `main`'s exports fail with this list (0 moved where 102 are declared, or, on 2026, the members' sets against the 2025 save's beam sets), as they must, and `main`'s exports pass `main`'s gate as before; a list declaring 101 fails `check_same_project_projects.py`.

**Revit 2027's own exports (added the same day).** Autodesk's cloud engines exported four saves to IFC4, each with the save's own release. The exports are local only:

| Save | Exporter in the header | SHA-256 of the export | Beams and members |
| --- | --- | --- | --- |
| `rst_basic` 2025 (`5089b2c6…`) | 25.5.20.11 | `9696a2ed7b20d2b691d26db77516917bc8bfa2fc0ee6a67d11bf50f54e207b34` | 70 `BEAM`, 198 `JOIST`, 102 `PURLIN`, 2 `STRINGER` |
| `rst_basic` 2027 (`01685786…`) | 27.2.0.39 | `db76daca4318478850f8ca2ab0399f14dab0feaca0508f7c7a8f7ea439807baa` | the same |
| `rac_advanced` 2027 (`a88eb9f8…`) | 27.2.0.39 | `c5866b6416e92d83bdb1e62f822997600f7604abace462269626dd7724157204` | 14 `BEAM`, 23 `JOIST`, and mullions and stringers |
| `rst_advanced` 2027 (`d8c66ce9…`) | 27.2.0.39 | `509b1e05618af8c0b7e1e106e6f4d315efb544bd01520b0565af355ee5873e24` | 345 `BEAM`, 26 `JOIST`, 22 `BRACE`, 4 `CHORD` |

By Tag, this change's export has the class, the type's class and the type's `PredefinedType` of all 445 joists and 204 purlins in them. So 2027 has exports of its own to go by, from three projects. What differs is the 4 chords of usage 11 (§1), which §9 takes up, and the `PredefinedType` of an occurrence: 27.2.0.39 still writes it, and the exports of RE-427, by 27.3.0, don't. rvt-rs goes by the later one.

**The full Measure** ([51580029668](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51580029668), commit `00564f931` against `main`, with the samples, the BIM4LCA and Revit 2025 models and the held-out ones): four of 127 exports differ, the 2025 and 2027 saves of `rst_basic` and of `rac_advanced`. The same-project gates pass, with the two entries above.

Not measured: Revit 2025 builds before 25.4 (the Revit 2025 models' exports came from 25.0.2, RE-266, and none of them holds framing).

## 9. The chords of a truss: usage 11 is `IfcMember` `CHORD` on 2025 to 2027 saves (2026-12-24)

§4 left usage 11 a beam because Revit 2024 and Revit 2026 disagree on it, and §7 and §8 left it there. Autodesk's server has `rst_advanced` as saved by Revit 2024 to 2027, too, with the same 4 chords as in the 2019 save. Each of the last three saves was exported by its own release, on the cloud engines (local only):

| Save | SHA-256 | Exporter in the header | SHA-256 of the export |
| --- | --- | --- | --- |
| 2025 | `af7e324fcdc46518d476f2a3bb86f7f0c504a1603ad39a9a60feae24274ce204` | 25.5.20.11 | `697c4ef281f991a7e646258483d72ea67ecde0255ae6f9e21d0947f5f33d601e` |
| 2026 | `3033e3938636e44c2515e105b1b4d6a83973263258dc974dc186638c8e546f68` | 26.5.0.14 | `8c8f6385c3ee1c4ef38d2c2285538be5a2132d877b4f71990e3081076a2b3bce` |
| 2027 | `d8c66ce9dd3767a35c4f6d0ba819042012b29aa83c4359cbcbff4db7be1a388a` | 27.2.0.39 | `509b1e05618af8c0b7e1e106e6f4d315efb544bd01520b0565af355ee5873e24` |

All three write the 4 as `IfcMember` `CHORD`, on the type and on the occurrence. So on the releases of `USAGE_CLASS_REVIT_VERSIONS` usage 11 (`category_map::CHORD_USAGE`) is that. On earlier ones it stays a beam, as in Revit 2024's export of the 2019 save.

By Tag, all 397 beams and members of each of the three exports now have their class here, their type's class and `PredefinedType`, and both GlobalIds. Before, 393 had. On 2027 the occurrence has no `PredefinedType`, as for every member (§8). In the 2025 export the chords' `Span` and `Length` are the ones here, now in `Pset_MemberCommon` and `Qto_MemberBaseQuantities`. Two of them lack `Slope` and `Roll`, as they did while they were beams.

`rst_advanced` is the only file read that has chords.
