//! RE-544 (#2395, #1980): where a file says which Level a beam or brace belongs to.
//!
//! FACT under test: on Revit 2015 to 2023, as on 2024 to 2027 (RE-454), the second counted
//! id list of a beam's element record names its Reference Level. The first list, which
//! rvt-rs read there, names the Levels of what the beam is joined to, or none.
//!
//! Two other places in the file name a beam's Level, each for some beams only, and the
//! probe holds the second list to both:
//!
//! - its own native record (`FamInstCurveDriver.m_refLevelId`);
//! - the sketch plane it lies on (`FamilyInstance.m_assocSketchPlaneId`), where that plane
//!   lies on a Level (`OnDatumPlaneRef.m_datumPlaneId`).
//!
//! Counts only, no id, name or value of the file:
//!
//! - `beams <n> levels <n>`;
//! - `lists first=<Levels named> second=<Levels named> beams=<n>`;
//! - `second list held to <place> same=<n> other=<n> none=<n>`: `none` where the place
//!   names a Level and the second list none. Of several the highest counts (RE-175);
//! - `first list held to <place> ...`, the same of the first;
//! - `beams on a sketch plane that lies on no Level <n>, with a Level in the second list <n>`.
//!
//! Of those last beams it then prints what might give Revit's `Reference Level`, which the
//! second list does not on every file (#2414):
//!
//! - `free planes <kind> beams=<n> planes=<n> level=<planes that are>`: the class that says
//!   what a plane lies on (`DummyPlaneRef` is nothing);
//! - `free plane heights ...` and `free reference heights ...`: where the plane is and what
//!   `FamInstCurveDriver.m_refLevelElev` says, each against the beam's own line and 0;
//! - `rule <name> second list same=<n> other=<n> none=<n> given same=<n> other=<n>
//!   none=<n>`: the Level a rule gives, held to the second list's and to the one Revit
//!   gives all of them, named with `--level <name>`;
//! - `<record> <member> given=<n> another=<n>`: every ElementId of a Level in the records of
//!   the beam, its plane, what the plane lies on and its host. `given` is the one named.
//!
//! `--large-model` raises the limits as `rvt-ifc`'s does.
//!
//! ```text
//! cargo run --release -p rvt-probes --example probe_re544_beam_levels -- model.rvt
//! cargo run --release -p rvt-probes --example probe_re544_beam_levels -- model.rvt --level "Level 1"
//! ```

use std::collections::{BTreeMap, BTreeSet};

use rvt::RevitFile;
use rvt::research::element_record_level_refs::named_levels;
use rvt::research::graph_value::Fv;
use rvt::research::native_document::{NATIVE_RELEASES, Options, extract_graphs};
use rvt::research::native_parameters::ObjectGraph;
use rvt::research::partition_element_records as per;
use rvt::research::partition_element_records_2023 as old;
use rvt::research::partition_level_records::recover_partition_levels;

/// An ElementId in either release's shape; 0 and −1 name none.
fn id_of(value: &Fv) -> Option<u32> {
    let id = value.get("m_id")?;
    id.get("m_id64")
        .or_else(|| id.get("m_id"))?
        .as_i64()
        .and_then(|id| u32::try_from(id).ok())
        .filter(|id| *id != 0)
}

/// The id at `name` in the first object of `class`.
fn named(graph: &ObjectGraph, class: &str, name: &str) -> Option<u32> {
    graph
        .objects
        .iter()
        .find(|object| object.class_name == class)
        .and_then(|object| id_of(object.fields.get(name)?))
}

/// `same`, `other` and `none`, of a list held to another place.
#[derive(Default)]
struct Held([usize; 3]);

impl Held {
    fn count(&mut self, list: Option<u32>, place: u32) {
        self.0[match list {
            Some(level) if level == place => 0,
            Some(_) => 1,
            None => 2,
        }] += 1;
    }
}

