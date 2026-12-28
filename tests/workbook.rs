//! The Excel workbook from `rvt-schedule`: the tier-1 synthetic project writes
//! a ZIP whose contents the Python tests read (`tests/python/test_workbook.py`).
//! No ZIP reader is at hand here, so this checks the file's signature, that
//! two runs write the same bytes, and that a CSV schedule refuses an `.xlsx`
//! output with the way out named.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn tier1() -> Option<PathBuf> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("corpus")
        .join("tier1")
        .join("architectural-2024")
        .join("architectural-2024.rvt");
    path.exists().then_some(path)
}

fn schedule(args: &[&OsStr]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_rvt-schedule"))
        .args(args)
        .output()
        .expect("run rvt-schedule")
}

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rvt-workbook-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

#[test]
fn writes_a_zip_and_two_runs_give_the_same_bytes() {
    let Some(source) = tier1() else {
        eprintln!("skipping: tier-1 fixture missing");
        return;
    };
    let dir = scratch("same-bytes");
    let input = dir.join("model.rvt");
    std::fs::copy(&source, &input).unwrap();

    // Without `--schedule` an `.xlsx` output chooses the workbook.
    let first_path = dir.join("first.xlsx");
    let out = schedule(&[input.as_os_str(), "-o".as_ref(), first_path.as_os_str()]);
    assert!(out.status.success(), "{}", stderr(&out));
    let first = std::fs::read(&first_path).expect("the workbook is written");
    assert!(
        first.starts_with(b"PK\x03\x04"),
        "an .xlsx file is a ZIP archive, not {:?}",
        first.get(..4)
    );

    let second_path = dir.join("second.xlsx");
    let out = schedule(&[
        input.as_os_str(),
        "--schedule".as_ref(),
        "workbook".as_ref(),
        "-o".as_ref(),
        second_path.as_os_str(),
    ]);
    assert!(out.status.success(), "{}", stderr(&out));
    let second = std::fs::read(&second_path).expect("the workbook is written");
    assert_eq!(first, second, "two runs write the same bytes");

    // `--schedule workbook` with no `-o` writes `<input>.xlsx` next to the input.
    let out = schedule(&[
        input.as_os_str(),
        "--schedule".as_ref(),
        "workbook".as_ref(),
    ]);
    assert!(out.status.success(), "{}", stderr(&out));
    let beside = std::fs::read(dir.join("model.xlsx")).expect("model.xlsx next to the input");
    assert_eq!(first, beside, "the default output is the same workbook");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_workbook_can_be_written_to_stdout() {
    let Some(source) = tier1() else {
        eprintln!("skipping: tier-1 fixture missing");
        return;
    };
    let dir = scratch("stdout");
    let input = dir.join("model.rvt");
    std::fs::copy(&source, &input).unwrap();
    let out = schedule(&[
        input.as_os_str(),
        "--schedule".as_ref(),
        "workbook".as_ref(),
        "-o".as_ref(),
        "-".as_ref(),
    ]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(
        out.stdout.starts_with(b"PK\x03\x04"),
        "the workbook bytes on stdout, not {:?}",
        out.stdout.get(..4)
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_csv_schedule_with_an_xlsx_output_is_refused_and_names_the_way_out() {
    let Some(source) = tier1() else {
        eprintln!("skipping: tier-1 fixture missing");
        return;
    };
    let dir = scratch("refuse");
    let input = dir.join("model.rvt");
    std::fs::copy(&source, &input).unwrap();
    for kind in ["elements", "rooms"] {
        let output = dir.join(format!("{kind}.xlsx"));
        let out = schedule(&[
            input.as_os_str(),
            "--schedule".as_ref(),
            kind.as_ref(),
            "-o".as_ref(),
            output.as_os_str(),
        ]);
        assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
        let err = stderr(&out);
        assert!(err.contains("--schedule workbook"), "{err}");
        assert!(!output.exists(), "{kind}.xlsx must not be written");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
