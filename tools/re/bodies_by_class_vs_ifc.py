#!/usr/bin/env python3
"""How many elements have Revit's own body, class by class: every element that
Revit's IFC export of a model gives a body, against rvt-rs's export of it.

Research tool, counts only. The other body scorers each read one kind of body or
one rule; this one reads them all alike, so that what is left to do can be put in
order. For every element with a body in Revit's export (`IfcElement`, matched by
Tag; a stair, ramp or curtain wall by its parts) it meshes both bodies, in Revit's
internal feet, and says:

- `right`: the two bodies' boxes agree within 0.002 ft on every side, and their
  volumes and their surfaces' areas within 0.1%;
- `split`: their boxes and volumes agree so, and their areas do once the faces that
  the pieces of a body share are left out: Revit writes each layer of a wall, floor
  or ceiling as a solid of its own, and rvt-rs one solid for them all;
- `corner`: a wall that Revit's export draws in one piece, as a Coordination View does,
  and whose layers end apart here, each at its own place at a corner. Its width, base and
  top are Revit's, and its volume is off by no more than those ends make. Which ends are
  right can't be told from such an export;
- `close`: within 0.02 ft and 1%;
- `wrong`: none of these;
- `none`: rvt-rs writes no body for it.

IfcOpenShell cuts a circle into flat sides, and into another number of them than the four
arcs that Revit writes for one, which alone is more than 0.1%. So a pair that isn't `right`
and is drawn with true curves in both exports (`true_curves.py`) is judged with both cut
finely, as the other body scorers do (#1355).

A body that is not closed has no volume to compare; its box and area decide. Two
bodies that agree in box, volume and area can still differ, a notch moved along a
side for one, so `right` is what these three can show and no more.

`off` is the sum of the differences in volume over the volume of Revit's bodies,
which a few large errors dominate. `extra` counts the elements rvt-rs writes a body
for and Revit's export does not.

After the table comes every element that is not `right`, a line each, by class and
the largest difference in volume first: its verdict, how far apart the two boxes are
(feet), and both volumes (cubic feet) and areas (square feet), rvt-rs's first. Two
runs of the scorer, each side's of a Measure run for one, then say what a change did
to each element:

    python3 tools/re/bodies_by_class_vs_ifc.py --changes before.txt after.txt

prints, class by class, how many went from one verdict to another, and of those that
are not right after it how many came nearer in volume and box, went further off, or
did both.

The last lines say how far off the `close` and `wrong` bodies are: class by class, how many
have a surface that is nowhere further than 1 mm, 5 mm or 5 cm from Revit's, and how many a
further one (`surface_distance.py`). Volume and area say less of those: a pipe drawn with other
facets misses the 0.1%, and a hollow part whose inner faces Revit's export winds both ways has
no volume to compare.

Usage:
    python3 tools/re/bodies_by_class_vs_ifc.py rvt-rs.ifc revit.ifc
"""

import collections
import math
import os
import sys

import ifcopenshell
import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from ifc_common import ITEM_FAILURES, body_leaves, report_lost_items, site_frame  # noqa: E402
from mesh_bodies_vs_ifc import meshes, volume  # noqa: E402
from surface_distance import likeness, surfaces_apart  # noqa: E402
from true_curves import is_true_curve_body  # noqa: E402

# Two pairs of bodies are the same pair in two places where no length in them is further off than this.
ALIKE_FT = 1e-4
RIGHT_FT, RIGHT_SHARE = 2e-3, 1e-3
CLOSE_FT, CLOSE_SHARE = 2e-2, 1e-2
# How far the direction may turn from one side of a finely cut circle to the next, radians: some
# 120 sides, which leave out 0.05% of it.
FINE_ANGLE = 0.1
# How near two planes are one: their unit normals, and their offsets in feet.
SAME_PLANE = 1e-3
# How far a layer may end from where Revit's one piece does, at a corner: in thicknesses of
# the wall, and at least how far, feet.
CORNER_THICKNESSES, CORNER_FT = 2.0, 1.0
VERDICTS = ("right", "split", "corner", "close", "wrong", "none", "extra")
# How many bodies are meshed and held at once. All of the BIM4LCA housing's, held at
# once, took up to 15 GB, and beside the other scorers more than a runner has (Measure
# run 50959011358).
BATCH = 64
MM_PER_FT = 304.8
# The distances that the surfaces of two bodies are sorted by, millimetres.
APART_MM = (1, 5, 50)


