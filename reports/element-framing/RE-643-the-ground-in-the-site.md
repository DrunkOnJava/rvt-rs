# RE-643: the ground from before toposolids is the `IfcSite`

**Date:** 2026-12-25
**Issues:** #1158 (what files from before Revit 2024 still lack), #2547 (kinds that were missing without a word)
**Follows:** RE-21 (which records are placed), RE-524 (toposolids), RE-622 (built-in names by language), RE-629 (saved meshes with one normal a facet)
**Files:** two projects of our own, made by Revit 2024 and Revit 2026 (Apache-2.0, `corpus/original-grounds-2024-2026`); Autodesk's `rac_basic` and `rac_advanced` samples (local only)
**Reference exports:** Revit 2024's and 2026's own beside those two; of the samples, exports by Revit 2017, 2024, 2025, 2026 and 2027 in IFC4 and one by Revit 2021 in IFC2X3 (local only)
**Scorer:** `tools/re/ground_vs_ifc.py`
**Status:** positive. STATUS643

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

The site takes its name from the ground with the lowest ElementId, `Surface:411452`. Its `LongName` is empty then, and the `Reference` in its `Pset_SiteCommon` is `Surface`. A site without a ground is `Default`, which rvt-rs has as `Default Site`.

We asked Revit for what no sample shows. An add-in of ours made a project with a flat ground, one with hills, a sub-region and a building pad in Revit 2024 and in Revit 2026, and each exported it. Revit 2026 and 2027 also exported the one of Revit 2024, and write it as they write their own. So it's the exporter that decides, and rvt-rs takes the release that saved the file.

**A flat ground is written, too.** The box of its record has no height, and rvt-rs takes a record without a volume for an element that draws nothing. For this category an area is enough.

**What isn't written.** `rac_basic` has another ground of the same box, 800334. Its record's `m_unplacedOwnerId` names an `ElementGroupType`: it's part of the definition of a group and stands nowhere. The rule of RE-21 leaves it out, since its element record names a container.

## 3. The mesh

Each surface has a saved `GPolyMesh` with a `FacetedTopology0`. Its `m_normalsFlag` is 0, and it holds one normal for each point, not for each facet: 607 for the 1,024 facets of `rac_basic`'s ground. They're for shading and lean from facet to facet. rvt-rs refused such a mesh, `unsupported normal cardinality`. No other element of any file at hand has one, and RE-629 said wrongly that they were read. They are now, where no normal points against a facet that has its point.

Without a mesh a surface is written without a body and counted (`exported.site_surfaces_without_body`), as a toposolid is (RE-524): the box of a ground would bury the building.

## 4. Held to Revit's exports

TABLE643

NAMES643

## 5. Where else it shows

- The GLB and the viewer draw the surfaces, and the viewer's tree lists them on a storey, since they are elements there. In the IFC file those of the site are not elements, so the diagnostics count them apart (`exported.site_surfaces`) and `building_elements` leaves them out.
- `rvt-ifc` says in its summary that the ground is the body of the `IfcSite`, and with how many surfaces.
- A linked file keeps an `IfcSite` of its own in one combined export (#2460), and so its own ground.

## 6. Reproduce

```bash
gh workflow run measure.yml --repo DrunkOnJava/rvt-rs --ref main -f ref=SHA643 -f base=main -f models="own-grounds-*" -f scorers=ground_vs_ifc
python3 tools/re/ground_vs_ifc.py <rvt-rs's export>.ifc <Revit's export>.ifc
```
