# RE-569: the number of layers of a wall's type tells which quantities Revit's export writes on it

**Date:** 2026-12-23
**Issues:** #1046 (quantities Revit computes from its joined geometry), #1016 (quantities), W7 of [`docs/release-1.0-criteria.md`](../../docs/release-1.0-criteria.md); follows RE-292 (`GrossFootprintArea`), RE-388 (a wall's quantities from its saved mesh), RE-399 (which walls Revit leaves quantities off) and RE-405 (a layered wall's box isn't its solid)
**Artefacts:** the BIM4LCA housing and office in concrete and in timber, each as built and at permit, and Autodesk's `rac_basic` and `rst_basic` (all Revit 2024, held to Revit's own IFC4 exports; the exports of the last two are local only)
**Probe:** `probes/examples/probe_re569_wall_solids.rs`. **Scorers:** `tools/re/wall_solids_vs_ifc.py`, `tools/re/qtos_vs_ifc.py`
**Status:** Positive for walls of one layer: 1,194 of the 1,442 footprint areas in the reference models' exports are equal, where 386 were, and none differs. A layered wall's areas follow the number of layers too, but only in Revit's Reference View exports, so one that had no areas still has none.

## 1. The question that was closed

Revit's export writes a wall's quantities in one of two sets. Most walls have the full one: `GrossSideArea`, `NetSideArea`, `GrossVolume`, `NetVolume`, `Height`, `Width` and sometimes `GrossFootprintArea`. A few have `NetVolume`, `Width` and `Length` alone. The choice is made inside Revit (`CanExportWallGeometryAsExtrusion`, which revit-ifc calls and doesn't contain).

RE-388 gave the areas only to a wall whose mesh has four vertical faces or fewer, or is a prism less its openings, since nothing told the others apart. RE-399 looked at Revit's own bodies and at the voids and found nothing either, and closed the question until there's a new signal. RE-292 tried the features of a wall's record for `GrossFootprintArea` and was wrong on 42 of 258 walls with the best of them.

None of them looked at the number of layers in the wall's type.

## 2. What it says

These are Reference View exports. All walls of the eight files that Revit gives quantities and rvt-rs exports, by the number of layers rvt-rs reads for their type. Each version of a building is counted, and the different walls are in brackets.

| Revit's export has | one layer | two or more |
|---|---:|---:|
| the full set, with `GrossFootprintArea` | 1,344 (531) | 3 (2) |
| the full set, without it | 0 | 2,350 (847) |
| `NetVolume` alone, of the areas and volumes | 129 (61) | 3 (3) |

- **A layered wall has the full set.** The three without are 1494012, 3484876 and 3491311 of the concrete office as built, three walls that meet at one edge of its roof. Revit's export draws every other layered wall layer by layer and these three as one solid. 1494012 has an edited elevation profile, and the other two are joined to it one after the other. In the other three versions of the office these walls aren't exceptions.
- **A wall of one layer with the full set has a `GrossFootprintArea`,** however short it is. RE-292 had one exception, 3184170, as long as half its thickness, and took a round bound for it: three times as long as thick. Its type has three layers. 45 different walls of one layer are shorter than that bound and all have the area, one of them half as long as it's thick.
- **Which walls of one layer have the full set** isn't told by this. RE-388's gate stays for them.

## 3. When the largest face is Revit's

revit-ifc's `PropertyUtil.CreateWallBaseQuantities` adds up, over the solids it gets for a wall, the area of each one's largest vertical face, for `NetSideArea`. For `GrossSideArea` it takes the largest area inside the first loop of a vertical face, and `GrossVolume` is that times the wall's width. The saved graphics hold a wall as one `Geometry` object. `probe_re569_wall_solids` prints it with its vertical faces.

Held to `NetSideArea` on the walls of more than one layer, whose saved mesh is closed and in one piece:

| the largest vertical face between the wall's two sides | Revit's area | other | none |
|---|---:|---:|---:|
| there is none | 1,888 (727) | 0 | 0 |
| smaller than 10 square feet | 134 (67) | 0 | 0 |
| 10 square feet or more | 208 (78) | 5 (4) | 1 (1) |

- **A face between the sides** is a step between two layers. The small ones are at a joint, where one layer goes further than the next (RE-562).
- **The four that differ** have a layer that's a body of its own for a good part of the wall. On 428588, 428745 and 430859 of `rac_basic` a sloped roof takes some layers further down than the others, and on 1348536 of the timber office a door leaves one standing in its opening. Revit's exporter gets more than one solid there: its area is the largest face's and a second one's (41.67457 and 4.99783 m² on 428745).
- **`GrossSideArea` is the same area where no vertical face has a hole,** on 1,890 of 1,890 walls that pass. Where one has, it's right on 51, larger on 58 and smaller on 23: the first loop of a face can be the hole's.
- **On a wall of one layer** RE-388's gate, four vertical faces or fewer, lets one through that has a volume alone: 493612 of `rac_basic`, with a sloped top and a mitred end. 19 walls (6) with a sloped top and square ends have the full set, and so do 21 with a level top and a mitred end.

## 4. The kind of export decides on a layered wall

The table of section 2 doesn't hold for every kind of export. revit-ifc's `WallExporter` writes a wall's quantities where it draws the wall along its axis. Where it doesn't, it writes them only when it exports by components, which is what the Reference View does with a wall of several layers.

A first version wrote the areas, the gross volume and the height on every layered wall that section 3 allows. On the four BIM4LCA buildings' exports and `rac_basic`'s, all Reference View, that was right on every wall. On the held-out CIADD house, exported in another view, it wrote 27 quantities that Revit's export doesn't have ([Measure run 51344539024](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51344539024), counts only). Where Revit's exports disagree rvt-rs leaves a value out, so a layered wall keeps RE-388's gate, and one that didn't pass it still has no areas.

## 5. What rvt-rs writes

- **`GrossFootprintArea`** on a wall of one layer that has the areas: the area of the plan it's drawn from. That plan has to be a rectangle, and the wall's mesh as long and as thick to 0.0002 ft, with the same area at its top or its base. A mitred end is as long as a square one and has less area.
- **`GrossSideArea` and `GrossVolume`** on every wall that has its `NetSideArea` and no vertical face with a hole. It's the same area there. Before, the two largest faces had to agree on it. Layered walls that pass RE-388's gate gain them too, 38 on five of the files, and all are Revit's.
- **No areas** on a wall of one layer with a sloped top and a mitred end.
- RE-292's bound is gone.

[Measure run 51363584030](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51363584030) against `main`, with every version of a building counted. It measured this change together with RE-573's, which touches no quantity.

| Revit's quantity, on the reference models | in Revit's exports | equal before | equal now | different |
|---|---:|---:|---:|---:|
| `GrossFootprintArea` | 1,442 | 386 | 1,194 | 0 |
| `GrossSideArea` | 3,756 | 2,957 | 3,070 | 0 |
| `GrossVolume` | 3,756 | 2,957 | 3,070 | 0 |

On the held-out projects 6 more are equal, none differs and the CIADD house is as it was. rvt-rs writes no quantity that Revit's export leaves out that it didn't write before. Core Interior's export was made with base quantities off (RE-242), so its walls' 204 new footprint areas have nothing to be held to.

One wall of the held-out models had a footprint area that isn't Revit's, 0.8 times it. It's the wall whose export names another type than its saved file does (#1048, RE-253), so its `Width` and side areas were set apart already, and its footprint area now is too.

## 6. What is left

- A layered wall's areas. They're Revit's in a Reference View export by the rule of section 3, for whoever wants that view's values.
- Which walls of one layer with more than four faces have the areas.
- The footprint areas of walls with a mitred end or a plan that's no rectangle, and of walls whose areas aren't written.
- **`NetVolume` of an open mesh.** The volume a mesh's triangles enclose is Revit's `NetVolume` on 3,868 of the 3,871 walls held to it, open meshes among them, and within 0.01 % on the other three. rvt-rs leaves out the 217 whose mesh doesn't close.

## Reproduce

```bash
cargo run --release -p rvt-probes --example probe_re569_wall_solids -- model.rvt > walls.jsonl
python3 tools/re/wall_solids_vs_ifc.py -v walls.jsonl revit.ifc
python3 tools/re/qtos_vs_ifc.py rvt-rs.ifc revit.ifc
```
