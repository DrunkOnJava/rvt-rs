//! `rvt-write` — apply stream-level patches to a Revit file and verify
//! the round-trip.
//!
//! The command-line front end that ties together:
//!
//! - [`rvt::writer::write_with_patches_verified`]
//! - [`rvt::compression::validate_truncated_gzip_round_trip`]
//! - [`rvt::round_trip::verify_instance_round_trip`]
//!
//! Workflow: the user supplies a JSON manifest of stream patches + a
//! source .rvt/.rfa, the writer applies them to a new output path, and
//! the verifier confirms each patched stream's decompressed bytes
//! match what the user asked for. Exit 0 on success, non-zero on
//! failure with the first diverging stream + offset printed.
//!
//! # Patch manifest JSON
//!
//! ```json
//! {
//!   "patches": [
//!     {
//!       "stream_name": "Formats/Latest",
//!       "new_decompressed_base64": "<base64-encoded bytes>",
//!       "framing": "RawGzipFromZero"
//!     },
//!     {
//!       "stream_name": "Global/Latest",
//!       "new_decompressed_base64": "<base64-encoded bytes>",
//!       "framing": "CustomPrefix8"
//!     }
//!   ]
//! }
//! ```
// Tracker: WRT-13, WRT-11, WRT-04.

#[path = "../allocator.rs"]
mod allocator;

use clap::Parser;
use rvt::writer::{StreamFraming, StreamPatch, write_with_patches_verified};
use serde::Deserialize;
use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser, Debug)]
#[command(
    name = "rvt-write",
    version,
    about = "Apply stream-level patches to a Revit file and verify the round-trip",
    after_help = "Examples:\n  \
        rvt-write --src in.rvt --dst out.rvt --patches patches.json\n  \
        rvt-write --src in.rvt --dst out.rvt --patches patches.json --dry-run"
)]
struct Cli {
    /// Source Revit file path.
    #[arg(short, long)]
    src: PathBuf,

    /// Destination Revit file path. Written atomically; a mid-write
    /// failure leaves the source untouched.
    #[arg(short, long)]
    dst: PathBuf,

    /// Path to a JSON patch manifest. Each entry describes one
    /// stream to replace. Required unless `--dry-run` is set.
    #[arg(short = 'p', long)]
    patches: Option<PathBuf>,

    /// Validate the patch manifest + source file without writing
    /// anything. Exits 0 when the manifest is well-formed and the write
    /// would not be refused: every listed stream exists in `src`, is stored
    /// as the patch frames it, and fits the stored page. Without
    /// `--patches` it checks that `src` opens.
    #[arg(long)]
    dry_run: bool,

    /// Print the verification report even on success. Off by
    /// default (the successful exit code is the signal); enable
    /// when scripting a diagnostic pipeline that wants per-stream
    /// detail.
    #[arg(long)]
    verbose: bool,
}

#[derive(Deserialize, Debug)]
struct PatchManifest {
    patches: Vec<ManifestPatch>,
}

#[derive(Deserialize, Debug)]
struct ManifestPatch {
    stream_name: String,
    /// Base64-encoded bytes. Preferred over inlined arrays so the
    /// JSON stays compact for multi-kilobyte patches.
    #[serde(default)]
    new_decompressed_base64: Option<String>,
    /// Inline byte array (alternative to base64). Accepts `[0, 1,
    /// 2, ...]` for tiny patches.
    #[serde(default)]
    new_decompressed: Option<Vec<u8>>,
    framing: ManifestFraming,
}

#[derive(Deserialize, Debug, Clone, Copy)]
#[serde(rename_all = "PascalCase")]
enum ManifestFraming {
    RawGzipFromZero,
    CustomPrefix8,
    Verbatim,
}

impl From<ManifestFraming> for StreamFraming {
    fn from(m: ManifestFraming) -> Self {
        match m {
            ManifestFraming::RawGzipFromZero => Self::RawGzipFromZero,
            ManifestFraming::CustomPrefix8 => Self::CustomPrefix8,
            ManifestFraming::Verbatim => Self::Verbatim,
        }
    }
}

