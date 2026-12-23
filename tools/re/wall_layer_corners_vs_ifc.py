#!/usr/bin/env python3
"""Where each layer of a wall ends at a corner, against Revit's body (RE-521).

Research tool for `reports/element-framing/RE-521-layered-corners.md`. Its input
is the JSON-lines output of `probes/examples/probe_re521_layer_corners.rs`: each
wall's centreline, exterior side, layers and core, its join at each end as
rvt-rs reads it (RE-70) and as its native record lists it.

Every layered wall's end is measured in Revit's body: along the middle of each
layer, at five heights of the range the wall shares with the walls it meets
there, and at one height above and one below that range where the wall goes on.
A slab, a beam or an opening near the end may cut the wall further at some of
them. So an end is right where it is the expected one at every height, `cut`
where it is at one height or more and shorter at the others, and wrong
otherwise. The expected end is the rule of
`element_record_wall_joins::layer_reaches`, computed here from the same data:

- at a square corner of two walls, the layers pair up by function, outer
  shell with outer shell, core with core and inner shell with inner shell; a
  layer of the wall that runs through reaches the outer edge of its partner, and
  one of the wall that stops, its inner edge. Where no function pairs up the stronger comes
  first from the outside in, but in the outer shells the softer finish does. A wall of one
  layer is all core (RE-562);
- the wall that runs through is the one the record's own join lists first;
- where the record's step at that end leaves a wall out or, at a corner, joins the body of
  a strong one, the end is read by height (RE-556, `element_record_wall_joins::left_out_ends`): layer by
  layer where one layered wall makes a corner with this one and no strong wall stands,
  elsewhere flat at the near face of the first wall across it that the list has before it
  or, where none of those stands and a wall is left out, of the strong ones, and at the
  joint where only one that continues it stands;
- where three walls or more meet end to end and the step does neither, the end is read by
  height too (RE-565): of the walls that stand at a height the first two in the list end as if
  they were alone, and a later one stops flat at the face of the earlier ones across it, or each
  of its layers at the face of the one on its side where those differ;
- curtain walls have no part in a join (RE-562);
- where a wall that continues this one across the joint is listed before the
  walls that cross it, this one ends flat at the joint;
- where the record joins the two at a mitre, each layer ends on the line from the
  outer corner to the inner one (RE-556);
- a wall whose line ends beside the corner takes no part in it, where it has one layer or
  is listed after the two (RE-556). A layered one that is listed before them does, and
  the end is left alone. So is an end that such a wall, square to it, meets over more of its
  height than the other does, and only where the other doesn't (RE-562).

Prints, for each kind of end, how many there are, on how many the rule is right,
cut or wrong and how many it leaves alone, and on how many rvt-rs's own export is
Revit's at every height; then whether the ends that go on above or below the other wall are flat
there; then the ends the rule misses.

Usage:

    python3 tools/re/wall_layer_corners_vs_ifc.py <probe output> <revit.ifc> [<rvt-rs.ifc>]

Without the third argument, `model.ifc` beside the probe output is used if a
Measure run kept it there. Needs IfcOpenShell and numpy.
"""

import collections
import json
import math
import os
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from mesh_bodies_vs_ifc import meshes  # noqa: E402

TOLERANCE_FT = 0.002
SAME_POINT_FT = 1e-3
SQUARE = 1e-6
SHELL_FT = 1e-6
HEIGHT_FT = 1e-3
HEIGHTS = (0.09, 0.31, 0.52, 0.73, 0.94)
LOW_FT = 0.2
LISTED = 40


def dot(a, b):
    return a[0] * b[0] + a[1] * b[1]


def unit(v):
    length = math.hypot(*v)
    return (v[0] / length, v[1] / length)


def near(a, b, within=SAME_POINT_FT):
    return math.hypot(a[0] - b[0], a[1] - b[1]) <= within


