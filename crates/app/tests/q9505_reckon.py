"""Scratch reckoning for #9505: what two jaws have of the stock, from facets and steel alone.

Runs nothing of CamCraft. Reads the lines of `q9505 mesh <from> <to>` on stdin:

  cargo test ... --test q9505 -- mesh 14550 14750 | python3 -I q9505_reckon.py [all|SEED...]

At each jaw a straight line is laid through the facets, parallel to the face and `d` mm behind
the outermost stock in front of the jaw. Where it goes in and out of the stock (even-odd) is the
contact at that depth. Lines at many heights give length, height and area.
Columns: length along the jaw / height / area at each depth; then how wide the piece that has the
outermost point is further back; `gap`: how far the drawn jaw face is from the stock.
The place and size of a vise jaw come from the harness (`vise_grip::jaws`, `jaw_reach`), those of
a soft jaw from its own figures; no contact is read by the program.
Limit: a contact that is low in Z (the jobs "height: ...") can lie between the lines; do not use
the columns for those. Jobs that are flipped, cut, tilted or in a nest are left out.
Provenance: plain line and triangle geometry.
"""
import json
import math
import sys

DEPTHS = [1e-6, 0.001, 0.01, 0.02]
BACK = [0.05, 0.1, 0.3, 0.5, 1.0, 1.5]


def unturn(q, v):
    x, y, z, w = -q[0], -q[1], -q[2], q[3]
    tx, ty, tz = 2 * (y * v[2] - z * v[1]), 2 * (z * v[0] - x * v[2]), 2 * (x * v[1] - y * v[0])
    return (v[0] + w * tx + y * tz - z * ty, v[1] + w * ty + z * tx - x * tz, v[2] + w * tz + x * ty - y * tx)


def split(tris):
    out = []
    for a, b, c in tris:
        m = lambda p, q: tuple(0.5 * (s + t) for s, t in zip(p, q))
        ab, bc, ca = m(a, b), m(b, c), m(c, a)
        out += [(a, ab, ca), (ab, b, bc), (ca, bc, c), (ab, bc, ca)]
    return out


def line(tris, axis, one, two):
    """Spans of the stock on the line along `axis`, where the two other numbers are `one`, `two`."""
    i, j = [k for k in range(3) if k != axis]
    hits = []
    for t in tris:
        if min(p[i] for p in t) > one or max(p[i] for p in t) < one or min(p[j] for p in t) > two or max(p[j] for p in t) < two:
            continue
        (ax, ay), (bx, by), (cx, cy) = [(p[i], p[j]) for p in t]
        full = (bx - ax) * (cy - ay) - (by - ay) * (cx - ax)
        if full == 0.0:
            continue
        v = ((one - ax) * (cy - ay) - (two - ay) * (cx - ax)) / full
        w = ((bx - ax) * (two - ay) - (by - ay) * (one - ax)) / full
        if v >= 0 and w >= 0 and v + w <= 1:
            hits.append(t[0][axis] + v * (t[1][axis] - t[0][axis]) + w * (t[2][axis] - t[0][axis]))
    hits.sort()
    # A line through the shared edge of two facets hits both of them: one crossing.
    keep = []
    for h in hits:
        if not keep or h - keep[-1] > 1e-9:
            keep.append(h)
    return list(zip(keep[::2], keep[1::2])), len(keep) % 2


def cut(spans, lo, hi):
    return [(max(a, lo), min(b, hi)) for a, b in spans if min(b, hi) > max(a, lo)]


def total(spans):
    return sum(b - a for a, b in spans)


def jaws(job):
    """(name, place, face across, the way to the stock, half width, height) of each jaw."""
    soft = [s for s in job["steel"] if s["is"] == "soft"]
    for s in soft:
        # The steel of a soft jaw is at y > 0 of its own place, and the stock at y < 0.
        yield "soft", s, 0.0, -1.0, 0.5 * s["width"], s["height"]
    if not soft:
        for s in job["steel"]:
            if s["is"] == "vise":
                yield "lo", s, s["jaws"][0], 1.0, 0.5 * s["width"], s["reach"]
                yield "hi", s, s["jaws"][1], -1.0, 0.5 * s["width"], s["reach"]


