# RE-643: the ground from before toposolids is the `IfcSite`

**Date:** 2026-12-25
**Issues:** #1158 (what files from before Revit 2024 still lack), #2547 (kinds that were missing without a word)
**Follows:** RE-21 (which records are placed), RE-524 (toposolids), RE-622 (built-in names by language), RE-629 (saved meshes with one normal a facet)
**Files:** two projects of our own, made by Revit 2024 and Revit 2026 (Apache-2.0, `corpus/original-grounds-2024-2026`); Core Interior (MIT, `magnetar-io/revit-test-datasets`); Autodesk's `rac_basic` and `rac_advanced` samples (local only)
**Reference exports:** Revit's own of each, by the release that saved the file: 2024 and 2026 beside our two, 2024 of Core Interior and, local only, 2024, 2025, 2026 and 2027 of the samples. Two older ones, by Revit 2017 in IFC4 and by Revit 2021 in IFC2X3 (public elsewhere), are read in §4
**Scorer:** `tools/re/ground_vs_ifc.py`
**Status:** positive. On all nine pairs of a file and its own release's export the surfaces are Revit's, to 0.001 mm and 0.003 ft², with its names, classes and GlobalIds

## 1. The question

Until Revit 2024 brought the toposolid, the ground of a project was a topography surface: a mesh over points that someone placed or imported. Later releases still open and save one. Its category is `OST_Topography` (−2001340) and its class `SiteSurface`. rvt-rs read neither, so the ground was missing from every export of such a project.

## 2. What Revit writes

There are three kinds of surface, and the record says which one it is:

| | in the record | name |
|---|---|---|
| the ground itself | neither of the two below | `Surface:<ElementId>` |
| a sub-region of it | `m_isSiteArea` | `Subregion:<ElementId>` |
| the ground under a building pad | `m_constrainingSurfaceId` names the ground that the pad is set in | `Surface:<ElementId>` |

**Up to Revit 2025** all of them are the body of the project's `IfcSite`, one `IfcPolygonalFaceSet` each in a `SurfaceModel`, in the coordinates of the model. **From Revit 2026 on** only the ground that names the site is. A second ground, a sub-region and the ground under a pad are each an `IfcGeographicElement` `NOTDEFINED` on a storey, with a type object of the same name and Tag.

The site takes its name from the ground with the lowest ElementId, `Surface:411452`, and the `Reference` in its `Pset_SiteCommon` is `Surface`. A site without a ground is `Default`, which rvt-rs has as `Default Site`.

We asked Revit for what no sample shows. An add-in of ours made a project with a flat ground, one with hills, a sub-region and a building pad in Revit 2024 and in Revit 2026, and each exported it. Revit 2026 and 2027 also exported the one of Revit 2024, and write it as they write their own. So it's the exporter that decides, and rvt-rs takes the release that saved the file.

**A flat ground is written, too.** The box of its record has no height, and rvt-rs takes a record without a volume for an element that draws nothing. For this category an area is enough.

**What isn't written.** `rac_basic` has another ground of the same box, 800334. Its record's `m_unplacedOwnerId` names an `ElementGroupType`: it's part of the definition of a group and stands nowhere. The rule of RE-21 leaves it out, since its element record names a container.

## 3. The mesh

Each surface has a saved `GPolyMesh` with a `FacetedTopology0`. Its `m_normalsFlag` is 0, and it holds one normal for each point, not for each facet: 607 for the 1,024 facets of `rac_basic`'s ground. They're for shading and lean from facet to facet. rvt-rs refused such a mesh, `unsupported normal cardinality`. It's read now, unless a facet has all three of its normals pointing the other way.

RE-342 (§9.3) had counted 136 of these meshes in 27 open files and couldn't say what their normals belong to. On the four files looked at here they're all grounds: six in `rac_basic` 2024 and 2027, four in `rac_advanced` 2026 and six in Core Interior. With as many on each of the 13 saves of those two samples, that makes the 136.

Without a mesh a surface is written without a body and counted (`exported.site_surfaces_without_body`), as a toposolid is (RE-524): the box of a ground would bury the building.