def order(ours, theirs, a, b, first, outside):
    """The layers `a` of one wall and `b` of the other, outside first, in the order the corner takes them:
    (True, rank) for one of ours, (False, rank) for one of theirs. `outside`: whether they're the
    ones outside the walls' cores, where the softer finish is the outermost (RE-562)."""
    own, other = [(True, i) for i in a], [(False, i) for i in b]
    shared = {ours[i] for i in a} & {theirs[i] for i in b}
    if not shared:
        best_own = min((ours[i] for i in a), default=math.inf)
        best_other = min((theirs[i] for i in b), default=math.inf)
        own_first = not b or bool(a) and (best_own < best_other) != outside
        return own + other if own_first else other + own
    function = min(shared)

    def last_run(layers, functions):
        end = max(k for k, i in enumerate(layers) if functions[i] == function) + 1
        start = end - 1
        while start and functions[layers[start - 1]] == function:
            start -= 1
        return start, end

    (start_a, end_a), (start_b, end_b) = last_run(a, ours), last_run(b, theirs)
    pairs = min(end_a - start_a, end_b - start_b)

    def shares(tagged, start, end):
        over = end - start - pairs
        return [tagged[start : start + over + 1]] + [[x] for x in tagged[start + over + 1 : end]]

    middle = []
    for x, y in zip(shares(own, start_a, end_a), shares(other, start_b, end_b)):
        middle += x + y if first else y + x
    return (
        order(ours, theirs, a[:start_a], b[:start_b], first, outside)
        + middle
        + order(ours, theirs, a[end_a:], b[end_b:], first, outside)
    )


def shells(row, exterior_first):
    """The ranks of a wall's layers in its outer shell, its core and its inner shell, outside first."""
    if not row["shells"]:
        return None
    widths = [width for width, _ in row["layers"]]
    outer, inner = row["shells"]
    if not exterior_first:
        widths.reverse()
        outer, inner = inner, outer

    def count(shell, layers):
        total, n = 0.0, 0
        while total < shell - SHELL_FT and n < len(layers):
            total += layers[n]
            n += 1
        return n if abs(total - shell) <= SHELL_FT else None

    lead, tail = count(outer, widths), count(inner, widths[::-1])
    if lead is None or tail is None or lead + tail > len(widths):
        return None
    ranks, core_end = list(range(len(widths))), len(widths) - tail
    return ranks[:lead], ranks[lead:core_end], ranks[core_end:]


def mitre_rule(wall, other, point):
    """How far past the joint the middle of each layer reaches where two walls of one thickness meet at a mitre."""
    if abs(wall["thickness"] - other["thickness"]) > SAME_POINT_FT:
        return None, "a mitre of two thicknesses"
    far = other["end"] if near(other["start"], point) else other["start"]
    outward = -1 if dot((far[0] - point[0], far[1] - point[1]), wall["exterior"]) > 0 else 1
    at, reaches = wall["thickness"] / 2, []
    for width, _ in wall["layers"]:
        reaches.append(outward * (at - width / 2))
        at -= width
    return reaches, None


def corner_rule(wall, other, point, into, through):
    """How far past the joint each layer reaches, exterior first, or None with the reason."""
    if len(wall["layers"]) < 2:
        return None, "a wall of one layer"
    if wall["tapered"] or other["tapered"]:
        return None, "a tapered wall"
    far = other["end"] if near(other["start"], point) else other["start"]
    other_on_exterior = dot((far[0] - point[0], far[1] - point[1]), wall["exterior"]) > 0
    other_outside_first = dot(other["exterior"], (-into[0], -into[1])) >= 0
    ours = [f for _, f in wall["layers"]][:: -1 if other_on_exterior else 1]
    partner_layers = other["layers"][:: 1 if other_outside_first else -1]
    theirs = [f for _, f in partner_layers]
    own, their = shells(wall, not other_on_exterior), shells(other, other_outside_first)
    if own is None or their is None:
        if ours != theirs:
            return None, "a type without a core"
        passed = [rank + (0 if through else 1) for rank in range(len(ours))]
    else:
        passed, before = [0] * len(ours), 0
        for at, (a, b) in enumerate(zip(own, their)):
            for mine, rank in order(ours, theirs, a, b, through, at == 0):
                if mine:
                    passed[rank] = before
                else:
                    before += 1
    bounds = [other["thickness"] / 2]
    for width, _ in partner_layers:
        bounds.append(bounds[-1] - width)
    reaches = [bounds[n] for n in passed]
    return (reaches[::-1] if other_on_exterior else reaches), None


def members(wall, point):
    """The walls the native record joins at `point`, in its order, each with the end it joins by."""
    if not wall["native"]:
        return None
    return wall["native"][0 if near(wall["native_start"], point) else 1]


def without_curtain_walls(own, joined, curtain):
    """The walls joined at an end of wall `own` without the curtain walls, which have no part in how the
    others end (RE-562). Where only the wall itself is left it's no join."""
    left = [member for member in joined or [] if member[0] not in curtain]
    return None if joined is None else left if any(i != own for i, _ in left) else []