def bodies(path, tags=None):
    """The Tag, class and triangles of each body an export holds, or of those with the
    Tags named, meshed BATCH at a time and none of them kept."""
    model = ifcopenshell.open(path)
    if tags is None:
        elements = (e for e in model.by_type("IfcElement") if not e.is_a("IfcOpeningElement"))
        tags = {element.Tag for element in elements if element.Tag}
    tags = sorted(tags)
    batches = math.ceil(len(tags) / BATCH)
    parts = []
    # By instance id, which the other export's instances share.
    ITEM_FAILURES.clear()
    for first in range(batches):
        # Every so many Tags: the heavy bodies of one family follow one another.
        batch = meshes(path, tags=set(tags[first::batches]), model=model, parts_read=parts)
        for tag, (kind, _, triangles) in batch.items():
            yield tag, kind, triangles
    report_lost_items(f"meshes {os.path.basename(path)}", parts)


def measures(triangles):
    """A body's lowest and highest corner, its volume and its surface's area."""
    points = triangles.reshape(-1, 3)
    normals = np.cross(triangles[:, 1] - triangles[:, 0], triangles[:, 2] - triangles[:, 0])
    area = float(np.linalg.norm(normals, axis=1).sum()) / 2
    return points.min(axis=0), points.max(axis=0), abs(float(volume(triangles))), area


def box_off(ours, revit):
    """How far apart two bodies' boxes are, feet: the most any side is off."""
    return max(float(abs(a - b).max()) for a, b in zip(ours[:2], revit[:2]))


def same_box_and_volume(ours, revit):
    return box_off(ours, revit) <= RIGHT_FT and apart(ours[2], revit[2]) <= RIGHT_SHARE


def verdict(ours, revit, split):
    """`right`, `split`, `close` or `wrong` for two bodies, by their measures. `split`
    says that their areas agree without the faces their pieces share."""
    if same_box_and_volume(ours, revit):
        if apart(ours[3], revit[3]) <= RIGHT_SHARE:
            return "right"
        if split:
            return "split"
    share = max(apart(ours[2], revit[2]), apart(ours[3], revit[3]))
    return "close" if box_off(ours, revit) <= CLOSE_FT and share <= CLOSE_SHARE else "wrong"


def word_for(pair, ours, revit):
    """The verdict on two bodies by their measures and, where only their areas are apart, by
    their triangles."""
    if same_box_and_volume(*pair) and verdict(*pair, False) != "right":
        middle = (pair[1][0] + pair[1][1]) / 2
        split = apart(outer_area(ours - middle), outer_area(revit - middle)) <= RIGHT_SHARE
        return verdict(*pair, split)
    return verdict(*pair, False)


def drawn_with_curves(model, tags):
    """Of these Tags, those whose body is made of true curves."""
    found = {}
    for element in model.by_type("IfcElement"):
        if element.Tag in tags and not element.is_a("IfcOpeningElement"):
            found[element.Tag] = found.get(element.Tag, True) and is_true_curve_body(element)
    return {tag for tag, curved in found.items() if curved}


def judged_as_curves(our_path, their_path, tags):
    """Each of these Tags that both exports draw with true curves: the word for the pair and its
    measures, with both cut finely."""
    models = [(path, ifcopenshell.open(path)) for path in (our_path, their_path)]
    for _, model in models:
        tags = drawn_with_curves(model, tags)
    settings = ifcopenshell.geom.settings()
    settings.set("use-world-coords", True)
    settings.set("mesher-angular-deflection", FINE_ANGLE)
    tags = sorted(tags)
    for first in range(0, len(tags), BATCH):
        sides = []
        for path, model in models:
            ITEM_FAILURES.clear()
            batch = set(tags[first : first + BATCH])
            sides.append(meshes(path, tags=batch, model=model, settings=settings, parts_read=[]))
        for tag in sorted(sides[0].keys() & sides[1].keys()):
            ours, revit = (side[tag][2] for side in sides)
            pair = measures(ours), measures(revit)
            yield tag, word_for(pair, ours, revit), pair


