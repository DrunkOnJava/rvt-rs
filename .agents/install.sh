#!/usr/bin/env bash
#
# Idempotent bootstrap for Antigravity Remote Agents and generic Linux cloud
# environments. Prepares host prerequisites (Debian/Ubuntu build headers,
# pinned SHA-256-verified rustup if absent, user-space pnpm via corepack),
# defaults to the fast optimized build profiles (`ci` native, `dev` WASM) used
# by Codespaces, and delegates the shared Rust/Python/WASM build and smoke test
# to `.cursor/install.sh`.
#
# Antigravity stopped this install about 590 s in on its two-core image
# (measured 2026-12-09 UTC, before the viewer was built), so here it builds only
# the Rust workspace and the Python bindings (RVT_SETUP_STEPS=workspace); the
# viewer-dev-server terminal builds the viewer and then serves it
# (.agents/viewer.sh). Set RVT_SETUP_STEPS=all to build everything here.

set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_ROOT"

export PATH="$HOME/.cargo/bin:$HOME/.local/bin:$PATH"
export RVT_BUILD_PROFILE="${RVT_BUILD_PROFILE:-ci}"
export RVT_WASM_PROFILE="${RVT_WASM_PROFILE:-dev}"
export RVT_SETUP_STEPS="${RVT_SETUP_STEPS:-workspace}"

log() { printf '\n=== %s (%s) ===\n' "$1" "$(date -u +%H:%M:%S)"; }

# --- 1. System packages on Debian/Ubuntu -----------------------------------
if command -v apt-get >/dev/null 2>&1; then
  log "System build prerequisites"
  NEED_APT=()
  for pkg in build-essential ca-certificates curl git-lfs libssl-dev pkg-config python3-dev python3-venv; do
    dpkg -s "$pkg" >/dev/null 2>&1 || NEED_APT+=("$pkg")
  done
  if [ "${#NEED_APT[@]}" -gt 0 ]; then
    if [ "$(id -u)" -eq 0 ]; then
      DEBIAN_FRONTEND=noninteractive apt-get update -y
      DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends "${NEED_APT[@]}"
    elif command -v sudo >/dev/null 2>&1; then
      sudo env DEBIAN_FRONTEND=noninteractive apt-get update -y
      sudo env DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends "${NEED_APT[@]}"
    else
      echo "Missing apt packages (${NEED_APT[*]}) and neither root nor sudo is available." >&2
      exit 1
    fi
  else
    echo "already present"
  fi
fi

if command -v git-lfs >/dev/null 2>&1 && [ -e "$REPO_ROOT/.git" ]; then
  git lfs install --local >/dev/null 2>&1 || true
fi

# --- 2. Host runtimes (Python, Node, user-space pnpm) ----------------------
for cmd in python3 node; do
  if ! command -v "$cmd" >/dev/null 2>&1; then
    echo "Required runtime '$cmd' is not installed on PATH." >&2
    exit 1
  fi
done

if ! command -v pnpm >/dev/null 2>&1 && command -v corepack >/dev/null 2>&1; then
  log "Enable pnpm via corepack in \$HOME/.local/bin"
  mkdir -p "$HOME/.local/bin"
  corepack enable --install-directory "$HOME/.local/bin" pnpm
fi

# --- 3. Pinned rustup bootstrap (only if rustup is absent) -----------------
# Matches the repository's supply-chain policy: never pipe an unverified URL
# into sh. Verify rustup-init against the official release archive SHA-256.
RUSTUP_INIT_VERSION="1.29.3"
if ! command -v rustup >/dev/null 2>&1; then
  log "Install rustup ${RUSTUP_INIT_VERSION}"
  os="$(uname -s)"
  arch="$(uname -m)"
  if [ "$os" != "Linux" ]; then
    echo "rustup is not installed; install rustup for ${os} (${arch}) and rerun." >&2
    exit 1
  fi
  case "$arch" in
    x86_64)  sha256="b1c8cb14e30889e7e2999e6b69e62d9e9b9ffc0f4df8180564d306d9680e6c55" ;;
    aarch64) sha256="9f608c142e0e38a78957d0661ba1dfaf0b6fb37184cfaa4b9a0aa57af6184282" ;;
    *) echo "no pinned rustup-init ${RUSTUP_INIT_VERSION} for ${arch}" >&2; exit 1 ;;
  esac
  url="https://static.rust-lang.org/rustup/archive/${RUSTUP_INIT_VERSION}/${arch}-unknown-linux-gnu/rustup-init"
  tmp="$(mktemp -d)"
  trap 'rm -rf "$tmp"' EXIT
  if curl -fsSL "$url" -o "$tmp/rustup-init" \
     && echo "${sha256}  $tmp/rustup-init" | sha256sum -c -; then
    chmod 0755 "$tmp/rustup-init"
    "$tmp/rustup-init" -y --profile minimal --default-toolchain none
    rm -rf "$tmp"
    trap - EXIT
  else
    echo "rustup-init ${RUSTUP_INIT_VERSION}: download failed or SHA-256 differs" >&2
    exit 1
  fi
  export PATH="$HOME/.cargo/bin:$PATH"
else
  # A rustup the image ships keeps its stable toolchain when that meets the
  # MSRV: updating it in place fails on the image's overlay filesystem
  # ("Invalid cross-device link", seen on Antigravity Remote Agents).
  export RVT_KEEP_RUST_TOOLCHAIN="${RVT_KEEP_RUST_TOOLCHAIN:-1}"
fi

# --- 4. Delegate to the single shared build & smoke script -----------------
exec bash "$REPO_ROOT/.cursor/install.sh"