## 4. Held to Revit's exports

| project | saved and exported by | surfaces | ft², Revit | ft², rvt-rs | farthest point from the other's surface |
|---|---|---:|---:|---:|---:|
| a flat ground, our own (local only) | Revit 2024 | 1 | 10,000.000 | 10,000.000 | 0.000 mm |
| the same (local only) | Revit 2026 | 1 | 10,000.000 | 10,000.000 | 0.000 mm |
| two grounds, a sub-region and a pad, our own | Revit 2024 | 4 | 20,695.187 | 20,695.187 | 0.000 mm |
| the same | Revit 2026 | 4 | 20,695.187 | 20,695.187 | 0.000 mm |
| Core Interior | Revit 2024 | 2 | 43,048.911 | 43,048.911 | 0.000 mm |
| `rac_basic` (local only) | Revit 2024 | 3 | 46,738.632 | 46,738.633 | 0.001 mm |
| `rac_advanced` (local only) | Revit 2025 | 3 | 530,076.567 | 530,076.570 | 0.001 mm |
| the same (local only) | Revit 2026 | 3 | 530,076.567 | 530,076.569 | 0.001 mm |
| the same (local only) | Revit 2027 | 3 | 530,076.567 | 530,076.569 | 0.001 mm |

The distance is measured both ways. Revit joins facets that lie in one plane into polygons, so the facets themselves are not the same.

**What is said of them.** For the site that's its name, `LongName`, GlobalId and `Reference`, and for an element its class, predefined type, name, GlobalId, `Reference`, storey and type object. All of it is Revit's on the nine pairs. (Core Interior's export has no property sets, and so no `Reference`.)

**Colour.** A surface takes the material of its own `MATERIAL_ID_PARAM`, and where it has none, the one of its category's style. That gives the three of `rac_basic` `Grass`, and on `rac_advanced` the sub-region `Site - Tarmacadam` and the others `Site - Grass`, as in Revit's exports (all of them local only). Revit 2027's leaves the ground under the pad without a colour, and Revit 2025's and 2026's don't. That ground has no material of its own, so rvt-rs gives it none on a file of Revit 2027 either, and its category's on earlier ones. That rests on this one surface: the grounds of our own projects have no colour in any export. No material is associated with a surface, in Revit's exports or here.

**Two older exports** show that this is no rule of 2024 alone, and what has changed since. Revit 2017's of `rac_basic` has the same three surfaces in the body of a site of the same name. Its coordinates are 304.8 times too small, so the whole ground is 0.5 ft², and its site has the GlobalId of the surface itself. In the exports by Revit 2024 and later it's the one of the project's site, which rvt-rs writes on every file. Revit 2021's of `rac_advanced` is in IFC2X3 and was made from a save of 2020 or before. In it the ground, the sub-region and the ground under the pad are an `IfcBuildingElementProxy` each. They have the facets and the areas that rvt-rs reads from the 2021 save: 12,313 facets with 470,959 ft², 249 with 39,575 ft² and 50 with 19,542 ft². In the model's own coordinates no corner of either is further than 0.001 mm from the other's surface.

## 5. Where else it shows

- The GLB and the viewer draw the surfaces, and the viewer's tree lists them under "Unassigned", since they are elements there without a storey. In the IFC file those of the site are not elements, so the diagnostics count them apart (`exported.site_surfaces`) and `building_elements` leaves them out.
- `rvt-ifc` says in its summary that the ground is the body of the `IfcSite`, and with how many surfaces.
- A linked file keeps an `IfcSite` of its own in one combined export (#2460), and so its own ground.

## 6. Reproduce

```bash
gh workflow run measure.yml --repo DrunkOnJava/rvt-rs --ref main -f ref=905eae7e2373fdfc86037f9174d29eecf9c2d661 -f base=main -f models="own-grounds-* core-interior" -f scorers=ground_vs_ifc
python3 tools/re/ground_vs_ifc.py <rvt-rs's export>.ifc <Revit's export>.ifc
```
