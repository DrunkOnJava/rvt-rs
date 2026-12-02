#!/usr/bin/env python3
"""How long Revit's beam is beside the record box and the column-cut bounds (#1839, RE-122).

Reads `probes/examples/probe_1839_beam_column_ends.rs`'s output and Revit's IFC export. Each
beam of the probe is paired by `Tag` with Revit's element, which is meshed in its own placement's
frame (as `box_bodies_vs_ifc.py` does); its length is the longest side of that mesh's box. It is
set beside

    record   the record box's length along its longer plan axis (the line's ends),
    trimmed  the bounds RE-122's rule gives when each end that exactly one named column holds is
             cut back to the column's near face (`beam_column_trims`), where it gives any.

and the beams are counted by how Revit's length stands to the record's (the same within 1 mm,
shorter, longer), by whether the rule gives bounds, and by how many named columns hold each end.
For a beam Revit makes shorter than its record box and that the rule cuts: exact (the trimmed
length is Revit's within 1 mm), cut too far, or cut too little. For a beam the rule cuts and that
Revit leaves at the record: cut where Revit does not. The beams Revit shortens that the rule gives
no bounds are listed by what they name. Beams whose box is square in plan (no longer axis) are
counted apart.

The same is asked of each kind of element a beam's list can name (`column`, `wall`, `beam`), whose
bounds the probe prints as `<kind>_low` and `<kind>_high`: the near face of the one element of that
kind that holds the end, where it lies more than 1 mm inside the box. `section` is the columns again,
held and cut not by their record box but by the section the export draws for them, along the
beam's centre line (the probe's `section_*`). The beams Revit makes shorter
are counted by whether they name an element of the kind, whether one holds an end, whether the
kind gives them bounds and, where it does, whether the cut length is Revit's within 1 mm. The beams
Revit leaves at the record or makes longer are counted by whether the kind cuts them, which it must
not.

What stops the beams Revit shortens is asked of Revit's own export as well: each beam's mesh is
taken in the world frame, its two end caps are found as the ends of its principal axis, and the
centre of each cap is looked up among the faces of Revit's columns, beams and members, walls and
slabs. An end lies on an element where it is within 1 mm of the plane of one of its triangles and
inside that triangle (the element's true surface, not its record box). "Inside" has a slack of a
thousandth of the triangle's height past any edge, which is 1 cm on a triangle 10 m high, so a
large wall or slab can count an end that is a little past its edge: the count says where an end is
near a face, not that the two touch. The ends of the beams Revit makes shorter, of those it leaves
at the record length and of those it makes longer are counted by the kind of element they lie on
(column first, then beam, wall, slab), or on nothing.

Where Revit's end lies against the column the beam frames into is asked the same way, from Revit's
export alone and in its own frame (#1839, S5). For each beam end the probe names the column its list
names that lies nearest that end (`endcol_low`, `endcol_high`) and says where the record box ends in
it, as a fraction `t` of the column's extent along the beam: 0 at the face toward the beam's middle
(`near`), 1 at the face away from it (`far`), below 0 short of the column and above 1 past it. The
scorer finds that column in Revit's export by `Tag`, takes the extent of its mesh along the beam's axis,
and puts the cap of Revit's beam that is nearest it at the same fraction: `short` below -0.02, `near`
within 0.02 of 0, `0-.5`, `centre` within 0.02 of 0.5, `.5-1`, `far` within 0.02 of 1 and `beyond`. The
ends are counted by where the record box ends and where Revit's beam ends in the same column, by whether
Revit makes the beam shorter than the record box, leaves it or makes it longer, and by whether the beam
is narrower than, about as wide as (within 10%) or wider than the column across the beam, which is what
decides, where a column cuts a beam, how much of the beam's end it cuts.

Every summary line starts `beam ends:` and holds counts beside fixed words; `--list` adds one line
per beam, which names an ElementId.

Usage:

    python3 tools/re/beam_ends_vs_ifc.py <probe output> <revit-export.ifc> [--list]

Needs IfcOpenShell.

S5.1 sets the column's extent the probe reads beside two of Revit's: the span of the whole column along
the beam's axis (the projection of every point of the mesh) and the chord the beam's centre line cuts
through the column (#1839). The two differ for a column turned against the beam. The probe's `angle`
splits the chord count into beams in line with a plan axis (within half a degree), oblique to them, and
of unknown direction.

For the same ends the scorer also says why the probe's extent and the chord differ, in counts: the probe's
extent over the chord in bins; whether the probe's extent is the extent of Revit's column along a plan
axis (the record box's extent, when the column is turned, is longer than the column across the beam);
whether Revit's column has a rectangular plan outline (the convex hull fills 98 per cent or more of its
smallest rectangle) and, of those, how far the rectangle is turned from the plan axes and from the beam.
The plan axes there are rvt-rs's own, the probe's and the record boxes': Revit's export is turned from them
by the turn of its IfcSite's placement, which is taken out before a column's extent along a plan axis and its
turn from the plan axes are read.

S6 (#1839) reads the probe's `line_low` and `line_high`, the same question asked along the beam's own line by
the column's own outline (its saved mesh's plan hull, else the section the export draws where that is not its
record box, else the record box), since S5 on a structure turned about 4 degrees found every `endcol_*`
extent longer than the chord: the export draws a column as its record box, and the box of a turned column is
the axis-aligned box around it. For each end it sets the line's extent over the chord of Revit's beam line
through Revit's column, by where the outline is from, and where the line and Revit's beam end in that chord.
It also repeats the probe's `outlines` and `turncheck` lines: the probe turns the model by 4 degrees itself
and says on how many ends the line fields come out the same. A probe output without the fields prints none
of this, and every other line is as before.

S6 middle line sets the same extents over the chord of Revit's column along the beam's middle line: its
longest direction, through the middle of its extent across in plan and up. The line through the end caps'
centres leaves the middle where an end is cut obliquely, as Revit cuts a beam back to the face of a column
turned against it: the vertices at the end of the axis are then on one side of the beam. For each end read
from a column's saved mesh and off the caps' chord by more than 1 per cent, S6 offsets says how far the caps'
line is from the middle line at that end, and whether the extent is longer than the longest chord of the
column along any line parallel to the middle line (101 lines across the column's plan diagonal): where it is,
the outline itself differs from Revit's column; where it is not, the extent is consistent with a line that
crosses the column elsewhere, which does not show that the outline is right.

S6 middle line ends asks where Revit stops the beam on the same middle line. Revit's end is where the middle
line leaves the beam's own mesh, at the end nearer the column, and it is set as a fraction of the chord of
Revit's column along that line, as `line_*`'s `t` is of rvt-rs's line through the column's own outline. The
ends are counted by where the line ends and where Revit's beam ends, by Revit's length against the record box's
and by where the outline is from; for the outlines from a column's saved mesh, also by whether the beam is
narrower than, about as wide as or wider than the column across the line and by how far the column's plan
rectangle is turned from the beam, with how many of Revit's ends are at the column's near face. The caps' line
of the S6 table above puts an obliquely cut end off the beam's middle; this one does not. Where the middle line
crosses no face of Revit's beam (a hollow or channel section), Revit's end is read where the beam's mesh crosses the
middle line's vertical plane instead, and counted. The row (S6 middle line row) counts the ends by where rvt-rs's line
ends (inside the column, already at its near face, short of it, past it), since a beam Revit shortens also has the
end it does not cut, and says how many of Revit's ends lie at the column's near face within 2 per cent of the chord
and within 1 mm, and how far from it in millimetres, short of the face and inside the column apart (a fixed setback
would gather in one bin); for the outlines from a column's saved mesh it splits them by how many of the beam's named columns
hold the end (the probe's `held_*`, from their record boxes), which is what an exporter can test from the file.

S7 (#1839) reads the probe's `mesh_low` and `mesh_high`, where the beam's own saved mesh ends in the same chord as
`line_*`. For each end it places, it gives in millimetres Revit's end from rvt-rs's line end (within 1 mm, the end
Revit leaves uncut), Revit's end from the saved mesh's end (within 1 mm on every end, the saved mesh says where Revit
cuts, with no export to read) and the mesh's end from the line's end, each nearer the beam's middle or farther from
it, by where the outline is from and where the line ends. Each is measured from the column's near face, the probe's
on its chord and Revit's on the middle line, so only the ends whose two chords agree within 1 per cent are measured,
and the others are counted.
"""

