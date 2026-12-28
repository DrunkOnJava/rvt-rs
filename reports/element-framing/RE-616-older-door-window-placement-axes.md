# RE-616 — Older door and window placement axes

**Date:** 2026-12-28
**Issue:** #1158
**Result:** Revit 2015–2023 saves now write the plan X axis of an
`IfcLocalPlacement` for wall-hosted doors and windows. On Autodesk's
`rac_basic_sample_project`, 31 of the 33 doors and windows gain the axis;
the two roof-hosted skylights keep none, by owner decision.

## What was missing

The 2024-and-later branch of `recover_partition_schema_mvp` called
`attach_opening_placement_axes`, but the older branch returned without it.
The older path also did not read hand and facing flips for every opening,
and the 2024-and-later element-data transform scan is empty before Revit
2024. Applying the 2024 rule unchanged to older saves is not correct:
Revit 2019 and 2020 write the stored axis without the host wall's flip,
while Revit 2023 writes that flip, as Revit 2024 does.

## What changed

- The older branch calls the existing axis attachment after walls, wall
  layers and opening cuts are present. For saves from Revit 2015 to 2023,
  the opening's stored `InstanceInfo.m_Trf` supplies its transform through
  the same reader already used for older opening cuts. No new native field
  parser was added.
- Both flips are now read for every Door and Window, including an opening
  without a cut loop and the two refused skylights.
- On Revit 2015–2022 an opening hosted by a plain wall takes the stored axis
  reverse iff its hand flip and facing flip differ. A door bound to no plain
  wall whose native `m_hostId` names a curtain wall keeps the stored axis
  itself on Revit 2015–2022, including when its two flips differ and the
  curtain wall is flipped. The host wall's flip is not folded in, and no
  stored-host marker is written.
- On Revit 2023 and newer, a curtain-wall door reverses when exactly one of
  its two flips differing and the curtain wall being flipped is true: when
  both are true the reversals cancel. Revit 2023 also writes the stored-host
  marker, as before. Plain wall-hosted doors keep the hand/facing rule.
  Revit 2024–2027 keep their existing path, with the shared curtain-wall
  formula corrected; the 2019–2024 `rac_basic` axis values are unchanged by
  this follow-up. The split at Revit 2023 was approved by the owner
  after independent Revit 2017 and 2021 exports confirmed the older
  orientation.
- A door or window whose host is not a wall, including both roof-hosted
  skylights here, still gets no axis. The owner explicitly approved
  leaving those two out rather than extending the rule to roof hosts.

## Measured result

Autodesk's stock `rac_basic_sample_project.rvt` saves were read from the
local-only corpus (not committed). Each has 16 Doors and 17 Windows.

| Sample save | Doors / Windows | Doors + Windows with axis, before → after | Both flips read, before → after | Matches Revit's own IFC | Door / Window entities |
|---|---:|---:|---:|---|---:|
| Revit 2019 | 16 / 17 | 0 → 31 | 0 → 33 | 6 exports: 31 / 31 each | 16 / 17 each |
| Revit 2020 | 16 / 17 | 0 → 31 | 0 → 33 | 8 exports: 31 / 31 each | 16 / 17 each |
| Revit 2023 | 16 / 17 | 0 → 31 | 0 → 33 | 2 exports: 31 / 31 each | 16 / 17 each |

That is 16 Revit-authored IFC exports: six Revit 2019, eight Revit 2020,
and two Revit 2023. Each export gives 31 matching axes, zero wrong axes and
two doors/windows without an rvt-rs axis. A `MATCH` is a plan-direction
difference below `1e-6` after composing the IFC placement chain and removing
the site rotation; the test constants agree to below `1e-12`.

The 31 elements gaining an axis on each measured older save are all the
doors and windows except the two refusals:

- **Doors (16):** 422466, 423107, 425292, 430997, 431064, 431144, 431198,
  485452, 485679, 505974, 704276, 704286, 709246, 906937, 939962, 940221.
- **Windows (15):** 457479, 457534, 457542, 485432, 498006, 554383, 706288,
  735853, 736152, 736223, 736330, 744522, 744523, 744524, 744525.
