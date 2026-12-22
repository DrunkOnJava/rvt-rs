//! RE-510: Revit 2008 to 2014: the `Global/ElemTable` of a file, around the end of
//! its element rows, for the native index (`native_index::parse`).
//!
//! Prints the root class's fields and descriptors, the row class's fields, the
//! row count and stride, the graveyard count and class, and the bytes after
//! the rows, so where a release's table departs from 2015's can be read.
//!
//! Usage:
//!   cargo run --profile ci -p rvt-probes --example probe_re510_elem_table -- MODEL.rvt

use rvt::RevitFile;
use rvt::research::native_document::read_single;
use rvt::research::native_index;
use rvt::research::schema_registry;

fn main() -> anyhow::Result<()> {
    let path = std::env::args()
        .nth(1)
        .ok_or_else(|| anyhow::anyhow!("usage: probe_re510_elem_table MODEL.rvt"))?;
    let mut file = RevitFile::open(&path)?;
    let registry = schema_registry::parse(&read_single(&mut file, "Formats/Latest")?)?;
    let index = read_single(&mut file, "Global/ElemTable")?;
    let tag = u16::from_le_bytes(index[..2].try_into()?);
    let table = registry
        .class(tag)
        .ok_or_else(|| anyhow::anyhow!("root absent"))?;
    println!("root {} tag={tag} bytes={}", table.name, index.len());
    for field in &table.fields {
        println!(
            "  field {} descriptor={:#x} refs={:?}",
            field.name,
            field.raw_descriptor,
            field
                .references
                .iter()
                .map(|r| registry.class(r.tag).map(|c| c.name.clone()))
                .collect::<Vec<_>>()
        );
    }
    for reference in &table.fields[0].references {
        if let Some(class) = registry.class(reference.tag) {
            for field in &class.fields {
                println!(
                    "  row {}.{} descriptor={:#x}",
                    class.name, field.name, field.raw_descriptor
                );
            }
        }
    }
    let count = u32::from_le_bytes(index[2..6].try_into()?) as usize;
    for stride in [16usize, 20, 24, 28, 32, 36, 40] {
        let end = 6 + count * stride;
        if end + 4 > index.len() {
            continue;
        }
        let after = &index[end..(end + 48).min(index.len())];
        println!(
            "count={count} stride={stride} end={end} tail={} next={:02x?}",
            index.len() - end,
            after
        );
    }
    println!(
        "last 64 bytes {:02x?}",
        &index[index.len().saturating_sub(64)..]
    );
    let episodes =
        native_index::creation_episodes(&read_single(&mut file, "Global/History")?, &registry)?;
    match native_index::parse(&index, &registry, &episodes, file.layout_release()?) {
        Ok(parsed) => println!(
            "parse ok: rows={} stride={} graveyard={}",
            parsed.identities.len(),
            parsed.row_stride,
            parsed.graveyard_rows.len()
        ),
        Err(error) => println!("parse failed: {error:#}"),
    }
    Ok(())
}
