//! #2290: a host's Revit links, from `RvtLinkSymbol` and `RvtLinkInstance`.
//!
//! The reader joins each instance's `InstanceInfo.m_symbolId` to its type and
//! returns that type's name and saved path with the instance's stored
//! placement. These tests read the three public real-file families named in
//! the issue: the four RE1 models, the BIM4LCA housing models with linked IFC,
//! and Autodesk's rac_basic / rst_basic pairs. They skip a corpus whose
//! environment variable is unset. The host in `corpus/original-linked-2020`
//! is always read: its two links are turned and moved, by its author's notes
//! (RE-605).

use rvt::RevitFile;
use rvt::research::native_linked_models::{LinkPlacement, LinkedModel, linked_models};
use rvt::research::revit_global_ids::revit_global_ids;
use std::path::{Path, PathBuf};

const IDENTITY: [[f64; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
const TURNED: [[f64; 3]; 3] = [
    [0.4904209244764496, -0.8714856951411565, 0.0],
    [0.8714856951411565, 0.4904209244764496, 0.0],
    [0.0, 0.0, 1.0],
];

fn read(path: &Path) -> Vec<LinkedModel> {
    let mut file =
        RevitFile::open(path).unwrap_or_else(|error| panic!("open {}: {error:#}", path.display()));
    linked_models(&mut file)
        .unwrap_or_else(|error| panic!("linked models of {}: {error:#}", path.display()))
}

fn link(instance_id: u64, symbol_id: u64, name: &str, path: &str, origin: [f64; 3]) -> LinkedModel {
    LinkedModel {
        instance_id,
        symbol_id,
        name: name.to_string(),
        path: path.to_string(),
        placement: LinkPlacement {
            basis: IDENTITY,
            origin,
        },
        parent_id: None,
        unloaded: false,
    }
}

fn turned(instance_id: u64, symbol_id: u64, name: &str, path: &str) -> LinkedModel {
    let mut model = link(instance_id, symbol_id, name, path, [0.0, 0.0, 0.0]);
    model.placement.basis = TURNED;
    model
}

#[test]
fn re1_linked_models_have_their_type_and_instance_pairs() {
    let Some(dir) = std::env::var_os("RVT_PROJECT_CORPUS_DIR").map(PathBuf::from) else {
        eprintln!("skipping: RVT_PROJECT_CORPUS_DIR is not set");
        return;
    };
    let expected = [
        (
            "RE1-Architecture.rvt",
            vec![
                link(
                    462688,
                    462687,
                    "RE1-Electrical.rvt",
                    "RE1-Electrical.rvt",
                    [0.0, 0.0, 0.0],
                ),
                link(
                    462691,
                    462690,
                    "RE1-Mechanical.rvt",
                    "RE1-Mechanical.rvt",
                    [0.0, 0.0, 0.0],
                ),
                link(
                    462694,
                    462693,
                    "RE1-Plumbing.rvt",
                    "RE1-Plumbing.rvt",
                    [0.0, 0.0, 0.0],
                ),
            ],
        ),
        (
            "RE1-Mechanical.rvt",
            vec![link(423983, 423982, "RE1.rvt", "RE1.rvt", [0.0, 0.0, 0.0])],
        ),
        (
            "RE1-Plumbing.rvt",
            vec![
                link(423983, 423982, "RE1.rvt", "RE1.rvt", [0.0, 0.0, 0.0]),
                link(
                    424003,
                    424002,
                    "RE1-Electrical.rvt",
                    "RE1-Electrical.rvt",
                    [0.0, 0.0, 0.0],
                ),
                link(
                    424006,
                    424005,
                    "RE1-Mechanical.rvt",
                    "RE1-Mechanical.rvt",
                    [0.0, 0.0, 0.0],
                ),
            ],
        ),
        (
            "RE1-Electrical.rvt",
            vec![link(423983, 423982, "RE1.rvt", "RE1.rvt", [0.0, 0.0, 0.0])],
        ),
    ];
    let mut total = 0;
    let mut every_model = true;
    for (name, links_wanted) in expected {
        let path = dir.join(name);
        if !path.is_file() {
            eprintln!("{name} is not in this folder");
            every_model = false;
            continue;
        }
        let links = read(&path);
        assert_eq!(links, links_wanted, "{name}");
        assert!(
            links
                .iter()
                .all(|model| !model.name.is_empty() && !model.path.is_empty()),
            "{name}: every link names a model and a saved path"
        );
        total += links.len();
    }
    if total == 0 {
        eprintln!("skipping: none of the RE1 models is in RVT_PROJECT_CORPUS_DIR");
    }
    if every_model {
        assert_eq!(total, 8, "the four RE1 models link each other in 8 pairs");
    }
}

#[test]
fn nordic_linked_models_keep_the_stored_linked_ifc_rotations() {
    let Some(dir) = std::env::var_os("RVT_NORDIC_LCA_DIR").map(PathBuf::from) else {
        eprintln!("skipping: RVT_NORDIC_LCA_DIR is not set");
        return;
    };
    let concrete_ele =
        "..\\..\\..\\Saapuneet\\SÄH\\ELE_NordicLCA_Housing_Concrete_BuildingPermit.ifc.RVT";
    let concrete_hvac =
        "..\\..\\..\\Saapuneet\\LVI\\HVAC_NordicLCA_Housing_Concrete_BuildingPermit.ifc.RVT";
    let concrete_terrain = "..\\..\\..\\..\\Revit MAASTOT\\Building Permit\\ARK_NordicLCA_Housing_Terrain-Concrete_BuildingPermit.rvt";
    let concrete_hvac_rvt =
        "..\\..\\..\\Saapuneet\\LVI\\HVAC_NordicLCA_Housing_Concrete_BuildingPermit.rvt";
    let timber_hvac = "..\\..\\..\\LVI\\HVAC_NordicLCA_Housing_Timber_BuildingPermit.ifc.RVT";
    let timber_terrain = "..\\..\\..\\Revit MAASTOT\\Building Permit\\ARK_NordicLCA_Housing_Terrain-Timber_BuildingPermit.rvt";
    let timber_hvac_rvt =
        "..\\..\\saapuneet\\LVI\\HVAC_NordicLCA_Housing_Timber_BuildingPermit.rvt";
    let expected = [
        (
            "ARK_NordicLCA_Housing_Concrete_As-Built.rvt",
            vec![
                turned(
                    2167925,
                    2167924,
                    "ELE_NordicLCA_Housing_Concrete_BuildingPermit.ifc",
                    concrete_ele,
                ),
                turned(
                    2181670,
                    2181669,
                    "RAK_NordicLCA_Housing_Concrete_KOPIO.ifc",
                    "..\\RAK_NordicLCA_Housing_Concrete_KOPIO.ifc.RVT",
                ),
                link(
                    2190485,
                    2190484,
                    "HVAC_NordicLCA_Housing_Concrete_BuildingPermit.rvt",
                    concrete_hvac_rvt,
                    [0.0, 0.0, 0.0],
                ),
                turned(
                    2191988,
                    2191987,
                    "HVAC_NordicLCA_Housing_Concrete_BuildingPermit.ifc",
                    concrete_hvac,
                ),
                link(
                    2205676,
                    2205675,
                    "ARK_NordicLCA_Housing_Terrain-Concrete_BuildingPermit.rvt",
                    concrete_terrain,
                    [0.0, 0.0, 0.0],
                ),
            ],
        ),
        (
            "ARK_NordicLCA_Housing_Concrete_BuildingPermit.rvt",
            vec![
                turned(
                    2167925,
                    2167924,
                    "ELE_NordicLCA_Housing_Concrete_BuildingPermit.ifc",
                    concrete_ele,
                ),
                turned(
                    2168440,
                    2168439,
                    "HVAC_NordicLCA_Housing_Concrete_BuildingPermit.ifc",
                    concrete_hvac,
                ),
                link(
                    2178220,
                    2178219,
                    "ARK_NordicLCA_Housing_Terrain-Concrete_BuildingPermit.rvt",
                    concrete_terrain,
                    [0.0, 0.0, 0.0],
                ),
            ],
        ),
        (
            "ARK_NordicLCA_Housing_Timber_As-Built.rvt",
            vec![
                turned(
                    2320474,
                    2320473,
                    "HVAC_NordicLCA_Housing_Timber_BuildingPermit.ifc",
                    timber_hvac,
                ),
                link(
                    2320970,
                    2320969,
                    "ARK_NordicLCA_Housing_Terrain-Timber_BuildingPermit.rvt",
                    timber_terrain,
                    [0.0, 0.0, 0.0],
                ),
                link(
                    2333288,
                    2333287,
                    "HVAC_NordicLCA_Housing_Timber_BuildingPermit.rvt",
                    timber_hvac_rvt,
                    [0.0, 0.0, 0.0],
                ),
            ],
        ),
        (
            "ARK_NordicLCA_Housing_Timber_BuildingPermit.rvt",
            vec![
                turned(
                    2320474,
                    2320473,
                    "HVAC_NordicLCA_Housing_Timber_BuildingPermit.ifc",
                    timber_hvac,
                ),
                link(
                    2320970,
                    2320969,
                    "ARK_NordicLCA_Housing_Terrain-Timber_BuildingPermit.rvt",
                    timber_terrain,
                    [0.0, 0.0, 0.0],
                ),
                link(
                    2333288,
                    2333287,
                    "HVAC_NordicLCA_Housing_Timber_BuildingPermit.rvt",
                    timber_hvac_rvt,
                    [0.0, 0.0, 0.0],
                ),
            ],
        ),
    ];
    let mut total = 0;
    let mut turned_ifc = 0;
    // CI fetches the two models at building permit alone.
    let mut every_model = true;
    for (name, wanted) in expected {
        let path = dir.join(name);
        if !path.is_file() {
            eprintln!("{name} is not in this folder");
            every_model = false;
            continue;
        }
        let links = read(&path);
        // Each of these links was unloaded when its model was saved (RE-607).
        let unloaded = |model: LinkedModel| LinkedModel {
            unloaded: true,
            ..model
        };
        let wanted: Vec<_> = wanted.into_iter().map(unloaded).collect();
        assert_eq!(links, wanted, "{name}");
        for model in &links {
            if model.placement.basis != IDENTITY {
                assert_eq!(model.placement.basis, TURNED, "{name}: {}", model.name);
                assert!(model.name.ends_with(".ifc"), "{name}: {}", model.name);
                turned_ifc += 1;
            }
        }
        total += links.len();
    }
    if total == 0 {
        eprintln!("skipping: none of the housing models is in RVT_NORDIC_LCA_DIR");
    }
    if every_model {
        assert_eq!(total, 14, "the four housing models hold 14 links");
        assert_eq!(turned_ifc, 7, "seven linked IFCs are turned");
    }
    if turned_ifc != 0 {
        let degrees = TURNED[1][0].atan2(TURNED[0][0]).to_degrees();
        assert!((degrees - 60.6317485270016).abs() < 1e-10, "{degrees}");
    }
}

#[test]
fn autodesk_basic_samples_expose_the_stored_link_reference() {
    let Some(dir) = std::env::var_os("RVT_SAMPLE_PROJECTS_DIR").map(PathBuf::from) else {
        eprintln!("skipping: RVT_SAMPLE_PROJECTS_DIR is not set");
        return;
    };
    let mut checked = 0;
    for year in 2016..=2027 {
        let (rac, rst) = if year <= 2019 {
            (
                format!("{year}-rac_basic_sample_project.rvt"),
                format!("{year}-rst_basic_sample_project.rvt"),
            )
        } else {
            (
                format!("{year}-racbasicsampleproject.rvt"),
                format!("{year}-rstbasicsampleproject.rvt"),
            )
        };
        let rac_path = dir.join(&rac);
        if rac_path.is_file() {
            assert!(read(&rac_path).is_empty(), "{rac} has no links");
            checked += 1;
        }
        let rst_path = dir.join(&rst);
        if !rst_path.is_file() {
            continue;
        }
        let links = read(&rst_path);
        assert_eq!(links.len(), 1, "{rst}");
        let model = &links[0];
        assert_eq!(
            (model.instance_id, model.symbol_id),
            (1250030, 1250029),
            "{rst}"
        );
        assert_eq!(model.name, "rac_basic_sample_project.rvt", "{rst}");
        assert!(
            model
                .path
                .ends_with("\\Desktop\\rac_basic_sample_project.rvt"),
            "{rst}: {}",
            model.path
        );
        assert_eq!(
            model.placement,
            LinkPlacement {
                basis: IDENTITY,
                origin: [0.0, 0.0, 0.0],
            },
            "{rst}"
        );
        checked += 1;
    }
    if checked == 0 {
        eprintln!("skipping: no Autodesk basic sample projects are available");
    }
}

/// The coordinates or direction of record `id` in a STEP file, one record to a line.
fn numbers(step: &str, id: &str) -> [f64; 3] {
    let start = format!("#{id}= ");
    let line = step
        .lines()
        .find(|line| line.starts_with(&start))
        .unwrap_or_else(|| panic!("no record {id}"));
    let found: Vec<f64> = line
        .split(['(', ')', ','])
        .filter_map(|part| part.parse().ok())
        .collect();
    found
        .try_into()
        .unwrap_or_else(|found| panic!("record {id} has {found:?}"))
}

#[test]
fn a_link_is_where_its_author_put_it_and_revit_exports_it_elsewhere() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("corpus/original-linked-2020");
    let host = folder.join("linked-host-2020.rvt");
    let links = read(&host);
    // The instance, its turn about z in degrees and its place in feet.
    let authored = [
        (2488, 30.0_f64, [30.0, 5.0, 0.0]),
        (2490, -45.0, [55.0, 15.0, 2.0]),
    ];
    assert_eq!(links.len(), authored.len());
    for (link, (instance, degrees, origin)) in links.iter().zip(authored) {
        assert_eq!((link.instance_id, link.symbol_id), (instance, 2487));
        assert_eq!(link.name, "linked-wing-2020.rvt");
        assert!(link.path.ends_with("linked-wing-2020.rvt"), "{}", link.path);
        assert_eq!(link.placement.origin, origin, "{instance}");
        let (sin, cos) = degrees.to_radians().sin_cos();
        let turned = [[cos, -sin, 0.0], [sin, cos, 0.0], [0.0, 0.0, 1.0]];
        for (row, wanted) in link.placement.basis.iter().zip(turned) {
            for (value, wanted) in row.iter().zip(wanted) {
                assert!((value - wanted).abs() < 1e-12, "{instance}: {row:?}");
            }
        }
    }

    let ids = revit_global_ids(&mut RevitFile::open(&host).expect("open")).expect("GlobalIds");
    assert_eq!(ids[&2488], "2n$R59POT9mRY8KbtPq14Z");
    assert_eq!(ids[&2490], "2n$R59POT9mRY8KbtPq14X");

    // Revit has B's building at B's place times the inverse of A's: the move that takes A to B in
    // the host. B as seen from A would be the inverse of A's place times B's.
    let (a, b) = (&links[0].placement, &links[1].placement);
    let place: [f64; 3] = std::array::from_fn(|k| {
        let back = |axis: usize| -> f64 { (0..3).map(|k| a.basis[k][axis] * a.origin[k]).sum() };
        b.origin[k]
            - (0..3)
                .map(|axis| b.basis[k][axis] * back(axis))
                .sum::<f64>()
    });
    let x_axis: [f64; 3] = std::array::from_fn(|k| {
        (0..3)
            .map(|axis| b.basis[k][axis] * a.basis[0][axis])
            .sum::<f64>()
    });
    let step = std::fs::read_to_string(folder.join("host-with-links.linked-B.ifc")).expect("IFC");
    assert!(step.contains("#33= IFCLOCALPLACEMENT(#592,#804);"));
    assert!(step.contains("#804= IFCAXIS2PLACEMENT3D(#800,#20,#802);"));
    let (point, direction) = (numbers(&step, "800"), numbers(&step, "802"));
    for k in 0..3 {
        assert!(
            (place[k] - point[k] / 304.8).abs() < 1e-6,
            "{place:?} {point:?}"
        );
        assert!(
            (x_axis[k] - direction[k]).abs() < 1e-6,
            "{x_axis:?} {direction:?}"
        );
    }
}