/// A beam on a sketch plane that lies on no Level.
struct Free {
    plane: u32,
    host: Option<u32>,
    listed: [Option<u32>; 2],
    /// The height its line starts at, and the one its driver holds.
    line: Option<f64>,
    reference: Option<f64>,
}

/// A sketch plane: the class that says what it lies on, the element that is, its height and
/// whether it is level.
struct Plane {
    kind: String,
    on: Option<u32>,
    height: Option<f64>,
    level: bool,
}

fn number(fields: &Fv, path: &str) -> Option<f64> {
    fields
        .pointer(path)?
        .as_f64()
        .filter(|value| value.abs() < 1e6)
}

fn plane_of(graph: &ObjectGraph) -> Option<Plane> {
    let on = graph
        .objects
        .iter()
        .find(|object| object.class_name.ends_with("PlaneRef"))?;
    let placed = graph
        .objects
        .iter()
        .find(|object| object.class_name == "Trf");
    let at = |path: &str| placed.and_then(|trf| number(&trf.fields, path));
    Some(Plane {
        kind: on.class_name.clone(),
        on: on
            .fields
            .get("m_datumPlaneId")
            .and_then(id_of)
            .or_else(|| on.fields.pointer("/m_geomRef/m_elemId").and_then(id_of)),
        height: at("/m_or/2"),
        level: at("/m_3x3/2/2").is_some_and(|up| up.abs() > 1.0 - 1e-6),
    })
}

/// The Levels a record names, each with the member that does.
type Mentions = BTreeSet<(String, u32)>;

/// How many beams lie on the planes of one kind, the planes, and those that are level.
type Kind = (usize, BTreeSet<u32>, BTreeSet<u32>);

/// A beam's host, where its line starts and the height its driver holds.
type Heights = (Option<u32>, Option<f64>, Option<f64>);

/// The ElementIds in `value` that are Levels, by the members they are at.
fn levels_in(value: &Fv, levels: &BTreeSet<u32>, path: &mut String, found: &mut Mentions) {
    let length = path.len();
    match value {
        Fv::Object(fields) => {
            if let Some(id) = id_of(value) {
                if levels.contains(&id) {
                    found.insert((path.clone(), id));
                }
                return;
            }
            for (name, value) in fields.iter() {
                path.push('.');
                path.push_str(name);
                levels_in(value, levels, path, found);
                path.truncate(length);
            }
        }
        Fv::Array(items) => {
            path.push_str("[]");
            for value in items.iter() {
                levels_in(value, levels, path, found);
            }
            path.truncate(length);
        }
        _ => {}
    }
}