def shared_height(wall, others):
    low = max([wall["box"][2]] + [other["box"][2] for other in others])
    high = min([wall["box"][5]] + [other["box"][5] for other in others])
    return low, high


def met_elsewhere(wall, other, third):
    """Whether `third` is square to the wall and stands beside more of its height than `other` does,
    and only where `other` doesn't, so that it decides most of the end (RE-562)."""
    def shared(a, b):
        return min(a["box"][5], b["box"][5]) - max(a["box"][2], b["box"][2])

    ours, theirs = (unit((row["end"][0] - row["start"][0], row["end"][1] - row["start"][1])) for row in (wall, third))
    return abs(dot(ours, theirs)) <= SQUARE and shared(third, wall) > shared(other, wall) and shared(third, other) <= HEIGHT_FT


def read_end(rows, wall, slot):
    """The kind of end, the rule's reaches (or None and why) and the walls it meets."""
    point, far = (wall["start"], wall["end"])[:: 1 if slot == 0 else -1]
    into = unit((far[0] - point[0], far[1] - point[1]))
    listed = members(wall, point)
    if not listed:
        return "no wall joined", None, None, []
    live = []
    for other_id, end in listed:
        if other_id == wall["id"]:
            live.append((None, end))
            continue
        other = rows.get(other_id)
        if other is None or not other["box"]:
            return "joined to a wall without a line", None, None, []
        low, high = shared_height(wall, [other])
        if high - low > HEIGHT_FT:
            live.append((other, end))
    # A wall whose own line ends beside the corner takes no part in it, where two walls
    # end at it and it has one layer or is listed after them.
    at_corner, joined_first = [], False
    for other, end in live:
        if other is None or end > 1 or near(other["start"] if end == 0 else other["end"], point):
            at_corner.append((other, end))
        elif len(other["layers"]) > 1 and len(at_corner) < 2:
            joined_first = True
    if len(at_corner) == 2 and any(other is None for other, _ in at_corner) and not joined_first:
        kept = next(other for other, _ in at_corner if other is not None)
        beside = [other for other, end in live if other is not None and end <= 1 and other is not kept]
        if any(met_elsewhere(wall, kept, other) for other in beside):
            return "meets another wall over most of its height", None, None, [kept]
        live = at_corner
    others = [other for other, _ in live if other is not None]
    if not others:
        return "no wall joined at its height", None, None, []
    if len(others) == len(live) or any(end > 1 for other, end in live if other is not None):
        return "meets another wall's middle", None, None, others

    def runs(other):
        joint, beyond = (other["start"], other["end"])[:: 1 if near(other["start"], point) else -1]
        if not near(joint, point):
            return None
        return dot(into, unit((beyond[0] - joint[0], beyond[1] - joint[1])))

    itself = next(i for i, (other, _) in enumerate(live) if other is None)
    if len(others) == 1:
        other = others[0]
        along = runs(other)
        if along is None or abs(along) > SQUARE:
            return "corner of two walls, not square", None, None, others
        start_first = near(wall["native_start"], point)
        kinds = wall.get("join_types") or [None, None]
        if kinds[0 if start_first else 1] == 1:
            reaches, why = mitre_rule(wall, other, point)
            return "corner of two walls at a mitre", reaches, why, others
        through = itself == 0
        reaches, why = corner_rule(wall, other, point, into, through)
        left_out = wall["omitted"] and wall["omitted"][0 if start_first else 1]
        if left_out and not through and reaches and not wall["roof_joined"]:
            near_face = -other["thickness"] / 2
            if any(abs(reach - near_face) <= SAME_POINT_FT for reach in reaches):
                reaches = [near_face] * len(reaches)
        alike = "alike" if wall["layers"] == other["layers"] or why is None and same_functions(
            wall, other, point, into
        ) else "not alike"
        taller = (
            wall["box"][2] < other["box"][2] - HEIGHT_FT or wall["box"][5] > other["box"][5] + HEIGHT_FT
        )
        kind = f"corner of two walls, layers {alike}, {'taller than' if taller else 'within'} the other"
        return kind, reaches, why, others
    along = [runs(other) if other is not None else 0.0 for other, _ in live]
    continues = [a is not None and a < -(1 - SQUARE) for a in along]
    crosses = [other is not None and a is not None and abs(a) <= SQUARE for a, (other, _) in zip(along, live)]
    first_cross = crosses.index(True) if True in crosses else None
    flush = (
        first_cross is not None
        and first_cross > itself
        and any(continues[:first_cross])
        and all(c or x or i == itself for i, (c, x) in enumerate(zip(continues, crosses)))
    )
    if flush:
        return "continued by another wall past a corner", [0.0] * len(wall["layers"]), None, others
    return "corner of three walls or more, other", None, None, others


