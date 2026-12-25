# RE-613: a plain wall embedded in a wall cuts an opening on Revit 2020

**Date:** 2026-12-25
**Issues:** #1158 (WP-06, old-version wall cuts and openings); follows RE-321, RE-338 and RE-554 (the opening a curtain wall embedded in a wall cuts)
**Artefacts:** Autodesk's `rac_basic_sample_project` saved by Revit 2020 (`2020-rac_basic_sample_project.rvt`, and its duplicate download `2020-racbasicsampleproject.rvt`), held locally, against Revit 2020's own IFC2X3 export of the same project (kept local, `native-rac2020-ifc2x3/rac2020-ifc2x3.ifc`); the committed Revit 2019 wall fixtures `corpus/original-walls-2019/walls-2019-{function,parameters}.rvt`
**Probe:** `examples/probe_re456_wall_cut_steps.rs` (step counts only). **Test:** `tests/wall_in_wall_opening.rs`
**Status:** positive; one construction, Revit 2020 only

## 1. What was missing

After #2506/#2520 the cut loops of walls are read on every release, and the opening a
curtain wall embedded in a wall cuts was written from RE-554. A wall of another kind
embedded in a wall was still missing its opening. On Revit 2020's
`rac_basic_sample_project`, the wall `Wall - Timber Clad:849032` runs in wall `198749`
and is named by a `WallEmbedWallGStep` of `198749`'s native record. rvt-rs wrote no
opening for it: `exported.wall_cut_openings_left_out` was empty, because the curtain-wall
path took only cutters that are curtain walls, and nothing else claimed this step.

Revit 2020's own export has the opening: `IfcOpeningElement` `849032` voiding the
building element tagged `198749`, with `Pset_OpeningElementCommon.Reference` =
`Wall - Timber Clad` (the embedded wall's type name) and no filling element.

## 2. The rule

For a `WallEmbedWallGStep` whose cutter is an `IfcWall` (not a curtain wall):

- **along the host**: the ends of the cutter wall's own location line (`m_endParams` read
  as the wall's `WallLine`), projected on the host's line. Not the cutter's record box
  and not its saved body: the cutter's own cutouts don't shorten the opening. On this
  project the line is 15.202 m long and the opening is the same 15.202 m.
- **up**: the cutter's own record box (`BoundingBoxHeight` from its placement's Z), also
  where it passes the host's top or base. Here **3.9 m**, from −1.2 m to 2.7 m.
- **across the host**: the host's thickness and half a foot beyond each face, as for a
  curtain wall's opening. The host is 0.202 m thick, the opening **0.507 m**.
- **reference**: the cutter's type name, as for the other openings. **quantities**:
  Width, Height and Depth as for a curtain wall's. **recess**: false.

So the embedded wall's location line and its record box are the only geometry the opening
is made of. It's written only where the wall's own outline is a rectangle, whatever is cut
out of it (see §3 and §4.1).

The reasons a wall cutter can still be left out are `embedded_wall_box_not_read` (no record
box read), `embedded_wall_line_not_read` (no location-line ends read),
`embedded_wall_outline_not_a_rectangle` and `embedded_wall_joined_to_another_wall`.

## 3. Why the curtain-wall outline gate didn't fit

The curtain wall path (RE-554) writes an opening only where the cutter's `WallLine` is a
`rectangle`, i.e. its record holds only rectangle steps. Wall `849032` is not: its
record carries four `WallCutoutGStep`s (its own doors and windows), so the `rectangle`
flag is false. Its own
cutouts do not shorten the opening Revit writes: Revit 2020's opening is the cutter's
full location line and full 3.9 m height. Hence a wall cutter takes the along and up
extents directly, without that gate.

It has a gate of its own instead: `WallLine::own_outline_rectangle`. `849032` has an edited
profile (an `ExtrusionGStep`), and the outline its record stores
(`VWallExtrusionHelper.m_pCurveLoops`) is a loop of four lines, two level and two plumb,
15.202 × 3.9 m. A wall passes where its record has no steps but those of a rectangle, cuts
and an edited profile of such a loop. One joined to a roof or cut by a neighbour doesn't, as
nothing here shows what Revit writes for it.

And its ends must be where its line ends. An end in a join (`VWallDriver.m_controlJoinsSet`)
passes only where the host is in that join, too: `849032` has one, with its host `198749` and
four more walls, and its other end is free. A corner with a third wall moves the end off the
line, to either side (§4.1).

## 4. Measurement

Revit 2020's IFC2X3 export (metres after its millimetre unit) against rvt-rs's IFC4
export of the same file (ifcopenshell 0.9.0.post1, `outline` in the host's frame for
rvt-rs, world boxes for Revit):

| | Revit 2020 | before | after |
|---|---:|---:|---:|
| `IfcOpeningElement`s | 35 | 33 | 34 |
| filled by a door or window | 24 | 26 | 26 |
| unfilled | 11 | 7 | 8 |
| unfilled also in Revit (same host, same box) | — | 4 | 5 |
| unfilled only in Revit | — | 7 | 6 |
| unfilled only in rvt-rs | — | 3 | 3 |
| `wall_cut_openings_left_out` | — | `{}` | `{}` |

