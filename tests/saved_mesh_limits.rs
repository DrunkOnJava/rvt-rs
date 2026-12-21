//! A generated Saved graphics file exercises recovery. The public Autodesk
//! 2023 sample projects guard compatibility and graph limits, and are listed in
//! research/autodesk-sample-projects.tsv. Put the RVTs in RVT_SAMPLE_PROJECTS_DIR
//! with their year-prefixed names.

#[path = "common/saved_recovery_fixture.rs"]
mod saved_recovery_fixture;

use rvt::control::{CancelToken, Stage, WalkerControl};
use rvt::ifc::entities::{BrepTriangle, IfcEntity, SolidShape};
use rvt::ifc::saved_meshes::{
    SavedMeshLimits, SavedMeshRecovery, SavedMeshReport, SavedMeshScope,
    attach_scoped_with_control, attach_scoped_with_limits_and_control,
    attach_scoped_with_limits_recovery_and_control,
};
use rvt::ifc::{
    ExportNote, ExportOptions, ExportQualityMode, IfcModel, SavedMeshChoice, run_export,
};
use rvt::{Error, RevitFile};
use sha2::{Digest, Sha256};
use std::num::NonZeroUsize;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};
use std::{fs, process::Command};

fn sample_path(name: &str) -> Option<PathBuf> {
    let Some(directory) = std::env::var_os("RVT_SAMPLE_PROJECTS_DIR") else {
        eprintln!("skipping: RVT_SAMPLE_PROJECTS_DIR is unset");
        return None;
    };
    let path = PathBuf::from(directory).join(name);
    if !path.is_file() {
        eprintln!("skipping: public sample {name} is unavailable");
        return None;
    }
    Some(path)
}

fn sample(name: &str) -> Option<(RevitFile, IfcModel)> {
    let mut file = RevitFile::open(sample_path(name)?).expect("open public sample");
    let base = run_export(
        &mut file,
        &ExportOptions::default()
            .with_mode(ExportQualityMode::Scaffold)
            .with_saved_meshes(SavedMeshChoice::Off),
    )
    .expect("export without Saved attach");
    assert!(base.unread.is_empty(), "public sample export is incomplete");
    Some((file, base.model))
}

fn attach(
    file: &mut RevitFile,
    body: &IfcModel,
    scope: SavedMeshScope,
    limits: SavedMeshLimits,
) -> (IfcModel, SavedMeshReport) {
    let mut model = body.clone();
    let report = attach_scoped_with_limits_and_control(
        file,
        &mut model,
        scope,
        limits,
        &WalkerControl::default(),
    )
    .expect("attach with limits");
    (model, report)
}

fn assert_same_attach(
    actual: &(IfcModel, SavedMeshReport),
    expected: &(IfcModel, SavedMeshReport),
) {
    assert_eq!(actual.1, expected.1, "attach report");
    assert!(
        serde_json::to_vec(&actual.0).unwrap() == serde_json::to_vec(&expected.0).unwrap(),
        "complete IFC model differs"
    );
}

fn legacy(
    file: &mut RevitFile,
    body: &IfcModel,
    scope: SavedMeshScope,
) -> (IfcModel, SavedMeshReport) {
    let mut model = body.clone();
    let report = attach_scoped_with_control(file, &mut model, scope, &WalkerControl::default())
        .expect("legacy attach");
    (model, report)
}