import collections
import math
import multiprocessing
import statistics
import sys

import ifcopenshell
import ifcopenshell.geom
import ifcopenshell.util.placement
import numpy

TOLERANCE_FEET = 0.0033  # 1 mm
ALIGNED_DEGREES = 0.5  # a beam within this of a plan axis is counted as in line with it (#1839, S5)
METRES_FEET = 1 / 0.3048
KINDS = ("column", "wall", "beam", "section")
# The elements whose faces a beam's end may lie on, by the IFC class that first matches, and the
# kind each is counted as, in the order a lying-on is reported when an end lies on several.
FACES = (
    ("IfcColumn", "column"),
    ("IfcBeam", "beam"),
    ("IfcMember", "beam"),
    ("IfcWall", "wall"),
    ("IfcSlab", "slab"),
    ("IfcFooting", "slab"),
    ("IfcPlate", "slab"),
)
FACE_KINDS = ("column", "beam", "wall", "slab")
TOLERANCE_UNITS = [0.0]  # 1 mm in the file's mesh unit, set once the unit is known


def faced_length(fields, kind, low, high):
    """The beam's length with each end that exactly one element of `kind` holds cut back to that
    element's near face, or None where the kind gives it no bounds."""
    cut_low, cut_high = fields.get(f"{kind}_low", "-"), fields.get(f"{kind}_high", "-")
    if cut_low == "-" and cut_high == "-":
        return None
    start = low if cut_low == "-" else float(cut_low)
    end = high if cut_high == "-" else float(cut_high)
    return end - start if end > start else None


def cut_by(fields, kind):
    """One `--list` cell: the length `kind` cuts the beam to, and how many it names and holds."""
    length = faced_length(fields, kind, float(fields["low"]), float(fields["high"]))
    shown = "-" if length is None else f"{length:.3f}"
    named = fields.get(f"{kind}_named", "0")
    held = fields.get(f"{kind}_held", "0/0")
    return f"{kind} {shown} (names {named} holds {held})"


def verdict_of(length, theirs):
    if abs(length - theirs) <= TOLERANCE_FEET:
        return "exact"
    return "cut too far" if length < theirs else "cut too little"


def read_probe(path):
    beams = {}
    for line in open(path, encoding="utf-8", errors="replace"):
        if not line.startswith("beam "):
            continue
        fields = dict(part.split("=", 1) for part in line.split()[1:] if "=" in part)
        beams[fields["tag"]] = fields
    return beams


def read_file_line(path):
    """The probe's `file` line as fields: what the export holds and how many columns' sections it read."""
    for line in open(path, encoding="utf-8", errors="replace"):
        if line.startswith("file "):
            return dict(part.split("=", 1) for part in line.split()[1:] if "=" in part)
    return {}


def lengths(model, tags):
    """Tag -> the longest side of the box of Revit's body, in the file's mesh unit, in its own frame."""
    elements = [
        e
        for e in model.by_type("IfcElement")
        if e.Tag in tags and not e.is_a("IfcOpeningElement") and e.Representation
    ]
    out = {}
    if not elements:
        return out
    iterator = ifcopenshell.geom.iterator(
        ifcopenshell.geom.settings(), model, multiprocessing.cpu_count(), include=elements
    )
    if not iterator.initialize():
        return out
    while True:
        shape = iterator.get()
        verts = shape.geometry.verts
        points = [(verts[i], verts[i + 1], verts[i + 2]) for i in range(0, len(verts), 3)]
        if points:
            extent = max(max(p[k] for p in points) - min(p[k] for p in points) for k in range(3))
            tag = model.by_id(shape.id).Tag
            out[tag] = max(out.get(tag, 0.0), extent)
        if not iterator.next():
            break
    return out


def face_kind(element):
    for ifc_class, kind in FACES:
        if element.is_a(ifc_class):
            return kind
    return None


def surfaces(model):
    """Element id -> (kind, Tag, triangle corners (n, 3, 3), their unit normals (n, 3), the box
    (low, high)) for every column, beam, member, wall and slab with a body, in the world frame and
    the file's mesh unit. A triangle with no area is left out."""
    elements = [
        e
        for e in model.by_type("IfcElement")
        if e.Representation and not e.is_a("IfcOpeningElement") and face_kind(e)
    ]
    out = {}
    if not elements:
        return out
    settings = ifcopenshell.geom.settings()
    settings.set("use-world-coords", True)
    iterator = ifcopenshell.geom.iterator(settings, model, multiprocessing.cpu_count(), include=elements)
    if not iterator.initialize():
        return out
    while True:
        shape = iterator.get()
        verts = numpy.array(shape.geometry.verts, dtype=float).reshape(-1, 3)
        faces = numpy.array(shape.geometry.faces, dtype=int).reshape(-1, 3)
        if len(verts) and len(faces):
            corners = verts[faces]
            normals = numpy.cross(corners[:, 1] - corners[:, 0], corners[:, 2] - corners[:, 0])
            lengths_ = numpy.linalg.norm(normals, axis=1)
            keep = lengths_ > 1e-12
            if keep.any():
                element = model.by_id(shape.id)
                out[shape.id] = (
                    face_kind(element),
                    element.Tag,
                    corners[keep],
                    normals[keep] / lengths_[keep][:, None],
                    (verts.min(axis=0), verts.max(axis=0)),
                )
        if not iterator.next():
            break
    return out


def cap_centres(corners):
    """The centres of the two end caps of a beam's mesh: the vertices within the 1 mm tolerance of
    each end of its principal axis (its longest direction), averaged. None for a mesh with no length."""
    points = corners.reshape(-1, 3)
    centre = points.mean(axis=0)
    _, _, axes = numpy.linalg.svd(points - centre, full_matrices=False)
    along = (points - centre) @ axes[0]
    low, high = along.min(), along.max()
    if high - low <= 0:
        return None
    return tuple(
        points[mask].mean(axis=0)
        for mask in (along <= low + 1e-9 + TOLERANCE_UNITS[0], along >= high - 1e-9 - TOLERANCE_UNITS[0])
    )



def lies_on(point, corners, normals):
    """Whether `point` is within 1 mm of the plane of a triangle of the mesh and inside that triangle
    (its barycentric coordinates are not below -0.001 along any edge): it lies on a face."""
    tol = TOLERANCE_UNITS[0]
    a = corners[:, 0]
    distance = ((point - a) * normals).sum(axis=1)
    near = numpy.abs(distance) <= tol
    if not near.any():
        return False
    a, b, c = a[near], corners[near, 1], corners[near, 2]
    foot = point - distance[near][:, None] * normals[near]
    v0, v1, v2 = b - a, c - a, foot - a
    d00, d01, d11 = (v0 * v0).sum(1), (v0 * v1).sum(1), (v1 * v1).sum(1)
    d20, d21 = (v2 * v0).sum(1), (v2 * v1).sum(1)
    denominator = d00 * d11 - d01 * d01
    ok = numpy.abs(denominator) > 1e-18
    u = numpy.where(ok, (d11 * d20 - d01 * d21) / numpy.where(ok, denominator, 1), -1)
    v = numpy.where(ok, (d00 * d21 - d01 * d20) / numpy.where(ok, denominator, 1), -1)
    w = 1 - u - v
    return bool(((u >= -0.001) & (v >= -0.001) & (w >= -0.001)).any())


FRACTION_BINS = ("short", "near", "0-.5", "centre", ".5-1", "far", "beyond")
WIDTHS = (("narrower", "narrower than"), ("equal", "as wide as"), ("wider", "wider than"))


