//! FACT under test (#2468): each element saved in a file, whatever its class, has a record that
//! opens with its class and ids, and `elements::saved_elements_strict` lists them all: it fails
//! where `Global/ElemTable` declares an element that has none.
//!
//! Prints `<count> <class>` for each class, most first. With `--json` it prints what
//! `rvt-elements --all` does, one element to a line, for
//! `tools/re/saved_elements_vs_ifc.py` to hold to Revit's own export: every element Revit
//! exports is in the list, with the `UniqueId` that its GlobalId is made from.
//!
//! ```text
//! cargo run --release -p rvt-probes --example probe_2468_every_element -- model.rvt [--json]
//! ```

use rvt::RevitFile;
use rvt::elements::saved_elements_strict;
use std::collections::BTreeMap;

fn main() -> anyhow::Result<()> {
    let (flags, paths): (Vec<String>, Vec<String>) =
        std::env::args().skip(1).partition(|arg| arg == "--json");
    let [path] = paths.as_slice() else {
        anyhow::bail!("usage: probe_2468_every_element MODEL.rvt [--json]");
    };
    let limits = rvt::cli::open_limits(None, None, true);
    let mut rf = RevitFile::open_with_limits(path, limits)?;
    let elements = saved_elements_strict(&mut rf)?;
    if !flags.is_empty() {
        for element in &elements {
            println!("{}", serde_json::to_string(element)?);
        }
        return Ok(());
    }
    let mut classes: BTreeMap<&str, usize> = BTreeMap::new();
    for element in &elements {
        *classes.entry(&element.class_name).or_default() += 1;
    }
    let mut classes: Vec<_> = classes.into_iter().collect();
    classes.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    println!("{} elements", elements.len());
    for (class, count) in classes {
        println!("{count} {class}");
    }
    Ok(())
}
