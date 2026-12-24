# RE-596: walls of Revit 2015 to 2022 have their areas and volumes

**Date:** 2026-12-24
**Issues:** #1158 (what older files lack); follows RE-388 and RE-569 (these quantities on Revit 2023 to 2027) and RE-593 (the shape of older walls)
**Files:** `corpus/original-walls-2019`, two Revit 2019 projects by @WallanceLee (Apache-2.0, #2504), with Revit 2019's own IFC4 exports; BIM-Speed's Vitoria `ALD26 Before` (Revit 2018, CC BY 4.0); Autodesk's `rac_basic` of 2018 (local only). Revit 2024's IFC4 exports of the first three, and of `rac_basic`'s 2024 save, made in Autodesk's cloud (local only)
**Reader:** `add_wall_quantities` (`src/ifc/saved_meshes.rs`), unchanged but for the releases it runs on
**Status:** exported by default. `tests/older_walls.rs` holds the twelve walls of the first two projects to Revit's values

## 1. Why they had none

On Revit 2023 and later a wall's `NetVolume`, `NetSideArea`, `GrossSideArea`, `GrossVolume` and footprint come from the shape saved for it. On older files they were left out, since on BIM Whale's Revit 2021 project (held out) rvt-rs gave them to 151 walls that have none in Revit's export.

That export has no base quantity on any element that rvt-rs writes, not even a wall's width. So it says nothing about walls. Two other held-out projects do, a house and an office of Revit 2022, whose IFC4 exports have these quantities (section 3).

## 2. What Revit writes

Revit's early exporters called these quantities by other names than today's. In the source of Autodesk's open-source exporter (revit-ifc, CLEANROOM.md source 5) that's `PropertyUtil.CreateWallBaseQuantities`:

| exporter | net area and volume | gross area and volume |
|---|---|---|
| 19.0 (the one Revit 2019 came with) | written as `GrossSideArea`, `GrossVolume` | not written |
| 19.2, 19.3, 20.0, 20.1, and 21.0 (Revit 2021's own) | each twice, as `NetSideArea` and `NetVolume` | not written |
| 19.4 and later, 20.2 and later, 21.1 to 24 | `NetSideArea`, `NetVolume` | `GrossSideArea`, `GrossVolume` |

What 19.0, 20.0 and 21.0 do is from files, and the rest from the source. The versions of the second line write two values under each name. On the six walls of `corpus/original-rooms-2020`, by 20.0, both are the net one, but the first is in square or cubic millimetres and the file's units are metres. By 21.0 the second `NetSideArea` is the area of the wall's whole surface (section 3). On the twelve walls, Revit 2019's `GrossSideArea` and `GrossVolume` are Revit 2024's `NetSideArea` and `NetVolume` on every one. The slanted wall with an opening shows it best:

| wall 2465 | `GrossSideArea` | `NetSideArea` | `GrossVolume` | `NetVolume` |
|---|---:|---:|---:|---:|
| Revit 2019 | 25.2868 | - | 6.3217 | - |
| Revit 2024 | 26.8468 | 25.2868 | 6.7117 | 6.3217 |
| rvt-rs | 26.8468 | 25.2868 | 6.7117 | 6.3217 |

By IFC4's definition the gross ones are without the openings taken out. So 19.0 names them wrongly, and rvt-rs writes what the later exporters do, for a file of any release.

## 3. Measured

Walls with the value equal to Revit 2024's within 0.1 %, of those where Revit has it:

| | `NetVolume` | `NetSideArea` | `GrossSideArea` | `GrossVolume` | `GrossFootprintArea` | `Height` |
|---|---:|---:|---:|---:|---:|---:|
| the two Revit 2019 projects | 12 of 12 | 12 of 12 | 10 of 12 | 10 of 12 | 2 of 6 | 12 of 12 |
| Vitoria, Revit 2018 | 225 of 247 | 162 of 242 | 162 of 242 | 162 of 242 | 8 of 15 | 149 of 242 |
| `rac_basic` 2018, against its 2024 save | 46 of 47 | 30 of 45 | 30 of 45 | 30 of 45 | 7 of 15 | 34 of 45 |

None differs. What's missing is left out for the reasons it is on newer files: on `rac_basic` the 2018 save has exactly the values that rvt-rs writes for the 2024 save. Two walls of Vitoria that a roof cuts had a `Height` that wasn't Revit's (3.554 m for 1.716 m, and 3.100 m for 2.451 m). They have none now, since their saved shape is lower than their box.

Three held-out files, read as counts only, have such quantities too (full Measure, run [51540740234](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51540740234)). Of these walls only Warmond's had any before, 91 a `Height`. Now:

| held-out file | Revit | `NetVolume` | `NetSideArea` | `GrossSideArea` | `GrossVolume` | `Height` |
|---|---|---:|---:|---:|---:|---:|
| a house | 2022 | 10 of 10 | 10 of 10 | 10 of 10 | 10 of 10 | 10 of 10 |
| an office | 2022 | 9 of 9 | 9 of 9 | 9 of 9 | 9 of 9 | 9 of 9 |
| Warmond | 2021 | 180 of 181 | 0 of 181 | - | - | 157 of 181 |

On Warmond 155 walls have a `NetSideArea` here, and every one differs from the export's. That export is by version 21.0, and each of its walls has two of them. The second is the area of the wall's whole surface, on 317 of 348 walls within half a percent. rvt-rs writes the area of its largest side, as IFC4 defines it and as versions 19.4, 20.2 and 21.1 do.

One wall of `rac_basic`, 493879, has a `Height` here that Revit doesn't write. It has it on the project's 2024 save, too.

## 4. What stays open

- `Length` on most walls (RE-252), as on newer files.
- Areas of layered walls with many faces, as on newer files (RE-569).
- The quantities of each layer, which Revit 2024 writes too.

## Reproduce

```bash
cargo test --profile ci --test integration older_walls
gh workflow run measure.yml --ref main -f ref=c2f167a83a5efd708bcdbd0df099f92e8cc33534 \
  -f base=45bc6634091f3aaa2491b45d63011299b0ed752a -f nordic=true -f r2025=true -f samples=true \
  -f holdout=true -f racadv=true -f bimcollab=true
```
