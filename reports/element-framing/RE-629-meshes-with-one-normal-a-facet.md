# RE-629: a saved mesh that holds one normal for each facet is read on every element

**Date:** 2026-12-25
**Issues:** #2547 (24 signs of one model drawn as boxes), #1191 (bodies from saved meshes)
**Follows:** RE-342 (the classes of a saved mesh's topology), RE-628 (trees and people)
**Files:** the BIM4LCA office at building permit (Revit 2024, CC BY-SA 4.0) with Revit's own export of it; Autodesk's `rac_advanced` 2026 and `rac_basic` 2024
**Probe:** `probes/examples/probe_re629_faceted_topologies.rs`
**Status:** positive. Two toilets of the office go from 346 mm off to 7 mm at most

## 1. What was refused

A family's saved graphics can hold a `GPolyMesh`: points, facets, and normals. Its topology is of one of several classes, and rvt-rs read two of them on any element:

- `FacetedTopology0` with `m_normalsFlag` 0 and no normals, or as many as facets (one for each point is read since RE-643);
- `FacetedTopology9`, in files from before Revit 2023, with one normal for each facet (`m_normalsFlag` 2).

`FacetedTopology8` derives from the first and adds an array of its own, `m_edgeVisFlagsArr`, which says which edges to draw. rvt-rs read it only in rendered content (trees and people). On any other element it stopped at `unsupported faceted topology`, and the element was drawn as a box. In #2547 24 signs of one model stop there. They turned out to be of another class (§4).

## 2. What it holds

| file | meshes of this class | facets | normals within 0.1 degree of the facets' winding | in a lamp's filter |
|---|---:|---:|---:|---:|
| the office at building permit | 13 | 414 | 414 | 0 |
| `rac_advanced` 2026 | 12 | 7,951 | 7,951 | 12 |
| `rac_basic` 2024 | 10 | 5,443 | 5,443 | 10 |

A lamp's filter is its light source, which no export draws (RE-300). RE-342 had measured 183,078 such facets in rendered content, all with a normal that follows the winding.

So it says the same as the class before 2023 does. It's read on every element now, on the same condition: one normal a facet, and every one of them along the winding. A mesh with one that isn't keeps its box. A `FacetedTopology0` with one normal a facet is read on that condition too. `rac_basic` has one, in a lamp's filter.

## 3. Held to Revit's export

Two elements of the office change, both toilets of one type (1414271 and 2607843, `76115-01:WC-2`). They were boxes, up to 346 mm from Revit's surface. Now no point is further than 7 mm from it, and every corner of Revit's body is within 0.001 mm of one of ours. Revit's export draws one of the toilet's pieces with fewer facets, 140 for our 550, and that's the 7 mm.

**On every model of Measure** (run [51777261949](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51777261949), together with RE-539 §6, RE-640 and RE-641) one more project has such meshes, a held-out house saved by Revit 2026. Of it only counts are read: 6 of its 6 `IfcSanitaryTerminal` and 5 of its 6 `IfcFurniture` have Revit's body, where none had. No body gets worse on any model.

No export of Revit's at hand has a sign of this kind, so whether those of #2547 are drawn right is for the reporter to say.

## 4. Any class

red1oon ran the change on the signs of #2547, and all 24 still stopped at `unsupported faceted topology`. So their class is neither 0 nor 8. The schema of a Revit 2025 file has 54 numbered ones. Beside the points, the facets and the normals they hold what some meshes need: which edges to draw, and texture coordinates in one of two forms. In the files at hand from Revit 2023 on only 0 and 8 are met, and in those from before also 9.

A class's name says nothing about whether its mesh is read right, but its normals do. So the name isn't asked any more. A mesh with one normal a facet is read whatever its class, on the condition of §2: every facet's corners are there, and every one of its normals follows the winding. A layout that rvt-rs got wrong can't pass that on a whole mesh. `FacetedTopology9`, which was read only in files from before Revit 2023, falls under it on every release.

A mesh that isn't read says why, with its class and how it binds its normals: `unsupported normal binding 1 of FacetedTopology17`, for one. So if the signs still aren't drawn, the next report of them will name what to look at.
