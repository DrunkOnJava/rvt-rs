# RE-515 — Saved meshes for framing with nested components

**2026-12-11. Status:** measured locally on the contributor's Revit 2024
structural project in [#2357](https://github.com/DrunkOnJava/rvt-rs/issues/2357).
The project and its exports are private. No Revit-authored IFC was scored for
this change.

The Saved graphics of 13 boxed framing owners reference six nested instances
each through `GComponentRef`. Their transforms are identity. The owners'
native `FamilyInstance.m_subInstTable` entries name the same 78 instances,
and each instance's `m_superInstanceId` names its owner. Two children per owner
already have a saved-mesh body in the IFC. The reader keeps those bodies on
their elements and adds the other nested surfaces to the owner's body, using
the document frame. It requires matching native and graphics references at
each level and refuses the replacement if a required surface is unavailable.

Two other failures in #2357 occur in the mesher. The planar boundary search
now tests whether a candidate edge contains the sample before scanning the
original boundary. The cylinder strip search uses a half-open interval when
a trim vertex falls exactly at the strip midpoint.

| IFC export | Boxed bodies |
| --- | ---: |
| Baseline (`13ede98b`) | 196 |
| Baseline, 4,000,000 Saved graph values | 196 |
| With the three fixes, 1,200,000 Saved graph values | 153 |

The staged comparison found 29 rectangular fallback bodies replaced by the
planar change with the raised limit, then another 13 by the nested-component
change and one by the cylinder change. One other beam's swept body acquired
a saved mesh. The IFC classes and GlobalIds match for all 15,022 exported
elements. The remaining boxes are all `IfcBuildingElementProxy`.

To read the component evidence on the original file, pass the owner ElementIds
to the probe. They are the nested-framing instances in the baseline export
whose `saved_mesh_not_used` decision is `no_saved_mesh`. In the following
commands, `$model` is the RVT path and the shell's positional arguments are
the owner ElementIds.

```sh
cargo run --profile ci -p rvt-probes --example probe_2357_framing_components \
  -- "$model" "$@"
rvt-ifc "$model" --saved-mesh-graph-values 1200000 --export-decisions \
  --diagnostics output.json -o output.ifc
```

The comparisons above use rvt-rs exports of the same local save. The
unfiltered Measure run is still required before merging.
