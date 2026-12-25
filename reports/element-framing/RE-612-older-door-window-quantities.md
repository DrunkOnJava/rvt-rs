# RE-612 — Older door and window base quantities

**Date:** 2026-12-25
**Issue:** #1158
**Result:** the pre-2024 export path now writes door and window base
quantities when the drawn symbol proves the same size as its type.
On a local Revit 2020 fixture this matches Revit's own values for all
17 measured instances.

## Measured result

The local Autodesk sample `original-door-window.rvt` (not committed;
SHA-256
`60db0271da081210a710bd13afb4bad1d01abd967964afdcb6909ba88e258251`)
was exported with Revit 2020 and with rvt-rs.

| IFC quantity set | Count | Width (m) | Height (m) | Area (m²) |
|---|---:|---:|---:|---:|
| `Qto_DoorBaseQuantities` | 11 | 0.800 | 2.100 | 1.680 |
| `Qto_WindowBaseQuantities` | 6 | 1.010 | 1.010 | 1.0201 |

Revit's own export and the patched rvt-rs export agree on those 17
sets. Before the patch the older path wrote no base quantity sets, so
neither the six windows nor any Area value was present.

## What changed

- The existing 32-bit type Width/Height reader is selected for
  `DOOR_TYPE_SIZE_32BIT_REVIT_VERSIONS`, the 2016–2023 save layout
  sampled in this work. The modern 64-bit reader is unchanged.
- The older path now attaches `DRAWN_SIZE_FIELDS`. It uses the drawn
  symbol's own readable Width/Height when present. If those lengths
  are unreadable, it uses the measured cut-loop extents only when they
  equal the type's Width/Height within `1e-9`; otherwise it writes no
  quantity. The modern path is unchanged.
- Area is enabled only for an equal-size pair that was verified on
  the same instance. The existing 2024–2026 list is unchanged.
  `DOOR_WINDOW_EQUAL_SIZE_AREA_REVIT_VERSIONS` contains only 2020,
  the year with a same-version oracle. The global
  `m_drawn_area_left_out` marker is not cleared.

## Evidence boundary

- RAC saves for 2016–2023 were read for the 32-bit type layout.
  Exports of the 2019, 2021, 2022 and 2023 saves produced Width and
  Height for instances whose drawn symbol and type agree. Those years
  have no same-year Revit base-quantity oracle here, so Area stays
  omitted on them.
- Drawn size different from type size is left unmeasured. The RAC
  2016–2020 sample includes a window whose type is 3.313648 ft square
  while its drawn symbol and cut loop are 4.921260 × 8.858268 ft.
  No quantity is fabricated for that mismatch. Two RAC 2020 door
  instances whose drawn symbol lacks Width/Height but whose cut loop
  equals the type are covered by the conservative cut-loop equality
  fallback.
- Revit 2015 is not claimed: no 2015 fixture is available.
- A 2023 Area oracle is pending. If it confirms
  Area = Width × Height for equal-size pairs, only 2023 would be
  added to the equal-pair Area list.

## Verification

- `tests/door_window_base_quantities.rs` is an opt-in integration
  test. It skips unless `RVT_DOOR_WINDOW_2020_FIXTURE` names a file
  with the SHA-256 above, then checks all 17 sets and their exact
  widths, heights and areas.
- Full integration suite at the development snapshot: 469 passed,
  0 failed. On the B-based publication branch the targeted test
  passed (1 passed, 0 failed; 460 filtered) and `cargo build --bin
  rvt-ifc` passed.
- `cargo clippy --bin rvt-ifc --test integration -- -D warnings`
  reaches only the pre-existing unrelated
  `clippy::manual_range_contains` at
  `src/research/partition_area_boundaries.rs:244`; allowing that
  lint makes the run pass.