class Kept:
    """The triangles of each body, as files in `folder`, or held where there is none."""

    def __init__(self, folder):
        self.folder, self.of, self.files = folder, {}, 0
        if folder:
            os.makedirs(folder, exist_ok=True)

    def keep(self, tag, triangles):
        if self.folder:
            path = os.path.join(self.folder, f"body {self.files}.npy")
            self.files += 1
            np.save(path, triangles)
            triangles = path
        self.of[tag] = triangles

    def take(self, tag):
        triangles = self.of.pop(tag)
        if self.folder:
            path, triangles = triangles, np.load(triangles)
            os.remove(path)
        return triangles


def read(our_path, their_path):
    """Both exports' bodies, Tag to class and measures, the word for each pair, and how far
    apart the two of one that is `close` or `wrong` are at most, millimetres. IfcOpenShell
    takes half a minute for some of Revit's bodies, so each is meshed once, and all there is
    to say of a pair is said while it's here."""
    # Each call to `meshes` would read the whole of the cache the scorers beside this
    # one share, and hold it. The folder it's in goes when they're done.
    kept = Kept(os.environ.pop("RVT_MESH_CACHE", None))
    ours, revit, words, far, known = {}, {}, {}, {}, {}
    for tag, kind, triangles in bodies(our_path):
        ours[tag] = (kind, measures(triangles))
        kept.keep(tag, triangles)
    for tag, kind, triangles in bodies(their_path):
        revit[tag] = (kind, measures(triangles))
        if tag not in ours:
            continue
        pair = ours[tag][1], revit[tag][1]
        words[tag] = verdict(*pair, False)
        if words[tag] == "right":
            continue
        mine = kept.take(tag)
        words[tag] = word_for(pair, mine, triangles)
        if words[tag] != "split":
            far[tag] = distance(mine, triangles, known)
    return ours, revit, words, far


def distance(ours, revit, known):
    """How far apart two bodies are at most, millimetres. Most of a building's windows are one
    window in many places: `known` holds each that has been measured."""
    alike = likeness(ours, revit)
    seen = known.setdefault(len(alike), [])
    far = next((far for other, far in seen if np.abs(alike - other).max() < ALIKE_FT), None)
    if far is None:
        far = surfaces_apart(ours, revit, [pieced(body) for body in (ours, revit)]) * MM_PER_FT
        seen.append((alike, far))
    return far


def cornered(our_path, their_path, tags):
    """Of the walls with these Tags, those that are a `corner`."""
    walls = ifcopenshell.open(their_path).by_type("IfcWall") if tags else ()
    tags = {wall.Tag for wall in walls if wall.Tag in tags and len(body_leaves(wall)) == 1}
    if not tags:
        return set()
    theirs = {tag: triangles for tag, _, triangles in bodies(their_path, tags)}
    model = ifcopenshell.open(our_path)
    frame = site_frame(model)
    settings = ifcopenshell.geom.settings()
    settings.set("use-world-coords", True)
    found = set()
    for wall in model.by_type("IfcWall"):
        if wall.Tag not in theirs or len(body_leaves(wall)) < 2:
            continue
        shape = ifcopenshell.geom.create_shape(settings, wall)
        corners = frame(np.array(shape.geometry.verts).reshape(-1, 3))
        triangles = corners[np.array(shape.geometry.faces).reshape(-1, 3)]
        if is_corner(triangles, np.array(shape.geometry.item_ids), theirs[wall.Tag]):
            found.add(wall.Tag)
    return found


