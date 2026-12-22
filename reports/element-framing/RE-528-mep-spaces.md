# RE-528: an MEP space is recorded as a room is

**Date:** 2026-12-22
**Issues:** #1437 (what an `IfcSpace` is, whose `mep_space` none was); follows RE-21 (which records are elements), RE-29, RE-101 and RE-117 (rooms, their outlines and names), RE-326 (a room's phase)
**Artefacts:** Autodesk's sample projects, as `research/autodesk-sample-projects.tsv` pins them: `rme_basic` and `rme_advanced` (2015, 2019, 2023 to 2027 saves), Snowdon Towers Electrical, HVAC and Plumbing (Revit 2024); RE1 Electrical, RE1 Mechanical and RE1 Plumbing (Revit 2025, MIT)
**Reference exports:** IFC4 exports that Autodesk's cloud Revit made of those files, kept local: Revit 2024's of `rme_basic` and Plumbing, Revit 2026's of `rme_advanced`, Electrical and HVAC. RE1's are its author's, by Revit 26.2
**Status:** positive for the spaces, their ids, names, storeys and bodies as far as a room's are, and for which of them Revit's exports write. Which elements Revit puts in a space and not in the room at the same place is open

## 1. What a space is in the file

An MEP model keeps its loads and airflows by spaces, which Revit's Space tool places as the Room tool places rooms. A space's record is a room's, a `RoomElem`, in another category: `OST_MEPSpaces` (−2003600) for `OST_Rooms`. So every reader of a room reads a space: which records are elements, the number and name, the Level, the stored solid and the outline.

## 2. Against Revit's exports

| file | spaces in Revit's export | rvt-rs selects |
|---|---:|---:|
| `rme_basic`, 2024 save | 87 | the same 87 |
| `rme_advanced`, 2024 save | 87 | the same 87 |

By GlobalId, each of the 87 has Revit's `Name` (its number), `LongName`, storey, `PredefinedType` (`NOTDEFINED`, where a room of rvt-rs's is `SPACE`), `Reference` and `IsExternal`. Beside them both exports hold the 76 rooms rvt-rs had already.

Of the 87 bodies on `rme_basic`, 68 are Revit's within 0.1% of its volume. The other 19 are under a sloped roof and are drawn straight up to its highest point, as 17 of the 76 rooms are: RE-529.

## 3. A space that a linked model bounds

Six MEP files with a Revit export hold spaces that the export doesn't. What tells them apart is in each space's own record. It lists what bounds the space (`RoomBoundingItem`, `RoomElem.m_volumeBoundingElems`), and each entry has an `m_linkRef`: -1 for an element of the file itself, or the id of an element of a linked model.

| file | spaces | bounded by | in Revit's export |
|---|---:|---|---:|
| `rme_basic`, `rme_advanced` | 87 each | the file's own walls | 87 each |
| Snowdon Towers Electrical | 80 | the architecture it links | 0 |
| Snowdon Towers HVAC | 67 | the architecture it links | 0 |
| Snowdon Towers Plumbing | 39 | the architecture it links | 0 |
| RE1 Electrical, RE1 Mechanical | 9 each | the architecture they link | 0 |
| RE1 Plumbing | 11 | the architecture it links | 0 |

So a space with such an entry is left out, and the export diagnostics count it as `element_record_space_bounded_by_link`.

For Snowdon the logs of the exports say why Revit leaves them out. Each says "Space is not in a properly enclosed region", once for every one of the 186. The cloud that made those exports had each file alone, without its link. RE1's exports are its author's own, and whether the architecture was loaded isn't known. An export of an MEP file with its link loaded would settle whether Revit writes such spaces then.

## 4. What it leaves alone

- **What is in a space.** Revit's export of `rme_basic` puts 535 duct fittings, 324 pipe fittings, 181 lights and 130 air terminals in spaces, and others in rooms, where a room and a space lie in the same place. Which it chooses wasn't found, so rvt-rs puts an element in rooms as before and in no space.
- **Its phase.** Revit's exporter checks the phase of a room and not of a space (revit-ifc `ElementFilteringUtil.IsRoomInInvalidPhase`; CLEANROOM.md source 5), and so does rvt-rs.
- **Zones.** Revit writes `rme_basic`'s 51 HVAC zones as `IfcZone`. rvt-rs doesn't read them.

## Reproduce

```bash
gh workflow run measure.yml --ref main -f ref=39fa0414bd29260aa058890aeb03f0b4e7fa17a8 -f base=none -f samples=true -f models="sample-*-rme*" -f keep_ifc=true -f scorers="schema space_kinds_vs_ifc"
```

`space_kinds_vs_ifc` counts 87 `mep_space` on each save.