#[test]
fn generated_hermite_file_distinguishes_recovery_requests() {
    let mut file = RevitFile::open_bytes(saved_recovery_fixture::synthetic_file())
        .expect("open generated Saved graphics file");
    let body = saved_recovery_fixture::boxed_model();
    let mut attach = |recovery| {
        let mut model = body.clone();
        let report = attach_scoped_with_limits_recovery_and_control(
            &mut file,
            &mut model,
            SavedMeshScope::All,
            SavedMeshLimits::default(),
            recovery,
            &WalkerControl::default(),
        )
        .expect("attach the generated Saved face");
        assert_eq!(report.candidates, 1, "the synthetic box is a candidate");
        (model, report)
    };

    // These requests use one file and one process environment. Ignoring the
    // policy would make both requests keep the box or both draw the face.
    let standard = attach(SavedMeshRecovery::Standard);
    let shared = attach(SavedMeshRecovery::SharedBoundary);
    assert_eq!(standard.1.replaced, 0, "Standard must retain the box");
    assert_eq!(shared.1.replaced, 1, "SharedBoundary must replace the box");
    assert_same_attach(
        &attach(SavedMeshRecovery::SharedBoundaryWithAgreeingStrip),
        &shared,
    );
    assert_same_attach(&attach(SavedMeshRecovery::Standard), &standard);

    let IfcEntity::BuildingElement {
        solid_shape: None,
        extrusion: Some(_),
        ..
    } = &standard.0.entities[0]
    else {
        panic!("Standard lost the record box");
    };
    let IfcEntity::BuildingElement {
        solid_shape:
            Some(SolidShape::TriangulatedFaceSet {
                vertices_feet,
                triangles,
            }),
        ..
    } = &shared.0.entities[0]
    else {
        panic!("SharedBoundary did not attach the recovered face");
    };
    assert_eq!(triangles.len(), 4);
    let area: f64 = triangles
        .iter()
        .map(|&BrepTriangle(a, b, c)| {
            let [a, b, c] = [a, b, c].map(|index| vertices_feet[index as usize]);
            let twice_area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
            assert!(
                twice_area > 0.,
                "recovered face contains an inverted triangle"
            );
            0.5 * twice_area
        })
        .sum();
    assert!(
        (area - 1.).abs() < 1e-10,
        "recovered unit-square area {area}"
    );
}