def is_corner(ours, items, revit):
    """Whether a wall's layers end apart, and that alone sets it apart from Revit's one
    piece. `items` names the piece that each of its triangles is of."""
    across = side_direction(revit)
    axes = np.array([[-across[1], across[0], 0], [across[0], across[1], 0], [0, 0, 1]])

    def span(triangles):
        turned = triangles.reshape(-1, 3) @ axes.T
        return turned.min(axis=0), turned.max(axis=0)

    (low, high), (their_low, their_high) = span(ours), span(revit)
    if max(np.abs(low - their_low)[1:].max(), np.abs(high - their_high)[1:].max()) > RIGHT_FT:
        return False
    # Each depth in the wall, which can be drawn in several pieces, with its two ends.
    depths = {}
    for item in np.unique(items):
        first, last = span(ours[items == item])
        key = round(first[1] / RIGHT_FT), round(last[1] / RIGHT_FT)
        start, end = depths.get(key, (first[0], last[0]))
        depths[key] = min(start, first[0]), max(end, last[0])
    starts, ends = np.array(list(depths.values())).T
    if max(np.ptp(starts), np.ptp(ends)) <= RIGHT_FT:
        return False
    off = np.column_stack([np.abs(starts - their_low[0]), np.abs(ends - their_high[0])])
    if off.max() > max(CORNER_THICKNESSES * (high[1] - low[1]), CORNER_FT):
        return False
    thick = np.array([(last - first) * RIGHT_FT for first, last in depths])
    made = float((thick * off.sum(axis=1)).sum() * (high[2] - low[2]))
    sizes = [abs(float(volume(triangles))) for triangles in (ours, revit)]
    return abs(sizes[0] - sizes[1]) <= made + RIGHT_SHARE * sizes[1]


def side_direction(triangles):
    """The plan direction across a wall: the way most of its upright faces look."""
    normals = np.cross(triangles[:, 1] - triangles[:, 0], triangles[:, 2] - triangles[:, 0])
    length = np.linalg.norm(normals, axis=1)
    upright = np.abs(normals[:, 2]) <= SAME_PLANE * length
    turn = np.round(np.arctan2(normals[upright, 1], normals[upright, 0]) / SAME_PLANE)
    turns, which = np.unique(turn % round(math.pi / SAME_PLANE), return_inverse=True)
    most = np.argmax(np.bincount(which.ravel(), weights=length[upright]))
    kept = normals[upright][which.ravel() == most]
    way = kept[np.argmax(np.linalg.norm(kept, axis=1))][:2]
    return way / np.linalg.norm(way)


def pieced(triangles):
    """Whether some of a body's faces lie between two of its pieces."""
    area = measures(triangles)[3]
    centre = triangles.reshape(-1, 3).mean(axis=0)
    return apart(outer_area(triangles - centre), area) > RIGHT_SHARE


def apart(a, b):
    """The difference of two sizes as a share of the larger."""
    return abs(a - b) / max(a, b) if max(a, b) > 1e-9 else 0.0


def outer_area(triangles):
    """The area of a body's surface without the faces its pieces share: on each
    plane, what faces one way less what faces the other."""
    corner = triangles[:, 0]
    normals = np.cross(triangles[:, 1] - corner, triangles[:, 2] - corner)
    length = np.linalg.norm(normals, axis=1)
    kept = length > 1e-12
    unit = normals[kept] / length[kept, None]
    leading = np.argmax(np.abs(unit) > SAME_PLANE, axis=1)
    way = np.sign(unit[np.arange(len(unit)), leading])
    unit = unit * way[:, None]
    offset = np.einsum("ij,ij->i", unit, corner[kept])
    planes = np.round(np.column_stack([unit, offset]) / SAME_PLANE).astype(np.int64)
    _, plane = np.unique(planes, axis=0, return_inverse=True)
    return float(np.abs(np.bincount(plane.ravel(), weights=way * length[kept] / 2)).sum())


