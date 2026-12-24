# RE-605: links to other files, and where Revit's export puts them

**Date:** 2026-12-24
**Issue:** #2290
**Files:** `corpus/original-linked-2020`, which @WallanceLee made with Revit 2020 (Apache-2.0): a host with two walls, a wing with three that it links twice, and Revit 2020's own IFC4 exports of all of it
**Reader:** `linked_models` (`src/research/native_linked_models.rs`, #2474), in `rvt::research`. No export follows a link yet
**Status:** positive, on one host with links that are moved

## 1. What the file says

A link is an `RvtLinkSymbol`, which is its type, and an `RvtLinkInstance` for each place it's in.

| field | what it has |
|---|---|
| `InstanceInfo.m_symbolId`, in the instance | the type |
| `InstanceInfo.m_Trf`, in the instance | the place: the rows of a rotation (`m_3x3`) and an origin in feet (`m_or`) |
| `SymbolInfo.m_name`, in the type | the linked file's name |
| `RvtLinkSymbol.m_otherDocModelLocation` | its path |

In 55 files 28 have links, 66 in all, and every one of them is read. CI checks those of the RE1 models, of the two housing models it fetches, of Autodesk's `rst_basic` samples and of this host (`tests/native_linked_models.rs`). The rest was read here once. Of the 64 in the other files 56 are at the origin, seven are turned there and one is moved (local only). So this host is the first file with links that are both turned and moved, and the first whose author says by how much:

| link | the author's | the record's |
|---|---|---|
| A, 2488 | 30°, (30, 5, 0) ft | the same |
| B, 2490 | -45°, (55, 15, 2) ft | the same |

A point of the linked file, turned by the three rows and moved by the origin, is where it is in the host.

## 2. Revit's export

Revit 2020 writes a file for the host and one for each link.

- **The host's file** has its own two walls and nothing of the links.
- **A link's file** has the wing's three walls, but not where the link is in the host. In A's the building is at the origin. In B's it's turned by -75° and at (42.4058, 42.6837, 2) ft. That's B's place times the inverse of A's, to a millionth of a foot: the turn and move that take A to B in the host, made from the origin. So none of the three files says where the links are. The host's `.rvt` does.

  It isn't B as seen from A. That would be the inverse of A's place times B's, -75° and (26.6506, -3.8397, 2) ft, and moving both files by A's place would put B wrong. The two are the same where neither link is turned.
- **The names** of the two files end in the GlobalIds of 2488 and 2490.
- **The GlobalIds inside** are the same in A's and B's file, all 116 of them, from the project to the last relationship.

The source that Autodesk published for this version (revit-ifc, tag `IFC_v20.0.0`, `Exporter.cs`) puts the second file at its link's own place in the host, and here it isn't there. The files are what counts.

## 3. rvt-rs on the two projects

rvt-rs exports each project by itself, and all five walls have the GlobalId, name, Tag and box of Revit's. Three of them are on another storey. That's expected: both projects have two Levels at 0.0, and Revit 2020 puts those together, where later versions keep both (RE-592).

## 4. What one file for all of them needs

- **The place** of each link, from `m_Trf`. Revit's own file for a link has another one, so its elements are to be taken relative to its `IfcBuilding`.
- **GlobalIds.** One IFC file can have each only once, so what's in B needs others than what's in A. Newer versions of Revit can write links into the host's file, but no such export is here yet. Their published source makes some of the ids from the link's own and the element's (`GUIDUtil.GenerateIFCGuidFrom`).

## Reproduce

```bash
cargo run --profile ci -p rvt-probes --example probe_2290_native_links -- corpus/original-linked-2020/linked-host-2020.rvt
cargo test --test integration native_linked_models
```
