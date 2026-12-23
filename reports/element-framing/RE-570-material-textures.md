# RE-570: a material's appearance and its textures are in the file, by name

**Date:** 2026-12-23
**Issues:** #2469 (WallanceLee: which images a material's textures are, and how they lie on it); follows RE-547 (a material's name and colour from its own record)
**Artefacts:** 30 saves of Autodesk's sample projects, Revit 2015 to 2027 (pinned in `research/autodesk-sample-projects.tsv`), RE1 Architecture (Revit 2025, MIT), Core Interior and Einhoven (MIT), two of the BIM4LCA models (CC BY-SA 4.0) and Snowdon Towers Architectural (local only)
**Probe:** `probes/examples/probe_re570_material_textures.rs`
**Status:** Positive. Every material that names an appearance has it read whole, with its textures' image names, size, offset, turn and repeat. On the one project held to a Revit add-in's own table, 17 of 18 uses of a texture are the same. The images aren't in the file. Nothing an export writes changes.

## 1. Where the file says it

- `Material.m_appearanceAssetId` names an `AppearanceAssetElem`. Its record holds an `AppearanceAsset`: `m_Name`, which is the Material Browser's name for it, and `m_Asset`, a list of properties (`m_aAProperties`).
- **A property** is an object of a class for its kind (`APropertyString`, `APropertyDouble4`, `APropertyDistance` and others) with a name in `m_sName` and a value in `m_value`. The names are those Autodesk documents for its materials: `generic_diffuse`, `metal_finish`, `opaque_albedo`.
- **A texture** is another asset, connected to the property it drives (`m_aConnected`): a `UnifiedBitmapSchema` with its image in `unifiedbitmap_Bitmap`, or in the physically based materials (`PrismOpaqueSchema` and its kin) a `BumpMapSchema` with its image in `bumpmap_Bitmap`. No asset was found more than one below the material's own.
- **The image** is a file name or a path, or several between `|`: a path in Autodesk's material library (`1/mats/102.png`), or a file of the project's author. 773 of the 1,330 textures in the samples name more than one.
- **How it lies on the surface** is in `texture_RealWorldScaleX` and `Y`, `texture_RealWorldOffsetX` and `Y`, `texture_WAngle`, and `texture_URepeat` and `VRepeat`. In a project carried over from an old release an asset can have older names for them (`unifiedbitmap_RealWorldScaleX`), and a preset's name where others have `GenericSchema`.
- **A length has its unit:** a `ForgeTypeId` from Revit 2021 on (`autodesk.unit.unit:inches-1.0.1`) and a number before. Lengths of the same materials in saves of one project from before and after give the numbers: 1 is centimetres (10 lengths), 2 millimetres (2), 3 feet (503) and 6 inches (272).

## 2. Measured

No export of Revit's holds textures, so the files are held to each other. The samples are six projects, each saved by several releases. For every material that two saves in a row both have:

| saves | materials compared | same images on the same properties |
|---|---:|---:|
| Revit 2017 to 2027, 20 pairs of saves | 2,699 | 2,699 |
| from 2015 or 2016 to the next save, 4 pairs | 409 | 331 |

The older saves are from before Revit gave each material all the properties of its kind. There a texture that Revit fills in later isn't in the file.

On the other projects:

| | materials with an appearance | with a texture | textures |
|---|---:|---:|---:|
| RE1 Architecture | 69 of 69 | 13 | 22 |
| Core Interior | 53 of 86 | 13 | 17 |
| Einhoven | 2 of 36 | 1 | 1 |
| BIM4LCA office in concrete, as built | 651 of 814 | 253 | 404 |
| BIM4LCA housing in timber, as built | 168 of 192 | 66 | 90 |
| Snowdon Towers Architectural | 189 of 220 | 64 | 158 |

The materials without one name none: `m_appearanceAssetId` is -1 on all 33 of Core Interior's and all 163 of the office's.

**Held to an add-in.** WallanceLee's add-in reads the textures of a Revit 2019 project through Revit's API. It has 12 images that 15 materials use in 18 places, and WallanceLee compared the probe with that table ([their comment](https://github.com/DrunkOnJava/rvt-rs/issues/2469#issuecomment-7996085386)):

- 11 of the 12 images are among those the file names on the same property, and so are 17 of the 18 uses: 8 of 9 for the colour or the pattern and 9 of 9 for the relief.
- On all 17 the size is the same (the add-in keeps its reciprocal, equal to 2e-15), and so are the offset, the turn and the repeat. No texture of that project is offset or turned, so those two were only ever 0.
- For the 18th the probe gives the material the default appearance, without an image. The probe opened the file with the default limits then and didn't say whether it had read every partition. Now it reads them all or refuses.

## 3. What rvt-rs gives

`rvt::research::native_appearance_assets::material_appearances` gives each material's `Appearance`, and an error where the file has a partition past the limits it was opened with: its ElementId, its name and its `Asset`, the tree of properties as it's saved. `Asset::textures` gives the textures in it, each with its property, its images in the file's order, its size and offset in feet, its turn and whether it repeats.

It isn't in an export. Revit's own IFC export writes no textures, and the images aren't in the file.

## Reproduce

```bash
cargo run --release -p rvt-probes --example probe_re570_material_textures -- model.rvt
```