def moved_to(other, point):
    """The wall as it is beside its place, with the end that's nearer to `point` on it."""
    ends = sorted((other["start"], other["end"]), key=lambda end: math.dist(end, point))
    far = (ends[1][0] - ends[0][0] + point[0], ends[1][1] - ends[0][1] + point[1])
    return {**other, "start": tuple(point), "end": far}


def own_heights(row):
    """A wall's base and top without the layers that its type lets go on below or above it (RE-564)."""
    base, top = row["box"][2], row["box"][5]
    (down, below), (up, above) = row.get("extended") or ((0.0, []), (0.0, []))
    count = len(row["layers"])
    return base - min(down if len(below) < count else 0.0, 0.0), top - max(up if len(above) < count else 0.0, 0.0)


def pass_unlike(wall, other):
    """Whether each of two walls goes on where the other doesn't and their layers differ, so that
    nothing says if the two are cleaned layer by layer (RE-565)."""
    below, above = (a - b for a, b in zip(own_heights(wall), own_heights(other)))
    ours, theirs = ([f for _, f in row["layers"]] for row in (wall, other))
    return min(below * above, abs(below) - HEIGHT_FT, abs(above) - HEIGHT_FT) > 0 and theirs not in (ours, ours[::-1])


def in_order(wall, here, own, point, into):
    """How far each layer reaches at a height where `here` stand too, at a joint of three walls or
    more whose step leaves none out, and where the end is flat next to it (RE-565); None where
    that isn't read."""
    count, before = len(wall["layers"]), [m for m in here if m[0] < own]
    if len(before) < 2:
        _, other, near_face, *_ = here[0]
        if near_face is None:
            return [0.0] * count, 0.0
        reaches, _ = corner_rule(wall, moved_to(other, point), point, into, not before)
        if reaches is None:
            return None
        reaches = [reach + near_face + other["thickness"] / 2 for reach in reaches]
        flat = near_face if before else near_face + other["thickness"]
        if pass_unlike(wall, other):
            reaches = [flat] * count
        return reaches, min(reaches) if before else max(reaches)
    # Where the earlier walls on its two sides have different faces, each layer stops at the one on its side.
    left_of = (-into[1], into[0])
    sides = ([], [])
    for _, other, face, *_ in before:
        if face is not None:
            near_end, far_end = sorted((other["start"], other["end"]), key=lambda end: math.dist(end, point))
            along = (far_end[0] - near_end[0], far_end[1] - near_end[1])
            sides[dot(along, left_of) < 0].append(face)
    if not any(sides) or any(max(faces) - min(faces) > SAME_POINT_FT for faces in sides if faces):
        return None
    left, right = (faces[0] if faces else other_faces[0] for faces, other_faces in (sides, sides[::-1]))
    if abs(left - right) <= SAME_POINT_FT:
        left = right = min(left, right)
    edge, reaches = wall["thickness"] / 2, []
    for width, _ in wall["layers"]:
        middle, edge = edge - width / 2, edge - width
        reaches.append(left if middle * dot(wall["exterior"], left_of) > 0 else right)
    return reaches, min(reaches)