- **Refused, with no axis before or after:** Window 488881 and Window
  489062 (roof host 243274). They now get their hand and facing flips.

Twenty-seven axes are the same on all older saves. Four curtain-wall-hosted
doors are reversed between 2015–2022 and 2023, matching the change in
Revit's own exports:

| Element | Revit 2019 / 2020 and rvt-rs 2015–2022 axis (X, Y) | Revit 2023 / 2024 and rvt-rs 2023 axis (X, Y) |
|---:|---|---|
| 485452 | `(+1.793358714799054e-15, -1)` | `(-1.7933587147990541e-15, +1)` |
| 704276 | `(+1, -3.2486013878951827e-15)` | `(-1, +3.2486013878951827e-15)` |
| 704286 | `(+1, -3.2486013878951827e-15)` | `(-1, +3.2486013878951827e-15)` |
| 709246 | `(+1, -3.1981113971897414e-15)` | `(-1, +3.1981113971897414e-15)` |

The other 27 axes are the same as the existing 2024 rvt-rs axis for each
element. The 2024 save had 31 axes before and after, byte-identical before
and after this change.

### Curtain-wall follow-up on 2019 `rac_advanced` and 2024

The owner's held-out measurement of #2599 found two errors: a curtain-wall
door on an older save with both the door's flips differing and the curtain
wall flipped, and a 2024–2027 curtain-wall door with both the two-flip
difference and the wall flip set. The rule was corrected to reverse a
curtain-wall door iff `includes_wall_flip && (hand_differs != wall_flipped)`,
leaving plain wall-hosted doors on the hand/facing rule (owner comment
8139646225).

Against Revit 2019's own IFC2X3 export of `rac_advanced_sample_project`
(101 `IFCDOOR` + 24 `IFCWINDOW`), rvt-rs writes 124 axes (100 doors + 24
windows) both before and after. Before the fix, four curtain-wall doors were
`OPPOSITE`; after it, all 124 written axes match the oracle (`bad=0
with_axis=124`), and 24 of 24 windows match. The 17 curtain-wall doors are
stored-unreversed in Revit's export; four of them have hand and facing flips
differing on a flipped curtain wall. The four corrected axes are:

| Element | Axis before the fix (X, Y) | Axis after the fix (X, Y) |
|---:|---|---|
| 151594 | `(+1, -3.2814155433284684e-15)` | `(-1, +3.2814155433284684e-15)` |
| 157676 | `(+1, -3.2814155433284684e-15)` | `(-1, +3.2814155433284684e-15)` |
| 157814 | `(+1, -3.2814155433284684e-15)` | `(-1, +3.2814155433284684e-15)` |
| 216844 | `(+1, -3.017527372273379e-15)` | `(-1, +3.017527372273379e-15)` |

The other 120 axes on that save are unchanged. On the 2024
`rac_advanced_sample_project` save, the same four door ids change X from
`+1` to `-1` and the Y sign flips; the other 120 axes and all stored-host
markers are unchanged. This agrees with the owner's held-out report that
the four 2024–2027 errors cleared. The 2019, 2020, 2022, 2023 and 2024
`rac_basic_sample_project` saves each keep 31 axes and zero changed axis or
flip fields before and after this follow-up.

## Oracle provenance

- **Revit 2019 (6 exports).** IFC2X3 exports of the 2019 sample opened in
  Revit 2019. Public-API parameter edits only (instance, uppercase,
  type-case and dot-predefined variants); model placement, geometry, flips
  and openings were not edited. Each export has 16 `IFCDOOR` + 17
  `IFCWINDOW`.
- **Revit 2020 (8 exports).** IFC2X3 and IFC4 exports of the 2020 sample
  opened in Revit 2020, including variants from the public API. Each export
  has 16 `IFCDOOR` + 17 `IFCWINDOW`.
- **Revit 2023 (2 exports).** A clean-room public-API add-in opened the 2023
  sample in the installed Revit 2023 (23.0.11.19) and called
  `Document.Export` for Default IFC2X3 and IFC4 CoordinationView_V2.0.
  It wrote 16 `IFCDOOR` + 17 `IFCWINDOW` in each schema. No Autodesk code
  was decompiled. The add-in and manifest were staged outside the
  repository and removed after the run.
