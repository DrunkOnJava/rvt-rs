# RE-525: a family type's materials are what its own record says, not any number that is a material's id

**Date:** 2026-12-21
**Issues:** found while measuring #2400; corrects RE-82 and RE-113 (the byte scan of a type's materials); follows RE-149 (geometry with no material), RE-203 (the type's own map) and RE-473 (the same map before Revit 2024)
**Artefacts:** Autodesk's `rme_advanced`, `rme_basic`, `rac_advanced` and `rst_basic` samples saved by Revit 2015 to 2024, the BIM4LCA timber office at permit (Revit 2024, CC BY-SA 4.0), and one spent and one held-out Revit 2018 project
**Reference exports:** BIM4LCA's published export and the two projects' own. For Autodesk's samples, exports kept local that its cloud Revit makes: of `rme_advanced`'s 2024 save by Revit 2026, of `rme_basic`'s and `rst_basic`'s by Revit 2024, and of `rac_advanced`'s 2026 save by Revit 2026
**Probe:** `probes/examples/probe_re525_scanned_type_materials.rs`
**Status:** positive. 5,284 elements of three samples and 43 of a BIM4LCA office go from a wrong material to exactly Revit's, 9,617 elements of older saves lose a wrong one, and no element loses a right one

## 1. What was wrong

On `rme_advanced`'s 2024 save every duct fitting (936), pipe fitting (489) and air terminal (309) was made of "Wood - Laminated". Revit's own export gives each `<Unnamed>`, its name for no material. Older saves of the project were no better: "Vapour / Moisture Barriers - Damp-proofing" in 2015, "Phase - Demo", "Default" and "Glass" in 2019, "Site - Tarmacadam" in 2023.

## 2. Why

rvt-rs looked for a type's materials in the bytes of its data: a count of 1 to 64 and as many pairs of a tag and a number, each number the ElementId of a material of the file (RE-82, RE-113). One pair is enough, so a 1 followed anywhere by a material's id is a map. A project made from Autodesk's templates has materials with very small ids. "Wood - Laminated" is 540 there, "Site - Tarmacadam" 521 and "Default" 23, numbers that other parts of a type's data hold.

The type's own record has the map by name, `FamilySymbol.m_geomTag2MaterialId` (RE-203), on every release from 2015 (RE-473). For these types it says −1, no material, for every piece of geometry. rvt-rs read it, from Revit 2024 on, but listened to it only where it named a material.

## 3. The rule now

What the scan read of a type is held to the map in the type's own record, on Revit 2015 to 2027.

- **The map names materials, not the scanned ones:** the type takes the map's.
- **The map gives no geometry a material:** the type has none. From Revit 2024 its instances then take what their own parameters name (RE-200), or `<Unnamed>` (RE-149), as the types already known to have no material do. Before 2024 they take no material, as before for such types.
- **The record isn't read, or its map is empty:** the type keeps what the scan gave it.

## 4. Before and after

Every element whose material changes, held to the same element in Revit's export (Measure [50964841562](https://github.com/DrunkOnJava/rvt-rs/actions/runs/50964841562); 98 of 120 exports are byte for byte as before):

| model | elements that change | wrong before | exactly Revit's after |
|---|---:|---:|---:|
| `rme_advanced`, 2024 save | 2,608 | 2,608 | 2,608 |
| `rme_basic`, 2024 save | 2,653 | 2,653 | 2,653 |
| `rac_advanced`, 2024 save | 25 | 25 | 23 |
| BIM4LCA timber office, at permit | 43 | 43 | 43 |

Two elements of `rac_advanced` now have one of Revit's two materials, "Ceramic - Tan", and lack `<Unnamed>`.

On 16 saves of 2015 to 2023 of the four samples 9,617 elements lose a material. 9,601 of them are in the export of the project's later save, and every one has another material there. On the spent Revit 2018 project 72 elements lose one, 64 doors and 8 proxies, that Revit's own export doesn't give them. The held-out project changes too, and the sets that were Revit's on both still are (450 and 564).

The probe says how common this was. Of the 1,820 family types the scan gave a material on the 101 models of Measure, 1,268 agree with their own record, 339 have no material by it, on 15,231 elements, 61 have other materials, 72 have an empty map and 80 weren't read. `tests/type_materials_from_records.rs` holds 65 beams of `rst_basic` 2023 to it.

## 5. What is still open

- **Before Revit 2024 an element whose type has no material gets none,** where Revit's export would write the material of the element's own parameter, or `<Unnamed>`. The 65 beams are "Softwood, Lumber" in Revit's export, from a parameter of each beam. That needs its own check on held-out projects.
- **An empty map** beside a scanned material is left as it was. Nearly all are curtain wall parts by their numbers (on `rme_advanced` 2,079 elements have such a type, as many as it has mullions and panels), whose material is read another way (RE-166).

## Reproduce

```bash
gh workflow run measure.yml --ref main -f ref=27f9a662f6a0b4baf6e2cfb9225ad937d137ba61 -f base=458cda090e3173c345f2758ad0e4fd56a85525dc -f nordic=true -f r2025=true -f samples=true -f holdout=true \
  -f scorers="element_materials_vs_ifc type_objects_vs_ifc"
gh workflow run measure.yml --ref main -f ref=27f9a662f6a0b4baf6e2cfb9225ad937d137ba61 -f base=none -f nordic=true -f r2025=true -f samples=true -f scorers=none \
  -f probe=probe_re525_scanned_type_materials
```
