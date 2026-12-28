//! Two public Autodesk architectural samples guard ordinary geometry. The
//! generated graph tests the opt-in admission rule without a private RVT.
use rvt::research::native_parameters::ObjectGraph;
use serde_json::{Value, json};
use std::process::Command;

fn reference(index: Option<usize>) -> Value {
    json!({"pointer_token": index.map_or(0, |value| value + 1), "offset": 0})
}

fn face_fields(surface: usize, ring: usize) -> Value {
    json!({
        "m_pFirstLoop": reference(Some(ring)),
        "m_pSurf": reference(Some(surface)),
        "m_faceRegions": [],
        "m_faceFlags_v9": 0,
        "m_renderStyleId": 0,
    })
}

fn ring_fields(owner: usize, start: usize) -> Value {
    json!({
        "m_pFace": reference(Some(owner)),
        "m_next": reference(Some(start)),
        "m_nextLoop": reference(None),
        "m_open": false,
    })
}

fn edge_fields(
    owners: [Option<usize>; 2],
    successors: [Option<usize>; 2],
    samples: &[[[f64; 2]; 2]],
) -> Value {
    let point = |uv| json!({"uv": uv});
    json!({
        "m_pFace": owners.map(reference),
        "m_next": successors.map(reference),
        "m_firstAndLastEdgePnts": [point(samples[0]), point(*samples.last().unwrap())],
        "m_interiorEdgePnts": samples[1..samples.len() - 1].iter().copied().map(point).collect::<Vec<_>>(),
    })
}

fn single_sided(owner: usize, successor: usize, from: [f64; 2], to: [f64; 2]) -> Value {
    edge_fields(
        [Some(owner), None],
        [Some(successor), None],
        &[[from, [0., 0.]], [to, [0., 0.]]],
    )
}

fn object_graph<const N: usize>(records: [(&str, Value); N]) -> ObjectGraph {
    let objects: Vec<_> = records
        .into_iter()
        .enumerate()
        .map(|(index, (class, fields))| {
            json!({
                "class_tag": 0, "class_name": class, "token": index + 1,
                "start": 0, "fields_end": 0, "fields": fields,
            })
        })
        .collect();
    serde_json::from_value(json!({"consumed_bytes": 0, "objects": objects, "edges": []}))
        .expect("generated face graph")
}

fn hermite_perimeter(gap: f64, returning_cubic: bool) -> ObjectGraph {
    const FACE: usize = 1;
    const SURFACE: usize = 2;
    const RING: usize = 3;
    const FIRST: usize = 4;
    let v = if returning_cubic {
        vec![0., 0.5, 0.5 + gap, 1.]
    } else {
        vec![0., 1.]
    };
    let nodes: Vec<_> = v
        .iter()
        .flat_map(|&y| {
            [0., 1.].map(move |x| {
                let slope = if returning_cubic && y == 0.5 {
                    100.
                } else if returning_cubic && y == 0.5 + gap {
                    -100.
                } else {
                    0.
                };
                json!({
                    "m_iPoint": [x,y,0.],
                    "m_iTangent": [[1., 0., 0.], [0., 1., slope]],
                    "m_iMixedDer": [0., 0., 0.],
                })
            })
        })
        .collect();
    object_graph([
        ("Geometry", json!({"m_pFaces": [reference(Some(FACE))]})),
        ("Face", face_fields(SURFACE, RING)),
        (
            "HermiteSurf",
            json!({
                "m_uParams": [0.,1.], "m_vParams": v, "m_periodic": [false,false],
                "m_orientFlag": true, "m_Envelope": {"m_corners":[[0.,0.],[1.,1.]]},
                "m_NodeArray": nodes,
            }),
        ),
        ("EdgeLoop", ring_fields(FACE, FIRST)),
        ("Edge", single_sided(FACE, FIRST + 1, [0., 0.], [1., 0.])),
        ("Edge", single_sided(FACE, FIRST + 2, [1., 0.], [1., 0.5])),
        (
            "Edge",
            single_sided(FACE, FIRST + 3, [1., 0.5 + gap], [1., 1.]),
        ),
        ("Edge", single_sided(FACE, FIRST + 4, [1., 1.], [0., 1.])),
        ("Edge", single_sided(FACE, RING, [0., 1.], [0., 0.])),
    ])
}

const RECOVERY: &str = "RVT_2085_HERMITE_RECOVERY";

