# RE-615 — Room Height and NetVolume before 2024

**Date:** 2026-12-26
**Issues:** #1158 (room quantities missing from older exports); approved for publication by the owner in [#1158, comment 8071328441](https://github.com/DrunkOnJava/rvt-rs/issues/1158#issuecomment-8071328441) as RE-615
**Artefacts:** Autodesk's `rac_basic_sample_project` saved by every Revit release 2016 to 2027 (14 rooms on every save), read through the local `sample-projects` corpus; exports of upstream main `78c4d219` and of this change; for §3's second table, `rac_basic_sample_project` saved by 2015, `rac_advanced_sample_project` saved by 2015 to 2023 and BIM-Speed's Vitoria "before" (Revit 2018, CC BY 4.0), with exports by Revit 2017, 2018 and 2021
**Runs:** local exports on 2026-12-26 and the focused tests `tests/room_height_before_2024.rs` and `tests/room_net_volume_before_2024.rs` with `RVT_REQUIRE_CORPUS=1`
**Result:** positive: on every measured stock RAC save from 2016 to 2023, all 14 rooms gain the quantity they lack in main, each equal room-for-room to main's 2024 export; the 2024 to 2027 exports are unchanged. Where an export by Revit has the rooms, the volume is that of Revit's own room body, to 0.003 %: on the 91 of `rac_advanced` (saves of 2015 to 2020), the 73 of a Revit 2018 project and the 14 of `rac_basic` (2016 to 2023). In the 2015 save of `rac_basic` it is on 11, and the other three rooms have one edge further out.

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

**Height.** `ROOM_HEIGHT_REVIT_VERSIONS` becomes `2015..=2027`.
`attach_room_heights` passes the native reader's `NATIVE_RELEASES` (`2015..=2027`)
instead of the default `2023..=2027`, and the old 32-bit path now calls it after
`attach_room_outlines` as the newer path already did. The extraction of `m_height`
and the two-face condition are unchanged.

**NetVolume.** `ROOM_PRISM_REVIT_VERSIONS` is widened to 2015 to 2027, so the prism
rooms of the older saves get RE-296's outline area times height. For uneven (non-prism)
rooms on 2015 to 2022, `saved_meshes.rs` reads only the closed saved mesh's volume into
`NetVolume` (`ROOM_MESH_VOLUME_REVIT_VERSIONS = 2015..=2022`); the room keeps the body,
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

### Held to Revit's own room bodies

*(Added by the maintainer on 2026-12-25, with Revit 2015, whose saves hold the same.)*

Three exports by Revit 2017, 2018 and 2021 have these projects' rooms. They have no base quantities, but each
room has its body, whose volume and height can be measured. Rooms are paired by GlobalId.

| save | Revit's export | rooms | volume is the body's | height is the body's |
|---|---|---:|---|---|
| `rac_advanced`, each of 2015 to 2020 | Revit 2021, of the project as it was up to 2020 (`research/rac-advanced-export.tsv`) | 91 | 91, at most 0.003 % off | 91 |
| Vitoria "before", 2018 | Revit 2018 | 73 | 73, within 0.001 % | 73 |
| `rac_basic`, each of 2016 to 2023 | Revit 2017 (RE-326 §5) | 14 | 14, at most 0.001 % off | 1 |
| `rac_basic`, 2015 | the same | 14 | 11 | 1 |

- **The other 13 of `rac_basic`** are under a ceiling: the body is 0.59 to 1.97 m lower than the room's
  height, which is what `Height` is (RE-255).
- **Three rooms of `rac_basic` 2015**, 101, 105 and 201, are 0.63, 0.20 and 0.10 % larger than in Revit
  2017's export. The 2015 save has one edge of each room 39 mm (101) or 15 mm (105 and 201) further out than
  the 2016 save, and that edge accounts for the difference. All their other corners are the same.
- **`rac_advanced` was edited** before its 2021 save. Its saves of 2021 to 2023 have the 2024 save's values on
  all 91 rooms.

A room of 2015 to 2022 whose mesh can't be used has no `SavedMeshRefusal`: its body is that of its outline
either way.

## 4. Tests and checks

On the combined branch, with the read-only local `sample-projects` corpus:

- `tests/room_height_before_2024.rs`: 1 passed, 0 failed (2019 and 2022 saves compared
  and pinned against 2024); `tests/room_net_volume_before_2024.rs`: 1 passed, 0 failed
  (2019, 2021, 2022 and 2023, which CI fetches, compared and pinned against 2024).
- Per-file `rustfmt --edition 2024 --check` passes for every changed Rust file.
- `changelog.d` has one fragment for each quantity; `changelog.py check` passes.
- `tools/ci/verify-real-files.sh --check-only` reports every `tests/*.rs` target
  classified and merged; `git diff --check` is clean.

## 5. Limits

- The first table's baseline is rvt-rs main's own 2024 output, which agrees with the Revit
  exports recorded in RE-255 and RE-296; it is not a new Revit oracle. The second table's is.
- An Area has no `Height` on these releases: no export at hand measures it (RE-317).
- Measure ([run 51823956677](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51823956677), 2026-12-25)
  held this to projects it wasn't made on. Two small ones, saved and exported by Revit 2022, have four rooms
  each: all 8 have Revit's `Height` and `NetVolume`. A Revit 2021 model whose IFC went through another tool,
  and is counted apart, has 179 rooms with a `Height`, all equal. That IFC has no `NetVolume` on any room, and
  rvt-rs writes 170. The other held-out exports have no base quantities.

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
