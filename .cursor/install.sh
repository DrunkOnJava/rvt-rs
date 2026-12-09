#!/usr/bin/env bash
#
# Idempotent bootstrap for the rvt-rs development environment.
#
# Sets up all three buildable components:
#   1. Rust core library + CLI binaries (needs Rust >= 1.87, the MSRV)
#   2. Python bindings (maturin + pyo3, built into a local venv)
#   3. WebAssembly viewer (wasm-pack -> viewer/pkg + Vite/pnpm)
#
# Safe to re-run: every step converges to the same state and skips work that
# is already done. Runs after the repository is checked out.
#
# RVT_SETUP_STEPS picks what to build: `all` (the default), `workspace` (the
# Rust workspace, the Python bindings and the fixture smoke) or `viewer` (the
# WASM package, the viewer and its import audit). The toolchain steps run for
# each. Antigravity stops its install command about ten minutes in, so there
# .agents/install.sh builds the workspace and the viewer-dev-server terminal
# builds the viewer (.agents/viewer.sh).

set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_ROOT"
BUILD_PROFILE="${RVT_BUILD_PROFILE:-release}"
case "$BUILD_PROFILE" in release|ci|dev) ;; *) echo "Unsupported build profile: $BUILD_PROFILE" >&2; exit 1 ;; esac
WASM_PROFILE="${RVT_WASM_PROFILE:-release}"
case "$WASM_PROFILE" in release|dev) ;; *) echo "Unsupported WASM profile: $WASM_PROFILE" >&2; exit 1 ;; esac
STEPS="${RVT_SETUP_STEPS:-all}"
case "$STEPS" in all|workspace|viewer) ;; *) echo "Unsupported RVT_SETUP_STEPS: $STEPS" >&2; exit 1 ;; esac
BIN_DIR="${CARGO_TARGET_DIR:-$REPO_ROOT/target}/$BUILD_PROFILE"
[ "$BUILD_PROFILE" != dev ] || BIN_DIR="${CARGO_TARGET_DIR:-$REPO_ROOT/target}/debug"

# Each step prints the clock and the seconds since this script started, so a
# setup that a platform stops part-way says which step it was in.
log() { printf '\n=== %s (%s, %ss) ===\n' "$1" "$(date -u +%H:%M:%S)" "$SECONDS"; }
builds() { [ "$STEPS" = all ] || [ "$STEPS" = "$1" ]; }

# --- 1. System packages ----------------------------------------------------
# python3-venv: stdlib venv is not shipped by default on Debian/Ubuntu.
log "System packages (python3-venv)"
if command -v apt-get >/dev/null 2>&1; then
  NEED_APT=()
  dpkg -s python3-venv >/dev/null 2>&1 || NEED_APT+=(python3-venv)
  if [ "${#NEED_APT[@]}" -gt 0 ]; then
    sudo apt-get update -y
    sudo apt-get install -y "${NEED_APT[@]}"
  else
    echo "already present"
  fi
fi

# --- 2. Rust toolchain -----------------------------------------------------
# The crate is edition 2024 with rust-version = 1.87; install and default to
# the stable channel and make sure the wasm target + fmt/clippy are present.
log "Rust toolchain (stable + wasm32 target)"
# RVT_KEEP_RUST_TOOLCHAIN (set by .agents/install.sh when the image ships
# rustup) keeps an installed stable toolchain that meets Cargo.toml's
# rust-version instead of updating it: updating a toolchain that lives in a
# container image's own layer fails on overlayfs with "Invalid cross-device
# link" while rustup moves the old component aside (Antigravity Remote Agents).
keep_toolchain=""
if [ -n "${RVT_KEEP_RUST_TOOLCHAIN:-}" ]; then
  need_minor="$(sed -n 's/^rust-version = "1\.\([0-9]*\)"/\1/p' Cargo.toml | head -n 1)"
  have_minor="$(rustup run stable rustc --version 2>/dev/null | sed -n 's/^rustc 1\.\([0-9]*\)\..*/\1/p' || true)"
  if [ -n "$need_minor" ] && [ -n "$have_minor" ] && [ "$have_minor" -ge "$need_minor" ]; then
    keep_toolchain=1
    echo "keeping the installed stable toolchain ($(rustup run stable rustc --version))"
  fi
fi
[ -n "$keep_toolchain" ] || rustup toolchain install stable --profile minimal --no-self-update
rustup default stable
rustup component add rustfmt clippy
rustup target add wasm32-unknown-unknown
rustc --version

