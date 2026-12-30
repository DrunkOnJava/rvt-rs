#!/usr/bin/env python3
"""Where a stored sunrise and sunset sit against the solar noon of their day.

The reader of `SunAndShadowSettings` reports the times as the file stores them.
This script reads the output of `probes/examples/probe_re660_view_sun.rs` and
tells, for every one-day study that runs from the day's sunrise to its sunset,
where the middle of that pair stands against the solar noon of the same day,
and how long the stored day is against the astronomical one.

Solar noon is computed the way NOAA does it: the equation of time for the day,
then the site's own longitude, in the site's standard time (no daylight saving
time). The day's length is the astronomical one, with the sun half a degree
below the horizon.

Usage:
    python tools/re/sun_solar_noon.py --site LAT LON STD_OFFSET probe.txt [probe.txt ...]

LAT and LON are the site's own coordinates, in degrees, and STD_OFFSET the
site's standard time from UTC in hours (east positive). The site is the one
the file stores; `rvt-info --site` reads it.
"""

from __future__ import annotations

import argparse
import math
import re
import sys

STUDY = re.compile(
    r"^study (?P<study>\w+) (?P<start>\d{4}-\d{2}-\d{2} \d{2}:\d{2}) "
    r"(?P<end>\d{4}-\d{2}-\d{2} \d{2}:\d{2}) .* sunrise (?P<sunrise>\w+) \| (?P<name>.*)$"
)


def equation_of_time(day: int) -> float:
    """The equation of time, in minutes (NOAA)."""
    gamma = 2.0 * math.pi / 365.0 * (day - 1 + 0.5)
    return 229.18 * (
        0.000075
        + 0.001868 * math.cos(gamma)
        - 0.032077 * math.sin(gamma)
        - 0.014615 * math.cos(2 * gamma)
        - 0.040849 * math.sin(2 * gamma)
    )


def solar_noon(day: int, longitude: float, offset: float) -> float:
    """The solar noon of the day, in minutes from midnight, site's time."""
    utc = 720.0 - equation_of_time(day) - 4.0 * longitude
    return (utc + offset * 60.0) % 1440.0


def day_length(day: int, latitude: float) -> float:
    """The length of the astronomical day, in minutes."""
    declination = math.radians(
        23.45 * math.sin(2.0 * math.pi * (284 + day) / 365.0)
    )
    phi = math.radians(latitude)
    cosine = (
        math.sin(math.radians(-0.833)) - math.sin(phi) * math.sin(declination)
    ) / (math.cos(phi) * math.cos(declination))
    cosine = max(-1.0, min(1.0, cosine))
    return 2.0 * math.degrees(math.acos(cosine)) * 4.0


def implied_latitude(day: int, length: float) -> float:
    """The latitude whose astronomical day is the given length, in degrees.

    The day grows with the latitude in summer and shrinks in it in winter, so
    the answer is unique for each of the two halves of the year.
    """
    best = (0.0, 1e9)
    step = 0.01
    latitude = 0.0
    while latitude < 90.0:
        error = abs(day_length(day, latitude) - length)
        if error < best[1]:
            best = (latitude, error)
        latitude += step
    return best[0]


def minutes(text: str) -> float:
    date, time = text.split(" ")
    _, month, day = (int(part) for part in date.split("-"))
    hour, minute = (int(part) for part in time.split(":"))
    return hour * 60.0 + minute


def day_of_year(text: str) -> int:
    date = text.split(" ")[0]
    year, month, day = (int(part) for part in date.split("-"))
    lengths = [31, 29 if year % 4 == 0 else 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
    return sum(lengths[: month - 1]) + day


def signed(value: float) -> str:
    return f"{value:+.1f}"


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--site", nargs=3, type=float, required=True,
                        metavar=("LAT", "LON", "STD_OFFSET"),
                        help="the site's latitude, longitude and standard "
                        "time from UTC in hours")
    parser.add_argument("probes", nargs="+", help="the probe's output")
    args = parser.parse_args()
    latitude, longitude, offset = args.site

    print(f"site: {latitude:.6f} deg, {longitude:.6f} deg, "
          f"standard time UTC{offset:+.0f}")
    print("day        sunrise  sunset   midday   solar noon  "
          "residual  day length  astronomical  latitude")
    for path in args.probes:
        for line in open(path, encoding="utf-8"):
            match = STUDY.match(line.strip())
            if not match or match.group("sunrise") != "true":
                continue
            start = match.group("start")
            end = match.group("end")
            first = minutes(start)
            last = minutes(end)
            midday = (first + last) / 2.0
            noon = solar_noon(day_of_year(start), longitude, offset)
            residual = (midday - noon + 720.0) % 1440.0 - 720.0
            stored = (last - first + 1440.0) % 1440.0
            astronomical = day_length(day_of_year(start), latitude)
            print(
                f"{start[:10]}  {start[11:]}   {end[11:]}   "
                f"{int(midday // 60):02d}:{int(midday % 60):02d}    "
                f"{int(noon // 60):02d}:{int(noon % 60):02d}     "
                f"{signed(residual):>6}   {int(stored // 60):02d}:{int(stored % 60):02d}"
                f"      {int(astronomical // 60):02d}:{int(astronomical % 60):02d}"
                f"      {implied_latitude(day_of_year(start), stored):6.2f}"
                f"   {match.group('name')}"
            )
    return 0


if __name__ == "__main__":
    sys.exit(main())
