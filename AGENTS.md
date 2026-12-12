# AGENTS.md

Guidance for AI coding agents working in the `rvt-rs` repository.

`rvt-rs` is an Apache-2 clean-room toolkit for inspecting Autodesk Revit files
(`.rvt`, `.rfa`, `.rte`, `.rft`). It has three buildable components:

1. **Rust core library + CLI binaries** (`src/`, workspace root crate `rvt`).
2. **Python bindings** (`rvt-py/` + `python/`), built with `maturin` / `pyo3`.
3. **WebAssembly browser viewer** (`viewer/`), built with `wasm-pack` + Vite.

## Cloud environments

Three hosted environments set the repository up with the same script,
`.cursor/install.sh`, and start the viewer dev server in a terminal named
`viewer-dev-server` (port 5173; on Antigravity that terminal builds the viewer
first). If setup already ran, the steps below are already done and you can
skip straight to the build/run commands.

| Environment | Configuration | Build profile | Binaries |
|---|---|---|---|
| Cursor Cloud | `.cursor/environment.json` runs `bash .cursor/install.sh` | `release` | `target/release/` |
| Antigravity Remote Agents | `.agents/environment.json` runs `bash .agents/install.sh` | `ci` (WASM `dev`) | `target/ci/` |
| GitHub Codespaces | `.devcontainer/` ([`docs/codespaces.md`](docs/codespaces.md)) | `ci` (WASM `dev`) | `target/ci/` |

`.agents/install.sh` first adds what a bare Debian or Ubuntu image lacks
(build headers, `git-lfs` and `python3-venv`, as root or through `sudo`),
rustup 1.29.3 checked against its published SHA-256 when rustup is absent, and
pnpm through corepack, then runs `.cursor/install.sh`. The commands below use
`--release` and `target/release/`; where setup built the `ci` profile, use
`--profile ci` and `target/ci/` instead, or Cargo starts a fat-LTO release
build from scratch.

Antigravity stopped the install command about 590 seconds into a fresh
two-core environment (2026-12-09 UTC, measured once; its documents state no
limit), while `wasm-pack` was compiling `wasm-bindgen-cli` from source, so the
viewer was never built and its terminal never started. There the install now
builds only the Rust workspace and the Python bindings
(`RVT_SETUP_STEPS=workspace`), and `.cursor/install.sh` installs the prebuilt
`wasm-bindgen` CLI that `Cargo.lock` pins; the `viewer-dev-server` terminal
runs `.agents/viewer.sh`, which builds the WASM package and the viewer and then
serves it. On a fresh two-core environment (2026-12-09 UTC, measured once) the
install took 357 seconds, and the viewer's build finished 227 seconds after its
script started, with the viewer served by the 278-second check, 584 seconds in
all against the 767 of the by-hand setup that built `wasm-bindgen-cli` (the
prebuilt binary installs in a second). The install's output is in `~/env-setup.log` and the viewer
build's in `~/viewer-setup.log`, each step headed with the clock time. If the
install was cut off, run `bash .agents/install.sh` again (it skips what is
done), then `bash .agents/viewer.sh` for the viewer. When an image ships
rustup, its stable toolchain is kept if it meets the MSRV, because updating it
in place fails on the image's filesystem.

### Toolchain requirements (skip the discovery step)

- **Rust must be stable ≥ 1.87.** The crate is `edition = "2024"`
  (`rust-version = "1.87"` in `Cargo.toml`). The base image historically shipped
  Rust 1.83, which **cannot** build this crate. `install.sh` runs
  `rustup default stable` and adds the `wasm32-unknown-unknown` target,
  `rustfmt`, and `clippy`. If you hit an edition-2024 error, run
  `rustup default stable` first.
- **Python** uses a project-local virtualenv at `.venv/` (Debian/Ubuntu images
  need the `python3-venv` apt package, which `install.sh` installs).
- **WASM tooling**: `wasm-pack` (installed by `install.sh`). The viewer's
  network-import audit needs only Node.

### One-shot setup

```bash
bash .cursor/install.sh
```