def at_jaw(facets, jaw, lines):
    name, s, face, into, half, high = jaw
    local = [tuple(unturn(s["rot"], tuple(p[k] - s["at"][k] for k in range(3))) for p in t) for t in facets]
    if any(abs(s["rot"][k]) > 1e-12 for k in (0, 1)):
        return None
    zs = [p[2] for t in local for p in t]
    lo, hi = max(0.0, min(zs)), min(high, max(zs))
    if hi <= lo:
        return None
    # The outermost stock in front of the jaw: each facet clipped to the window of the jaw.
    best = math.inf
    for t in local:
        poly = list(t)
        for axis, lim, sign in ((0, -half, 1), (0, half, -1), (2, lo, 1), (2, hi, -1)):
            new = []
            for k, p in enumerate(poly):
                q = poly[(k + 1) % len(poly)]
                dp, dq = sign * (p[axis] - lim), sign * (q[axis] - lim)
                if dp >= 0:
                    new.append(p)
                if (dp > 0 > dq) or (dp < 0 < dq):
                    f = dp / (dp - dq)
                    new.append(tuple(a + f * (b - a) for a, b in zip(p, q)))
            poly = new
        for p in poly:
            best = min(best, into * (p[1] - face))
    near = [t for t in local if min(into * (p[1] - face) for p in t) < best + 2.0]
    rows, odd = [], 0
    for d in DEPTHS:
        y = face + into * (best + d)
        area, longest, where = 0.0, 0.0, None
        for k in range(lines):
            z = lo + (hi - lo) * (k + 0.5137) / lines
            spans, o = line(near, 0, y, z)
            odd += o
            spans = cut(spans, -half, half)
            got = total(spans)
            area += got * (hi - lo) / lines
            if got > longest:
                longest, where = got, spans
        height = 0.0
        for a, b in (where or [])[:12]:
            up, o = line(near, 2, a + 0.5137 * (b - a), y)
            odd += o
            height = max(height, total(cut(up, lo, hi)))
        rows.append((d, longest, height, area, where))
    # Further back: the piece that has the outermost point.
    back = []
    tip = rows[0][4] or rows[1][4]
    if tip:
        u = 0.5 * (tip[0][0] + tip[0][1])
        z = lo + (hi - lo) * 0.5137
        for d in BACK:
            spans, _ = line(near, 0, face + into * (best + d), z)
            back.append(next((b - a for a, b in spans if a - 1e-3 <= u <= b + 1e-3), 0.0))
    return {"gap": best, "rows": rows, "back": back, "odd": odd, "n": len(local)}


def main():
    want = set(sys.argv[1:])
    for text in sys.stdin:
        if not text.startswith('{"seed":'):
            continue
        job = json.loads(text)
        if "all" not in want and str(job["seed"]) not in want:
            continue
        if job["from"] in ("Flipped", "Cut") or "tilted" in job["kind"] or any(s.get("nest") for s in job["steel"]):
            continue
        facets = [tuple(tuple(p) for p in t) for t in job["facets"]]
        out = []
        for jaw in jaws(job):
            got = at_jaw(facets, jaw, 9)
            if got is None:
                continue
            row = " ".join("%.4f/%.2f/%.3f" % (r[1], r[2], r[3]) for r in got["rows"])
            fine = ""
            if "all" not in want:
                more = at_jaw(split(split(facets)), jaw, 41)
                worst = max(abs(a[k] - b[k]) for a, b in zip(got["rows"], more["rows"]) for k in (1, 2, 3))
                fine = " finer(%d facets): differs by %.1e" % (more["n"], worst)
            out.append((got["rows"][3][1], "  %-4s gap %+.4f | %s | back %s%s%s" % (jaw[0], got["gap"], row, " ".join("%.2f" % b for b in got["back"]), fine, " ODD" if got["odd"] else "")))
        if out:
            least = min(o[0] for o in out)
            print("%d %s [%s] worst length 0.02 deep: %.4f%s" % (job["seed"], job["kind"], job["from"], least, " SMALL" if least <= 1.0 else ""))
            if "all" not in want or least <= 1.0:
                for o in out:
                    print(o[1])


main()
