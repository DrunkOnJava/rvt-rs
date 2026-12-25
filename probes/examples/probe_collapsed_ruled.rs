//! RE-443: a zero RuledSurf profile pointer selects its separately saved point.
//!
//! Reads the seven source symbols in the public Revit 2023 basic MEP sample.
//! Checks the pointer and point bytes, evaluates every admitted patch including
//! its pole, meshes its real face, and refuses mutations of those real graphs.
//! JSON names the file hash, stream, record, body-relative offsets and bytes.
//!
//! cargo run --profile ci -p rvt-probes --example probe_collapsed_ruled -- <sample.rvt>
//! Compare the JSON and exported bodies with tools/re/replay_collapsed_ruled.py.
use anyhow::{Context, Result, ensure};
use rvt::RevitFile;
use rvt::research::{
    graph_value::Fv,
    native_document::{Options, extract_graphs},
    native_parameters::ObjectGraph,
    native_parametric_mesh::face_grid,
    native_parametric_surface::ParametricSurface,
    native_saved_mesh::{face, pointer},
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

const OWNERS: [u64; 7] = [417088, 492340, 539304, 543268, 717794, 718444, 718635];

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn controls(g: &ObjectGraph, si: usize, side: usize) -> Result<Vec<Value>> {
    let mut out = Vec::new();
    for case in [
        "missing point",
        "invalid point",
        "unresolved pointer",
        "both null",
    ] {
        let mut changed = g.clone();
        let mut fields = changed.objects[si].fields.to_json();
        match case {
            "missing point" => {
                fields
                    .as_object_mut()
                    .context("fields")?
                    .remove(&format!("m_Point{side}"));
            }
            "invalid point" => fields[format!("m_Point{side}")] = json!([0, "invalid", 0]),
            "unresolved pointer" => {
                fields[format!("m_pProfileCurve{side}")]["pointer_token"] = json!(4294967294_u64)
            }
            _ => fields[format!("m_pProfileCurve{}", 3 - side)]["pointer_token"] = json!(0),
        }
        changed.objects[si].fields = Fv::from_value(&fields);
        let error = ParametricSurface::read(&changed, si)
            .err()
            .with_context(|| format!("accepted {case}"))?;
        out.push(json!({"case":case,"refusal":error.to_string()}));
    }
    Ok(out)
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    ensure!(args.len() == 2, "usage: probe_collapsed_ruled <sample.rvt>");
    let digest = hex(&Sha256::digest(std::fs::read(&args[1])?));
    let mut file = RevitFile::open_with_limits(&args[1], rvt::cli::open_limits(None, None, true))?;
    let options = Options {
        selected_ids: BTreeSet::from(OWNERS),
        channels: BTreeSet::from([103]),
        record_extras: true,
        keep_body: true,
        ..Options::default()
    };
    let mut rows = Vec::new();
    let mut seen = BTreeSet::new();
    extract_graphs(&mut file, &options, |record| {
        let owner = record.identity.element_id;
        ensure!(seen.insert(owner), "duplicate source record");
        let g = record.graph.as_ref().context("source graph refused")?;
        let body = record.body.as_ref().context("source body")?;
        for (si, object) in g.objects.iter().enumerate() {
            if object.class_name != "RuledSurf" {
                continue;
            }
            let f = &object.fields;
            let nulls: Vec<usize> = [1, 2]
                .into_iter()
                .filter(|s| f[format!("m_pProfileCurve{s}")]["pointer_token"].as_u64() == Some(0))
                .collect();
            if nulls.is_empty() {
                continue;
            }
            ensure!(nulls.len() == 1, "both profiles null in witness");
            let side = nulls[0];
            let partner = pointer(g, si, &f[format!("m_pProfileCurve{}", 3 - side)])?
                .context("other profile")?;
            let pointer_offset = f[format!("m_pProfileCurve{side}")]["offset"]
                .as_u64()
                .context("pointer offset")? as usize;
            let point_offset = object
                .fields_end
                .checked_sub((3 - side) * 24)
                .context("point offset")?;
            let pointer_bytes = body
                .get(pointer_offset..pointer_offset + 4)
                .context("pointer bytes")?;
            ensure!(pointer_bytes == [0; 4], "null pointer bytes differ");
            let point_bytes = body
                .get(point_offset..point_offset + 24)
                .context("point bytes")?;
            let point: [f64; 3] = std::array::from_fn(|i| {
                f64::from_le_bytes(point_bytes[i * 8..i * 8 + 8].try_into().unwrap())
            });
            ensure!(
                json!(point) == f[format!("m_Point{side}")].to_json(),
                "point bytes differ"
            );
            let surface = ParametricSurface::read(g, si)?;
            for u in [0., 0.5, 1.] {
                for v in [0., 0.5, 1.] {
                    ensure!(
                        surface
                            .evaluate(u, v)?
                            .iter()
                            .chain(surface.normal(u, v)?.iter())
                            .all(|x| x.is_finite()),
                        "nonfinite evaluation"
                    );
                }
            }
            let mut faces = Vec::new();
            for (fi, obj) in g.objects.iter().enumerate() {
                if obj.class_name == "Face" && pointer(g, fi, &obj.fields["m_pSurf"])? == Some(si) {
                    let mesh = face(g, fi)?.context("missing face mesh")?;
                    let grid = face_grid(g, fi)?;
                    faces.push(json!({"face":fi,"vertices":mesh.vertices.len(),"triangles":mesh.triangles.len(),"u_knots":grid.u.len(),"v_knots":grid.v.len(),"bounds":grid.bounds,"rectangular":grid.rectangular}));
                }
            }
            ensure!(!faces.is_empty(), "no face for surface");
            rows.push(json!({"owner":owner,"stream":record.source.stream,"group_record_offset":record.source.group_record_offset,"body_sha256":record.source.body_sha256,"surface":si,"surface_start":object.start,"null_side":side,"profile_class":g.objects[partner].class_name,"pointer_offset":pointer_offset,"pointer_hex":hex(pointer_bytes),"point_offset":point_offset,"point_hex":hex(point_bytes),"point_feet":point,"faces":faces,"controls":controls(g,si,side)?}));
        }
        Ok(())
    })?;
    ensure!(seen == BTreeSet::from(OWNERS), "missing source records");
    ensure!(
        rows.len() == 76,
        "expected 76 measured surfaces, got {}",
        rows.len()
    );
    println!(
        "{}",
        serde_json::to_string(
            &json!({"file_sha256":digest,"records":seen.len(),"surfaces":rows.len(),"rows":rows})
        )?
    );
    Ok(())
}
