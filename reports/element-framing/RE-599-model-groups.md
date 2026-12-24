# RE-599: model groups

**Date:** 2026-12-24
**Issue:** #2495; follows RE-31 (which elements are in a group) and RE-543 (the first `IfcGroup`s that rvt-rs wrote)
**Files:** the BIM4LCA office and housing, as built (CC BY-SA 4.0); BIM-Speed's Vitoria `ALD26 Before` (CC BY 4.0), with an export by Revit 2024 made in Autodesk's cloud (local only); and, local only, Snowdon Towers, `rac_basic` and `rac_advanced`. Each with Revit's own IFC4 export
**Reader:** `src/research/native_model_groups.rs`; `src/ifc/model_groups.rs` writes them
**Status:** exported by default. `tests/model_groups.rs` holds two of the projects to Revit's groups

## 1. What the file stores

A group is an `ElementGroup` record:

- `ElementIdIndexPairSet.m_data` lists what it holds, each with its place in the group. That's elements of every kind, sketches, lines and dimensions among them, and other groups.
- `GroupAssocMembership.m_groupId` names its type, an `ElementGroupType`, whose name is in `SymbolInfo.m_name`.
- `m_excludedIndices` says which members of the type were taken out of this group.

The type says what kind of group it is. A model group's has a `ModelGroupPlacementHelper`. That of a detail group, which belongs to one view, has a `ViewSpecificGroupPlacementHelper`.

## 2. Which groups Revit writes

| project | groups in the file | detail groups | model groups | of these in Revit's export |
|---|---:|---:|---:|---:|
| BIM4LCA office | 1,566 | 1,547 | 19 | 10 |
| BIM4LCA housing | 21 | 15 | 6 | 3 |
| Vitoria | 23 | 0 | 23 | 19 |
| Snowdon Towers | 121 | 62 | 59 | 41 |
| `rac_basic` 2024 | 22 | 0 | 22 | 21 |
| `rac_advanced` 2026 | 88 | 6 | 82 | 82 |

The 35 model groups that Revit leaves out are the ones with no member in the export. All 176 others hold at least one, or another group that does.

Such a group is an `IfcGroup` with one `IfcRelAssignsToGroup`. It's named `Model Group:<type>:<ElementId>`, and its `ObjectType` is the same without the id. A group with members taken out has ` (members excluded)` after its type in the name alone (three groups).

## 3. What a group holds

**Elements.** In all 176 groups they're the members the file lists, those that are in the export.

**Openings.** An opening that a door or window fills is in no group. One that nothing fills is in the group of the element it's cut in, whatever cuts it: 128 of 128 on the office and Snowdon Towers. Eight others there are in none, though the group lists the family instance that cuts each and holds the wall it's in. Their types draw nothing, so in the export such an instance is only the opening (RE-84).

**Groups.** Twelve groups of `rac_basic` are in three others, an array of arrays.

## 4. Measured

On the six projects, against Revit's exports:

| | Revit | rvt-rs |
|---|---:|---:|
| model groups with Revit's GlobalId, name and type | 176 | 176 |
| elements in them | 4,155 | the same, and one more |
| openings in them | 128 | 98 |

The one more is an element of Snowdon Towers that Revit's export doesn't have. The 32 openings that are missing are the holes for sinks in Snowdon's counter tops, which rvt-rs doesn't write yet. Two others, on the office, are in walls where Revit's export has none.

One project wasn't used for the rules. BIM Whale's `AdvancedProject` was exported by Revit 2021 and is held out, so only counts were read. All 153 of its groups are here with the same name, type, elements and groups. 152 have the same openings, and one lacks 7.

Two of the six projects have an older export as well, both in Spanish, so a group's name begins with `Grupo de modelo` there:

- **`rac_advanced` by Revit 2021,** the IFC2X3 export in the three.js repository, has the 82 groups that rvt-rs reads from Autodesk's saves of 2019, 2023 and 2027: the same GlobalId, type and groups, and all 100 elements. The rest of the name is the same, too. 38 of the groups have one more element here, which that export doesn't have at all.
- **Vitoria by Revit 2018** has the same 19 groups as Revit 2024's, with the same elements. After `Grupo de modelo`, 18 of the names are the same. The other's group has members taken out, which that export says in Spanish.

In the full Measure (run [51540740234](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51540740234)) ten of the BIM4LCA models have groups. All 53 are Revit's, with the same name, type and elements. On each of the two timber offices, two groups hold one opening fewer here (86 against 88).

RE-553 said that 21 columns and pipes of Vitoria are on another storey in Revit's export because they're in model groups. None of them is in one. They're the 21 parts of three assemblies, which Revit writes as `IfcElementAssembly` (#1444), and 19 of them are on another storey: 12 of 14 columns, and 7 pipes and fittings.

## 5. What stays open

- Those holes in counter tops. Assemblies are RE-600's.
- An area scheme. Revit's export of `rac_advanced` has one more `IfcGroup`, `Gross Building`, which holds its 25 Areas. rvt-rs doesn't write it.
- `IfcGroup`s for detail groups: Revit writes none.

## Reproduce

```bash
cargo test --profile ci --test integration model_groups
python3 tools/re/groups_vs_ifc.py rvt-rs.ifc revit.ifc
```