This is idempotent and safe to re-run. It builds all three components:
Rust (`cargo build --profile "$RVT_BUILD_PROFILE"`, `release` when unset),
Python (`maturin develop`), and the viewer (WASM + `pnpm install
--frozen-lockfile` + `pnpm run build`).

### Rust: build, test, run the CLIs

```bash
cargo build --release                 # the CLI binaries land in target/release/
tools/ci/verify-real-files.sh --release   # real-file, CLI and contract checks (unit tests are banned and never run)
cargo fmt --all -- --check            # matches CI
cargo clippy --all-targets --all-features -- -D warnings
```

There are no `.rvt` sample files committed (CI pulls external LFS corpora).
Generate a synthetic, license-free fixture with the `gen-fixture` binary and use
it to exercise the CLIs:

```bash
./target/release/gen-fixture demo \
  --classes Wall,Level,Project,Column,Door --element-count 25 --year 2024 \
  --output /tmp/rvt-demo/demo.rvt

./target/release/rvt-inspect /tmp/rvt-demo/demo.rvt
./target/release/rvt-info    /tmp/rvt-demo/demo.rvt
./target/release/rvt-ifc     /tmp/rvt-demo/demo.rvt -o /tmp/rvt-demo/demo.ifc \
  --diagnostics /tmp/rvt-demo/demo.diagnostics.json
./target/release/rvt-ifc-compare /tmp/rvt-demo/demo.ifc \
  tests/fixtures/synthetic-project.ifc --json /tmp/rvt-demo/compare.json
```

Tests tagged corpus-dependent (`samples`, `ifc_roundtrip`,
`field_type_coverage`, `cfb_roundtrip_delta`, `project_count_fixtures`, …)
require external datasets (`phi-ag/rvt`, `magnetar-io/revit-test-datasets`) via
`RVT_SAMPLES_DIR` / `RVT_PROJECT_CORPUS_DIR`. Without those env vars
`tools/ci/verify-real-files.sh` omits them cleanly (and individual tests skip
when invoked directly with `cargo test`) — this is expected in the Cloud
environment, not a failure.

### Python bindings

```bash
. .venv/bin/activate
maturin develop --manifest-path rvt-py/Cargo.toml   # rebuild after Rust changes
python -c "import rvt; print(rvt.__version__)"
python -m pytest tests/python -v                    # corpus tests skip w/o RVT_SAMPLES_DIR
deactivate
```

The compiled extension lands at `python/rvt/_rvt.abi3.so` — it is a build
artifact and is git-ignored (`*.so`). Do not commit it.

### Viewer (WASM + Vite)

Rebuild the WASM package whenever the bindings (`rvt-wasm/src/lib.rs`) or the
library code they reach change, then use the viewer's pnpm scripts (pnpm at the version `packageManager` pins in `viewer/package.json`):

```bash
# From the repo root — build WASM into viewer/pkg/
wasm-pack build rvt-wasm --target web --out-dir ../viewer/pkg --out-name rvt

cd viewer
pnpm install --frozen-lockfile
pnpm run typecheck
pnpm run build         # static site -> viewer/dist
pnpm run dev --host    # dev server on port 5173 (the viewer-dev-server terminal)
```

The `viewer-dev-server` terminal runs `pnpm run dev --host` (on Antigravity,
after building the viewer), so the viewer is
reachable through Cursor Cloud's preview (`ports` in `.cursor/environment.json`),
Antigravity's live app preview, or a Codespace's forwarded port.
`vite.config.ts` pins `strictPort: true`, so if `5173` is taken the server fails
fast instead of silently moving ports.

Privacy invariant (VW1-21): the compiled WASM must import no network
primitives. Verify with:

```bash
node viewer/scripts/audit-wasm-imports.mjs
```

It checks every import of `viewer/pkg/rvt_bg.wasm` by name and by the body
of its shim in `viewer/pkg/rvt.js`, and fails on a network primitive, on an
import whose shim it cannot find, or when its own canary goes uncaught.

### Driving the viewer for manual testing

