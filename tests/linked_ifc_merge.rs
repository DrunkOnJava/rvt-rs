//! Linked files in the IFC of the project that links them (#2290): on request
//! alone, where the project places them, and as Revit's own export of the same
//! project has them (RE-607).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

use rvt::ifc::compare::summarize_ifc_step;
use rvt::ifc::link_merge::{StepLink, merge_step};
use rvt::research::revit_global_ids::hashed_global_id;
use sha2::{Digest, Sha256};

const LINK_A: &str = "2n$R59POT9mRY8KbtPq14Z";
const LINK_B: &str = "2n$R59POT9mRY8KbtPq14X";
const TOL: f64 = 1e-6;

struct TempDir(PathBuf);

impl TempDir {
    fn new(prefix: &str) -> Self {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock should be after the epoch")
            .as_nanos();
        let path = std::env::temp_dir().join(format!("{prefix}-{}-{nonce}", std::process::id()));
        std::fs::create_dir_all(&path).expect("create temporary test directory");
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn fixture_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("corpus/original-linked-2020")
}

/// The GlobalId that a linked site, building or storey has in the merged file.
fn once(link: &str, own: &str) -> String {
    hashed_global_id(&format!("{link}:{own}"))
}

/// The GlobalId that a linked element has in the merged file.
fn twice(link: &str, own: &str) -> String {
    once(link, &once(link, own))
}

fn run_ifc(input: &Path, output: &Path, link_dir: Option<&Path>, more: &[&str]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_rvt-ifc"));
    command
        .args(more)
        .arg(input)
        .arg("-o")
        .arg(output)
        .env("SOURCE_DATE_EPOCH", "0");
    if let Some(link_dir) = link_dir {
        command.arg("--link-dir").arg(link_dir);
    }
    command.output().expect("run rvt-ifc")
}

fn export_text(input: &Path, output: &Path, link_dir: Option<&Path>) -> String {
    let result = run_ifc(input, output, link_dir, &[]);
    assert!(
        result.status.success(),
        "rvt-ifc failed for {}:\n{}",
        input.display(),
        String::from_utf8_lossy(&result.stderr)
    );
    std::fs::read_to_string(output).expect("read the exported IFC")
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct StepEntity {
    kind: String,
    args: Vec<String>,
}

type Step = HashMap<u32, StepEntity>;

fn split_arguments(inner: &str) -> Vec<String> {
    if inner.trim().is_empty() {
        return Vec::new();
    }
    let mut args = Vec::new();
    let mut chars = inner.char_indices().peekable();
    let mut start = 0;
    let mut depth = 0_usize;
    let mut in_string = false;
    while let Some((index, ch)) = chars.next() {
        if in_string {
            if ch == '\'' {
                if let Some(&(_, next)) = chars.peek() {
                    if next == '\'' {
                        chars.next();
                    } else {
                        in_string = false;
                    }
                } else {
                    in_string = false;
                }
            }
            continue;
        }
        match ch {
            '\'' => in_string = true,
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.checked_sub(1).expect("balanced brackets in STEP"),
            ',' if depth == 0 => {
                args.push(inner[start..index].trim().to_owned());
                start = index + 1;
            }
            _ => {}
        }
    }
    assert!(!in_string, "unterminated STEP string");
    assert_eq!(depth, 0, "unbalanced brackets in STEP");
    args.push(inner[start..].trim().to_owned());
    args
}

fn split_entity(body: &str) -> Option<(String, Vec<String>)> {
    let open = body.find('(')?;
    let inner = body[open + 1..].strip_suffix(')')?;
    Some((
        body[..open].trim().to_ascii_uppercase(),
        split_arguments(inner),
    ))
}

fn parse_step(text: &str) -> Step {
    let mut entities = Step::new();
    for line in text.lines() {
        let Some(rest) = line.trim().strip_prefix('#') else {
            continue;
        };
        let Some((id, body)) = rest.split_once('=') else {
            continue;
        };
        let Ok(id) = id.parse::<u32>() else {
            continue;
        };
        let body = body.strip_suffix(';').unwrap_or(body);
        let (kind, args) = split_entity(body).unwrap_or_else(|| panic!("bad STEP entity: {body}"));
        entities.insert(id, StepEntity { kind, args });
    }
    assert!(!entities.is_empty(), "expected STEP entities");
    entities
}

fn ifc_string(argument: &str) -> String {
    argument
        .trim()
        .strip_prefix('\'')
        .and_then(|text| text.strip_suffix('\''))
        .unwrap_or_else(|| panic!("expected a STEP string, got {argument}"))
        .to_owned()
}

fn reference(argument: &str) -> u32 {
    argument
        .trim()
        .strip_prefix('#')
        .unwrap_or_else(|| panic!("expected an entity reference, got {argument}"))
        .parse()
        .unwrap_or_else(|_| panic!("bad entity reference: {argument}"))
}

fn reference_list(argument: &str) -> Vec<u32> {
    let inner = argument
        .trim()
        .strip_prefix('(')
        .and_then(|text| text.strip_suffix(')'))
        .unwrap_or_else(|| panic!("expected a reference list, got {argument}"));
    if inner.trim().is_empty() {
        return Vec::new();
    }
    inner.split(',').map(reference).collect()
}

fn numbers(argument: &str) -> Vec<f64> {
    let inner = argument
        .trim()
        .strip_prefix('(')
        .and_then(|text| text.strip_suffix(')'))
        .unwrap_or_else(|| panic!("expected a number tuple, got {argument}"));
    inner
        .split(',')
        .map(|value| {
            value
                .trim()
                .parse::<f64>()
                .unwrap_or_else(|_| panic!("bad STEP number: {value}"))
        })
        .collect()
}

fn point3(argument: &str) -> [f64; 3] {
    let values = numbers(argument);
    assert_eq!(values.len(), 3, "expected three coordinates");
    [values[0], values[1], values[2]]
}

#[derive(Debug, Clone)]
struct Placement {
    x: [f64; 3],
    y: [f64; 3],
    z: [f64; 3],
    t: [f64; 3],
}

impl Placement {
    fn identity() -> Self {
        Self {
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            z: [0.0, 0.0, 1.0],
            t: [0.0; 3],
        }
    }

    fn apply_vector(&self, point: [f64; 3]) -> [f64; 3] {
        [
            self.x[0] * point[0] + self.y[0] * point[1] + self.z[0] * point[2],
            self.x[1] * point[0] + self.y[1] * point[1] + self.z[1] * point[2],
            self.x[2] * point[0] + self.y[2] * point[1] + self.z[2] * point[2],
        ]
    }

    fn apply(&self, point: [f64; 3]) -> [f64; 3] {
        let rotated = self.apply_vector(point);
        [
            rotated[0] + self.t[0],
            rotated[1] + self.t[1],
            rotated[2] + self.t[2],
        ]
    }

    /// `self` after `child`, as for a parent placement and its relative one.
    fn compose(&self, child: &Self) -> Self {
        Self {
            x: self.apply_vector(child.x),
            y: self.apply_vector(child.y),
            z: self.apply_vector(child.z),
            t: self.apply(child.t),
        }
    }

    fn inverse(&self) -> Self {
        let t = [
            -dot(self.x, self.t),
            -dot(self.y, self.t),
            -dot(self.z, self.t),
        ];
        Self {
            x: [self.x[0], self.y[0], self.z[0]],
            y: [self.x[1], self.y[1], self.z[1]],
            z: [self.x[2], self.y[2], self.z[2]],
            t,
        }
    }
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn scale(a: [f64; 3], factor: f64) -> [f64; 3] {
    [a[0] * factor, a[1] * factor, a[2] * factor]
}

fn subtract(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn normalize(a: [f64; 3]) -> [f64; 3] {
    let length = dot(a, a).sqrt();
    assert!(length > 0.5, "expected a unit direction, got {a:?}");
    scale(a, 1.0 / length)
}

fn direction(step: &Step, id: u32) -> [f64; 3] {
    let entity = &step[&id];
    assert_eq!(entity.kind, "IFCDIRECTION");
    point3(&entity.args[0])
}

fn axis_placement(step: &Step, id: u32) -> Placement {
    let entity = &step[&id];
    assert_eq!(entity.kind, "IFCAXIS2PLACEMENT3D");
    let location = &step[&reference(&entity.args[0])];
    assert_eq!(location.kind, "IFCCARTESIANPOINT");
    let t = point3(&location.args[0]);
    let z = if entity.args[1] == "$" {
        [0.0, 0.0, 1.0]
    } else {
        normalize(direction(step, reference(&entity.args[1])))
    };
    let x = if entity.args[2] == "$" {
        [1.0, 0.0, 0.0]
    } else {
        direction(step, reference(&entity.args[2]))
    };
    assert!(
        (dot(x, x).sqrt() - 1.0).abs() < TOL,
        "IFCDIRECTION is not unit"
    );
    let x = normalize(subtract(x, scale(z, dot(x, z))));
    let y = cross(z, x);
    Placement { x, y, z, t }
}

fn world_placement(step: &Step, id: u32) -> Placement {
    let entity = &step[&id];
    assert_eq!(
        entity.kind, "IFCLOCALPLACEMENT",
        "not a local placement on #{id}"
    );
    let parent = if entity.args[0] == "$" {
        Placement::identity()
    } else {
        world_placement(step, reference(&entity.args[0]))
    };
    parent.compose(&axis_placement(step, reference(&entity.args[1])))
}

fn building_id(step: &Step, guid: Option<&str>) -> u32 {
    let mut found = step
        .iter()
        .filter(|(_, entity)| entity.kind == "IFCBUILDING")
        .filter(|(_, entity)| guid.is_none_or(|wanted| ifc_string(&entity.args[0]) == wanted))
        .map(|(id, _)| *id);
    let id = found
        .next()
        .expect("an IFCBUILDING with the wanted GlobalId");
    assert!(found.next().is_none(), "more than one IFCBUILDING matched");
    id
}

fn building_placement(step: &Step, building: u32) -> Placement {
    world_placement(step, reference(&step[&building].args[5]))
}

fn aggregated_children(step: &Step, parent: u32) -> Vec<u32> {
    let mut children = Vec::new();
    for entity in step.values() {
        if entity.kind != "IFCRELAGGREGATES" {
            continue;
        }
        if reference(&entity.args[4]) == parent {
            children.extend(reference_list(&entity.args[5]));
        }
    }
    children
}

fn contained_elements(step: &Step, storey: u32) -> Vec<u32> {
    let mut elements = Vec::new();
    for entity in step.values() {
        if entity.kind == "IFCRELCONTAINEDINSPATIALSTRUCTURE"
            && reference(&entity.args[5]) == storey
        {
            elements.extend(reference_list(&entity.args[4]));
        }
    }
    elements
}

fn storeys_under(step: &Step, building: u32) -> Vec<u32> {
    aggregated_children(step, building)
        .into_iter()
        .filter(|id| {
            step.get(id)
                .is_some_and(|entity| entity.kind == "IFCBUILDINGSTOREY")
        })
        .collect()
}

fn building_walls(step: &Step, building: u32) -> Vec<u32> {
    let mut walls = Vec::new();
    for storey in storeys_under(step, building) {
        for element in contained_elements(step, storey) {
            if step
                .get(&element)
                .is_some_and(|entity| entity.kind == "IFCWALL")
            {
                walls.push(element);
            }
        }
    }
    walls.sort_unstable();
    walls.dedup();
    walls
}

fn wall_origins(step: &Step, building: u32) -> Vec<[f64; 3]> {
    building_walls(step, building)
        .into_iter()
        .map(|wall| world_placement(step, reference(&step[&wall].args[5])).t)
        .collect()
}

fn rotation_z(degrees: f64, origin_feet: [f64; 3]) -> Placement {
    let radians = degrees.to_radians();
    let (sine, cosine) = radians.sin_cos();
    Placement {
        x: [cosine, sine, 0.0],
        y: [-sine, cosine, 0.0],
        z: [0.0, 0.0, 1.0],
        t: [
            origin_feet[0] * 0.3048,
            origin_feet[1] * 0.3048,
            origin_feet[2] * 0.3048,
        ],
    }
}

fn assert_close(got: f64, wanted: f64, what: &str) {
    assert!(
        (got - wanted).abs() < TOL,
        "{what}: got {got}, wanted {wanted}"
    );
}

fn assert_placement_close(got: &Placement, wanted: &Placement, what: &str) {
    assert_close(got.t[0], wanted.t[0], what);
    assert_close(got.t[1], wanted.t[1], what);
    assert_close(got.t[2], wanted.t[2], what);
    for (name, a, b) in [
        ("x", got.x, wanted.x),
        ("y", got.y, wanted.y),
        ("z", got.z, wanted.z),
    ] {
        for axis in 0..3 {
            assert_close(a[axis], b[axis], &format!("{what} ({name}[{axis}])"));
        }
    }
}

fn assert_point_multiset(got: &[[f64; 3]], wanted: &[[f64; 3]], what: &str) {
    assert_eq!(got.len(), wanted.len(), "{what}: point count");
    let mut unused = wanted.to_vec();
    for point in got {
        let index = unused
            .iter()
            .position(|candidate| {
                subtract(*candidate, *point)
                    .iter()
                    .all(|difference| difference.abs() < TOL)
            })
            .unwrap_or_else(|| panic!("{what}: unexpected point {point:?}; wanted {wanted:?}"));
        unused.swap_remove(index);
    }
}

fn is_ifc_root(kind: &str) -> bool {
    kind.starts_with("IFCREL")
        || kind.ends_with("TYPE")
        || matches!(
            kind,
            "IFCPROJECT"
                | "IFCSITE"
                | "IFCBUILDING"
                | "IFCBUILDINGSTOREY"
                | "IFCWALL"
                | "IFCDUCTFITTING"
                | "IFCPROPERTYSET"
                | "IFCELEMENTQUANTITY"
        )
}

fn assert_unique_root_global_ids(step: &Step) {
    let mut seen = HashSet::new();
    for (id, entity) in step {
        if !is_ifc_root(&entity.kind) {
            continue;
        }
        let guid = ifc_string(&entity.args[0]);
        assert_eq!(guid.len(), 22, "bad GlobalId on #{id} {}", entity.kind);
        assert!(
            seen.insert(guid.clone()),
            "duplicate GlobalId {guid} on #{id} {}",
            entity.kind
        );
    }
}

fn entity_count(step: &Step, kind: &str) -> usize {
    step.values().filter(|entity| entity.kind == kind).count()
}

#[test]
fn linked_merge_is_opt_in_and_requires_its_folder() {
    let dir = fixture_dir();
    let temp = TempDir::new("rvt-2290-opt-in");
    let host = dir.join("linked-host-2020.rvt");
    let output = temp.0.join("host.ifc");
    let result = run_ifc(&host, &output, None, &[]);
    assert!(
        result.status.success(),
        "default export failed:\n{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(!stderr.contains("linked-wing-2020"), "{stderr}");
    let text = std::fs::read_to_string(&output).expect("read host-only export");
    let counts = summarize_ifc_step(&text).entity_counts;
    assert_eq!(counts.get("IFCPROJECT"), Some(&1));
    assert_eq!(counts.get("IFCSITE"), Some(&1));
    assert_eq!(counts.get("IFCBUILDING"), Some(&1));
    assert_eq!(counts.get("IFCBUILDINGSTOREY"), Some(&3));
    assert_eq!(counts.get("IFCWALL"), Some(&2));

    let missing = temp.0.join("no-such-link-folder");
    let failed_output = temp.0.join("missing.ifc");
    let failed = run_ifc(&host, &failed_output, Some(&missing), &[]);
    assert!(!failed.status.success(), "missing link folder was accepted");
    let stderr = String::from_utf8_lossy(&failed.stderr);
    assert!(stderr.contains("linked-wing-2020.rvt"), "{stderr}");
    assert!(stderr.contains("--allow-partial"), "{stderr}");
    assert!(!failed_output.exists(), "a failed merge wrote an IFC");

    // With `--allow-partial` the project is written without them, and it says so.
    let without = run_ifc(&host, &failed_output, Some(&missing), &["--allow-partial"]);
    let stderr = String::from_utf8_lossy(&without.stderr);
    assert!(without.status.success(), "{stderr}");
    assert!(stderr.contains("linked-wing-2020.rvt"), "{stderr}");
    let written = std::fs::read_to_string(&failed_output).expect("read the export without links");
    assert_eq!(written, text);
}

#[test]
fn linked_models_keep_buildings_storeys_and_geometry_in_link_frames() {
    let dir = fixture_dir();
    let temp = TempDir::new("rvt-2290-fixture");
    let host_rvt = dir.join("linked-host-2020.rvt");
    let wing_rvt = dir.join("linked-wing-2020.rvt");

    let host_only = export_text(&host_rvt, &temp.0.join("host-only.ifc"), None);
    let wing_only = export_text(&wing_rvt, &temp.0.join("wing-only.ifc"), None);
    let merged = export_text(&host_rvt, &temp.0.join("merged.ifc"), Some(&dir));

    let counts = summarize_ifc_step(&merged).entity_counts;
    assert_eq!(counts.get("IFCPROJECT"), Some(&1));
    assert_eq!(counts.get("IFCUNITASSIGNMENT"), Some(&1));
    assert_eq!(counts.get("IFCSITE"), Some(&3));
    assert_eq!(counts.get("IFCBUILDING"), Some(&3));
    assert_eq!(counts.get("IFCBUILDINGSTOREY"), Some(&9));
    assert_eq!(counts.get("IFCWALL"), Some(&8));

    let host_step = parse_step(&host_only);
    let wing_step = parse_step(&wing_only);
    let merged_step = parse_step(&merged);
    assert_eq!(entity_count(&host_step, "IFCWALL"), 2);
    assert_eq!(entity_count(&wing_step, "IFCWALL"), 3);
    assert_unique_root_global_ids(&merged_step);

    let host_building = building_id(&host_step, None);
    let wing_building = building_id(&wing_step, None);
    let host_guid = ifc_string(&host_step[&host_building].args[0]);
    let wing_guid = ifc_string(&wing_step[&wing_building].args[0]);
    let host_frame = building_placement(&host_step, host_building);
    let wing_frame = building_placement(&wing_step, wing_building);
    let wing_relative: Vec<[f64; 3]> = wall_origins(&wing_step, wing_building)
        .into_iter()
        .map(|point| wing_frame.inverse().apply(point))
        .collect();

    let link_a = rotation_z(30.0, [30.0, 5.0, 0.0]);
    let link_b = rotation_z(-45.0, [55.0, 15.0, 2.0]);
    let none = Placement::identity();
    for (what, guid, link, origins) in [
        (
            "host",
            host_guid,
            none,
            wall_origins(&host_step, host_building),
        ),
        (
            "first link",
            once(LINK_A, &wing_guid),
            link_a,
            wing_relative.clone(),
        ),
        (
            "second link",
            once(LINK_B, &wing_guid),
            link_b,
            wing_relative,
        ),
    ] {
        let building = building_id(&merged_step, Some(&guid));
        let frame = host_frame.compose(&link);
        assert_placement_close(&building_placement(&merged_step, building), &frame, what);
        assert_eq!(storeys_under(&merged_step, building).len(), 3, "{what}");
        let wanted: Vec<[f64; 3]> = origins.iter().map(|point| frame.apply(*point)).collect();
        assert_point_multiset(&wall_origins(&merged_step, building), &wanted, what);
    }
}

/// What a file has of an object: its class, with both its names for a site or a building, what
/// it's in, and for a site or a building where it is in the project, metres.
type Held = (String, String, Option<Placement>);

/// The sites, buildings, storeys, walls and wall types of a file by their GlobalId. A storey is
/// known by its building and name instead: the project was saved by Revit 2020, whose own export
/// gives it another GlobalId than Revit 2024's does, and rvt-rs writes that of Revit 2020.
fn spatial_tree(step: &Step, metres: f64) -> BTreeMap<String, Held> {
    let mut holders: HashMap<u32, u32> = HashMap::new();
    for entity in step.values() {
        let (holder, held) = match entity.kind.as_str() {
            "IFCRELAGGREGATES" => (&entity.args[4], &entity.args[5]),
            "IFCRELCONTAINEDINSPATIALSTRUCTURE" => (&entity.args[5], &entity.args[4]),
            _ => continue,
        };
        for id in reference_list(held) {
            let another = holders.insert(id, reference(holder));
            assert_eq!(another, None, "#{id} is in two places");
        }
    }
    let known_by = |id: u32| {
        let entity = &step[&id];
        if entity.kind == "IFCBUILDINGSTOREY" {
            // Two encoded letters in a row are written as one run or as two.
            let name = ifc_string(&entity.args[2]).replace(r"\X0\\X2\", "");
            let building = &step[&holders[&id]];
            return format!("{} {name}", ifc_string(&building.args[0]));
        }
        ifc_string(&entity.args[0])
    };
    let mut tree = BTreeMap::new();
    for (id, entity) in step {
        let place = match entity.kind.as_str() {
            "IFCSITE" | "IFCBUILDING" => {
                let mut place = world_placement(step, reference(&entity.args[5]));
                place.t = scale(place.t, metres);
                Some(place)
            }
            "IFCBUILDINGSTOREY" | "IFCWALL" | "IFCWALLTYPE" => None,
            _ => continue,
        };
        let holder = holders
            .get(id)
            .map_or(String::new(), |holder| known_by(*holder));
        let mut what = entity.kind.clone();
        if place.is_some() {
            what += &format!(" {} {}", entity.args[2], entity.args[7]);
        }
        tree.insert(known_by(*id), (what, holder, place));
    }
    tree
}

#[test]
fn a_merged_export_has_the_sites_storeys_walls_and_global_ids_of_revits() {
    let dir = fixture_dir();
    let temp = TempDir::new("rvt-2290-revit");
    let merged = export_text(
        &dir.join("linked-host-2020.rvt"),
        &temp.0.join("merged.ifc"),
        Some(&dir),
    );
    let revit = std::fs::read_to_string(dir.join("host-and-links-in-one-file.revit-2024.ifc"))
        .expect("read Revit's export of the host with its links");
    // Three sites, buildings and wall types, nine storeys and eight walls.
    assert_same_tree(&merged, &revit, 26);
}

/// Whether both files have the same `count` objects of [`spatial_tree`], in the same places.
fn assert_same_tree(ours: &str, revit: &str, count: usize) {
    let ours = spatial_tree(&parse_step(ours), 1.0);
    let revit = spatial_tree(&parse_step(revit), 0.001);
    let names: Vec<&String> = ours.keys().collect();
    assert_eq!(names, revit.keys().collect::<Vec<_>>());
    assert_eq!(names.len(), count);
    for (name, (kind, holder, place)) in &revit {
        let (our_kind, our_holder, our_place) = &ours[name];
        assert_eq!((our_kind, our_holder), (kind, holder), "{name}");
        match (our_place, place) {
            (Some(ours), Some(place)) => assert_placement_close(ours, place, name),
            (None, None) => {}
            _ => panic!("{name}: only one has a place"),
        }
    }
}

/// Revit 2024 saved this host with a link that's loaded, one that's unloaded, one that's mirrored,
/// one that holds another, one that another is overlaid in, and an unloaded one that holds another.
#[test]
fn a_link_of_each_kind_is_there_or_left_out_as_in_revits_export() {
    let dir = fixture_dir();
    let temp = TempDir::new("rvt-2530-kinds");
    let links = temp.0.join("links");
    std::fs::create_dir(&links).expect("create the folder of the links");
    // By the names that the host has for them. Nobody looks for the other three.
    for (file, name) in [
        ("linked-wing-2020.rvt", "wing-loaded.rvt"),
        ("linked-wing-2020.rvt", "wing-held.rvt"),
        ("wing-holding.revit-2024.rvt", "wing-holding.rvt"),
        ("wing-overlaying.revit-2024.rvt", "wing-overlaying.rvt"),
    ] {
        std::fs::copy(dir.join(file), links.join(name)).expect("copy a linked file");
    }
    let output = temp.0.join("merged.ifc");
    let host = dir.join("host-with-links-of-each-kind.revit-2024.rvt");
    let result = run_ifc(&host, &output, Some(&links), &[]);
    let said = String::from_utf8_lossy(&result.stderr);
    assert!(result.status.success(), "{said}");
    for (name, why) in [
        ("wing-unloaded.rvt", "is unloaded"),
        ("wing-holding-unloaded.rvt", "is unloaded"),
        ("wing-mirrored.rvt", "is mirrored"),
    ] {
        assert!(said.contains(&format!("{name:?} {why}")), "{name}: {said}");
    }
    assert!(said.contains("4 link(s) in it"), "{said}");
    let merged = std::fs::read_to_string(&output).expect("read the exported IFC");
    let revit = std::fs::read_to_string(dir.join("links-of-each-kind-in-one-file.revit-2024.ifc"))
        .expect("read Revit's export of the host with its links");
    // Five sites, buildings and wall types, fifteen storeys and fourteen walls.
    assert_same_tree(&merged, &revit, 44);
}

/// The IFC that rvt-rs writes for `project` in the project corpus.
fn project_export(project: &str, temp: &TempDir) -> Option<String> {
    let Some(corpus) = std::env::var_os("RVT_PROJECT_CORPUS_DIR").map(PathBuf::from) else {
        eprintln!("skipping: RVT_PROJECT_CORPUS_DIR is not set");
        return None;
    };
    let path = corpus.join(project);
    if !path.exists() {
        eprintln!("skipping: {} is missing", path.display());
        return None;
    }
    Some(export_text(&path, &temp.0.join("project.ifc"), None))
}

/// The GlobalIds of a file's objects of class `kind`, sorted.
fn ids_of(step: &Step, kind: &str) -> BTreeSet<String> {
    step.values()
        .filter(|entity| entity.kind == kind)
        .map(|entity| ifc_string(&entity.args[0]))
        .collect()
}

/// Revit 2024 made one IFC of this fixture's host with Core Interior linked, turned by 30 degrees
/// and moved. The table has a line for each class: how many GlobalIds of Core Interior's objects
/// are in that file, and the SHA-256 of them, sorted, each with a line feed. Classes with an
/// id among them that Revit makes from a text aren't in it (RE-607).
#[test]
fn core_interior_as_a_link_has_revits_global_ids() {
    let dir = fixture_dir();
    let temp = TempDir::new("rvt-2290-core-interior");
    let Some(linked) = project_export("2024_Core_Interior.rvt", &temp) else {
        return;
    };
    let host = export_text(
        &dir.join("linked-host-2020.rvt"),
        &temp.0.join("host.ifc"),
        None,
    );
    let (sin, cos) = 30.0_f64.to_radians().sin_cos();
    let merged = merge_step(
        &host,
        &[StepLink {
            instance_global_id: "18byYY6wz76uYEvoHbMehX",
            basis: [[cos, -sin, 0.0], [sin, cos, 0.0], [0.0, 0.0, 1.0]],
            origin_feet: [100.0, 50.0, 10.0],
            step: &linked,
        }],
    )
    .expect("merge the host with Core Interior");
    let host = parse_step(&host);
    let merged = parse_step(&merged);

    let table = dir.join("core-interior-as-a-link.revit-2024.global-ids.tsv");
    let table = std::fs::read_to_string(table).expect("read the ids of Revit's export");
    let mut compared = 0;
    for line in table.lines() {
        let [class, count, wanted] = line.split('\t').collect::<Vec<_>>()[..] else {
            panic!("not three columns: {line}");
        };
        let kind = class.to_ascii_uppercase();
        let ids: Vec<String> = ids_of(&merged, &kind)
            .difference(&ids_of(&host, &kind))
            .cloned()
            .collect();
        assert_eq!(ids.len().to_string(), count, "{class}");
        let digest = Sha256::digest(ids.iter().map(|id| format!("{id}\n")).collect::<String>());
        let digest: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
        assert_eq!(
            digest, wanted,
            "{class}: GlobalIds other than in Revit's export"
        );
        compared += ids.len();
    }
    assert_eq!(compared, 1282);
}

const IDENTITY_ROWS: [[f64; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

fn guid(tag: &str) -> String {
    let guid = format!("0{tag:0>21}");
    assert_eq!(guid.len(), 22, "test tag {tag} is too long");
    guid
}

/// A project with a duct fitting on its one storey, whose power unit and `Axis`
/// subcontext only a linked file has here. It's written a second later.
fn mini_step(tag: &str, linked: bool) -> String {
    let g = |item: &str| format!("'{}'", guid(&format!("{tag}{item}")));
    let mut lines = vec![
        "ISO-10303-21;".to_owned(),
        "DATA;".to_owned(),
        format!(
            " #1=IFCPROJECT({},#54,'{tag}',$,$,$,$,(#30),#40);",
            g("project")
        ),
        format!(" #2=IFCSITE({},$,$,$,$,#29,$,$,$,$,$,$,$,$);", g("site")),
        format!(
            " #3=IFCBUILDING({},$,$,$,$,#10,$,$,$,$,$,$);",
            g("building")
        ),
        format!(
            " #4=IFCBUILDINGSTOREY({},$,$,$,$,#11,$,$,$,$);",
            g("storey")
        ),
        format!(" #5=IFCDUCTFITTING({},$,$,$,$,#12,$,$,$);", g("fitting")),
        format!(" #6=IFCRELAGGREGATES({},$,$,$,#1,(#2));", g("rootRel")),
        format!(" #7=IFCRELAGGREGATES({},$,$,$,#2,(#3));", g("siteRel")),
        format!(" #8=IFCRELAGGREGATES({},$,$,$,#3,(#4));", g("bldRel")),
        format!(
            " #9=IFCRELCONTAINEDINSPATIALSTRUCTURE({},$,$,$,(#5),#4);",
            g("contain")
        ),
        " #10=IFCLOCALPLACEMENT(#29,#13);".to_owned(),
        " #11=IFCLOCALPLACEMENT(#10,#13);".to_owned(),
        " #12=IFCLOCALPLACEMENT(#11,#13);".to_owned(),
        " #13=IFCAXIS2PLACEMENT3D(#16,#17,#18);".to_owned(),
        " #16=IFCCARTESIANPOINT((0.,0.,0.));".to_owned(),
        " #17=IFCDIRECTION((0.,0.,1.));".to_owned(),
        " #18=IFCDIRECTION((1.,0.,0.));".to_owned(),
        format!(" #25=IFCPROPERTYSET({},$,'Pset',$,(#26));", g("pset")),
        " #26=IFCPROPERTYSINGLEVALUE('0abcdefghijklmnopqrstu',$,IFCTEXT('#1; (x)'),$);".to_owned(),
        " #29=IFCLOCALPLACEMENT($,#13);".to_owned(),
        " #30=IFCGEOMETRICREPRESENTATIONCONTEXT($,'Model',3,1.E-5,#13,$);".to_owned(),
        " #41=IFCSIUNIT(*,.LENGTHUNIT.,$,.METRE.);".to_owned(),
        " #50=IFCPERSON($,$,'maker',$,$,$,$,$);".to_owned(),
        " #51=IFCORGANIZATION($,'maker',$,$,$);".to_owned(),
        " #52=IFCPERSONANDORGANIZATION(#50,#51,$);".to_owned(),
        " #53=IFCAPPLICATION(#51,'1','maker','maker');".to_owned(),
        format!(
            " #54=IFCOWNERHISTORY(#52,#53,$,.NOCHANGE.,$,$,$,{});",
            1 + u32::from(linked)
        ),
    ];
    if linked {
        lines.extend([
            " #31=IFCGEOMETRICREPRESENTATIONSUBCONTEXT('Axis','Model',*,*,*,*,#30,$,.GRAPH_VIEW.,$);"
                .to_owned(),
            " #40=IFCUNITASSIGNMENT((#41,#42));".to_owned(),
            " #42=IFCSIUNIT(*,.POWERUNIT.,$,.WATT.);".to_owned(),
        ]);
    } else {
        lines.push(" #40=IFCUNITASSIGNMENT((#41));".to_owned());
    }
    lines.extend(["ENDSEC;".to_owned(), "END-ISO-10303-21;".to_owned()]);
    lines.join("\n") + "\n"
}

#[test]
fn a_file_linked_twice_shares_what_a_project_has_once() {
    let host = mini_step("host", false);
    let wing = mini_step("wing", true);
    assert_eq!(merge_step(&host, &[]).expect("host with no links"), host);

    let instance_a = guid("instanceA");
    let instance_b = guid("instanceB");
    let link = |instance_global_id, basis, origin_feet| StepLink {
        instance_global_id,
        basis,
        origin_feet,
        step: &wing,
    };
    let mirrored = [[1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0]];
    let stretched = [[2.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    for (refused, why) in [
        (
            link("not-a-global-id", IDENTITY_ROWS, [0.0; 3]),
            "instance GlobalId",
        ),
        (link(&instance_a, mirrored, [0.0; 3]), "mirrored"),
        (link(&instance_a, stretched, [0.0; 3]), "not a rotation"),
        (
            link(&instance_a, IDENTITY_ROWS, [f64::NAN, 0.0, 0.0]),
            "non-finite",
        ),
    ] {
        let error = merge_step(&host, &[refused]).expect_err(why).to_string();
        assert!(error.contains(why), "{why}: {error}");
    }

    let quarter_turn = [[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]];
    let merged = merge_step(
        &host,
        &[
            link(&instance_a, IDENTITY_ROWS, [0.0; 3]),
            link(&instance_b, quarter_turn, [10.0, 0.0, 0.0]),
        ],
    )
    .expect("merge host with two links");
    let step = parse_step(&merged);

    // Each object of the wing is there twice, with a GlobalId of its own each time. What only looks
    // like a GlobalId or a reference stays as it is.
    assert_unique_root_global_ids(&step);
    let ids: HashSet<String> = step
        .values()
        .filter(|entity| is_ifc_root(&entity.kind))
        .map(|entity| ifc_string(&entity.args[0]))
        .collect();
    let of_a_link = [
        "site", "building", "storey", "rootRel", "siteRel", "bldRel", "contain", "pset",
    ];
    for link in [&instance_a, &instance_b] {
        for item in of_a_link {
            let own = guid(&format!("wing{item}"));
            assert!(!ids.contains(&own), "{item}");
            assert!(ids.contains(&once(link, &own)), "{item}");
        }
        assert!(ids.contains(&twice(link, &guid("wingfitting"))));
    }
    assert_eq!(ids.len(), 10 + 2 * (of_a_link.len() + 1));
    let property = "IFCPROPERTYSINGLEVALUE('0abcdefghijklmnopqrstu',$,IFCTEXT('#1; (x)'),$)";
    assert_eq!(merged.matches(property).count(), 3);

    // One project, with one context of each kind and each unit once.
    let project = *step
        .iter()
        .find(|(_, entity)| entity.kind == "IFCPROJECT")
        .expect("a project")
        .0;
    assert_eq!(entity_count(&step, "IFCPROJECT"), 1);
    assert_eq!(aggregated_children(&step, project).len(), 3);
    assert_eq!(entity_count(&step, "IFCGEOMETRICREPRESENTATIONCONTEXT"), 1);
    assert_eq!(
        entity_count(&step, "IFCGEOMETRICREPRESENTATIONSUBCONTEXT"),
        1
    );
    let axis = step
        .values()
        .find(|entity| entity.kind == "IFCGEOMETRICREPRESENTATIONSUBCONTEXT")
        .expect("the wing's subcontext");
    assert_eq!(axis.args[6], step[&project].args[7].replace(['(', ')'], ""));
    for once in [
        "IFCPERSON",
        "IFCORGANIZATION",
        "IFCPERSONANDORGANIZATION",
        "IFCAPPLICATION",
        "IFCOWNERHISTORY",
        "IFCUNITASSIGNMENT",
    ] {
        assert_eq!(entity_count(&step, once), 1, "{once}");
    }
    let units = &step[&reference(&step[&project].args[8])];
    let mut kinds: Vec<&str> = reference_list(&units.args[0])
        .iter()
        .map(|unit| step[unit].args[1].as_str())
        .collect();
    kinds.sort_unstable();
    assert_eq!(kinds, [".LENGTHUNIT.", ".POWERUNIT."]);

    for (guid, wanted) in [
        (guid("hostbuilding"), Placement::identity()),
        (
            once(&instance_a, &guid("wingbuilding")),
            Placement::identity(),
        ),
        (
            once(&instance_b, &guid("wingbuilding")),
            rotation_z(90.0, [10.0, 0.0, 0.0]),
        ),
    ] {
        let building = building_id(&step, Some(&guid));
        assert_eq!(storeys_under(&step, building).len(), 1);
        assert_placement_close(&building_placement(&step, building), &wanted, &guid);
    }
}
