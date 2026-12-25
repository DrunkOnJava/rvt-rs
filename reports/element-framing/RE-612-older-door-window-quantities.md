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

## On other projects and releases

**Against Revit 2024's own export of `rac_basic`,** by ElementId. The project is the same one in
every save, pinned in `research/autodesk-sample-projects.tsv`:

| Save | Doors with a size | Windows with a size | `Width` and `Height` equal | `Area` equal |
|---|---:|---:|---:|---:|
| 2016 to 2019, 2021 to 2023 (each) | 11 of 16 | 2 of 17 | 26 of 26 | left out |
| 2020 | 11 of 16 | 2 of 17 | 26 of 26 | 13 of 13 |

That is 208 of 208 widths and heights over the eight saves. Revit's export has the set on all 16
doors and 17 windows. rvt-rs writes none on the other 5 and 15, on the 2024 save as well, as they
are drawn at another size than their type's or their size isn't read.

**Against Revit 2025's own exports** of two more projects (local only), by ElementId: on
`rac_advanced`'s 2019 and 2023 saves 83 doors and 24 windows have a size, 214 of 214 values equal on
each, and on `rme_basic`'s 2023 save 107 doors, 214 of 214.

**On held-out projects,** of which only counts are read, a trial wrote `Area` on every release
(Measure [51783331378](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51783331378)):

| Project | Exported by | Doors and windows | `Width` and `Height` equal | `Area` equal |
|---|---|---:|---:|---:|
| House, 2022 | Revit 2022 | 15 | 30 of 30 | 0 of 15 |
| Office, 2022 | Revit 2022 | 14 | 28 of 28 | 0 of 14 |
| `modelo_bim`, 2023 | Revit 26.2 | 11 | 22 of 22 | 11 of 11 |
| Warmond, 2021 | Revit 2021, then another tool | 250 | 500 of 500 | 250 of 250 |
| House, 2027 | Revit 2027 | 15 | 30 of 30 | 0 of 15 |
| Office, 2027 | Revit 2027 | 14 | 28 of 28 | 0 of 14 |

Revit 2022 writes an `Area` that isn't the product, as Revit 2027 does (RE-346), so it's left out
there. The 2023 file has another release's export and the 2021 one went through another tool, so
neither settles its release, and `Area` is left out on them, too.

**On every model of Measure** (run
[51786898714](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51786898714), with four other changes
of the same day) `Area` is written on Revit 2020 alone, of the files from before 2024. 80 more widths
and heights equal Revit's on three of those projects, the 2022 house (30) and office (28) and
`modelo_bim` (22), and none differs. On Warmond, counted apart, 500 of 500 do. No measured value gets
worse.

## Evidence boundary

- RAC saves for 2016–2023 were read for the 32-bit type layout.
  Exports of the 2019, 2021, 2022 and 2023 saves produced Width and
  Height for instances whose drawn symbol and type agree. Those years
  have no same-year Revit base-quantity oracle of this project, so Area
  stays omitted on them.
- Drawn size different from type size is left unmeasured. The RAC
  2016–2020 sample includes a window whose type is 3.313648 ft square
  while its drawn symbol and cut loop are 4.921260 × 8.858268 ft.
  No quantity is fabricated for that mismatch. Two RAC 2020 door
  instances whose drawn symbol lacks Width/Height but whose cut loop
  equals the type are covered by the conservative cut-loop equality
  fallback.
- Revit 2015 is not claimed: no 2015 fixture is available.
- An `Area` that Revit 2023 itself exported is still missing. If it
  confirms Area = Width × Height for equal-size pairs, only 2023 would
  be added to the equal-pair Area list.

## Verification

- `tests/door_window_base_quantities.rs` holds rvt-rs's export of
  [`corpus/original-door-window-2020`](../../corpus/original-door-window-2020/README.md)
  to Revit 2020's own export beside it: two doors and two windows of
  four different sizes, which WallanceLee made for this. All twelve
  widths, heights and areas are equal. CI runs it.
- Full integration suite at the development snapshot: 469 passed,
  0 failed. On the B-based publication branch the targeted test
  passed (1 passed, 0 failed; 460 filtered) and `cargo build --bin
  rvt-ifc` passed.
- `cargo clippy --bin rvt-ifc --test integration -- -D warnings`
  reaches only the pre-existing unrelated
  `clippy::manual_range_contains` at
  `src/research/partition_area_boundaries.rs:244`; allowing that
  lint makes the run pass.