/// What gives the beams of `free` their Level, held to the second list and to `given`.
fn free_planes(
    rf: &mut RevitFile,
    free: &BTreeMap<u64, Free>,
    levels: &BTreeMap<u32, f64>,
    given: Option<u32>,
) -> anyhow::Result<()> {
    let mut planes: BTreeMap<u32, Plane> = BTreeMap::new();
    let mut mentions: BTreeMap<u32, Mentions> = BTreeMap::new();
    let ids: BTreeSet<u32> = levels.keys().copied().collect();
    let mut wanted: BTreeSet<u64> = free.keys().copied().collect();
    wanted.extend(free.values().map(|beam| u64::from(beam.plane)));
    wanted.extend(free.values().filter_map(|beam| beam.host.map(u64::from)));
    // The second pass reads what the planes lie on, which the first one names.
    for _ in 0..2 {
        let options = Options {
            selected_ids: std::mem::take(&mut wanted),
            releases: NATIVE_RELEASES,
            ..Options::default()
        };
        if options.selected_ids.is_empty() {
            break;
        }
        extract_graphs(rf, &options, |record| {
            let (Some(graph), Ok(id)) = (
                record.graph.as_ref(),
                u32::try_from(record.identity.element_id),
            ) else {
                return Ok(());
            };
            let found = mentions.entry(id).or_default();
            for object in &graph.objects {
                let mut path = object.class_name.clone();
                levels_in(&object.fields, &ids, &mut path, found);
            }
            if record.class_name.as_deref() == Some("SketchPlane") {
                if let Some(plane) = plane_of(graph) {
                    wanted.extend(plane.on.map(u64::from));
                    planes.insert(id, plane);
                }
            }
            Ok(())
        })?;
    }
    let mut kinds: BTreeMap<&str, Kind> = BTreeMap::new();
    let mut heights = [0usize; 4];
    let mut references = [0usize; 5];
    let near = |a: f64, b: f64| (a - b).abs() < 1e-3;
    for beam in free.values() {
        let Some(plane) = planes.get(&beam.plane) else {
            continue;
        };
        let kind = kinds.entry(plane.kind.as_str()).or_default();
        kind.0 += 1;
        kind.1.insert(beam.plane);
        if plane.level {
            kind.2.insert(beam.plane);
        }
        heights[match (plane.height, beam.line) {
            (Some(height), Some(line)) if near(height, line) => 0,
            (Some(height), _) if near(height, 0.0) => 1,
            (Some(_), _) => 2,
            (None, _) => 3,
        }] += 1;
        references[match (beam.reference, plane.height, beam.line) {
            (Some(held), Some(height), _) if near(held, height) => 0,
            (Some(held), _, Some(line)) if near(held, line) => 1,
            (Some(held), ..) if near(held, 0.0) => 2,
            (Some(_), ..) => 3,
            (None, ..) => 4,
        }] += 1;
    }
    for (kind, (beams, all, level)) in &kinds {
        println!(
            "free planes {kind} beams={beams} planes={} level={}",
            all.len(),
            level.len()
        );
    }
    let [line, zero, other, none] = heights;
    println!("free plane heights the beam's line {line}, 0 {zero}, another {other}, none {none}");
    let [plane, line, zero, other, none] = references;
    println!(
        "free reference heights the plane's {plane}, the beam's line {line}, 0 {zero}, another \
         {other}, none {none}"
    );
    println!(
        "free beams hosted {}",
        free.values().filter(|beam| beam.host.is_some()).count()
    );
    let below = |height: Option<f64>| {
        let height = height?;
        levels
            .iter()
            .filter(|(_, elevation)| **elevation <= height + 1e-3)
            .max_by(|a, b| a.1.total_cmp(b.1))
            .map(|(id, _)| *id)
    };
    let nearest = |height: Option<f64>| {
        let height = height?;
        levels
            .iter()
            .min_by(|a, b| (a.1 - height).abs().total_cmp(&(b.1 - height).abs()))
            .map(|(id, _)| *id)
    };
    // The one Level a record's own members name, where they name one.
    let own = |id: Option<u32>| {
        let named: BTreeSet<u32> = mentions
            .get(&id?)?
            .iter()
            .map(|(_, level)| *level)
            .collect();
        let mut named = named.into_iter();
        named.next().filter(|_| named.next().is_none())
    };
    let height = |beam: &Free| planes.get(&beam.plane).and_then(|plane| plane.height);
    let on = |beam: &Free| planes.get(&beam.plane).and_then(|plane| plane.on);
    let lowest_id = levels.keys().next().copied();
    type Rule<'a> = (&'a str, Box<dyn Fn(&Free) -> Option<u32> + 'a>);
    let rules: [Rule; 11] = [
        ("first list", Box::new(|beam| beam.listed[0])),
        ("second list", Box::new(|beam| beam.listed[1])),
        (
            "at or below the plane",
            Box::new(|beam| below(height(beam))),
        ),
        ("nearest the plane", Box::new(|beam| nearest(height(beam)))),
        (
            "at or below the reference height",
            Box::new(|beam| below(beam.reference)),
        ),
        ("at or below the line", Box::new(|beam| below(beam.line))),
        ("nearest the line", Box::new(|beam| nearest(beam.line))),
        ("nearest 0", Box::new(|_| nearest(Some(0.0)))),
        ("lowest ElementId", Box::new(|_| lowest_id)),
        ("what the plane lies on", Box::new(|beam| own(on(beam)))),
        ("its host", Box::new(|beam| own(beam.host))),
    ];
    for (name, rule) in &rules {
        let mut held = [Held::default(), Held::default()];
        for beam in free.values() {
            let level = rule(beam);
            for (held, place) in held.iter_mut().zip([beam.listed[1], given]) {
                if let Some(place) = place {
                    held.count(level, place);
                }
            }
        }
        let [Held([a, b, c]), Held([d, e, f])] = held;
        println!(
            "rule {name} second list same={a} other={b} none={c} given same={d} other={e} none={f}"
        );
    }
    let mut members: BTreeMap<(&str, &str), [usize; 2]> = BTreeMap::new();
    for (id, beam) in free {
        let of = [
            ("beam", u32::try_from(*id).ok()),
            ("plane", Some(beam.plane)),
            ("under the plane", on(beam)),
            ("host", beam.host),
        ];
        for (record, id) in of {
            for (path, level) in id.and_then(|id| mentions.get(&id)).into_iter().flatten() {
                members.entry((record, path)).or_default()[usize::from(Some(*level) != given)] += 1;
            }
        }
    }
    for ((record, path), [same, another]) in &members {
        println!("{record} {path} given={same} another={another}");
    }
    Ok(())
}

