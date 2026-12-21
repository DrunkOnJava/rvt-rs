//! End to end: the built `rvt-rs-mcp` driven over real stdio.
//!
//! The server is the binary cargo built, started as a child process, and the
//! client is rmcp's own, so the test exercises what an MCP client does. It
//! runs in both lifecycles (`server/discover` at 2026-07-28, `initialize` at
//! 2025-11-25) on the committed synthetic fixture under `corpus/tier1`, and on
//! Einhoven when `RVT_PROJECT_CORPUS_DIR` names the project corpus. Exports are
//! compared byte for byte with `rvt-ifc` and `rvt-gltf` when those binaries
//! sit beside the server (they do after `cargo build --all-targets`, which
//! CI runs first; `RVT_REQUIRE_CLI_PARITY=1` makes their absence a failure).
//! Raw JSON-RPC lines check the unsupported-version error, progress
//! notifications, that stdout carries nothing but JSON, that the server opens
//! no socket, and that it exits when stdin closes.

use std::ffi::OsStr;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::sync::Once;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use rmcp::model::{
    CallToolRequestParams, CallToolResult, ClientCapabilities, ClientConfig, Implementation,
    ProtocolVersion,
};
use rmcp::service::RunningService;
use rmcp::transport::{ConfigureCommandExt, TokioChildProcess};
use rmcp::{ClientLifecycleMode, ClientServiceExt, RoleClient, ServiceExt};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const SERVER: &str = env!("CARGO_BIN_EXE_rvt-rs-mcp");
const EPOCH: &str = "1700000000";
const TOOLS: [&str; 10] = [
    "explain_element",
    "export_gltf",
    "export_ifc",
    "get_diagnostics",
    "get_element",
    "get_summary",
    "list_elements",
    "list_levels",
    "list_rooms",
    "open_model",
];

type Client = RunningService<RoleClient, ClientConfig>;

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn fixture() -> PathBuf {
    repository().join("corpus/tier1/architectural-2024/architectural-2024.rvt")
}

/// A model of the project corpus, when it is present.
fn project(name: &str) -> Option<PathBuf> {
    let dir = std::env::var_os("RVT_PROJECT_CORPUS_DIR")?;
    let path = Path::new(&dir).join(name);
    path.is_file().then_some(path)
}

/// Einhoven, when the project corpus is present.
fn einhoven() -> Option<PathBuf> {
    project("Revit_IFC5_Einhoven.rvt")
}

