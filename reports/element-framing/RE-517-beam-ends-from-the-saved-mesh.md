# RE-517: a beam ends where the mesh Revit saved for it ends

**Date:** 2026-12-21
**Issues:** #1839 (beams run to the ends of their location line; found by HWT-25), #1829; follows RE-49 (a beam's line), RE-455 (beam ends against the columns their records name) and RE-506 (beams that Revit cuts back)
**Artefacts:** Autodesk's `rst_basic` project saved by Revit 2023 and 2024 and its Snowdon Towers structural sample saved by Revit 2024; the ten BIM4LCA models with beams (Revit 2024, CC BY-SA 4.0) with their own exports
**Reference exports:** for `rst_basic`, Revit 24.3's export of the 2024 save; for Snowdon, Revit 26.5's export of the 2024 save, which it upgrades on opening. Both were made on Autodesk's cloud engine and are kept local (RE-506 §6 says how far that engine is checked). For BIM4LCA, Revit 24.0.5's published exports
**Probe and scorer:** `probes/examples/probe_joined_meshes.rs` and `tools/re/joined_meshes_vs_ifc.py`
**Status:** positive

## 1. What was wrong

rvt-rs draws a beam along its location line, which runs to the centre of the column or the beam it frames into. Revit cuts the beam back where it joins that element, and now and then runs it a little past its line. RE-455 and RE-506 found no record that says by how much.

## 2. What the saved mesh says

Revit saves a display mesh for each element, joins cut. The question #1839 left open was the faces in it that have no boundary loop: are they gaps in the beam, or faces that a join took away? Leave them out, and see whether the rest still closes: every edge used by as many triangles one way as the other.

| model | beams | mesh closes | its ends are Revit's | rvt-rs's ends are not | of those, the mesh's are |
|---|---:|---:|---:|---:|---:|
| `rst_basic`, 2024 save (local only) | 370 | 347 | 347 | 124 | 124 |
| `rst_basic`, 2023 save against the 2024 export (local only) | 370 | 347 | 347 | 134 | 134 |
| Snowdon Towers Structural, 2024 save (local only) | 942 | 938 | 937 | 387 | 386 |
| BIM4LCA, ten models (Measure [50902682971](https://github.com/DrunkOnJava/rvt-rs/actions/runs/50902682971)) | 300 | 300 | 300 | 12 | 12 |

An end is Revit's within 0.001 ft. Snowdon's one exception is within 5 cm in the mesh, and further off in rvt-rs's body. No beam that rvt-rs already had right has a closed mesh that ends elsewhere.

**The faces with no loop.** 151 of the closed meshes hold some (37 of Snowdon's, 114 of BIM4LCA's), and they close without them: there, a join took those faces away. Where a mesh doesn't close (23 beams on `rst_basic`, 4 on Snowdon), the face is a gap, and the mesh can be wrong. On `rst_basic` 14 of the 23 are braces at 45 degrees whose mesh runs on past the end that Revit cuts. So a mesh that doesn't close says nothing.

## 3. The rule

For a beam drawn along its line, on the releases whose saved meshes are read (2023 to 2027), where the mesh decodes whole and is one closed piece:

- **A prism cut square at both ends, of the body's own section, is the same beam between other ends.** Every face is an end or runs along the beam. The beam keeps its placement, line and section, and only its ends move. Its record says `BodyEndsSource` `saved_graphics_mesh`.
- **Any other mesh is another body,** and the beam is drawn from it, as a box is. On Snowdon that's 10 sloped angles whose record box is over twice their width.

A sloped beam whose curved faces are cut at a slant keeps its body, since the vertices of such a cut differ from one release to the next.

`Length`, `Span`, `Slope` and `Roll` don't change. RE-506 found Revit writing the line's length as a cut beam's `Length` on these samples.

## 4. What it changes

Beams and members (curtain mullions included) whose extents are all within 0.001 ft of Revit's, before and after, from the exports of Measure [50909353597](https://github.com/DrunkOnJava/rvt-rs/actions/runs/50909353597) and, for the 2023 and 2026 saves, [50912207453](https://github.com/DrunkOnJava/rvt-rs/actions/runs/50912207453) and [50917236018](https://github.com/DrunkOnJava/rvt-rs/actions/runs/50917236018):

| model | before | after | ends moved | drawn from the mesh |
|---|---:|---:|---:|---:|
| Snowdon Towers Structural 2024 (local only) | 555 of 942 | 941 of 942 | 377 | 10 |
| `rst_basic` 2024 (local only) | 216 of 372 | 340 of 372 | 124 | 0 |
| `rst_basic` 2023, against the 2024 export (local only) | 208 of 372 | 317 of 372 | 109 | 0 |
| `rst_basic` 2026, against Revit 2026's export of that save (local only) | 216 of 372 | 340 of 372 | 124 | 0 |
| BIM4LCA housing, concrete, as built | 374 of 378 | 375 of 378 | 1 | 0 |
| BIM4LCA housing, concrete, at permit | 374 of 378 | 375 of 378 | 1 | 0 |
| BIM4LCA housing, timber, as built | 488 of 493 | 493 of 493 | 3 | 2 |
| BIM4LCA housing, timber, at permit | 488 of 493 | 493 of 493 | 3 | 2 |

No beam on these models is further from Revit's body than before. On the ten BIM4LCA models with beams, all 300 that are drawn along their line now end where Revit's do (Measure [50913343223](https://github.com/DrunkOnJava/rvt-rs/actions/runs/50913343223), kept, by the probe and the scorer named above). `tests/beam_ends.rs` holds one of them, a beam of the concrete housing whose line is 7.6 ft too long.

## 5. What is still wrong

- **A rolled section has no rounded corners.** rvt-rs writes a steel beam's I section without the fillets between web and flange. On Snowdon the volume comes to 0.874 of Revit's on a W8x10, 0.948 on a W16x26 and 0.975 on a W18x55. The saved mesh has them, within 0.1%. This is older than this change, which uncovers it: too long a beam made up for part of it, so the beams whose volume is within 0.5% of Revit's go from 581 to 563 of 942 there, while their extents go from 555 to 941.
- **The 14 braces** of `rst_basic` keep the body along their line.
- **Beams that a column cuts on a 2023 save** (RE-122) keep that cut: 31 on `rst_basic`, 0.04 to 0.22 ft too long (RE-506). Their closed meshes end where Revit does too, so the same rule could take them.
- **Saves of 2015 to 2022.** Their saved meshes aren't read.
- **Saves of 2025 and 2027.** The rule runs on them, and no Revit export of one that holds beams is here to check it. The same project's later saves agree with its 2024 save (Measure's same-project gates).
- **A concrete frame whose columns stand at an angle to its beams,** HWT-25's case, is in no model that can be checked here.

## Reproduce

```bash
gh workflow run measure.yml --ref main -f ref=3be26bc47cbccdd9aa6adbeaebb4087dd257177f -f base=none -f nordic=true -f r2025=true \
  -f models="core-interior einhoven re1-* nordic-* r2025-*" -f scorers=none \
  -f probe=probe_joined_meshes -f probe_scorer=joined_meshes_vs_ifc
```

The samples' figures come from local runs of the same probe and scorer. Autodesk serves both projects; the exports of them can't be shared.
