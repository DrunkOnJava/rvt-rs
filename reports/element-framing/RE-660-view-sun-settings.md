# RE-660: a view's sun settings, and the sun studies of the project

**Date:** 2026-12-30
**Issues:** #2289 (the views reader this extends), #2331 (which fields move out of research into the stable API)
**Follows:** RE-2289 (a view's frame, its crop box and its camera), RE-659 (a view's visual style and its section box)
**Related:** the site's own location (`rvt::RevitFile::site_location`) is read, and the sun is held against it in §4
**Files:** 48 files: Autodesk's `rac_basic`, `rac_advanced`, `rme_basic`, `rme_advanced`, `rst_advanced` and `rst_basic` of 2018 to 2027, the five Snowdon Towers models of 2024, and the BIM4LCA office as-built of 2024
**Probe:** `probes/examples/probe_re660_view_sun.rs`
**Status:** Positive. Every view that owns a sun carries it, the project's own studies are found, and the times are the site's standard time. What they do not say is §5's

## 1. The question

A viewer that shows a Revit model wants the light the model's author saw it in. That means the sun: where it was, when it rose and set, whether it followed the sky or stood still. Does the file carry that, and can it be read without Revit?

## 2. Where they are in the file

A sun is a `SunAndShadowSettings` record. Its fields:

| field | meaning |
|---|---|
| `m_sName` | the setting's name: the study's name for a project study, `<In-session: Lighting>` or `Sunlight from Top Right` for a sun a view carries |
| `m_type` | 0 still, 1 one day, 2 multi day, 3 lighting |
| `m_startDateTime` | the time of a still, the first frame of a study |
| `m_endDateTime` | the last frame of a study, the sunset of the day for a one-day study |
| `m_activeFrame` | the frame the setting is showing, from 1 |
| `m_eSunStudyTimeInterval` | the step between frames: 0 to 2 are 15, 30 and 45 minutes, 3 an hour, 4 a day, 5 a week, 6 a month |
| `m_dAzimuth` | radians clockwise from north, or from the direction of view when `m_bRelativeToView` |
| `m_dAltitude` | radians above the ground |
| `m_bRelativeToView` | the azimuth is counted from the view's own direction |
| `m_sunriseToSunset` | the setting runs from the day's sunrise to its sunset |

Two dates are packed in 32 bits: `year << 20 | month << 16 | day << 11 | hour << 6 | minute`, the month in 4 bits from 1, the day in 5, the hour in 5 and the minute in 6.

A setting belongs to a view through `m_ownerDBViewId`, which is not an id but an object: `{"m_id":{"m_id":312}}`. A setting whose owner holds `-1` belongs to no view: it is a **study of the project itself**, named and dated, and it is where the real sunrise and sunset pairs are.

## 3. What the corpus holds

Forty-eight files, 4974 views, 4280 `SunAndShadowSettings` records. They split in two:

* **3236 are owned by a view** and reach the reader as `View::sun`. Lighting 2948, Still 226, OneDay 51, MultiDay 11.
* **1044 are the project's own studies**, returned as `ViewCatalog::sun_studies`. MultiDay 354, OneDay 308, Lighting 216, Still 166.