/// A fresh folder for one test's exports.
fn scratch(name: &str) -> PathBuf {
    let dir =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("mcp-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create the scratch folder");
    dir
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// A binary built beside the server, such as `rvt-ifc`.
fn sibling(name: &str) -> Option<PathBuf> {
    let found = Path::new(SERVER)
        .parent()?
        .join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
    if found.is_file() {
        return Some(found);
    }
    assert!(
        std::env::var_os("RVT_REQUIRE_CLI_PARITY").is_none(),
        "RVT_REQUIRE_CLI_PARITY is set but {} was not built beside the server",
        found.display()
    );
    None
}

fn object(value: Value) -> serde_json::Map<String, Value> {
    match value {
        Value::Object(map) => map,
        other => panic!("tool arguments must be an object, not {other}"),
    }
}

/// Where the test keeps each tool's `outputSchema` (from the `tools/list` of
/// each session [`drive`] runs) and every structured answer the test is given,
/// through the rmcp client's [`call`] or a raw request, for `tools/ci/validate-mcp-answers.py` to check
/// each answer against its tool's schema (#1415): `RVT_MCP_ANSWERS_DIR`, an
/// absolute path (the test runs in `rvt-mcp/`). The raw JSON-RPC tests'
/// answers are kept too ([`Raw::recv`]). Unset, nothing is kept.
fn answers_dir() -> Option<PathBuf> {
    std::env::var_os("RVT_MCP_ANSWERS_DIR").map(PathBuf::from)
}

/// The number of the next file [`keep`] writes, so that tests running at
/// once never write the same name.
static KEPT: AtomicUsize = AtomicUsize::new(0);

/// The directory is emptied once per run, before the first file is written,
/// so a run never leaves an earlier run's schemas or answers beside its own.
static CLEARED: Once = Once::new();

/// Write `value` as `<RVT_MCP_ANSWERS_DIR>/<kind>/<tool>/<pid>-<n>.json`.
fn keep(kind: &str, tool: &str, value: &Value) {
    let Some(root) = answers_dir() else {
        return;
    };
    CLEARED.call_once(|| {
        if root.exists() {
            std::fs::remove_dir_all(&root)
                .unwrap_or_else(|error| panic!("clear {}: {error}", root.display()));
        }
    });
    let dir = root.join(kind).join(tool);
    std::fs::create_dir_all(&dir)
        .unwrap_or_else(|error| panic!("create {}: {error}", dir.display()));
    let n = KEPT.fetch_add(1, Ordering::Relaxed);
    let path = dir.join(format!("{}-{n}.json", std::process::id()));
    let bytes = serde_json::to_vec_pretty(value).expect("a JSON value serialises");
    std::fs::write(&path, bytes)
        .unwrap_or_else(|error| panic!("write {}: {error}", path.display()));
}

async fn call(client: &Client, name: &'static str, arguments: Value) -> CallToolResult {
    let result = client
        .call_tool(CallToolRequestParams::new(name).with_arguments(object(arguments)))
        .await
        .unwrap_or_else(|error| panic!("tools/call {name}: {error}"));
    if let (false, Some(structured)) = (
        result.is_error == Some(true),
        result.structured_content.as_ref(),
    ) {
        keep("answers", name, structured);
    }
    result
}

fn error_text(result: &CallToolResult) -> String {
    assert_eq!(result.is_error, Some(true), "expected a tool error");
    result
        .content
        .iter()
        .filter_map(|block| block.as_text().map(|text| text.text.clone()))
        .collect::<Vec<_>>()
        .join("\n")
}

/// A successful result's structured content, also given as the same JSON text.
fn answer(result: &CallToolResult) -> Value {
    assert_ne!(
        result.is_error,
        Some(true),
        "tool error: {}",
        result
            .content
            .iter()
            .filter_map(|block| block.as_text().map(|text| text.text.as_str()))
            .collect::<String>()
    );
    let structured = result
        .structured_content
        .clone()
        .expect("structuredContent");
    let text = result
        .content
        .iter()
        .find_map(|block| block.as_text())
        .expect("the same JSON as a text block");
    let parsed: Value = serde_json::from_str(&text.text).expect("the text block is JSON");
    assert_eq!(
        parsed, structured,
        "text block and structuredContent differ"
    );
    structured
}

async fn start_discover() -> Client {
    start_discover_with(&[]).await
}

/// A `server/discover` session with a server started with `arguments`.
async fn start_discover_with(arguments: &[&str]) -> Client {
    ClientConfig::new(
        ClientCapabilities::default(),
        Implementation::new("rvt-rs-mcp-e2e", "0"),
    )
    .serve_with_lifecycle(
        transport_with(arguments),
        ClientLifecycleMode::Discover {
            preferred_versions: vec![ProtocolVersion::V_2026_07_28],
        },
    )
    .await
    .expect("server/discover")
}

async fn start_initialize() -> Client {
    ClientConfig::new(
        ClientCapabilities::default(),
        Implementation::new("rvt-rs-mcp-e2e", "0"),
    )
    .with_protocol_version(ProtocolVersion::V_2025_11_25)
    .serve(transport())
    .await
    .expect("initialize")
}

fn transport() -> TokioChildProcess {
    transport_with(&[])
}

/// The server is started `--unconfined`: the fixtures are outside the folder
/// this test runs in, which is the root a server takes by default (#1883). The
/// tests of the root itself start it as a setup would ([`Raw::start_in`]).
fn transport_with(arguments: &[&str]) -> TokioChildProcess {
    TokioChildProcess::new(tokio::process::Command::new(SERVER).configure(|command| {
        command
            .env("SOURCE_DATE_EPOCH", EPOCH)
            .arg("--unconfined")
            .args(arguments);
    }))
    .expect("spawn rvt-rs-mcp")
}

/// Every tool, in one lifecycle, on `model`.
async fn drive(client: &Client, modern: bool, model: &Path, out: &Path, real_project: bool) {
    let path = model.to_string_lossy().into_owned();

    // The tool list: ten tools, each with an output schema; fresh for an hour
    // (and result types present) only for a 2026-07-28 peer.
    let list = client.list_tools(None).await.expect("tools/list");
    let names: Vec<String> = list
        .tools
        .iter()
        .map(|tool| tool.name.to_string())
        .collect();
    assert_eq!(names, TOOLS, "tools/list is sorted by name");
    for tool in &list.tools {
        let schema = tool
            .output_schema
            .as_ref()
            .unwrap_or_else(|| panic!("{} declares no outputSchema", tool.name));
        keep("schemas", &tool.name, &Value::Object((**schema).clone()));
    }
    for tool in &list.tools {
        assert!(
            tool.description
                .as_deref()
                .is_some_and(|text| text.contains("docs/status.md")),
            "{} does not say what is not read and point to docs/status.md",
            tool.name
        );
    }
    if modern {
        assert!(
            list.ttl_ms.is_some_and(|ttl| ttl > 0),
            "ttlMs: {:?}",
            list.ttl_ms
        );
        assert!(
            list.result_type
                .as_ref()
                .is_some_and(|kind| kind.is_complete())
        );
    } else {
        assert!(
            list.result_type.is_none(),
            "a 2025-11-25 peer gets no resultType"
        );
    }

    // open_model: an opaque handle and the summary.
    let opened = call(client, "open_model", json!({ "model": path })).await;
    assert_eq!(opened.result_type.is_some(), modern);
    let summary = answer(&opened);
    let model_id = summary["model_id"].as_str().expect("model_id").to_string();
    assert!(
        model_id.starts_with("rvt-") && model_id.len() == 20,
        "{model_id}"
    );
    assert!(
        !path.contains(&model_id) && !model_id.contains("tier1"),
        "the handle carries no path"
    );
    assert_eq!(summary["file_kind"], "rvt");
    assert!(
        summary["not_read"]
            .as_str()
            .is_some_and(|text| text.contains("docs/status.md"))
    );
    assert!(summary["diagnostics"]["confidence_level"].is_string());
    assert!(summary["file"]["revit_release"].is_number(), "{summary}");
    let total = summary["elements"]["total"]
        .as_u64()
        .expect("elements.total");
    if real_project {
        assert!(total > 0, "a real project has elements");
    }

    // The same summary by id, and every other tool by id or by path.
    let again = answer(&call(client, "get_summary", json!({ "model_id": model_id })).await);
    assert_eq!(again, summary, "get_summary is open_model's summary");
    let levels = answer(&call(client, "list_levels", json!({ "model": path })).await);
    assert_eq!(
        levels["model_id"], summary["model_id"],
        "a path names the same model"
    );
    assert_eq!(levels["levels"], summary["levels"]);

    // An id this server did not issue is an error that says what to do.
    let unknown = call(
        client,
        "list_levels",
        json!({ "model": "rvt-0000000000000000" }),
    )
    .await;
    assert!(error_text(&unknown).contains("open_model"));

    // Bad arguments are tool errors the model can act on (`call` panics on a
    // JSON-RPC protocol error), and they say which tool and what is wrong.
    let no_model = call(client, "open_model", json!({})).await;
    let message = error_text(&no_model);
    assert!(
        message.contains("Invalid arguments for open_model") && message.contains("model"),
        "{message}"
    );
    let wrong_type = call(
        client,
        "list_elements",
        json!({ "model": model_id, "limit": "ten" }),
    )
    .await;
    assert!(error_text(&wrong_type).contains("Invalid arguments for list_elements"));
    let no_id = call(client, "get_element", json!({ "model": model_id })).await;
    assert!(error_text(&no_id).contains("Invalid arguments for get_element"));

    let listed = answer(
        &call(
            client,
            "list_elements",
            json!({ "model": model_id, "limit": 5 }),
        )
        .await,
    );
    assert_eq!(listed["total"].as_u64(), Some(total));
    let rows = listed["elements"].as_array().expect("elements");
    assert_eq!(listed["returned"].as_u64(), Some(rows.len() as u64));
    assert!(rows.len() <= 5);

    let rooms = answer(&call(client, "list_rooms", json!({ "model": model_id })).await);
    let first_page = rooms["rooms"].as_array().expect("rooms");
    // list_rooms is paged as list_elements is (#1883): its page says how many
    // spaces there are, and pages of three cover the same spaces in the same
    // order.
    let room_total = rooms["total"].as_u64().expect("list_rooms says its total");
    assert_eq!(rooms["offset"].as_u64(), Some(0));
    assert_eq!(rooms["limit"].as_u64(), Some(1000));
    assert_eq!(rooms["returned"].as_u64(), Some(first_page.len() as u64));
    let mut paged = Vec::new();
    loop {
        let page = answer(
            &call(
                client,
                "list_rooms",
                json!({ "model": model_id, "limit": 3, "offset": paged.len() }),
            )
            .await,
        );
        assert_eq!(page["total"].as_u64(), Some(room_total));
        let items = page["rooms"].as_array().expect("rooms");
        assert!(items.len() <= 3);
        if items.is_empty() {
            break;
        }
        paged.extend(items.iter().cloned());
    }
    assert_eq!(
        paged.len() as u64,
        room_total,
        "the pages cover every space"
    );
    assert_eq!(
        &paged[..first_page.len()],
        &first_page[..],
        "the first page is the start of the pages"
    );
    // A limit outside 1 to 1000 is an error, not a value quietly changed.
    for bad in [0, 1001, 100_000] {
        for tool in ["list_elements", "list_rooms"] {
            let refused = call(client, tool, json!({ "model": model_id, "limit": bad })).await;
            let message = error_text(&refused);
            assert!(
                message.contains("limit must be from 1 to 1000"),
                "{tool} limit {bad}: {message}"
            );
        }
    }
    // A phase name longer than the server keeps is refused before it is kept.
    let long_phase = "p".repeat(300);
    let refused = call(
        client,
        "list_rooms",
        json!({ "model": path, "phase": long_phase }),
    )
    .await;
    assert!(
        error_text(&refused).contains("phase is longer than 256 characters"),
        "{}",
        error_text(&refused)
    );

    let diagnostics = answer(&call(client, "get_diagnostics", json!({ "model": model_id })).await);
    assert_eq!(diagnostics["diagnostics"]["schema_version"], 1);
    assert!(diagnostics["diagnostics"]["exported"].is_object());
    // The tables the server keeps for its answers are not in the diagnostics.
    assert!(diagnostics["diagnostics"].get("export_decisions").is_none());
    assert!(
        diagnostics["diagnostics"]["decoded"]
            .get("element_provenance")
            .is_none()
    );

    // An element that is not there is a tool error, not a protocol error.
    let missing = call(
        client,
        "get_element",
        json!({ "model": model_id, "id": "999999999" }),
    )
    .await;
    assert!(error_text(&missing).contains("list_elements"));

    if let Some(first) = rows.iter().find(|row| row["id"].is_string()) {
        element_checks(client, &model_id, first, model, out).await;
        explain_checks(client, &model_id, first, model).await;
    }

    // Exports: a summary and a link, the file where it was asked for.
    let ifc = out.join("model.ifc");
    let exported = call(
        client,
        "export_ifc",
        json!({ "model": model_id, "out_path": ifc }),
    )
    .await;
    assert_eq!(exported.result_type.is_some(), modern);
    let summary_ifc = answer(&exported);
    let bytes = std::fs::read(&ifc).expect("the IFC was written");
    assert!(bytes.starts_with(b"ISO-10303-21;"));
    assert_eq!(summary_ifc["output"]["sha256"], sha256_hex(&bytes));
    assert_eq!(
        summary_ifc["output"]["bytes"].as_u64(),
        Some(bytes.len() as u64)
    );
    assert!(summary_ifc["diagnostics"].is_object());
    let link = exported
        .content
        .iter()
        .find_map(|block| block.as_resource_link())
        .expect("a resource_link to the file");
    assert!(
        link.uri.starts_with("file://") && link.uri.ends_with("model.ifc"),
        "{}",
        link.uri
    );
    assert_eq!(link.size, Some(bytes.len() as u64));

    // Refusals: an existing file, the wrong extension, the model itself.
    let exists = call(
        client,
        "export_ifc",
        json!({ "model": model_id, "out_path": ifc }),
    )
    .await;
    assert!(error_text(&exists).contains("overwrite"));
    let wrong = call(
        client,
        "export_ifc",
        json!({ "model": model_id, "out_path": out.join("model.txt") }),
    )
    .await;
    assert!(error_text(&wrong).contains(".ifc"));
    let itself = call(
        client,
        "export_ifc",
        json!({ "model": model_id, "out_path": path, "overwrite": true }),
    )
    .await;
    error_text(&itself);
    assert!(model.is_file(), "the model was not touched");
    let replaced = call(
        client,
        "export_ifc",
        json!({ "model": model_id, "out_path": ifc, "overwrite": true }),
    )
    .await;
    assert_eq!(
        answer(&replaced)["output"]["sha256"],
        summary_ifc["output"]["sha256"]
    );

    // The switches rvt-ifc has change the model, and map onto its flags.
    let switched = out.join("switched.ifc");
    let result = call(
        client,
        "export_ifc",
        json!({
            "model": model_id,
            "out_path": switched,
            "options": { "saved_meshes": "off", "no_base_quantities": true }
        }),
    )
    .await;
    let switched_summary = answer(&result);

    let glb = out.join("model.glb");
    let gltf = answer(
        &call(
            client,
            "export_gltf",
            json!({ "model": model_id, "out_path": glb }),
        )
        .await,
    );
    let glb_bytes = std::fs::read(&glb).expect("the glb was written");
    assert!(glb_bytes.starts_with(b"glTF"));
    assert_eq!(gltf["output"]["sha256"], sha256_hex(&glb_bytes));

    // The exports are what the CLIs write from the same file.
    if let Some(rvt_ifc) = sibling("rvt-ifc") {
        let cli = out.join("cli.ifc");
        let status = Command::new(rvt_ifc)
            .arg(model)
            .arg("-o")
            .arg(&cli)
            .env("SOURCE_DATE_EPOCH", EPOCH)
            .status()
            .expect("run rvt-ifc");
        assert!(status.success(), "rvt-ifc failed");
        assert_eq!(
            std::fs::read(&cli).expect("rvt-ifc output"),
            bytes,
            "export_ifc differs from rvt-ifc"
        );

        let cli_switched = out.join("cli-switched.ifc");
        let status = Command::new(sibling("rvt-ifc").expect("rvt-ifc"))
            .arg(model)
            .arg("-o")
            .arg(&cli_switched)
            .args(["--no-saved-meshes", "--no-base-quantities"])
            .env("SOURCE_DATE_EPOCH", EPOCH)
            .status()
            .expect("run rvt-ifc");
        assert!(status.success());
        assert_eq!(
            sha256_hex(&std::fs::read(&cli_switched).expect("rvt-ifc output")),
            switched_summary["output"]["sha256"]
                .as_str()
                .expect("sha256"),
            "export_ifc with options differs from rvt-ifc with the same flags"
        );
    }
    if let Some(rvt_gltf) = sibling("rvt-gltf") {
        let cli = out.join("cli.glb");
        let status = Command::new(rvt_gltf)
            .arg(model)
            .arg("-o")
            .arg(&cli)
            .status()
            .expect("run rvt-gltf");
        assert!(status.success(), "rvt-gltf failed");
        assert_eq!(
            std::fs::read(&cli).expect("rvt-gltf output"),
            glb_bytes,
            "export_gltf differs from rvt-gltf"
        );
    }
}

/// Where the element's record sits (#1325): its carrier names a stream that
/// agrees with it, and the ElementId is where `record_offset` says in the
/// partition as `rvt-dump` writes it (`Partitions_NN.decomp`), read here from
/// the file itself rather than through the server.
fn record_checks(model: &Path, detail: &Value) {
    let provenance = &detail["provenance"];
    if provenance["provenance_omitted"].as_bool() == Some(true) {
        // Past the cap on the listed entries: the file says how many.
        assert!(
            detail["file"]["omitted_entries"]
                .as_u64()
                .is_some_and(|omitted| omitted > 0),
            "{detail}"
        );
        assert!(provenance["carrier"].is_null());
        return;
    }
    let carrier = provenance["carrier"]
        .as_str()
        .expect("every decoded element has a carrier");
    let stream = provenance["stream"].as_str();
    if carrier == "global_latest_schema_walk" {
        assert_eq!(stream, Some("Global/Latest"));
        assert!(provenance["offset"].is_u64(), "{provenance}");
        assert!(provenance["record_offset"].is_null());
    }
    if carrier.starts_with("partition_element_record") {
        assert!(
            stream.is_some_and(|stream| stream.starts_with("Partitions/")),
            "{provenance}"
        );
        assert!(provenance["offset"].is_u64(), "{provenance}");
        assert!(provenance["class_tag"].is_u64(), "{provenance}");
        assert!(provenance["class_name"].is_string(), "{provenance}");
    }
    assert!(detail["file"]["partition_count"].is_u64());
    let (Some(stream), Some(record_offset)) = (
        stream.filter(|stream| stream.starts_with("Partitions/")),
        provenance["record_offset"].as_u64(),
    ) else {
        return;
    };
    let id: u64 = provenance["element_id"]
        .as_str()
        .expect("element id")
        .parse()
        .expect("a numeric ElementId");
    let width = if detail["file"]["layout_release"]
        .as_u64()
        .is_some_and(|release| release >= 2024)
    {
        8
    } else {
        4
    };
    let mut file = rvt::RevitFile::open(model).expect("open the model");
    let inflated = file
        .inflated_partition(stream)
        .expect("inflate the partition");
    let at = usize::try_from(record_offset).expect("an offset");
    let stored = inflated
        .bytes()
        .get(at..at + width)
        .expect("the offset is inside the partition");
    let mut word = [0u8; 8];
    word[..width].copy_from_slice(stored);
    assert_eq!(
        u64::from_le_bytes(word),
        id,
        "the ElementId at {stream}:{record_offset}"
    );
    if carrier == "partition_element_record_second_prologue" {
        assert_eq!(
            provenance["enclosing_record_id"].as_str(),
            provenance["element_id"].as_str()
        );
    }
}

/// `explain_element` (#1326): an exported element gives its provenance and
/// trust markers as `get_element` does, with the decisions recorded for it; an
/// element the decode made a decision about is explained by what the same
/// decode, run in this process, recorded; an unknown id is a tool error.
async fn explain_checks(client: &Client, model_id: &str, row: &Value, model: &Path) {
    let id = row["id"].as_str().expect("element id");
    let detail = answer(
        &call(
            client,
            "get_element",
            json!({ "model": model_id, "id": id }),
        )
        .await,
    );
    let explained = answer(
        &call(
            client,
            "explain_element",
            json!({ "model": model_id, "element": id }),
        )
        .await,
    );
    assert_eq!(explained["exported"], true);
    assert_eq!(explained["id"], row["id"]);
    assert_eq!(explained["provenance"], detail["provenance"]);
    assert_eq!(explained["trust_markers"], detail["trust_markers"]);
    assert_eq!(explained["file"], detail["file"]);
    assert!(explained["decisions"].is_array());
    assert!(explained["capped_reasons"].is_array());

    // `model_id` and `id` name the model and the element as in the other tools.
    let aliased = answer(
        &call(
            client,
            "explain_element",
            json!({ "model_id": model_id, "id": id }),
        )
        .await,
    );
    assert_eq!(aliased, explained);

    let missing = call(
        client,
        "explain_element",
        json!({ "model": model_id, "element": "999999999" }),
    )
    .await;
    assert!(error_text(&missing).contains("list_elements"));

    // What the decode records, run again here with the log on.
    let mut file = rvt::RevitFile::open(model).expect("open the model");
    let run = rvt::ifc::run_export(
        &mut file,
        &rvt::ifc::ExportOptions::default().with_export_decisions(true),
    )
    .expect("export the model");
    let log = run
        .diagnostics
        .export_decisions
        .expect("the log when it is asked for");
    let Some((recorded, element)) = log
        .entries
        .iter()
        .find_map(|decision| Some((decision, decision.element_id?)))
    else {
        return;
    };
    let explained = answer(
        &call(
            client,
            "explain_element",
            json!({ "model": model_id, "element": element.to_string() }),
        )
        .await,
    );
    assert_eq!(explained["id"], element.to_string());
    let decisions = explained["decisions"].as_array().expect("decisions");
    assert!(
        decisions.iter().any(|decision| {
            decision["reason"] == recorded.reason.as_str()
                && decision["stage"] == recorded.stage.as_str()
        }),
        "{recorded:?} is not in {decisions:?}"
    );
}

/// `get_element` on the first listed element: provenance, lookup by either id,
/// and the GlobalId in the IFC the export writes.
async fn element_checks(client: &Client, model_id: &str, row: &Value, model: &Path, out: &Path) {
    let id = row["id"].as_str().expect("element id");
    let detail = answer(
        &call(
            client,
            "get_element",
            json!({ "model": model_id, "id": id }),
        )
        .await,
    );
    assert_eq!(detail["id"], row["id"]);
    assert!(detail["property_sets"].is_array());
    assert!(detail["trust_markers"].is_object());
    assert!(detail["file"]["revit_release"].is_number());
    // The list leaves out the value sources by design, to stay small; the
    // detail lists them, and is otherwise the row's provenance (#1360).
    assert!(
        row["provenance"].get("value_sources").is_none(),
        "the list omits value sources"
    );
    let mut detailed = detail["provenance"].clone();
    detailed
        .as_object_mut()
        .expect("provenance is an object")
        .remove("value_sources");
    assert_eq!(detailed, row["provenance"], "list and detail agree");
    assert_eq!(detail["provenance"]["element_id"], row["id"]);
    let category = detail["provenance"]["category"].as_str().expect("category");
    let global_id = detail["provenance"]["global_id"]
        .as_str()
        .expect("every building element has a GlobalId")
        .to_string();
    assert_eq!(global_id.len(), 22, "{global_id}");
    record_checks(model, &detail);

    let by_global = answer(
        &call(
            client,
            "get_element",
            json!({ "model": model_id, "id": global_id }),
        )
        .await,
    );
    assert_eq!(
        by_global["id"], row["id"],
        "a GlobalId finds the same element"
    );

    let by_category = answer(
        &call(
            client,
            "list_elements",
            json!({ "model": model_id, "category": category.to_lowercase(), "limit": 1000 }),
        )
        .await,
    );
    assert!(by_category["total"].as_u64().is_some_and(|total| total > 0));
    for found in by_category["elements"].as_array().expect("elements") {
        assert_eq!(found["provenance"]["category"], category);
    }

    let ifc = out.join("element-check.ifc");
    let written = answer(
        &call(
            client,
            "export_ifc",
            json!({ "model": model_id, "out_path": ifc }),
        )
        .await,
    );
    assert!(
        written["building_elements"]
            .as_u64()
            .is_some_and(|count| count > 0)
    );
    let text = String::from_utf8_lossy(&std::fs::read(&ifc).expect("IFC")).into_owned();
    assert!(
        text.contains(&format!("('{global_id}',")),
        "GlobalId {global_id} is not in the IFC the export wrote"
    );
}

#[tokio::test]
async fn discover_lifecycle_on_the_synthetic_fixture() {
    let out = scratch("discover");
    let client = start_discover().await;
    let info = client.peer_info().expect("server info");
    assert_eq!(info.protocol_version, ProtocolVersion::V_2026_07_28);
    drive(&client, true, &fixture(), &out, false).await;
    client.cancel().await.expect("close the client");
}

#[tokio::test]
async fn initialize_lifecycle_on_the_synthetic_fixture() {
    let out = scratch("initialize");
    let client = start_initialize().await;
    let info = client.peer_info().expect("server info");
    assert_eq!(info.protocol_version, ProtocolVersion::V_2025_11_25);
    drive(&client, false, &fixture(), &out, false).await;
    client.cancel().await.expect("close the client");
}

#[tokio::test]
async fn discover_lifecycle_on_einhoven() {
    let Some(model) = einhoven() else {
        return;
    };
    let out = scratch("einhoven-discover");
    let client = start_discover().await;
    drive(&client, true, &model, &out, true).await;
    client.cancel().await.expect("close the client");
}

#[tokio::test]
async fn initialize_lifecycle_on_einhoven() {
    let Some(model) = einhoven() else {
        return;
    };
    let out = scratch("einhoven-initialize");
    let client = start_initialize().await;
    drive(&client, false, &model, &out, true).await;
    client.cancel().await.expect("close the client");
}

/// A phase is chosen when a path is opened: a blank one is none, an id cannot
/// change the phase it names, and a phase the file lacks is a tool error that
/// leaves the model it was not opened at untouched.
#[tokio::test]
async fn a_phase_the_file_lacks_or_one_that_clashes_with_an_id_is_a_tool_error() {
    let client = start_discover().await;
    let path = fixture().to_string_lossy().into_owned();
    let opened = answer(&call(&client, "open_model", json!({ "model": path })).await);
    let id = opened["model_id"].as_str().expect("model_id").to_string();

    // The fixture's phases cannot be read, so the phase an id is given with
    // cannot be resolved: that is the error. (RE1 Architecture, below, covers
    // an id given a phase that is another of the file's.)
    let unresolved = error_text(
        &call(
            &client,
            "get_summary",
            json!({ "model": id, "phase": "Existing" }),
        )
        .await,
    );
    assert!(unresolved.contains("phase"), "{unresolved}");

    let unknown = error_text(
        &call(
            &client,
            "open_model",
            json!({ "model": path, "phase": "No such phase" }),
        )
        .await,
    );
    assert!(unknown.contains("phase"), "{unknown}");

    let blank = answer(
        &call(
            &client,
            "open_model",
            json!({ "model": path, "phase": "  " }),
        )
        .await,
    );
    assert_eq!(blank["model_id"], id, "a blank phase is no phase");
    let again = answer(&call(&client, "get_summary", json!({ "model": id })).await);
    assert_eq!(again["model_id"], id);
    client.cancel().await.expect("close the client");
}

/// RE-326 through the server. RE1 Architecture's phases are Existing and New
/// Construction (the last), and its 11 rooms sit in the second. A model opened
/// at a phase has its own id, reads at that phase, and exports the bytes
/// `rvt-ifc --phase` writes.
#[tokio::test]
async fn a_model_opened_at_a_phase_reads_and_exports_that_phase() {
    let Some(model) = project("RE1-Architecture.rvt") else {
        return;
    };
    let out = scratch("phase");
    let client = start_discover().await;
    let path = model.to_string_lossy().into_owned();
    let rooms_of = |answered: &Value| answered["rooms"].as_array().expect("rooms").len();

    let last = answer(&call(&client, "open_model", json!({ "model": path })).await);
    assert_eq!(last["room_count"], 11);
    let default_rooms = answer(&call(&client, "list_rooms", json!({ "model": path })).await);
    assert_eq!(
        rooms_of(&default_rooms),
        11,
        "the path alone is the last phase"
    );
    let existing = answer(
        &call(
            &client,
            "open_model",
            json!({ "model": path, "phase": "Existing" }),
        )
        .await,
    );
    let existing_id = existing["model_id"].as_str().expect("model_id").to_string();
    assert_eq!(existing["room_count"], 0);
    let by_number = answer(
        &call(
            &client,
            "open_model",
            json!({ "model": path, "phase": "12589" }),
        )
        .await,
    );
    assert_eq!(
        by_number["model_id"], existing["model_id"],
        "a phase named by its name and by its ElementId is one model"
    );
    let rooms = answer(&call(&client, "list_rooms", json!({ "model": existing_id })).await);
    assert_eq!(rooms_of(&rooms), 0);
    let diagnostics =
        answer(&call(&client, "get_diagnostics", json!({ "model": existing_id })).await);
    let left_out: Vec<&Value> = diagnostics["diagnostics"]["skipped"]
        .as_array()
        .expect("skipped")
        .iter()
        .filter(|item| item["reason"] == "room_not_in_export_phase")
        .collect();
    assert_eq!(left_out.len(), 1, "{left_out:?}");
    assert_eq!(left_out[0]["count"], 11);
    assert_eq!(left_out[0]["phase"], "New Construction");
    let unknown = error_text(
        &call(
            &client,
            "open_model",
            json!({ "model": path, "phase": "No such phase" }),
        )
        .await,
    );
    assert!(
        unknown.contains("Existing") && unknown.contains("New Construction"),
        "the error lists the file's phases: {unknown}"
    );
    let clash = error_text(
        &call(
            &client,
            "get_summary",
            json!({ "model": existing_id, "phase": "New Construction" }),
        )
        .await,
    );
    assert!(clash.contains("cannot be combined"), "{clash}");
    let same = answer(
        &call(
            &client,
            "get_summary",
            json!({ "model": existing_id, "phase": "Existing" }),
        )
        .await,
    );
    assert_eq!(same["model_id"], existing_id.as_str());

    // The exports are what `rvt-ifc --phase` writes.
    let by_id = out.join("existing.ifc");
    answer(
        &call(
            &client,
            "export_ifc",
            json!({ "model": existing_id, "out_path": by_id }),
        )
        .await,
    );
    let switched = out.join("existing-switched.ifc");
    answer(
        &call(
            &client,
            "export_ifc",
            json!({
                "model": path,
                "phase": "Existing",
                "out_path": switched,
                "options": { "no_base_quantities": true }
            }),
        )
        .await,
    );
    if let Some(rvt_ifc) = sibling("rvt-ifc") {
        for (tag, flags, written) in [
            ("cli-existing.ifc", vec!["--phase", "Existing"], &by_id),
            (
                "cli-existing-switched.ifc",
                vec!["--phase", "Existing", "--no-base-quantities"],
                &switched,
            ),
        ] {
            let cli = out.join(tag);
            let status = Command::new(&rvt_ifc)
                .arg(&model)
                .arg("-o")
                .arg(&cli)
                .args(flags)
                .env("SOURCE_DATE_EPOCH", EPOCH)
                .status()
                .expect("run rvt-ifc");
            assert!(status.success(), "rvt-ifc failed");
            assert_eq!(
                std::fs::read(&cli).expect("rvt-ifc output"),
                std::fs::read(written).expect("export_ifc output"),
                "export_ifc differs from rvt-ifc {tag}"
            );
        }
    }

    // The last phase named is the model of the bare path, and has its own id.
    let named = answer(
        &call(
            &client,
            "open_model",
            json!({ "model": path, "phase": "New Construction" }),
        )
        .await,
    );
    assert_ne!(named["model_id"], last["model_id"], "an id names its phase");
    assert_ne!(named["model_id"], existing_id.as_str());
    assert_eq!(named["room_count"], 11);
    client.cancel().await.expect("close the client");
}

/// What an answer carries is bounded (#1883), with limits small enough to meet
/// on the synthetic fixture: a name or value from the file is cut at 1
/// character and a message or a string of the diagnostics at 8, each saying how
/// much was cut, and an answer over the byte limit is refused with what to do
/// about it, while a small answer still goes.
#[tokio::test]
async fn an_answer_is_bounded() {
    let path = fixture().to_string_lossy().into_owned();
    let client =
        start_discover_with(&["--max-field-chars", "1", "--max-answer-bytes", "900"]).await;

    // The summary is over 900 bytes (it holds the not_read text, the file's
    // provenance and the diagnostics' summary), so it is refused, and the
    // message names the limit and how to ask for less.
    let refused = call(&client, "open_model", json!({ "model": path })).await;
    let message = error_text(&refused);
    assert!(
        message.contains("over this server's limit of 900")
            && message.contains("--max-answer-bytes"),
        "{message}"
    );

    // A small answer goes: the levels of the fixture fit.
    let levels = answer(&call(&client, "list_levels", json!({ "model": path })).await);
    assert!(levels["levels"].is_array());

    // An export's summary is not refused (the file is written by then), and
    // the diagnostics it carries are cut like any text from the file.
    let out = scratch("bounded");
    let exported = answer(
        &call(
            &client,
            "export_ifc",
            json!({ "model": path, "out_path": out.join("model.ifc") }),
        )
        .await,
    );
    // Every string of the diagnostics document is cut to 8 characters (eight
    // times the field limit) and the count of what was cut, or is shorter.
    fn longest(value: &Value) -> usize {
        match value {
            Value::String(text) => {
                let cut = text.find("…[+").unwrap_or(text.len());
                text[..cut].chars().count()
            }
            Value::Array(items) => items.iter().map(longest).max().unwrap_or(0),
            Value::Object(entries) => entries.values().map(longest).max().unwrap_or(0),
            _ => 0,
        }
    }
    assert!(
        longest(&exported["diagnostics"]) <= 8,
        "a string of the diagnostics was not cut: {}",
        exported["diagnostics"]
    );
    assert!(
        exported["diagnostics"].to_string().contains("characters]"),
        "nothing in the diagnostics was long enough to be cut: {exported}"
    );

    // A message that quotes the file or the client is cut at 8 times the field
    // limit, 8 characters here.
    let missing = Path::new("/such/a/long/folder/name/that/is/not/there/model.rvt");
    let failed = call(&client, "open_model", json!({ "model": missing })).await;
    let message = error_text(&failed);
    assert!(
        message.contains("characters]"),
        "a message over 8 characters is cut: {message}"
    );
    client.cancel().await.expect("close the client");
}

/// Concurrent opens of different files all finish with one place at the gate
/// (#1883): the gate lets one file be read or decoded at a time under
/// `--max-open-models 1`, and nothing waits for a place that is never given
/// back. Only the last model opened is kept.
#[tokio::test]
async fn concurrent_opens_of_different_files_all_finish() {
    let dir = scratch("gate");
    let copies: Vec<PathBuf> = (0..4)
        .map(|n| {
            let copy = dir.join(format!("copy-{n}.rvt"));
            std::fs::copy(fixture(), &copy).expect("copy the fixture");
            copy
        })
        .collect();
    let client = start_discover_with(&["--max-open-models", "1"]).await;
    async fn open(client: &Client, copy: &Path) -> Value {
        answer(&call(client, "open_model", json!({ "model": copy })).await)
    }
    let (a, b, c, d) = tokio::join!(
        open(&client, &copies[0]),
        open(&client, &copies[1]),
        open(&client, &copies[2]),
        open(&client, &copies[3]),
    );
    let ids: Vec<String> = [a, b, c, d]
        .iter()
        .map(|opened| opened["model_id"].as_str().expect("model_id").to_string())
        .collect();
    let mut distinct = ids.clone();
    distinct.sort();
    distinct.dedup();
    assert_eq!(distinct.len(), 4, "four files, four models: {ids:?}");
    let mut kept = 0;
    for id in &ids {
        let levels = call(&client, "list_levels", json!({ "model": id })).await;
        if levels.is_error != Some(true) {
            kept += 1;
        } else {
            assert!(error_text(&levels).contains("open_model"));
        }
    }
    assert_eq!(kept, 1, "one model is kept under --max-open-models 1");
    client.cancel().await.expect("close the client");
}

/// The tool list the server reports is the committed contract,
/// `docs/mcp-tools.json`, which `tools/ci/render-mcp-tools.py` renders as
/// `docs/mcp-tools.md`. A change to a tool fails here until both are
/// regenerated: `RVT_UPDATE_MCP_TOOLS=1 cargo test -p rvt-rs-mcp --test
/// mcp_stdio tool_contract`, then `python3 tools/ci/render-mcp-tools.py`.
#[tokio::test]
async fn tool_contract_is_committed() {
    let client = start_discover().await;
    let list = client.list_tools(None).await.expect("tools/list");
    client.cancel().await.expect("close the client");
    let mut reported = serde_json::to_string_pretty(&list.tools).expect("serialize the tools");
    reported.push('\n');
    let fresh = Path::new(env!("CARGO_TARGET_TMPDIR")).join("mcp-tools.json");
    std::fs::write(&fresh, &reported).expect("write the server's tool list");
    let committed_path = repository().join("docs/mcp-tools.json");
    if std::env::var_os("RVT_UPDATE_MCP_TOOLS").is_some() {
        std::fs::write(&committed_path, &reported).expect("write docs/mcp-tools.json");
        return;
    }
    let committed = std::fs::read_to_string(&committed_path)
        .unwrap_or_default()
        .replace("\r\n", "\n");
    assert!(
        committed == reported,
        "docs/mcp-tools.json differs from what the server reports for tools/list (the server's is at {}). Regenerate it: RVT_UPDATE_MCP_TOOLS=1 cargo test -p rvt-rs-mcp --test mcp_stdio tool_contract, then python3 tools/ci/render-mcp-tools.py",
        fresh.display()
    );
}

/// A server on raw pipes.
struct Raw {
    child: Child,
    stdin: Option<ChildStdin>,
    lines: Receiver<Result<Value, String>>,
    /// The tool each `tools/call` request names, by request id, so that
    /// [`Raw::recv`] can keep its structured answer for the schema check.
    calls: std::cell::RefCell<std::collections::BTreeMap<String, String>>,
}

impl Raw {
    /// A server that reads the fixtures wherever they are (`--unconfined`; see
    /// [`transport_with`]).
    fn start(args: &[&OsStr]) -> Self {
        let mut all = vec![OsStr::new("--unconfined")];
        all.extend_from_slice(args);
        Self::spawn(&all, None, &[])
    }

    /// A server as its setup leaves it, started in `cwd`: its root is that
    /// folder unless `args` name another.
    fn start_in(args: &[&OsStr], cwd: &Path) -> Self {
        Self::spawn(args, Some(cwd), &[])
    }

    /// [`Raw::start_in`] with environment variables set (`HOME`,
    /// `RVT_MCP_ROOT`). Only the Unix tests use it: they set `HOME`, which
    /// Windows does not read for a user's folder, and an unused function is
    /// an error there.
    #[cfg(unix)]
    fn start_with_env(args: &[&OsStr], cwd: &Path, envs: &[(&str, &OsStr)]) -> Self {
        Self::spawn(args, Some(cwd), envs)
    }

    fn spawn(args: &[&OsStr], cwd: Option<&Path>, envs: &[(&str, &OsStr)]) -> Self {
        let mut command = Command::new(SERVER);
        command
            .args(args)
            .env("SOURCE_DATE_EPOCH", EPOCH)
            // Whatever environment the tests run in names no root.
            .env_remove("RVT_MCP_ROOT")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        for (name, value) in envs {
            command.env(name, value);
        }
        if let Some(cwd) = cwd {
            command.current_dir(cwd);
        }
        let mut child = command.spawn().expect("spawn rvt-rs-mcp");
        let stdin = child.stdin.take();
        let stdout = child.stdout.take().expect("stdout");
        let (sender, lines) = channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { break };
                let parsed = serde_json::from_str::<Value>(&line).map_err(|error| {
                    format!("stdout carried a line that is not JSON: {line:?}: {error}")
                });
                if sender.send(parsed).is_err() {
                    break;
                }
            }
        });
        Self {
            child,
            stdin,
            lines,
            calls: std::cell::RefCell::default(),
        }
    }

    fn send(&mut self, message: &Value) {
        if let (Some("tools/call"), Some(tool)) = (
            message["method"].as_str(),
            message["params"]["name"].as_str(),
        ) {
            self.calls
                .borrow_mut()
                .insert(message["id"].to_string(), tool.to_string());
        }
        let stdin = self.stdin.as_mut().expect("stdin is open");
        writeln!(stdin, "{message}").expect("write a request");
        stdin.flush().expect("flush");
    }

    fn recv(&self) -> Value {
        let message = self
            .lines
            .recv_timeout(Duration::from_secs(120))
            .expect("the server answered in time")
            .unwrap_or_else(|problem| panic!("{problem}"));
        // A successful tools/call answer is kept for the schema check, as
        // [`call`] keeps the rmcp client's (#1415).
        let tool = self.calls.borrow().get(&message["id"].to_string()).cloned();
        if let (Some(tool), Some(structured), false) = (
            tool,
            message["result"].get("structuredContent"),
            message["result"]["isError"] == json!(true),
        ) {
            keep("answers", &tool, structured);
        }
        message
    }

    /// Closes stdin and waits for the server to exit.
    fn wait(&mut self) -> ExitStatus {
        drop(self.stdin.take());
        let started = Instant::now();
        loop {
            match self.child.try_wait().expect("wait") {
                Some(status) => return status,
                None if started.elapsed() > Duration::from_secs(15) => {
                    let _ = self.child.kill();
                    panic!("the server did not exit after stdin closed");
                }
                None => std::thread::sleep(Duration::from_millis(20)),
            }
        }
    }

    /// Closes stdin and requires a clean exit.
    fn finish(&mut self) {
        let status = self.wait();
        assert!(status.success(), "exit status {status}");
    }

    /// The messages up to and including the response to `id`.
    fn until_response(&self, id: i64) -> Vec<Value> {
        let mut seen = Vec::new();
        loop {
            let message = self.recv();
            let done = message["id"] == json!(id);
            seen.push(message);
            if done {
                return seen;
            }
        }
    }
}

