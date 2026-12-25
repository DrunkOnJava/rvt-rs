"""How far apart two bodies' surfaces are at most.

It takes points all over the one body's surface and finds how far each is from the nearest
point of the other's, then the other way round. The farthest of them all is the answer: no
point of either surface, of those taken, is further than that from the other.

Two exports can cut a round pipe into facets of their own, which sets the surfaces apart by
what the coarser facets leave out, a few millimetres. A face between two pieces of one body,
as between a wall's layers, isn't part of its surface, so no point is taken there.
"""

import numpy as np

# The points on a face lie about this far apart, feet, and a body gets no more than this many
# beside its corners, of which it gets no more than as many again.
SPACING_FT, MOST_POINTS = 0.25, 800
# How far to either side of a face to look for the inside of the body, feet.
BESIDE_FT = 5e-3
# How many pairs of a point and a triangle are looked at in one step.
PAIRS = 2_000_000


def crossed(triangles):
    """Each triangle's normal, as long as twice its area."""
    return np.cross(triangles[:, 1] - triangles[:, 0], triangles[:, 2] - triangles[:, 0])


def points_on(triangles):
    """Points on the triangles, and the unit normal where each lies: the corners, and points
    spread over each face by its area, the same ones in every run."""
    across = crossed(triangles)
    twice = np.linalg.norm(across, axis=1)
    kept = twice > 1e-9
    triangles, across, twice = triangles[kept], across[kept], twice[kept]
    if not len(triangles):
        return np.empty((0, 3)), np.empty((0, 3))
    unit = across / twice[:, None]
    # Whole numbers of points that add up to the total, so that small faces share some.
    total = min(MOST_POINTS, int(np.ceil(twice.sum() / 2 / SPACING_FT**2)))
    upto = np.floor(np.cumsum(twice) / twice.sum() * total + 0.5).astype(int)
    face = np.repeat(np.arange(len(triangles)), np.diff(upto, prepend=0))
    step = np.arange(len(face))
    u, v = (0.5 + step * 0.7548776662466927) % 1, (0.5 + step * 0.5698402909980532) % 1
    u, v = np.where(u + v > 1, 1 - u, u), np.where(u + v > 1, 1 - v, v)
    a, b, c = triangles[face].transpose(1, 0, 2)
    inner = a + u[:, None] * (b - a) + v[:, None] * (c - a)
    _, first = np.unique(np.round(triangles.reshape(-1, 3), 4), axis=0, return_index=True)
    if len(first) > MOST_POINTS:
        first = np.sort(first)[np.linspace(0, len(first) - 1, MOST_POINTS).astype(int)]
    points = np.concatenate([triangles.reshape(-1, 3)[first], inner])
    return points, unit[np.concatenate([first // 3, face])]


def to_segments(points, start, side):
    """The square of each point's distance from its own segment."""
    off = points - start
    along = np.einsum("ij,ij->i", off, side) / np.maximum(np.einsum("ij,ij->i", side, side), 1e-30)
    off = off - np.clip(along, 0, 1)[:, None] * side
    return np.einsum("ij,ij->i", off, off)


def to_triangles(points, triangles):
    """The square of each point's distance from its own triangle."""
    a, b, c = triangles.transpose(1, 0, 2)
    best = np.minimum(to_segments(points, a, b - a), to_segments(points, a, c - a))
    best = np.minimum(best, to_segments(points, b, c - b))
    across = np.cross(b - a, c - a)
    square = np.einsum("ij,ij->i", across, across)
    off = points - a
    w = np.einsum("ij,ij->i", np.cross(b - a, off), across)
    v = np.einsum("ij,ij->i", np.cross(off, c - a), across)
    over = (square > 1e-18) & (v >= 0) & (w >= 0) & (v + w <= square)
    height = np.einsum("ij,ij->i", off, across) ** 2 / np.maximum(square, 1e-30)
    return np.where(over, np.minimum(best, height), best)


def distances(points, triangles):
    """How far each point is from the nearest triangle."""
    low, high, first = triangles.min(axis=1), triangles.max(axis=1), triangles[:, 0]
    found = np.full(len(points), np.inf)
    size = max(1, PAIRS // max(1, len(triangles)))
    for start in range(0, len(points), size):
        here = points[start : start + size, None]
        # A triangle is no nearer than its box, and no further than its first corner.
        near = np.maximum(np.maximum(low - here, here - high), 0)
        near = np.einsum("ptk,ptk->pt", near, near)
        off = here - first
        most = np.einsum("ptk,ptk->pt", off, off).min(axis=1)
        point, triangle = np.nonzero(near <= most[:, None] + 1e-12)
        exact = to_triangles(here[point, 0], triangles[triangle])
        np.minimum.at(found, start + point, exact)
    return np.sqrt(found)


def within(points, triangles):
    """Whether each point is inside the pieces of a body, by the angle they're seen under."""
    turns = np.zeros(len(points))
    size = max(1, PAIRS // 4 // max(1, len(triangles)))
    for start in range(0, len(points), size):
        a, b, c = (triangles[None] - points[start : start + size, None, None]).transpose(2, 0, 1, 3)
        la, lb, lc = (np.linalg.norm(x, axis=2) for x in (a, b, c))
        above = np.einsum("ptk,ptk->pt", a, np.cross(b, c))
        below = la * lb * lc + sum(
            np.einsum("ptk,ptk->pt", x, y) * z for x, y, z in ((a, b, lc), (b, c, la), (c, a, lb))
        )
        turns[start : start + size] = np.arctan2(above, below).sum(axis=1) / (2 * np.pi)
    return np.abs(turns) > 0.5


def surface(triangles, pieces):
    """Points all over a body's surface. `pieces` says that some of its faces lie between two
    of its pieces."""
    points, unit = points_on(triangles)
    if pieces and len(points):
        beside = [within(points + way * BESIDE_FT * unit, triangles) for way in (1, -1)]
        points = points[~(beside[0] & beside[1])]
    return points


def surfaces_apart(one, other, pieces=(True, True)):
    """How far apart the surfaces of two bodies, given as triangles, are at most, feet."""
    ways = (surface(one, pieces[0]), other), (surface(other, pieces[1]), one)
    return max(float(distances(points, faces).max(initial=0.0)) for points, faces in ways)
