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
- **A floor whose sketch isn't read,** as on files from before Revit 2024. It was drawn as its saved shape already, but it had the area and volume of its record's box: UNREADBEFORE

## 2. The rule

Revit saves a shape for each floor and ceiling, for its 3D views (RE-577). That shape is the body where it's closed, or open by no more than slits without an area, and isn't what the sketch gives: its volume differs by more than 0.1 %, or one of its sides by more than 0.001 ft. For an outline with an arc it's 3 % and 0.1 ft, as the saved shape has chords there.

A floor or ceiling that another element cuts stays as it is. Its saved shape has the hole, and Revit writes that as an opening beside the whole body. A hole of its own sketch is in the outline.

## 3. The quantities

A body that's the saved shape has that shape's quantities:

- `NetVolume` is its volume.
- `GrossArea` is the area of its top as seen from above, level or sloping.
- `Depth` and `GrossVolume` are written where it's level and its sides are upright.

A shape with a curved face has none of these, because the face is chords there.

A floor whose sketch isn't read takes its `GrossArea` from that shape too, and its `GrossVolume` where it has one layer. Where its shape can't say, or another element cuts it, it has neither. It never has its box's any more.

Both areas leave the holes of the sketch out, as Revit 24.0's exporter does. Revit has counted them in since 24.3. That's for a report of its own.

## 4. Against Revit's exports

Bodies, by `tools/re/bodies_by_class_vs_ifc.py`. "Right" is the same box, volume and area:

BODIES

Quantities on the floors that change:

QUANTITIES

## 5. What's left

- LEFTBODIES
- 64 of Snowdon's structural slabs are round footings. Revit writes them as circles, and so does rvt-rs. The scorer cuts the two into different chords.

## Reproduce

```bash
rvt-ifc ARK_NordicLCA_Office_Concrete_As-Built.rvt -o rvt-rs.ifc
python3 tools/re/bodies_by_class_vs_ifc.py rvt-rs.ifc ARK_NordicLCA_Office_Concrete_As-Built_Revit.ifc
```