def fraction_bin(t):
    """Where an end lies along a column, from the face toward the beam's middle (0) to the face away
    from it (1): within 2% of the column's extent counts as on a face or at the centre."""
    if t < -0.02:
        return "short"
    if t <= 0.02:
        return "near"
    if t < 0.48:
        return "0-.5"
    if t <= 0.52:
        return "centre"
    if t < 0.98:
        return ".5-1"
    if t <= 1.02:
        return "far"
    return "beyond"


def width_bin(beam_across, column_across):
    """Whether the beam is narrower than, about as wide as (within 10%) or wider than the column."""
    if column_across <= 0:
        return None
    ratio = beam_across / column_across
    return "narrower" if ratio < 0.9 else "wider" if ratio > 1.1 else "equal"


def end_columns(fields):
    """The probe's `endcol_low` and `endcol_high` of a beam: end -> (column Tag, t, extent in feet, source),
    the source `s` where the extent is the column's section along the beam and `b` its record box."""
    out = {}
    for end in ("low", "high"):
        value = fields.get(f"endcol_{end}", "-")
        if value == "-":
            continue
        tag, t, extent, source = value.split(":")
        out[end] = (tag, float(t), float(extent), source)
    return out


def assign_caps(caps, centres):
    """Which cap of Revit's beam each end of the probe is: the pairing with the least total distance
    from a cap to the centre of the column that end names (the probe's low and high are in rvt-rs's
    frame and say nothing of which cap is which in Revit's)."""
    ends = list(centres)

    def distance(cap, end):
        return float(numpy.linalg.norm(caps[cap] - centres[end]))

    if len(ends) == 2:
        first, second = ends
        straight = distance(0, first) + distance(1, second)
        crossed = distance(1, first) + distance(0, second)
        return {first: 0, second: 1} if straight <= crossed else {first: 1, second: 0}
    if len(ends) == 1:
        (end,) = ends
        return {end: int(distance(1, end) < distance(0, end))}
    return {}


def chord(triangles, origin, axis):
    """The extent along `axis` of the line `origin + t * axis` through a mesh: the first and last
    parameter at which the line crosses a triangle, or None where it crosses none. This is the span
    the beam's centre line has in the column, where the projection of every point of the column
    onto the axis is the span of its whole outline, longer for a column turned against the beam."""
    a, b, c = triangles[:, 0], triangles[:, 1], triangles[:, 2]
    edge1, edge2 = b - a, c - a
    p = numpy.cross(axis, edge2)
    det = (edge1 * p).sum(axis=1)
    usable = numpy.abs(det) > 1e-12
    inverse = numpy.zeros_like(det)
    inverse[usable] = 1.0 / det[usable]
    s = origin - a
    u = (s * p).sum(axis=1) * inverse
    q = numpy.cross(s, edge1)
    v = (axis * q).sum(axis=1) * inverse
    t = (edge2 * q).sum(axis=1) * inverse
    hit = usable & (u >= -1e-9) & (v >= -1e-9) & (u + v <= 1 + 1e-9)
    crossings = t[hit]
    return (float(crossings.min()), float(crossings.max())) if crossings.size else None


RATIO_BINS = (
    ("under 0.5", 0.5),
    ("0.5 to 0.9", 0.9),
    ("0.9 to 0.99", 0.99),
    ("within 1 per cent", 1.01),
    ("1.01 to 1.1", 1.1),
    ("1.1 to 1.5", 1.5),
    ("over 1.5", math.inf),
)
CHORD_NONE = "chord under 1 mm"
TURN_BINS = (
    ("in line", 0.5),
    ("up to 5 degrees", 5.0),
    ("up to 15 degrees", 15.0),
    ("up to 40 degrees", 40.0),
    ("about 45 degrees", 45.0),
)
RECTANGLE_FILL = 0.98  # a plan outline whose hull fills this much of its smallest rectangle is a rectangle


def ratio_bin(extent, chord_feet):
    """The bin of the probe's extent over the chord (both in feet)."""
    if chord_feet < TOLERANCE_FEET:
        return CHORD_NONE
    ratio = extent / chord_feet
    for name, top in RATIO_BINS:
        if ratio < top:
            return name
    return RATIO_BINS[-1][0]


def turn_bin(degrees):
    """The bin of a turn between two directions, folded to 0 up to 45 degrees."""
    for name, top in TURN_BINS:
        if degrees <= top:
            return name
    return TURN_BINS[-1][0]


def convex_hull(points):
    """The convex hull of the 2-D `points` (Andrew's monotone chain), counter-clockwise, no repeated point."""
    unique = sorted({(round(float(x), 6), round(float(y), 6)) for x, y in points})
    if len(unique) < 3:
        return unique

    def turn(o, a, b):
        return (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])

    lower = []
    for p in unique:
        while len(lower) >= 2 and turn(lower[-2], lower[-1], p) <= 0:
            lower.pop()
        lower.append(p)
    upper = []
    for p in reversed(unique):
        while len(upper) >= 2 and turn(upper[-2], upper[-1], p) <= 0:
            upper.pop()
        upper.append(p)
    return lower[:-1] + upper[:-1]


def outline_of(points):
    """(orientation in degrees from 0 up to 90 of the smallest rectangle around the plan outline of a mesh,
    the share of that rectangle the convex hull fills), or None where the hull has no area. `points` is (n, 2)."""
    hull = numpy.array(convex_hull(points))
    if len(hull) < 3:
        return None
    x, y = hull[:, 0], hull[:, 1]
    area = abs(float(numpy.dot(x, numpy.roll(y, -1)) - numpy.dot(y, numpy.roll(x, -1)))) / 2
    best = None
    for i in range(len(hull)):
        edge = hull[(i + 1) % len(hull)] - hull[i]
        length = float(numpy.hypot(edge[0], edge[1]))
        if length < 1e-9:
            continue
        c, s = edge / length
        rectangle = float(numpy.ptp(x * c + y * s) * numpy.ptp(-x * s + y * c))
        if best is None or rectangle < best[0]:
            best = (rectangle, math.degrees(math.atan2(s, c)) % 90.0)
    if best is None or best[0] <= 0:
        return None
    return best[1], area / best[0]


def site_turn_degrees(model):
    """How far Revit's export turns the shared frame from rvt-rs's own (the turn of the IfcSite's placement),
    in degrees. The probe's `angle` and the record boxes' axes are in rvt-rs's frame, so a turn of a column
    from the plan axes means from those, and Revit's world axes are turned from them by this much."""
    sites = model.by_type("IfcSite")
    if not sites:
        return 0.0
    matrix = ifcopenshell.util.placement.get_local_placement(sites[0].ObjectPlacement)
    return math.degrees(math.atan2(matrix[1][0], matrix[0][0]))


def alignment(fields):
    """Whether the probe's `angle` puts the beam in line with a plan axis, oblique to them, or gives none."""
    angle = fields.get("angle", "-")
    if angle == "-":
        return "of unknown direction"
    return "in line with a plan axis" if abs(float(angle)) <= ALIGNED_DEGREES else "oblique to the plan axes"


# The probe's `endcol_*` source: the extent is read from the column's section or its record box.
SOURCES = {"s": "column's section", "b": "column's record box"}


