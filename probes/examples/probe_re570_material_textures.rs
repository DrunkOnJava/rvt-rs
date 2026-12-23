//! RE-570 FACT: a material's appearance asset is in the file with every property the Material
//! Browser shows, by name, and each texture connected to one, with its image's name and how the
//! image lies on the surface (#2469). The images themselves aren't in the file.
//!
//! Prints one JSON line for each material that has an appearance:
//!
//! ```text
//! {"material": <id>, "name": <its name>, "appearance": {"element_id", "name", "asset"},
//!  "textures": [{"slot", "images", "size_feet", "offset_feet", "turn_degrees", "repeats"}]}
//! ```
//!
//! `asset` is the asset's name, or with `--properties` the asset with all its properties and
//! what's connected to them. The last line, on stderr, counts them. The file is opened as with
//! `--large-model`, and one with a partition past that is refused.
//!
//! ```text
//! cargo run --release -p rvt-probes --example probe_re570_material_textures -- model.rvt [--properties]
//! ```

use rvt::RevitFile;
use rvt::research::native_appearance_assets::material_appearances;
use rvt::research::partition_materials::material_records;
use serde_json::json;

fn main() -> anyhow::Result<()> {
    let (flags, paths): (Vec<String>, Vec<String>) = std::env::args()
        .skip(1)
        .partition(|arg| arg == "--properties");
    let [path] = paths.as_slice() else {
        anyhow::bail!("usage: probe_re570_material_textures MODEL.rvt [--properties]");
    };
    let mut rf = RevitFile::open_with_limits(path, rvt::cli::open_limits(None, None, true))?;
    let materials = material_records(&mut rf);
    let appearances = material_appearances(&mut rf)?;
    let (mut textured, mut textures, mut lengths) = (0, 0, 0);
    for (id, appearance) in &appearances {
        let name = u32::try_from(*id).ok().and_then(|id| materials.get(&id));
        let found = appearance.asset.textures();
        textured += usize::from(!found.is_empty());
        textures += found.len();
        lengths += found
            .iter()
            .filter(|texture| texture.size_feet.is_some())
            .count();
        let asset = if flags.is_empty() {
            json!(appearance.asset.name)
        } else {
            json!(appearance.asset)
        };
        println!(
            "{}",
            json!({
                "material": id,
                "name": name.map(|material| &material.name),
                "appearance": {
                    "element_id": appearance.element_id,
                    "name": appearance.name,
                    "asset": asset,
                },
                "textures": found,
            })
        );
    }
    eprintln!(
        "materials {} with an appearance {} with a texture {textured} textures {textures} with a size {lengths}",
        materials.len(),
        appearances.len(),
    );
    Ok(())
}
