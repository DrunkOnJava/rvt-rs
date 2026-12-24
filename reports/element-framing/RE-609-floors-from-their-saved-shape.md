# RE-609: a floor or ceiling is its saved shape where its sketch isn't it

**Date:** 2026-12-24
**Issues:** #1194, #1208, #1158
**Files:** the BIM4LCA housing and office (Revit 2024, exported by Revit 24.0.5; CC BY-SA 4.0); Autodesk's `rst_advanced` 2019 and Snowdon Towers structural (exported by Revit 2024 and 2025 in Autodesk's cloud, local only)
**Code:** `src/ifc/mesh_outlines.rs`, `src/ifc/saved_meshes.rs`, `add_slab_gross_area` in `src/ifc/export_content.rs`
**Status:** positive

## 1. What was wrong

rvt-rs draws a floor or a ceiling as the outline of its sketch, pushed through the height of its record's box. Three things don't fit that:

- **A floor that slopes.** It filled its whole box, on one deck eight times its own volume.
- **A floor whose edge isn't its sketch.** A structural deck can go on past it, to the outside of its beams.
- **A floor whose sketch isn't read,** as on files from before Revit 2024. It was drawn as its saved shape already, but it had the area of its record's box, and its volume from that. On four of `rst_advanced`'s five floors that was 3,585.9 m² each, where Revit's export has 1,622 to 1,740 m². The 2024 save of a project had the same fault where its sketch isn't read, so comparing two saves of one project didn't show it.

## 2. The rule

Revit saves a shape for each floor and ceiling, for its 3D views (RE-577). That shape is the body where it's closed, or open by no more than slits without an area, and isn't what the sketch gives: its volume differs by more than 0.1 %, or one of its sides by more than 0.001 ft. For an outline with an arc it's 3 % and 0.1 ft, as the saved shape has chords there.

A floor or ceiling that another element cuts stays as it is. Its saved shape has the hole, and Revit writes that as an opening beside the whole body. A hole of its own sketch is in the outline.

## 3. The quantities

A body that's the saved shape has that shape's quantities:

- `NetVolume` is its volume.
- `GrossArea` depends on what Revit writes the floor as. Where its top and bottom are one plane each and parallel, that's one extrusion, and the area is its profile's: the top's as seen from above, sloping or not. Where the bottom is level and the top isn't, as on a deck with tapered insulation, there's no such extrusion. Then it's the area of the top along its slopes.
- `Depth` and `GrossVolume` are written where it's level and its sides are upright.

revit-ifc agrees: `GrossAreaCalculator` (24.3.40) takes the extrusion's area, and Revit's own computed area where there's no extrusion. The files say so to the last digit. On 8 sloping floors of the office and 7 of Snowdon's structural model the area is the one from above, and on `rst_advanced`'s tapered deck (152157) it's 1,622.195 m² along the slopes and not 1,622.010 m² from above.

A shape with a curved face has none of these areas and volumes, because the face is chords there. One with a leaning side, a step or a second solid under it has no area.

A floor whose sketch isn't read takes its quantities from that shape too, and its `GrossVolume` where it has one layer. Where its shape can't say, or another element cuts it, it has none from here. It never has its box's any more.

Both areas leave the holes of the sketch out, as Revit 24.0's exporter does. Revit has counted them in since 24.3. That's for a report of its own.

## 4. Against Revit's exports

Bodies, by `tools/re/bodies_by_class_vs_ifc.py`. "Right" is the same box, volume and area:

BODIES

Quantities on the floors that change:

| floors of | exported by | quantity | before: right / without its holes / wrong / missing | now |
|---|---|---|---|---|
| Snowdon Towers structural 2024 (local only) | Revit 25.5.20.11 | `GrossArea` | 10 / 0 / 17 / 0 | 18 / 6 / 1 / 2 |
| | | `GrossVolume` | 4 / 0 / 15 / 7 | 11 / 6 / 0 / 9 |
| | | `NetVolume` | 5 / – / 18 / 4 | 25 / – / 0 / 2 |
| `rst_advanced` 2019 (its export is local only) | Revit 24.3.60.12 | `GrossArea` | 0 / 0 / 5 / 0 | 2 / 1 / 0 / 2 |
| | | `GrossVolume` | 0 / 0 / 4 / 0 | 1 / 1 / 0 / 2 |
| | | `NetVolume` | 3 / – / 0 / 2 | 3 / – / 0 / 2 |

"Without its holes" is the value of Revit 24.0's exporter, which leaves the holes of a floor's sketch out of its gross area. Four Autodesk samples were compared as saved by Revit 2019 or 2022 and by 2024. Of the 34 floors with an area in both saves 13 differed. Now 31 have one in both, and none differs.

## 5. What's left

- One floor of Snowdon's structural model (935216, local only) is a ramp that winds up. Its saved shape has gaps too wide to close it for sure, so it's still its outline, and its area is the one from above.
- 64 of Snowdon's structural slabs are round footings. Revit writes them as circles, and so does rvt-rs. The scorer cuts the two into different chords.

## Reproduce

```bash
rvt-ifc ARK_NordicLCA_Office_Concrete_As-Built.rvt -o rvt-rs.ifc
python3 tools/re/bodies_by_class_vs_ifc.py rvt-rs.ifc ARK_NordicLCA_Office_Concrete_As-Built_Revit.ifc
```
