"""#2112: does an rvt-gltf GLB draw a door's, window's or lamp's glass see-through where
Revit's own export does, and nothing else?

Usage: glb_see_through_vs_ifc.py <model.glb> <revit-export.ifc>

A GLB node's name ends in the element's ElementId, which is the IFC `Tag`. A primitive is
see-through where its material's `alphaMode` is `BLEND`. Per element Revit's export draws with
both a see-through and an opaque surface style (a shading `Transparency` above 0, mapped items
followed), row 1 asks whether the GLB's see-through area (the summed area of its see-through
primitives' triangles, square feet: element nodes are in feet) is within 10 per cent of the area
of Revit's see-through styled faces (IfcOpenShell's triangles per style), and row 2, per element
Revit draws opaque only, whether the GLB draws none of it see-through. The bar, set before the
writer's first run: row 1 on at least 90 per cent of each category's elements, row 2 on all.
"""

import collections
import json
import re
import struct
import sys

import ifcopenshell
import ifcopenshell.geom

SQUARE_FEET_PER_SQUARE_METRE = 10.763910416709722
CATEGORIES = {"IfcDoor": "door", "IfcWindow": "window", "IfcLightFixture": "light"}


def glb_parts(path):
    data = open(path, "rb").read()
    length = struct.unpack("<I", data[12:16])[0]
    doc = json.loads(data[20:20 + length])
    rest = 20 + length
    bin_length = struct.unpack("<I", data[rest:rest + 4])[0]
    binary = data[rest + 8:rest + 8 + bin_length]
    views, accessors = doc.get("bufferViews", []), doc.get("accessors", [])

    # The shared unit cube's indices are u16 and every body's u32.
    formats = {5121: "B", 5123: "H", 5125: "I", 5126: "f"}

    def read(index, width):
        accessor = accessors[index]
        view = views[accessor["bufferView"]]
        start = view.get("byteOffset", 0) + accessor.get("byteOffset", 0)
        fmt = formats[accessor["componentType"]]
        return struct.unpack_from("<" + fmt * (accessor["count"] * width), binary, start)

    clear = [m.get("alphaMode") == "BLEND" for m in doc.get("materials", [])]
    names = [m.get("name", "?") for m in doc.get("materials", [])]
    out = {}
    # Per Tag, the names of the materials its nodes draw in (#2112, row 6).
    node_materials = collections.defaultdict(set)
    # Per Tag, the identity each of its mesh nodes carries, which the viewer picks by
    # (userData.entityIndex, userData.ifcType from a node's extras; row 7).
    node_identity = collections.defaultdict(set)
    # Per Tag, the names of the opaque materials its nodes draw in: rvt-rs's own
    # category colour ("Category ...") where the element's material is see-through.
    opaque_materials = collections.defaultdict(set)
    # Per IFC class: nodes, primitives, and how many use each material, for every
    # class but the three scored, so that two runs' GLBs can be set side by side.
    by_class = collections.defaultdict(lambda: [0, 0, collections.Counter()])
    for node in doc.get("nodes", []):
        ifc_type = ((node.get("extras") or {}).get("ifcType") or "").upper()
        if node.get("mesh") is not None and ifc_type and ifc_type not in ("IFCDOOR", "IFCWINDOW", "IFCLIGHTFIXTURE"):
            entry = by_class[ifc_type]
            entry[0] += 1
            for primitive in doc["meshes"][node["mesh"]]["primitives"]:
                entry[1] += 1
                m = primitive.get("material")
                entry[2][names[m] if m is not None and m < len(names) else "none"] += 1
    for node in doc.get("nodes", []):
        match = re.search(r"(\d+)$", node.get("name") or "")
        if node.get("mesh") is None or not match:
            continue
        areas = out.setdefault(match.group(1), [0.0, 0.0])
        extras = node.get("extras") or {}
        node_identity[match.group(1)].add((extras.get("entityIndex"), extras.get("ifcType")))
        for primitive in doc["meshes"][node["mesh"]]["primitives"]:
            p = read(primitive["attributes"]["POSITION"], 3)
            idx = read(primitive["indices"], 1)
            area = 0.0
            # rvt-gltf draws a face set two-sided, each triangle again wound the other
            # way: count each once, as Revit's faces are.
            seen = set()
            for k in range(0, len(idx), 3):
                key = frozenset(idx[k:k + 3])
                if key in seen:
                    continue
                seen.add(key)
                a, b, c = (p[3 * idx[k + j]:3 * idx[k + j] + 3] for j in range(3))
                u = [b[i] - a[i] for i in range(3)]
                v = [c[i] - a[i] for i in range(3)]
                n = (u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0])
                area += (n[0] ** 2 + n[1] ** 2 + n[2] ** 2) ** 0.5 / 2.0
            material = primitive.get("material")
            if material is not None and material < len(names) and material < len(clear) and clear[material]:
                node_materials[match.group(1)].add(names[material])
            elif material is not None and material < len(names):
                opaque_materials[match.group(1)].add(names[material])
            areas[1 if material is not None and material < len(clear) and clear[material] else 0] += area
    return out, by_class, node_materials, node_identity, opaque_materials