def print_end_fractions(meshes, by_tag, beams, stands_by_tag, factor, site_degrees=0.0):
    """Count the ends of the beams by where the record box and Revit's beam end in the named column
    nearest the end, as fractions of that column's extent along the beam."""
    joint = collections.defaultdict(collections.Counter)
    seen = collections.Counter()
    chords = collections.Counter()
    shapes = collections.Counter()
    outlines = {}
    for tag, fields in beams.items():
        stands = stands_by_tag.get(tag)
        beam = by_tag.get(tag)
        if stands is None or beam is None or fields.get("axis") == "-":
            continue
        caps = cap_centres(meshes[beam][2])
        if caps is None:
            continue
        direction = caps[1] - caps[0]
        length = numpy.linalg.norm(direction)
        sideways = numpy.array([-direction[1], direction[0], 0.0])
        if length == 0 or numpy.linalg.norm(sideways) < 1e-9:
            continue
        axis = direction / length
        sideways /= numpy.linalg.norm(sideways)
        points = meshes[beam][2].reshape(-1, 3)
        middle = float(points.mean(axis=0) @ axis)
        beam_across = float(numpy.ptp(points @ sideways))
        named = end_columns(fields)
        found = {}
        for end, (column_tag, t, extent, source) in named.items():
            column = by_tag.get(column_tag)
            if column is not None:
                found[end] = (column, t, extent, source)
        seen["beam ends the probe names a column for"] += len(named)
        seen["of those the export draws the column of"] += len(found)
        seen["beam ends the probe finds no column in line for"] += 2 - len(named)
        centres = {
            end: (meshes[column][4][0] + meshes[column][4][1]) / 2 for end, (column, _, _, _) in found.items()
        }
        placed = assign_caps(caps, centres)
        for end, (column, t_box, extent, source) in found.items():
            column_points = meshes[column][2].reshape(-1, 3)
            along = column_points @ axis
            low, high = float(along.min()), float(along.max())
            near, far = (low, high) if abs(low - middle) < abs(high - middle) else (high, low)
            if far == near:
                continue
            if abs((high - low) * factor - extent) > 0.05:
                seen["column extents along the beam that differ between Revit's export and the probe by over 0.05 ft"] += 1
            # The chord of the beam's own centre line through Revit's column, by the beam's direction.
            crossing = chord(meshes[column][2], caps[0], axis)
            kind = alignment(fields)
            if crossing is None:
                # A beam whose line passes over the column's top (seated on it) crosses none of its faces.
                chords[(kind, "ends whose line crosses no face of Revit's column")] += 1
            else:
                chords[(kind, "ends with a chord through Revit's column")] += 1
                chord_feet = (crossing[1] - crossing[0]) * factor
                if abs(chord_feet - extent) > 0.05:
                    chords[(kind, "of those, the chord differs from the probe's extent by over 0.05 ft")] += 1
                ratio = ratio_bin(extent, chord_feet)
                shapes[(kind, "ratio", ratio)] += 1
                shapes[(kind, f"ratio, extent from the {SOURCES.get(source, source)}", ratio)] += 1
                # Whether the probe's extent is the column's extent along a plan axis of rvt-rs's frame, the
                # axes of the record boxes: Revit's export is turned from that frame by the site's turn.
                site = math.radians(site_degrees)
                along_x = float(numpy.ptp(column_points[:, 0] * math.cos(site) + column_points[:, 1] * math.sin(site))) * factor
                along_y = float(numpy.ptp(-column_points[:, 0] * math.sin(site) + column_points[:, 1] * math.cos(site))) * factor
                if min(abs(along_x - extent), abs(along_y - extent)) <= 0.05:
                    shapes[(kind, "plan axis", "equal")] += 1
                if column not in outlines:
                    outlines[column] = outline_of(column_points[:, :2])
                outline = outlines[column]
                is_rectangle = outline is not None and outline[1] >= RECTANGLE_FILL
                shapes[(kind, f"ratio, column {'a rectangle' if is_rectangle else 'not a rectangle'}", ratio)] += 1
                if not is_rectangle:
                    shapes[(kind, "outline", "not a rectangle")] += 1
                else:
                    theta = outline[0]
                    shapes[(kind, "outline", "a rectangle")] += 1
                    own = (theta - site_degrees) % 90.0
                    shapes[(kind, "turned from the plan axes", turn_bin(min(own, 90.0 - own)))] += 1
                    beam_theta = math.degrees(math.atan2(axis[1], axis[0])) % 90.0
                    delta = abs(beam_theta - theta) % 90.0
                    shapes[(kind, "turned from the beam", turn_bin(min(delta, 90.0 - delta)))] += 1
            t_revit = (float(caps[placed[end]] @ axis) - near) / (far - near)
            width = width_bin(beam_across, float(numpy.ptp(column_points @ sideways)))
            if width is None:
                continue
            joint[(stands, width)][(fraction_bin(t_box), fraction_bin(t_revit))] += 1
    print(
        "beam ends: where each end lies in the named column nearest to it, as a fraction of the column along the beam "
        "from the face toward the beam's middle (near, 0) to the face away from it (far, 1): the record box's end -> Revit's end:"
    )
    for what, n in seen.items():
        print(f"beam ends:   {n} {what}")
    for kind in ("in line with a plan axis", "oblique to the plan axes", "of unknown direction"):
        total = chords[(kind, "ends with a chord through Revit's column")]
        none = chords[(kind, "ends whose line crosses no face of Revit's column")]
        if total or none:
            differ = chords[(kind, "of those, the chord differs from the probe's extent by over 0.05 ft")]
            print(
                f"beam ends:   beams {kind}: {total} ends with a chord of the beam's line through Revit's column, "
                f"{differ} differing from the probe's extent by over 0.05 ft, and {none} whose line crosses no face of it"
            )
            if not total:
                continue

            def bins(group, names):
                parts = [f"{name} {shapes[(kind, group, name)]}" for name in names if shapes[(kind, group, name)]]
                return "; ".join(parts) if parts else "none"

            ratio_names = [name for name, _ in RATIO_BINS] + [CHORD_NONE]
            turn_names = [name for name, _ in TURN_BINS]
            print(f"beam ends:   beams {kind}, the probe's extent over the chord: {bins('ratio', ratio_names)}")
            for group in (
                "ratio, extent from the column's section",
                "ratio, extent from the column's record box",
                "ratio, column a rectangle",
                "ratio, column not a rectangle",
            ):
                if any(shapes[(kind, group, name)] for name in ratio_names):
                    print(f"beam ends:   beams {kind}, the probe's extent over the chord, {group[7:]}: {bins(group, ratio_names)}")
            print(
                f"beam ends:   beams {kind}, the probe's extent is the extent of Revit's column along a plan axis "
                f"(within 0.05 ft) on {shapes[(kind, 'plan axis', 'equal')]} of {total} ends"
            )
            print(
                f"beam ends:   beams {kind}, Revit's column plan outline: "
                f"{bins('outline', ['a rectangle', 'not a rectangle'])}"
            )
            print(
                f"beam ends:   beams {kind}, of the rectangular outlines, turned from the plan axes: "
                f"{bins('turned from the plan axes', turn_names)}; turned from the beam: "
                f"{bins('turned from the beam', turn_names)}"
            )
    order = {name: i for i, name in enumerate(FRACTION_BINS)}
    for stands in ("shorter", "same", "longer"):
        for width, label in WIDTHS:
            cells = joint.get((stands, width))
            if not cells:
                continue
            text = "; ".join(
                f"{box} -> {revit} {n}"
                for (box, revit), n in sorted(cells.items(), key=lambda item: (order[item[0][0]], order[item[0][1]]))
            )
            print(f"beam ends:   Revit {stands:<8} beam {label} the column, {sum(cells.values())} ends: {text}")


# The probe's `line_*` source (S6): where the column's outline is from.
LINE_SOURCES = {"m": "column's saved mesh", "s": "column's section", "b": "column's record box"}


OFFSET_BINS = (("under 0.05 ft", 0.05), ("0.05 to 0.2 ft", 0.2), ("0.2 to 0.5 ft", 0.5), ("over 0.5 ft", math.inf))
OFFSET_STEPS = 50
MIDDLE_MISS = "middle line crosses no face of Revit's column"
MIDDLE_NONE = "no middle line"


