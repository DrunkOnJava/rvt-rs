# RE-551: the room an element is in is stored with it, or is the one around the centre of its box

**Date:** 2026-12-22
**Issues:** #2411 (lights, terminals and fittings that Revit puts in a room stay on their storey), #2430 (a contributor's Revit 2019 project, where Revit's room is on another storey than the element's Level for 296 elements), #792; follows RE-528 (MEP spaces) and RE-316 (a room's outline)
**Artefacts:** eight projects with Revit's own export of each and elements in its rooms or spaces: Autodesk's `rac_basic` (2018), `rac_advanced` (2026), `rme_basic` and `rme_advanced` (2024), the BIM4LCA office and housing in concrete, as built, RE1 Architecture, and BIM-Speed's Vitoria (2018). The exports of Autodesk's samples are local only
**Probe:** `probes/examples/probe_re551_instance_rooms.rs`, counts only. **Scorer:** `tools/re/rooms_vs_ifc.py`, new
**Status:** Positive. On the eight projects 5,410 elements are in Revit's room or space, where 1,829 were. None is in another one, where 326 were.

## 1. What was missing

rvt-rs put a family element in a room where its record box's place in plan lies in the room's outline on the element's own storey, or where its box overlaps one such outline alone. It did so for nine IFC classes, only in rooms, and since Revit 2024. So lights, fittings and most terminals stayed on their storey, and on `rme_basic` 160 elements were in another room than Revit has them in.

Revit's exports ask each family instance for its room, and for its MEP space where it has none (revit-ifc, `PlacementSetter.GetIdInSpatialStructure`). How Revit itself comes to that room isn't in that code.

## 2. Where the file says it

**The element's own record stores it.** An element Revit's MEP tools know has a `FamInstDesignPropertyManager`, or an `ElectricalFamInstDesignPropertyManager`, with `m_idRoom` and `m_idSpace`. Where either is set, Revit's export has the element in that room, or in that space where only the space is set: 2,558 of 2,558 elements.

**Where it stores none, a point decides.** That point isn't the element's origin. Of the 39 elements in RE1 Architecture's rooms the origin is in another room for five and in none for four. It's the centre of the element's box, moved up to half a foot towards the elevation of its Level (below), which is right for 38. The 39th is a recessed medicine cabinet, and its family is the one of 51 there that carries a point of its own for this, the room calculation point (`Family.m_hasRoomCalculationPoint`). The family's document has it as a `RoomCalculationPoint`, and placed with the instance, flips included, it's in Revit's room.

The room is a solid for this. In `rme_basic` 114 of the 163 rooms and spaces aren't prisms: they end at a ceiling, and the ducts above it are in none.

By class, on the elements that store none:

| class | in the room around their point in Revit's export | point in a room, not in it in Revit's | the rule |
|---|---:|---|---|
| furniture, casework, furniture systems, specialty equipment, generic models, parking, entourage, electrical equipment | 411 | 2 (wall ladders written as `IfcStair`, section 3) | the room around the point, on any storey |
| site families | 0 | 0 | the same |
| mechanical equipment | 0 | 0 | the same |
| plants | 0 | 0 | none |
| duct and pipe fittings | 1,132 | 0 | the same |
| plumbing fixtures | 27 | 0 | the same |
| conduit fittings | 0 | 30 | none |
| air terminals | 0 | 0 | none |
| lights, electrical and lighting devices, sprinklers | 0 | 0 | none |

