# RE-607: linked files in one IFC, as Revit writes them

**Date:** 2026-12-24
**Issues:** #2290, #2530
**Files:** `corpus/original-linked-2020`, which @WallanceLee made with Revit 2020 (Apache-2.0): a host with two walls, and a wing with three that it links twice, turned and moved. For the GlobalIds also Core Interior (Revit 2024, MIT), BIM-Speed's Vitoria `ALD26 Before` (Revit 2018, CC BY 4.0) and, local only, Autodesk's `rme_basic` of 2024, each linked into that host. Revit's exports of those three are local, too
**Writer:** `merge_step` and `export_linked_step` (`src/ifc/link_merge.rs`), which `rvt-ifc --link-dir` uses
**Status:** positive

## 1. An export with everything in one file

Revit 2020 writes a file for each link, and none of them says where the link is (RE-605). Later versions can write the links into the host's file. No such export was at hand, so Revit 2024 made one from the two projects, in Autodesk's cloud. The add-in for it loads the wing and passes the two options that Revit's own export dialog passes: `ExportingLinks` and `FederatedLinkInfo`, the id and GlobalId of each link (revit-ifc, `IFCCommandOverrideApplication`).

The dialog has two forms of it. "In same project" gives each link a site of its own, and "in same site" puts the buildings of the links under the host's site. rvt-rs writes the first, and Revit's export in that form is `corpus/original-linked-2020/host-and-links-in-one-file.revit-2024.ifc`.

## 2. What's in it

| | in Revit's file |
|---|---|
| `IfcProject` | one, the host's |
| `IfcSite` | one for the host and one for each link, all under the project |
| `IfcBuilding`, `IfcBuildingStorey` | those of each file, under its site |
| the link's place | the site's placement: the link's `m_Trf`, relative to nothing. The building is at its site's origin |
| representation contexts | one `Model` context with its subcontexts, which the links use, too |
| owner history | one, with its person, organisation and application, for the host and the links. IFC4 allows an `IfcApplication` once |
| units | an `IfcUnitAssignment` for each file, all with the same units. The project has the last of them |
| GlobalIds | the host's as they are without links. Everything of a link has another one, of the first link too |

**GlobalIds.** An object's new GlobalId is a hash of the link's GlobalId, a colon and what the id is made from otherwise. For most objects that's its own GlobalId, so the new one follows from the two. But a wall goes through that twice: the result of the first is taken for the wall's own id. Revit's published exporter shows how that comes about. It reads an element's id from its `IfcGUID` parameter, which makes the first hash, and then makes the element's id from that (revit-ifc, `GUIDUtil.CreateGUIDBase` and `CreateGUID`).

Three bigger projects show which objects go once and which twice. The same add-in linked each into this host:

| hashed with the link's | what, in all four linked models |
|---|---|
| once | sites (4), buildings (4), storeys (29), curtain walls with a grid (42), and the type of a single instance: column types (282), space types (203), proxy types (5), pipe types of gutters (2) and a beam type |
| twice | every other element (8,941), rooms and spaces (203), systems, zones and groups (353), and the other types (1,110) |
| made from a text | openings, ports, grids, the types of doors and windows, five of eight roofs, and the parts of stairs made by sketch |

A basic wall that's written as an `IfcCurtainWall` goes twice like any wall (4 on Vitoria), so what counts is the grid.

rvt-rs goes by that table. From the GlobalIds in Revit's own exports of the four files by themselves, it makes the ones that 11,177 of the 11,179 objects and types in the first two rows have in the merged files. The other two are the gutters' types, which rvt-rs doesn't write. The third row has another 10,260. Their text is the exporter's own and has other ids in it, so there the new id can't be told from the old one. rvt-rs gives those new ids by their class, like the others, and they aren't Revit's. A property set or a relationship is named by a text, too, and rvt-rs makes those ids otherwise also in a file without links.

Two links can have GlobalIds that are the same but for the case of their letters, when one was made right after the other. Revit's export dialog adds a hyphen to the second then (revit-ifc, `IFCCommandOverrideApplication`), and so does rvt-rs. That's from the source alone, since no export here has such a pair.

**A building in its place.** Core Interior was also linked turned by 30 degrees and moved by (100, 50, 10) ft, and Revit saved that host. rvt-rs's merged export of it has all 1,287 objects and types of the first two rows under Revit's GlobalIds, in the same place of the tree, storeys included. Each of its 854 walls, columns, slabs, doors, windows and shading devices is in the same box as in Revit's file to 0.1 mm but for eight walls. Those lack a notch of 25 by 102 mm at one corner, and they lack it in the export of Core Interior by itself, too.

**Rooms.** Revit's merged file has Core Interior's 116 rooms, but none of the 76 in `rme_basic` and none of Vitoria's 73. (`rme_basic`'s 87 MEP spaces are there.) The published exporter looks in a linked file, too, for the host's last phase, by its ElementId (revit-ifc, `ExportOptionsCache.UpdateForDocument`). That's 3 in this host and in Core Interior, and 86961 in `rme_basic`. rvt-rs goes by each file's own last phase, so it writes them all.