- **Revit 2019 `rac_advanced` (1 export).** Revit 2019's default IFC2X3 export
  (IFC file header `20180216_1515(x64) - Exporter 19.0.0.405 - Default UI`)
  of `2019-rac_advanced_sample_project.rvt`, produced through the public-API
  `Document.Export` add-in used for the #2559 stair oracles. It has 101
  `IFCDOOR` + 24 `IFCWINDOW`; the oracle SHA-256 is
  `2fe56122c8f0c2fd1d2b7e96207880678ce91c79700af0f6bbb9640b1419c716`
  and the input save SHA-256 is
  `3f6ec9f4650766b84c99c8d36db54b79d35ee3e570016a64461b2859cceff7f8`.
  Both are local-only under `.tmp-rvt-verify/` (the oracle under
  `issue2559-stair-oracle/out/` and the save under
  `issue2559-stair-storey-split/samples-all/`).
- The two 2023 IFCs have SHA-256
  `2d9920d6a3760a32455644303e030933701c05ce7d6a49f700fd6cfd48171035`
  and `6180a2f6ee3b8182903ea79cd3f3e8b48112940877720626c907c6886df5280e`.
  The 2019 and 2020 exports, a pure-Python comparator, full per-element
  values and run logs are local-only under
  `.tmp-rvt-verify/issue1158-wp18-placement-axes/` and
  `.tmp-rvt-verify/revit-param-probe/`.

The owner reported independent Revit 2017 and 2021 exports of other
projects agreeing with the 2015–2022 orientation: on Revit 2017
`rac_basic`, 29 of 33 were unchanged against 2024 and four curtain-wall
doors were turned; on Revit 2021 `rac_advanced`, five curtain-wall doors
were turned and 95 doors plus 24 windows were the same. Those files were
not re-measured here. A held-out Revit 2022 run may narrow the boundary
further; the owner approved splitting at Revit 2023 for this change.

## Verification

At code commit `3c7c24629c53263db95567fab44e63306c83b54e`:

```sh
CARGO_PROFILE_DEV_DEBUG=0 \
RVT_SAMPLE_PROJECTS_DIR=<sample-projects> \
RVT_REQUIRE_CORPUS=1 \
cargo test -j 4 --test integration opening_placement_axes_before_2024 -- --nocapture
```

The integration test checks the axes, flips, stored-host markers and
refusals on the 2019, 2020, 2022, 2023 and 2024 saves; the 2022 path is
the unmeasured older rule. It passes after the follow-up (`1 passed; 0
failed; 484 filtered out; finished in 23.60s`). The pure-Python comparator
reports `bad=0 with_axis=31` on each of the 16 `rac_basic` Revit IFC exports
and `bad=0 with_axis=124` on the 2019 `rac_advanced` Revit IFC export, with
empty stderr. `rustfmt --edition 2024 --check` on the changed Rust file,
`git diff --check`, the JSON-validity check and the repository changelog
check pass. No full workspace suite or clippy run was made for the
follow-up; a fresh `cargo build --bin rvt-elements --bin rvt-ifc` succeeded.

## Evidence boundary

- Only Revit 2019, 2020 and 2023 have same-year, same-project native IFC
  oracles re-measured in this work. Saves from Revit 2016–2018, 2021 and
  2022 produce the same 31 axes as 2019/2020, but no same-year local oracle
  was read for them here. There is no Revit 2015 sample, so 2015 is not
  measured.
- The local same-year oracles cover `rac_basic_sample_project` for 2019,
  2020 and 2023, plus `rac_advanced_sample_project` for 2019. Other projects
  and years are owner-reported above. The rule is therefore conservative:
  only an opening with a stored wall host gets an axis, and only the
  pre-2024 instance-transform layout and the flip/wall rule are reused.
- The two skylights are a known remaining gap: Revit 2023's IFC does write
  an axis for them, but the 2024 rvt-rs rule and this change both refuse
  non-wall hosts. The owner decided to leave that out of this change.
- A full workspace test suite was not run. The targeted integration test,
  formatting, diff hygiene, changelog validation and real-file test
  classification were run.
