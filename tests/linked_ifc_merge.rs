//! Opt-in linked-model merge: CLI contract, the original Revit 2020 fixture,
//! and the deterministic GlobalId rule (#2290).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

use rvt::ifc::compare::summarize_ifc_step;
use rvt::ifc::link_merge::{StepLink, merge_step};
use rvt::research::revit_global_ids::hashed_global_id;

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

fn run_ifc(input: &Path, output: &Path, link_dir: Option<&Path>) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_rvt-ifc"));
    command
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
    let result = run_ifc(input, output, link_dir);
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

fn wall_guids(step: &Step, building: u32) -> Vec<String> {
    building_walls(step, building)
        .into_iter()
        .map(|wall| ifc_string(&step[&wall].args[0]))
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
    let result = run_ifc(&host, &output, None);
    assert!(
        result.status.success(),
        "default export failed:\n{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(!stderr.to_ascii_lowercase().contains("merged"), "{stderr}");
    let text = std::fs::read_to_string(&output).expect("read host-only export");
    let counts = summarize_ifc_step(&text).entity_counts;
    assert_eq!(counts.get("IFCPROJECT"), Some(&1));
    assert_eq!(counts.get("IFCSITE"), Some(&1));
    assert_eq!(counts.get("IFCBUILDING"), Some(&1));
    assert_eq!(counts.get("IFCBUILDINGSTOREY"), Some(&3));
    assert_eq!(counts.get("IFCWALL"), Some(&2));

    let missing = temp.0.join("no-such-link-folder");
    let failed_output = temp.0.join("missing.ifc");
    let failed = run_ifc(&host, &failed_output, Some(&missing));
    assert!(!failed.status.success(), "missing link folder was accepted");
    let stderr = String::from_utf8_lossy(&failed.stderr);
    assert!(stderr.contains("linked model"), "{stderr}");
    assert!(stderr.contains("pass --link-dir"), "{stderr}");
    assert!(!failed_output.exists(), "a failed merge wrote an IFC");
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

    let wing_world = wall_origins(&wing_step, wing_building);
    let wing_relative: Vec<[f64; 3]> = wing_world
        .iter()
        .map(|point| wing_frame.inverse().apply(*point))
        .collect();
    let wing_wall_guids = wall_guids(&wing_step, wing_building);

    let merged_host = building_id(&merged_step, Some(&host_guid));
    let merged_a = building_id(&merged_step, Some(&wing_guid));
    let merged_b_guid = hashed_global_id(&format!("{LINK_B}:{wing_guid}"));
    let merged_b = building_id(&merged_step, Some(&merged_b_guid));

    assert_placement_close(
        &building_placement(&merged_step, merged_host),
        &host_frame,
        "host building world placement",
    );
    let link_a = rotation_z(30.0, [30.0, 5.0, 0.0]);
    let link_b = rotation_z(-45.0, [55.0, 15.0, 2.0]);
    assert_placement_close(
        &building_placement(&merged_step, merged_a),
        &host_frame.compose(&link_a),
        "first linked building world placement",
    );
    assert_placement_close(
        &building_placement(&merged_step, merged_b),
        &host_frame.compose(&link_b),
        "second linked building world placement",
    );

    for (label, building, link) in [
        ("host", merged_host, Placement::identity()),
        ("first link", merged_a, link_a),
        ("second link", merged_b, link_b),
    ] {
        assert_eq!(
            storeys_under(&merged_step, building).len(),
            3,
            "{label}: building storeys"
        );
        let wanted: Vec<[f64; 3]> = if label == "host" {
            wall_origins(&host_step, host_building)
        } else {
            wing_relative
                .iter()
                .map(|point| host_frame.apply(link.apply(*point)))
                .collect()
        };
        assert_point_multiset(
            &wall_origins(&merged_step, building),
            &wanted,
            &format!("{label} wall origins"),
        );
    }

    assert_eq!(
        wall_guids(&merged_step, merged_a),
        wing_wall_guids,
        "the first instance keeps the wing's own wall GlobalIds"
    );
    let mut wanted_b: Vec<String> = wing_wall_guids
        .iter()
        .map(|guid| hashed_global_id(&format!("{LINK_B}:{guid}")))
        .collect();
    wanted_b.sort();
    let mut got_b = wall_guids(&merged_step, merged_b);
    got_b.sort();
    assert_eq!(got_b, wanted_b);
}

const IDENTITY_ROWS: [[f64; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

fn guid(tag: &str) -> String {
    let guid = format!("0{tag:0>21}");
    assert_eq!(guid.len(), 22, "test tag {tag} is too long");
    guid
}

fn mini_step(tag: &str) -> String {
    let g = |item: &str| format!("'{}'", guid(&format!("{tag}{item}")));
    [
        "ISO-10303-21;".to_owned(),
        "DATA;".to_owned(),
        format!(" #1=IFCPROJECT({},$,'{}',$, $,$,$,$,$);", g("project"), tag),
        format!(" #2=IFCSITE({},$,$,$,$,$,$,$,$,$,$,$,$,$);", g("site")),
        format!(
            " #3=IFCBUILDING({},$,$,$,$,#10,$,$,$,$,$,$);",
            g("building")
        ),
        format!(
            " #4=IFCBUILDINGSTOREY({},$,$,$,$,#11,$,$,$,$);",
            g("storey")
        ),
        format!(" #5=IFCWALL({},$,$,$,$,#12,$,$,$);", g("wall")),
        format!(" #6=IFCRELAGGREGATES({},$,$,$,#1,(#2));", g("rootRel")),
        format!(" #7=IFCRELAGGREGATES({},$,$,$,#2,(#3));", g("siteRel")),
        format!(" #8=IFCRELAGGREGATES({},$,$,$,#3,(#4));", g("bldRel")),
        format!(
            " #9=IFCRELCONTAINEDINSPATIALSTRUCTURE({},$,$,$,(#5),#4);",
            g("contain")
        ),
        " #10=IFCLOCALPLACEMENT($,#13);".to_owned(),
        " #11=IFCLOCALPLACEMENT(#10,#14);".to_owned(),
        " #12=IFCLOCALPLACEMENT(#11,#15);".to_owned(),
        " #13=IFCAXIS2PLACEMENT3D(#16,#17,#18);".to_owned(),
        " #14=IFCAXIS2PLACEMENT3D(#19,#20,#21);".to_owned(),
        " #15=IFCAXIS2PLACEMENT3D(#22,#23,#24);".to_owned(),
        " #16=IFCCARTESIANPOINT((0.,0.,0.));".to_owned(),
        " #17=IFCDIRECTION((0.,0.,1.));".to_owned(),
        " #18=IFCDIRECTION((1.,0.,0.));".to_owned(),
        " #19=IFCCARTESIANPOINT((0.,0.,0.));".to_owned(),
        " #20=IFCDIRECTION((0.,0.,1.));".to_owned(),
        " #21=IFCDIRECTION((1.,0.,0.));".to_owned(),
        " #22=IFCCARTESIANPOINT((0.,0.,0.));".to_owned(),
        " #23=IFCDIRECTION((0.,0.,1.));".to_owned(),
        " #24=IFCDIRECTION((1.,0.,0.));".to_owned(),
        format!(" #25=IFCPROPERTYSET({},$,'Pset',$,(#26));", g("pset")),
        " #26=IFCPROPERTYSINGLEVALUE('0abcdefghijklmnopqrstu',$,$,IFCTEXT('x'),$);".to_owned(),
        "ENDSEC;".to_owned(),
        "END-ISO-10303-21;".to_owned(),
    ]
    .join("\n")
        + "\n"
}

#[test]
fn merge_step_remaps_colliding_roots_from_instance_guid_without_touching_property_names() {
    let host = mini_step("host");
    let wing = mini_step("wing");
    let unchanged = merge_step(&host, &[]).expect("host with no links");
    assert_eq!(unchanged.step, host);
    assert!(unchanged.renamed_global_ids.is_empty());

    let invalid = merge_step(
        &host,
        &[StepLink {
            instance_global_id: "not-a-global-id",
            basis: IDENTITY_ROWS,
            origin_feet: [0.0; 3],
            step: &wing,
        }],
    )
    .expect_err("an invalid instance GlobalId must be rejected");
    assert!(
        invalid.to_string().contains("instance GlobalId"),
        "unexpected error: {invalid}"
    );

    let instance_a = guid("instanceA");
    let instance_b = guid("instanceB");
    let half_turn_rows = [[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]];
    let merged = merge_step(
        &host,
        &[
            StepLink {
                instance_global_id: &instance_a,
                basis: IDENTITY_ROWS,
                origin_feet: [0.0; 3],
                step: &wing,
            },
            StepLink {
                instance_global_id: &instance_b,
                basis: half_turn_rows,
                origin_feet: [10.0, 0.0, 0.0],
                step: &wing,
            },
        ],
    )
    .expect("merge host with two links");
    assert_eq!(merged.renamed_global_ids, vec![0, 8]);
    assert_eq!(
        merged.step.matches("'0abcdefghijklmnopqrstu'").count(),
        3,
        "the GlobalId-shaped property name must not be remapped"
    );
    for missing in ["project", "rootRel"] {
        assert!(
            !merged
                .step
                .contains(&format!("'{}'", guid(&format!("wing{missing}")))),
            "the linked {missing} should have been dropped"
        );
    }
    for suffix in [
        "site", "building", "storey", "wall", "siteRel", "bldRel", "contain", "pset",
    ] {
        let original = guid(&format!("wing{suffix}"));
        let wanted = hashed_global_id(&format!("{instance_b}:{original}"));
        assert_eq!(
            merged.step.matches(&format!("'{wanted}'")).count(),
            1,
            "second link {suffix} should have the documented hashed GlobalId"
        );
        assert_eq!(
            merged.step.matches(&format!("'{original}'")).count(),
            1,
            "the first link {suffix} should keep its own GlobalId"
        );
    }

    let step = parse_step(&merged.step);
    assert_unique_root_global_ids(&step);
    let host_building = building_id(&step, Some(&guid("hostbuilding")));
    let a_building = building_id(&step, Some(&guid("wingbuilding")));
    let b_guid = hashed_global_id(&format!("{instance_b}:{}", guid("wingbuilding")));
    let b_building = building_id(&step, Some(&b_guid));
    assert_eq!(entity_count(&step, "IFCBUILDING"), 3);
    assert_eq!(storeys_under(&step, host_building).len(), 1);
    assert_eq!(storeys_under(&step, a_building).len(), 1);
    assert_eq!(storeys_under(&step, b_building).len(), 1);
    assert_placement_close(
        &building_placement(&step, host_building),
        &Placement::identity(),
        "synthetic host building placement",
    );
    assert_placement_close(
        &building_placement(&step, a_building),
        &Placement::identity(),
        "first link placement follows its m_Trf",
    );
    let b = building_placement(&step, b_building);
    let wanted_b = rotation_z(90.0, [10.0, 0.0, 0.0]);
    assert_placement_close(&b, &wanted_b, "second link placement follows its m_Trf");
}