def by_height(rows, curtain, wall, slot):
    """`(low, high, reaches)` for each stretch of the wall's height, or None and why, at an end
    whose step leaves a wall out or joins a strong one, or where three walls or more meet;
    `False` at any other end."""
    point, far = (wall["start"], wall["end"])[:: 1 if slot == 0 else -1]
    into = unit((far[0] - point[0], far[1] - point[1]))
    if not wall["native_start"]:
        return False, None
    own_end = 0 if near(wall["native_start"], point) else 1
    omitted, strong = (wall["omitted"] or [None, None])[own_end], (wall["strong"] or [[], []])[own_end]
    if (wall["join_types"] or [None, None])[own_end] != 0:
        return False, None
    every_wall = omitted is None and not strong
    listed = [(i, end) for i, end in members(wall, point) or [] if i not in curtain]
    if every_wall and any(i not in rows for i, _ in listed):
        return False, None
    if omitted is None and any(end > 1 for i, end in listed if i != wall["id"]):
        return False, None  # A strong wall alone changes no T joint.
    if wall["id"] not in [i for i, _ in listed]:
        return None, "no list of its walls"
    if any(i not in rows or not rows[i]["native_start"] or not rows[i]["box"] for i in [i for i, _ in listed] + strong):
        return None, "a wall without a line"

    def meets(other):
        """How far past the end the near face of a wall across it is, None of one that goes
        on from it; `False` at another angle or too far off."""
        along = unit((other["end"][0] - other["start"][0], other["end"][1] - other["start"][1]))
        cosine = abs(dot(into, along))
        if cosine >= 1 - SQUARE:
            return None
        past = dot((point[0] - other["start"][0], point[1] - other["start"][1]), into)
        if cosine > SQUARE or abs(past) > wall["thickness"] + other["thickness"]:
            return False
        return past - other["thickness"] / 2

    def beside(other):
        low, high = shared_height(wall, [other])
        return high - low > HEIGHT_FT

    own, met = [i for i, _ in listed].index(wall["id"]), []
    for index, (other_id, end) in enumerate(listed):
        other = rows[other_id]
        if index == own or not beside(other):
            continue
        near_face = meets(other)
        if near_face is False:
            return (False, None) if every_wall else (None, "a wall at another angle")
        joint = None if end > 1 else other["start"] if near(other["start"], other["native_start"]) == (end == 0) else other["end"]
        at_joint = end > 1 or near(joint, point)
        met.append((index, other, near_face, at_joint, end))
    if every_wall and len(met) < 2:
        return False, None
    strong = [(rows[i], meets(rows[i])) for i in strong if beside(rows[i])]
    if any(near_face is False for _, near_face in strong):
        return None, "a wall at another angle"
    # At a joint of three walls or more a layer that goes on past its wall is no wall standing there.
    reach = own_heights if every_wall else lambda row: (row["box"][2], row["box"][5])
    stands = lambda row, height: reach(row)[0] < height < reach(row)[1]
    base, top = reach(wall)
    limits = {base, top}
    for row in [other for _, other, *_ in met] + [other for other, _ in strong]:
        limits |= {z for z in reach(row) if base < z < top}
    limits, read, count = sorted(limits), [], len(wall["layers"])
    unsure = 0.0
    for low, high in zip(limits, limits[1:]):
        height = (low + high) / 2
        here = [m for m in met if stands(m[1], height)]
        if every_wall:
            end = in_order(wall, here, own, point, into) if here else (None, None)
            if end is None:
                return False, None
            if here and sum(m[0] < own for m in here) < 2 and here[0][2] is not None and pass_unlike(wall, here[0][1]):
                unsure += high - low
            read.append((low, high, *end))
            continue
        pair = [m for m in here if m[3]]
        first = [
            m for m in here if not m[3] and len(m[1]["layers"]) > 1 and sum(i < m[0] for i in [own] + [p[0] for p in pair]) < 2
        ]
        before = [m for m in here if m[0] < own and m[2] is not None]
        corner = len(pair) == 1 and not first and pair[0][2] is not None and pair[0][4] <= 1 and len(pair[0][1]["layers"]) > 1
        strong_here = [near_face for other, near_face in strong if stands(other, height)]
        # The strong walls are the ones it stops at only where the list has none.
        across = [near_face for near_face in strong_here if near_face is not None and omitted is not None]
        if corner and not strong_here:
            reaches, why = corner_rule(wall, pair[0][1], point, into, own < pair[0][0])
            if reaches is None:
                return None, why
            read.append((low, high, reaches, max(reaches) if own < pair[0][0] else min(reaches)))
        elif before:
            read.append((low, high, [before[0][2]] * count, before[0][2]))
        elif across:
            read.append((low, high, [min(across)] * count, min(across)))
        elif (here and here[0][2] is None) or (not here and strong_here and omitted is not None):
            read.append((low, high, [0.0] * count, 0.0))
        elif here:
            return None, "a wall that runs through another"
        else:
            read.append((low, high, None, None))
    if unsure > (top - base) / 2:
        return False, None
    if read:  # What goes on past the wall ends as it does just inside it.
        read[0] = (wall["box"][2], *read[0][1:])
        read[-1] = (read[-1][0], wall["box"][5], *read[-1][2:])
    out = []
    for index, (low, high, reaches, _) in enumerate(read):
        if reaches is None:
            below = [flat for *_, flat in read[:index] if flat is not None][-1:]
            above = [flat for *_, flat in read[index:] if flat is not None][:1]
            flats = below + above
            if not flats or abs(flats[0] - flats[-1]) > SAME_POINT_FT:
                return (False, None) if every_wall else (None, "no wall stands at some height")
            reaches = [flats[0]] * count
        out.append((low, high, reaches))
    return out, None


