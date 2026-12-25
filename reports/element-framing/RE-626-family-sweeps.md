# RE-626: a family's sweeps from their own records

**Date:** 2026-12-24
**Issue:** #156 (sketch to solid)
**Follows:** RE-327 (extrusions), RE-391 and RE-392 (revolutions), RE-490 (blends), RE-611 (ellipses)
**Files:** Autodesk's sample projects saved by Revit 2019 to 2027 (26 saves held locally: `rac_basic`, `rac_advanced`, `rme_basic`, `rme_advanced`, `rst_basic`, `rst_advanced`), the 2016 to 2027 `rac_basic` sample families, and the two Revit 2014 Stertil families of `public-families.tsv` (STE1200's, #152). None is committed.
**Reader:** `FormDocument::sweep` and `Sweep::solid` (`src/research/native_form_geometry/sweep.rs`)
**Probe:** `probes/examples/probe_re626_family_sweeps.rs`
**Status:** positive: every sweep rebuilt that has a complete saved mesh matches it, with a sketched profile or a profile family; corners at an arc are held to partial meshes only

## 1. The question

`native_form_geometry` rebuilt extrusions, revolutions and blends, and RE-327 §8 lists sweeps as not done. Does a sweep rebuild from its records, and does the result match the mesh Revit saved for it?

## 2. The records

A `SweepElem` record holds:

- `m_pathSketchId`, the `VarSketch` of a sketched path, or `m_path3dId`, a `Path3d` element. A `Path3d` stores its curves itself: `m_curveLoops` points to `CurveLoop`s whose `m_curves` are `GLine` and `GArc` objects, read as an extrusion's stored loops are.
- `m_profileData`: `m_profileSketchId`, the profile's `VarSketch`, or `m_profileFamSymId`, a profile family's type; `m_angle`, `m_xOffset`, `m_yOffset` and `m_flippedX`; and `m_profileRefPlaneId`, the profile's plane.
- `m_cutting`, `m_isTrajSegmented` and `m_maxSegmentAngle`, and a `ParamValueSetInt` with `Visible` (-1006205), as an extrusion has.

A sketch's curves are the `CurveElem` records whose `SketchMembership` names the sketch, in the family's coordinates, as for an extrusion.

A profile family's type is a `FamilySymbol` record in the family's own document. Its `m_arrProfileLoops` points to `CurveLoop`s of `GLine` and `GArc` objects: the profile's curves in the profile's own coordinates, in the plane z = 0, for the type's parameter values. The profile family's document is not read.

The profile's plane is a `ProfileRefPlane` record. It holds `m_attachmentPoint`, a point on the path, and a `Plane` whose `m_xVec` and `m_yVec` span the profile's plane, which is across the path there.

Field names come from the class schema each file carries. On 2015 to 2023 the ids are the 4-byte `Identifier` (RE-280).

On the 1,764 sweeps of the files above, `m_angle`, `m_xOffset` and `m_yOffset` are 0 on every one. `m_flippedX` is set on 6, all with a profile family, and `m_isTrajSegmented` on 6.

## 3. The rule

**The profile's place.**
- A sketched profile is stored where it stands. It lies in a plane across the path, and not necessarily on the path: on Stertil's sweep 4827 its curves are about 0.8 ft to the side of the path line.
- A profile family's point `(u, v)` stands at the `ProfileRefPlane`'s `m_attachmentPoint` plus `u` along its plane's `m_xVec` and `v` along its `m_yVec`.

Either way the rule does not assume where on the path the profile stands: it finds where the profile's plane crosses the path. The plane can cross it more than once, as on a path shaped like a U. Then the profile stands at the crossing where the plane's `m_attachmentPoint` is (§4).

For a path that lies in one plane and is one chain of lines and arcs, open or closed:

- **Placement:** each point of the profile keeps its offset across the path (along the path plane's normal crossed with the tangent) and its height above the path's plane.
- **Lines:** the profile is carried straight along each line.
- **Arcs:** around each arc the profile is turned about the arc's axis.
- **Corners:** where two curves meet at an angle, both are cut on the plane that halves the angle (a mitre). Where curves meet tangentially, the cut is the plane across the tangent. At a mitre on an arc, the arc's solid runs on about its centre, or stops short, to the cut plane: each ring of the profile at radius `r` meets that plane at its own angle.
- **Ends:** an open path is capped by the profile at both ends.

The volume is exact without a mesh:
- the profile's area times the length its centroid runs, on a line between its cut planes;
- the same on an arc, by Pappus, at the centroid's radius;
- at a mitre on an arc, the integral over the profile of `r` times the angle at which the ring of radius `r` meets the cut plane, by Green's theorem.

## 4. Measured against the saved mesh

The oracle is each sweep's own channel-103 `GElement`, meshed by `native_saved_mesh`, as RE-327 holds an extrusion. A sweep matches when:
- **volume:** within 0.01% of the mesh's, plus what chords 0.001 ft deep can lose (on a path's arc, the arc turned at the profile's nearest radius);
- **bounding box:** within 0.01 ft;
- **mesh vertices:** every one within 0.01 ft of the rebuilt surface;
- **surface samples:** within 0.01 ft of the mesh.

The distance from a vertex to the surface is computed exactly: the vertex is placed on the path piece whose cut planes hold it, and its offset and height are measured against the profile.

| file | sweeps | built | of them voids | complete mesh, matching | partial mesh | no mesh | with a profile family: built, matching | profile open | path not planar | profile flipped | segmented path |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `rac_basic` (each of 2019 to 2027) | 50 | 50 | 4 | 9 | 22 | 19 | 2, 1 | 0 | 0 | 0 | 0 |
| `rac_advanced` (2019, 2021, 2026, 2027) | 32 | 27 | 2 | 9 | 12 | 6 | 7, 6 | 5 | 0 | 0 | 0 |
| `rme_advanced` (2019, 2027) | 308 | 302 | 0 | 59 | 55 | 188 | 228, 41 | 0 | 1 | 2 | 3 |
| `rme_basic` (2019, 2027) | 180 | 178 | 0 | 34 | 30 | 114 | 109, 21 | 0 | 1 | 1 | 0 |
| `rst_advanced` (2019, 2027) | 54 | 54 | 0 | 6 | 0 | 48 | 5, 5 | 0 | 0 | 0 | 0 |
| `rst_basic` (each of 2019 to 2024, and 2027) | 8 | 8 | 0 | 7 | 1 | 0 | 5, 5 | 0 | 0 | 0 | 0 |
| Stertil Closed Pit SP-XP-PP (2014) | 18 | 18 | 0 | 13 | 0 | 5 | 0, 0 | 0 | 0 | 0 | 0 |
| Stertil Closed Pit SP-XP-PP-SPL-HP (2014) | 28 | 28 | 6 | 16 | 0 | 12 | 0, 0 | 0 | 0 | 0 | 0 |

The sample families hold no sweep. Every save of one project gives the same counts.

Over all 28 files that hold sweeps:
- 1,764 sweeps; 1,728 are built, 50 of them voids.
- **393 have a complete saved mesh, and all 393 match it. None differs.**
  - 191 have a sketched profile and 202 a profile family.
  - Counted once per project, that's 74 and 79.
- 423 have a saved mesh with a face `native_saved_mesh` does not decode (RE-224). They are not an oracle, but every vertex of the faces that do decode lies on the rebuilt solid, the farthest 0.000632 ft from it (0.000000 on the 142 with a profile family).
- 912 have no saved mesh (hidden, or a void).

Over the 393 matches:
- **Mesh vertices:** each is on the rebuilt surface (0.000000 ft at the printed precision).
- **Surface samples:** within 0.00098 ft of the mesh with a sketched profile, and within 0.0017 ft with a profile family. The mesh tessellates arcs with 0.001 ft chords, and the profile families' profiles hold many small arcs.
- **Bounding box:** within 0.000943 ft.
- **Volume:** the difference is within the allowance on every one, the largest under 0.9 of it.

By the path's kind:

| path | built | complete mesh, matching | partial mesh, on the solid | no mesh |
|---|---:|---:|---:|---:|
| sketch, one line | 356 | 170 | 0 | 186 |
| sketch, several curves | 425 | 31 | 261 | 133 |
| `Path3d`, one line | 716 | 152 | 0 | 564 |
| `Path3d`, several curves | 231 | 40 | 162 | 29 |

The paths of several curves include mitred corners, arcs and closed paths: on `rac_basic`, closed paths of four lines and paths of one to three arcs; on `rme_advanced`, `Path3d`s of two lines and an arc.

### A plane that crosses the path twice

On 24 sweeps, counted once per project, the profile's plane crosses the path in two places: 16 of `rac_basic`, 4 of `rac_advanced`, and 2 each of `rme_advanced` and `rme_basic`. On 23 of them the profile stands at the first of the two along the path. On the other, void 1066016 of `rac_basic`, it stands at the second, 3.8 ft away, on the other leg of a U. It has no saved mesh, so none of the matches above shows it.

The file says which of the two it is. On 37 saves of the six projects from Revit 2015 to 2027, each of the 2,411 sweeps that get that far names a `ProfileRefPlane`, with a sketched profile too, and its `m_attachmentPoint` is on one of the crossings to within 0.000001 ft. 19 of the 24 have a partial mesh, and its vertices lie on the solid that stands there.

### Corners at an arc

On these files 12 distinct sweeps have a path where an arc meets another curve at an angle, turning from 1.9e-4 to 1.08 rad. Seven are built; the other five have a profile that does not close (§5).
- **No complete mesh:** none of the 12 has a complete saved mesh, so none is held to the full measure.
- **Partial meshes:** three have partial meshes (sweep 1022686 of the `rac_basic` saves, with four such corners turning 0.03 to 0.35 rad, and sweeps 291911 and 291925 of the `rac_advanced` saves, with one of 0.087 rad).
  - On each corner, 87 to 357 of the decoded vertices lie within 0.0001 ft of the mitre plane.
  - Every decoded vertex lies on the rebuilt solid, the farthest 0.000632 ft. That one is not at a corner: it is at a tangent joint, inside the profile's circle by less than the chord depth the mesh uses.
- **Volume:** the length each profile point runs, mitres included, was computed again, apart from the reader, by intersecting each piece's offset line or circle with its two cut planes. On sweep 1022686 the two agree within 4e-13 ft at every offset tried.

So the corner rule is measured on partial meshes only. Counted on every save, 17 built corner sweeps have a partial mesh and 36 have none.

## 5. What is refused, and why

| reason | sweeps | why |
|---|---:|---|
| profile open | 20 | Five sweeps of the `rac_advanced` saves whose profile is one arc 0.000196 ft short of a circle, which the loop reader does not close (it joins ends within 0.0001 ft). They have no saved mesh, so closing it is not measured. |
| profile flipped | 6 | `m_flippedX` is set. Three distinct sweeps, all with a profile family, and their saved meshes are partial: the decoded vertices lie on the solid whether the profile is mirrored across its y axis or not, so these files do not tell which rule Revit follows. |
| segmented path | 6 | `m_isTrajSegmented`, with `m_maxSegmentAngle` π/8: three distinct sweeps of the `rme_advanced` saves, whose path is two lines and an arc and whose meshes are partial. Three rules were tried and none fits: the arc kept smooth (decoded vertices up to 0.039 ft off), equal chords on the arc each turning at most π/8 (0.067 ft), and the same with the corners outside the arc (0.052 ft). |
| path not planar | 4 | The path's curves are not in one plane. |

An ellipse in the path would be refused by name; none of these files has one. An ellipse in the profile is read (RE-611): reading it adds 16 matching sweeps over these files.

## 6. What changes

- `native_form_geometry`: `FormDocument` keeps `SweepElem`, `Path3d`, `FamilySymbol` and `ProfileRefPlane` records. `FormDocument::sweep_ids`, `FormDocument::sweep`, `Sweep::solid`, `SweepSolid` (volume, bounding box, distance to its surface, surface samples) and `sweep_mesh_agreement`, which holds a sweep to a mesh as `mesh_agreement` holds extrusions.
- Nothing reads a sweep in an export. `rvt-ifc`'s output is byte-identical to `main`'s, with and without `--family-extrusions`, on 2025 `rac_basic`, 2027 `rac_advanced`, 2027 `rme_advanced` and Core Interior (`SOURCE_DATE_EPOCH=0`).

## 7. Not done

- Corners at an arc are measured on partial meshes only.
- An arc in the path that turns by more than half a circle, a full circle among them. It's built, and no sweep on the 37 saves of §4 has one, so that isn't measured.
- Flipped profiles, segmented paths and a profile one arc short of a circle.
- Paths that aren't planar.
- A non-zero profile angle or offset (none here). These are refused by name.
- A profile family's type is read for its stored loops. Its own document, and what a type's parameters would change, is not.
- Drawing sweeps in an export: `--family-extrusions` draws an instance only from extrusions.
- Revit's IFC of a sweep. The oracle here is the saved mesh only.

## 8. Reproduce

```bash
cargo run --profile ci -p rvt-probes --example probe_re626_family_sweeps -- rac_basic_sample_project.rvt
```

The probe prints one line per sweep and tallies by verdict, by refusal, by path kind and by profile kind. It prints differences and counts only, no coordinate.
