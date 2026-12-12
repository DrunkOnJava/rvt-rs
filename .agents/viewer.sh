#!/usr/bin/env bash
#
# The viewer half of the Antigravity Remote Agents setup, run by the
# viewer-dev-server terminal of .agents/environment.json once the install
# command has finished: it builds the WASM package and the viewer
# (RVT_SETUP_STEPS=viewer in .cursor/install.sh), then serves the viewer on
# port 5173. The install command builds only the Rust workspace, because
# Antigravity stops it about ten minutes in. The build's output goes to
# ~/viewer-setup.log as well, since the CLI shows no terminal tabs.

set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_ROOT"

export PATH="$HOME/.cargo/bin:$HOME/.local/bin:$PATH"
export RVT_BUILD_PROFILE="${RVT_BUILD_PROFILE:-ci}"
export RVT_WASM_PROFILE="${RVT_WASM_PROFILE:-dev}"
export RVT_SETUP_STEPS=viewer
# The image's own stable toolchain is kept, as .agents/install.sh keeps it.
if command -v rustup >/dev/null 2>&1; then
  export RVT_KEEP_RUST_TOOLCHAIN="${RVT_KEEP_RUST_TOOLCHAIN:-1}"
fi

LOG="$HOME/viewer-setup.log"
bash "$REPO_ROOT/.cursor/install.sh" 2>&1 | tee "$LOG"

cd viewer
exec pnpm run dev --host