| file | views | owned suns | kinds (Lighting / Still / OneDay / MultiDay) | project studies | kinds (Lighting / MultiDay / OneDay / Still) |
|---|---:|---:|---|---:|---|
| `rac_basic` 2018 to 2027 (10 saves) | 51 | 30 | 11 / 14 / 4 / 1 | 29 | 2 / 12 / 10 / 5 |
| `rac_advanced` 2018 to 2027 (10 saves) | 66, 67 | 41, 42 | 37, 38 / 4 / 0 / 0 | 19 | 6 / 6 / 5 / 2 |
| `rst_basic` 2018 to 2027 (10 saves) | 84 | 57 | 55 / 1 / 1 / 0 | 33 | 3 / 12 / 11 / 7 |
| `rme_basic` 2019, 2023 to 2027 (6 saves) | 162 | 118 | 118 / 0 / 0 / 0 | 10 | 8 / 1 / 1 / 0 |
| `rme_advanced` 2019, 2024 to 2027 (4 saves) | 165 | 121 | 121 / 0 / 0 / 0 | 10 | 8 / 1 / 1 / 0 |
| `rst_advanced` 2019 | 65 | 38 | 38 / 0 / 0 / 0 | 8 | 2 / 1 / 1 / 4 |
| Snowdon Towers architectural 2024 | 409 | 233 | 201 / 30 / 1 / 1 | 17 | 2 / 6 / 5 / 4 |
| Snowdon Towers electrical 2024 | 143 | 72 | 72 / 0 / 0 / 0 | 17 | 2 / 6 / 5 / 4 |
| Snowdon Towers hvac 2024 | 86 | 43 | 43 / 0 / 0 / 0 | 17 | 2 / 6 / 5 / 4 |
| Snowdon Towers plumbing 2024 | 146 | 84 | 84 / 0 / 0 / 0 | 17 | 2 / 6 / 5 / 4 |
| Snowdon Towers structural 2024 | 116 | 72 | 72 / 0 / 0 / 0 | 17 | 2 / 6 / 5 / 4 |
| BIM4LCA office as-built 2024 | 195 | 94 | 88 / 6 / 0 / 0 | 31 | 6 / 12 / 11 / 2 |

The five Snowdon Towers models are five disciplines of one project and share the same seventeen studies, down to the names and the frames.

A view's own sun is nearly always a *lighting* one: a direction with no date, `m_type` 3, the azimuth one of five values over the corpus (135°, 200°, 225°, 235° and 170°) and the altitude one of two (35° and 10°). The names say as much: 1242 settings are named `Sunlight from Top Right`, 139 `Sunlight from Top Left`, 999 `<In-session, Lighting>` and 636 `<In-session: Lighting>`. A date and a study are rarer: `rac_basic` is the only family whose views hold one-day and multi-day studies of their own.

The project's own studies are named after what they study: `Summer Solstice Solar Study - Boston, MA, USA` and its sisters, `One Year Solar Study - Boston, MA, USA`, `Sun Analysis`, `Summer Solstice - Manchester NH, 3pm`, `Schatten von oben rechts - Ebene 0`, `Leppävirta 04_06_2010_18_50`.

## 4. Held against the site's own sun

The times are the site's **standard time**, daylight saving time left out: the stored sunrises and sunsets are centred on solar noon. That is checked here against the site's own location, read by `rvt-info --site` (Revit 2023 and later hold it; the files of 2018 to 2022 do not).

Solar noon is computed the NOAA way: the equation of time
`EoT = 229.18 (0.000075 + 0.001868 cos γ − 0.032077 sin γ − 0.014615 cos 2γ − 0.040849 sin 2γ)`, with `γ = 2π/365 (day − 1 + (hour − 12)/24)`, and the noon in UTC `720 − EoT − 4 × longitude`, longitude east-positive. The day length is the time the sun is above −0.833°. The table is `tools/re/sun_solar_noon.py`.

**Snowdon Towers (Pittsburgh, 40.022372 N, −79.886665, UTC−5)**, four studies of the model's own site:

| day | sunrise | sunset | solar noon | residual |
|---|---|---|---:|---:|
| 2023-06-21 | 04:56 | 19:47 | 12:20 | +0.5 min |
| 2023-12-21 | 07:43 | 16:52 | 12:17 | −0.1 min |
| 2023-03-20 | 06:28 | 18:26 | 12:27 | −0.6 min |
| 2023-09-22 | 06:11 | 18:14 | 12:12 | +0.4 min |

The four are within a minute of solar noon, and their day lengths (14:51, 09:09, 11:58, 12:03) are within ten minutes of the astronomical ones (15:01, 09:19, 12:03, 12:04). The pair is centred on the noon and the day is the day's.

**The three Boston templates** (`rac_basic` 42.213 N, `rac_advanced` 42.991 N, `rst_basic` 42.387 N, all −71 or −71.46, UTC−5) hold the same five pairs, the same ones, saved in Boston:

| day | sunrise | sunset | residual, `rac_basic` | `rac_advanced` | `rst_basic` |
|---|---|---|---:|---:|---:|
| 2006-11-09 | 06:27 | 16:28 | −0.7 min | −2.4 min | −1.5 min |
| 2006-06-22 | 04:09 | 19:23 | +0.2 min | −1.5 min | −0.6 min |
| 2006-12-22 | 07:11 | 16:13 | −0.7 min | −2.4 min | −1.5 min |
| 2006-09-21 | 05:30 | 17:44 | −0.0 min | −1.8 min | −0.9 min |
| 2006-03-21 | 06:46 | 18:55 | **+58.7 min** | **+57.0 min** | **+57.8 min** |

Four of the five are centred on solar noon to within 2.4 minutes. The fifth is an hour later, and the reason is the calendar: the United States began daylight saving time on **12 March 2006**, so a pair stored for 21 March 2006 was written in daylight saving time while the site's standard time is what the reader assumes. Its day length, 12:09, is the astronomical 12:06 of the equinox, so the day itself is right and only the hour is shifted.

Two files hold pairs that do not belong to their own site, and both are honest about it in their names:

* **`rme_basic`** (Munich, 48.133 N, 11.583 E, UTC+1) holds a single sunrise pair, 2005-11-07 05:24 → 15:30, named `One Day Solar Study - Boston, MA, USA`. Its residual against Munich is **−90.5 minutes**, and against Boston it would be the same pair as the three templates' — the file carries the template's study, not its own.
* **The BIM4LCA office as-built** (Helsinki, 60.474735 N, 25.094931 E, UTC+2) holds six pairs named `… Leppävirta, FIN`. Leppävirta is 195 km north of Helsinki. Its four season pairs are **+47.9 to +49.8 minutes** late — the hour of daylight saving time again (Finland's summer time) — and the day lengths are near the astronomical ones (19:31 against 19:03 for the solstice, 04:29 against 05:42 for the winter one). The sixth pair, 2012-10-31 03:38 → 22:35, is not a day at all: it is **18:57 long** where the astronomical day at Helsinki is 08:23, and the sun's own midnight is missing from it.

So a reader cannot take a stored pair for the file's own site without checking it. The name and the site's own coordinates are both needed, and both are read.

## 5. What the numbers do not say

The sun's own path is not in the file as a curve: `m_dAzimuth` and `m_dAltitude` are a direction and a height, and the path between the frames of a study has to be computed from the site's location and the date, which the reader does not do. `m_bGroundPlane` (whether the sun's ground plane shows), `m_sunPathSize` (the size of the sun path symbol), `m_updateSunpath`, `m_locked`, `m_moribund`, `m_sharedSetting` and `m_dummy` are beside them in the record and are not read.

The flag `m_sunriseToSunset` belongs to the project studies — 172 of the 1044 — and to one view's own sun over the whole corpus, the view "Camera - Exterior Street View (Hidden)" of Snowdon Towers architectural, whose `m_sunriseToSunset` is true and whose pair (2023-06-21 04:56 → 19:47) is the model's own summer solstice study. So a view may carry a study of the project, and the reader cannot yet tell the two apart by the flag alone.

And the frame of a study is only its number: `m_activeFrame` is counted from 1, and the step between frames is the interval, so the time of the frame a view shows is the start plus the frame times the interval — except that the interval is a step, not a duration, and the first frame of a one-day study is the sunrise and not the start of the day. The reader gives the frame number and the interval; it does not yet give the time of the frame.

## 6. Reproduce

```bash
cargo run --profile ci -p rvt-probes --example probe_re660_view_sun -- MODEL.rvt
```

The probe prints each view's kind, class, sun kind, start, end, frame, interval, azimuth, altitude and the relative-to-view flag, then each of the project's own studies with its name, then the raw records and the counts by kind.

The times are held against the sun with:

```bash
python tools/re/sun_solar_noon.py --site LAT LON STD_OFFSET probe.txt
```

which prints, for each pair, the sunrise, the sunset, their middle, the solar noon, the residual, the stored day length, the astronomical one and the latitude that day length implies.
