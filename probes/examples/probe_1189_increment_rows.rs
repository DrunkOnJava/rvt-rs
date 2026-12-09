//! #1189: a file's `Global/DocumentIncrementTable` rows, as decoded, to see
//! why the native preamble refuses family files ("invalid increment episode
//! range", RE-281 §6).
//!
//! Prints each row of `m_increments` and `m_localIncrements` (greatest
//! episode, total episodes, stored elements, versions) and the permutation's
//! length, one JSON line per stream list.
//!
//! Usage:
//!   cargo run --profile ci -p rvt-probes --example probe_1189_increment_rows -- FILE.rfa

use rvt::RevitFile;
use rvt::research::native_document::read_single;
use rvt::research::{native_parameters, schema_registry};

fn main() -> anyhow::Result<()> {
    let path = std::env::args()
        .nth(1)
        .ok_or_else(|| anyhow::anyhow!("usage: probe_1189_increment_rows FILE"))?;
    let mut file = RevitFile::open(&path)?;
    let registry = schema_registry::parse(&read_single(&mut file, "Formats/Latest")?)?;
    let bytes = read_single(&mut file, "Global/DocumentIncrementTable")?;
    let tag = u16::from_le_bytes([bytes[0], bytes[1]]);
    let defaults = native_parameters::GraphLimits::default();
    let limits = native_parameters::GraphLimits {
        max_values: defaults.max_values.max(bytes.len()),
        ..defaults
    };
    let root =
        native_parameters::decode_object_fields_with_limits(&bytes, &registry, 2, tag, &limits)?;
    for list in ["m_increments", "m_localIncrements"] {
        println!("{list}: {}", serde_json::to_string(&root.fields[list])?);
    }
    println!(
        "m_permutation: {} pairs; tail {:?}",
        root.fields["m_permutation"]
            .as_array()
            .map_or(0, |a| a.len()),
        bytes.get(root.end..)
    );
    Ok(())
}