def main():
    if len(sys.argv) == 4 and sys.argv[1] == "--changes":
        return changes(read_list(sys.argv[2]), read_list(sys.argv[3]))
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    ours, revit, words, apart_ = read(sys.argv[1], sys.argv[2])
    unlike = {tag for tag, word in words.items() if word in ("close", "wrong")}
    for tag, word, pair in judged_as_curves(sys.argv[1], sys.argv[2], unlike):
        words[tag] = word
        ours[tag], revit[tag] = (ours[tag][0], pair[0]), (revit[tag][0], pair[1])
        if word not in ("close", "wrong"):
            del apart_[tag]
    unlike = {
        tag
        for tag, word in words.items()
        if word in ("close", "wrong") and revit[tag][0].startswith("IfcWall")
    }
    for tag in cornered(sys.argv[1], sys.argv[2], unlike):
        words[tag] = "corner"
    counts = collections.defaultdict(collections.Counter)
    held, off = collections.Counter(), collections.Counter()
    listed = []
    for tag, (kind, theirs) in revit.items():
        held[kind] += theirs[2]
        if tag not in ours:
            counts[kind]["none"] += 1
            off[kind] += theirs[2]
            listed.append((kind, theirs[2], "none", tag, 0.0, (0.0, theirs[2]), (0.0, theirs[3])))
            continue
        mine = ours[tag][1]
        word = words[tag]
        counts[kind][word] += 1
        difference = abs(mine[2] - theirs[2])
        off[kind] += difference
        if word != "right":
            listed.append((kind, difference, word, tag, box_off(mine, theirs), (mine[2], theirs[2]), (mine[3], theirs[3])))
    for tag, (kind, mine) in ours.items():
        if tag not in revit:
            counts[kind]["extra"] += 1
            listed.append((kind, mine[2], "extra", tag, 0.0, (mine[2], 0.0), (mine[3], 0.0)))
    print(f"{'class':<28}{'Revit':>8}{'right':>8}{'':>8}" + "".join(f"{v:>8}" for v in VERDICTS[1:]) + f"{'off':>9}")
    total = collections.Counter()
    for kind in sorted(counts, key=lambda k: (-sum(counts[k][v] for v in VERDICTS[:-1]), k)):
        total.update(counts[kind])
        row(kind, counts[kind], held[kind], off[kind])
    row("total", total, sum(held.values()), sum(off.values()))
    for kind, _, word, tag, box, volumes, areas in sorted(listed, key=lambda x: (x[0], -x[1], x[3])):
        print(
            f"{word} {kind} {tag} box {box:.3f} volume {volumes[0]:.3f} {volumes[1]:.3f}"
            f" area {areas[0]:.3f} {areas[1]:.3f}"
        )
    heads = [*(f"{bound} mm" for bound in APART_MM), "further"]
    sorted_ = collections.defaultdict(collections.Counter)
    for tag, far in apart_.items():
        if words[tag] == "corner":
            continue
        head = next((head for head, bound in zip(heads, APART_MM) if far <= bound), heads[-1])
        sorted_[revit[tag][0]][head] += 1
    sorted_["total"] = sum(sorted_.values(), collections.Counter())
    for kind in sorted(sorted_, key=lambda k: (k == "total", -sum(sorted_[k].values()), k)):
        counts_ = ", ".join(f"{head} {sorted_[kind][head]}" for head in heads)
        print(f"surfaces apart: {kind} {sum(sorted_[kind].values())}: {counts_}")


def read_list(path):
    """Each element a run lists, by class and Tag: its verdict, how far its box is
    off, and the difference in volume."""
    found = {}
    for line in open(path, encoding="utf-8"):
        words = line.split()
        if len(words) == 11 and words[0] in VERDICTS[1:] and words[3] == "box":
            found[words[1], words[2]] = (words[0], float(words[4]), abs(float(words[6]) - float(words[7])))
    return found


def changes(before, after):
    """What a change did to each element, from the two runs' lists. An element that
    only one lists is right in the other, or not in it."""
    moves = collections.Counter()
    for key in before.keys() | after.keys():
        was, now = before.get(key), after.get(key)
        if was == now:
            continue
        if was is None or now is None or was[0] != now[0]:
            moves[key[0], f"{was[0] if was else 'right'} -> {now[0] if now else 'right'}"] += 1
        if was and now and now[0] in ("close", "wrong") and was[0] in ("close", "wrong"):
            nearer = now[1] < was[1] - RIGHT_FT or now[2] < was[2] - 1e-3
            further = now[1] > was[1] + RIGHT_FT or now[2] > was[2] + 1e-3
            word = "nearer in one, further in the other" if nearer and further else "nearer" if nearer else "further" if further else "alike"
            moves[key[0], f"still not right, {word}"] += 1
    for (kind, move), count in sorted(moves.items()):
        print(f"{kind:<28}{count:>7}  {move}")
    if not moves:
        print("no element changed")


def row(name, count, held, off):
    bodies = sum(count[v] for v in VERDICTS[:-1])
    share = f"{100 * count['right'] / bodies:.1f}%" if bodies else "-"
    apart = f"{100 * off / held:.2f}%" if held > 1e-9 else "-"
    print(f"{name:<28}{bodies:>8}{count['right']:>8}{share:>8}" + "".join(f"{count[v]:>8}" for v in VERDICTS[1:]) + f"{apart:>9}")


if __name__ == "__main__":
    main()