fn modern_meta() -> Value {
    json!({
        "io.modelcontextprotocol/protocolVersion": "2026-07-28",
        "io.modelcontextprotocol/clientCapabilities": {}
    })
}

#[test]
fn wire_discipline_on_raw_stdio() {
    let mut server = Raw::start(&[]);

    // server/discover lists both lifecycles' versions.
    server.send(&json!({
        "jsonrpc": "2.0", "id": 1, "method": "server/discover",
        "params": { "_meta": modern_meta() }
    }));
    let discovered = server.recv();
    assert_eq!(discovered["id"], 1);
    let versions = discovered["result"]["supportedVersions"]
        .as_array()
        .expect("supportedVersions");
    assert!(versions.contains(&json!("2026-07-28")));
    assert!(versions.contains(&json!("2025-11-25")));
    assert!(discovered["result"]["capabilities"]["tools"].is_object());

    // An unsupported protocol version in _meta is -32022 with the supported list.
    server.send(&json!({
        "jsonrpc": "2.0", "id": 2, "method": "tools/list",
        "params": { "_meta": {
            "io.modelcontextprotocol/protocolVersion": "1999-01-01",
            "io.modelcontextprotocol/clientCapabilities": {}
        } }
    }));
    let refused = server.recv();
    assert_eq!(refused["id"], 2);
    assert_eq!(refused["error"]["code"], -32022, "{refused}");
    assert_eq!(refused["error"]["data"]["requested"], "1999-01-01");
    assert!(
        refused["error"]["data"]["supported"]
            .as_array()
            .is_some_and(|supported| supported.contains(&json!("2026-07-28")))
    );

    // A call with a progress token: progress notifications come first, then
    // the response, in the stateless result shape.
    let mut meta = modern_meta();
    meta["progressToken"] = json!("p1");
    server.send(&json!({
        "jsonrpc": "2.0", "id": 3, "method": "tools/call",
        "params": {
            "name": "open_model",
            "arguments": { "model": fixture() },
            "_meta": meta
        }
    }));
    let messages = server.until_response(3);
    let (response, notices) = messages.split_last().expect("a response");
    assert!(
        !notices.is_empty(),
        "no progress notification came before the result"
    );
    for notice in notices {
        assert_eq!(notice["method"], "notifications/progress", "{notice}");
        assert_eq!(notice["params"]["progressToken"], "p1");
    }
    assert_eq!(response["result"]["resultType"], "complete", "{response}");
    assert_eq!(response["result"]["isError"], false);
    assert!(response["result"]["structuredContent"]["model_id"].is_string());

    // After opening a model the server holds no network socket (checked
    // where /proc lists them): none of its file descriptors is a socket in a
    // TCP, UDP, raw or packet table. A Unix socketpair is not one; tokio's
    // signal driver opens one when this test build links its `process`
    // feature (the test client needs it), which the shipped binary does not.
    #[cfg(target_os = "linux")]
    {
        let pid = server.child.id();
        let mut network = String::new();
        for table in [
            "tcp", "tcp6", "udp", "udp6", "udplite", "udplite6", "raw", "raw6", "packet",
        ] {
            network.push_str(
                &std::fs::read_to_string(format!("/proc/{pid}/net/{table}")).unwrap_or_default(),
            );
            network.push('\n');
        }
        let fds = std::fs::read_dir(format!("/proc/{pid}/fd")).expect("list the fds");
        for fd in fds.flatten() {
            let target = std::fs::read_link(fd.path()).unwrap_or_default();
            let target = target.to_string_lossy();
            if let Some(inode) = target
                .strip_prefix("socket:[")
                .and_then(|rest| rest.strip_suffix(']'))
            {
                assert!(
                    !network.split_whitespace().any(|field| field == inode),
                    "the server holds a network socket: {target}"
                );
            }
        }
    }

    // Closing stdin ends the server.
    server.finish();
}

