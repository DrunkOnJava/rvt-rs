#!/usr/bin/env python3
"""#2218: the active site that probe_2218_geo_site reads from a .rvt, against what Revit's own export writes.

Usage: geo_site_vs_ifc.py <probe output> <revit-export.ifc>

From the probe: ActiveGeoLocationTrackingElement's active GeoLocation, its InstanceInfo transform and the GeoSite
it names (latitude, longitude, time zone, elevation). From the export: IfcSite RefLatitude, RefLongitude and
RefElevation, the IfcSite placement's location and x axis, the model context's TrueNorth, and any IfcMapConversion
with its IfcProjectedCRS. Each line says whether the two agree; nothing is inferred where a value is missing.
"""
import json
import math
import re
import sys


def element_id(value):
    """An ElementId field as the probe prints it: `m_id64` from Revit 2024 on, a 32-bit `m_id` before; else None."""
    inner = (value or {}).get("m_id") if isinstance(value, dict) else None
    if isinstance(inner, dict):
        found = inner.get("m_id64", inner.get("m_id"))
        return found if isinstance(found, int) else None
    return None


def probe_site(path):
    objs = {}
    for line in open(path, encoding="utf-8", errors="replace"):
        m = re.match(r"obj (\d+) (\S+) obj(\d+) (\{.*)$", line.rstrip("\n"))
        if m:
            try:
                objs.setdefault(int(m.group(1)), []).append((m.group(2), json.loads(m.group(4))))
            except ValueError:
                pass
    active = None
    for lst in objs.values():
        for cls, f in lst:
            if cls == "ActiveGeoLocationTrackingElement":
                active = element_id(f.get("m_activeGeoLocationId"))
    if active is None:
        return None
    name = trf = sym = None
    for cls, f in objs.get(active, []):
        if cls == "GeoLocation":
            name = f.get("m_name")
        if cls == "InstanceInfo":
            trf, sym = f.get("m_Trf"), element_id(f.get("m_symbolId"))
    site = next((f for cls, f in objs.get(sym, []) if cls == "GeoSite"), None)
    return {"id": active, "name": name, "trf": trf, "site_id": sym, "site": site}


def dms(radians):
    degrees = math.degrees(radians)
    sign = -1 if degrees < 0 else 1
    degrees = abs(degrees)
    d = int(degrees)
    m = int((degrees - d) * 60)
    s = int(((degrees - d) * 60 - m) * 60)
    u = int(((((degrees - d) * 60 - m) * 60) - s) * 1e6)
    return tuple(sign * v for v in (d, m, s, u))


def step(path):
    text = open(path, encoding="utf-8", errors="replace").read()
    rows = dict(re.findall(r"^#(\d+)\s*=\s*(.*?);\s*$", text, re.M))
    return text, rows


def ref(rows, n):
    return rows.get(n.lstrip("#"), "")


def numbers(row):
    return [float(x) for x in re.findall(r"-?\d+\.?\d*(?:E[-+]?\d+)?", row, re.I)]


def length_unit_feet(rows):
    """Feet per unit of the export's length unit (IfcSIUnit METRE with an optional prefix, or a conversion-based foot),
    else None."""
    prefixes = {"$": 1.0, ".MILLI.": 1e-3, ".CENTI.": 1e-2, ".DECI.": 1e-1, ".KILO.": 1e3}
    for row in rows.values():
        m = re.match(r"IFCSIUNIT\(\*,\.LENGTHUNIT\.,(\$|\.[A-Z]+\.),\.METRE\.\)$", row.replace(" ", ""), re.I)
        if m:
            factor = prefixes.get(m.group(1).upper())
            return None if factor is None else factor / 0.3048
    for row in rows.values():
        if re.match(r"IFCCONVERSIONBASEDUNIT\(.*\.LENGTHUNIT\.,'(FOOT|FEET)'", row.replace(" ", ""), re.I):
            return 1.0
    return None