fn decode_base64(s: &str) -> Result<Vec<u8>, String> {
    // Minimal base64 decoder — avoid adding a crate dep for a
    // single helper. Standard alphabet, with or without trailing
    // `=` padding.
    let lookup = |c: u8| -> Option<u8> {
        match c {
            b'A'..=b'Z' => Some(c - b'A'),
            b'a'..=b'z' => Some(c - b'a' + 26),
            b'0'..=b'9' => Some(c - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    };
    let bytes: Vec<u8> = s.bytes().filter(|c| !c.is_ascii_whitespace()).collect();
    // `=` pads only the end, and a group of n characters (2 to 4) holds
    // n - 1 bytes: a last group read as three bytes whatever its length, or
    // an `=` inside the text read as zeros, patches the stream with bytes
    // the manifest never gave.
    let data = bytes
        .strip_suffix(b"==")
        .or_else(|| bytes.strip_suffix(b"="))
        .unwrap_or(&bytes);
    let mut out = Vec::with_capacity(data.len() * 3 / 4);
    for chunk in data.chunks(4) {
        if chunk.len() == 1 {
            return Err("ends in a lone character, which holds no byte".into());
        }
        let mut triple = 0u32;
        for (i, c) in chunk.iter().enumerate() {
            let value = lookup(*c).ok_or_else(|| format!("invalid base64 char 0x{c:02x}"))?;
            triple |= u32::from(value) << (18 - 6 * i);
        }
        out.extend_from_slice(&triple.to_be_bytes()[1..chunk.len()]);
    }
    Ok(out)
}

fn manifest_to_patches(m: PatchManifest) -> Result<Vec<StreamPatch>, String> {
    let mut patches = Vec::with_capacity(m.patches.len());
    for mp in m.patches {
        let bytes = match (mp.new_decompressed, mp.new_decompressed_base64) {
            (Some(b), None) => b,
            (None, Some(s)) => {
                let bytes = decode_base64(&s).map_err(|e| {
                    format!("stream '{}': base64 decode failed: {e}", mp.stream_name)
                })?;
                // "=" and "" decode to nothing and would empty the stream
                // without the manifest saying so.
                if bytes.is_empty() {
                    return Err(format!(
                        "stream '{}': new_decompressed_base64 decodes to no bytes; to empty the stream give \"new_decompressed\": []",
                        mp.stream_name
                    ));
                }
                bytes
            }
            (Some(_), Some(_)) => {
                return Err(format!(
                    "stream '{}': both new_decompressed and new_decompressed_base64 set — pick one",
                    mp.stream_name
                ));
            }
            (None, None) => {
                return Err(format!(
                    "stream '{}': neither new_decompressed nor new_decompressed_base64 set",
                    mp.stream_name
                ));
            }
        };
        patches.push(StreamPatch {
            stream_name: mp.stream_name,
            new_decompressed: bytes,
            framing: mp.framing.into(),
        });
    }
    Ok(patches)
}

fn main() -> ExitCode {
    rvt::cli::exit_quietly_on_broken_pipe();
    let cli = Cli::parse();
    match run(&cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("rvt-write: {e}");
            ExitCode::from(1)
        }
    }
}

fn run(cli: &Cli) -> Result<(), String> {
    let patches = match (&cli.patches, cli.dry_run) {
        (Some(manifest_path), _) => {
            let manifest_text = fs::read_to_string(manifest_path)
                .map_err(|e| format!("read {}: {e}", manifest_path.display()))?;
            let manifest: PatchManifest = serde_json::from_str(&manifest_text)
                .map_err(|e| format!("parse {}: {e}", manifest_path.display()))?;
            manifest_to_patches(manifest)?
        }
        // A dry run with no manifest checks the source alone.
        (None, true) => Vec::new(),
        (None, false) => return Err("--patches is required (or pass --dry-run)".to_string()),
    };

    // Quick sanity on the source file before attempting anything.
    let mut source = rvt::RevitFile::open(&cli.src)
        .map_err(|e| format!("open src {}: {e}", cli.src.display()))?;

    if cli.dry_run {
        // What the write would refuse, before it writes: a stream the file
        // does not have, a framing the stream is not stored in, a stored page.
        rvt::writer::validate_patches(&mut source, &patches)
            .map_err(|e| format!("{}: {e}", cli.src.display()))?;
        println!(
            "dry-run: {} patch(es) validated against {}",
            patches.len(),
            cli.src.display()
        );
        for p in &patches {
            println!(
                "  {} <- {} bytes (framing: {:?})",
                p.stream_name,
                p.new_decompressed.len(),
                p.framing
            );
        }
        return Ok(());
    }
    // The write opens the source again; do not hold the file twice.
    drop(source);

    let report = write_with_patches_verified(&cli.src, &cli.dst, &patches)
        .map_err(|e| format!("write {} -> {}: {e}", cli.src.display(), cli.dst.display()))?;

    // No patch is a plain copy: nothing was written that could fail to read back.
    if !patches.is_empty() && !report.all_matched() {
        for fail in report.failures() {
            eprintln!(
                "stream '{}': mismatch — actual {} bytes, expected {} bytes, first diff @ {:?}, \
                 err: {:?}",
                fail.stream_name,
                fail.actual_len,
                fail.expected_len,
                fail.first_diff_at,
                fail.decompress_error,
            );
        }
        return Err(format!(
            "{} stream(s) failed verification; inspect {}",
            report.failure_count(),
            cli.dst.display()
        ));
    }

    if cli.verbose {
        println!(
            "verified {} stream(s) round-tripped cleanly",
            report.streams.len()
        );
        for s in &report.streams {
            println!("  {}: {} bytes OK", s.stream_name, s.actual_len);
        }
    }

    Ok(())
}