/// A client that only asks what the server supports, then closes stdin, gets
/// the answer on stdout and a clean exit: `server/discover` starts no session,
/// so the server is still waiting for one when stdin closes, and that is the
/// shutdown signal MCP's stdio transport defines, not a failed start. (The
/// release smoke test is such a client, and failed on the exit status.)
#[test]
fn discover_alone_then_eof_is_a_clean_exit() {
    let mut server = Raw::start(&[]);
    server.send(&json!({
        "jsonrpc": "2.0", "id": 1, "method": "server/discover",
        "params": { "_meta": modern_meta() }
    }));
    drop(server.stdin.take());
    let reply = server.recv();
    assert_eq!(reply["id"], 1, "{reply}");
    let versions = reply["result"]["supportedVersions"]
        .as_array()
        .expect("supportedVersions");
    assert!(versions.contains(&json!("2026-07-28")), "{reply}");
    server.finish();
}

/// The same for a legacy client that sends `initialize` and nothing else.
#[test]
fn initialize_alone_then_eof_is_a_clean_exit() {
    let mut server = Raw::start(&[]);
    server.send(&json!({
        "jsonrpc": "2.0", "id": 1, "method": "initialize",
        "params": {
            "protocolVersion": "2025-11-25",
            "capabilities": {},
            "clientInfo": { "name": "rvt-rs-mcp-e2e", "version": "0" }
        }
    }));
    drop(server.stdin.take());
    let reply = server.recv();
    assert_eq!(reply["id"], 1, "{reply}");
    assert!(reply["result"]["protocolVersion"].is_string(), "{reply}");
    assert!(reply["result"]["serverInfo"]["name"].is_string(), "{reply}");
    server.finish();
}