The dev server runs in the `viewer-dev-server` terminal (or start it with
`cd viewer && pnpm run dev`). To demonstrate it end-to-end:

1. Generate a fixture (see the `gen-fixture` command above), e.g.
   `/tmp/rvt-demo/demo.rvt`.
2. Open `http://localhost:5173/` in Chrome (use the `computerUse` subagent for
   GUI testing).
3. Click the **“Choose file…”** button (or drag-and-drop onto the page) and
   select the fixture. In the GTK file chooser you can type the absolute path
   directly (`/tmp/rvt-demo/demo.rvt`) and press Enter.
4. The parse runs in a Web Worker (WASM). Confirm the right-hand **File Status**
   panel updates — for a `year 2024` synthetic fixture it reports
   `Opened Revit 2024 · 13 streams`, `Schema and model streams found`, and
   `IFC · Scaffold · 25%`, matching the `rvt-inspect` CLI output on the same
   file.

Synthetic fixtures parse cleanly through the whole pipeline but decode as
`scaffold-only` (no validated building elements) — that is the expected result,
not a bug. Real element geometry requires the external corpora.

### Local quality gates

Day-to-day contributor gate (fmt / clippy / rustdoc / tests; optional flags for
viewer, corpus, ifcopenshell, deny, audit):

```bash
tools/check-local.sh                # required gates only
tools/check-local.sh --viewer       # + viewer typecheck/build
tools/check-local.sh --all-optional # every optional gate
```

Pre-push mirror of CI (same required gates, plus optional supply-chain / bench):

```bash
tools/quality.sh            # fmt, clippy -D warnings, rustdoc -D warnings, tests
tools/quality.sh --full     # the above plus `cargo bench --no-run`
```