def middle_line(corners, axis):
    """A beam's middle line, as (origin, unit direction, unit plan direction across it): along its
    longest direction (signed as `axis`), through the middle of its extent across in plan and up.
    None for a vertical beam."""
    points = corners.reshape(-1, 3)
    centre = points.mean(axis=0)
    _, _, axes = numpy.linalg.svd(points - centre, full_matrices=False)
    direction = axes[0] if float(axes[0] @ axis) >= 0 else -axes[0]
    across = numpy.array([-direction[1], direction[0], 0.0])
    norm = numpy.linalg.norm(across)
    if norm < 1e-9:
        return None
    across = across / norm
    up = numpy.cross(across, direction)
    origin = centre.copy()
    for basis in (across, up):
        values = points @ basis
        origin = origin + ((values.min() + values.max()) / 2 - float(centre @ basis)) * basis
    return origin, direction, across


def longest_parallel_chord(triangles, origin, axis, across, half_width):
    """The longest chord of a mesh along the lines parallel to `axis` through `origin` offset across
    it by up to `half_width` either way, in OFFSET_STEPS steps a side; 0 where none crosses it."""
    longest = 0.0
    for i in range(-OFFSET_STEPS, OFFSET_STEPS + 1):
        crossing = chord(triangles, origin + half_width * i / OFFSET_STEPS * across, axis)
        if crossing is not None:
            longest = max(longest, crossing[1] - crossing[0])
    return longest


def offset_bin(feet):
    return next(name for name, bound in OFFSET_BINS if abs(feet) < bound)


def line_columns(fields):
    """The probe's `line_low` and `line_high` of a beam (S6): end -> (column Tag, t, extent in feet, source),
    read along the beam's own line by the column's own outline."""
    out = {}
    for end in ("low", "high"):
        value = fields.get(f"line_{end}", "-")
        if value == "-":
            continue
        tag, t, extent, source = value.split(":")
        out[end] = (tag, float(t), float(extent), source)
    return out


def print_line_fractions(meshes, by_tag, beams, stands_by_tag, factor):
    """S6 (#1839): the probe's `line_*` fields beside Revit's export. For each end the probe names a column
    for, the chord of Revit's beam line through Revit's column, the probe's extent over it, and where the
    probe's line and Revit's beam end in that chord, from the face toward the beam's middle (0) to the face
    away from it (1). Nothing is printed for a probe output without the fields."""
    if not any("line_low" in fields or "line_high" in fields for fields in beams.values()):
        return
    ratios = collections.Counter()
    offsets = collections.Counter()
    middles = collections.Counter()
    joint = collections.defaultdict(collections.Counter)
    middle_ends = collections.defaultdict(collections.Counter)  # (stands, where[, width, turn]) -> (line, Revit)
    middle_rows = collections.defaultdict(collections.Counter)  # (where, line_at[, width, turn]) -> counts
    mesh_rows = collections.defaultdict(collections.Counter)  # S7: (where, line_at) -> counts
    middle_seen = collections.Counter()
    outlines = {}
    seen = collections.Counter()
    for tag, fields in beams.items():
        stands = stands_by_tag.get(tag)
        beam = by_tag.get(tag)
        if stands is None or beam is None or fields.get("axis") == "-":
            continue
        caps = cap_centres(meshes[beam][2])
        if caps is None:
            continue
        direction = caps[1] - caps[0]
        length = numpy.linalg.norm(direction)
        if length == 0 or math.hypot(float(direction[0]), float(direction[1])) < 1e-9:
            continue
        axis = direction / length
        middle = float(meshes[beam][2].reshape(-1, 3).mean(axis=0) @ axis)
        named = line_columns(fields)
        found = {}
        for end, (column_tag, t, extent, source) in named.items():
            column = by_tag.get(column_tag)
            if column is not None:
                found[end] = (column, t, extent, source)
        seen["beam ends the probe's line names a column for"] += len(named)
        seen["of those the export draws the column of"] += len(found)
        centres = {
            end: (meshes[column][4][0] + meshes[column][4][1]) / 2 for end, (column, _, _, _) in found.items()
        }
        placed = assign_caps(caps, centres)
        kind = alignment(fields)
        mid = middle_line(meshes[beam][2], axis)
        for end, (column, t_line, extent, source) in found.items():
            where = LINE_SOURCES.get(source, source)
            if mid is None:
                middle_ratio = MIDDLE_NONE
            else:
                along_middle = chord(meshes[column][2], mid[0], mid[1])
                if along_middle is None:
                    middle_ratio = MIDDLE_MISS
                else:
                    middle_ratio = ratio_bin(extent, (along_middle[1] - along_middle[0]) * factor)
            middles[(kind, "all", middle_ratio)] += 1
            middles[(kind, where, middle_ratio)] += 1
            if mid is not None and along_middle is not None:
                place = middle_end(meshes, beam, column, mid, along_middle, outlines)
                if isinstance(place, str):
                    middle_seen[(stands, where, place)] += 1
                else:
                    t_middle, width, turn, offset, by_plane = place
                    cell = (fraction_bin(t_line), fraction_bin(t_middle))
                    middle_ends[(stands, where)][cell] += 1
                    middle_ends[(stands, where, width, turn)][cell] += 1
                    # The row (#1839): by where rvt-rs's line ends, since a beam Revit shortens
                    # also has the end it does not cut.
                    line_at = LINE_AT.get(fraction_bin(t_line), "inside the column")
                    # What the file says of the end, which an exporter can test: how many of the
                    # beam's named columns hold it (by their record boxes, the probe's `held_*`).
                    held = fields.get(f"held_{end}", "?")
                    rule = HELD.get(held, "several named columns hold it")
                    for key in ((where, line_at), (where, line_at, "held", rule), (where, line_at, width, turn)):
                        middle_rows[key]["ends"] += 1
                        middle_rows[key]["near face within 2 per cent of the chord"] += fraction_bin(t_middle) == "near"
                        middle_rows[key]["near face within 1 mm"] += abs(offset) * factor <= TOLERANCE_FEET
                        middle_rows[key]["Revit's end read in the middle line's vertical plane"] += by_plane
                        middle_rows[key][distance_bin(offset * factor)] += 1
                    # S7 (#1839): Revit's end beside rvt-rs's line end and the beam's own saved mesh, each
                    # from the column's near face in feet (the probe's on its chord, Revit's on its middle
                    # line), on the ends whose two chords agree within 1 per cent, so the faces agree.
                    mesh_t = fields.get(f"mesh_{end}", "-")
                    for key in ((where, "all"), (where, line_at)):
                        row = mesh_rows[key]
                        row["ends"] += 1
                        if middle_ratio != "within 1 per cent":
                            row["chords differ"] += 1
                            continue
                        revit_from = offset * factor
                        line_side = side_bin(revit_from - t_line * extent)
                        row["line " + line_side] += 1
                        if mesh_t == "-":
                            row["no whole beam mesh"] += 1
                            # The probe's `mesh_why`: why the mesh is not whole, or `whole` where it
                            # is and its middle line does not cross the chord.
                            why = fields.get("mesh_why", "not printed")
                            row["why " + why] += 1
                            # The same by how far Revit's end lies from the line's end (#1839, row 2
                            # of the 29 November rows, which HWT-25 counted with a local edit).
                            row["by side\t" + line_side + "\t" + why] += 1
                            # Each kind of face with no loop the beam holds, counted once per end.
                            unbounded = fields.get("mesh_unbounded", "-")
                            if unbounded != "-":
                                for part in unbounded.split("+"):
                                    row["kind\t" + line_side + "\t" + part.rsplit("*", 1)[0]] += 1
                            continue
                        row["by side\t" + line_side + "\twhole"] += 1
                        row["mesh ends"] += 1
                        mesh_from = float(mesh_t) * extent
                        row["mesh " + side_bin(revit_from - mesh_from)] += 1
                        row["mesh from line " + side_bin(mesh_from - t_line * extent)] += 1
            crossing = chord(meshes[column][2], caps[0], axis)
            if crossing is None:
                seen["of those, ends whose line crosses no face of Revit's column"] += 1
                continue
            start = float(caps[0] @ axis)
            low, high = start + crossing[0], start + crossing[1]
            ratio = ratio_bin(extent, (high - low) * factor)
            ratios[(kind, "all", ratio)] += 1
            ratios[(kind, where, ratio)] += 1
            if source == "m" and ratio != "within 1 per cent" and ratio != CHORD_NONE and mid is not None:
                offsets[(kind, "ends")] += 1
                apart = float((caps[placed[end]] - mid[0]) @ mid[2]) * factor
                offsets[(kind, f"the caps' line from the middle line at the end {offset_bin(apart)}")] += 1
                if middle_ratio == "within 1 per cent":
                    offsets[(kind, "within 1 per cent of the middle line's chord")] += 1
                box_low, box_high = meshes[column][4]
                half = float(numpy.linalg.norm((box_high - box_low)[:2])) / 2
                longest = longest_parallel_chord(meshes[column][2], mid[0], mid[1], mid[2], half) * factor
                if longest > 0 and extent > longest * 1.01:
                    offsets[(kind, "longer than every parallel line's chord by over 1 per cent")] += 1
                else:
                    offsets[(kind, "no longer than the longest parallel line's chord")] += 1
            near, far = (low, high) if abs(low - middle) < abs(high - middle) else (high, low)
            if far == near:
                continue
            t_revit = (float(caps[placed[end]] @ axis) - near) / (far - near)
            joint[(stands, where)][(fraction_bin(t_line), fraction_bin(t_revit))] += 1
    print(
        "beam ends: S6, each end by the beam's own line and the column's own outline (the probe's line_* fields), "
        "beside the chord of Revit's beam line through Revit's column:"
    )
    for what, n in seen.items():
        print(f"beam ends:   S6, {n} {what}")
    ratio_names = [name for name, _ in RATIO_BINS] + [CHORD_NONE]
    for kind in ("in line with a plan axis", "oblique to the plan axes", "of unknown direction"):
        for where in ("all", *LINE_SOURCES.values()):
            parts = [f"{name} {ratios[(kind, where, name)]}" for name in ratio_names if ratios[(kind, where, name)]]
            if parts:
                label = "" if where == "all" else f", outline from the {where}"
                print(f"beam ends:   S6, beams {kind}, the line's extent over the chord{label}: {'; '.join(parts)}")
    for kind in ("in line with a plan axis", "oblique to the plan axes", "of unknown direction"):
        for where in ("all", *LINE_SOURCES.values()):
            names = [*ratio_names, MIDDLE_MISS, MIDDLE_NONE]
            parts = [f"{name} {middles[(kind, where, name)]}" for name in names if middles[(kind, where, name)]]
            if parts:
                label = "" if where == "all" else f", outline from the {where}"
                print(
                    f"beam ends:   S6 middle line, beams {kind}, the line's extent over the chord of the beam's "
                    f"middle line{label}: {'; '.join(parts)}"
                )
    for kind in ("in line with a plan axis", "oblique to the plan axes", "of unknown direction"):
        total = offsets[(kind, "ends")]
        if not total:
            continue
        parts = [f"{what} {n}" for (k, what), n in sorted(offsets.items()) if k == kind and what != "ends"]
        print(
            f"beam ends:   S6 offsets, beams {kind}, outline from the column's saved mesh, {total} ends off "
            f"the caps' chord by more than 1 per cent: {'; '.join(parts)}"
        )
    order = {name: i for i, name in enumerate(FRACTION_BINS)}
    for stands in ("shorter", "same", "longer"):
        for where in LINE_SOURCES.values():
            cells = joint.get((stands, where))
            if not cells:
                continue
            text = "; ".join(
                f"{ours} -> {revit} {n}"
                for (ours, revit), n in sorted(cells.items(), key=lambda item: (order[item[0][0]], order[item[0][1]]))
            )
            print(
                f"beam ends:   S6, Revit {stands:<8} beam, outline from the {where}, {sum(cells.values())} ends, "
                f"the line's end -> Revit's end in the chord: {text}"
            )
    print_middle_ends(middle_ends, middle_seen, order)
    print_middle_rows(middle_rows)
    print_mesh_rows(mesh_rows)