# --- 3. wasm-pack ----------------------------------------------------------
# Pin to the same version CI uses (deploy-viewer.yml) so the WASM output
# is byte-for-byte comparable and doesn't drift between local and CI. The
# download is checked against the SHA-256 GitHub publishes for the release
# asset; setup stops rather than run an installer it cannot check.
WASM_PACK_VERSION="v0.14.0"
log "wasm-pack ${WASM_PACK_VERSION}"
if command -v wasm-pack >/dev/null 2>&1 && \
   [ "$(wasm-pack --version)" = "wasm-pack ${WASM_PACK_VERSION#v}" ]; then
  echo "already installed"
else
  arch="$(uname -m)"
  case "$arch" in
    x86_64) sha256="278a8d668085821f4d1a637bd864f1713f872b0ae3a118c77562a308c0abfe8d" ;;
    aarch64) sha256="5941c7b05060440ff37ee50fe9009a408e63fa5ba607a3b0736f5a887ec5f2ca" ;;
    *) echo "no pinned wasm-pack ${WASM_PACK_VERSION} for ${arch}" >&2; exit 1 ;;
  esac
  pkg="wasm-pack-${WASM_PACK_VERSION}-${arch}-unknown-linux-musl"
  url="https://github.com/rustwasm/wasm-pack/releases/download/${WASM_PACK_VERSION}/${pkg}.tar.gz"
  tmp="$(mktemp -d)"
  if curl -fsSL "$url" -o "$tmp/wasm-pack.tar.gz" \
     && echo "${sha256}  $tmp/wasm-pack.tar.gz" | sha256sum -c - \
     && tar -xzf "$tmp/wasm-pack.tar.gz" -C "$tmp"; then
    dest_dir="$(dirname "$(command -v cargo)")"
    if [ -w "$dest_dir" ]; then
      install -m 0755 "$tmp/$pkg/wasm-pack" "$dest_dir/wasm-pack"
    else
      sudo install -m 0755 "$tmp/$pkg/wasm-pack" "$dest_dir/wasm-pack"
    fi
    rm -rf "$tmp"
  else
    echo "wasm-pack ${WASM_PACK_VERSION}: the download failed or its SHA-256 differs" >&2
    exit 1
  fi
fi
wasm-pack --version

# --- 3b. wasm-bindgen ------------------------------------------------------
# wasm-pack builds the wasm-bindgen CLI that Cargo.lock pins with `cargo
# install` when none of that version is on PATH, which on Antigravity's two
# cores took its setup past its time limit (a by-hand setup that built it took
# 767 s in all; split, with the prebuilt binary, 584 s). Install
# the prebuilt binary instead, as CI does (.github/actions/wasm-tools), checked
# against the SHA-256 the release publishes. Whatever stops that (Cargo.lock
# moved past the version pinned here, an architecture with no pinned binary,
# a failed download or checksum, no way to write the binary next to cargo),
# setup prints why and goes on: wasm-pack then fetches or builds the CLI
# itself, as before (on Antigravity it builds it), and setup only takes longer. On a lock bump, update the version and
# both checksums.
WASM_BINDGEN_VERSION="0.2.118"
log "wasm-bindgen ${WASM_BINDGEN_VERSION}"
bindgen_from_source() { echo "$1: wasm-pack will fetch or build wasm-bindgen ${locked_bindgen:-(none)} itself (building it takes minutes)"; }
locked_bindgen="$(awk '/^name = "wasm-bindgen"$/ { getline; gsub(/version = |"/, ""); print; exit }' Cargo.lock)"
if [ "$locked_bindgen" != "$WASM_BINDGEN_VERSION" ]; then
  bindgen_from_source "Cargo.lock pins wasm-bindgen ${locked_bindgen:-(none)} and this script ${WASM_BINDGEN_VERSION} (update WASM_BINDGEN_VERSION and its checksums here)"
elif command -v wasm-bindgen >/dev/null 2>&1 && \
     [ "$(wasm-bindgen --version)" = "wasm-bindgen ${WASM_BINDGEN_VERSION}" ]; then
  echo "already installed"
