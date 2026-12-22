# RE-524: site families and toposolids are records like any other, and Revit writes them as terrain

**Date:** 2026-12-21
**Issues:** #2401 (WallanceLee's report, which this answers); follows RE-21 (which records are placed instances), RE-37 (planting, parking and hardscape), RE-78 (bodies from saved meshes) and RE-509 (a railing without its box)
**Artefacts:** the four BIM4LCA terrain files (Revit 2024, CC BY-SA 4.0); Autodesk's `rac_basic` sample saved by Revit 2015 to 2025, and its Snowdon Towers architectural sample (Revit 2024)
**Reference exports:** BIM4LCA's published exports. For Autodesk's samples, exports kept local: Snowdon's IFC4 export, and those Autodesk's cloud Revit 2024 (24.3.60) and Revit 2026 make of `rac_basic`'s 2024 save
**Probe:** `probes/examples/probe_re524_toposolid_faces.rs` for section 5
**Status:** positive for which elements, their ids, names, types and classes; the bodies of 33 of the 82 toposolids are still missing, and rvt-rs writes none rather than a box

## 1. The report

`OST_Site` (−2001260), the category of site furniture, had no entry among the categories rvt-rs recovers, so benches, bike racks, tree grates and wind generators were left out of an export. The same held for `OST_Toposolid` (−2001079), Revit 2024's terrain.

## 2. Which records

The rule is the one every category recovered so far keeps (RE-21): a placed instance with no container. Held to Revit's own exports, by ElementId:

| file | site families in Revit's export | rvt-rs selects | toposolids in Revit's export | rvt-rs selects |
|---|---:|---:|---:|---:|
| BIM4LCA office terrain, concrete and timber (each) | 104 | the same 104 | 6 | the same 6 |
| BIM4LCA housing terrain, concrete and timber (each) | 10 | the same 10 | 35 | the same 35 |
| Snowdon Towers Architectural (local only) | 75 | the same 75 | 0 | 0 |
| `rac_basic`, 2024 save | 3 | the same 3 | 0 | 0 |
| BIM4LCA housing, its four buildings (each) | 4 | the same 4 | 0 | 0 |
| a Revit 2026 house, AA-SingleDwellingHouse (held out) | 0 | 0 | 1 | the same 1 |
| BIM Whale's `AdvancedProject`, Revit 2021 (held out, counts only) | 17 | 17 | | |

A sub-division of a toposolid is a toposolid with no type whose record names the one it divides: 3 of the office's 6 and 31 of the housing's 35.

In the terrain's category the record's class decides too. Every toposolid above is of the class `Toposolid`. The Revit 2026 house has one more record of the category, a family instance as wide as the house, which the toposolid names and which names the toposolid. Revit's export doesn't write it. So a family instance of that category is left out, and the export diagnostics count it as `element_record_family_instance_in_terrain`.

## 3. As what

- **A toposolid** is an `IfcGeographicElement` `TERRAIN`.
- **A site family with its own "Export to IFC As" value** follows it, as the families of other categories do. The BIM4LCA files' waste containers are `IfcWasteTerminal`.
- **One with no value** depends on the exporter. Revit 2024's writes an `IfcSite` for each, inside a storey: the 3 of `rac_basic`, the 75 of Snowdon and the 4 of each BIM4LCA housing building. So does Revit 2021's, with the 17 of `AdvancedProject`. IFC4 does not allow that (`IfcRelContainedInSpatialStructure` WR31: a spatial element is not contained in a storey). Autodesk's open-source exporter changed it in `IFC_v26.1.0` (`ExporterUtil.OverrideExportTypeForSites`; the five tags read from `IFC_v24.3.40` to `IFC_v25.5.20.13` don't have it), and Revit 2026's export of the same `rac_basic` file writes the three as `IfcGeographicElement`. rvt-rs writes that on every release.

A sub-division is named `Sub-Division:<ElementId>` and its `Reference` is `Sub-Division`. Its storey is not that of the toposolid it divides: it is the one its own base stands on, which gives Revit's storey for 58 of the 62 on the housing files, and gives the other 4 none.

## 4. Before and after

Measure [50960050882](https://github.com/DrunkOnJava/rvt-rs/actions/runs/50960050882), the four terrain files against Revit's exports. Where the timber file of a pair differs, its count comes second.

| | office | housing |
|---|---:|---:|
| elements added | 110 | 45 |
| with Revit's GlobalId, name, type name, class and predefined type | 110 | 45 |
| of those, on Revit's storey | 28 | 36 |
| on a storey, where Revit's export holds them in a room | 82 | 7 |
| on no storey, where Revit's are on one | 0 | 2 |
| property values equal to Revit's, before | 92 | 1,576; 1,581 |
| property values equal to Revit's, after | 211 | 1,629; 1,634 |
| property values different from Revit's, before and after | 0 | 1 |
| elements of Revit's export that rvt-rs lacks, before | 110 | 45 |
| elements of Revit's export that rvt-rs lacks, after | 0 | 0 |

**Bodies** (`bodies_by_class_vs_ifc`: `right` is a box within 0.002 ft and a volume and surface area within 0.1%). Of the 105 geographic elements with a body in the office export 17 are right, 83 are one bike rack with 0.4% less volume, one tree is drawn as its box and 4 toposolids have no body. Of the housing's 65, 27 (26 on the timber file) are right, 17 within 1%, 9 trees are drawn as their boxes and 12 (13) toposolids have no body. The trees are rendered content, which #2320 draws.

Two of the housing's waste containers are drawn as their boxes too, ten times Revit's volume.

On Snowdon the 75 have Revit's volume within 3.3% and its surface area within 1.6%: 49 sculptures are 2 to 3.3% larger and the other 26 within 0.9%. The three wind generators have the boxes of Revit 2026's, and 0.5% more volume.

## 5. What is still wrong

- **Terrain with no body:** 4 of the office's 6 toposolids and 12 of the housing's 35 (13 on the timber file), the largest of each among them. Their saved graphics don't decode whole. The box around one is no stand-in: it holds 2.6 times Revit's body of the office's largest, and up to 16,000 times that of a thin sub-division. So such a toposolid is written with no body, `BodySource` `none_toposolid_record_box_withheld`. On the two concrete files the probe finds 120 ruled faces that run to a point, 117 from a spline and 3 from an arc, most over part of their surface, where the reader takes only an arc over the whole (RE-443); edges whose two faces put a point 1e-5 to 1e-3 ft apart; and boundaries that don't close.
- **The bike racks' material** is `RAL 7024` where Revit writes `RR23 Tumma harmaa, matta, ruisku`: 83 on each office file. Where Revit takes it from wasn't looked at.
- **A sub-division's type object:** Revit writes one for each, named like the sub-division; rvt-rs writes none.
- **Terrain before Revit 2024** is a topography surface (`OST_Topography`), a record of another kind, and is not read.

## Reproduce

```bash
gh workflow run measure.yml --ref main -f ref=bf5a9992dc071fc9c7abfc2d30fde89efdaa41bb -f base=458cda090e3173c345f2758ad0e4fd56a85525dc -f nordic=true -f models="nordic-*-terrain-*"
gh workflow run measure.yml --ref main -f ref=94ce0cd5653c242af6cf91a39eb5d12342426583 -f base=none -f nordic=true -f models="nordic-*-terrain-*" \
  -f scorers=none -f probe=probe_re524_toposolid_faces
```