def print_mesh_rows(mesh_rows):
    """Print S7 (#1839): for each outline source and where rvt-rs's line ends, Revit's end from the line's
    end, and on the ends whose beam saved mesh decodes whole, Revit's end from the mesh's end and the mesh's
    end from the line's end, each in millimetres, nearer the beam's middle or farther from it. Ends whose
    chord through the column differs between the probe and Revit's middle line by over 1 per cent are counted
    apart, since their near faces may not agree. Nothing is printed for a probe output without `mesh_*`."""
    if not mesh_rows:
        return
    for where in LINE_SOURCES.values():
        for line_at in ("all", *LINE_GROUPS):
            row = mesh_rows.get((where, line_at))
            if not row:
                continue
            label = "every end" if line_at == "all" else f"the line ending {line_at}"
            head = f"beam ends:   S7, outline from the {where}, {label}"
            print(
                f"{head}, {row['ends']} ends ({row['chords differ']} with the chords over 1 per cent apart, "
                f"{row['no whole beam mesh']} more with no whole beam mesh, {row['mesh ends']} with one)"
            )
            whys = sorted((k[4:], n) for k, n in row.items() if k.startswith("why "))
            if whys:
                print(f"{head}, no whole beam mesh, why: " + "; ".join(f"{k} {n}" for k, n in whys))
            for prefix, what in (("by side", "the beam mesh"), ("kind", "faces with no loop, by kind")):
                for side in SIDE_NAMES:
                    cells = sorted(
                        (k.split("\t")[2], n) for k, n in row.items() if k.startswith(f"{prefix}\t{side}\t")
                    )
                    if cells:
                        print(
                            f"{head}, Revit's end from the line's end {side}, {what}: "
                            + "; ".join(f"{k} {n}" for k, n in cells)
                        )
            for prefix, what in (
                ("line ", "Revit's end from the line's end"),
                ("mesh ", "Revit's end from the beam mesh's end"),
                ("mesh from line ", "the beam mesh's end from the line's end"),
            ):
                cells = "; ".join(f"{name} {row[prefix + name]}" for name in SIDE_NAMES if row[prefix + name])
                if cells:
                    print(f"{head}, {what}: {cells}")


MIDDLE_END_NONE = "ends whose middle line and its vertical plane cross no face of Revit's beam"
LINE_AT = {"short": "short of the column", "near": "at the column's near face", "beyond": "past the column"}
LINE_GROUPS = ("inside the column", "at the column's near face", "short of the column", "past the column")
HELD = {"0": "no named column holds it", "1": "one named column holds it", "?": "the probe gives no count"}
ROW_COUNTS = (
    "near face within 2 per cent of the chord",
    "near face within 1 mm",
    "Revit's end read in the middle line's vertical plane",
)


# Revit's end from the column's near face along the middle line, in mm: a fixed setback short of
# the face would gather in one bin, where the fraction bins move with the column's size.
DISTANCE_BINS = ((1.0, "within 1 mm"), (5.0, "1 to 5 mm"), (15.0, "5 to 15 mm"), (50.0, "15 to 50 mm"), (math.inf, "over 50 mm"))
DISTANCE_NAMES = ["within 1 mm"] + [f"{side} {name}" for side in ("short of the face", "inside the column") for _, name in DISTANCE_BINS[1:]]


def side_bin(feet):
    """The bin of a signed distance along the beam in feet: negative toward the beam's middle."""
    mm = abs(feet) * 304.8
    name = next(name for top, name in DISTANCE_BINS if mm <= top)
    if name == "within 1 mm":
        return name
    return f"{'nearer the beam middle' if feet < 0 else 'farther from the middle'} {name}"


SIDE_NAMES = ["within 1 mm"] + [
    f"{side} {name}" for side in ("nearer the beam middle", "farther from the middle") for _, name in DISTANCE_BINS[1:]
]



def distance_bin(feet):
    """The bin of a signed distance from the near face in feet: negative short of the face, positive inside."""
    mm = abs(feet) * 304.8
    name = next(name for top, name in DISTANCE_BINS if mm <= top)
    if name == "within 1 mm":
        return name
    return f"{'short of the face' if feet < 0 else 'inside the column'} {name}"


