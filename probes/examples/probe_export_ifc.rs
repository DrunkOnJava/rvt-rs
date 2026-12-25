//! Write a file's IFC with the exporter of the commit this was built from.
//!
//! It states no FACT of its own. Built for one machine by `probe-binaries.yml`, it holds
//! a change that isn't in a release to a file that can't leave that machine, such as the
//! ones a page marks "local only".
//!
//! ```text
//! cargo run --release -p rvt-probes --example probe_export_ifc -- model.rvt out.ifc
//! ```
//!
//! After them it takes six options of `rvt-ifc`: `--no-reinforcement`, which leaves the
//! reinforcing bars out (#1829), `--no-saved-meshes`, `--link-dir DIR`, which puts the linked
//! files in (#2290), `--family-extrusions` (#156), `--revit-property-sets` (#35) and
//! `--diagnostics FILE`, here with the decision log in it. It says how long the export took
//! either way.

use rvt::RevitFile;
use rvt::ifc::link_merge::{LinkOptions, export_linked_step};
use rvt::ifc::step_writer::{StepOptions, write_step};
use rvt::ifc::{ExportOptions, SavedMeshChoice, run_export};
use std::path::Path;
use std::time::Instant;

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let (Some(model), Some(out)) = (args.next(), args.next()) else {
        anyhow::bail!(
            "usage: probe_export_ifc MODEL.rvt OUT.ifc [--no-reinforcement] [--no-saved-meshes] [--family-extrusions] [--revit-property-sets] [--link-dir DIR] [--diagnostics FILE]"
        );
    };
    let mut no_reinforcement = false;
    let mut saved_meshes = SavedMeshChoice::Default;
    let mut family_extrusions = false;
    let mut revit_property_sets = false;
    let mut link_dir = None;
    let mut diagnostics = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--no-reinforcement" => no_reinforcement = true,
            "--no-saved-meshes" => saved_meshes = SavedMeshChoice::Off,
            "--family-extrusions" => family_extrusions = true,
            "--revit-property-sets" => revit_property_sets = true,
            "--link-dir" => link_dir = args.next(),
            "--diagnostics" => diagnostics = args.next(),
            _ => anyhow::bail!("{arg}: not an option"),
        }
    }
    let options = ExportOptions::default()
        .with_no_reinforcement(no_reinforcement)
        .with_saved_meshes(saved_meshes)
        .with_family_extrusions(family_extrusions)
        .with_revit_property_sets(revit_property_sets)
        .with_export_decisions(diagnostics.is_some());
    let start = Instant::now();
    let mut rf = RevitFile::open(&model)?;
    let export = run_export(&mut rf, &options)?;
    let step = match &link_dir {
        None => write_step(&export.model),
        Some(folder) => {
            let merged = export_linked_step(
                &mut rf,
                &export.model,
                &options,
                &StepOptions::default(),
                &LinkOptions::new(Path::new(folder)),
            )?;
            for link in &merged.links {
                println!(
                    "link {} {} {}",
                    link.instance,
                    link.instance_global_id,
                    link.path.display()
                );
            }
            merged.step
        }
    };
    std::fs::write(&out, step)?;
    if let Some(path) = diagnostics {
        std::fs::write(path, serde_json::to_string_pretty(&export.diagnostics)?)?;
    }
    println!(
        "{out}: {} entities in {:.1} s",
        export.model.entities.len(),
        start.elapsed().as_secs_f64()
    );
    Ok(())
}