def main():
    probe, ifc = sys.argv[1], sys.argv[2]
    got = probe_site(probe)
    text, rows = step(ifc)
    site_row = next((r for r in rows.values() if r.upper().startswith("IFCSITE(")), None)
    if got is None or got["site"] is None or got["trf"] is None:
        print("probe: no active GeoLocation with a transform and a GeoSite (NOT MEASURED)")
        return
    if site_row is None:
        print("export: no IfcSite (NOT MEASURED)")
        return
    tuples = [tuple(int(x) for x in t) for t in re.findall(r"\((-?\d+),(-?\d+),(-?\d+)(?:,(-?\d+))?\)", site_row)][:2]
    site = got["site"]
    lat, lon = dms(site["m_dLatitude"]), dms(site["m_dLongitude"])
    print(f"active GeoLocation {got['id']} '{got['name']}', GeoSite {got['site_id']}")
    for label, mine, theirs in (("latitude", lat, tuples[0] if tuples else None), ("longitude", lon, tuples[1] if len(tuples) > 1 else None)):
        print(f"{label}: rvt {mine} export {theirs} {'EQUAL' if mine == theirs else 'DIFFERENT'}")
    args = re.match(r"IFCSITE\((.*)\)$", site_row, re.I).group(1)
    refs = re.findall(r"#\d+", args)
    elevation = re.findall(r",(-?\d+\.?\d*(?:E[-+]?\d+)?|\$),\$,\$\)?$", args)
    print(f"elevation: rvt GeoSite {site.get('m_dElevation')} (feet, unread) export RefElevation {elevation[0] if elevation else '?'}")
    print(f"time zone: rvt {site.get('m_dTimeZone')} (the export writes none)")
    trf = got["trf"]
    angle = math.degrees(math.atan2(trf["m_3x3"][0][1], trf["m_3x3"][0][0]))
    print(f"rvt transform: origin {trf['m_or']} x axis {[round(v, 9) for v in trf['m_3x3'][0]]} angle {angle:.6f} deg")
    # The site's own placement, read only when it is placed relative to nothing and is an IfcAxis2Placement3D;
    # anything else is NOT MEASURED, never the identity a missing axis would read as.
    placement = ref(rows, refs[1]) if len(refs) > 1 else ""
    lp = re.match(r"IFCLOCALPLACEMENT\((\$|#\d+),(#\d+)\)$", placement.replace(" ", ""), re.I)
    axis = ref(rows, lp.group(2)) if lp and lp.group(1) == "$" else ""
    body = re.match(r"IFCAXIS2PLACEMENT3D\((.*)\)$", axis.replace(" ", ""), re.I)
    parts = re.findall(r"#\d+|\$", body.group(1)) if body else []
    export_angle = export_location = None
    if len(parts) != 3 or parts[0] == "$":
        print(f"export IfcSite placement: NOT MEASURED (not an unrelated IfcAxis2Placement3D: {placement[:80]!r})")
    else:
        loc = numbers(ref(rows, parts[0]))
        # IFC: an omitted RefDirection is the x axis (1, 0, 0).
        xdir = numbers(ref(rows, parts[2])) if parts[2] != "$" else [1.0, 0.0, 0.0]
        export_angle = math.degrees(math.atan2(xdir[1], xdir[0]))
        print(f"export IfcSite placement: location {loc} x axis {xdir} angle {round(export_angle, 6)} deg; "
              f"angle {'EQUAL' if abs(export_angle - angle) < 1e-6 else 'DIFFERENT'} within 1e-6 deg (difference {export_angle - angle})")
        # m_Trf maps shared coordinates to internal ones (RE-505: rows are the site's axes, m_or = -M t), so the
        # site's location in shared coordinates, in feet, is -M^T m_or; the export writes it in its length unit.
        unit = length_unit_feet(rows)
        if unit is None or len(loc) < 3:
            print("origin: NOT MEASURED (the export's length unit or site location is not read)")
        else:
            m, o = trf["m_3x3"], trf["m_or"]
            back = [-sum(m[j][i] * o[j] for j in range(3)) for i in range(3)]
            want = [v * unit for v in loc]
            export_location = want
            diff = [back[i] - want[i] for i in range(3)]
            print(f"origin: rvt -M^T m_or {[round(v, 6) for v in back]} ft, export {[round(v, 6) for v in want]} ft; "
                  f"{'EQUAL' if max(abs(d) for d in diff) < 1e-6 else 'DIFFERENT'} within 1e-6 ft (difference {diff})")
    try:
        import ifcopenshell
        import ifcopenshell.util.placement
        site = ifcopenshell.open(ifc).by_type("IfcSite")[0]
        mat = ifcopenshell.util.placement.get_local_placement(site.ObjectPlacement)
        frame_angle = math.degrees(math.atan2(mat[1][0], mat[0][0]))
        print(f"site_frame turn (ifc_common.site_frame's c, s): {frame_angle:.6f} deg; "
              f"{'EQUAL' if abs(frame_angle - angle) < 1e-6 else 'DIFFERENT'} to rvt-rs's within 1e-6 deg")
    except Exception as error:  # the scorer still reports the rest
        print(f"site_frame turn: NOT MEASURED ({type(error).__name__})")
    for ctx in (r for r in rows.values() if r.upper().startswith("IFCGEOMETRICREPRESENTATIONCONTEXT(")):
        cargs = re.findall(r"#\d+|\$", ctx)
        if len(cargs) >= 2 and cargs[-1] != "$":
            tn = numbers(ref(rows, cargs[-1]))
            if len(tn) >= 2:
                print(f"export context TrueNorth {tn} angle {math.degrees(math.atan2(tn[1], tn[0])):.6f} deg")
    for mc in (r for r in rows.values() if r.upper().startswith("IFCMAPCONVERSION(")):
        crs = ref(rows, re.findall(r"#\d+", mc)[1]) if len(re.findall(r"#\d+", mc)) > 1 else ""
        print(f"export {mc[:160]} | {crs[:120]}")
    # RevitFile::site_location's own answer, which rvt-info prints, against the same export values.
    stable = next((line for line in open(probe, encoding="utf-8", errors="replace") if line.startswith("stable ")), None)
    if stable is None or stable.strip() == "stable none":
        print(f"stable: NOT MEASURED ({'no stable line' if stable is None else 'site_location() gave none'})")
    else:
        fields = dict(part.split("=", 1) for part in stable.split()[1:] if "=" in part)
        s_lat, s_lon = dms(math.radians(float(fields["lat_deg"]))), dms(math.radians(float(fields["lon_deg"])))
        s_origin = [float(v) for v in fields["origin_ft"].split(",")]
        s_turn = float(fields["turn_deg"])
        print(f"stable latitude: {s_lat} {'EQUAL' if tuples and s_lat == tuples[0] else 'DIFFERENT'}")
        print(f"stable longitude: {s_lon} {'EQUAL' if len(tuples) > 1 and s_lon == tuples[1] else 'DIFFERENT'}")
        if export_angle is not None:
            print(f"stable turn: {s_turn:.9f} deg {'EQUAL' if abs(s_turn - export_angle) < 1e-6 else 'DIFFERENT'} within 1e-6 deg")
        if export_location is not None:
            diff = [s_origin[i] - export_location[i] for i in range(3)]
            print(f"stable origin: {'EQUAL' if max(abs(d) for d in diff) < 1e-6 else 'DIFFERENT'} within 1e-6 ft (difference {diff})")
    header = re.search(r"CoordinateReference \[[^\]]*\]", text[:4000])
    print(f"export header: {header.group(0) if header else 'none'}")


if __name__ == "__main__":
    main()