else
  arch="$(uname -m)"
  case "$arch" in
    x86_64) sha256="00b519c9fc2d6e087265da1a00f29160bfcc6a823993482bc2e691910287427b" ;;
    aarch64) sha256="9e24def44a4af4e976555637d310398ed1ac2875ab501c2eb1d434fd85904ea9" ;;
    *) sha256="" ;;
  esac
  pkg="wasm-bindgen-${WASM_BINDGEN_VERSION}-${arch}-unknown-linux-musl"
  url="https://github.com/wasm-bindgen/wasm-bindgen/releases/download/${WASM_BINDGEN_VERSION}/${pkg}.tar.gz"
  dest_dir="$(dirname "$(command -v cargo)")"
  tmp="$(mktemp -d)"
  if [ -z "$sha256" ]; then
    bindgen_from_source "no pinned wasm-bindgen ${WASM_BINDGEN_VERSION} for ${arch}"
  elif ! { curl -fsSL "$url" -o "$tmp/wasm-bindgen.tar.gz" \
           && echo "${sha256}  $tmp/wasm-bindgen.tar.gz" | sha256sum -c - \
           && tar -xzf "$tmp/wasm-bindgen.tar.gz" -C "$tmp"; }; then
    bindgen_from_source "the wasm-bindgen ${WASM_BINDGEN_VERSION} download failed or its SHA-256 differs"
  elif [ -w "$dest_dir" ] && install -m 0755 "$tmp/$pkg/wasm-bindgen" "$dest_dir/wasm-bindgen"; then
    wasm-bindgen --version
  elif command -v sudo >/dev/null 2>&1 && sudo install -m 0755 "$tmp/$pkg/wasm-bindgen" "$dest_dir/wasm-bindgen"; then
    wasm-bindgen --version
  else
    bindgen_from_source "wasm-bindgen could not be written to ${dest_dir}"
  fi
  rm -rf "$tmp"
fi

if builds workspace; then
  # --- 4. Build the Rust workspace (library + CLI binaries) ----------------
  log "cargo build --locked --profile $BUILD_PROFILE"
  cargo build --locked --profile "$BUILD_PROFILE"

  # --- 5. Python bindings --------------------------------------------------
  log "Python venv + maturin develop"
  if [ ! -d .venv ]; then
    python3 -m venv .venv
  fi
  # shellcheck disable=SC1091
  . .venv/bin/activate
  python -m pip install --require-hashes -r tools/ci/requirements-dev.txt
  maturin_args=()
  if [ -n "${RVT_BUILD_PROFILE:-}" ]; then
    maturin_args+=(--profile "$BUILD_PROFILE")
  fi
  maturin develop --locked --manifest-path rvt-py/Cargo.toml "${maturin_args[@]}"
  python -c "import rvt; print('rvt (python):', rvt.__version__)"
  deactivate

  # --- 6. Self-verification smoke ------------------------------------------
  # Prove the freshly built artifacts actually work before this snapshot is
  # blessed. A broken build fails here (and fails the environment build)
  # rather than surfacing later inside an agent session.
  log "Smoke test (fixture -> rvt-inspect)"
  SMOKE_DIR="$(mktemp -d)"
  "$BIN_DIR/gen-fixture" smoke \
    --classes Wall,Level,Project --element-count 5 --year 2024 \
    --output "$SMOKE_DIR/smoke.rvt"
  "$BIN_DIR/rvt-inspect" "$SMOKE_DIR/smoke.rvt" >/dev/null
  echo "  rvt-inspect: OK"
  rm -rf "$SMOKE_DIR"
fi

if builds viewer; then
  # --- 7. WebAssembly viewer -----------------------------------------------
  log "Build WASM package into viewer/pkg"
  wasm-pack build rvt-wasm --"$WASM_PROFILE" --target web --out-dir ../viewer/pkg --out-name rvt -- --locked

  log "Viewer pnpm dependencies + type check + build"
  (
    cd viewer
    # pnpm at the version viewer/package.json pins in `packageManager`,
    # through Node's corepack, which checks the package it downloads.
    if ! command -v pnpm >/dev/null 2>&1; then
      corepack enable pnpm || {
        echo "corepack could not enable $(node -p 'require("./package.json").packageManager'); install it and rerun" >&2
        exit 1
      }
    fi
    pnpm install --frozen-lockfile
    pnpm run typecheck
    pnpm run build
  )

  # VW1-21 privacy invariant: the viewer WASM must import no network
  # primitives.
  log "WASM import audit"
  node viewer/scripts/audit-wasm-imports.mjs
fi

log "rvt-rs environment ready ($STEPS)"
