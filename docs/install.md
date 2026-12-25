# Install Guide

This guide covers the supported ways to install or run rvt-rs on a fresh
machine. Use [user-guide.md](user-guide.md) after installation to decide which
workflow fits your file.

**Publication status (as of 2026-12-23, release `v0.31.0`):**

| Channel | Status |
|---|---|
| **PyPI** (`rvt`) | **Published** — `pip install rvt` installs **0.31.0** (wheels for Linux x86_64 and aarch64 with glibc 2.17 or later, musl Linux x86_64 and aarch64, macOS Apple Silicon and Intel, and Windows x86_64, plus the sdist; see [the platform table](#python-package-from-pypi-available)) |
| **Prebuilt CLI binaries** (GitHub Releases) | **Published** — [v0.31.0](https://github.com/DrunkOnJava/rvt-rs/releases/tag/v0.31.0) carries archives for Linux (x86_64, aarch64), macOS (Apple Silicon, Intel) and Windows (x86_64), with `rvt-rs-mcp` beside the CLIs, plus `SHA256SUMS` and build attestations |
| **Container image** (`ghcr.io/drunkonjava/rvt-rs`) | **Published** — `ghcr.io/drunkonjava/rvt-rs:0.31.0`, `linux/amd64` + `linux/arm64`, with `rvt-rs-mcp`; see [Docker](#docker) |
| **crates.io** (`rvt`) | **Published** — `cargo install rvt --locked` installs **0.31.0** (the CLIs) and `cargo add rvt` adds the library |
| **crates.io** (`rvt-rs-mcp`) | **Published** — `cargo install rvt-rs-mcp --locked` installs **0.31.0**, the MCP server ([MCP Server](#mcp-server)) |
| **docs.rs** (`rvt`) | <https://docs.rs/rvt> (built by docs.rs after each crates.io publish) |

Each 0.31.0 channel was checked from what was published, on 2026-12-23.

- **crates.io** records the publish workflow's run (51452342892) and the tagged commit (`be6af8fa`) as the source of both `rvt` 0.31.0 and `rvt-rs-mcp` 0.31.0 (Trusted Publishing), and its page shows the 0.31.0 README.
- **docs.rs** had built `rvt` 0.31.0 when the channels were checked. `rvt-rs-mcp` is a binary crate and has no documentation there, as at 0.15.0.
- **The macOS arm64 archive** matched `SHA256SUMS`, and its build attestation names the release workflow at the tag. It converted Core Interior, Einhoven and RE1 Architecture into the same IFC as Measure's export of the tag (run 51452414937), line for line once the export time (`FILE_NAME`, `IFCOWNERHISTORY`) is set aside, with diagnostics byte-identical to Measure's. Its `rvt-rs-mcp` answers `server/discover`.
- **The PyPI wheel**, installed in a clean environment, converted the same three models into the same IFC as Measure's, with the same diagnostics as JSON (which `rvt_to_ifc_diagnostics` returns without indentation).
- **The container image**, whose attestation verifies, ran on `linux/amd64` and `linux/arm64` and converted RE1 Architecture into the same IFC as the archive, line for line without `FILE_NAME` and `IFCOWNERHISTORY` (4,799 lines each); its `rvt-rs-mcp` answers `server/discover`.
- **The release page** holds 15 files. `SHA256SUMS` lists the 13 that are not it or the bundle, each with the digest GitHub holds for it, and the 8 PyPI files carry the same sha256. `gh attestation verify --source-ref refs/tags/v0.31.0` passed on all 13 of them.
- **The deployed viewer** reports `rvt-rs 0.31.0`.
- **The publish workflow** also installed each wheel and opened a model on all seven wheel platforms, ran `cargo install` on the tagged source with the CLI sample smoke, and ran the viewer's load smoke on the built artifact (63 tests passed, 8 skipped, none failed). `cargo install` from crates.io itself was not run.

## Browser Viewer

No install is required for the hosted viewer:

1. Open <https://drunkonjava.github.io/rvt-rs/>.
2. Drop a `.rvt`, `.rfa`, `.rte`, or `.rft` file.
3. Confirm the File status panel before exporting.

The viewer is client-side only. It does not upload model bytes.

## Python Package From PyPI (available)

```bash
python -m venv .venv
. .venv/bin/activate
python -m pip install --upgrade pip
python -m pip install rvt
python -c "import rvt; print(rvt.__version__)"
```

Each wheel is one `abi3` build for CPython 3.8 and later.

| Platform | 0.2.0 | 0.3.0 to 0.31.0 |
|---|---|---|
| Linux x86_64 | glibc 2.35 or later (`manylinux_2_35`) | glibc 2.17 or later (`manylinux2014`) |
| Linux aarch64 (Graviton, Raspberry Pi 4/5, Docker on Apple Silicon) | none | glibc 2.17 or later |
| Alpine and other musl Linux, x86_64 and aarch64 | none | musl 1.2 or later (`musllinux_1_2`) |
| macOS Apple Silicon | 11 or later | 11 or later |
| macOS Intel | none | 10.12 or later |
| Windows x86_64 | yes | yes |

Where no wheel fits, pip builds the sdist instead, and that needs a Rust
toolchain (`rustup`, stable). With 0.2.0 that included RHEL / Rocky / Alma 8
and 9, Amazon Linux 2023, Debian 11 and Ubuntu 20.04, which 0.3.0's
manylinux2014 wheels cover. If `pip install rvt`
starts compiling Rust, that is why. Install Rust first, or use the prebuilt
CLI archives or the container image below.

Smoke test after installation:

```bash
python - <<'PY'
import json
import rvt

path = "path/to/model.rvt"
f = rvt.RevitFile(path)
print("version:", f.version)
print(json.loads(f.export_diagnostics_json())["confidence"]["level"])
PY
```

## Rust CLI From crates.io

The Cargo package name is `rvt`, published from 0.3.0 on. It needs a stable
Rust toolchain (1.87 or later):

```bash
cargo install rvt --locked
rvt-inspect --version
rvt-ifc --help
```

With `--features fast-alloc` the CLIs use mimalloc, as the archives and wheels of a release
after 0.31.0 do. It needs a C compiler. It makes the export of a large model a fifth to a
third faster on Alpine or another musl Linux, a sixth to a quarter on Windows and a tenth to
a fifth on glibc, and takes more memory there. On macOS a large model takes about as long as
without it, and less memory.

The library API is documented at <https://docs.rs/rvt>; `cargo add rvt` adds
it to a project.

## MCP Server

`rvt-rs-mcp` is a local, read-only [Model Context Protocol](https://modelcontextprotocol.io)
server over stdio, so an agent can ask about a Revit file with no Revit
install and no network. It is a crate of its own and needs Rust 1.88 or later
to build (the other tools need 1.87). From v0.14.0 the prebuilt archives and
the container image carry it beside the CLIs, and crates.io has it:

```bash
cargo install rvt-rs-mcp --locked
rvt-rs-mcp --version
```

From a checkout of `main`, `cargo install --path rvt-mcp --locked`.

[`mcp.md`](mcp.md) has the client configuration and the tools.

## Prebuilt Binaries (GitHub Releases)

Every tagged release from v0.2.0 on attaches ready-to-run archives of
all the CLIs (`rvt-info`, `rvt-inspect`, `rvt-ifc`, …) to its page under
<https://github.com/DrunkOnJava/rvt-rs/releases>. No Rust toolchain is
needed. In the archive names `<tag>` is the release tag with its `v`
(`rvt-rs-v0.31.0-x86_64-unknown-linux-musl.tar.gz`); the wheel and the
container image name the version without it (`0.31.0`). The release page also
carries the Python wheels, the sdist (the files PyPI gets) and the
provenance bundle (`rvt-rs-<tag>.intoto.jsonl`). From v0.16.1, `SHA256SUMS`
lists every file on the page but itself and the bundle, wheels and sdist
included, and the bundle attests each of them and `SHA256SUMS` itself; up to
v0.15.0 both cover the CLI archives only (#1466). The wheels on PyPI also
carry PEP 740 attestations from trusted publishing.

| Platform | Archive |
|---|---|
| Linux x86_64 (static, any distribution) | `rvt-rs-<tag>-x86_64-unknown-linux-musl.tar.gz` |
| Linux arm64 (static, any distribution) | `rvt-rs-<tag>-aarch64-unknown-linux-musl.tar.gz` |
| macOS Apple silicon | `rvt-rs-<tag>-aarch64-apple-darwin.tar.gz` |
| macOS Intel | `rvt-rs-<tag>-x86_64-apple-darwin.tar.gz` |
| Windows x86_64 | `rvt-rs-<tag>-x86_64-pc-windows-msvc.zip` |

Each archive holds the binaries plus `README.md`, `LICENSE` and `NOTICE`.
Download `SHA256SUMS` from the same release and check the archive before
unpacking:

```bash
# Linux / macOS
shasum -a 256 -c SHA256SUMS --ignore-missing
tar -xzf rvt-rs-<tag>-<target>.tar.gz
./rvt-rs-<tag>-<target>/rvt-info --version
```

```powershell
# Windows (PowerShell): compare with the line for your archive in SHA256SUMS
Get-FileHash .\rvt-rs-<tag>-x86_64-pc-windows-msvc.zip -Algorithm SHA256
Expand-Archive .\rvt-rs-<tag>-x86_64-pc-windows-msvc.zip -DestinationPath .
.\rvt-rs-<tag>-x86_64-pc-windows-msvc\rvt-info.exe --version
```

Each archive also carries a GitHub build-provenance attestation, which
proves it was built by this repository's release workflow from the tagged
commit. Check it with the GitHub CLI, naming the tag's ref: `-R` alone also
accepts an attestation from a manual run of the workflow on a branch, which
signs files that were never released.

```bash
gh attestation verify rvt-rs-<tag>-<target>.tar.gz -R DrunkOnJava/rvt-rs --source-ref refs/tags/<tag>
```

From v0.16.1 the page's wheels and sdist carry one as well
(`gh attestation verify rvt-<version>-<wheel tags>.whl -R DrunkOnJava/rvt-rs --source-ref refs/tags/<tag>`,
`gh attestation verify rvt-<version>.tar.gz -R DrunkOnJava/rvt-rs --source-ref refs/tags/<tag>`),
and so does `SHA256SUMS`, so verifying that single file and then running the
`shasum` check above on the files you downloaded checks each of them.

The binaries are not code-signed. On macOS, a browser download is
quarantined by Gatekeeper; clear it for the unpacked folder with
`xattr -dr com.apple.quarantine rvt-rs-<tag>-<target>`. On Windows,
SmartScreen may ask for confirmation the first time.

To run the tools from anywhere, move the folder somewhere permanent and add
it to your `PATH`.

Between releases, any commit can be built the same way from the **Release
binaries** workflow (Actions tab → Release binaries → Run workflow); the
archives are attached to that run as artifacts.

## Docker

Every tagged release from v0.2.0 on also publishes a container image
holding the same static Linux binaries, for `linux/amd64` and `linux/arm64`:
`ghcr.io/drunkonjava/rvt-rs:<version>` (the tag without its `v`, as
`0.31.0`) and, for a final release, `ghcr.io/drunkonjava/rvt-rs:latest`. It is a distroless image of about the
binaries' size, with no shell and no package manager. The working directory
is `/data`, so mount the folder holding the model there:

```bash
docker run --rm -v "$PWD:/data" --user "$(id -u):$(id -g)" \
  ghcr.io/drunkonjava/rvt-rs rvt-info model.rvt
docker run --rm -v "$PWD:/data" --user "$(id -u):$(id -g)" \
  ghcr.io/drunkonjava/rvt-rs rvt-ifc model.rvt -o model.ifc
```

`--user` makes files the tools write owned by you rather than by the image's
default non-root user. Without a command the image prints `rvt-info --help`.

The image carries a build-provenance attestation too:

```bash
gh attestation verify oci://ghcr.io/drunkonjava/rvt-rs:<version> -R DrunkOnJava/rvt-rs
```

To build the image yourself, stage the release's Linux archives and build
from `docker/`:

```bash
gh release download <tag> --repo DrunkOnJava/rvt-rs -p '*linux-musl*' -p SHA256SUMS -D dist
docker/stage.sh dist
docker buildx build --platform linux/amd64,linux/arm64 -f docker/Dockerfile docker/context
```

## Build From Source

Use the source path for Rust CLIs (and for testing unreleased commits).

```bash
git clone https://github.com/DrunkOnJava/rvt-rs
cd rvt-rs
cargo build --release
./target/release/rvt-inspect --version
```

Run a local source smoke test:

```bash
./target/release/rvt-inspect path/to/model.rvt
./target/release/rvt-ifc path/to/model.rvt -o model.ifc --mode strict \
  --diagnostics model.diagnostics.json
```

## Build Python From Source

Use `maturin` when testing Python bindings from a source checkout:

```bash
python -m venv .venv
. .venv/bin/activate
python -m pip install --upgrade pip maturin
maturin develop --manifest-path rvt-py/Cargo.toml
python -c "import rvt; print(rvt.__version__)"
```

Build a wheel instead of installing into the active environment:

```bash
maturin build --release --manifest-path rvt-py/Cargo.toml --out dist
python -m pip install dist/rvt-*.whl
```

## Build The Viewer Locally

The viewer needs a WASM package and Node dependencies:

```bash
wasm-pack build rvt-wasm --target web --out-dir ../viewer/pkg --out-name rvt
cd viewer
pnpm install --frozen-lockfile
pnpm run typecheck
pnpm run build
```

`pnpm run build` writes the static site to `viewer/dist`. Use
`pnpm run dev` for local development. pnpm is the version `packageManager`
pins in `viewer/package.json`.

## Post-Publish Verification

Release managers should verify every published artifact from a clean shell. The
full release gate is in [release-checklist.md](release-checklist.md); the short
post-publish smoke is:

```bash
# Only after crates.io publish succeeds:
cargo install rvt --version X.Y.Z --locked
rvt-inspect --version
# Once the crate is on crates.io (RELEASE.md, step 8):
cargo install rvt-rs-mcp --version X.Y.Z --locked
rvt-rs-mcp --version

python -m venv /tmp/rvt-release-smoke
. /tmp/rvt-release-smoke/bin/activate
python -m pip install --upgrade pip
python -m pip install "rvt==X.Y.Z"
python -c "import rvt; print(rvt.__version__)"
```

Then open <https://drunkonjava.github.io/rvt-rs/> and confirm the viewer loads.
If a sample file is available, run `rvt-inspect` and the viewer diagnostics
download against the same file and compare the failure mode.

Do **not** mark docs.rs as PASS unless `https://docs.rs/rvt/X.Y.Z/rvt/`
returns HTTP 200.
