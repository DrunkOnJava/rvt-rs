#!/usr/bin/env python3
"""Compare each element's materials in an rvt-rs IFC with Revit's own IFC (RE-82).

Research tool for `reports/element-framing/RE-82-type-material-maps.md`.
For every element with a `Tag` in both files (openings excluded), reads the
material names IfcOpenShell resolves for it (`IfcMaterial`, or the
materials of an `IfcMaterialLayerSet(Usage)`, `IfcMaterialConstituentSet`,
`IfcMaterialProfileSet` or `IfcMaterialList`) and counts the elements
Revit gives materials, those rvt-rs gives materials, and how many of those
are the same set.

Needs IfcOpenShell (the version tools/ci/requirements-ifc.txt pins).

Usage:

    python3 tools/re/element_materials_vs_ifc.py <rvt-rs.ifc> <revit.ifc>

Elements that share a Tag with an element of another entity (a ramp's flight
shares its ramp's, #2186) are paired by Tag and entity on a line of their own,
and each such pair is listed with its material names on both sides.
"""

import collections
import sys

import ifcopenshell
import ifcopenshell.util.element as element_util


def material_names(material):
    """The names of an element's material or material set, the white space around each
    dropped: Revit 2018's exports write " <Unnamed>", later ones "<Unnamed>"."""
    if material is None:
        return set()
    if material.is_a("IfcMaterial"):
        materials = [material]
    elif material.is_a("IfcMaterialLayerSet"):
        materials = [layer.Material for layer in material.MaterialLayers]
    elif material.is_a("IfcMaterialConstituentSet"):
        materials = [c.Material for c in material.MaterialConstituents or []]
    elif material.is_a("IfcMaterialProfileSet"):
        materials = [p.Material for p in material.MaterialProfiles]
    elif material.is_a("IfcMaterialList"):
        materials = material.Materials
    else:
        materials = []
    return {m.Name.strip() for m in materials if m}


def by_tag(path, shared=None, repeated=None):
    """Tag -> (entity, material names) of the first element with that Tag; `shared`
    counts, by entity, the elements whose Tag an earlier element already holds, and
    `repeated` maps (Tag, entity) to the material names of the first such element
    of each entity (a ramp's flight shares its ramp's Tag, #2186)."""
    model = ifcopenshell.open(path)
    out = {}
    for element in model.by_type("IfcElement"):
        if element.is_a("IfcOpeningElement") or not element.Tag:
            continue
        if element.Tag in out:
            if shared is not None:
                shared[element.is_a()] += 1
            if repeated is not None:
                key = (element.Tag, element.is_a())
                if key not in repeated and key[1] != out[element.Tag][0]:
                    material = element_util.get_material(element, should_skip_usage=True)
                    repeated[key] = material_names(material)
            continue
        material = element_util.get_material(element, should_skip_usage=True)
        out[element.Tag] = (element.is_a(), material_names(material))
    return out


def main():
    ours_shared, revit_shared = collections.Counter(), collections.Counter()
    ours_repeated, revit_repeated = {}, {}
    ours = by_tag(sys.argv[1], ours_shared, ours_repeated)
    revit = by_tag(sys.argv[2], revit_shared, revit_repeated)
    with_revit = with_ours = same = 0
    differ = collections.Counter()
    missing = collections.Counter()
    # How a set differs, counts only (#1805): rvt-rs's set inside Revit's, around
    # it, overlapping it or apart from it, and whose element is another entity.
    shapes = collections.Counter()
    for tag, (entity, theirs) in revit.items():
        if not theirs or tag not in ours:
            continue
        with_revit += 1
        mine = ours[tag][1]
        if not mine:
            missing[entity] += 1
            continue
        with_ours += 1
        if mine == theirs:
            same += 1
        else:
            differ[entity] += 1
            if mine < theirs:
                shapes["inside Revit's"] += 1
            elif mine > theirs:
                shapes["around Revit's"] += 1
            elif mine & theirs:
                shapes["overlapping"] += 1
            else:
                shapes["apart"] += 1
            if ours[tag][0] != entity:
                shapes["another entity in rvt-rs"] += 1
    print(f"elements Revit gives materials: {with_revit}")
    print(f"of those, rvt-rs gives materials: {with_ours}, the same set: {same}")
    print(f"different sets by Revit entity: {dict(differ.most_common())}")
    print(f"no materials from rvt-rs, by Revit entity: {dict(missing.most_common())}")
    print("different sets, how: " + (", ".join(f"{k} {v}" for k, v in sorted(shapes.items())) or "none"))
    print(f"elements sharing an earlier element's Tag, not compared, rvt-rs by entity: {dict(ours_shared.most_common())}")
    print(f"elements sharing an earlier element's Tag, not compared, Revit by entity: {dict(revit_shared.most_common())}")
    # Of those, an element of another entity than its Tag's first element is paired
    # by Tag and entity instead (a ramp's flight, #2186).
    paired = collections.Counter()
    listed = []
    for key, theirs in sorted(revit_repeated.items()):
        if not theirs or key not in ours_repeated:
            continue
        mine = ours_repeated[key]
        paired[(key[1], "same" if mine == theirs else ("none from rvt-rs" if not mine else "different"))] += 1
        listed.append(f"  {key[1]} {key[0]}: Revit {sorted(theirs)}, rvt-rs {sorted(mine)}")
    print("sharing a Tag, paired by Tag and entity, where Revit gives materials: "
          + (", ".join(f"{entity} {how} {n}" for (entity, how), n in sorted(paired.items())) or "none"))
    for line in listed:
        print(line)


if __name__ == "__main__":
    main()