## 3. What rvt-rs writes

`rvt-ifc --link-dir` exports each linked file and puts it into the host's IFC the same way. On this project the merged export has Revit's three sites, three buildings, eight walls and three wall types by their GlobalIds, and its nine storeys, each in the same place of the tree. The sites and buildings are where Revit's are, to a micrometre (`tests/linked_ifc_merge.rs`), and the bodies of the eight walls are in the same boxes to 0.1 mm.

Five other projects went through it in place of the wing, each linked twice: `rme_basic`, Vitoria, RE1's mechanical model, Einhoven and the BIM4LCA timber housing. Every GlobalId is in the merged file once, and IfcOpenShell finds nothing wrong with any of them, the schema's rules included but for `rme_basic`, which is 219 MB. The timber housing needs two units that the host lacks, for its thermal transmittances, and the project declares them.

Three things are otherwise than in Revit's export:

- **The storeys' GlobalIds** are those that Revit 2020's export gives this project, as in rvt-rs's export of the host by itself (RE-459). Revit 2024 gives the Levels of the same file others.
- **The units.** rvt-rs declares only the units that a file's values need. A unit that only a link needs is added to the project's.
- **The rooms** that Revit leaves out (section 2) are there.

## 4. What it leaves out

- Links to other kinds of file.
- Links that are unloaded or mirrored, as Revit does (section 5). stderr names them.
- The linked files in `--diagnostics`, which describes the host alone. What their exports have to say goes to stderr.

Only links are followed. A group that's kept in a file of its own (Discussion #2249) is loaded into the project as a group, going by [Revit's help](https://help.autodesk.com/cloudhelp/2017/ENU/Revit-Model/files/GUID-AD57A0E7-8DC6-45FD-8571-8FF51E5BC3A2.htm). Its elements would be the project's own then, with no link to follow. No file here is known to have such a group.

## 5. A link of each kind

`host-with-links-of-each-kind.revit-2024.rvt` is the host with six other links, all to copies of the wing. Revit 2024 made it in Autodesk's cloud and exported it, with the links that its export dialog would pass on (#2530):

| link | in Revit's export |
|---|---|
| loaded | a site |
| unloaded | nothing |
| mirrored | nothing |
| attached to a linked file | a site, where the host sees it |
| overlaid in a linked file | nothing |
| attached to an unloaded file | nothing |

**What the dialog passes on.** It collects every `RevitLinkInstance` of the project, which includes those of links inside linked files. It drops the ones that aren't loaded and those that are mirrored, scaled or skewed, and tells the user about the latter (revit-ifc, `IFCCommandOverrideApplication`, the same in 24.3.40 and 26.5.20). The add-in did the same.

**Mirrored links.** Passed on all the same, in another export of the host, the mirrored link came out wrong. Its site is turned by 180 degrees instead, so a wall that mirroring leaves at y = 0.3 to 6 ft is at y = -6 to -0.3 ft. This report used to say that Revit's exporter mirrors each element of such a link by itself. That was read out of its source, and the file shows otherwise. rvt-rs leaves the link out and says so.

**Links inside a linked file.** One that's attached there has an instance and a type of its own in the host. The instance's `m_parentInstanceId` names the instance of the file that holds it, and its `m_Trf` is its place in the host. So it's one more link of the host, and its objects' GlobalIds are hashed from that instance's. One that's overlaid has no record in the host.

**Loaded or not.** The host's `TransmissionData` has two states for each link type but those inside a linked file, a `LastSavedLoadState` and a `DesiredLoadState`. @WallanceLee found both in a Revit 2020 project with an unloaded link (#2530). Which of them counts was put to Revit 2024, with two copies of the host in which every link's desired state was the opposite of its saved one. One copy was marked as transmitted (`isTransmitted`, `TransmissionData.IsTransmitted` in the API). Revit opened the ordinary copy with the links in their saved states, and the transmitted one with them in the desired states. A link inside a linked file was loaded when the one that holds it was, as [Autodesk's guide](https://help.autodesk.com/view/RVT/2024/ENU/?guid=Revit_API_Revit_API_Developers_Guide_Advanced_Topics_Linked_Files_Managing_External_Files_html) says. rvt-rs goes by the same. `Not Found` is the state of a link whose file was missing when the host was saved. rvt-rs writes such a link if its file is in the folder.

rvt-rs's merged export of this host has Revit's five sites, five buildings, fifteen storeys, fourteen walls and five wall types, each in the same place (`tests/linked_ifc_merge.rs`).

## Reproduce

```bash
rvt-ifc corpus/original-linked-2020/linked-host-2020.rvt -o merged.ifc --link-dir corpus/original-linked-2020
cargo test --test integration linked_ifc_merge
```