def plane_span(triangles, origin, direction, across):
    """The extent along `direction` of where a mesh crosses the vertical plane through `origin` that holds
    `direction` (its normal `across`): the first and last parameter of the points where the plane cuts the
    mesh's triangles, or None where it cuts none. A hollow or channel section has no material on its middle
    line, but its walls or flanges cross this plane."""
    side = (triangles - origin) @ across
    along = (triangles - origin) @ direction
    values = []
    for k in range(3):
        a, b = k, (k + 1) % 3
        crosses = side[:, a] * side[:, b] < 0
        on = side[:, a] == 0
        t = side[crosses, a] / (side[crosses, a] - side[crosses, b])
        values.append(along[crosses, a] + t * (along[crosses, b] - along[crosses, a]))
        values.append(along[on, a])
    joined = numpy.concatenate(values)
    return (float(joined.min()), float(joined.max())) if joined.size else None
MIDDLE_CHORD_NONE = "ends whose middle line's chord through Revit's column is under 1 mm"
TURN_LABELS = {name: ("column in line with the beam" if name == "in line" else f"column turned from the beam {name}") for name, _ in TURN_BINS}
NOT_RECTANGLE = "column not a rectangle in plan"


def middle_end(meshes, beam, column, mid, along_middle, outlines):
    """S6 middle line ends (#1839): where Revit's beam ends on its middle line, as a fraction of the chord of
    Revit's column along that line from the face toward the beam's middle (0) to the face away from it (1),
    with whether the beam is narrower than, about as wide as or wider than the column across the line and how
    far the column's plan rectangle is turned from the beam. Revit's end is where the middle line leaves the
    beam's own mesh, the end of that span nearer the column: a cap's centre leaves the middle where Revit cuts
    an end obliquely. A string names why an end is not placed."""
    beam_span = chord(meshes[beam][2], mid[0], mid[1])
    by_plane = beam_span is None
    if by_plane:
        beam_span = plane_span(meshes[beam][2], mid[0], mid[1], mid[2])
    if beam_span is None:
        return MIDDLE_END_NONE
    low, high = along_middle
    if high - low <= TOLERANCE_UNITS[0]:
        return MIDDLE_CHORD_NONE
    beam_middle = (beam_span[0] + beam_span[1]) / 2
    column_middle = (low + high) / 2
    end_at = min(beam_span, key=lambda s: abs(s - column_middle))
    near, far = (low, high) if abs(low - beam_middle) < abs(high - beam_middle) else (high, low)
    column_points = meshes[column][2].reshape(-1, 3)
    beam_points = meshes[beam][2].reshape(-1, 3)
    width = width_bin(float(numpy.ptp(beam_points @ mid[2])), float(numpy.ptp(column_points @ mid[2]))) or "unknown"
    if column not in outlines:
        outlines[column] = outline_of(column_points[:, :2])
    outline = outlines[column]
    if outline is None or outline[1] < RECTANGLE_FILL:
        turn = NOT_RECTANGLE
    else:
        beam_theta = math.degrees(math.atan2(mid[1][1], mid[1][0])) % 90.0
        delta = abs(beam_theta - outline[0]) % 90.0
        turn = TURN_LABELS[turn_bin(min(delta, 90.0 - delta))]
    return (end_at - near) / (far - near), width, turn, (end_at - near) * (1 if far > near else -1), by_plane


def print_middle_rows(middle_rows):
    """Print the row of S6 middle line ends: for each outline source and where rvt-rs's line ends (inside the
    column, short of it or past it), how many of Revit's ends are at the column's near face, within 2 per cent
    of the chord and within 1 mm, and, for the outlines from a column's saved mesh, the same by width and turn."""
    widths = dict(WIDTHS)
    for where in LINE_SOURCES.values():
        for line_at in LINE_GROUPS:
            counts = middle_rows.get((where, line_at))
            if not counts:
                continue
            parts = "; ".join(f"{name} {counts[name]}" for name in ROW_COUNTS)
            print(
                f"beam ends:   S6 middle line row, outline from the {where}, the line ending {line_at}, "
                f"{counts['ends']} ends: Revit's end at the {parts}"
            )
            distances = "; ".join(f"{name} {counts[name]}" for name in DISTANCE_NAMES if counts[name])
            print(
                f"beam ends:   S6 middle line row, outline from the {where}, the line ending {line_at}, "
                f"Revit's end from the near face: {distances}"
            )
            if where != LINE_SOURCES["m"]:
                continue
            for key in sorted(k for k in middle_rows if len(k) == 4 and k[:3] == (where, line_at, "held")):
                split = middle_rows[key]
                parts = "; ".join(f"{name} {split[name]}" for name in ROW_COUNTS)
                print(
                    f"beam ends:   S6 middle line row, outline from the {where}, the line ending {line_at}, "
                    f"{key[3]}, {split['ends']} ends: Revit's end at the {parts}"
                )
            for key in sorted(k for k in middle_rows if len(k) == 4 and k[:2] == (where, line_at) and k[2] != "held"):
                split = middle_rows[key]
                parts = "; ".join(f"{name} {split[name]}" for name in ROW_COUNTS)
                print(
                    f"beam ends:   S6 middle line row, outline from the {where}, the line ending {line_at}, beam "
                    f"{widths.get(key[2], key[2])} the column, {key[3]}, {split['ends']} ends: Revit's end at the {parts}"
                )


def print_middle_ends(middle_ends, middle_seen, order):
    """Print S6 middle line ends: by Revit's length against the record box's and where the column's outline is
    from, then, for the outlines from a column's saved mesh, by width and turn, with how many of Revit's ends
    are at the column's near face."""
    if not middle_ends and not middle_seen:
        return
    widths = dict(WIDTHS)

    def text(cells):
        return "; ".join(
            f"{ours} -> {revit} {n}"
            for (ours, revit), n in sorted(cells.items(), key=lambda item: (order[item[0][0]], order[item[0][1]]))
        )

    for (stands, where, why), n in sorted(middle_seen.items()):
        print(f"beam ends:   S6 middle line ends, Revit {stands:<8} beam, outline from the {where}: {n} {why}")
    for stands in ("shorter", "same", "longer"):
        for where in LINE_SOURCES.values():
            cells = middle_ends.get((stands, where))
            if not cells:
                continue
            total = sum(cells.values())
            print(
                f"beam ends:   S6 middle line ends, Revit {stands:<8} beam, outline from the {where}, {total} ends, "
                f"the line's end -> Revit's end in the middle line's chord: {text(cells)}"
            )
            if where != LINE_SOURCES["m"]:
                continue
            at_near = sum(n for (_, revit), n in cells.items() if revit == "near")
            print(
                f"beam ends:   S6 middle line ends, Revit {stands:<8} beam, outline from the {where}: Revit's end at "
                f"the column's near face (within 2 per cent of its chord) on {at_near} of {total}"
            )
            for key in sorted(k for k in middle_ends if len(k) == 4 and k[:2] == (stands, where)):
                width, turn = key[2], key[3]
                split = middle_ends[key]
                print(
                    f"beam ends:   S6 middle line ends, Revit {stands:<8} beam, outline from the {where}, beam "
                    f"{widths.get(width, width)} the column, {turn}, {sum(split.values())} ends: {text(split)}"
                )


