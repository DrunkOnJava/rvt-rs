# RE-569: the number of layers of a wall's type tells which quantities Revit's export writes on it

**Date:** 2026-12-23
**Issues:** #1046 (quantities Revit computes from its joined geometry), #1016 (quantities), W7 of [`docs/release-1.0-criteria.md`](../../docs/release-1.0-criteria.md); follows RE-292 (`GrossFootprintArea`), RE-388 (a wall's quantities from its saved mesh), RE-399 (which walls Revit leaves quantities off) and RE-405 (a layered wall's box isn't its solid)
**Artefacts:** the BIM4LCA housing and office in concrete and in timber, each as built and at permit (Revit 2024, Revit's own IFC4 exports)
**Status:** Positive. QUANTSTATUS

## 1. The question that was closed

Revit's export writes a wall's quantities in one of two sets. Most walls have the full one: `GrossSideArea`, `NetSideArea`, `GrossVolume`, `NetVolume`, `Height`, `Width` and sometimes `GrossFootprintArea`. A few have `NetVolume`, `Width` and `Length` alone. The choice is made inside Revit (`CanExportWallGeometryAsExtrusion`, which revit-ifc calls and doesn't contain).

RE-388 gave the areas only to a wall whose mesh has four vertical faces or fewer, or is a prism less its openings, since nothing told the others apart. RE-399 looked at Revit's own bodies and at the voids and found nothing either, and closed the question until there's a new signal. RE-292 tried the features of a wall's record for `GrossFootprintArea` and was wrong on 42 of 258 walls with the best of them.

None of them looked at the number of layers in the wall's type.

## 2. What it says

All walls of the eight files that Revit gives quantities and rvt-rs exports, by the number of layers rvt-rs reads for their type. Each version of a building is counted, and the different walls are in brackets.

| Revit's export has | one layer | two or more |
|---|---:|---:|
| the full set, with `GrossFootprintArea` | 1,344 (531) | 3 (2) |
| the full set, without it | 0 | 2,350 (847) |
| `NetVolume` alone, of the areas and volumes | 129 (61) | 3 (3) |

- **A layered wall has the full set.** The three without are 1494012, 3484876 and 3491311 of the concrete office as built, three walls that meet at one edge of its roof. Revit's export draws every other layered wall layer by layer and these three as one solid. 1494012 has an edited elevation profile, and the other two are joined to it one after the other. In the other three versions of the office these walls aren't exceptions.
- **A wall of one layer with the full set has a `GrossFootprintArea`,** however short it is. RE-292 had one exception, 3184170, as long as half its thickness, and took a round bound for it: three times as long as thick. Its type has three layers. 45 different walls of one layer are shorter than that bound and all have the area, one of them half as long as it's thick.
- **Which walls of one layer have the full set** isn't told by this. RE-388's gate stays for them.

## 3. What rvt-rs writes

- **On a layered wall** whose saved mesh is closed and in one piece: `NetSideArea`, and where its two sides agree on it `GrossSideArea` and `GrossVolume`, whatever the number of its faces, and the `Height` where the mesh confirms it. A wall whose top is stepped under a floor is left out: 3491311 is one, and it's the only one of the three exceptions whose mesh is closed.
- **On a wall of one layer** that has the areas: `GrossFootprintArea`, the area of the plan it's drawn from. That plan has to be a rectangle, and the wall's mesh has to be as long and as thick to 0.0002 ft. That leaves out walls 1815837 and 1815844 of the office, as built, which rvt-rs draws 0.2 mm too long, and 1892047 at permit, 20 cm too long.
- RE-292's bound is gone.

QUANTRESULT

## 4. What is left

QUANTLEFT

## Reproduce

```bash
python3 tools/re/qtos_vs_ifc.py rvt-rs.ifc revit.ifc
```
