# RE-557: a family instance that draws nothing isn't in Revit's export

**Date:** 2026-12-22
**Issues:** #2357, #2358 (a contributor's steel project, whose connection assemblies rvt-rs drew as boxes), #1496 (a column and a tank that Revit's export lacks); follows RE-363, which found the same for plumbing fixtures
**Artefacts:** eight files of four projects with Revit's own export of each: the contributor's extract of one roof truss (`truss-f24.rvt`, sha256 `cd739084…`, Revit 2024), Autodesk's Snowdon Towers Structural (a 2024 file, exported by Revit 2026), and BIM4LCA's housing in four versions and office in two. The first two and their exports are local only, and so are Revit's exports of Autodesk's other samples in §2
**Probe:** `probes/examples/probe_re557_instance_containers.rs`. **Scorer:** `tools/re/instance_containers_vs_ifc.py`
**Status:** Positive. Of the family instances whose saved graphics hold no surface and no rendered content, none is in Revit's export on any file measured

## 1. What draws nothing

- **A family made of others alone.** A connection node can be plates, bolts and washers, each a shared family of its own. Revit then has an element for each of these and one for the node (`FamilyInstance.m_subInstTable` names the parts, their `m_superInstanceId` names the node). The node draws nothing itself.
- **A family of void forms,** which only cuts its hosts: a wall opening, a reference column.
- **An instance whose parameters hide everything,** or one that's cut away whole.

rvt-rs wrote each of these as its record's box, though a box of a node 79 ft long says nothing about what's there, and the parts were written too.

Revit's exporter writes a family instance that is no door or window only when its body has a solid or a mesh (`FamilyInstanceExporter` in revit-ifc, CLEANROOM.md source 5). RE-363 found this on 52 models and kept the rule to plumbing fixtures: Snowdon Towers Structural has 91 generic models of this kind, and there was no Revit export of it to say whether they belong. There is one now.

## 2. Against Revit's exports

Family instances whose saved graphics decode cleanly to no surface, other than doors, windows, openings and spaces:

| file | what they are | how many | in Revit's export |
|---|---|---:|---:|
| Snowdon Towers Structural (local only) | 91 wall openings, 20 reference columns | 111 | 0 |
| `truss-f24.rvt` (local only) | connection nodes made of other families | 20 | 0 |
| BIM4LCA housing | a shower that holds one nested shower: the same 11 in each of its four versions | 11 | 0 |
| BIM4LCA office, timber, at permit | 8 curtain panels, a mullion | 9 | 0 |
| BIM4LCA office, concrete, at permit | column 1927742 | 1 | 0 |

That's 152 different elements, and none is in Revit's export.

**Rendered content is the exception.** A tree or a person from Autodesk's render library has no surface in its saved graphics either: it's a `GImposter` with an asset of type 5. Revit's exports write all 181 of these on Snowdon Towers Architectural (127), `rac_advanced` 2026 (33) and `rac_basic` 2024 (21), all three local only. It also explains the only two instances of RE-363's 31,958 that went against the rule: both are the tree 1365521, on the two terrain files of the BIM4LCA office. A light source is a `GImposter` too, of type 3, and doesn't count.

## 3. What rvt-rs does

The pass that draws an element from its saved graphics finds the ones that draw nothing (`SavedMeshReport::draw_nothing`), and the export takes them out of the model (`ifc::left_out`). A door or a window stays, and so does an opening, which is what a family that only cuts can be exported as. So does anything whose saved graphics weren't read whole.

What goes with such an element: its property sets, its ports and the openings cut in it. A room, a system, a group and a whole lose it. The parts of a node keep their own place. The diagnostics count what's left out as `element_draws_nothing`.

It needs the saved graphics, which rvt-rs reads by default from Revit 2023 on. On an older file it takes `--saved-meshes`.

**Whole files.** Element for element, by ElementId, on twenty files with Revit's own export at hand (BIM4LCA's eight, RE1's architecture and eleven that are local only): no element of Revit's export is lost, and the 152 are gone. BIM4LCA's office now has exactly Revit's elements in all four of its files: 12,666 and 12,711 in concrete, 10,560 and 10,511 in timber. Every opening is still there, with its GlobalId.

## 4. What is left

- **The parts of the contributor's nodes.** Their 5,512 bolts and washers are of a category rvt-rs doesn't export yet (RE-560).
- **What holds what.** Revit's export doesn't say which parts belong to one node. A setting for it is asked for in #2368.

## Reproduce

```bash
cargo run --profile ci -p rvt-probes --example probe_re557_instance_containers -- MODEL.rvt > containers.jsonl
python3 tools/re/instance_containers_vs_ifc.py containers.jsonl revit.ifc --list
```
