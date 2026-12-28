# Redistributable project corpus

License-free synthetic `.rvt` fixtures used for corpus health (Lane Three)
and as stable inputs for later lanes (partition scanner, typed decoders), and
files that contributors and we made in Revit from nothing of Autodesk's.

**Autodesk-owned samples are never committed here** (see [`SECURITY.md`](../SECURITY.md)).
Real project corpora (for example `magnetar-io/revit-test-datasets`) stay
external and are pointed at with `RVT_PROJECT_CORPUS_DIR`.

Intake lanes (public / authorized private / local probes) and the “do not
solicit unsure files” rule: [`docs/corpus-intake.md`](../docs/corpus-intake.md).

## Layout

```text
corpus/
  README.md                 # this file
  LICENSE                   # Apache-2.0 for all generated fixtures
  tier1/                    # always-on, in-repo, redistributable
    generate.sh             # regenerate fixtures via gen-fixture
    architectural-2024/
      architectural-2024.rvt
      architectural-2024.license.json
      architectural-2024.fixture.json   # gen-fixture recipe + known counts
    structural-2023/
      …
    mep-2024/
      …
  tier2/
    README.md               # optional external corpus health
  original-furniture-2020/  # saved by Revit 2020, with Revit's own IFC4 exports
  original-walls-2019/      # saved by Revit 2019, with Revit's own IFC4 exports
  original-storeys-2019/    # original Revit 2019 stored storey IFC_GUID baseline and hand-overridden-level pair
  original-rooms-2020/      # original Revit 2020 concave L-shaped room and rectangular control, with Revit's IFC4 export
  original-linked-2020/     # original Revit 2020 host with two placed linked-wing instances, and native IFC4 exports, one with everything in one file
  original-stairs-2024/     # two stairs that repeat on other storeys, made and exported by Revit 2024
  original-door-window-2020/  # two doors and two windows of a size of their own each, made and exported by Revit 2020
  original-grounds-2024-2026/  # two grounds, a sub-region and a building pad, made and exported by Revit 2024 and by Revit 2026
```

Known-count manifests consumed by `tests/project_count_fixtures.rs` live under
[`tests/fixtures/project-counts/`](../tests/fixtures/project-counts/) and
reference the relative `project_file` paths under `tier1/`.

## Saved by Revit itself

Each of these is a file that Revit saved and the IFC that the same Revit exported
from it, so a test can hold rvt-rs to Revit's own output with nothing to download.
The project starts without a template and its families are its author's own.

