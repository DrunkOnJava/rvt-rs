//! What a material looks like when it's rendered, from its appearance asset (RE-570, #2469).
//!
//! A `MaterialElem` names its `AppearanceAssetElem` in `Material.m_appearanceAssetId`. That
//! element's record holds the asset as Revit's Material Browser shows it: a list of properties,
//! each with a name (`m_sName`) and a value (`m_value`). An asset can be connected to a property
//! (`m_aConnected`) and has properties of its own. A texture is one: a `UnifiedBitmapSchema`, or
//! a `BumpMapSchema` in the newer materials, connected to the colour, the relief or the pattern
//! it drives. [`Asset`] is that tree as it's saved, and [`Asset::textures`] the textures in it.
//!
//! The file has a texture's image only by name. The images are in the material library of the
//! computer Revit runs on, or where the project's author kept them.
//!
//! The names are the ones Autodesk documents for its materials' properties, such as
//! `generic_diffuse`, `unifiedbitmap_Bitmap` and `texture_RealWorldScaleX`. A project carried
//! over from an old release can hold assets with older names (`unifiedbitmap_RealWorldScaleX`);
//! [`Asset::textures`] reads both.

use crate::RevitFile;
use crate::graph_value::Fv;
use crate::native_document::{NATIVE_RELEASES, Options, extract_graphs};
use crate::native_json::identifier_i64;
use crate::native_parameters::ObjectGraph;
use crate::native_saved_mesh::pointer;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

/// How deep assets may be connected to one another. On the files measured none is more than one
/// below its material's own.
const MAX_DEPTH: usize = 16;
/// How many assets a material's own may hold.
const MAX_ASSETS: usize = 4_096;

/// Feet in one of each unit a length is saved in: by the name in its `ForgeTypeId`
/// (`autodesk.unit.unit:inches-1.0.1`), and before Revit 2021 by its number, which is read off a
/// project's saves of before and after. No length in metres was found before.
const UNITS: [(&str, Option<&str>, f64); 5] = [
    ("feet", Some("3"), 1.0),
    ("inches", Some("6"), 1.0 / 12.0),
    ("millimeters", Some("2"), 1.0 / 304.8),
    ("centimeters", Some("1"), 1.0 / 30.48),
    ("meters", None, 1.0 / 0.3048),
];

/// A property's value.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
#[non_exhaustive]
pub enum AssetValue {
    Flag(bool),
    Integer(i64),
    Number(f64),
    Text(String),
    /// A colour (red, green, blue and alpha, 0 to 1), an offset or another row of numbers.
    Numbers(Vec<f64>),
    Length(AssetLength),
}

/// A length in the unit it was entered in.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AssetLength {
    pub value: f64,
    /// `m_unitTypeId`, or its number `m_unit` before Revit 2021.
    pub unit: String,
}

impl AssetLength {
    /// The length in feet, where its unit is one of those known.
    pub fn feet(&self) -> Option<f64> {
        let name = self.unit.rsplit(':').next()?.split('-').next()?;
        let (_, _, feet) = UNITS
            .iter()
            .find(|(unit, number, _)| name == *unit || Some(name) == *number)?;
        Some(self.value * feet)
    }
}

/// A property of an asset.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AssetProperty {
    pub name: String,
    /// None where what's connected to it stands in its place, or its value isn't read.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<AssetValue>,
    /// The assets connected to it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub connected: Vec<Asset>,
}

/// An asset with its properties, in the file's order.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Asset {
    /// What it is, such as `ConcreteSchema` or `UnifiedBitmapSchema`. In a project carried over
    /// from an old release it can be the name of a preset (`Metal-025`), and the property
    /// `BaseSchema` says what it is.
    pub name: String,
    pub properties: Vec<AssetProperty>,
}

