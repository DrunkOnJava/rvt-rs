# RE-628: trees, shrubs and people are drawn from the mesh Revit saves for them

**Date:** 2026-12-25
**Issues:** #1191 (bodies from saved meshes), #355 (rendered content), #2260 and #2320 (the reader, by shifatrHtH and sebgoubier)
**Follows:** RE-300 (a lamp's light source is left out of its body), RE-342 (saved graphics before Revit 2023), RE-557 (elements that draw nothing)
**Files:** Autodesk's `rac_advanced` and `rac_basic` samples (pinned in `research/autodesk-sample-projects.tsv`) and Snowdon Towers Architectural 2024, with Revit's own exports of them: one of `rac_advanced` by Revit 2021 and one of `rac_basic` by Revit 2018, both public, and others by Revit 2024 and 2026 (local only)
**Status:** positive. Three projects have 181 such elements, and 173 of them now have the surface of Revit's own export within 1 mm. Five more are within 5 mm, two within 3 cm, and one tree is 23 cm off at one place.

## 1. What was missing

A plant or a person from Revit's library of rendered content (families whose names start with `RPC`) was its record's box: a cube 42 ft wide around an oak. Its saved graphics hold no solid. They hold a filter with a `GImposter`, the picture that Revit renders, and beside it a `GPolyMesh`, the coarse shape that it shows in a view. The export leaves out any filter with a `GImposter`, since in a lamp that's the light source (RE-300).

shifatrHtH found what tells the two apart and sebgoubier made it a pass of its own (#2260, #2320): the imposter's asset is a named one of the library, type 5, and the filter holds no other shape. It stayed behind a switch, because only one tree of the reference models could be held to an export of Revit's.

## 2. Held to Revit's exports

How far the farthest point of either surface is from the other's, for every element of these families:

| file | Revit's export | elements | the same surface (1 mm) | within 5 mm | 5 cm | further |
|---|---|---:|---:|---:|---:|---:|
| `rac_advanced` 2023 | 2021 | 33 | 33 | | | |
| `rac_advanced` 2026 | 2026 | 33 | 32 | | 1 | |
| `rac_basic` 2024 | 2024 | 21 | 17 | 3 | | 1 |
| Snowdon Towers Architectural 2024 | 2024 | 127 | 123 | 2 | 2 | |
| `rac_advanced` 2019 | 2021 | 33 | 33 | | | |
| `rac_basic` 2018 | 2018 | 10 | 10 | | | |

The 33 against Revit 2021 are the same triangle for triangle, on both saves. Later exporters join neighbouring triangles into polygons, of up to 491 corners and not in one plane, and each program that reads them cuts them into triangles in its own way. That's what is off on the rest: face by face, the corners of a hawthorn, two people and two oaks are Revit's within 0.003 mm, and on the three of them that are off a single polygon is cut differently.

Revit 2018's export has only ten of the 21, and wrote them 304.8 times too small, a foot as a millimetre. Made that much larger and turned with the site, all ten have the same triangles and the same corners within 0.001 mm.

`rac_basic`'s saves of 2015 and 2022 have a mesh for all 21, too. No export of those is at hand.

## 3. The rule

- An element of the Planting or Entourage category whose saved graphics draw nothing is read again, with that mesh. That's on files of every release now.
- What draws something otherwise isn't read again, and a lamp's light source stays out.
- Its material stays `<Unnamed>`, as in Revit's exports (RE-202), and it has no colour.

## 4. Measured

MEASURETEXT

## Reproduce

```bash
cargo run --profile ci -p rvt-probes --example probe_rendered_content_viewer -- racadvancedsampleproject.rvt
cargo run --profile ci -p rvt-probes --example probe_rendered_content_viewer -- racadvancedsampleproject.rvt --without
```
