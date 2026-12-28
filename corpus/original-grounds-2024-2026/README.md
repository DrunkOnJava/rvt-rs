# Two grounds from before toposolids, made and exported by Revit 2024 and 2026

A project with two topography surfaces, and Revit's own IFC4 export of it, once by Revit 2024 and once by Revit 2026. Since Revit 2024 a new ground is a toposolid, but projects from before keep their surfaces, and the API still makes them. The two releases write them differently ([RE-643](../../reports/element-framing/RE-643-the-ground-in-the-site.md)).

## What's in it

| | 2024 | 2026 |
|---|---:|---:|
| a flat ground, 100 ft by 100 ft, at 0 ft | 2746 | 2797 |
| a ground with hills of up to 4 ft, 200 ft east of it | 2772 | 2823 |
| a sub-region of the second, 40 ft by 40 ft | 2798 | 2849 |
| the ground under a building pad that is set 3 ft into the first | 2805 | 2856 |
| the pad | 2812 | 2863 |

Revit 2024 writes all four surfaces in the body of the `IfcSite`, and names the site after the first: `Surface:2746`. Revit 2026 keeps only the first there, and writes each of the others as an `IfcGeographicElement` with a type object of its own.

## How it was made

- **Author and copyright:** Griffin Long, 2026. **Licence:** Apache-2.0 for every file here ([corpus/LICENSE](../LICENSE)).
- [`builder/TwoGrounds.cs`](builder/TwoGrounds.cs) builds the project with Revit's API, from `Application.NewProjectDocument(UnitSystem.Metric)`. There's no template and no loaded family.
- It ran in Revit 2024 (24.3.60.12) and in Revit 2026 (26.5.0.14) in Autodesk's cloud (Automation API). The files' one user name, `acesuser`, and the one path in them are the cloud jobs'.
- The `.rvt` files are as Revit saved them (`SaveAsOptions.Compact`).
- The `.ifc` files are the same Revits' exports with `IFCVersion.IFC4RV`. Revit 2026 writes no property sets in the cloud, so its export has no `Pset_SiteCommon`. Their line endings are LF here, as in all text files of this repository. As exported they had 13,573 and 11,368 bytes, SHA-256 `32bf3424a21be092959a81355d291a945f19e8b55df583fe976a724da887fb26` and `99ca9ba65fccf9973a4e3b4b2b44f8834b72e8860908d32c9e42c97fd12b670b`.

| File | Bytes | SHA-256 |
|---|---:|---|
| `two-grounds-2024.rvt` | 454,656 | `b8649916734ffbaf5eec0a0c374836c9021b65804194bc0efa3886ce796be794` |
| `two-grounds-2024.ifc` | 13,392 | `2535599a09e88428cf9ccc307efb754ca0305471c900613cd5a18caf1b117413` |
| `two-grounds-2026.rvt` | 471,040 | `c3805c523b5bec657ac651e2c37e4bbf631df031bd600480316e183643188b0c` |
| `two-grounds-2026.ifc` | 11,214 | `22aa8766f04f929213369ed2695a061bfeaca68679882caed3ae851864ee4f74` |

Measure exports both in every run and holds the site and the surfaces to Revit's (`tools/re/ground_vs_ifc.py`, models `own-grounds-2024` and `own-grounds-2026`).