/// And for a client that connects and says nothing.
#[test]
fn closing_stdin_at_once_is_a_clean_exit() {
    let mut server = Raw::start(&[]);
    server.finish();
}

/// A client that sends only a notification and closes is leaving, as one that
/// closes at once is: rmcp drops the notification (3.12.1, its #1506).
#[test]
fn a_notification_then_eof_is_a_clean_exit() {
    let mut server = Raw::start(&[]);
    server.send(&json!({
        "jsonrpc": "2.0", "method": "notifications/initialized"
    }));
    server.finish();
}

/// rmcp drops a notification that arrives before the first request (rmcp
/// 3.12.1, its #1506), so it neither ends the connection nor stops the
/// `initialize` after it from starting a session.
#[test]
fn a_notification_before_initialize_is_dropped() {
    let mut server = Raw::start(&[]);
    server.send(&json!({
        "jsonrpc": "2.0", "method": "notifications/initialized"
    }));
    server.send(&json!({
        "jsonrpc": "2.0", "id": 1, "method": "initialize",
        "params": {
            "protocolVersion": "2025-11-25",
            "capabilities": {},
            "clientInfo": { "name": "rvt-rs-mcp-e2e", "version": "0" }
        }
    }));
    drop(server.stdin.take());
    let reply = server.recv();
    assert_eq!(reply["id"], 1, "{reply}");
    assert!(reply["result"]["protocolVersion"].is_string(), "{reply}");
    server.finish();
}