| Folder | Revit | What it's for | By |
|---|---|---|---|
| [`original-furniture-2020`](original-furniture-2020/README.md) | 2020 | six pieces of furniture whose class and predefined type the parameters `IfcExportAs` and `IfcExportType` set, on the element in one file and on the type in the other ([#1695](https://github.com/DrunkOnJava/rvt-rs/issues/1695)) | @WallanceLee |
| [`original-walls-2019`](original-walls-2019/README.md) | 2019 | six walls sharing one plan: wall type Function alone in one file; Yes/No wall parameters with per-wall `HasValue` in the other ([#1982](https://github.com/DrunkOnJava/rvt-rs/issues/1982)) | @WallanceLee |
| [`original-storeys-2019`](original-storeys-2019/README.md) | 2019 | original six-level/six-wall project: baseline RVT with no stored Level GUIDs plus a later save with six stored `IFC_GUID`s and one Level manually overridden to another valid GlobalId; an IFC4 export after each last save shows the baseline’s six derived ids and the override’s changed storey, and a third, with default settings, has the override’s ids as well ([#1984](https://github.com/DrunkOnJava/rvt-rs/issues/1984)) | @WallanceLee |
| [`original-rooms-2020`](original-rooms-2020/README.md) | 2020 | original six-wall project with a six-vertex L-shaped room and a rectangular control; reopened-RVT room outlines from stored solids match both Revit IFC4 `IfcSpace` profiles (2/2), including on a Revit 2020 file ([#1983](https://github.com/DrunkOnJava/rvt-rs/issues/1983); the 2023-specific stored-solid header is not exercised) | @WallanceLee |
| [`original-linked-2020`](original-linked-2020/README.md) | 2020 | original two-wall host RVT with two placed instances of a separate three-wall linked RVT, plus the installed Revit 2020 exporter's host IFC4 and two linked IFC4 files; neither linked file is where its link is in the host: the first is at the origin, and the second at -75° and (12925.2876917047, 13009.9855297864, 609.6) mm, its place times the inverse of the first's. And Revit 2024's IFC4 export of the host with both links in one file, where each link is in its place ([#2290](https://github.com/DrunkOnJava/rvt-rs/issues/2290)) | @WallanceLee |
| [`original-stairs-2024`](original-stairs-2024/README.md) | 2024 | two stairs that Revit repeats on other storeys, one of them below its own too, on Levels made out of order ([#1977](https://github.com/DrunkOnJava/rvt-rs/issues/1977)); Measure compares the copies with Revit's in every run | us |
| [`original-door-window-2020`](original-door-window-2020/README.md) | 2020 | two doors and two windows, each of a size of its own, with their families: a test holds their widths, heights and areas to Revit's export (RE-612, [#1158](https://github.com/DrunkOnJava/rvt-rs/issues/1158)) | @WallanceLee |
| [`original-grounds-2024-2026`](original-grounds-2024-2026/README.md) | 2024, 2026 | the ground of a project from before toposolids: two topography surfaces, a sub-region and a building pad, which Revit 2024 writes in the `IfcSite` and Revit 2026 mostly as elements; Measure compares each surface (RE-643, [#1158](https://github.com/DrunkOnJava/rvt-rs/issues/1158)) | us |

## Tier one (always-on)

Synthetic CFB fixtures from `gen-fixture`. They are **not** byte-compatible
with Autodesk Revit, but they open through the rvt-rs reader, schema parser,
and walker. Element instance counts are deterministic from the recipe
(round-robin over `--classes`).

| Fixture | Year | Classes | Elements | levels | walls | floors | doors | windows |
|---------|------|---------|----------|--------|-------|--------|-------|---------|
| `architectural-2024` | 2024 | Level,Wall,Floor,Door,Window | 25 | 5 | 5 | 5 | 5 | 5 |
| `structural-2023` | 2023 | Level,Wall,Floor,Column,Beam | 20 | 4 | 4 | 4 | 0 | 0 |
| `mep-2024` | 2024 | Level,Wall,Door,Window,Duct | 20 | 4 | 4 | 0 | 4 | 4 |

Regenerate (requires a release `gen-fixture` binary):

```bash
cargo build --release --bin gen-fixture
bash corpus/tier1/generate.sh
```

Each directory must keep:

- `*.rvt` — the fixture bytes
- `*.license.json` — SPDX / provenance sidecar (docs/corpus.md shape)
- `*.fixture.json` — generator recipe and authoritative known counts

## Tier two (optional external)

See [`tier2/README.md`](tier2/README.md). Health checks skip when
`RVT_PROJECT_CORPUS_DIR` is unset. CI's Tier-two job clones the MIT
`magnetar-io/revit-test-datasets` corpus and runs smoke + known-count tests.

## CI wiring

| Tier | When | Job | What |
|------|------|-----|------|
| 1 | every PR / push | `corpus-tier1` | open/schema/inventory + known-count manifests against `corpus/tier1` |
| 2 | every PR / push | `corpus-tier2` | external project smoke + magnetar count manifests via `RVT_PROJECT_CORPUS_DIR` |

Local:

```bash
# Tier 1 (no env needed)
RVT_CORPUS_TIER1_DIR="$PWD/corpus/tier1" \
  cargo test --release --test integration -- project_count_fixtures:: --nocapture

# Tier 2 (skips without corpus)
RVT_PROJECT_CORPUS_DIR=/path/to/magnetar/Revit \
  cargo test --release --test integration -- corpus_tier2_health:: --nocapture
```

## Sidecar schema (fixture.json)

```json
{
  "schema_version": 1,
  "generator": "gen-fixture",
  "name": "architectural-2024",
  "seed": 42,
  "year": 2024,
  "classes": ["Level", "Wall", "Floor", "Door", "Window"],
  "element_count": 25,
  "expected_counts": {
    "levels": 5,
    "walls": 5,
    "floors": 5,
    "doors": 5,
    "windows": 5
  }
}
```

Later lanes should treat `expected_counts` as the oracle for synthetic
class-instance density. Typed geometry still requires real project files
under Tier two.