def same_functions(wall, other, point, into):
    far = other["end"] if near(other["start"], point) else other["start"]
    ours = [f for _, f in wall["layers"]]
    theirs = [f for _, f in other["layers"]]
    if dot((far[0] - point[0], far[1] - point[1]), wall["exterior"]) > 0:
        ours.reverse()
    if dot(other["exterior"], (-into[0], -into[1])) < 0:
        theirs.reverse()
    return ours == theirs


def measure(triangles, wall, slot, height):
    """How far past the end of its line each layer of a body reaches at one height."""
    low, high = triangles[:, :, 2].min(axis=1), triangles[:, :, 2].max(axis=1)
    cut = triangles[(low < height) & (high > height)]
    segments = []
    for triangle in cut:
        ends = []
        for i, j in ((0, 1), (1, 2), (2, 0)):
            a, b = triangle[i], triangle[j]
            if (a[2] < height) != (b[2] < height):
                ends.append(a[:2] + (height - a[2]) / (b[2] - a[2]) * (b[:2] - a[:2]))
        if len(ends) == 2:
            segments.append(ends)
    if not segments:
        return [None] * len(wall["layers"])
    segments = np.array(segments)
    point, far = (wall["start"], wall["end"])[:: 1 if slot == 0 else -1]
    into, across = np.array(unit((far[0] - point[0], far[1] - point[1]))), np.array(unit(wall["exterior"]))
    local = segments - np.array(point)
    along, off = local @ into, local @ across
    at, out = wall["thickness"] / 2, []
    for width, _ in wall["layers"]:
        middle = at - width / 2
        at -= width
        a, b = off[:, 0] - middle, off[:, 1] - middle
        crossed = (a < 0) != (b < 0)
        if not crossed.any():
            out.append(None)
            continue
        part = a[crossed] / (a[crossed] - b[crossed])
        where = along[crossed, 0] + part * (along[crossed, 1] - along[crossed, 0])
        out.append(float(-where.min()))
    return out


def agree(got, want):
    return all(g is not None and w is not None and abs(g - w) <= TOLERANCE_FT for g, w in zip(got, want))


def verdict(measured, want):
    """`right`, `cut` or `wrong`, from the reaches at each height."""
    return verdict_by_height(measured, [want] * len(measured))


def verdict_by_height(measured, wants):
    """The same, where the expected reaches change with height."""
    pairs = list(zip(measured, wants))
    if all(agree(got, want) for got, want in pairs):
        return "right"
    shorter = all(g is None or g <= w + TOLERANCE_FT for got, want in pairs for g, w in zip(got, want))
    return "cut" if shorter and any(agree(got, want) for got, want in pairs) else "wrong"