/// An image on a material: the asset connected to one of its properties.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Texture {
    /// The property it's connected to, such as `generic_diffuse`, `concrete_bump_map` or
    /// `surface_normal`.
    pub slot: String,
    /// The image's name or path, or several between which Revit chooses, in the file's order.
    pub images: Vec<String>,
    /// How wide and how high one image is on the surface, feet.
    pub size_feet: Option<[f64; 2]>,
    /// How far along and up the first one starts, feet.
    pub offset_feet: Option<[f64; 2]>,
    /// How far it's turned, degrees.
    pub turn_degrees: Option<f64>,
    /// Whether it's repeated along and up.
    pub repeats: Option<[bool; 2]>,
}

impl Asset {
    /// The value of the property called `name`.
    pub fn value(&self, name: &str) -> Option<&AssetValue> {
        let named = self
            .properties
            .iter()
            .find(|property| property.name == name);
        named?.value.as_ref()
    }

    /// The images connected to its properties and to those of its connected assets. One whose
    /// name is empty is left out: the property is there and nobody has set an image.
    pub fn textures(&self) -> Vec<Texture> {
        let mut found = Vec::new();
        for property in &self.properties {
            for connected in &property.connected {
                found.extend(connected.texture(&property.name));
                found.extend(connected.textures());
            }
        }
        found
    }

    fn texture(&self, slot: &str) -> Option<Texture> {
        let named = ["unifiedbitmap_Bitmap", "bumpmap_Bitmap"];
        let Some(AssetValue::Text(images)) = named.iter().find_map(|name| self.value(name)) else {
            return None;
        };
        let images: Vec<String> = images
            .split('|')
            .filter(|image| !image.is_empty())
            .map(str::to_string)
            .collect();
        // Revit's own name for each of its settings, and the one in assets of old releases.
        let setting = |name: &str| {
            ["texture_", "unifiedbitmap_"]
                .iter()
                .find_map(|prefix| self.value(&format!("{prefix}{name}")))
        };
        let feet = |name: &str| match setting(name)? {
            AssetValue::Length(length) => length.feet(),
            _ => None,
        };
        let flag = |name: &str| match setting(name)? {
            AssetValue::Flag(flag) => Some(*flag),
            _ => None,
        };
        let turn = match setting("WAngle") {
            Some(AssetValue::Number(turn)) => Some(*turn),
            _ => None,
        };
        (!images.is_empty()).then(|| Texture {
            slot: slot.to_string(),
            images,
            size_feet: feet("RealWorldScaleX")
                .zip(feet("RealWorldScaleY"))
                .map(Into::into),
            offset_feet: feet("RealWorldOffsetX")
                .zip(feet("RealWorldOffsetY"))
                .map(Into::into),
            turn_degrees: turn,
            repeats: flag("URepeat").zip(flag("VRepeat")).map(Into::into),
        })
    }
}

/// The appearance asset of a material.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Appearance {
    /// The ElementId of its `AppearanceAssetElem`. Materials can share one.
    pub element_id: u64,
    /// The name the Material Browser gives it.
    pub name: String,
    pub asset: Asset,
}

fn fields(_: &str) -> Option<&'static [&'static str]> {
    Some(&[
        "m_id",
        "m_appearanceAssetId",
        "m_Name",
        "m_Asset",
        "m_aAProperties",
        "m_aConnected",
        "m_sName",
        "m_value",
        "m_unit",
        "m_unitTypeId",
    ])
}

/// A record's graph, and how many more assets may be read from it.
struct Reader<'a> {
    graph: &'a ObjectGraph,
    left: usize,
}