**The half foot** isn't from this report. mahach666 asked Revit 2022 itself, through its public API, which point gives its answer, and for a family that takes no host and carries no point of its own it's the centre of the box moved up to half a foot towards its Level, on 601 of 603 instances of two samples and a test file ([RvtIO #166](https://github.com/IOExtend/RvtIO/pull/166)). @WallanceLee brought it here ([#2464](https://github.com/DrunkOnJava/rvt-rs/pull/2464)) and measured it on their Revit 2019 project: 24 seats and a pool, which the centre alone left out, are in Revit's room, and the two pitches that it wrongly put in one are in none. Nothing else there changes.

On the eight projects here the centre alone is wrong only in Autodesk's two MEP samples, and the half foot puts nearly all of it right:

- **Five fittings of `rme_advanced`** have their centre 0.2 to 0.33 ft above a space, and are in it in Revit's export. This report had them as unexplained.
- **43 pipe fittings,** counted in both samples, have a room or space around their centre and are in none in Revit's export. Five of them, four different ones, stand 0.13 to 0.29 ft over a floor that's laid 150 mm above the Level: half a foot down they're under it. The next one, 2.02 ft over such a floor, is in the room. The other 38 belong to another Level than the room, and half a foot towards it they're out. Two rules did this by name before: no fitting less than 2 ft over a laid floor, and no fitting or plumbing fixture on another Level than the room. The first is gone. The second stays only for a room that's no more than its outline, since something of the storey above can stand in that where the room's solid ends lower. For plumbing fixtures it's the solids that make it unnecessary and not the half foot: none of the BIM4LCA office's 18 that are in no room has its centre in a room's solid. No plumbing fixture at hand has a room on another Level around its point, so nothing here tests this for them.
- **Four air terminals** are the same. They aren't looked up in the rule, since no file at hand has one in a room that doesn't store it.
- **Conduit fittings** are the exception. 30 have a room or space around that point too, and Revit's export has none of them in one, so they stay on their storey.

It's the box the record stores. Where its centre and the centre of what's drawn are in different rooms, Revit's export goes by the stored one, whatever the level of detail: five half-closed window shades of `rac_advanced` and a piece of equipment of the BIM4LCA office. The rooms are as high and as low in Revit's export as in the file, all 743 rooms and spaces of five projects at hand.

The site families have their rule from a contributor's Revit 2019 project, where Revit's export has 13 in rooms, and 73 parking spaces ([#2411](https://github.com/DrunkOnJava/rvt-rs/issues/2411)). Mechanical equipment has its from there too. In the eight projects every piece that Revit has in a room stores it. The contributor's 151 solar collectors store none, and Revit's export has all 151 in the room around the centre of their box. That's one room, the roof, of one project, and the file has no other piece, so nothing there says when one with a room around it is in none. No plant is in a room there or here, though all 30 here are outside every room, so nothing says what Revit does with one inside.

## 3. The rule

1. The room the element's record stores, else the MEP space it stores.
2. Else, for the classes above, the room around its family's room calculation point, or around the centre of its record box moved up to half a foot towards the elevation of its Level; where that's in no room, the MEP space around it.
3. An element whose point is in two rooms, or whose family's point isn't read, stays on its storey. So does one in a room that isn't exported, one that's written as a stair, ramp, railing, roof, slab, wall, covering, beam, column, member, plate, door or window, and one that's an `IfcSpace` itself (#763). For the first of these the exporter's code says why: a family written as such an entity goes through that entity's own export, and only the general one asks for the family's room (revit-ifc, `FamilyInstanceExporter`). Revit's export of the BIM4LCA housing contains its 43 turning circles in their rooms, but IFC has no space inside another (SPS002, SPS007).

A room is its saved solid. Where one of its faces can't be meshed, it's read by its floors and ceilings alone: a line straight up from a point in the room crosses an odd number of them, and so does one straight down, while neither crosses an upright wall. The edges around a floor may leave gaps up to 1.5 mm for this. The widest on these files is 0.47 mm, and @WallanceLee measured 0.0035 to 0.70 mm on the 72 rooms of theirs that have one ([#2411](https://github.com/DrunkOnJava/rvt-rs/issues/2411)). It only decides which room an element is in: nothing is drawn from it. On 26 files of nine projects 26 different rooms and spaces have a face that isn't meshed, 23 of them in the BIM4LCA office, and all are read so. The others are the check, each in every file that has it: 2,809 of 2,810 can be read both ways, and of a thousand points in the box around each the two readings differ on nine in all, each within 0.01 ft of a face.

Where neither works it's its stored outline up to its height, unless its solid is known not to be even.

It applies from Revit 2015 on.

## 4. What it gives

Elements that rvt-rs and Revit both export and either has in a space:

| project | in Revit's space, before | after | in another, before | after | in one where Revit has none, before | after | in none where Revit has one, before | after |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `rme_basic` 2024 | 546 | 2,266 | 160 | 0 | 10 | 0 | 1,599 | 39 |
| `rme_advanced` 2024 | 546 | 2,220 | 160 | 0 | 10 | 0 | 1,553 | 39 |
| BIM4LCA office, concrete, as built | 391 | 440 | 6 | 0 | 0 | 0 | 43 | 0 |
| BIM4LCA housing, concrete, as built | 198 | 208 | 0 | 0 | 0 | 0 | 10 | 0 |
| `rac_advanced` 2026 | 109 | 134 | 0 | 0 | 0 | 0 | 25 | 0 |
| `rac_basic` 2018 | 0 | 70 | 0 | 0 | 0 | 0 | 71 | 1 |
| Vitoria 2018 | 0 | 33 | 0 | 0 | 0 | 0 | 33 | 0 |
| RE1 Architecture | 39 | 39 | 0 | 0 | 0 | 0 | 0 | 0 |
| all | 1,829 | 5,410 | 326 | 0 | 20 | 0 | 3,334 | 79 |

`rme_basic` and `rme_advanced` hold much the same model. The 2023 save of `rac_basic` has in each room what Revit 2017's export of the project has, but for the ceiling.

**Revit 2025 to 2027.** There's no Revit export of a later save of these samples here, so each is held to the 2024 save of the same project: an element is in the same room in both, or in none. That's so for all 4,710 elements of `rme_basic` on its three later saves, 2,266 of them in a room or space, for all 4,696 of `rme_advanced` on 2025, and for all 1,000 of `rac_advanced` on 2026. The same-project check of the full measurement compares it from now on (`tools/re/bodies_across_saves.py`). It's there because the first version of the half foot did nothing after 2024: the elevation of the Levels wasn't handed to it, and 20 pipe fittings of `rme_basic` were in a room on each of the later saves.

The full measurement ([run](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51132829177), together with RE-553's storeys) counts the same on every model whose Revit export has rooms or spaces:

| models | in Revit's space, before | after | in another | in one where Revit has none | in none where Revit has one |
|---|---:|---:|---:|---:|---:|
| 20 reference models | 2,419 | 2,854 | 10, then 0 | 12, then 0 | 425, then 0 |
| 12 held-out models, scored as counts | 152 | 216 | 0 | 0 | 66, then 2 |

The two are `IfcCovering`s. Of the 64 more on held-out models 52 are in Vitoria's project file, another state of a building in the table above, and 12 in two models that no rule here was made on. Autodesk's samples aren't among the 32: their exports are kept local, and the table above has them.

## 5. What is left

- **Ceilings:** all 79. Revit's exporter puts one in the one space it bounds (`CeilingExporter`), which rvt-rs doesn't read.
- **A family that's placed on a wall, a floor, a ceiling or a work plane.** RvtIO found another point for each of those, a foot from the face or the plane it's on. rvt-rs doesn't read the host here and takes the half foot for all. On the eight projects no such element is in another room than Revit has it in. On Snowdon Towers eight more proxies get a room with the half foot, and nothing at hand can check them: Revit's export of it here has no rooms.
- **An element on a release from 2015 to 2022** is held to one export by Revit 2017 and one by Revit 2018 only, and to what @WallanceLee measures on a Revit 2019 project ([#2411](https://github.com/DrunkOnJava/rvt-rs/issues/2411), [#2464](https://github.com/DrunkOnJava/rvt-rs/pull/2464)). All 1,365 elements that Revit has in a room there are in the same one, and none that it has in none is in one. That was measured with the half foot and without the two rules that section 2 takes out (`ed3391f7`). That's with the 42 parking spaces of a garage whose solid wasn't meshed, one of 74 such rooms there, 72 of them for a face whose edges don't quite meet. All 74 are read by their floors. `probes/examples/probe_re551_elements_without_a_room.rs` lists what's around an element that's in none.