def main():
    args = sys.argv[1:]
    if len(args) not in (2, 3):
        raise SystemExit(__doc__)
    kept = os.path.join(os.path.dirname(os.path.abspath(args[0])), "model.ifc")
    model = args[2] if len(args) == 3 else kept if os.path.exists(kept) else None
    printed = [json.loads(line) for line in open(args[0]) if line.startswith("{")]
    curtain = {row["curtain"] for row in printed if "curtain" in row}
    rows = {row["id"]: row for row in printed if "id" in row}
    for row in rows.values():
        row["native"] = row["native"] and [without_curtain_walls(row["id"], end, curtain) for end in row["native"]]
    layered = {str(i) for i, row in rows.items() if len(row["layers"]) > 1 and row["box"]}
    revit = {tag: body[2] for tag, body in meshes(args[1], tags=layered).items()}
    ours = {tag: body[2] for tag, body in meshes(model, tags=layered).items()} if model else {}
    table, outside, missed = collections.defaultdict(collections.Counter), collections.Counter(), []
    for tag in sorted(layered & set(revit), key=int):
        wall = rows[int(tag)]
        for slot in (0, 1):
            stretches, why = by_height(rows, curtain, wall, slot)
            if stretches:
                heights = [low + (high - low) * part for low, high, _ in stretches for part in HEIGHTS if high - low > LOW_FT]
                wants = [reaches for low, high, reaches in stretches for _ in HEIGHTS if high - low > LOW_FT]
                got = [measure(revit[tag], wall, slot, height) for height in heights]
                start_first = near(wall["native_start"], (wall["start"], wall["end"])[slot])
                own_end = 0 if start_first else 1
                steps = (wall["omitted"] or [None, None])[own_end], (wall["strong"] or [[], []])[own_end]
                kind = "a wall left out" if any(steps) else "three walls or more"
                kind = f"{kind}, read by height, {'the same' if len(stretches) == 1 else 'changing'}"
                row = table[kind]
                row["ends"] += 1
                if tag in ours:
                    row["measured in rvt-rs's export"] += 1
                    row["rvt-rs is Revit's"] += all(
                        agree(g, m) for g, m in zip(got, (measure(ours[tag], wall, slot, h) for h in heights))
                    )
                state = verdict_by_height(got, wants)
                row[f"the rule is {state}"] += 1
                if state == "wrong":
                    at = next(i for i, (g, w) in enumerate(zip(got, wants)) if not agree(g, w))
                    missed.append((kind, tag, "-", wants[at], got[at]))
                continue
            kind, reaches, why, others = read_end(rows, wall, slot)
            low, high = shared_height(wall, others)
            if high - low <= HEIGHT_FT:
                continue
            heights = [low + (high - low) * part for part in HEIGHTS]
            got = [measure(revit[tag], wall, slot, height) for height in heights]
            row = table[kind]
            row["ends"] += 1
            if tag in ours:
                row["measured in rvt-rs's export"] += 1
                row["rvt-rs is Revit's"] += all(
                    agree(g, m) for g, m in zip(got, (measure(ours[tag], wall, slot, h) for h in heights))
                )
            if reaches is None:
                row["left alone"] += 1
                if why:
                    row[f"left alone: {why}"] += 1
                continue
            state = verdict(got, reaches)
            row[f"the rule is {state}"] += 1
            if state == "wrong":
                missed.append((kind, tag, others[0]["id"], reaches, got[2]))
            box, further = wall["box"], []
            if low - box[2] > 0.1:
                further.append(("below", box[2] + 0.4 * (low - box[2])))
            if box[5] - high > 0.1:
                further.append(("above", high + 0.6 * (box[5] - high)))
            for where, height in further:
                there = measure(revit[tag], wall, slot, height)
                flat = all(t is not None for t in there) and max(there) - min(there) <= TOLERANCE_FT
                outside[(where, "gone" if None in there else "flat" if flat else "layer by layer")] += 1
    print("layered walls' ends, by what meets them there:")
    print(f"  {'ends':>6} {'rule right':>10} {'cut':>6} {'wrong':>6} {'left alone':>10} {'rvt-rs right':>12}  kind")
    for kind, row in sorted(table.items(), key=lambda item: -item[1]["ends"]):
        own = row["rvt-rs is Revit's"] if row["measured in rvt-rs's export"] else "-"
        states = " ".join(f"{row['the rule is ' + state]:>{wide}}" for state, wide in (("right", 10), ("cut", 6), ("wrong", 6)))
        print(f"  {row['ends']:>6} {states} {row['left alone']:>10} {own:>12}  {kind}")
        for key, count in sorted(row.items()):
            if key.startswith("left alone: "):
                print(f"  {'':>6} {'':>10} {'':>6} {'':>6} {count:>10} {'':>12}    {key[12:]}")
    if outside:
        print("ends the rule reads, above or below the walls they meet, in Revit's body:")
        for (where, state), count in sorted(outside.items()):
            print(f"  {count:>6}  {where}, {state}")
    if missed:
        print(f"ends the rule misses ({len(missed)}), the wall, the wall it meets, the rule and Revit's body half way up:")
        for kind, tag, other, want, got in missed[:LISTED]:
            shown = ["-" if g is None else f"{g:.4f}" for g in got]
            print(f"  {tag} at {other}: {' '.join(f'{w:.4f}' for w in want)} | {' '.join(shown)} | {kind}")


if __name__ == "__main__":
    main()
