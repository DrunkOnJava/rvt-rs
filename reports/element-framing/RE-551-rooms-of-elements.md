# RE-551: the room an element is in is stored with it, or is the one around the centre of its box

**Date:** 2026-12-22
**Issues:** #2411 (lights, terminals and fittings that Revit puts in a room stay on their storey), #2430 (a contributor's Revit 2019 project, where Revit's room is on another storey than the element's Level for 296 elements), #792; follows RE-528 (MEP spaces) and RE-316 (a room's outline)
**Artefacts:** eight projects with Revit's own export of each and elements in its rooms or spaces: Autodesk's `rac_basic` (2018), `rac_advanced` (2026), `rme_basic` and `rme_advanced` (2024), the BIM4LCA office and housing in concrete, as built, RE1 Architecture, and BIM-Speed's Vitoria (2018). The exports of Autodesk's samples are local only
**Probe:** `probes/examples/probe_re551_instance_rooms.rs`, counts only. **Scorer:** `tools/re/rooms_vs_ifc.py`, new
**Status:** STATUS551

## 1. What was missing

rvt-rs put a family element in a room where its record box's place in plan lies in the room's outline on the element's own storey, or where its box overlaps one such outline alone. It did so for nine IFC classes, only in rooms, and since Revit 2024. So lights, fittings and most terminals stayed on their storey, and on `rme_basic` 160 elements were in another room than Revit has them in.

Revit's exports ask each family instance for its room, and for its MEP space where it has none (revit-ifc, `PlacementSetter.GetIdInSpatialStructure`). How Revit itself comes to that room isn't in that code.

## 2. Where the file says it

**The element's own record stores it.** An element Revit's MEP tools know has a `FamInstDesignPropertyManager`, or an `ElectricalFamInstDesignPropertyManager`, with `m_idRoom` and `m_idSpace`. Where either is set, Revit's export has the element in that room, or in that space where only the space is set: 2,558 of 2,558 elements.

**Where it stores none, a point decides.** That point isn't the element's origin. Of the 39 elements in RE1 Architecture's rooms the origin is in another room for five and in none for four. It's the centre of the element's box, which is right for 38. The 39th is a recessed medicine cabinet, and its family is the one of 51 there that carries a point of its own for this, the room calculation point (`Family.m_hasRoomCalculationPoint`). The family's document has it as a `RoomCalculationPoint`, and placed with the instance, flips included, it's in Revit's room.

The room is a solid for this. In `rme_basic` 114 of the 163 rooms and spaces aren't prisms: they end at a ceiling, and the ducts above it are in none.

By class, on the elements that store none:

| class | in the room around their point in Revit's export | point in a room, not in it in Revit's | the rule |
|---|---:|---|---|
| furniture, casework, furniture systems, specialty equipment, generic models, parking, entourage, electrical equipment | 411 | 2 (wall ladders) | the room around the point, on any storey |
| duct and pipe fittings | 1,127 | 5 on their own Level, 38 on another | the same, on the element's own Level alone |
| plumbing fixtures | 27 | 8, all on another Level | the same |
| conduit fittings | 0 | 8 | none |
| air terminals | 0 | 2 | none |
| lights, electrical and lighting devices, mechanical equipment, sprinklers | 0 | 0 | none |

## 3. The rule

1. The room the element's record stores, else the MEP space it stores.
2. Else, for the classes above, the room around its family's room calculation point, or around the centre of its record box; where that's in no room, the MEP space around it.
3. An element whose point is in two rooms, or whose family's point isn't read, stays on its storey. So does one in a room that isn't exported.

A room is its saved solid. Where that isn't read whole it's its stored outline up to its height, unless its solid is known not to be even.

It applies from Revit 2015 on.

## 4. What it gives

Elements that rvt-rs and Revit both export and either has in a space:

TABLE551

FULLRUN

## 5. What is left

LEFT551