impl Reader<'_> {
    /// The asset `held` in object `at`, or none where a part of it isn't read.
    fn asset(&mut self, at: usize, held: &Fv, depth: usize) -> Option<Asset> {
        self.left = self.left.checked_sub(1)?;
        let depth = depth.checked_sub(1)?;
        let mut properties = Vec::new();
        for entry in held.get("m_aAProperties")?.as_array()? {
            let Some(at) = pointer(self.graph, at, entry).ok()? else {
                continue;
            };
            let property = &self.graph.objects.get(at)?.fields;
            let mut connected = Vec::new();
            for entry in property.get("m_aConnected")?.as_array()? {
                if let Some(at) = pointer(self.graph, at, entry).ok()? {
                    let object = self.graph.objects.get(at)?;
                    connected.push(self.asset(at, &object.fields, depth)?);
                }
            }
            properties.push(AssetProperty {
                name: property.get("m_sName")?.as_str()?.to_string(),
                value: value(property),
                connected,
            });
        }
        Some(Asset {
            name: held.get("m_sName")?.as_str()?.to_string(),
            properties,
        })
    }
}

/// The value a property's object holds.
fn value(property: &Fv) -> Option<AssetValue> {
    let held = property.get("m_value")?;
    let unit = property
        .get("m_unitTypeId")
        .and_then(|unit| unit.get("m_typeId").unwrap_or(unit).as_str())
        .map(str::to_string)
        .or_else(|| Some(property.get("m_unit")?.as_i64()?.to_string()));
    if let Some(unit) = unit {
        let value = held.as_f64()?;
        return Some(AssetValue::Length(AssetLength { value, unit }));
    }
    match held {
        Fv::Bool(flag) => Some(AssetValue::Flag(*flag)),
        Fv::F64(number) => Some(AssetValue::Number(*number)),
        Fv::U64(_) | Fv::I64(_) => held.as_i64().map(AssetValue::Integer),
        Fv::Str(text) => Some(AssetValue::Text(text.to_string())),
        Fv::Array(numbers) => {
            let numbers: Option<Vec<f64>> = numbers.iter().map(Fv::as_f64).collect();
            numbers.map(AssetValue::Numbers)
        }
        _ => None,
    }
}

/// The appearance of each material that has one, by the material's ElementId. One whose record
/// isn't read whole is left out.
///
/// A material or its asset can be in any partition, so a file with one that's past the limits it was
/// opened with is an error and not a list with gaps.
pub fn material_appearances(rf: &mut RevitFile) -> anyhow::Result<BTreeMap<u64, Appearance>> {
    let select = |class: &str| Options {
        selected_classes: BTreeSet::from([class.to_string()]),
        graph_fields: Some(fields),
        releases: NATIVE_RELEASES,
        ..Options::default()
    };
    let mut named: BTreeMap<u64, u64> = BTreeMap::new();
    let summary = extract_graphs(rf, &select("MaterialElem"), |record| {
        let objects = record.graph.iter().flat_map(|graph| &graph.objects);
        let asset = objects
            .filter(|object| object.class_name == "Material")
            .find_map(|object| identifier_i64(object.fields.get("m_appearanceAssetId")?));
        if let Some(asset) = asset.and_then(|id| u64::try_from(id).ok()) {
            named.insert(record.identity.element_id, asset);
        }
        Ok(())
    })?;
    anyhow::ensure!(
        summary.unread_partitions.is_empty(),
        "partitions not read: {:?}. Open the file with limits that read them.",
        summary.unread_partitions
    );
    let mut assets: BTreeMap<u64, Appearance> = BTreeMap::new();
    extract_graphs(rf, &select("AppearanceAssetElem"), |record| {
        let element_id = record.identity.element_id;
        let appearance = record.graph.as_ref().and_then(|graph| {
            let at = graph
                .objects
                .iter()
                .position(|object| object.class_name == "AppearanceAsset")?;
            let held = &graph.objects[at].fields;
            let mut reader = Reader {
                graph,
                left: MAX_ASSETS,
            };
            Some(Appearance {
                element_id,
                name: held.get("m_Name")?.as_str()?.to_string(),
                asset: reader.asset(at, held.get("m_Asset")?, MAX_DEPTH)?,
            })
        });
        assets.extend(appearance.map(|appearance| (element_id, appearance)));
        Ok(())
    })?;
    Ok(named
        .into_iter()
        .filter_map(|(material, asset)| Some((material, assets.get(&asset)?.clone())))
        .collect())
}
