# RE-649: legacy sketched stairs write their storeys and children in the stair's own frame

**Date:** 2026-12-28
**Issue:** #2559
**Files and exports:** Autodesk `rac_advanced` 2019, exported by Revit 2019 (local only)
**Status:** storeys, flights, railings, box landings and saved-drawing stringers. Rotated, mirrored and three-or-more-storey stairs were not tried.

## 1. What was written

A pre-2021 sketched stair keeps all its storeys in one saved drawing. On the 2019
`rac_advanced` sample, five stairs repeat onto `02 - Floor`. Before this change
rvt-rs wrote each as one `IFCSTAIR` body containing both cells, with no flights,
landings or stringers. The export now has:

| IFC entity | count | relation |
|---|---:|---|
| `IFCSTAIR` | 10 | five originals and five storey copies |
| `IFCSTAIRFLIGHT` | 20 | two per stair, original and copy |
| `IFCRAILING` | 35 | including the 26 inside stair aggregates |
| `IFCSLAB` landing | 10 | one per stair, original and copy |
| `IFCMEMBER` stringer | 32 | original and copy, from the saved drawing |

Both storeys of a stair carry the same name, without a `:2` suffix. Copy stairs
carry `MultistoryCopyOf` and their own GlobalId. Revit 2019's IDs for these
legacy children are random; revit-ifc 19.2's `GUIDUtil.CreateGUID` confirms the
legacy branch does not use the deterministic sub-element key introduced for
assembled stairs. The revit-ifc 19.5 key did not reproduce the 2019 oracle IDs
either. rvt-rs therefore keeps its own stable, unique hash:
`IfcStair:LegacyStoreyCopy:<original GlobalId>:<number>`. The names match Revit;
the copy GlobalIds intentionally do not.

## 2. The frame that had to be matched

Revit records raw `StairsSym` drawing vertices relative to Revit's stair
placement origin. rvt-rs gives its stair a placement derived from its world
bounding box. The original prototype emitted raw flights and landings with
rvt-rs's placement again, shifting them away from the stair body.

For tag 172987 the rvt-rs placement is approximately
`(2.620520, -8.759561, 0)` m. Before the frame fix all 20 flights and all 10
landings across the ten exported stairs fell outside their parent body's world
bounding box. The stair body, railings and stringers already shared the parent
frame.

The fix extracts the inverse-origin/yaw operation in `saved_meshes.rs` as
`LocalFrame` / `local_points`, the same operation `local_mesh` applies to a
primitive. It converts raw symbol points by subtracting the stair's
`location_feet` and rotating by `-rotation_radians`. Conversion happens once,
from the original stair, before the storey-split copies are attached; both
copies inherit the same local geometry and receive their own placement.

After the fix tag 172987's flights occupy local x `[-0.8125, 0.8125]` m and
y `[-4.4125, 4.4125]` m; its landing uses the same x section and y
`[-0.8125, 0.8375]` m. They lie inside its body's local x
`[-0.8625, 0.8625]` m, y `[-4.4125, 4.4125]` m, z `[0, 3.8]` m. The
original stair's body, flights and landing occupy world x
`[1.75802, 3.48302]` m, y `[-13.172061, -4.347061]` m, z `[0, 3.8]` m;
the storey copy has the same shape at z + 3.8 m. All 20 flights and all 10
landings are inside their respective stair's world bounding box after the fix.
Switchback stairs are included in that count.

## 3. Landings

Landings are plain boxes spanning Revit's bevelled landing bounds. Each has its
own direct `RvtElementRecordGeometry` property set with `BodySource =
legacy_stair_landing_box`; `Pset_SlabCommon` still carries only `Reference`
and `IsExternal`. Against the complete Revit 2019 export the measured volumes
are:

| stair plan footprint | Revit bevelled landing (m³) | rvt-rs box (m³) | difference |
|---|---:|---:|---:|
| 1.625 × 1.65 m | 0.133309231 | 0.134062500 | +0.000753269 (+0.565%) |
| 2.540 × 1.165 m | 0.145676553 | 0.147955000 | +0.002278447 (+1.564%) |

Across all ten landings Revit's volume is 1.407296243 m³ and the boxes total
1.423980000 m³, +0.016683757 m³ (+1.186%). The box encloses the bevelled
prism, so its volume is slightly larger; shape and volume are not claimed as
oracle-identical.

## 4. Stringers

The 32 stringers come from the saved drawing and carry their own
`RvtElementRecordGeometry.BodySource = legacy_stair_stringer_extrusion`. With
the stair-local plus storey frame normalized, all 32 matched the Revit 2019
oracle: AABB delta 0, vertex sets within 1e-6 m, closed manifold, and total
volume 3.041926876 m³ against 3.041928524 m³ (maximum relative difference
7.85e-7). This is only the 2019 `rac_advanced` comparison. The evidence also
shows scope limits: rvt-rs writes the stringers on both storeys with stair
material, while the oracle has 16 original-storey members with their own
materials; rvt-rs's common structural properties add a geometry record and do
not reproduce oracle `Slope`/`Span` on 18 extrusions; names and type-id
suffixes differ from the oracle. Other years and geometry not represented in
this sample are not claimed.

## 5. Tests and limits

`tests/stairs_before_2024.rs` checks the 2019 sample's ten stairs, two flights
per stair, 35 railings, ten landings, equal copy names, each copy's own
distinct GlobalId, landing `BodySource`, aggregate membership, and the
original-vs-storey-copy geometry frame. No new unit tests were added; the
frozen unit-test count remains at the repository's existing total.

The untried configurations are rotated stairs, mirrored stairs, and stairs
spanning three or more storeys. The implementation applies the same
inverse-yaw conversion to both copies and does not special-case those cases,
but no local sample measured them.