Supply-chain checks (CI's `deny` and `audit` jobs) are optional locally and are
skipped by `quality.sh` when not installed. With `check-local.sh`, pass
`--deny` / `--audit` (those flags fail clearly if the tools are missing). To
install the tools once and invoke directly:

```bash
cargo install cargo-deny cargo-audit --locked
cargo deny check
cargo audit
```

### Running the corpus-dependent tests (optional)

Most integration tests skip without an external corpus. `git-lfs` is available
in this environment, so you can reproduce CI's corpus jobs by checking out the
same public datasets CI uses and pointing the env vars at them:

```bash
git clone --depth 1 https://github.com/phi-ag/rvt _corpus
git -C _corpus lfs pull
git clone --depth 1 https://github.com/magnetar-io/revit-test-datasets _project_corpus
git -C _project_corpus lfs pull

RVT_SAMPLES_DIR="$PWD/_corpus/examples/Autodesk" \
RVT_PROJECT_CORPUS_DIR="$PWD/_project_corpus/Revit" \
  tools/ci/verify-real-files.sh --release
```

`_corpus/` and `_project_corpus/` are git-ignored. These datasets are Autodesk-
owned samples that this repo deliberately does not redistribute (see
`SECURITY.md`), which is why they're fetched on demand rather than vendored.

### Self-verification

`.cursor/install.sh` ends with a smoke test — it generates a fixture, runs
`rvt-inspect`, and re-runs the WASM network-import audit — so a broken build
fails setup immediately rather than surfacing mid-session. `wasm-pack` is pinned
to `v0.14.0` to match CI, with a fallback to the upstream installer if the
pinned download is unavailable.

## Contributor invariants and CI gates

### Edition 2024, MSRV 1.87, and `#![forbid(unsafe_code)]`

- The workspace uses `edition = "2024"` with **MSRV `1.87`**. Do not use
  let-chains (`if a && let Some(x) = ...` or `if let ... && ...`), which require
  Rust `1.88` and fail the `msrv` CI job.
- Format with `cargo fmt --all -- --check` (or `rustfmt --edition 2024 --check <file>`).
- The root `rvt` crate enforces `#![forbid(unsafe_code)]` unconditionally; FFI
  code stays isolated in `rvt-py/` and `rvt-wasm/`.
- Use `--profile ci` (release optimizations without fat LTO) for fast local
  corpus checks, and check `fuzz/Cargo.toml` whenever changing public structs
  used by fuzz targets.

### PII guard and public hygiene

- The CI **PII guard** job scans tracked text files (`git grep -I`, excluding
  `.github/workflows/ci.yml` and `src/redact.rs`) for absolute local home paths
  (macOS, Linux, and Windows user directories), Autodesk OneDrive authoring
  paths, Autodesk build-server paths, and committed merge-conflict markers, and
  runs the repo's changelog, schema, API-doc, and unit-test-count hygiene
  checks. Never commit external or unlicensed `.rvt`/`.rfa` corpora; resolve
  them strictly through environment variables (`RVT_SAMPLES_DIR`,
  `RVT_PROJECT_CORPUS_DIR`, `RVT_NORDIC_LCA_DIR`, `RVT_R2025_DIR`,
  `RVT_SAMPLE_PROJECTS_DIR`, `RVT_FAMILY_2014_DIR`, `RVT_FAMILY_BLEND_DIR`,
  `RVT_FAMILY_2024`).
- Commits targeting `main` must be cryptographically signed and carry no
  automated co-author trailers.

### Verification and unit-test freeze

- Format decoders and file readers are verified end to end on real Revit files
  via `tools/ci/verify-real-files.sh` and the GitHub Actions **Measure**
  workflow (`.github/workflows/measure.yml`), which compares exports against
  Revit's own IFC exports and writes the `same-project gates` check run.
- `tools/ci/test-targets.txt` classifies every `tests/*.rs` target (including
  `local` targets and `local=` tests whose corpora are never present on CI
  runners) and declares each hosted target's `corpus=` requirements. When
  `RVT_REQUIRE_CORPUS=1` is set (as in CI), `tools/ci/verify-real-files.sh`
  fails loudly on any unexpected skip line from a selected test. Pass
  `--include-local` locally to exercise `local` targets and tests.
- The workspace unit-test count is frozen in `tools/ci/unit-test-counts.txt`
  (enforced by `tools/ci/unit-test-counts.py` in CI): 355 pure-helper Rust tests
  across 25 files, and since 2026-12-01 the tools' Python tests too (391 across
  12 files under `tools/`, each read against the pure-helper rule that day; the
  bindings' tests in `tests/python/` and the tools' end-to-end checks in
  `tests/tools/` are not counted). Only pure, I/O-free helpers may hold unit tests, and increasing the
  count requires explicit maintainer review.

### No arbitrary caps

- Do not add arbitrary hard-coded `MAX_*` ceilings that silently truncate, drop,
  or degrade valid elements, geometry, reference lists, or strings on large real
  `.rvt` models.
- Bounds against hostile input and OOM belong in configurable limit structs
  (`OpenLimits`, `WalkerLimits`, `GraphLimits`, `SavedMeshLimits`) with
  `*_with_limits` overrides and explicit errors or diagnostics.
- When an internal algorithmic guard is genuinely necessary (for example to
  prevent quadratic blow-up on crafted input), document the measured real-model
  basis beside the constant and report any hit explicitly in diagnostics rather
  than silently dropping data.

### Reverse-engineering layout

- New format probes belong in `probes/examples/` (`rvt-probes`, unpublished:
  `cargo run --profile ci -p rvt-probes --example <name>`).
- Research readers belong under `src/research/` behind the `unstable-research`
  feature (verify `RUSTDOCFLAGS="--cfg docsrs -D warnings" cargo +nightly doc --no-deps --all-features`
  so public research items do not link private types).
- Before merging any change to `src/` or the same-project gate files, run an
  unfiltered Measure workflow (`base=main`, `nordic=true`, `r2025=true`,
  `samples=true`, with no `ifc_flags`) and confirm `same-project gates` passes
  on a commit holding every change to `src/` or the gate files. A clean merge of
  `main` or later commits outside `src/` and the gate files do not invalidate
  that verdict; if only comment-only edits under `src/` follow a passing
  verdict, the verdict carries forward once a `scorers=none` Measure confirms
  the IFC exports are byte-identical.