#[test]
fn a_path_outside_output_dir_is_refused() {
    let out = scratch("output-dir");
    let inside = out.join("inside");
    std::fs::create_dir_all(&inside).expect("create the output folder");
    let mut server = Raw::start(&[OsStr::new("--output-dir"), inside.as_os_str()]);
    let mut export = |id: i64, arguments: Value| -> Value {
        server.send(&json!({
            "jsonrpc": "2.0", "id": id, "method": "tools/call",
            "params": { "name": "export_ifc", "arguments": arguments, "_meta": modern_meta() }
        }));
        server.recv()
    };
    let refused = export(
        1,
        json!({ "model": fixture(), "out_path": out.join("outside.ifc") }),
    );
    assert_eq!(refused["result"]["isError"], true, "{refused}");
    let allowed = export(2, json!({ "model": fixture(), "out_path": "relative.ifc" }));
    assert_eq!(allowed["result"]["isError"], false, "{allowed}");
    assert!(!out.join("outside.ifc").exists());
    assert!(inside.join("relative.ifc").is_file());
}

/// Two folders under one scratch folder, each with the fixture copied to
/// `model.rvt`: the project, which is a server's root in these tests, and a
/// sibling that is not.
fn project_and_sibling(name: &str) -> (PathBuf, PathBuf) {
    let base = scratch(name);
    let project = base.join("project");
    let sibling = base.join("elsewhere");
    for dir in [&project, &sibling] {
        std::fs::create_dir_all(dir).expect("create a folder");
        std::fs::copy(fixture(), dir.join("model.rvt")).expect("copy the fixture");
    }
    (project, sibling)
}

/// One `tools/call` on a raw server, answered by its `id`.
fn tool(server: &mut Raw, id: i64, name: &str, arguments: Value) -> Value {
    server.send(&json!({
        "jsonrpc": "2.0", "id": id, "method": "tools/call",
        "params": { "name": name, "arguments": arguments, "_meta": modern_meta() }
    }));
    server.recv()
}