Boxes compare as sorted extents in metres to 0.001. The new rvt-rs opening has host
`198749`, tag `849032`, reference `Wall - Timber Clad`, outline 15.202 × 3.9 m in the
host's plane and thickness 0.5068 m (the host's 0.202 m + 1 ft), matching Revit's
opening in the same host and at the same place: Revit's world box is
x 4.541…19.743, y ±0.253, z −1.2…2.7 against its host's x 0…4.541, y ±0.101; the
host-anchored map x = 2.341 − y of rvt-rs's export maps its host to 0…4.541 and its
opening to 4.541…19.743, y ±0.253, z −1.2…2.7.

Both 2020 sample downloads (`2020-rac_basic_sample_project.rvt`, sha256
`9806069b…373633`, 17,813,504 bytes; `2020-racbasicsampleproject.rvt`, sha256
`80abc5c4…de9676`, 17,793,024 bytes) give the same counts: 34 openings, 26 filled,
8 unfilled, and `left_out` empty, after the change.

The rest of the diff is the one this change does not touch: six unfilled openings
Revit's 2020 export has are missing from rvt-rs (on hosts 198694 twice, 198749, 530178,
845266 and 977133), and rvt-rs has three unfilled (on 428588, 428745, 430064) and two
filled (on 430064) whose sizes have no equal partner on the same host in Revit's
export. Those were the same before the change. The three unfilled are the pre-existing
curtain-wall / door-in-second-wall cases, not new.

**Other releases.** The committed Revit 2019 fixtures export byte-for-byte the same
model as before (timestamps aside): `walls-2019-function.rvt` and
`walls-2019-parameters.rvt` each keep their two unfilled openings (0.2×1.2×1.6 m and
0.25×1.2×1.3 m). No 2015–2018 or 2021–2023 file was run for this change, and no claim
is made for them: the step is read on all of them, but only Revit 2020's export has
been compared.

`nordic_office_curtain_walls_cut_openings_as_long_as_in_revits_export` and
`nordic_office_walls_over_a_curtain_wall_are_drawn_with_their_underside` (the RE-554
tests) pass unchanged, and the new `wall_in_wall_opening` test passes.

### 4.1 Revit 2024

Twelve of Revit's IFC exports were searched for unfilled openings that carry the ElementId
of an `IfcWall`. There are three, all in exports by Revit 2024:

| Project | Host, embedded wall | Its outline | Revit's opening | By the line and the box |
|---|---|---|---|---|
| `rac_basic` | 198749, 849032 | four sides | 15.202 × 3.9 × 0.5068 m | the same box, at the same place |
| Snowdon Towers (local only) | 619550, 698311 | thirteen sides | 6.2625 × 4.3688 × 0.6255 m, stepped | 6.1323 × 7.0104 × 0.6255 m |
| Snowdon Towers (local only) | 619550, 698364 | fourteen sides | 14.7909 × 7.8994 × 0.6255 m, stepped | 14.3723 × 7.8994 × 0.6255 m |

Revit's opening is the embedded wall's own outline. On Snowdon a box would cut 2.6 m of the
host that Revit leaves, so those two are left out and counted. Their ends differ as well.
Revit's opening for `698311` starts 0.13 m before its line, where it turns a corner; the one for
`698364` starts 0.56 m before its line and stops 0.14 m short of its end. The host is in none of
the joins at those ends.

`849032` is the same in the 2018, 2020 and 2024 saves: its steps, its four-sided sketch and its
join. Revit 2024's opening for it has a notch of 0.28 × 1.2 m at its lower corner beside the
host, where another wall joins. The notch lies outside the host, and the box is written without
it.

## 5. Files

- `src/ifc/wall_cut_openings.rs`: the wall cutter path, its two reasons and the doc bullet.
- `src/ifc/mod.rs`, `docs/export-diagnostics.md`, `docs/schemas/export-diagnostics.schema.json`:
  the reason names.
- `tests/wall_in_wall_opening.rs` (in `tests/integration/main.rs`), `tools/ci/test-targets.txt`
  (`corpus=sample-projects local=rac_basic_2020_plain_wall_embedded_in_a_wall_cuts_an_opening`:
  the hosted `sample-projects` corpus holds the 2019 and 2023 samples, not this 2020 one, so
  CI omits the test instead of reporting a vacuous skip; run locally with `--include-local`).
- `changelog.d/fixed/wall-in-wall-opening-2020.md`.

## 6. Limits and loose ends

- One project, one embedded wall opening, one release. Placed as Revit 2020 places it and
  sized as Revit 2020 sizes it; nothing here shows what 2015–2019, 2021–2023 or 2024 do
  with a plain wall cutter (2023/2024 use the saved shape for such walls).
- An outline of more than four sides is left out, though the record has it: Revit's opening
  could be written along it. A wall joined to a roof is not measured. Curtain walls keep the
  RE-554 outline gate.
- No four-sided embedded wall that turns a corner with a third wall is at hand, so what Revit
  writes there is not measured, and it's left out.
- Profile openings (the six missing) and the `rectangle` gate of their reader are
  untouched; RE-456 and the WP-06 audit cover that slice.
- In passing: in rvt-rs's export the drawn body of wall `849032` does not sit where
  Revit 2020 draws it (host-anchored it maps to −5.51…9.69 where Revit's is
  0…15.202), while the new opening does sit where Revit's is. That is a wall-placement
  question outside this opening change and was not investigated.

## 7. Clean room

Evidence is Revit 2020's own IFC2X3 export of an Autodesk sample obtained by running
Revit's public IFC export, the repo's prior reports, and the repo's committed fixtures.
No Autodesk source, decompiled Revit internals or SDK content was used.