fn main() -> anyhow::Result<()> {
    let mut large = false;
    let mut path = None;
    let mut given = None;
    let mut arguments = std::env::args().skip(1);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--large-model" => large = true,
            "--level" => given = arguments.next(),
            _ => path = Some(argument),
        }
    }
    let path = path.ok_or_else(|| {
        anyhow::anyhow!("usage: probe_re544_beam_levels MODEL.rvt [--level NAME] [--large-model]")
    })?;
    let mut rf = RevitFile::open_with_limits(&path, rvt::cli::open_limits(None, None, large))?;
    let version = rf.basic_file_info()?.version;
    let found = recover_partition_levels(&mut rf, version)?;
    let elevations: BTreeMap<u32, f64> = found
        .iter()
        .map(|level| (level.element_id, level.elevation_feet))
        .collect();
    let given = match given {
        Some(name) => {
            let mut named = found.iter().filter(|level| level.name == name);
            let (Some(level), None) = (named.next(), named.next()) else {
                anyhow::bail!("not one Level has the name given with --level");
            };
            Some(level.element_id)
        }
        None => None,
    };
    let levels: BTreeSet<u32> = elevations.keys().copied().collect();
    let records = if old::is_32bit_release(version) {
        old::scan_records(&mut rf, version)
    } else {
        let declared = rvt::elem_table::declared_ids(&rvt::elem_table::parse_records(&mut rf)?);
        per::scan_category_records_multi(
            &mut rf,
            version,
            &[per::OST_STRUCTURAL_FRAMING],
            &declared,
        )?
    };
    let highest = |ids: &[u32]| {
        ids.iter()
            .copied()
            .max_by(|a, b| elevations[a].total_cmp(&elevations[b]))
    };
    // Each beam's Levels by list, the highest of each.
    let mut beams: BTreeMap<u64, [Option<u32>; 2]> = BTreeMap::new();
    let mut lists: BTreeMap<[usize; 2], usize> = BTreeMap::new();
    for record in &records {
        if record.builtin_category != per::OST_STRUCTURAL_FRAMING
            || !record.is_exported_instance()
            || beams.contains_key(&u64::from(record.element_id))
        {
            continue;
        }
        let of =
            [&record.references, &record.second_references].map(|list| named_levels(list, &levels));
        *lists.entry([of[0].len(), of[1].len()]).or_default() += 1;
        beams.insert(
            u64::from(record.element_id),
            [highest(&of[0]), highest(&of[1])],
        );
    }
    println!("release {version}");
    println!("beams {} levels {}", beams.len(), levels.len());
    for ([first, second], count) in &lists {
        println!("lists first={first} second={second} beams={count}");
    }
    // Each beam's own Level and sketch plane, and the Level each plane lies on.
    let mut own: BTreeMap<u64, (Option<u32>, Option<u32>)> = BTreeMap::new();
    let mut heights: BTreeMap<u64, Heights> = BTreeMap::new();
    let mut planes: BTreeMap<u32, Option<u32>> = BTreeMap::new();
    let options = Options {
        selected_ids: beams.keys().copied().collect(),
        selected_classes: ["SketchPlane".to_string()].into(),
        releases: NATIVE_RELEASES,
        ..Options::default()
    };
    extract_graphs(&mut rf, &options, |record| {
        let Some(graph) = record.graph.as_ref() else {
            return Ok(());
        };
        let id = record.identity.element_id;
        if record.class_name.as_deref() == Some("SketchPlane") {
            let on = named(graph, "OnDatumPlaneRef", "m_datumPlaneId");
            if let Ok(id) = u32::try_from(id) {
                planes.insert(id, on.filter(|on| levels.contains(on)));
            }
        } else if beams.contains_key(&id) {
            let first = |class: &str| {
                graph
                    .objects
                    .iter()
                    .find(|object| object.class_name == class)
            };
            // A straight beam's line: where it starts, along its direction.
            let line = first("GLine").and_then(|line| {
                Some(
                    number(&line.fields, "/m_origin/2")?
                        + number(&line.fields, "/m_dirVec/2")?
                            * number(&line.fields, "/m_endParams/0")?,
                )
            });
            let reference = first("FamInstCurveDriver")
                .and_then(|driver| number(&driver.fields, "/m_refLevelElev"));
            heights.insert(
                id,
                (named(graph, "FamilyInstance", "m_hostId"), line, reference),
            );
            own.insert(
                id,
                (
                    named(graph, "FamInstCurveDriver", "m_refLevelId"),
                    named(graph, "FamilyInstance", "m_assocSketchPlaneId"),
                ),
            );
        }
        Ok(())
    })?;
    let mut by_record = [Held::default(), Held::default()];
    let mut by_plane = [Held::default(), Held::default()];
    let mut detached = [0usize; 2];
    let mut free: BTreeMap<u64, Free> = BTreeMap::new();
    for (id, (driver, plane)) in &own {
        let of = beams[id];
        if let Some(level) = driver.filter(|level| levels.contains(level)) {
            for (held, list) in by_record.iter_mut().zip(of) {
                held.count(list, level);
            }
        } else if let Some(plane) = plane {
            match planes.get(plane).copied().flatten() {
                Some(level) => {
                    for (held, list) in by_plane.iter_mut().zip(of) {
                        held.count(list, level);
                    }
                }
                None => {
                    detached[0] += 1;
                    detached[1] += usize::from(of[1].is_some());
                    let (host, line, reference) = heights.get(id).copied().unwrap_or_default();
                    free.insert(
                        *id,
                        Free {
                            plane: *plane,
                            host,
                            listed: of,
                            line,
                            reference,
                        },
                    );
                }
            }
        }
    }
    for (place, held) in [
        ("the beam's own record", &by_record),
        ("its sketch plane", &by_plane),
    ] {
        for (list, Held([same, other, none])) in ["first", "second"].iter().zip(held) {
            println!("{list} list held to {place} same={same} other={other} none={none}");
        }
    }
    println!(
        "beams on a sketch plane that lies on no Level {}, with a Level in the second list {}",
        detached[0], detached[1]
    );
    if free.is_empty() {
        return Ok(());
    }
    free_planes(&mut rf, &free, &elevations, given)
}