def print_ends(model, stands_by_tag, factor, beams):
    """Count the ends of the beams, by how Revit's length stands to the record box's and by the kind
    of element each end lies on."""
    TOLERANCE_UNITS[0] = TOLERANCE_FEET / factor
    meshes = surfaces(model)
    by_tag = {tag: ident for ident, (_, tag, *_rest) in meshes.items()}
    ids = list(meshes)
    lows = numpy.array([meshes[i][4][0] for i in ids]) - TOLERANCE_UNITS[0]
    highs = numpy.array([meshes[i][4][1] for i in ids]) + TOLERANCE_UNITS[0]
    ends = collections.Counter()
    for tag, stands in stands_by_tag.items():
        beam = by_tag.get(tag)
        if beam is None:
            continue
        caps = cap_centres(meshes[beam][2])
        if caps is None:
            continue
        for point in caps:
            candidates = numpy.nonzero(((point >= lows) & (point <= highs)).all(axis=1))[0]
            lying = {
                meshes[ids[k]][0]
                for k in candidates
                if ids[k] != beam and lies_on(point, meshes[ids[k]][2], meshes[ids[k]][3])
            }
            kind = next((kind for kind in FACE_KINDS if kind in lying), "nothing")
            ends[(stands, kind)] += 1
    print("beam ends: what the ends of Revit's beams lie on in Revit's export (a face of the kind within 1 mm, the beam's own excluded):")
    for stands in ("shorter", "same", "longer"):
        total = sum(n for (s, _), n in ends.items() if s == stands)
        if not total:
            continue
        cells = ", ".join(f"{kind} {ends[(stands, kind)]}" for kind in (*FACE_KINDS, "nothing"))
        print(f"beam ends:   Revit {stands:<8} {total} ends: {cells}")
    print_end_fractions(meshes, by_tag, beams, stands_by_tag, factor, site_turn_degrees(model))
    print_line_fractions(meshes, by_tag, beams, stands_by_tag, factor)


def feet_per_unit(raw, records):
    """The factor from the mesh unit to feet: the one of metres, millimetres and feet under which the
    median of record length over Revit's is nearest 1."""
    best = None
    for factor in (METRES_FEET, METRES_FEET / 1000, 1.0):
        ratios = [record / (length * factor) for tag, length in raw.items() if (record := records.get(tag)) and length > 0]
        if not ratios:
            continue
        distance = abs(math.log(statistics.median(ratios)))
        if best is None or distance < best[0]:
            best = (distance, factor)
    return best[1] if best else METRES_FEET


def main():
    args = [a for a in sys.argv[1:] if a != "--list"]
    if len(args) != 2:
        print(__doc__)
        return 2
    beams = read_probe(args[0])
    record_lengths = {
        tag: float(f["high"]) - float(f["low"]) for tag, f in beams.items() if f["axis"] != "-"
    }
    model = ifcopenshell.open(args[1])
    raw = lengths(model, set(beams))
    factor = feet_per_unit(raw, record_lengths)
    revit = {tag: length * factor for tag, length in raw.items()}
    square = sum(1 for f in beams.values() if f["axis"] == "-")
    print(f"beam ends: {len(beams)} beams in the probe, {len(revit)} with a body in Revit's export, {square} square in plan (not scored)")
    # A section kind that read no column cuts no beam, which would read as a pass: say how many it read.
    drawn = read_file_line(args[0])
    print(
        f"beam ends: the export draws {drawn.get('columns_exported', '?')} columns; the probe reads the "
        f"section of {drawn.get('sections', '?')} and leaves out {drawn.get('unread', '?')} "
        f"(a section's centre from its record box's centre, median/largest in feet: "
        f"{drawn.get('section_centre_offset', '?')})"
    )

    # S6: the probe's own account of where the outlines are from, and its check on the model it turns.
    for line in open(args[0], encoding="utf-8", errors="replace"):
        if line.startswith(("outlines ", "beammeshes ", "beammesh_why ", "beammesh_unbounded ", "saved graphics: ", "turncheck ")):
            print(f"beam ends: the probe's {line.rstrip()}")

    table = collections.Counter()
    cut = collections.Counter()
    uncut = collections.Counter()
    shortened = collections.Counter()  # (kind, what) -> beams Revit makes shorter
    spared = collections.Counter()  # (kind, stands) -> beams Revit leaves or lengthens that the kind cuts
    shortfalls = []
    rows = []
    stands_by_tag = {}
    for tag, f in beams.items():
        if f["axis"] == "-" or tag not in revit:
            continue
        record = record_lengths[tag]
        theirs = revit[tag]
        stands = "same" if abs(record - theirs) <= TOLERANCE_FEET else "shorter" if theirs < record else "longer"
        trimmed = None
        if f["trim_low"] != "-" and f["trim_high"] != "-":
            trimmed = float(f["trim_high"]) - float(f["trim_low"])
        gives = "rule gives bounds" if trimmed is not None else "rule gives none"
        table[(stands, gives)] += 1
        stands_by_tag[tag] = stands
        if stands == "shorter":
            shortfalls.append(record - theirs)
        if trimmed is not None:
            cut[(stands, verdict_of(trimmed, theirs))] += 1
        else:
            uncut[(stands, f"names {f['named']} column(s), holds {f['held_low']}/{f['held_high']}")] += 1
        low, high = float(f["low"]), float(f["high"])
        for kind in KINDS:
            length = faced_length(f, kind, low, high)
            if stands == "shorter":
                held_low, held_high = (int(n) for n in f.get(f"{kind}_held", "0/0").split("/"))
                shortened[(kind, "names")] += int(f.get(f"{kind}_named", 0)) > 0
                shortened[(kind, "holds an end")] += held_low + held_high > 0
                if length is not None:
                    shortened[(kind, "gives bounds")] += 1
                    shortened[(kind, verdict_of(length, theirs))] += 1
            elif length is not None:
                spared[(kind, stands)] += 1
        rows.append((tag, f, record, theirs, trimmed, stands))

    print("beam ends: Revit's length against the record box's, and whether the rule gives bounds:")
    for (stands, gives), n in sorted(table.items()):
        print(f"beam ends:   Revit {stands:<8} {gives:<18} {n}")
    print("beam ends: the beams the rule cuts, against Revit's length (Revit's length against the record box's, verdict):")
    for (stands, verdict), n in sorted(cut.items()):
        print(f"beam ends:   Revit {stands:<8} {verdict:<14} {n}")
    print("beam ends: the beams the rule gives no bounds, by what they name (columns named, held at the low/high end):")
    for (stands, named), n in sorted(uncut.items(), key=lambda item: (item[0][0], -item[1])):
        print(f"beam ends:   Revit {stands:<8} {named:<34} {n}")
    if shortfalls:
        print(f"beam ends: the {len(shortfalls)} beams Revit makes shorter than the record box, by the kind of element their list names:")
        for kind in KINDS:
            print(
                f"beam ends:   {kind:<7} names {shortened[(kind, 'names')]}, holds an end {shortened[(kind, 'holds an end')]},"
                f" gives bounds {shortened[(kind, 'gives bounds')]}"
                f" (exact {shortened[(kind, 'exact')]}, cut too far {shortened[(kind, 'cut too far')]},"
                f" cut too little {shortened[(kind, 'cut too little')]})"
            )
    print("beam ends: the beams Revit leaves at the record box's length or makes longer, cut by a kind of element (cut where Revit does not):")
    for kind in KINDS:
        print(f"beam ends:   {kind:<7} same {spared[(kind, 'same')]}, longer {spared[(kind, 'longer')]}")
    if shortfalls:
        mm = sorted(value * 304.8 for value in shortfalls)
        print(
            f"beam ends: Revit's beam is shorter than the record box by a median {statistics.median(mm):.0f} mm"
            f" (quartiles {mm[len(mm) // 4]:.0f} and {mm[(3 * len(mm)) // 4]:.0f}, longest {mm[-1]:.0f}) on {len(mm)} beams"
        )
    print_ends(model, stands_by_tag, factor, beams)
    if "--list" in sys.argv:
        for tag, f, record, theirs, trimmed, stands in sorted(rows, key=lambda row: (len(row[0]), row[0])):
            shown = "-" if trimmed is None else f"{trimmed:.3f}"
            faced = " ".join(cut_by(f, kind) for kind in KINDS)
            print(
                f"beam {tag} record {record:.3f} Revit {theirs:.3f} trimmed {shown} ({stands}) named {f['named']}"
                f" held {f['held_low']}/{f['held_high']} cut by {faced}"
            )
    return 0


if __name__ == "__main__":
    sys.exit(main())
