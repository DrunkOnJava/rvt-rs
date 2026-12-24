# RE-613: a family's swept blends from their own records

**Date:** 2026-12-24
**Issue:** #156 (sketch to solid)
**Follows:** RE-612 (sweeps, and how a sweep's profile and path are read), RE-490 (blends)
**Files:** Autodesk's sample projects saved by Revit 2019 to 2027 (26 saves held locally: `rac_basic`, `rac_advanced`, `rme_basic`, `rme_advanced`, `rst_basic`, `rst_advanced`), the 2016 to 2027 `rac_basic` sample families, and the two Revit 2014 Stertil families of `public-families.tsv` (STE1200's, #152). None is committed.
**Reader:** `FormDocument::swept_blend` and `SweptBlend::solid` (`src/research/native_form_geometry/swept_blend.rs`)
**Probe:** `probes/examples/probe_re613_family_swept_blends.rs`
**Status:** positive: every swept blend rebuilt that has a complete saved mesh matches it, at the one turn of its profiles the reader picks

## 1. The question

RE-612 reads a family's sweeps. A swept blend is a sweep whose profile changes along the path, from one sketch or profile family at the path's start to another at its end. Does it rebuild from its records, and does the result match the mesh Revit saved for it?

## 2. The records

A `SweptBlendElem` record holds:

- `m_pathSketchId` or `m_path3dId`, the path, read as a sweep's is (RE-612).
- `m_profileData`, a list of two entries, each a sweep's profile data: `m_profileSketchId` or `m_profileFamSymId`, `m_angle`, `m_xOffset`, `m_yOffset`, `m_flippedX` and `m_profileRefPlaneId`. Each profile is read as a sweep's is: a sketch stored where it stands, or a profile family's type's `m_arrProfileLoops` placed on its `ProfileRefPlane`.
- `m_pVtxConnections`, a `VtxConnections` whose `m_vtxPairSet` would pair the two profiles' vertices. On every swept blend of these files it is empty.
- `m_cutting`, and a `ParamValueSetInt` with `Visible` (-1006205).

Field names come from the class schema each file carries.

**A profile family's offset.** On two swept blends of the `rme_advanced` saves a profile family's `m_yOffset` is not 0 (0.41 ft at one end, 0.21 or 0.25 ft at the other). With the profile moved by it along its plane's y axis, both match their complete saved mesh exactly. With the profile moved the other way, both miss it by 0.82 ft. RE-612's sweeps have no non-zero offset, and no file here has a non-zero `m_xOffset` or `m_angle`, so those are still refused.

## 3. The rule

For a path of one line or one arc, and two profiles of one loop each:

- **Ends:** each profile stands across the path at one of its ends; the reader finds which end from where its plane crosses the path.
- **Correspondence:** both loops are read counter-clockwise in the section's coordinates (offset across the path, height). They must have as many curves, and pair line with line and arc with arc. Of the turns of the second loop against the first that do, the reader takes the one where the corresponding curves' starts lie nearest each other (the least sum of squared distances).
- **Sections:** the section a fraction `s` along the path is each point of the first profile moved a fraction `s` of the way to its partner on the second, each curve to its partner at the same fraction of its length.
- **Along the path:** the section is carried straight along a line, and turned about an arc's axis, as a sweep's profile is.

The volume is exact for the section's outline: the outline's points move straight with `s`, so its area is quadratic and its first moment cubic in `s`, and Simpson's rule on `s` = 0, 1/2 and 1 is the integral. On an arc, the section's rings are turned at their own radius.

## 4. Measured against the saved mesh

The oracle is each swept blend's own channel-103 `GElement`, meshed by `native_saved_mesh`, held as RE-612 holds a sweep:
- **volume:** within 0.01% of the mesh's, plus the chord allowance;
- **bounding box:** within 0.01 ft;
- **mesh vertices:** every one within 0.01 ft of the rebuilt surface;
- **surface samples:** within 0.01 ft of the mesh.

A vertex's distance is measured in the section through it: 0 exactly where it is on the surface.

| file | swept blends | built | complete mesh, matching | no mesh | profiles of different curve counts |
|---|---:|---:|---:|---:|---:|
| `rac_basic` (each of 2019 to 2027) | 5 | 4 | 0 | 4 | 1 |
| `rme_advanced` (2019, 2027) | 28 | 22 | 9 | 13 | 6 |
| `rme_basic` (2019, 2027) | 7 | 7 | 2 | 5 | 0 |
| Stertil Closed Pit SP-XP-PP (2014) | 4 | 4 | 4 | 0 | 0 |
| Stertil Closed Pit SP-XP-PP-SPL-HP (2014) | 6 | 6 | 5 | 1 | 0 |

The other projects and the sample families hold no swept blend. Every save of one project gives the same counts.

Over all 15 files that hold swept blends:
- 125 swept blends; 104 are built, none a void.
- **31 have a complete saved mesh, and all 31 match it. None differs.** Counted once per project, that's 20.
- None has a partial mesh. 73 have no saved mesh.

Over the 31 matches:
- **Mesh vertices:** within 0.000061 ft of the rebuilt surface.
- **Surface samples:** within 0.0004 ft of the mesh.
- **Bounding box:** 0.000000 ft at the printed precision.
- **Volume:** within the allowance on every one, the largest under 0.15 of it.

**The turn.** The probe also tries every turn of the second loop that pairs line with line and arc with arc, and names the turns that would match.
- On all 31, the turn the reader picks is the only one that matches.
- On 22 it is the loops as assembled (turn 0). On the 9 of the Stertil families it is not: their profiles of eight lines and four arcs match at turn 3 or 9 only.

**What the matches cover.**
- 16 are profile families of four lines on a `Path3d` of one line, and 6 profile families of four lines and four arcs on such a path, in the `rme` saves.
- 9 are sketched profiles of eight lines and four arcs on a sketched line, in the Stertil families.
- No swept blend on an arc has a saved mesh here: the 9 of the `rac_basic` saves on an arc are built and not measured.

## 5. What is refused, and why

| reason | swept blends | why |
|---|---:|---|
| profiles of different curve counts | 21 | The two profiles' loops have different numbers of curves. How Revit splits them to correspond is not read. |

Also refused by name, though none of these files has one: a path of more than one curve or an ellipse, a profile of several loops or with an ellipse, a profile not across the path at an end, two profiles at one end, a profile that reaches past the path arc's centre, a non-zero `m_angle` or `m_xOffset`, a sketch's non-zero offset, and a flipped profile.

## 6. What changes

- `native_form_geometry`: `FormDocument` keeps `SweptBlendElem` records. `FormDocument::swept_blend_ids`, `FormDocument::swept_blend`, `SweptBlend::solid` and `solid_turned`, `SweptBlendSolid` (volume, bounding box, distance to its surface, surface samples) and `swept_blend_mesh_agreement`.
- The sweep reader shares its profile and path readers with it, and reads a profile family's `m_yOffset`. No sweep's result changes: RE-612's probe gives the same output, line for line, on every file above.
- Nothing reads a swept blend in an export. `rvt-ifc`'s output is byte-identical to `main`'s, with and without `--family-extrusions`, on 2025 `rac_basic`, 2027 `rac_advanced`, 2027 `rme_advanced` and Core Interior (`SOURCE_DATE_EPOCH=0`).

## 7. Not done

- Profiles of different curve counts (21 here).
- Vertex pairs set in `VtxConnections` (none here).
- Swept blends on an arc are built but not measured: none here has a saved mesh.
- A profile's angle, x offset or flip, and a sketched profile's offsets.
- Drawing swept blends in an export.
- Revit's IFC of a swept blend. The oracle here is the saved mesh only.

## 8. Reproduce

```bash
cargo run --profile ci -p rvt-probes --example probe_re613_family_swept_blends -- "Stertil_Dock_Products_Closed Pit SP-XP-PP.rfa"
```

The probe prints one line per swept blend and tallies by verdict, by refusal, by path and by which turns match. It prints differences and counts only, no coordinate.
