# RE-553: an element that's on no Level is on the storey its bottom gives

**Date:** 2026-12-22
**Issues:** #2395 (a contributor's Revit 2019 project, where rvt-rs gives 26 ramps and 134 foundations a storey and Revit gives them no Level), #1842, #833; follows RE-68 (storeys by height for eight classes) and RE-469 (footings on Revit 2027)
**Artefacts:** the 19 projects of RE-550, each with Revit's own export. The exports of Autodesk's samples and of Snowdon Towers are local only
**Probe:** `probes/examples/probe_re553_elements_on_no_level.rs`, counts only. **Scorer:** `tools/re/storeys_vs_ifc.py`
**Status:** Positive. On the 19 projects 281 elements placed by this rule are on a storey in Revit's own export too, and it's the same one for all 281. 209 more elements are where Revit has them than before, and none fewer.

## 1. What was missing

Most elements name their Level, and their storey is that one. Some are on no Level, and rvt-rs placed only eight classes of them by height, with a band between 0.25 and 0.5 ft in which it gave none. The others had no storey, and a ramp had its Base Level's.

A ramp's Base Level can be far from it. Four ramps of the BIM4LCA office are based on `Sea Level` with an offset of 55 m, and that's the storey they were on.

## 2. What the file says

An element's own record says which Level it's on, `m_assocLevelId`, and -1 where it's on none. That's so for ramps, wall foundations, slab edges, gutters and for a family that's placed on a face or a work plane: steel balconies, skylights, roof ventilators, a gas meter.

Such an element has a host, and the host's Level isn't it. The 81 steel balconies of `rme_basic` are on the face of an element on `Level 1`, and Revit's export has them on `Level 2`.

## 3. The rule

An element without a Level of its own is on the building storey

1. that's the highest at or below the bottom of its record box, one up to 0.33 ft above that bottom included;
2. or, where there's none, the lowest.

**The 0.33 ft.** Revit has a ramp of the office on the storey 0.328 ft (0.1 m) above its bottom, and the balconies on one 0.27 ft above theirs. An element of Snowdon Towers 0.333 ft below a storey is on the one beneath (RE-68), and so are the four other ramps, at 0.66 ft and more.

**The bottom is the box's, not the body's.** `rac_basic` has eight track lights at 1.8 m whose boxes hold their cones of light and go down below the foundation. Revit's export has them on the lowest storey.

**Where it isn't used.** An element whose record is on a Level is on that one, also where its reference lists name none or several. A part of a stair, a curtain wall or a beam system is where its whole is. The parts of a nested light are where the light is that holds them (RE-68). A foundation no longer takes the storey of the one it's joined to.

## 4. What it gives

Elements on the storey, or in the room, of Revit's export:

| project | elements | before | after |
|---|---:|---:|---:|
| BIM4LCA housing, concrete, as built | 1,434 | 1,413 | 1,434 |
| BIM4LCA office, concrete, as built | 12,667 | 12,660 | 12,665 |
| `rac_advanced` 2026 | 5,567 | 5,564 | 5,567 |
| `rac_basic` 2018 | 438 | 435 | 437 |
| `rme_basic` 2024 | 6,830 | 6,709 | 6,790 |
| `rme_advanced` 2024 | 6,817 | 6,688 | 6,769 |
| Snowdon Towers Structural (local only) | 1,396 | 1,386 | 1,396 |
| Vitoria 2018 | 1,314 | 1,291 | 1,293 |

Seven more were right already and still are. Two exports hold no rooms, so what rvt-rs has in a room there can't be compared: `rac_basic` 2024 and Snowdon Towers Architectural. Of what's comparable in them, 3 more and 1 more are right. `rst_basic` has no building storey (§5).

On Revit 2015 to 2023 it's the same rule. The 2023 saves of `rac_basic` and `rme_basic` have their skylights and balconies where Revit's exports of the 2018 and 2024 saves have them.

The full measurement ([run](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51132829177), together with RE-551's rooms) compares every element with a storey or a room in both exports:

| models | where Revit has it, before | after | on another storey | on none, or on a storey for a room |
|---|---:|---:|---:|---:|
| 41 reference models | 56,000 | 56,607 | 83, then 21 | 545, then 0 |
| 18 held-out models, scored as counts | 4,512 | 4,594 | 280, then 280 | 84, then 2 |

No model has fewer than before. Eleven footings of a held-out project that were on no storey are all on Revit's. The 21 are Vitoria's (section 5). Of the 280, 90 are walls that Revit's export writes once per storey, and rvt-rs has them on the storey of one of those copies. 21 are in Vitoria's other file. The last 169 are in one export with 10 storeys for a file with 16 Levels, all of them set as building storeys, which nothing here explains.

It costs no pass over the file: the read that finds an element's room (RE-551) reads its Level too.

## 5. What is left

- 48 parts and railings of Snowdon Towers' multistory stairs, which Revit writes once per storey and rvt-rs once.
- 19 of the 21 columns and pipes in Vitoria's three assemblies (`AssemblyInstance`). Revit 2018's export puts an assembly on one storey with all its parts, and rvt-rs didn't write assemblies. Since RE-600 it does, and all 21 are on the storey that Revit 2024 puts them on. (Until 2026-12-24 this line said 21, and that they were in model groups. None is, RE-599.)
- 79 ceilings and 5 fittings that Revit has in a room (RE-551).
- A project without building storeys, like `rst_basic`, has no `IfcBuilding` in Revit's exports. Its elements are in the `IfcSite` there, and in the `IfcBuilding` in rvt-rs's.
