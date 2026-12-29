//! RE-659: a 3D view's visual style and section box, as the catalog reads
//! them.
//!
//! QUESTION under test: does a view's record carry the visual style Revit
//! draws it with, and does a 3D view carry the box that cuts the model?
//!
//! Output:
//!   views <n>
//!   style <view id> <kind> <class> <style number> <name>
//!   style <view id> <kind> <class> - <name>
//!   section <view id> origin <x> <y> <z> right <x> <y> <z> up <x> <y> <z>
//!          look <x> <y> <z> extent <xmin> <xmax> <ymin> <ymax> <zmin> <zmax>
//!   section <view id> -
//!   display <view id> lighting=<b> shadows=<b> silhouettes=<b> smooth=<b>
//!          patterns=<b> transparency=<n> hidden=<n> edges=<n> sketchy=<b>
//!          hlr=<b> normals=<b>
//!   summary styles <style> <count> ... boxed <n>
//!   summary kinds <kind> <count> ...
//!
//! Usage:
//!   cargo run --profile ci -p rvt-probes --example probe_re659_view_styles -- MODEL.rvt [--large-model]

use std::collections::BTreeMap;

use rvt::RevitFile;
use rvt::research::native_document::{self, Options};
use rvt::research::views::ViewCatalog;
use serde_json::Value;

/// The flags of a view's display model, read from the record beside the
/// style number: they are what tells two views of the same style apart.
fn display_flags(
    file: &mut RevitFile,
    classes: std::collections::BTreeSet<String>,
) -> anyhow::Result<BTreeMap<u64, String>> {
    let options = Options {
        selected_classes: classes,
        releases: native_document::NATIVE_RELEASES,
        max_graph_values: 1_000_000,
        ..Options::default()
    };
    let mut flags: BTreeMap<u64, String> = BTreeMap::new();
    native_document::extract_graphs(file, &options, |record| {
        let Some(graph) = record.graph.as_ref() else {
            return Ok(());
        };
        let Some(object) = graph
            .objects
            .iter()
            .find(|object| object.class_name == "ViewDisplayMgr")
        else {
            return Ok(());
        };
        let model = object.fields.to_json();
        let style = model.get("m_model").cloned().unwrap_or(Value::Null);
        let flag = |value: Option<&Value>| match value {
            Some(Value::Bool(value)) => value.to_string(),
            Some(Value::Number(value)) => value.to_string(),
            _ => "-".to_string(),
        };
        flags.insert(
            record.identity.element_id,
            format!(
                "lighting={} shadows={} silhouettes={} smooth={} patterns={} transparency={} hidden={} edges={} sketchy={} hlr={} normals={}",
                flag(model.get("m_lighting")),
                flag(model.pointer("/m_shadows/m_castShadows")),
                flag(style.get("m_enableSilhouettes")),
                flag(style.get("m_smoothEdges")),
                flag(style.get("m_bShowSurfacePatterns")),
                flag(style.get("m_transparency")),
                flag(style.get("m_showHiddenLinesVal")),
                flag(style.get("m_edges")),
                flag(model.pointer("/m_sketchyLines/m_enableSketchyLines")),
                flag(model.get("m_hlr")),
                flag(model.get("m_normals")),
            ),
        );
        Ok(())
    })?;
    Ok(flags)
}

fn main() -> anyhow::Result<()> {
    let path = std::env::args()
        .nth(1)
        .expect("usage: MODEL.rvt [--large-model]");
    let large_model = std::env::args().any(|arg| arg == "--large-model");
    let mut file =
        RevitFile::open_with_limits(&path, rvt::cli::open_limits(None, None, large_model))?;
    let catalog = ViewCatalog::read(&mut file)?;
    let classes = catalog
        .views
        .iter()
        .map(|view| view.class.clone())
        .collect::<std::collections::BTreeSet<_>>();
    let flags = display_flags(&mut file, classes)?;
    println!("views {}", catalog.views.len());

    let mut styles: BTreeMap<i64, usize> = BTreeMap::new();
    let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
    let mut boxed = 0usize;
    for view in &catalog.views {
        *kinds.entry(format!("{:?}", view.kind)).or_default() += 1;
        match view.display_style {
            Some(style) => {
                *styles.entry(style).or_default() += 1;
                println!(
                    "style {} {:?} {} {style} {}",
                    view.id, view.kind, view.class, view.name
                );
            }
            None => println!(
                "style {} {:?} {} - {}",
                view.id, view.kind, view.class, view.name
            ),
        }
        match view.viewer.as_ref().and_then(|viewer| viewer.section_box) {
            Some(section) => {
                boxed += 1;
                let frame = section.frame;
                let extent = section.extent;
                println!(
                    "section {} origin {} {} {} right {} {} {} up {} {} {} look {} {} {} extent {} {} {} {} {} {}",
                    view.id,
                    frame.origin[0],
                    frame.origin[1],
                    frame.origin[2],
                    frame.right[0],
                    frame.right[1],
                    frame.right[2],
                    frame.up[0],
                    frame.up[1],
                    frame.up[2],
                    frame.look[0],
                    frame.look[1],
                    frame.look[2],
                    extent.x_min,
                    extent.x_max,
                    extent.y_min,
                    extent.y_max,
                    extent.z_min,
                    extent.z_max,
                );
            }
            None => println!("section {} -", view.id),
        }
        match flags.get(&view.id) {
            Some(flags) => println!("display {} {flags}", view.id),
            None => println!("display {} -", view.id),
        }
    }
    let line = styles
        .iter()
        .map(|(style, count)| format!("{style} {count}"))
        .collect::<Vec<_>>()
        .join(" ");
    println!("summary styles {line} boxed {boxed}");
    let kinds_line = kinds
        .iter()
        .map(|(kind, count)| format!("{kind} {count}"))
        .collect::<Vec<_>>()
        .join(" ");
    println!("summary kinds {kinds_line}");
    Ok(())
}