#[test]
fn generated_hermite_graph_requires_perimeter_repair() {
    use rvt::research::native_saved_mesh::graphics;

    const CASE: &str = "RVT_TEST_GENERATED_HERMITE_RECOVERY";
    let Ok(case) = std::env::var(CASE) else {
        for case in ["off", "repaired", "exact", "wide", "overlap", "returning"] {
            let mut child = Command::new(std::env::current_exe().unwrap());
            child
                .args([
                    "saved_hermite_recovery::generated_hermite_graph_requires_perimeter_repair",
                    "--exact",
                    "--nocapture",
                ])
                .env(CASE, case)
                .env_remove(RECOVERY)
                .env_remove("RVT_2085_HERMITE_PERIMETER");
            if case != "off" {
                child.env(RECOVERY, "1");
            }
            let output = child.output().expect("run the generated graph test");
            let stdout = String::from_utf8_lossy(&output.stdout);
            assert!(stdout.contains("running 1 test"), "{stdout}");
            assert!(
                output.status.success(),
                "{case}: {stdout}\n{}",
                String::from_utf8_lossy(&output.stderr)
            );
        }
        return;
    };

    let gap = match case.as_str() {
        "off" | "repaired" | "returning" => 5e-7,
        "exact" => 0.,
        "wide" => 2e-6,
        "overlap" => -5e-7,
        _ => panic!("unknown generated graph case"),
    };
    let graph = hermite_perimeter(gap, case == "returning");
    let result = graphics(&graph);
    match case.as_str() {
        "repaired" => {
            assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
            let [mesh] = result.primitives.as_slice() else {
                panic!("the repaired graph must draw one face");
            };
            let area: f64 = mesh
                .triangles
                .iter()
                .map(|t| {
                    let [a, b, c] = t.map(|i| mesh.vertices[i as usize]);
                    let twice = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
                    assert!(twice > 0., "inverted triangle");
                    twice * 0.5
                })
                .sum();
            assert!(
                (area - 1.).abs() < 1e-10,
                "repaired unit square has area {area}"
            );
        }
        "off" => {
            assert!(result.primitives.is_empty());
            assert!(
                result
                    .diagnostics
                    .iter()
                    .any(|d| d.contains("unsupported surface HermiteSurf")),
                "{:?}",
                result.diagnostics
            );
        }
        "exact" => {
            assert_eq!(result.primitives.len(), 1);
            assert!(
                result
                    .diagnostics
                    .iter()
                    .any(|d| d.contains("Hermite surface outside the coordinated repair scope")),
                "{:?}",
                result.diagnostics
            );
        }
        _ => {
            assert!(result.primitives.is_empty());
            assert!(
                result
                    .diagnostics
                    .iter()
                    .any(|d| d.contains("incomplete trim perimeter")),
                "{:?}",
                result.diagnostics
            );
        }
    }
}

