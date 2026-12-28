//! RE-651: a door's Mark is `FamInstDoor.m_doorNumber`.
//!
//! FACT: the record of a door placed in a wall holds an object `FamInstDoor`,
//! and its `m_doorNumber` is the door's Mark. A door that is a panel of a
//! curtain wall holds its Mark in its own text parameters (-1001203), as a
//! window does, or in both ways.
//!
//! Prints, for each file, how many family instances have a door number, how
//! many of these numbers are empty, how many have a Mark among their
//! parameters too and whether the two agree, and with `--list` each door's
//! ElementId and number.
//!
//! ```bash
//! cargo run --profile ci -p rvt-probes --example probe_re651_door_marks -- [--list] model.rvt ...
//! ```
//!
//! Verify it on puzzbobb's public Revit 2025 models (`tools/ci/fetch-r2025-models.sh`):
//! `12_Rooms_Door_Windows` to `17_Rooms_Stairs_Spiral` hold one door each, and its number is the
//! `Mark` that Revit's export with Revit's property sets has for it.

use anyhow::Result;
use rvt::RevitFile;
use rvt::research::graph_value::Fv;
use rvt::research::native_document::{NATIVE_RELEASES, Options, extract};

/// The built-in parameter Mark.
const MARK: i64 = -1_001_203;

fn main() -> Result<()> {
    let mut list = false;
    for arg in std::env::args().skip(1) {
        if arg == "--list" {
            list = true;
            continue;
        }
        println!("== {arg}");
        doors(&mut RevitFile::open(&arg)?, list)?;
    }
    Ok(())
}

fn doors(file: &mut RevitFile, list: bool) -> Result<()> {
    let options = Options {
        selected_classes: ["FamilyInstance".to_string()].into(),
        releases: NATIVE_RELEASES,
        ..Options::default()
    };
    let (mut numbered, mut empty, mut both, mut agree) = (0, 0, 0, 0);
    extract(file, &options, |record| {
        let (Some(graph), Some(metadata)) = (&record.graph, &record.saved_metadata) else {
            return Ok(());
        };
        let Some(number) = graph
            .objects
            .iter()
            .find(|object| object.class_name == "FamInstDoor")
            .and_then(|door| door.fields.get("m_doorNumber"))
            .and_then(Fv::as_str)
        else {
            return Ok(());
        };
        numbered += 1;
        empty += usize::from(number.is_empty());
        let own = metadata
            .parameter_sets
            .iter()
            .flat_map(|set| &set.parameters)
            .find(|parameter| parameter.serialized_parameter_id == MARK)
            .and_then(|parameter| parameter.raw_value.as_str());
        if let Some(own) = own {
            both += 1;
            agree += usize::from(own == number);
        }
        if list {
            println!("{} {number:?}", record.identity.element_id);
        }
        Ok(())
    })?;
    println!(
        "doors with a number {numbered}, empty {empty}, with a Mark parameter too {both}, agreeing {agree}"
    );
    Ok(())
}
