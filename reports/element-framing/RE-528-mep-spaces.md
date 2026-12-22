# RE-528: an MEP space is recorded as a room is

**Date:** 2026-12-22
**Issues:** #1437 (what an `IfcSpace` is, whose `mep_space` none was); follows RE-21 (which records are elements), RE-29, RE-101 and RE-117 (rooms, their outlines and names), RE-326 (a room's phase)
**Artefacts:** Autodesk's sample projects, as `research/autodesk-sample-projects.tsv` pins them: `rme_basic` and `rme_advanced` (2015, 2019, 2023 to 2027 saves), Snowdon Towers Electrical, HVAC and Plumbing (Revit 2024)
**Reference exports:** IFC4 exports that Autodesk's cloud Revit made of those files, kept local: Revit 2024's of `rme_basic` and Plumbing, Revit 2026's of `rme_advanced`, Electrical and HVAC
**Status:** positive for the spaces, their ids, names, storeys and bodies as far as a room's are. Which elements Revit puts in a space and not in the room at the same place is open

## 1. What a space is in the file

An MEP model keeps its loads and airflows by spaces, which Revit's Space tool places as the Room tool places rooms. A space's record is a room's, a `RoomElem`, in another category: `OST_MEPSpaces` (−2003600) for `OST_Rooms`. So every reader of a room reads a space: which records are elements, the number and name, the Level, the stored solid and the outline.

## 2. Against Revit's exports

| file | spaces in Revit's export | rvt-rs selects |
|---|---:|---:|
| `rme_basic`, 2024 save | 87 | the same 87 |
| `rme_advanced`, 2024 save | 87 | the same 87 |

By GlobalId, each of the 87 has Revit's `Name` (its number), `LongName`, storey, `PredefinedType` (`NOTDEFINED`, where a room of rvt-rs's is `SPACE`), `Reference` and `IsExternal`. Beside them both exports hold the 76 rooms rvt-rs had already.

Of the 87 bodies on `rme_basic`, 68 are Revit's within 0.1% of its volume. The other 19 are under a sloped roof and are drawn straight up to its highest point, as 17 of the 76 rooms are: RE-529.

## 3. Snowdon Towers' spaces

Its Electrical, HVAC and Plumbing files hold 80, 67 and 39 spaces by the same rule, and Revit's exports of them hold none. The logs of those exports say why. Each says "Space is not in a properly enclosed region", 80, 67 and 39 times: once for every space rvt-rs reads. The log of neither `rme` file says it.

The walls around those spaces are in the architectural model that each of the three files links, and the cloud had the one file alone. Without the walls Revit finds no space enclosed and leaves them all out. The files hold each space as it was when the project was saved with its links: its solid, its outline, its Level. rvt-rs writes that.

## 4. What it leaves alone

- **What is in a space.** Revit's export of `rme_basic` puts 535 duct fittings, 324 pipe fittings, 181 lights and 130 air terminals in spaces, and others in rooms, where a room and a space lie in the same place. Which it chooses wasn't found, so rvt-rs puts an element in rooms as before and in no space.
- **Its phase.** Revit's exporter checks the phase of a room and not of a space (revit-ifc `ElementFilteringUtil.IsRoomInInvalidPhase`; CLEANROOM.md source 5), and so does rvt-rs.
- **Zones.** Revit writes `rme_basic`'s 51 HVAC zones as `IfcZone`. rvt-rs doesn't read them.

## Reproduce

```bash
gh workflow run measure.yml --ref main -f ref=39fa0414bd29260aa058890aeb03f0b4e7fa17a8 -f base=none -f samples=true -f models="sample-*-rme*" -f keep_ifc=true -f scorers="schema space_kinds_vs_ifc"
```

`space_kinds_vs_ifc` counts 87 `mep_space` on each save.