#[test]
fn public_samples_keep_saved_recovery_within_the_attach_request() {
    const CHILD: &str = "RVT_TEST_SAVED_RECOVERY_REQUEST";
    const RESULT: &str = "saved-recovery-request ";
    const SWITCHES: [&str; 6] = [
        "RVT_2085_HERMITE_RECOVERY",
        "RVT_2085_SHARED_PLANE_ANCHOR",
        "RVT_2085_SHARED_CHORD_SUBDIVISIONS",
        "RVT_2085_HERMITE_PERIMETER",
        "RVT_2085_NARROW_TRIM_STRIP",
        "RVT_AGREEING_STRIP_PLAN",
    ];
    let names = [
        "2023-racbasicsampleproject.rvt",
        "2023-rstbasicsampleproject.rvt",
    ];
    if std::env::var_os("RVT_SAMPLE_PROJECTS_DIR").is_none() {
        eprintln!("skipping: RVT_SAMPLE_PROJECTS_DIR is unset");
        return;
    }

    // Some compatibility switches are cached at first use. Each child has its
    // own environment and replays every policy on the same open Revit file.
    if let Some(compatibility) = std::env::var_os(CHILD) {
        for name in names {
            let (mut file, body) =
                sample(name).expect("both Autodesk 2023 samples must be present");
            let limits = SavedMeshLimits::default();
            let scope = SavedMeshScope::All;
            let original = legacy(&mut file, &body, scope);
            let mut scoped = |mode| {
                let mut model = body.clone();
                let report = attach_scoped_with_limits_recovery_and_control(
                    &mut file,
                    &mut model,
                    scope,
                    limits,
                    mode,
                    &WalkerControl::default(),
                )
                .expect("attach with an explicit recovery policy");
                (model, report)
            };
            let standard = scoped(SavedMeshRecovery::Standard);
            let shared = scoped(SavedMeshRecovery::SharedBoundary);
            let strip = scoped(SavedMeshRecovery::SharedBoundaryWithAgreeingStrip);
            assert_same_attach(&scoped(SavedMeshRecovery::Standard), &standard);
            assert_same_attach(&scoped(SavedMeshRecovery::SharedBoundary), &shared);
            assert_same_attach(
                &scoped(SavedMeshRecovery::SharedBoundaryWithAgreeingStrip),
                &strip,
            );
            let mut expected = shared.1.clone();
            expected.triangles = strip.1.triangles;
            assert_eq!(
                strip.1, expected,
                "the strip plan preserves attachment and refusal counts"
            );
            if name == "2023-rstbasicsampleproject.rvt" {
                assert!(
                    serde_json::to_vec(&strip.0).unwrap() != serde_json::to_vec(&shared.0).unwrap(),
                    "the public structural sample must exercise the strip plan"
                );
            }
            let equivalent = if compatibility == "enabled" {
                &strip
            } else {
                &standard
            };
            assert!(equivalent.1.replaced > 0, "expected real Saved geometry");
            assert_same_attach(&original, equivalent);
            assert_same_attach(&legacy(&mut file, &body, scope), &original);

            let low = limits.with_max_graph_values(NonZeroUsize::MIN);
            let mut refused = body.clone();
            let report = attach_scoped_with_limits_recovery_and_control(
                &mut file,
                &mut refused,
                scope,
                low,
                SavedMeshRecovery::SharedBoundary,
                &WalkerControl::default(),
            )
            .expect("attach at the minimum graph limit");
            assert_eq!(report.replaced, 0);
            assert_same_attach(&(refused, report), &attach(&mut file, &body, scope, low));

            let cancel = CancelToken::new();
            let signal = cancel.clone();
            let control =
                WalkerControl::default()
                    .with_cancel(cancel)
                    .with_progress(move |event| {
                        if event.stage == Stage::SavedMeshes && event.done > 0 {
                            signal.cancel();
                        }
                    });
            let error = attach_scoped_with_limits_recovery_and_control(
                &mut file,
                &mut body.clone(),
                scope,
                limits,
                SavedMeshRecovery::SharedBoundary,
                &control,
            )
            .expect_err("cancel after meshing starts");
            assert!(matches!(
                error.downcast_ref::<Error>(),
                Some(Error::Cancelled)
            ));
            assert_same_attach(&legacy(&mut file, &body, scope), &original);

            for (model, report) in [standard, shared, strip] {
                let mut fingerprint = Sha256::new();
                fingerprint.update(serde_json::to_vec(&model).unwrap());
                fingerprint.update(format!("{report:?}"));
                println!(
                    "{RESULT}{name} {} {}",
                    report.replaced,
                    hex::encode(fingerprint.finalize())
                );
            }
        }
        return;
    }

    let replay = |compatibility: &str| {
        let mut command = Command::new(std::env::current_exe().unwrap());
        command
            .args([
                "saved_mesh_limits::public_samples_keep_saved_recovery_within_the_attach_request",
                "--exact",
                "--nocapture",
            ])
            .env(CHILD, compatibility);
        for name in SWITCHES {
            command.env_remove(name);
            if compatibility == "enabled" {
                command.env(name, "1");
            }
        }
        let output = command
            .output()
            .expect("replay Saved attachment in an isolated process");
        let stdout = String::from_utf8(output.stdout).expect("read public replay output");
        assert!(
            output.status.success(),
            "{stdout}\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let fingerprints: Vec<_> = stdout
            .lines()
            .filter_map(|line| line.strip_prefix(RESULT).map(str::to_owned))
            .collect();
        assert_eq!(
            fingerprints.len(),
            3 * names.len(),
            "every policy ran per fixture"
        );
        fingerprints
    };
    assert_eq!(
        replay("disabled"),
        replay("enabled"),
        "explicit policy changed with the environment"
    );
}

#[test]
fn public_structural_sample_obeys_the_graph_budget_boundary() {
    let Some((mut file, body)) = sample("2023-rstbasicsampleproject.rvt") else {
        return;
    };
    let scope = SavedMeshScope::All;
    let defaults = SavedMeshLimits::default();
    let limit = |values| defaults.with_max_graph_values(NonZeroUsize::new(values).unwrap());
    // The largest Saved graph whose refusal changes the attach holds 47,659
    // values on this sample (probes/examples/probe_2276_saved_graph_boundary.rs
    // finds it): one under it, the attach replaces fewer bodies; at it, the
    // attach is the default one. Until #2273 drew framing whose section is not
    // its rectangle from its saved mesh, refusing that graph changed nothing,
    // and the boundary was 20,292. What is held is how the counts relate, not
    // the counts, which move with the saved-mesh decoder.
    let incomplete = attach(&mut file, &body, scope, limit(47_658));
    let complete = attach(&mut file, &body, scope, limit(47_659));
    assert!(
        incomplete.1.replaced > 0,
        "a graph under the limit still attaches"
    );
    assert!(
        incomplete.1.replaced < complete.1.replaced,
        "a graph over the limit is refused"
    );
    let legacy = legacy(&mut file, &body, scope);
    assert_same_attach(&complete, &legacy);
    assert_same_attach(&attach(&mut file, &body, scope, defaults), &legacy);
    assert_same_attach(&attach(&mut file, &body, scope, limit(47_658)), &incomplete);
}

#[test]
fn public_architectural_sample_replays_default_and_refused_requests() {
    let Some((mut file, body)) = sample("2023-racbasicsampleproject.rvt") else {
        return;
    };
    let defaults = SavedMeshLimits::default();
    let low = defaults.with_max_graph_values(NonZeroUsize::MIN);
    for scope in [SavedMeshScope::All, SavedMeshScope::DoorsAndWindows] {
        let refused = attach(&mut file, &body, scope, low);
        assert_eq!(refused.1.replaced, 0);
        assert!(
            serde_json::to_string(&refused.0)
                .unwrap()
                .contains("native field value budget exceeded"),
            "expected the ordinary Saved refusal"
        );
        let legacy = legacy(&mut file, &body, scope);
        assert!(legacy.1.replaced > 0, "the default attach replaces bodies");
        assert_same_attach(&attach(&mut file, &body, scope, defaults), &legacy);
        assert_same_attach(&attach(&mut file, &body, scope, low), &refused);
    }
}

#[test]
fn public_structural_sample_retries_after_saved_graphics_cancellation() {
    let Some((mut file, body)) = sample("2023-rstbasicsampleproject.rvt") else {
        return;
    };
    let scope = SavedMeshScope::All;
    let limits =
        SavedMeshLimits::default().with_max_graph_values(NonZeroUsize::new(47_659).unwrap());
    let token = CancelToken::new();
    let signal = token.clone();
    let control = WalkerControl::default()
        .with_cancel(token.clone())
        .with_progress(move |event| {
            if event.stage == Stage::SavedGraphics {
                signal.cancel();
            }
        });

    let error = attach_scoped_with_limits_and_control(
        &mut file,
        &mut body.clone(),
        scope,
        limits,
        &control,
    )
    .expect_err("cancelled attach");
    assert!(token.is_cancelled());
    assert!(matches!(
        error.downcast_ref::<Error>(),
        Some(Error::Cancelled)
    ));
    let retried = attach(&mut file, &body, scope, limits);
    assert_same_attach(&retried, &legacy(&mut file, &body, scope));
}

#[test]
fn public_structural_whole_export_applies_the_saved_graph_limit() {
    let Some(path) = sample_path("2023-rstbasicsampleproject.rvt") else {
        return;
    };
    let export = |options: &ExportOptions| {
        let mut file = RevitFile::open(&path).expect("open public sample");
        let run = run_export(&mut file, options).expect("export with Saved graph limits");
        assert!(run.unread.is_empty(), "public sample export is incomplete");
        run
    };
    let default_options = ExportOptions::default();
    let limits =
        |max| SavedMeshLimits::default().with_max_graph_values(NonZeroUsize::new(max).unwrap());
    assert_eq!(default_options.saved_mesh_limits, limits(1_000_000));
    let with_limit = |max| default_options.clone().with_saved_mesh_limits(limits(max));
    let default = export(&default_options);
    let replaced = |run: &rvt::ifc::ExportRun| {
        run.notes.iter().find_map(|note| match note {
            ExportNote::SavedMeshes { replaced, .. } => Some(*replaced),
            _ => None,
        })
    };
    let under_limit = export(&with_limit(47_658));
    let at_limit = export(&with_limit(47_659));
    let incomplete = replaced(&under_limit).expect("Saved attach report at the lower limit");
    let complete = replaced(&at_limit).expect("Saved attach report at the boundary");
    assert!(incomplete > 0 && incomplete < complete);
    assert_eq!(Some(complete), replaced(&default));
    assert!(
        serde_json::to_vec(&at_limit.model).unwrap() == serde_json::to_vec(&default.model).unwrap(),
        "the explicit admitting limit must reproduce the default model"
    );
    let disabled = export(&with_limit(47_659).with_saved_meshes(SavedMeshChoice::Off));
    assert_eq!(replaced(&disabled), None);
}

#[test]
fn public_structural_ifc_cli_uses_the_default_and_explicit_saved_limits() {
    let Some(path) = sample_path("2023-rstbasicsampleproject.rvt") else {
        return;
    };
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let folder = std::env::temp_dir().join(format!(
        "rvt-saved-graph-cli-{}-{nonce}",
        std::process::id()
    ));
    fs::create_dir(&folder).expect("create the Saved graph CLI output directory");
    let export = |label: &str, limit: Option<&str>| {
        let ifc = folder.join(format!("{label}.ifc"));
        let diagnostics = folder.join(format!("{label}.json"));
        let mut command = Command::new(env!("CARGO_BIN_EXE_rvt-ifc"));
        command
            .arg(&path)
            .arg("-o")
            .arg(&ifc)
            .arg("--diagnostics")
            .arg(&diagnostics)
            .env("SOURCE_DATE_EPOCH", "0");
        if let Some(limit) = limit {
            command.args(["--saved-mesh-graph-values", limit]);
        }
        let output = command.output().expect("run rvt-ifc");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{stderr}");
        (fs::read(ifc).unwrap(), fs::read(diagnostics).unwrap())
    };
    let default = export("default", None);
    let explicit_default = export("explicit-default", Some("1000000"));
    let below_boundary = export("below-boundary", Some("47658"));
    let at_boundary = export("at-boundary", Some("47659"));
    fs::remove_dir_all(folder).expect("remove the Saved graph CLI test outputs");
    let saved_count = |bytes: &[u8]| {
        let diagnostics: serde_json::Value = serde_json::from_slice(bytes).unwrap();
        diagnostics
            .pointer("/exported/body_sources/saved_graphics_mesh")
            .and_then(serde_json::Value::as_u64)
            .expect("count saved graphics in diagnostic export")
    };
    let incomplete = saved_count(&below_boundary.1);
    assert!(incomplete > 0 && incomplete < saved_count(&at_boundary.1));

    assert!(
        default == explicit_default,
        "the documented default changes the export"
    );
    assert!(
        default == at_boundary,
        "the admitting limit changes the export"
    );
    assert!(
        default.0 != below_boundary.0,
        "the graph refusal must change the IFC"
    );
    assert!(
        default.1 != below_boundary.1,
        "the graph refusal must change diagnostics"
    );
}

#[test]
fn ifc_cli_rejects_an_invalid_saved_graph_limit_before_opening_input() {
    for (value, conflicting_flag) in [
        ("0", None),
        ("1", Some("--no-saved-meshes")),
        ("1", Some("--placeholder")),
    ] {
        let mut command = Command::new(env!("CARGO_BIN_EXE_rvt-ifc"));
        command.args(["not-opened.rvt", "--saved-mesh-graph-values", value]);
        if let Some(flag) = conflicting_flag {
            command.arg(flag);
        }
        let result = command.output().expect("parse rvt-ifc arguments");
        assert_eq!(result.status.code(), Some(2));
        assert!(String::from_utf8_lossy(&result.stderr).contains("--saved-mesh-graph-values"));
    }
}
