# RE-620: a floor's gross area counts its holes

**Date:** 2026-12-24
**Issues:** #1016 (quantities), #1046 (a wall's areas); changes what RE-249 and RE-297 write
**Files:** the BIM4LCA housing and office (Revit 2024, exported by Revit 24.0.5; CC BY-SA 4.0). Local only: the same office exported by Revit 24.3.60 in Autodesk's cloud, and in the same way Autodesk's `rst_advanced` 2019, BIM-Speed's Vitoria `ALD26 Before` and, by Revit 25.5.20, Snowdon Towers structural
**Code:** `add_slab_gross_area` (`src/ifc/export_content.rs`), `src/ifc/mesh_outlines.rs`, `recessed` (`src/ifc/mesh_wall_quantities.rs`)
**Status:** positive

## 1. Two readings of one floor

RE-249 found that a floor's `GrossArea` in Revit's export is its outline's area less the holes in its sketch, and RE-297 found the same for a ceiling. So rvt-rs wrote that. A flat roof's holes stay in (RE-413).

That was Revit 24.0's exporter. Each export says itself which way it goes: the body is a profile with its holes, and the `GrossArea` beside it is that of the outline, or of the outline less the holes.

| exported by | files | floors and ceilings with holes in their profile | `GrossArea` with the holes | without them |
|---|---|---:|---:|---:|
| Revit 24.0.5 | BIM4LCA housing, office and timber office, as built | 32 | 0 | 29 |
| Revit 24.3.60 | the same office, `rst_advanced` 2019, Vitoria | 16 | 16 | 0 |
| Revit 25.5.20 | Snowdon Towers structural | 8 | 8 | 0 |

The other three of the first row are ceilings without a `GrossArea`. The office is in the first two rows: its nine floors and ceilings with holes go one way in the one export and the other way in the other.

## 2. Which one is right

IFC4 defines a slab's `GrossArea` as the "total area of the extruded area of the slab. Openings, recesses and projections are not taken into account." So the holes count.

Autodesk's open-source exporter (revit-ifc, `BodyExporter`, CLEANROOM.md source 5) adds up all the loops of the profile in 24.1.0, which takes the holes off. In 22.7, 23.4 and 24.2.20, and in every release after them, it takes the first loop alone, the outline. That's a fault since fixed, and there rvt-rs follows today's exporters (the maintainer, 2026-12-23).

So a floor's and a ceiling's `GrossArea` is the area in its outline now, whether that comes from the sketch or from the saved shape (RE-609). Its `GrossVolume` is that times its depth. Its `NetVolume` doesn't change.

## 3. Measured

Floors and ceilings with holes in their profile that have the quantity in Revit's export. "Without" is the value less the holes:

| file | exported by | quantity | before: Revit's / without / wrong / none | now |
|---|---|---|---:|---:|
| BIM4LCA office, as built (this export is local only) | Revit 24.3.60 | `GrossArea` | 0 / 9 / 0 / 0 | 9 / 0 / 0 / 0 |
| Snowdon Towers structural (local only) | Revit 25.5.20 | `GrossArea` | 0 / 0 / 8 / 0 | 6 / 0 / 0 / 2 |
| | | `GrossVolume` | 0 / 0 / 8 / 0 | 6 / 0 / 0 / 2 |
| `rst_advanced` 2019 (its export is local only) | Revit 24.3.60 | `GrossArea` | 0 / 0 / 2 / 0 | 1 / 0 / 0 / 1 |
| | | `GrossVolume` | 0 / 0 / 2 / 0 | 1 / 0 / 0 / 1 |
| Vitoria `ALD26 Before` (its export is local only) | Revit 24.3.60 | `GrossArea` | 0 / 0 / 5 / 0 | 5 / 0 / 0 / 0 |

The wrong ones had the area of their record's box, which RE-609 ends. Against Revit 24.0.5's exports the 26 of the housing, the office and the timber office that had Revit's area now have the one with the holes, and each differs from Revit's by just the holes.

`tools/re/qtos_vs_ifc.py` counts a value apart where Revit's is that of the profile in its own export without the holes, and rvt-rs's is that with them. Anything else is still a difference.

## 4. A wall with a recess

On walls it's the other way round. revit-ifc's `CreateWallBaseQuantities` (`PropertyUtil`) takes a wall's `GrossSideArea` from its largest face in 24.1 and 24.2.0. In 22.7, 23.4 and from 24.2.20 on it adds up all the faces that look the same way, each with its own holes filled. On a wall with a recess that counts the recess twice: as a hole in the front, filled, and as the back of the recess.

Wall 1421022 of the office is 16.9217 m² by Revit 24.0.5, and 17.4117 by 24.3.60. Its recess is 0.49.

The older value is the right one there, and the newer isn't a fault since fixed. Where Revit's exporters disagree otherwise, rvt-rs leaves a value out. So a wall that has a hole in a side, and a third upright face parallel to its largest, has no `GrossSideArea` and no `GrossVolume`.

That's 18 of the office's walls. On nine of them the two exports disagree, as above. On the other nine they agree, and only by chance. The front with its recess has the same area in all as the back, to the last digit that a saved shape has, and the newer exporter goes by whichever sum comes out larger. If that's the back, nothing is counted twice. The file doesn't say which it will be.

Its `NetSideArea` isn't touched. The two exports disagree on that of 21 walls of the office, and rvt-rs has none on any of them.

## Reproduce

```bash
rvt-ifc ARK_NordicLCA_Office_Concrete_As-Built.rvt -o rvt-rs.ifc
python3 tools/re/qtos_vs_ifc.py rvt-rs.ifc ARK_NordicLCA_Office_Concrete_As-Built_Revit.ifc
```