#[test]
fn recovery_preserves_public_architectural_exports() {
    use rvt::ifc::saved_meshes::SavedMeshLimits;
    use rvt::ifc::{ExportNote, ExportOptions, run_export};
    use sha2::{Digest, Sha256};
    use std::{
        collections::{BTreeMap, BTreeSet},
        num::NonZeroUsize,
        path::{Path, PathBuf},
    };

    const CHILD: &str = "RVT_TEST_HERMITE_RECOVERY_EXPORT";
    const RESULT: &str = "hermite-recovery-export ";
    const HERMITE_OUTSIDE_SCOPE: &str = "Hermite surface outside the coordinated repair scope";
    const HERMITE_UNSUPPORTED: &str = "unsupported surface HermiteSurf";
    let normalize_hermite_refusal = |reason: &str| -> String {
        let Some(rest) = reason.strip_prefix("partial: ") else {
            return reason.to_owned();
        };
        let parts: Vec<&str> = rest.split("; ").collect();
        if !parts.contains(&HERMITE_OUTSIDE_SCOPE) {
            return reason.to_owned();
        }
        let normalized: BTreeSet<&str> = parts
            .into_iter()
            .map(|part| {
                if part == HERMITE_OUTSIDE_SCOPE {
                    HERMITE_UNSUPPORTED
                } else {
                    part
                }
            })
            .collect();
        format!(
            "partial: {}",
            normalized.into_iter().collect::<Vec<_>>().join("; ")
        )
    };
    if let Some(fixture) = std::env::var_os(CHILD) {
        let mut file = rvt::RevitFile::open(Path::new(&fixture)).expect("open public sample");
        let limit =
            SavedMeshLimits::default().with_max_graph_values(NonZeroUsize::new(2_000_000).unwrap());
        let run = run_export(
            &mut file,
            &ExportOptions::default().with_saved_mesh_limits(limit),
        )
        .expect("export public sample");
        assert!(run.unread.is_empty(), "the public export is incomplete");
        let saved = run
            .notes
            .iter()
            .find_map(|note| match note {
                ExportNote::SavedMeshes { replaced, .. } => Some(*replaced),
                _ => None,
            })
            .expect("Saved body replacement report");
        let mut model_json = serde_json::to_value(&run.model).unwrap();
        let mut diagnostics_json = serde_json::to_value(&run.diagnostics).unwrap();
        if std::env::var_os(RECOVERY).is_some() {
            if let Some(entities) = model_json.get_mut("entities").and_then(Value::as_array_mut) {
                for entity in entities {
                    let Some(set) = entity.get_mut("property_set").filter(|s| {
                        s.get("name").and_then(Value::as_str) == Some("RvtElementRecordGeometry")
                    }) else {
                        continue;
                    };
                    if let Some(props) = set.get_mut("properties").and_then(Value::as_array_mut) {
                        for prop in props {
                            if prop.get("name").and_then(Value::as_str) != Some("SavedMeshRefusal")
                            {
                                continue;
                            }
                            let Some(val) = prop
                                .get_mut("value")
                                .filter(|v| v.get("kind").and_then(Value::as_str) == Some("Text"))
                                .and_then(|v| v.get_mut("value"))
                            else {
                                continue;
                            };
                            if let Some(text) = val.as_str() {
                                *val = Value::String(normalize_hermite_refusal(text));
                            }
                        }
                    }
                }
            }
            if let Some(refusals) = diagnostics_json
                .get_mut("exported")
                .and_then(|exported| exported.get_mut("saved_mesh_refusals"))
                .and_then(Value::as_object_mut)
            {
                let mut folded = BTreeMap::<String, u64>::new();
                for (reason, count) in refusals.iter() {
                    let key = normalize_hermite_refusal(reason);
                    *folded.entry(key).or_default() += count.as_u64().unwrap();
                }
                *refusals = folded
                    .into_iter()
                    .map(|(k, v)| (k, Value::from(v)))
                    .collect();
            }
        }
        let fingerprint = |bytes: Vec<u8>| hex::encode(Sha256::digest(bytes));
        let model = fingerprint(serde_json::to_vec(&model_json).unwrap());
        let diagnostics = fingerprint(serde_json::to_vec(&diagnostics_json).unwrap());
        println!("{RESULT}{}", json!([saved, model, diagnostics]));
        return;
    }
    let Some(dir) = std::env::var_os("RVT_SAMPLE_PROJECTS_DIR") else {
        eprintln!("skipping: RVT_SAMPLE_PROJECTS_DIR is unset");
        return;
    };
    let dir = PathBuf::from(dir);
    let export = |fixture: &Path, recovery: bool| {
        let mut child = Command::new(std::env::current_exe().unwrap());
        for (name, _) in
            std::env::vars_os().filter(|(n, _)| n.to_string_lossy().starts_with("RVT_2085_"))
        {
            child.env_remove(name);
        }
        child
            .args([
                "saved_hermite_recovery::recovery_preserves_public_architectural_exports",
                "--exact",
                "--nocapture",
            ])
            .env(CHILD, fixture);
        if recovery {
            child.env(RECOVERY, "1");
        }
        let output = child.output().expect("run isolated public export");
        let stdout = String::from_utf8(output.stdout).expect("read public export result");
        assert!(
            output.status.success(),
            "{stdout}\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_str::<(usize, String, String)>(
            stdout
                .lines()
                .find_map(|line| line.strip_prefix(RESULT))
                .expect("find public export result"),
        )
        .unwrap()
    };
    let mut checked = 0usize;
    for (name, required) in [
        ("2023-racbasicsampleproject.rvt", true),
        ("2024-racbasicsampleproject.rvt", false),
    ] {
        let fixture = dir.join(name);
        if !fixture.is_file() {
            if required {
                eprintln!("skipping: public fixture {name} is unavailable");
            } else {
                eprintln!("note: optional public fixture {name} is not present");
            }
            continue;
        }
        let baseline = export(&fixture, false);
        let trial = export(&fixture, true);
        assert!(baseline.0 > 0, "{name}: no Saved bodies were drawn");
        assert_eq!(
            trial, baseline,
            "{name}: changed Saved count, model, or diagnostics outside the Hermite refusal label"
        );
        println!("{name}: {} Saved bodies preserved", baseline.0);
        checked += 1;
    }
    if checked == 0 {
        eprintln!(
            "skipping: no public architectural sample under {}",
            dir.display()
        );
    }
}
