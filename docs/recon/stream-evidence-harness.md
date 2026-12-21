# Stream-evidence harness (Discussion #112 / issue #151)

Reusable **control vs experimental** page-stripping evidence tool for
checksum-paged Revit CFB streams. Finding reported by
[@STE1200](https://github.com/STE1200) (Steffen) in
[Discussion #112](https://github.com/DrunkOnJava/rvt-rs/discussions/112);
tracked as [#151](https://github.com/DrunkOnJava/rvt-rs/issues/151).

The control arm inflates the bytes as they are stored. The experimental arm
inflates what `rvt::stream_layout` leaves of them, which is what the crate's
readers inflate. Until 2026-12-21 the harness held its own copy of that code
(RE-518).

## Package

| Path | Role |
|------|------|
| `tools/stream_evidence/` | Library + `stream-evidence` CLI |
| `examples/stream_evidence.rs` | Discoverability shim → same CLI |
| `docs/recon/stream-evidence-harness.md` | This note |

## The layout

Each full stored page is **64,896** bytes of data and **353** that are not
(**65,249** in all). The 353 are left out before the inflate; with them in, it can
end without an error and give garbage from there on. RE-518 derives the layout
from file bytes.

## Run

```bash
cargo run -p stream-evidence --release -- \
  --file corpus/tier1/architectural-2024/architectural-2024.rvt \
  --stream Formats/Latest \
  -o /tmp/tier1_formats.json

# Project corpus (local only; not redistributed):
cargo run -p stream-evidence --release -- \
  --file _project_corpus/Revit/2024_Core_Interior.rvt \
  --stream Formats/Latest \
  -o /tmp/core_interior_formats.json
```

Omit `--stream` to analyze every suspected checksum-paged non-empty stream
(`Formats/Latest`, `Global/*` table streams, `Partitions/N`).

## JSON fields

Top-level `EvidenceReport`:

- `file`: `release`, `file_type`, `sample_hash_sha256`, `provenance`, `credit`
- `streams[]`:
  - `stream_name`, `page_layout` (stored lengths, suspected page counts /
    boundaries, per-page payload + tail lengths)
  - `control` / `experimental` arms: prepared lengths, gzip offsets,
    per-member decompressed lengths, consumed-byte counts, trailer results,
    parser results (`Formats/Latest` schema summary), failure offsets
  - `comparison`: equality, length delta, first divergence offset

## Library use from probes

```rust
use stream_evidence::{analyze_file, analyze_stored_stream};

let report = analyze_file(path, Some(&["Formats/Latest".into()]), false, false)?;
let stream = analyze_stored_stream("Formats/Latest", &stored_bytes);
```

## Provenance / clean-room

- Synthetic tier1 fixtures: license-free `gen-fixture` output under
  `corpus/tier1/`.
- External corpora (`_project_corpus/`, `_corpus/`): probe locally only;
  do not commit Autodesk sample bytes (see `SECURITY.md`).