def transparency(style):
    out = 0.0
    for part in style.Styles or []:
        if part.is_a("IfcSurfaceStyleShading"):
            out = max(out, float(getattr(part, "Transparency", None) or 0.0))
    return out


def surface_styles(styled):
    for style in styled.Styles or []:
        if style.is_a("IfcSurfaceStyle"):
            yield style
        elif style.is_a("IfcPresentationStyleAssignment"):
            for inner in style.Styles or []:
                if inner.is_a("IfcSurfaceStyle"):
                    yield inner


def items_of(representation, seen):
    for item in representation.Items or []:
        if item.id() in seen:
            continue
        seen.add(item.id())
        yield item
        if item.is_a("IfcMappedItem"):
            yield from items_of(item.MappingSource.MappedRepresentation, seen)
        if item.is_a("IfcBooleanResult"):
            for operand in (item.FirstOperand, item.SecondOperand):
                if operand is not None and operand.id() not in seen:
                    seen.add(operand.id())
                    yield operand


def main():
    args = [a for a in sys.argv[1:] if a != "--list"]
    if len(args) != 2:
        print(__doc__)
        return 2
    glb, by_class, node_materials, node_identity, opaque_materials = glb_parts(args[0])
    # Row 6: on a split element, each see-through part's material name beside the style names Revit's export gives that element.
    part_names = collections.Counter()
    absent = collections.Counter()
    # Row 7: a split element's nodes all carry one identity, the element's, so the
    # viewer picks and tints it whole.
    split = collections.Counter()
    category_colour = collections.Counter()
    category_opaque = collections.Counter()
    one_identity = collections.Counter()
    both = sum(1 for opaque, see_through in glb.values() if opaque > 0 and see_through > 0)
    print(f"glb see-through: {both} elements drawn with both an opaque and a see-through part")
    for ifc_type, (nodes, primitives, materials) in sorted(by_class.items()):
        listed = ", ".join(f"{name} {n}" for name, n in sorted(materials.items()))
        print(f"glb see-through: other {ifc_type}: {nodes} nodes, {primitives} primitives; {listed}")
    model = ifcopenshell.open(args[1])
    styles_of = collections.defaultdict(list)
    for styled in model.by_type("IfcStyledItem"):
        if styled.Item is not None:
            styles_of[styled.Item.id()].extend(surface_styles(styled))
    settings = ifcopenshell.geom.settings()
    rows = collections.Counter()
    close = collections.Counter()
    worst = collections.defaultdict(list)
    for product in model.by_type("IfcProduct"):
        category = next((c for t, c in CATEGORIES.items() if product.is_a(t)), None)
        if category is None or product.is_a("IfcFeatureElementSubtraction") or product.Representation is None:
            continue
        tag = getattr(product, "Tag", None)
        if tag not in glb:
            continue
        kinds = set()
        style_names = set()
        seen = set()
        for representation in product.Representation.Representations or []:
            for item in items_of(representation, seen):
                kinds.update(transparency(style) > 0 for style in styles_of.get(item.id(), []))
                style_names.update(style.Name for style in styles_of.get(item.id(), []) if style.Name)
        drawn = {n for n in node_materials.get(tag, ()) if not n.startswith(("Category ", "Layer "))}
        if glb[tag][0] > 0 and glb[tag][1] > 0:
            split[category] += 1
            opaque_names = opaque_materials.get(tag, ())
            # "Category X opaque" is the fallback for a category drawn translucent (a
            # window's); plain "Category X" is the colour main draws the element in.
            if any(n.startswith("Category ") and n.endswith(" opaque") for n in opaque_names):
                category_opaque[category] += 1
            elif any(n.startswith("Category ") for n in opaque_names):
                category_colour[category] += 1
            identity = node_identity.get(tag, set())
            if len(identity) == 1:
                index, ifc_type = next(iter(identity))
                if isinstance(index, int) and (ifc_type or "").upper() == product.is_a().upper():
                    one_identity[category] += 1
            for name in drawn:
                part_names[category] += 1
                if name not in style_names:
                    absent[(category, name)] += 1
        ours = glb[tag][1]
        if kinds == {False}:
            rows[(category, "opaque")] += 1
            close[(category, "opaque")] += ours == 0.0
            if ours > 0.0:
                worst[(category, "opaque")].append((tag, ours, 0.0))
            continue
        if kinds != {True, False}:
            continue
        try:
            shape = ifcopenshell.geom.create_shape(settings, product)
        except Exception:
            rows[(category, "both, not meshed by IfcOpenShell")] += 1
            continue
        materials = shape.geometry.materials
        verts, faces, ids = shape.geometry.verts, shape.geometry.faces, shape.geometry.material_ids
        theirs = 0.0
        for k in range(0, len(faces), 3):
            style = ids[k // 3] if k // 3 < len(ids) else -1
            if not (0 <= style < len(materials) and float(getattr(materials[style], "transparency", 0) or 0) > 0):
                continue
            a, b, c = (verts[3 * faces[k + j]:3 * faces[k + j] + 3] for j in range(3))
            u = [b[i] - a[i] for i in range(3)]
            v = [c[i] - a[i] for i in range(3)]
            n = (u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0])
            theirs += (n[0] ** 2 + n[1] ** 2 + n[2] ** 2) ** 0.5 / 2.0
        theirs *= SQUARE_FEET_PER_SQUARE_METRE
        rows[(category, "both")] += 1
        ok = theirs > 0 and abs(ours - theirs) <= 0.10 * theirs
        close[(category, "both")] += ok
        if not ok:
            worst[(category, "both")].append((tag, ours, theirs))
    for (category, kind), n in sorted(rows.items()):
        if kind == "both":
            print(f"glb see-through: {category} row 1: {close[(category, kind)]} of {n} within 10 per cent of Revit's see-through area")
        elif kind == "opaque":
            print(f"glb see-through: {category} row 2: {close[(category, kind)]} of {n} drawn with nothing see-through, as Revit does")
        else:
            print(f"glb see-through: {category} {kind}: {n}")
        for tag, ours, theirs in worst[(category, kind)][:8]:
            print(f"glb see-through:   miss {category} tag={tag} GLB {ours:.3f} ft2 Revit {theirs:.3f} ft2")
    for category in sorted(split):
        print(f"glb see-through: {category}: of {split[category]} split elements, {category_colour[category]} draw their opaque parts in rvt-rs's category colour as main draws the element, {category_opaque[category]} in that colour at full alpha as the category draws translucent")
        print(f"glb see-through: {category} row 7: {one_identity[category]} of {split[category]} split elements carry one identity, the element's, on every node")
    for category in sorted(part_names):
        missing = sum(n for (c, _), n in absent.items() if c == category)
        print(f"glb see-through: {category} row 6: {part_names[category] - missing} of {part_names[category]} see-through part materials of split elements are style names Revit's export gives the element")
    for (category, name), n in sorted(absent.items(), key=lambda kv: -kv[1])[:12]:
        print(f"glb see-through:   {category} part material {name!r} is no style of the element in Revit's export, on {n} elements")
    return 0


if __name__ == "__main__":
    sys.exit(main())