/// The text of a tool error.
fn refusal(reply: &Value) -> String {
    assert_eq!(
        reply["result"]["isError"], true,
        "expected a refusal: {reply}"
    );
    reply["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_default()
        .to_string()
}

/// A refusal for a path outside the root names the root and both ways to move
/// it.
fn assert_outside(text: &str, root: &Path, label: &str) {
    assert!(text.contains("is outside"), "{label}: {text}");
    assert!(
        text.contains(root.to_string_lossy().as_ref()),
        "{label}: {text}"
    );
    assert!(
        text.contains("--root") && text.contains("--unconfined"),
        "{label}: {text}"
    );
}

/// The default root (#1883): the folder the server is started in. A relative
/// path is taken from it; a path outside it by another folder, by `..`, or by
/// a link inside it is refused, for a model to read and for an export to
/// write, and a refusal reads alike whether the file is there or not.
#[test]
fn the_server_acts_inside_the_folder_it_is_started_in() {
    let (project, sibling) = project_and_sibling("root-default");
    let root = std::fs::canonicalize(&project).expect("canonical root");
    let mut server = Raw::start_in(&[], &project);

    let opened = tool(
        &mut server,
        1,
        "open_model",
        json!({ "model": "model.rvt" }),
    );
    assert_eq!(opened["result"]["isError"], false, "{opened}");
    let absolute = tool(
        &mut server,
        2,
        "get_summary",
        json!({ "model": project.join("model.rvt") }),
    );
    assert_eq!(absolute["result"]["isError"], false, "{absolute}");

    let cases = [
        ("another folder", json!(sibling.join("model.rvt"))),
        ("a .. that leaves", json!("../elsewhere/model.rvt")),
        (
            "a file that is not there",
            json!(sibling.join("absent.rvt")),
        ),
    ];
    let mut texts = Vec::new();
    for (index, (label, model)) in cases.iter().enumerate() {
        let reply = tool(
            &mut server,
            10 + index as i64,
            "open_model",
            json!({ "model": model }),
        );
        let text = refusal(&reply);
        assert_outside(&text, &root, label);
        texts.push(text);
    }
    assert_eq!(
        texts[0].replace("model.rvt", "FILE"),
        texts[2].replace("absent.rvt", "FILE"),
        "a file there and a file not there are refused in the same words"
    );

    // A link inside the root that leads out of it.
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(sibling.join("model.rvt"), project.join("link.rvt"))
            .expect("link a file");
        std::os::unix::fs::symlink(&sibling, project.join("folder-link")).expect("link a folder");
        let file = tool(
            &mut server,
            20,
            "open_model",
            json!({ "model": "link.rvt" }),
        );
        assert_outside(&refusal(&file), &root, "a link to a file outside");
        let through = tool(
            &mut server,
            21,
            "open_model",
            json!({ "model": "folder-link/model.rvt" }),
        );
        assert_outside(&refusal(&through), &root, "a link to a folder outside");
    }

    let written = tool(
        &mut server,
        30,
        "export_ifc",
        json!({ "model": "model.rvt", "out_path": "out.ifc" }),
    );
    assert_eq!(written["result"]["isError"], false, "{written}");
    assert!(project.join("out.ifc").is_file());
    let in_root = tool(
        &mut server,
        31,
        "export_gltf",
        json!({ "model": "model.rvt", "out_path": project.join("out.glb") }),
    );
    assert_eq!(in_root["result"]["isError"], false, "{in_root}");
    assert!(project.join("out.glb").is_file());

    let targets = [
        ("another folder", json!(sibling.join("elsewhere.ifc"))),
        ("a .. that leaves", json!("../elsewhere/leaves.ifc")),
        ("a folder that is not there", json!("../absent/never.ifc")),
    ];
    for (index, (label, out_path)) in targets.iter().enumerate() {
        let reply = tool(
            &mut server,
            40 + index as i64,
            "export_ifc",
            json!({ "model": "model.rvt", "out_path": out_path }),
        );
        let text = refusal(&reply);
        assert_outside(&text, &root, label);
        assert!(text.contains("out_path"), "{label}: {text}");
    }
    #[cfg(unix)]
    {
        let reply = tool(
            &mut server,
            50,
            "export_ifc",
            json!({ "model": "model.rvt", "out_path": "folder-link/through.ifc" }),
        );
        assert_outside(&refusal(&reply), &root, "a link to a folder outside");
    }
    for name in ["elsewhere.ifc", "leaves.ifc", "through.ifc"] {
        assert!(
            !sibling.join(name).exists(),
            "{name} was written outside the root"
        );
    }
    server.finish();
}

/// `--root` names another folder: a relative path is taken from it, not from
/// where the server was started, and exports land in it.
#[test]
fn root_names_another_folder_and_relative_paths_are_taken_from_it() {
    let (project, sibling) = project_and_sibling("root-flag");
    let mut server = Raw::start_in(&[OsStr::new("--root"), project.as_os_str()], &sibling);
    let opened = tool(
        &mut server,
        1,
        "open_model",
        json!({ "model": "model.rvt" }),
    );
    assert_eq!(opened["result"]["isError"], false, "{opened}");
    let written = tool(
        &mut server,
        2,
        "export_ifc",
        json!({ "model": "model.rvt", "out_path": "out.ifc" }),
    );
    assert_eq!(written["result"]["isError"], false, "{written}");
    assert!(project.join("out.ifc").is_file());
    assert!(
        !sibling.join("out.ifc").exists(),
        "the export went to the start folder, not the root"
    );
    let outside = tool(
        &mut server,
        3,
        "get_summary",
        json!({ "model": sibling.join("model.rvt") }),
    );
    let root = std::fs::canonicalize(&project).expect("canonical root");
    assert_outside(
        &refusal(&outside),
        &root,
        "the start folder, which is not the root",
    );
    server.finish();
}

/// `--unconfined` lifts the limit, for reads and for writes.
#[test]
fn unconfined_reads_and_writes_outside_the_start_folder() {
    let (project, sibling) = project_and_sibling("root-unconfined");
    let mut server = Raw::start_in(&[OsStr::new("--unconfined")], &project);
    let opened = tool(
        &mut server,
        1,
        "open_model",
        json!({ "model": sibling.join("model.rvt") }),
    );
    assert_eq!(opened["result"]["isError"], false, "{opened}");
    let written = tool(
        &mut server,
        2,
        "export_ifc",
        json!({ "model": "../elsewhere/model.rvt", "out_path": sibling.join("out.ifc") }),
    );
    assert_eq!(written["result"]["isError"], false, "{written}");
    assert!(sibling.join("out.ifc").is_file());
    server.finish();
}

/// `--output-dir` names the folder exports go to and need not be inside the
/// root; reading stays inside the root.
#[test]
fn an_output_dir_outside_the_root_takes_the_exports() {
    let (project, sibling) = project_and_sibling("root-output-dir");
    let mut server = Raw::start_in(&[OsStr::new("--output-dir"), sibling.as_os_str()], &project);
    let written = tool(
        &mut server,
        1,
        "export_ifc",
        json!({ "model": "model.rvt", "out_path": "out.ifc" }),
    );
    assert_eq!(written["result"]["isError"], false, "{written}");
    assert!(sibling.join("out.ifc").is_file());
    assert!(!project.join("out.ifc").exists());
    let root = std::fs::canonicalize(&project).expect("canonical root");
    let read = tool(
        &mut server,
        2,
        "get_summary",
        json!({ "model": sibling.join("model.rvt") }),
    );
    assert_outside(&refusal(&read), &root, "reading outside the root");
    server.finish();
}

/// The setup picks the root. A client that starts its server from `/` (some
/// do), from the home folder or from a folder above it gives no root: the
/// server starts and every tool that touches a file refuses, naming `--root`.
#[cfg(unix)]
#[test]
fn a_working_directory_that_is_too_broad_gives_no_root() {
    let (project, _sibling) = project_and_sibling("root-broad");
    let model = project.join("model.rvt");
    let cases: [(&str, PathBuf, Option<PathBuf>, &str); 3] = [
        (
            "the top of a file system",
            PathBuf::from("/"),
            None,
            "the top of a file system",
        ),
        (
            "the home folder",
            project.clone(),
            Some(project.clone()),
            "the home folder",
        ),
        (
            "a folder above the home folder",
            project.clone(),
            Some(project.join("inner")),
            "a folder that holds the home folder",
        ),
    ];
    for (index, (label, cwd, home, why)) in cases.iter().enumerate() {
        std::fs::create_dir_all(project.join("inner")).expect("create the inner folder");
        let envs: Vec<(&str, &OsStr)> =
            home.iter().map(|home| ("HOME", home.as_os_str())).collect();
        let mut server = Raw::start_with_env(&[], cwd, &envs);
        // The absolute path is inside the folder in the last two cases, and the
        // server still refuses: there is no root.
        let reply = tool(&mut server, 1, "open_model", json!({ "model": model }));
        let text = refusal(&reply);
        assert!(text.contains("--root"), "{label}: {text}");
        assert!(text.contains("RVT_MCP_ROOT"), "{label}: {text}");
        assert!(text.contains(why), "{label}: {text}");
        let export = tool(
            &mut server,
            2,
            "export_ifc",
            json!({ "model": model, "out_path": project.join(format!("out{index}.ifc")) }),
        );
        assert!(refusal(&export).contains("--root"), "{label}: {export}");
        assert!(!project.join(format!("out{index}.ifc")).exists());
        server.finish();
    }
}

/// An empty `RVT_MCP_ROOT` names no folder: a server started from `/` with it
/// set to nothing has no root, as with the variable unset, and says why.
#[cfg(unix)]
#[test]
fn an_empty_root_variable_names_no_folder() {
    let (project, _sibling) = project_and_sibling("root-empty-env");
    let model = project.join("model.rvt");
    let mut server = Raw::start_with_env(&[], Path::new("/"), &[("RVT_MCP_ROOT", OsStr::new(""))]);
    let text = refusal(&tool(
        &mut server,
        1,
        "open_model",
        json!({ "model": model }),
    ));
    assert!(text.contains("--root"), "{text}");
    assert!(text.contains("the top of a file system"), "{text}");
    server.finish();
}

