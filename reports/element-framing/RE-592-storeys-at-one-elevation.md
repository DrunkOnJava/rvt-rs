# RE-592: two building stories at one elevation are two storeys

**Date:** 2026-12-24
**Issue:** #2500; follows RE-24 (a Level's name and elevation), RE-107 and RE-118 (which Levels are storeys)
**Files:** `corpus/original-furniture-2020`, two projects that WallanceLee made with Revit 2020 (Apache-2.0), each with Revit 2020's own export. Revit 2024's export of both, made in Autodesk's cloud, and `rac_basic`'s saves (local only)
**Reader:** `src/research/partition_level_records.rs` (`native_levels_agree`)
**Status:** Positive on one person's two small files: 12 of 12 elements are on the storey of Revit 2024's export, where none had one. No other file here has two building stories at one elevation.

## 1. What was wrong

rvt-rs reads a Level's name and elevation from a block that names the Level. A block read in the wrong place could give two Levels one elevation, so a file with two building stories at one elevation had none of its Levels read, and every element was left without a storey.

A project can hold just that. In these two files `标高 1`, which Revit makes with a new project, and `rvt-rs reference level` are both at 0.0, and both are building stories.

## 2. What tells the two apart

Each Level has a native record of its own, on Revit 2015 to 2027: `Level.m_text` is its name, `m_isBuildingStory` its setting, and the plane it draws (`Plane.m_origin`) is at its elevation. Where two building stories share an elevation, every Level is held to its record. If one differs, or isn't read, the file has no storeys, as before.

This doesn't say whose Level it is. Autodesk's `rac_basic` has two records of a building story `Level 1` at 0.0, 311 and 800333, which agree with each other in all three. The second is a member of a container, 800214, as its element record says (`32bit-container-and-building-story.md`), so it's never among the Levels that are compared. With this change the saves of 2015, 2018, 2023 and 2024 have the same six storeys as without it, one `Level 1` among them.

A file without such a pair isn't asked, so nothing changes for it. In the full Measure no export of the 127 models moves by this (run [51516281226](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51516281226)), which shows only that: none of them has such a pair.

## 3. What Revit's exports do

| exporter | storeys | the six elements of each file are on |
|---|---|---|
| Revit 2020, 20.0.0.377 | `标高 1` | `标高 1` |
| Revit 2024, 24.3.60.12 | both | `rvt-rs reference level`, the Level each one names |

The source of Autodesk's exporter says why (revit-ifc, `RelateLevels` in `Exporter.cs`). In 20.0.0 and 22.6.0 the Levels of one elevation go together into the first one's storey. In 22.6.1, 23.2.3, 24.3.40 and 27.0.1 each keeps its own, unless walls and columns are split by level. rvt-rs writes what the later ones write without that option.

An element whose record names no Level, with its bottom at such an elevation, still gets none: no file here shows which of the two Revit takes.

## Reproduce

```bash
cargo run --release --bin rvt-ifc -- corpus/original-furniture-2020/furniture-2020-instance.rvt -o rvt-rs.ifc
cargo test --test integration storeys_at_one_elevation
```
