# RE-615 — Room Height and NetVolume before 2024

**Date:** 2026-12-26
**Issues:** #1158 (room quantities missing from older exports); approved for publication by the owner in [#1158, comment 8071328441](https://github.com/DrunkOnJava/rvt-rs/issues/1158#issuecomment-8071328441) as RE-615
**Artefacts:** Autodesk's `rac_basic_sample_project` saved by every Revit release 2016 to 2027 (14 rooms on every save), read through the local `sample-projects` corpus; exports of upstream main `78c4d219` and of this change
**Runs:** local exports on 2026-12-26 and the focused tests `tests/room_height_before_2024.rs` and `tests/room_net_volume_before_2024.rs` with `RVT_REQUIRE_CORPUS=1`
**Result:** positive: on every measured stock RAC save from 2016 to 2023, all 14 rooms gain the quantity they lack in main, each equal room-for-room to main's 2024 export; the 2024 to 2027 exports are unchanged.

## 1. The gap

On upstream main `78c4d219`, `rvt-ifc` writes the two space base quantities on
`rac_basic` as follows:

| save releases (one file each) | rooms | rooms with `Qto_SpaceBaseQuantities.Height` | rooms with `Qto_SpaceBaseQuantities.NetVolume` |
|---|---:|---:|---:|
| 2016, 2017, 2018, 2019, 2020, 2021, 2022 | 14 each | 0 | 0 |
| 2023 | 14 | 0 | 9 (105 and 201 to 208) |
| 2024, 2025, 2026, 2027 | 14 each | 14 | 14 |

The existing rules are RE-255 (`Height` from the room's native `RoomElem.m_height`
where the record holds at least two `Face` objects) and RE-296 (the prism's outline
area times height, and the closed saved mesh's volume for other rooms). They were
measured on Revit 2024 and later, and both were gated to those releases; the old
32-bit element-record path also never called `attach_room_heights`.

## 2. What changes

**Height.** `ROOM_HEIGHT_REVIT_VERSIONS` becomes `2016..=2027`.
`attach_room_heights` passes the native reader's `NATIVE_RELEASES` (`2015..=2027`)
instead of the default `2023..=2027`, and the old 32-bit path now calls it after
`attach_room_outlines` as the newer path already did. The extraction of `m_height`
and the two-face condition are unchanged.

**NetVolume.** `ROOM_PRISM_REVIT_VERSIONS` is widened to 2016 to 2027, so the prism
rooms of the older saves get RE-296's outline area times height. For uneven (non-prism)
rooms on 2016 to 2022, `saved_meshes.rs` reads only the closed saved mesh's volume into
`NetVolume` (`ROOM_MESH_VOLUME_REVIT_VERSIONS = 2016..=2022`); the room keeps the body,
outline and materials its stored solid already gave it (RE-529). On 2023 this mesh
volume was already read; the five newly filled rooms are the prism rooms.

No other room fields, areas, GrossVolume, geometry or elements are changed.

## 3. Measured

Both changes together were exported for all 12 stock RAC saves and compared with fresh
exports of main `78c4d219` (identical file bytes on both sides of this comparison):

| save releases (one file each) | Height main → change | NetVolume main → change |
|---|---|---|
| 2016–2022 | 0 → 14 of 14 each | 0 → 14 of 14 each |
| 2023 | 0 → 14 of 14 | 9 → 14 of 14 |
| 2024–2027 | 14 of 14, unchanged | 14 of 14, unchanged |

Every new value equals the corresponding room's value in main's existing 2024 export.
For `Height` that is 4.0 m on rooms 101–104 and 106, 2.7 m on 105, and 6.5 m on
201–208. For `NetVolume` the values range from 5.564 m3 on room 102 to 195.926 m3 on
room 101. Every room graph on every save 2016 to 2024 has positive finite `m_height`
and exactly two `Face` objects; the three stored heights are identical in each release.

Canonical STEP comparison (referenced entity shapes, OwnerHistory excluded):

- `Height`: 2016–2022 each add only `IFCQUANTITYLENGTH` +14, `IFCELEMENTQUANTITY` +14
  and `IFCRELDEFINESBYPROPERTIES` +14. On 2023 the five rooms without a set gain a set
  with `Height`; the nine existing sets (rooms 105 and 201–208) keep their set and
  relationship GlobalIds and their existing `NetVolume` values, and each gains `Height`.
  The canonical change there is `IFCQUANTITYLENGTH` +14, with
  `IFCELEMENTQUANTITY` and `IFCRELDEFINESBYPROPERTIES` each +14/−9 because the nine
  existing shapes are replaced by enlarged shapes.
- `NetVolume`: 2016–2022 each add only `IFCQUANTITYVOLUME` +14, `IFCELEMENTQUANTITY`
  +14 and `IFCRELDEFINESBYPROPERTIES` +14. On 2023 the five new prism rooms add those
  three entity types +5 each; all nine existing values are unchanged.
- 2024–2027: no canonical change at all, for either quantity, on any of the four saves.

## 4. Tests and checks

On the combined branch, with the read-only local `sample-projects` corpus:

- `tests/room_height_before_2024.rs`: 1 passed, 0 failed (2019 and 2022 saves compared
  and pinned against 2024); `tests/room_net_volume_before_2024.rs`: 1 passed, 0 failed
  (2016 and 2022 plus 2023, compared and pinned against 2024).
- Per-file `rustfmt --edition 2024 --check` passes for every changed Rust file.
- `changelog.d` has one fragment for each quantity; `changelog.py check` passes.
- `tools/ci/verify-real-files.sh --check-only` reports every `tests/*.rs` target
  classified and merged; `git diff --check` is clean.

## 5. Limits

- The measurement is one stock sample project family (`rac_basic`, 14 rooms) on each
  release 2016 to 2027. It is not evidence for arbitrary room shapes or for 2015.
- We have no independent Revit-authored IFC export with rooms for 2016–2023. The
  comparison baseline is rvt-rs main's own 2024 output, which agrees with the Revit
  exports recorded in RE-255 and RE-296; it is not a new Revit oracle.
- The owner reports that held-out Measure models include two small projects saved and
  exported by Revit 2022 with four rooms each that have a `Height`, and a Revit 2021
  model with 179 rooms whose IFC went through another tool and is counted apart. Those
  counts will be added here after Measure runs on the pull request; this report does
  not claim them as measurements.

## 6. Reproduce

Build `rvt-ifc` and export each sample with `rvt-ifc <save>.rvt -o <out>.ifc`, then
count `Qto_SpaceBaseQuantities` on each `IFCSPACE` and compare canonical entity shapes
before and after. Run the two focused tests with:

```bash
RVT_REQUIRE_CORPUS=1 RVT_SAMPLE_PROJECTS_DIR=<sample-projects-dir> \
  cargo test --test integration room_height_before_2024 -- --nocapture
RVT_REQUIRE_CORPUS=1 RVT_SAMPLE_PROJECTS_DIR=<sample-projects-dir> \
  cargo test --test integration room_net_volume_before_2024 -- --nocapture
```