/// A folder inside the home folder is a root, and `RVT_MCP_ROOT` and `--root`
/// pick one whatever the working directory is, the flag first.
#[cfg(unix)]
#[test]
fn the_setup_picks_the_root_by_flag_or_environment_whatever_the_working_directory() {
    let (project, sibling) = project_and_sibling("root-picked");
    let home = project.parent().expect("the scratch folder").to_path_buf();

    // Inside the home folder: the working directory is the root.
    let mut server = Raw::start_with_env(&[], &project, &[("HOME", home.as_os_str())]);
    let opened = tool(
        &mut server,
        1,
        "open_model",
        json!({ "model": "model.rvt" }),
    );
    assert_eq!(opened["result"]["isError"], false, "{opened}");
    server.finish();

    // The environment variable, from `/`.
    let mut server = Raw::start_with_env(
        &[],
        Path::new("/"),
        &[("RVT_MCP_ROOT", project.as_os_str())],
    );
    let opened = tool(
        &mut server,
        1,
        "open_model",
        json!({ "model": "model.rvt" }),
    );
    assert_eq!(opened["result"]["isError"], false, "{opened}");
    server.finish();

    // The flag beats the environment: the export lands in the flag's folder.
    let mut server = Raw::start_with_env(
        &[OsStr::new("--root"), project.as_os_str()],
        Path::new("/"),
        &[("RVT_MCP_ROOT", sibling.as_os_str())],
    );
    let written = tool(
        &mut server,
        1,
        "export_ifc",
        json!({ "model": "model.rvt", "out_path": "flag.ifc" }),
    );
    assert_eq!(written["result"]["isError"], false, "{written}");
    assert!(project.join("flag.ifc").is_file());
    assert!(!sibling.join("flag.ifc").exists());
    server.finish();

    // Reaching a whole file system is something the setup types: `--root /`.
    let mut server = Raw::start_in(&[OsStr::new("--root"), OsStr::new("/")], &project);
    let opened = tool(
        &mut server,
        1,
        "open_model",
        json!({ "model": sibling.join("model.rvt") }),
    );
    assert_eq!(opened["result"]["isError"], false, "{opened}");
    server.finish();
}

/// A folder reached through a link has two names, and a client sends the one it
/// knows (`/tmp/work` and `/private/tmp/work` on macOS): paths spelled either way
/// are inside a root or an output folder named either way, and a path outside
/// is still refused by both. The resolved path is the gate.
#[cfg(unix)]
#[test]
fn a_root_and_an_output_dir_reached_through_a_link_take_paths_spelled_either_way() {
    let base = std::fs::canonicalize(scratch("root-alias")).expect("canonical scratch");
    let real = base.join("real");
    for dir in ["project", "other", "out"] {
        std::fs::create_dir_all(real.join(dir)).expect("create a folder");
    }
    std::fs::copy(fixture(), real.join("project/model.rvt")).expect("copy the fixture");
    std::fs::copy(fixture(), real.join("other/model.rvt")).expect("copy the fixture");
    let alias = base.join("alias");
    std::os::unix::fs::symlink(&real, &alias).expect("link the folder");
    let root = std::fs::canonicalize(real.join("project")).expect("canonical root");

    let named = alias.join("project");
    let out = alias.join("out");
    let mut server = Raw::start_in(
        &[
            OsStr::new("--root"),
            named.as_os_str(),
            OsStr::new("--output-dir"),
            out.as_os_str(),
        ],
        &base,
    );
    // The spelling the setup gave, and the resolved one.
    for (id, model) in [
        (1, alias.join("project/model.rvt")),
        (2, real.join("project/model.rvt")),
    ] {
        let reply = tool(&mut server, id, "open_model", json!({ "model": model }));
        assert_eq!(reply["result"]["isError"], false, "{model:?}: {reply}");
    }
    // A sibling folder is outside by either name.
    for (id, model) in [
        (3, alias.join("other/model.rvt")),
        (4, real.join("other/model.rvt")),
        (5, alias.join("project/../other/model.rvt")),
    ] {
        let reply = tool(&mut server, id, "open_model", json!({ "model": model }));
        assert_outside(&refusal(&reply), &root, &format!("{model:?}"));
    }
    // The output folder, spelled through the link, takes an export spelled either way.
    for (id, name) in [
        (6, alias.join("out/by-alias.ifc")),
        (7, real.join("out/by-real.ifc")),
    ] {
        let reply = tool(
            &mut server,
            id,
            "export_ifc",
            json!({ "model": "model.rvt", "out_path": name }),
        );
        assert_eq!(reply["result"]["isError"], false, "{name:?}: {reply}");
    }
    assert!(real.join("out/by-alias.ifc").is_file());
    assert!(real.join("out/by-real.ifc").is_file());
    // And not a folder beside it.
    let reply = tool(
        &mut server,
        8,
        "export_ifc",
        json!({ "model": "model.rvt", "out_path": alias.join("other/leaves.ifc") }),
    );
    assert_eq!(reply["result"]["isError"], true, "{reply}");
    assert!(!real.join("other/leaves.ifc").exists());
    server.finish();
}

/// A root that is not a folder, and both flags together, are failures to start.
#[test]
fn a_root_that_is_not_a_folder_or_both_flags_fail_to_start() {
    let (project, sibling) = project_and_sibling("root-bad");
    let missing = sibling.join("not-there");
    let mut server = Raw::start_in(&[OsStr::new("--root"), missing.as_os_str()], &project);
    let status = server.wait();
    assert_eq!(status.code(), Some(2), "a missing root: {status}");
    let file = project.join("model.rvt");
    let mut server = Raw::start_in(&[OsStr::new("--root"), file.as_os_str()], &project);
    let status = server.wait();
    assert_eq!(status.code(), Some(2), "a file as the root: {status}");
    let mut server = Raw::start_in(
        &[
            OsStr::new("--root"),
            project.as_os_str(),
            OsStr::new("--unconfined"),
        ],
        &project,
    );
    let status = server.wait();
    assert!(!status.success(), "both flags: {status}");
}

/// The names of the files in `dir`.
fn file_names(dir: &Path) -> Vec<String> {
    std::fs::read_dir(dir)
        .expect("list the export folder")
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect()
}

/// Cancelling an export: no response comes back for it (rmcp drops the
/// response of a cancelled request), nothing is left under its target's name
/// or beside it as a temporary file, and the server goes on answering.
/// `must_cancel` is for a model whose decode is long enough that the
/// cancellation, sent at the export's first progress notification, always
/// lands before the export is done; a tiny fixture can finish first, so there
/// the export may complete and only the absence of temporary files is checked.
fn cancel_an_export(model: &Path, name: &str, must_cancel: bool) {
    let out = scratch(name);
    let target = out.join("cancelled.ifc");
    let mut server = Raw::start(&[]);
    let mut meta = modern_meta();
    meta["progressToken"] = json!("cancel-me");
    server.send(&json!({
        "jsonrpc": "2.0", "id": 10, "method": "tools/call",
        "params": {
            "name": "export_ifc",
            "arguments": { "model": model, "out_path": target },
            "_meta": meta
        }
    }));
    let first = server.recv();
    let mut answered = first["id"] == json!(10);
    assert!(
        !(must_cancel && answered),
        "the export finished before it could be cancelled: {first}"
    );
    if !answered {
        assert_eq!(first["method"], "notifications/progress", "{first}");
        server.send(&json!({
            "jsonrpc": "2.0", "method": "notifications/cancelled",
            "params": { "requestId": 10, "reason": "the test cancels it" }
        }));
    }

    // The server still answers.
    server.send(&json!({
        "jsonrpc": "2.0", "id": 11, "method": "tools/call",
        "params": {
            "name": "get_summary",
            "arguments": { "model": fixture() },
            "_meta": modern_meta()
        }
    }));
    let seen = server.until_response(11);
    let reply = seen.last().expect("a reply");
    assert_eq!(reply["result"]["isError"], false, "{reply}");
    answered |= seen.iter().any(|message| message["id"] == json!(10));
    assert!(
        !(must_cancel && answered),
        "a cancelled export was answered: {seen:?}"
    );

    // Exporting again to another name waits for the cancelled export's decode
    // to end, so once it answers the cancelled one has stopped.
    let second = out.join("second.ifc");
    server.send(&json!({
        "jsonrpc": "2.0", "id": 12, "method": "tools/call",
        "params": {
            "name": "export_ifc",
            "arguments": { "model": model, "out_path": second },
            "_meta": modern_meta()
        }
    }));
    let seen = server.until_response(12);
    let reply = seen.last().expect("a reply");
    assert_eq!(reply["result"]["isError"], false, "{reply}");

    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let names = file_names(&out);
        let stray: Vec<&String> = names
            .iter()
            .filter(|found| {
                found.as_str() != "second.ifc" && (must_cancel || found.as_str() != "cancelled.ifc")
            })
            .collect();
        if stray.is_empty() {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "files left by a cancelled export: {stray:?}"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    drop(server.stdin.take());
    let _ = server.child.wait();
}

#[test]
fn cancelling_an_export_of_the_fixture_leaves_nothing_partial() {
    cancel_an_export(&fixture(), "cancel-fixture", false);
}

#[test]
fn cancelling_an_export_of_einhoven_stops_it() {
    let Some(model) = einhoven() else {
        return;
    };
    cancel_an_export(&model, "cancel-einhoven", true);
}
