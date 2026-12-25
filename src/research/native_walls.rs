//! A wall's location curve and the walls joined at its ends, from its
//! native `SWall` record (RE-222).
//!
//! The record holds the curve the wall is drawn along, a `GLine`:
//! `m_origin`, the unit `m_dirVec` and `m_endParams`, its start and end
//! along it. Where the partition data gives the wall a line (RE-53) it is
//! the same line, and the record's `m_isFlipped` and `m_wallCrossSection`
//! are the partition data's flip and orientation word (RE-54), on every
//! wall of Core Interior, RE1 Architecture and both BIM4LCA office files.
//! The record is the wall's current copy (RE-216). Where the partition data
//! gives a wall a line but no orientation, because none is found or its
//! copies disagree (13 of the office's 17 US-1 exterior walls), the record's
//! word and flip stand in, so the wall is drawn from its centreline and its
//! joins read; every such wall's layer set and layer centres are then
//! Revit's (RE-222 §8). The partition data drops a wall whose line copies
//! disagree (RE-216); the record's curve is not used for those, as the
//! current copy's line misses 7 of Core Interior's walls by 0.333 ft that
//! their record box draws exactly.
//!
//! The record's `VWallDriver.m_controlJoinsSet` lists the joins at the
//! wall's ends. Each `m_JoinInfo.m_info` lists the walls in one join, this
//! one included, each with the end it joins by (`m_joinedEnd`: 0 its start,
//! 1 its end, 2 or 3 its middle, a T joint), in an order the record keeps.
//! Where another wall meets this wall's end with its middle, Revit's body of
//! this wall stops half that wall's thickness short of its curve's end
//! ([`tee_reach`]), where the wall is one layer. A wall type's
//! `CompoundStructure` lists its layers exterior first (`m_layers`,
//! `m_layerWidth`) and how many lie outside its core on its exterior and its
//! interior side (`m_numShellLayersExt`, `m_numShellLayersInt`): a layered
//! wall's core runs on through the other wall's layers outside its core
//! (RE-223, [`crate::element_record_wall_joins::tee_join`]).
//!
//! Revit's export writes a wall's `Qto_WallBaseQuantities.Length` as either
//! its curve's length or the length of its curve cut back where its body
//! meets the walls joined at its ends (revit-ifc's `LengthCalculator` and
//! `WallExporter`, CLEANROOM.md source 5), one or the other by how the
//! export draws the wall. [`trimmed_ends`] reads where the cut-back curve
//! ends from the record: the curve's `GLine` ends on a joined wall's middle,
//! the record's outermost two `Plane` objects along the curve are its faces,
//! and an end whose `JoinEndGStep.m_exposedFaceMap` names a wall runs to that
//! wall's far face, any other joined end to the nearest face of the walls
//! joined there (RE-252).

use std::collections::{BTreeMap, BTreeSet};

use crate::graph_value::Fv;

use crate::RevitFile;
use crate::native_document::{Options, extract_graphs};
use crate::native_json::{element_id_i64, identifier_i64, identifier_u64};
use crate::native_wall_types::{WallType, type_function, wall_type_id, wall_types};

/// A wall's curve and the joins at its ends, from its native record.
#[derive(Debug, Clone, PartialEq)]
pub struct NativeWall {
    /// The curve's start, plan model feet.
    pub start: [f64; 2],
    /// The curve's end, plan model feet.
    pub end: [f64; 2],
    /// `m_isFlipped`: set puts the wall's exterior to the right of the
    /// curve's direction, as the partition data's flip does (RE-53).
    pub flipped: Option<bool>,
    /// `m_wallCrossSection`, the partition data's orientation word (RE-54).
    pub cross_section: Option<i64>,
    /// The walls in the join at the curve's start and at its end, in the
    /// record's order and this wall included, each with the end it joins
    /// by. Empty where no join lists that end; `None` where several do.
    pub joins: [Option<Vec<(u64, u32)>>; 2],
    /// Whether the record's list of its joins (`VWallDriver.m_controlJoinsSet`) was read.
    /// Where it wasn't, [`Self::joins`] is empty at both ends too.
    pub joins_read: bool,
    /// Whether its elevation profile was edited: the record builds it from an outline
    /// (`ExtrusionGStep`), RE-563.
    pub edited_profile: bool,
    /// The `m_wallJoinType` of the join at the curve's start and at its end:
    /// 0 a butt join, 1 a mitre (RE-322). `None` where no join lists that end
    /// or several do.
    pub join_types: [Option<i64>; 2],
    /// How thick the layers outside its type's core are on its exterior and
    /// its interior side, feet; `None` where its type is not a basic wall
    /// type with a compound structure.
    pub shells: Option<[f64; 2]>,
    /// The signed distances, to the left of the curve's direction, of the
    /// record's outermost two upright `Plane` objects along it, its faces,
    /// feet; `None` where it has none.
    pub faces: Option<[f64; 2]>,
    /// The elements whose faces the `JoinEndGStep.m_exposedFaceMap` of the
    /// curve's start and of its end names, in its order.
    pub exposed: [Vec<u64>; 2],
    /// The wall the `JoinEndGStep.m_omittedTarget` of the curve's start and
    /// of its end names, `None` where it names none (RE-488).
    pub omitted: [Option<u64>; 2],
    /// The walls whose bodies the same steps join at the curve's start and at its end
    /// and count as strong: the first `m_weakIdx` of `m_geomJoined` (RE-556). One whose
    /// id can't be read is `u64::MAX`.
    pub strong: [Vec<u64>; 2],
    /// Whether the record holds a `JoinToRoofGStep`: a roof or floor joined
    /// to the wall's top or base (RE-488).
    pub roof_joined: bool,
    /// The walls whose end meets this wall's middle, from its `CDJoinInfo`
    /// objects, each with that end (0 or 1).
    pub side_joins: Vec<(u64, u32)>,
    /// The other element of each `CleanPairGStep` and `CutPairGStep`
    /// (`m_otherId`) and `WallEmbedWallGStep` (`m_instId`).
    pub partners: Vec<u64>,
    /// The other element of each `CutPairGStep` this wall's own record holds, but
    /// for a step that says their outlines overlap and their solids don't
    /// (`m_bOutlinesOverlapWithoutInt`), in ascending order. Where it is a column
    /// whose body the wall's runs into, Revit's export takes the column out of the
    /// wall: on all 631 such pairs of the BIM4LCA office's four Revit 2024 files
    /// (RE-522). What the same step says of another element, or in the column's
    /// record, is not read.
    pub cut_by: Vec<u64>,
    /// `m_WallAttributesId`, the type the record names.
    pub type_id: Option<u64>,
    /// The layers that start or end at another height than the wall (RE-564).
    pub extended: Option<LayerExtension>,
}

/// The layers of a wall that start or end at another height than the wall (RE-564): those its
/// type unlocks at its base or its top, by their places among its layers with a width, exterior
/// first, and how far the wall says they go.
#[derive(Debug, Clone, PartialEq)]
pub struct LayerExtension {
    /// How far above the wall's base its [`Self::base_layers`] start, feet; negative below it.
    pub base_feet: f64,
    /// The layers that start there.
    pub base_layers: Vec<usize>,
    /// How far above the wall's top its [`Self::top_layers`] end, feet; negative below it.
    pub top_feet: f64,
    /// The layers that end there.
    pub top_layers: Vec<usize>,
}

impl LayerExtension {
    /// The base and the top of the wall without what these layers add below or above it, where
    /// it has `count` layers and all of them lie between the heights `all`, its record box's.
    pub fn own_heights(&self, all: [f64; 2], count: usize) -> [f64; 2] {
        // Where every layer goes, it's the wall that does.
        let goes = |feet: f64, layers: &[usize]| if layers.len() < count { feet } else { 0.0 };
        [
            all[0] - goes(self.base_feet, &self.base_layers).min(0.0),
            all[1] - goes(self.top_feet, &self.top_layers).max(0.0),
        ]
    }
}

/// The built-in parameters of a wall's `ParamValueSetDouble` that say how far the layers its
/// type unlocks go past its base and its top, feet (RE-564).
const EXTENSION_PARAMETERS: [i64; 2] = [-1_012_829, -1_012_828];

/// The least a layer goes past its wall, feet. Some walls hold what's left of a sum there, a
/// few times 1e-13.
const LEAST_EXTENSION_FEET: f64 = 1e-3;

/// How far past its base and its top a wall says its unlocked layers go, feet.
fn extension_distances(graph: &crate::native_parameters::ObjectGraph) -> [f64; 2] {
    let set = graph
        .objects
        .iter()
        .find(|object| object.class_name == "ParamValueSetDouble")
        .and_then(|set| set.fields.get("m_paramSet")?.as_array());
    EXTENSION_PARAMETERS.map(|wanted| {
        set.into_iter()
            .flatten()
            .find(|entry| entry.get("m_paramId").and_then(identifier_i64) == Some(wanted))
            .and_then(|entry| entry.get("m_value")?.as_f64())
            .filter(|feet| feet.is_finite())
            .unwrap_or(0.0)
    })
}

/// The layers a wall type unlocks at its base and at its top, by their places among the layers
/// of its `CompoundStructure` with a width, exterior first (RE-564). Its
/// `VerticalRegionsStructure` lists the regions of its section that are, and which layer each
/// belongs to. `None` where either isn't read, or neither end has any.
fn unlocked_layers(structure: &Fv, regions: &Fv) -> Option<[Vec<usize>; 2]> {
    let widths: Vec<f64> = structure
        .get("m_layers")?
        .as_array()?
        .iter()
        .map(|layer| layer.get("m_layerWidth")?.as_f64())
        .collect::<Option<_>>()?;
    let layer_of: BTreeMap<u64, usize> = regions
        .get("m_regionToLayerMap")?
        .as_array()?
        .iter()
        .map(|pair| {
            let layer = usize::try_from(pair.get("second")?.as_u64()?).ok()?;
            Some((pair.get("first")?.as_u64()?, layer))
        })
        .collect::<Option<_>>()?;
    let place = |layer: usize| {
        let before = widths.get(..layer)?;
        (*widths.get(layer)? > 0.0).then(|| before.iter().filter(|width| **width > 0.0).count())
    };
    let unlocked = |list: &str| {
        let layers: BTreeSet<usize> = regions
            .get(list)?
            .as_array()?
            .iter()
            .map(|region| place(*layer_of.get(&region.as_u64()?)?))
            .collect::<Option<_>>()?;
        Some(layers.into_iter().collect::<Vec<_>>())
    };
    let both = [
        unlocked("m_extendableRegionIdsBottom")?,
        unlocked("m_extendableRegionIdsTop")?,
    ];
    both.iter().any(|layers| !layers.is_empty()).then_some(both)
}

/// The [`LayerExtension`] of a wall that says its layers go `distances` past its base and its
/// top and whose type unlocks `layers` there. `None` where none goes anywhere.
fn layer_extension(distances: [f64; 2], layers: &[Vec<usize>; 2]) -> Option<LayerExtension> {
    let [base, top] = [0, 1].map(|end| {
        let goes = distances[end].abs() > LEAST_EXTENSION_FEET;
        if goes {
            layers[end].clone()
        } else {
            Vec::new()
        }
    });
    // A distance that no layer goes says nothing of the wall.
    let feet = |end: usize, layers: &[usize]| {
        if layers.is_empty() {
            0.0
        } else {
            distances[end]
        }
    };
    (!base.is_empty() || !top.is_empty()).then_some(LayerExtension {
        base_feet: feet(0, &base),
        base_layers: base,
        top_feet: feet(1, &top),
        top_layers: top,
    })
}

/// The widths of a `CompoundStructure`'s layers outside its core, on its
/// exterior and its interior side.
fn shell_widths(structure: &Fv) -> Option<[f64; 2]> {
    let widths: Vec<f64> = structure
        .get("m_layers")?
        .as_array()?
        .iter()
        .map(|layer| layer.get("m_layerWidth")?.as_f64())
        .collect::<Option<_>>()?;
    let count = |name: &str| usize::try_from(structure.get(name)?.as_u64()?).ok();
    let (exterior, interior) = (count("m_numShellLayersExt")?, count("m_numShellLayersInt")?);
    if exterior
        .checked_add(interior)
        .is_none_or(|shells| shells > widths.len())
        || widths.iter().any(|w| !w.is_finite() || *w < 0.0)
    {
        return None;
    }
    Some([
        widths[..exterior].iter().sum(),
        widths[widths.len() - interior..].iter().sum(),
    ])
}

fn triple(value: Option<&Fv>) -> Option<[f64; 3]> {
    match value?.as_array()? {
        [x, y, z] => Some([x.as_f64()?, y.as_f64()?, z.as_f64()?]),
        _ => None,
    }
}

/// The signed distances to the left of the line from `start` along the unit
/// `direction` of the outermost two of `planes` that stand upright along it.
fn face_offsets(planes: &[&Fv], start: [f64; 2], direction: [f64; 2]) -> Option<[f64; 2]> {
    let offsets: Vec<f64> = planes
        .iter()
        .filter_map(|plane| {
            let origin = triple(plane.get("m_origin"))?;
            let x = triple(plane.get("m_xVec"))?;
            let y = triple(plane.get("m_yVec"))?;
            let along =
                (direction[0] * x[1] - direction[1] * x[0]).abs() <= 1e-6 && x[2].abs() <= 1e-6;
            let upright = (y[2].abs() - 1.0).abs() <= 1e-6;
            (along && upright).then(|| {
                (origin[0] - start[0]) * -direction[1] + (origin[1] - start[1]) * direction[0]
            })
        })
        .filter(|offset| offset.is_finite())
        .collect();
    let low = offsets.iter().copied().reduce(f64::min)?;
    let high = offsets.iter().copied().reduce(f64::max)?;
    Some([low, high])
}

/// The plan start and end of a horizontal `GLine`.
fn line_ends(fields: &Fv) -> Option<([f64; 2], [f64; 2])> {
    let origin = triple(fields.get("m_origin"))?;
    let direction = triple(fields.get("m_dirVec"))?;
    let [a, b] = match fields.get("m_endParams")?.as_array()? {
        [a, b] => [a.as_f64()?, b.as_f64()?],
        _ => return None,
    };
    let at = |t: f64| [origin[0] + direction[0] * t, origin[1] + direction[1] * t];
    let (start, end) = (at(a), at(b));
    let finite = start.iter().chain(&end).all(|v| v.is_finite());
    (finite && direction[2].abs() <= 1e-9 && (end[0] - start[0]).hypot(end[1] - start[1]) > 1e-9)
        .then_some((start, end))
}

/// The ElementIds named by a wall's top join (every `JoinToRoofGStep` with
/// `m_baseOrTop` 1, its `m_ids`) and by its `CutPairGStep`s (`m_otherId`),
/// each as its own set, from the `(class, fields)` of the objects of its
/// record; a null reference (an id of 0 or less) names nothing. `None` where
/// a step names its elements in a shape that is not read, so that no step is
/// left out unseen.
///
/// Read in the 2024 shape only, with [`element_id_i64`], as a step's ids on
/// Revit 2015 to 2023 are in the other one: the rules these ids start (the
/// wall top at a covering floor, RE-267; the areas of a wall joined to floors,
/// RE-270) are measured on 2024 and later, and reading the ids there moved
/// them on `rme_basic` 2023 to a flat cover where the 2024 save steps its top
/// on 5 of 6 walls, and took a `Height` the 2024 save writes from the sixth
/// (Measure run 43668542421, #1584). Reading them on those releases is its own
/// measured change.
fn named_by_steps<'a>(
    steps: impl Iterator<Item = (&'a str, &'a Fv)>,
) -> Option<(BTreeSet<u64>, BTreeSet<u64>)> {
    let mut joined = BTreeSet::new();
    let mut paired = BTreeSet::new();
    for (class, fields) in steps {
        let (references, named): (Vec<&Fv>, &mut BTreeSet<u64>) = match class {
            "JoinToRoofGStep" if fields.get("m_baseOrTop").and_then(Fv::as_i64) == Some(1) => (
                fields.get("m_ids")?.as_array()?.iter().collect(),
                &mut joined,
            ),
            "CutPairGStep" => (vec![fields.get("m_otherId")?], &mut paired),
            _ => continue,
        };
        for reference in references {
            let id = element_id_i64(reference)?;
            if id > 0 {
                named.insert(u64::try_from(id).ok()?);
            }
        }
    }
    Some((joined, paired))
}

/// The ElementIds named by a wall's base join: every `JoinToRoofGStep` with
/// `m_baseOrTop` 0, its `m_ids`, from the `(class, fields)` of the objects of
/// its record; a null reference (an id of 0 or less) names nothing. `None`
/// where a base join names its elements in a shape that is not read.
fn base_joined_by_steps<'a>(
    steps: impl Iterator<Item = (&'a str, &'a Fv)>,
) -> Option<BTreeSet<u64>> {
    let mut named = BTreeSet::new();
    for (class, fields) in steps {
        if class != "JoinToRoofGStep" || fields.get("m_baseOrTop").and_then(Fv::as_i64) != Some(0) {
            continue;
        }
        for reference in fields.get("m_ids")?.as_array()? {
            let id = element_id_i64(reference)?;
            if id > 0 {
                named.insert(u64::try_from(id).ok()?);
            }
        }
    }
    Some(named)
}

/// The members of one control join, as (member, end it joins by) pairs.
pub(crate) fn join_members(control: &Fv) -> Vec<(u64, u32)> {
    control
        .pointer("/m_JoinInfo/m_info")
        .and_then(Fv::as_array)
        .into_iter()
        .flatten()
        .filter_map(|member| {
            let id = identifier_u64(member.get("m_elemId")?)?;
            let joined = u32::try_from(member.get("m_joinedEnd")?.as_u64()?).ok()?;
            Some((id, joined))
        })
        .collect()
}

/// The control joins listing `wall`'s `end`.
fn end_controls(wall: u64, controls: &[Fv], end: u32) -> Vec<&Fv> {
    controls
        .iter()
        .filter(|control| join_members(control).contains(&(wall, end)))
        .collect()
}

/// The join listing `wall`'s `end`, as (member, end it joins by) pairs.
fn end_join(wall: u64, controls: &[Fv], end: u32) -> Option<Vec<(u64, u32)>> {
    match end_controls(wall, controls, end).as_slice() {
        [] => Some(Vec::new()),
        [control] => Some(join_members(control)),
        _ => None,
    }
}

/// The `m_wallJoinType` of the one join listing `wall`'s `end` (RE-322).
fn end_join_type(wall: u64, controls: &[Fv], end: u32) -> Option<i64> {
    match end_controls(wall, controls, end).as_slice() {
        [control] => control.pointer("/m_JoinInfo/m_wallJoinType")?.as_i64(),
        _ => None,
    }
}

/// The curve, word, flip, end joins and type shells of each of `walls` from
/// its native `SWall` record and its type's `BasicWallType` record, read in
/// one pass: the current copy, the one the document routes to (RE-216),
/// whatever the partition data's copies say. A wall whose record holds the one
/// level `GLine`, or a level `GLine` that `VWallDriver.m_pCrv` names and a
/// previous location line (`WallRunTimeData.m_prevLocLine`, RE-360), is read;
/// any other wall is left out.
pub fn native_walls(
    rf: &mut RevitFile,
    walls: &BTreeSet<u64>,
) -> anyhow::Result<BTreeMap<u64, NativeWall>> {
    Ok(native_walls_and_top_joins(rf, walls)?.walls)
}

/// The name of each curtain wall type in `types` whose native record is a
/// `NewCurtainWallType`: its `SymbolInfo.m_name`. A curtain wall type's
/// serialised data gives no name where a basic wall type's does (#322), and
/// on the BIM4LCA office these names are the type half of Revit's name for
/// all 220 curtain walls (RE-230).
pub fn curtain_wall_type_names(
    rf: &mut RevitFile,
    types: &BTreeSet<u64>,
) -> anyhow::Result<BTreeMap<u64, String>> {
    Ok(curtain_wall_types(rf, types, Options::default().releases)?
        .into_iter()
        .filter_map(|(id, name)| Some((id, name?)))
        .collect())
}

/// Each type in `types` whose native record is a `NewCurtainWallType`, with
/// its `SymbolInfo.m_name` where the record holds one, read on `releases`. The
/// class alone says the type is a curtain wall's; the name is only its label
/// (RE-440).
pub fn curtain_wall_types(
    rf: &mut RevitFile,
    types: &BTreeSet<u64>,
    releases: std::ops::RangeInclusive<u32>,
) -> anyhow::Result<BTreeMap<u64, Option<String>>> {
    let mut out = BTreeMap::new();
    if types.is_empty() {
        return Ok(out);
    }
    let options = Options {
        selected_ids: types.clone(),
        releases,
        ..Options::default()
    };
    extract_graphs(rf, &options, |record| {
        if record.class_name.as_deref() != Some("NewCurtainWallType") {
            return Ok(());
        }
        let name = record.graph.as_ref().and_then(|graph| {
            graph
                .objects
                .iter()
                .find(|o| o.class_name == "SymbolInfo")?
                .fields
                .get("m_name")?
                .as_str()
                .map(str::to_string)
        });
        out.insert(record.identity.element_id, name);
        Ok(())
    })?;
    Ok(out)
}

/// The step classes of a wall's record that leave its solid as its joins and
/// its type's layers make it (RE-270): every other class ending in `Step` may
/// cut, join, embed or sweep it.
const HARMLESS_STEPS: [&str; 6] = [
    "BaseWallGStep",
    "JoinEndGStep",
    "VCWSplitFaceGStep",
    "WallRefPlanesGStep",
    "WallJoinTweakGStep",
    "VerticalExtensionOfLayersGStep",
];

/// The step classes besides `HARMLESS_STEPS` that a wall joined to a roof or
/// floor may hold and still be drawn as its joins and layers make it, when
/// the elements it is joined to are accounted for (RE-270).
const BOUNDED_STEPS: [&str; 2] = ["JoinToRoofGStep", "CleanPairGStep"];

/// What [`native_walls_and_top_joins`] reads from walls' native records.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WallRecords {
    /// [`native_walls`].
    pub walls: BTreeMap<u64, NativeWall>,
    /// The location curve of each wall whose record holds one that
    /// `VWallDriver.m_pCrv` names but which `walls` leaves out because the
    /// record holds another curve besides it: its start and its end, plan
    /// model feet. A curtain wall is not cut back at its joins, so its
    /// `Length` is this curve's (RE-252).
    pub located_lines: BTreeMap<u64, ([f64; 2], [f64; 2])>,
    /// Whether each wall's top is joined to a roof or floor.
    pub top_joined: BTreeMap<u64, bool>,
    /// The walls nothing is joined to or cuts.
    pub uncut: BTreeSet<u64>,
    /// The ElementIds each wall's top could be cut at (RE-267): those its
    /// top join (`JoinToRoofGStep` with `m_baseOrTop` 1) and its
    /// `CutPairGStep`s name, in ascending order. A wall that names none, or
    /// one of whose steps is not readable, is left out.
    pub top_cutters: BTreeMap<u64, Vec<u64>>,
    /// The ElementIds each wall's base join names (every `JoinToRoofGStep`
    /// with `m_baseOrTop` 0, its `m_ids`), in ascending order (#1384): the
    /// floors and footings the export may cut its base at. A wall that names
    /// none, or one of whose base joins names its elements in a shape that is
    /// not read, is left out.
    pub base_cutters: BTreeMap<u64, Vec<u64>>,
    /// Those of [`Self::top_cutters`] that only a `CutPairGStep` names, never
    /// the top join (RE-320): a Join Geometry cut takes the volume the element
    /// shares with the wall, which is the wall's top only where the element
    /// reaches it. A wall with none is left out.
    pub pair_only: BTreeMap<u64, Vec<u64>>,
    /// The walls whose record holds no step but the harmless ones (a wall's
    /// base, ends, split faces, reference planes, join tweaks and layer
    /// extensions):
    /// nothing cuts, embeds or sweeps the solid its joins and layers make
    /// (RE-270).
    pub whole: BTreeSet<u64>,
    /// The walls whose record holds no step but the harmless ones (a wall's
    /// base, ends, split faces, reference planes, join tweaks and layer
    /// extensions) and a roof or floor join or a clean join, with the ElementIds their
    /// roof and floor joins name (at the top and at the base, in ascending
    /// order; none where they hold none). A wall whose join names its
    /// elements in a shape that is not read is left out (RE-270).
    pub bounded: BTreeMap<u64, Vec<u64>>,
    /// The walls joined at each end of a wall's location curve, in the order
    /// its record lists them (#1410, RE-348). A wall whose location curve is
    /// not read, or none of whose ends has exactly one `JoinEndGStep` with a
    /// list, is left out.
    pub end_joins: BTreeMap<u64, EndJoins>,
}

/// The walls a wall's record joins at each end of its location curve (#1410).
#[derive(Debug, Clone, PartialEq)]
pub struct EndJoins {
    /// The location curve's start and its end, plan model feet.
    pub curve: [[f64; 2]; 2],
    /// `JoinEndGStep.m_realJoined` of the step of the curve's start and of its
    /// end, in the record's order, the wall itself and a repeat left out: the
    /// walls Revit joins there. `None` where no step names that end, several
    /// do, or an entry is not an ElementId.
    pub real: [Option<Vec<u64>>; 2],
}

/// The index of the object `VWallDriver.m_pCrv` of the record names, where it
/// is one `GLine`: a wall with an edited elevation profile holds more than one
/// curve, and the pointer says which is its location curve (#1410).
pub(crate) fn location_curve_index(graph: &crate::native_parameters::ObjectGraph) -> Option<usize> {
    let token = graph
        .objects
        .iter()
        .find(|object| object.class_name == "VWallDriver")?
        .fields
        .pointer("/m_pCrv/pointer_token")?
        .as_u64()?;
    let mut named = graph
        .objects
        .iter()
        .enumerate()
        .filter(|(_, object)| u64::from(object.token) == token);
    let (index, curve) = named.next()?;
    if named.next().is_some() || curve.class_name != "GLine" {
        return None;
    }
    Some(index)
}

/// The curve `VWallDriver.m_pCrv` of the record names, where it is one level
/// `GLine` (#1410).
fn location_curve(graph: &crate::native_parameters::ObjectGraph) -> Option<([f64; 2], [f64; 2])> {
    line_ends(&graph.objects.get(location_curve_index(graph)?)?.fields)
}

/// The plan start and end of a wall's location line from its record: the one level `GLine` it
/// holds or, where it holds more curves, the one `VWallDriver.m_pCrv` names. Those of an edited
/// elevation profile are there too (RE-563), and Revit 2027's save stores the line's previous
/// place beside it (RE-360).
fn record_line(graph: &crate::native_parameters::ObjectGraph) -> Option<([f64; 2], [f64; 2])> {
    let is_curve = |class: &str| matches!(class, "GLine" | "GArc");
    let mut curves = graph
        .objects
        .iter()
        .filter(|object| is_curve(object.class_name.as_str()));
    let only = curves.next()?;
    if curves.next().is_some() {
        return location_curve(graph);
    }
    (only.class_name == "GLine")
        .then(|| line_ends(&only.fields))
        .flatten()
}

/// `m_realJoined` of the one `JoinEndGStep` of the curve's start and of its end
/// in the record of wall `id`, as ElementIds in order (#1410).
fn real_joined(graph: &crate::native_parameters::ObjectGraph, id: u64) -> [Option<Vec<u64>>; 2] {
    let mut out: [Option<Vec<u64>>; 2] = [None, None];
    let mut steps = [0usize; 2];
    for step in graph
        .objects
        .iter()
        .filter(|object| object.class_name == "JoinEndGStep")
    {
        let Some(slot) = step
            .fields
            .get("m_end")
            .and_then(Fv::as_u64)
            .and_then(|end| usize::try_from(end).ok())
            .filter(|end| *end < 2)
        else {
            continue;
        };
        steps[slot] += 1;
        let listed: Option<Vec<u64>> = step
            .fields
            .get("m_realJoined")
            .and_then(Fv::as_array)
            .and_then(|items| {
                items
                    .iter()
                    .map(|item| identifier_u64(item.get("m_elemId")?))
                    .collect()
            });
        out[slot] = listed.map(|ids| {
            let mut kept: Vec<u64> = Vec::with_capacity(ids.len());
            for other in ids {
                if other != id && !kept.contains(&other) {
                    kept.push(other);
                }
            }
            kept
        });
    }
    for (slot, count) in steps.iter().enumerate() {
        if *count != 1 {
            out[slot] = None;
        }
    }
    out
}

/// Whether a wall's top is joined to a roof or floor: one of the
/// `JoinToRoofGStep` objects of its record has `m_baseOrTop` 1. Read from the
/// graph [`WallReads::read`] builds only [`WALL_READ_FIELDS`] of, through
/// [`wall_facts`]: a field read here is added to that list.
fn is_top_joined(graph: &crate::native_parameters::ObjectGraph) -> bool {
    graph.objects.iter().any(|object| {
        object.class_name == "JoinToRoofGStep"
            && object.fields.get("m_baseOrTop").and_then(Fv::as_i64) == Some(1)
    })
}

/// Whether a wall is the host panel of another curtain wall's grid: its record
/// holds a `HostPanelInfo` object, which names the placeholder panel of the
/// owner's cell it fills (RE-462). Revit's exporter writes no such wall as
/// itself: `WallExporter.Export` returns for a wall whose owner is a curtain
/// wall, and `CurtainSystemExporter.GetVisiblePanelsForGrid` folds it into
/// the owner's parts (revit-ifc, CLEANROOM.md source 5). Only the object's
/// presence is read, so the field list the projected graph builds is
/// unchanged.
fn is_host_panel(graph: &crate::native_parameters::ObjectGraph) -> bool {
    graph
        .objects
        .iter()
        .any(|object| object.class_name == "HostPanelInfo")
}

/// The fields of an `SWall` and an `ArcWall` graph that [`wall_facts`] reads
/// (`wall_type_id`: `m_WallAttributesId`; `is_top_joined`: `m_baseOrTop`;
/// `wall_load_bearing`: `m_isStructuralSignificant`, `m_wallStructuralUsage`;
/// `is_angled`: `m_pCrv` and the `GLine`'s `m_origin`, `m_dirVec` and
/// `m_endParams`), and `m_id`, which the check of a record against its identity
/// reads.
/// [`WallReads::read`] builds no other field of those graphs (#1335), so a field
/// either function comes to read must be added here.
pub const WALL_READ_FIELDS: &[&str] = &[
    "m_id",
    "m_WallAttributesId",
    "m_baseOrTop",
    "m_isStructuralSignificant",
    "m_wallStructuralUsage",
    "m_pCrv",
    "m_origin",
    "m_dirVec",
    "m_endParams",
];

/// What [`WallReads::read`] takes from the graph of a wall's record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WallFacts {
    /// The type the record names (`wall_type_id`).
    pub type_id: Option<u64>,
    /// Whether a roof or floor is joined to the wall's top (`is_top_joined`).
    pub top_joined: bool,
    /// Whether Revit calls the wall load bearing (`wall_load_bearing`).
    pub load_bearing: Option<bool>,
    /// Whether the wall is the host panel of another curtain wall's grid
    /// (`is_host_panel`, RE-462).
    pub host_panel: bool,
    /// Whether its location line runs off the model's two plan axes
    /// (`is_angled`, RE-593).
    pub angled: bool,
}

/// [`WallFacts`] of a wall's graph: the only reader of the graph
/// [`WallReads::read`] projects to [`WALL_READ_FIELDS`] (the probe of #1335
/// runs it on the full graph and on the projected one).
pub fn wall_facts(graph: &crate::native_parameters::ObjectGraph) -> WallFacts {
    WallFacts {
        type_id: wall_type_id(graph),
        top_joined: is_top_joined(graph),
        load_bearing: wall_load_bearing(graph),
        host_panel: is_host_panel(graph),
        angled: is_angled(graph),
    }
}

/// Whether the wall's location line runs off both plan axes of the model by more
/// than a millionth of its length. False where the record gives no such line.
fn is_angled(graph: &crate::native_parameters::ObjectGraph) -> bool {
    record_line(graph).is_some_and(|([sx, sy], [ex, ey])| {
        let (dx, dy) = ((ex - sx).abs(), (ey - sy).abs());
        dx.min(dy) > 1e-6 * dx.hypot(dy)
    })
}

/// Whether Revit's exporter calls the wall load bearing, which is `Wall.StructuralUsage`
/// being `Bearing` (revit-ifc's `LoadBearingCalculator`, CLEANROOM.md source 5):
/// the wall's Structural box is set (`m_isStructuralSignificant`) and its usage
/// is Bearing (`m_wallStructuralUsage` 1, the value every wall of the BIM4LCA
/// housing holds whether or not its box is set). `None` where the record holds
/// either member as anything but a number or a Yes/No, RE-429.
pub fn wall_load_bearing(graph: &crate::native_parameters::ObjectGraph) -> Option<bool> {
    let root = &graph.objects.first()?.fields;
    let integer = |name: &str| match root.get(name)? {
        Fv::Bool(flag) => Some(i64::from(*flag)),
        other => other.as_i64(),
    };
    Some(integer("m_isStructuralSignificant")? == 1 && integer("m_wallStructuralUsage")? == 1)
}

/// The fields [`WallReads::read`] builds of a record of `class`
/// ([`crate::native_document::Options::graph_fields`]).
fn wall_read_fields(class: &str) -> Option<&'static [&'static str]> {
    match class {
        "SWall" | "ArcWall" => Some(WALL_READ_FIELDS),
        _ => None,
    }
}

thread_local! {
    static WALL_READ_PASSES: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    static WALL_FACTS_ONLY: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// The passes over the file [`WallReads`] has made on this thread since it
/// started: a probe sets it beside an export to see whether a reader found its
/// walls' facts already read (#1824).
pub fn wall_read_passes() -> u64 {
    WALL_READ_PASSES.with(std::cell::Cell::get)
}

/// The walls [`native_walls_and_top_joins_into`] has read on this thread for
/// their facts alone (its `facts_only`), counting those whose record it read
/// (#1824).
pub fn wall_facts_only_reads() -> u64 {
    WALL_FACTS_ONLY.with(std::cell::Cell::get)
}

/// What reads of walls' native records have found, kept so that the reader
/// of the same walls that follows finds it rather than reading the records
/// again (#1237: each read is a pass over the file, and on a Revit 2015 to
/// 2023 file the wall types' ids and the top joins read the same records).
/// Each fact is kept with the walls it was read for, so a wall a read did not
/// cover is read when it is asked for.
#[derive(Debug, Default)]
pub struct WallReads {
    type_ids: BTreeMap<u64, u64>,
    type_ids_read: BTreeSet<u64>,
    /// The walls read with their type ids whose record holds a
    /// `HostPanelInfo` (RE-462).
    host_panels: BTreeSet<u64>,
    /// The walls read with their type ids that run at an angle (RE-593).
    angled: BTreeSet<u64>,
    top_joined: BTreeMap<u64, bool>,
    top_joins_read: BTreeSet<u64>,
    functions: BTreeMap<u64, i64>,
    functions_read: BTreeSet<u64>,
    types: BTreeMap<u64, WallType>,
    types_read: BTreeSet<u64>,
    bearing: BTreeMap<u64, bool>,
    bearing_read: BTreeSet<u64>,
}

impl WallReads {
    /// The type id ([`crate::native_wall_types::wall_type_functions`]) of each
    /// of `type_walls` and whether the top of each of `join_walls` is joined
    /// ([`wall_top_joins`]), in one pass over the records of the walls not
    /// read already. Nothing is read where there are none.
    ///
    /// On Revit 2015 to 2023 this is the read of the wall records that
    /// `read_wall_records`, `attach_wall_type_functions` and
    /// `attach_wall_top_joins` share, and it builds only [`WALL_READ_FIELDS`] of
    /// an `SWall` or `ArcWall` graph (#1335): a fact added to it that takes
    /// another field must add the field to the list, not assume the whole
    /// graph, and reads it through [`wall_facts`]. The wall cuts and
    /// [`native_walls_and_top_joins`] read their own selections, in full.
    pub fn read(
        &mut self,
        rf: &mut RevitFile,
        type_walls: &BTreeSet<u64>,
        join_walls: &BTreeSet<u64>,
    ) -> anyhow::Result<()> {
        self.read_with(rf, type_walls, join_walls, &BTreeSet::new())
    }

    /// [`Self::read`], and whether each of `bearing_walls` is load bearing
    /// ([`wall_load_bearing`], RE-429) from the same records.
    fn read_with(
        &mut self,
        rf: &mut RevitFile,
        type_walls: &BTreeSet<u64>,
        join_walls: &BTreeSet<u64>,
        bearing_walls: &BTreeSet<u64>,
    ) -> anyhow::Result<()> {
        let types: BTreeSet<u64> = type_walls
            .difference(&self.type_ids_read)
            .copied()
            .collect();
        let joins: BTreeSet<u64> = join_walls
            .difference(&self.top_joins_read)
            .copied()
            .collect();
        let bearings: BTreeSet<u64> = bearing_walls
            .difference(&self.bearing_read)
            .copied()
            .collect();
        let selected: BTreeSet<u64> = types
            .iter()
            .chain(&joins)
            .chain(&bearings)
            .copied()
            .collect();
        if selected.is_empty() {
            return Ok(());
        }
        WALL_READ_PASSES.with(|passes| passes.set(passes.get() + 1));
        let options = Options {
            selected_ids: selected,
            releases: crate::native_document::NATIVE_RELEASES,
            graph_fields: Some(wall_read_fields),
            value_source: Some("native_wall"),
            ..Options::default()
        };
        let mut type_ids: BTreeMap<u64, u64> = BTreeMap::new();
        let mut host_panels: BTreeSet<u64> = BTreeSet::new();
        let mut angled: BTreeSet<u64> = BTreeSet::new();
        let mut top_joined: BTreeMap<u64, bool> = BTreeMap::new();
        let mut bearing: BTreeMap<u64, bool> = BTreeMap::new();
        extract_graphs(rf, &options, |record| {
            let Some(graph) = record.graph.as_ref() else {
                return Ok(());
            };
            let id = record.identity.element_id;
            let facts = wall_facts(graph);
            if types.contains(&id) {
                if let Some(type_id) = facts.type_id {
                    type_ids.insert(id, type_id);
                }
                if facts.host_panel
                    && matches!(record.class_name.as_deref(), Some("SWall" | "ArcWall"))
                {
                    host_panels.insert(id);
                }
                if facts.angled {
                    angled.insert(id);
                }
            }
            if joins.contains(&id)
                && matches!(record.class_name.as_deref(), Some("SWall" | "ArcWall"))
            {
                top_joined.insert(id, facts.top_joined);
            }
            if bearings.contains(&id)
                && matches!(record.class_name.as_deref(), Some("SWall" | "ArcWall"))
            {
                if let Some(load_bearing) = facts.load_bearing {
                    bearing.insert(id, load_bearing);
                }
            }
            Ok(())
        })?;
        self.type_ids.extend(type_ids);
        self.type_ids_read.extend(types);
        self.host_panels.extend(host_panels);
        self.angled.extend(angled);
        self.top_joined.extend(top_joined);
        self.top_joins_read.extend(joins);
        self.bearing.extend(bearing);
        self.bearing_read.extend(bearings);
        Ok(())
    }

    /// [`wall_load_bearing`] of each of `walls` whose `SWall` or `ArcWall`
    /// record holds both members it reads, reading only the walls not read
    /// already (RE-429).
    pub fn load_bearing(
        &mut self,
        rf: &mut RevitFile,
        walls: &BTreeSet<u64>,
    ) -> anyhow::Result<BTreeMap<u64, bool>> {
        self.read_with(rf, &BTreeSet::new(), &BTreeSet::new(), walls)?;
        Ok(walls
            .iter()
            .filter_map(|id| Some((*id, *self.bearing.get(id)?)))
            .collect())
    }

    /// The type (`m_WallAttributesId`) of each of `walls` whose record names
    /// one, reading only the walls not read already: the same read
    /// [`Self::type_functions`] and `read_wall_records` share (#1335, RE-440).
    pub fn type_ids(
        &mut self,
        rf: &mut RevitFile,
        walls: &BTreeSet<u64>,
    ) -> anyhow::Result<BTreeMap<u64, u64>> {
        self.read(rf, walls, &BTreeSet::new())?;
        Ok(walls
            .iter()
            .filter_map(|id| Some((*id, *self.type_ids.get(id)?)))
            .collect())
    }

    /// Each of `walls` whose `SWall` or `ArcWall` record holds a
    /// `HostPanelInfo` (`is_host_panel`, RE-462), reading only the walls not
    /// read already: the same read [`Self::type_ids`] makes.
    pub fn host_panels(
        &mut self,
        rf: &mut RevitFile,
        walls: &BTreeSet<u64>,
    ) -> anyhow::Result<BTreeSet<u64>> {
        self.read(rf, walls, &BTreeSet::new())?;
        Ok(walls.intersection(&self.host_panels).copied().collect())
    }

    /// Each of `walls` whose location line runs at an angle to the model's plan
    /// axes (`is_angled`, RE-593), reading only the walls not read already: the
    /// same read [`Self::type_ids`] makes.
    pub fn angled(
        &mut self,
        rf: &mut RevitFile,
        walls: &BTreeSet<u64>,
    ) -> anyhow::Result<BTreeSet<u64>> {
        self.read(rf, walls, &BTreeSet::new())?;
        Ok(walls.intersection(&self.angled).copied().collect())
    }

    /// [`wall_top_joins`], reading only the walls not read already.
    pub fn top_joins(
        &mut self,
        rf: &mut RevitFile,
        walls: &BTreeSet<u64>,
    ) -> anyhow::Result<BTreeMap<u64, bool>> {
        self.read(rf, &BTreeSet::new(), walls)?;
        Ok(walls
            .iter()
            .filter_map(|id| Some((*id, *self.top_joined.get(id)?)))
            .collect())
    }

    /// [`crate::native_wall_types::wall_type_functions`], reading only the
    /// walls and the types not read already.
    pub fn type_functions(
        &mut self,
        rf: &mut RevitFile,
        walls: &BTreeSet<u64>,
    ) -> anyhow::Result<BTreeMap<u64, i64>> {
        self.read(rf, walls, &BTreeSet::new())?;
        let wall_type: BTreeMap<u64, u64> = walls
            .iter()
            .filter_map(|id| Some((*id, *self.type_ids.get(id)?)))
            .collect();
        let unread: BTreeSet<u64> = wall_type
            .values()
            .copied()
            .filter(|type_id| !self.functions_read.contains(type_id))
            .collect();
        self.read_types(rf, unread)?;
        Ok(wall_type
            .into_iter()
            .filter_map(|(wall, type_id)| Some((wall, *self.functions.get(&type_id)?)))
            .collect())
    }

    /// The type each of `walls` names in its own record ([`Self::type_ids`]),
    /// with what the type's record says of it, reading only the walls and the
    /// types not read already (#2394). A type whose record is not read is left
    /// out. [`Self::type_functions`] then finds the types' Functions read.
    pub fn types(
        &mut self,
        rf: &mut RevitFile,
        walls: &BTreeSet<u64>,
    ) -> anyhow::Result<BTreeMap<u64, (u64, WallType)>> {
        let wall_type = self.type_ids(rf, walls)?;
        let unread: BTreeSet<u64> = wall_type
            .values()
            .copied()
            .filter(|type_id| !self.types_read.contains(type_id))
            .collect();
        self.read_types(rf, unread)?;
        Ok(wall_type
            .into_iter()
            .filter_map(|(wall, type_id)| {
                Some((wall, (type_id, self.types.get(&type_id)?.clone())))
            })
            .collect())
    }

    /// Read the records of `types`, for [`Self::types`] and
    /// [`Self::type_functions`].
    fn read_types(&mut self, rf: &mut RevitFile, types: BTreeSet<u64>) -> anyhow::Result<()> {
        let found = wall_types(rf, &types)?;
        self.functions.extend(
            found
                .iter()
                .filter_map(|(id, read)| Some((*id, read.function?))),
        );
        self.functions_read.extend(&types);
        self.types.extend(found);
        self.types_read.extend(types);
        Ok(())
    }
}

/// Whether the top of each of `walls` whose `SWall` or `ArcWall` record is
/// read is joined to a roof or floor ([`WallRecords::top_joined`]), without
/// the rest of [`native_walls_and_top_joins`]. Read on Revit 2015 to 2027
/// (RE-284). Errs where the native record path does not read the file's
/// release.
pub fn wall_top_joins(
    rf: &mut RevitFile,
    walls: &BTreeSet<u64>,
) -> anyhow::Result<BTreeMap<u64, bool>> {
    WallReads::default().top_joins(rf, walls)
}

/// [`native_walls`], and for every one of `walls` whose `SWall` or `ArcWall`
/// record is read, whether its top is joined to a roof or floor: one of its
/// `JoinToRoofGStep` objects has `m_baseOrTop` 1 (a wall attached at its
/// base only has 0). That is Revit's `Pset_WallCommon.ExtendToStructure`,
/// which revit-ifc's `ExtendToStructureCalculator` takes from Revit's
/// `IsWallJoinedToTop` (CLEANROOM.md source 5): on all 607 walls of the
/// BIM4LCA office as built and 589 at building permit (RE-228).
///
/// Also the walls whose record holds no `JoinToRoofGStep`, no
/// `CutPairGStep` and no `WallCutoutGStep`: no roof or floor joined to it,
/// no element cutting it, no hosted instance's cutout. The record box of
/// each is as tall as Revit's body, and Revit's export writes its `Height`
/// on every one: 81 of the BIM4LCA office's walls as built, 70 at building
/// permit and 93 of puzzbobb's R2025 walls (RE-266).
///
/// And the elements each wall's top join and cut pairs name, from which the
/// export cuts the top at a floor (RE-267, [`WallRecords::top_cutters`]).
pub fn native_walls_and_top_joins(
    rf: &mut RevitFile,
    walls: &BTreeSet<u64>,
) -> anyhow::Result<WallRecords> {
    native_walls_and_top_joins_into(rf, walls, &BTreeSet::new(), &mut WallReads::default())
}

/// The drawn lines among the elements that the joins of `found` list beside `walls` (RE-562). A
/// room separation or an area boundary that ends at a wall's joint is in its list too, and has
/// no part in how the walls end there.
fn drawn_lines(
    rf: &mut RevitFile,
    found: &BTreeMap<u64, (NativeWall, Option<u64>)>,
    walls: &BTreeSet<u64>,
) -> anyhow::Result<BTreeSet<u64>> {
    let listed = found.values().flat_map(|(wall, _)| &wall.joins);
    let others: BTreeSet<u64> = listed
        .flatten()
        .flatten()
        .map(|(member, _)| *member)
        .filter(|member| !walls.contains(member))
        .collect();
    let mut lines = BTreeSet::new();
    // No ids would select every record.
    if others.is_empty() {
        return Ok(lines);
    }
    let options = Options {
        selected_ids: others,
        releases: crate::native_document::NATIVE_RELEASES,
        // Only their class is asked for.
        graph_classes: Some(BTreeSet::new()),
        ..Options::default()
    };
    extract_graphs(rf, &options, |record| {
        if record.class_name.as_deref() == Some("CurveElem") {
            lines.insert(record.identity.element_id);
        }
        Ok(())
    })?;
    Ok(lines)
}

/// [`native_walls_and_top_joins`], leaving in `reads` what the same records
/// give a reader of the walls' types: each of `walls`' type ids, and the
/// Function of each `BasicWallType` record the read takes besides (#1237);
/// and what they give [`WallReads::top_joins`] and [`WallReads::load_bearing`]
/// (#1824).
///
/// The walls of `facts_only` are read in the same pass for those facts alone,
/// their type id, top join and load bearing, and are not in the records
/// returned: the readers that follow ask them of every wall, and a wall the
/// caller draws no body for would otherwise cost them a pass of their own
/// (#1824). One whose record is not read is left to them.
pub fn native_walls_and_top_joins_into(
    rf: &mut RevitFile,
    walls: &BTreeSet<u64>,
    facts_only: &BTreeSet<u64>,
    reads: &mut WallReads,
) -> anyhow::Result<WallRecords> {
    if walls.is_empty() {
        return Ok(WallRecords::default());
    }
    let mut type_ids: BTreeMap<u64, u64> = BTreeMap::new();
    let mut host_panels: BTreeSet<u64> = BTreeSet::new();
    let mut functions: BTreeMap<u64, i64> = BTreeMap::new();
    let mut functions_read: BTreeSet<u64> = BTreeSet::new();
    let mut top_joined: BTreeMap<u64, bool> = BTreeMap::new();
    let mut bearing: BTreeMap<u64, bool> = BTreeMap::new();
    let mut uncut: BTreeSet<u64> = BTreeSet::new();
    let mut top_cutters: BTreeMap<u64, Vec<u64>> = BTreeMap::new();
    let mut base_cutters: BTreeMap<u64, Vec<u64>> = BTreeMap::new();
    let mut pair_only: BTreeMap<u64, Vec<u64>> = BTreeMap::new();
    let mut whole: BTreeSet<u64> = BTreeSet::new();
    let mut bounded: BTreeMap<u64, Vec<u64>> = BTreeMap::new();
    let mut end_joins: BTreeMap<u64, EndJoins> = BTreeMap::new();
    let facts_only: BTreeSet<u64> = facts_only.difference(walls).copied().collect();
    let mut facts_top_joined: BTreeMap<u64, bool> = BTreeMap::new();
    let mut facts_bearing: BTreeMap<u64, bool> = BTreeMap::new();
    let options = Options {
        selected_ids: walls.union(&facts_only).copied().collect(),
        selected_classes: BTreeSet::from(["BasicWallType".to_string()]),
        releases: crate::native_document::NATIVE_RELEASES,
        value_source: Some("native_wall"),
        ..Options::default()
    };
    let mut found: BTreeMap<u64, (NativeWall, Option<u64>)> = BTreeMap::new();
    let mut located_lines: BTreeMap<u64, ([f64; 2], [f64; 2])> = BTreeMap::new();
    let mut types: BTreeMap<u64, [f64; 2]> = BTreeMap::new();
    let mut extensions: BTreeMap<u64, [f64; 2]> = BTreeMap::new();
    let mut unlocked: BTreeMap<u64, [Vec<usize>; 2]> = BTreeMap::new();
    extract_graphs(rf, &options, |record| {
        if let Some(graph) = record.graph.as_ref() {
            let id = record.identity.element_id;
            if walls.contains(&id) || facts_only.contains(&id) {
                if let Some(type_id) = wall_type_id(graph) {
                    type_ids.insert(id, type_id);
                }
                if is_host_panel(graph) {
                    host_panels.insert(id);
                }
            }
        }
        let (Some(class), Some(graph)) = (record.class_name.as_deref(), record.graph.as_ref())
        else {
            return Ok(());
        };
        let id = record.identity.element_id;
        if class == "BasicWallType" {
            functions_read.insert(id);
            if let Some(function) = type_function(graph) {
                functions.insert(id, function);
            }
            let object = |name: &str| {
                let mut objects = graph.objects.iter();
                objects
                    .find(|object| object.class_name == name)
                    .map(|object| &object.fields)
            };
            let structure = object("CompoundStructure");
            if let Some(shells) = structure.and_then(shell_widths) {
                types.insert(id, shells);
            }
            if let Some(layers) = structure
                .zip(object("VerticalRegionsStructure"))
                .and_then(|(structure, regions)| unlocked_layers(structure, regions))
            {
                unlocked.insert(id, layers);
            }
            return Ok(());
        }
        if !matches!(class, "SWall" | "ArcWall") {
            return Ok(());
        }
        if facts_only.contains(&id) {
            facts_top_joined.insert(id, is_top_joined(graph));
            if let Some(load_bearing) = wall_load_bearing(graph) {
                facts_bearing.insert(id, load_bearing);
            }
            return Ok(());
        }
        if !walls.contains(&id) {
            return Ok(());
        }
        top_joined.insert(id, is_top_joined(graph));
        if let Some(load_bearing) = wall_load_bearing(graph) {
            bearing.insert(id, load_bearing);
        }
        if !graph.objects.iter().any(|object| {
            matches!(
                object.class_name.as_str(),
                "JoinToRoofGStep" | "CutPairGStep" | "WallCutoutGStep"
            )
        }) {
            uncut.insert(id);
        }
        let steps = graph
            .objects
            .iter()
            .map(|object| (object.class_name.as_str(), &object.fields));
        if let Some((joined, paired)) = named_by_steps(steps)
            .filter(|(joined, paired)| !(joined.is_empty() && paired.is_empty()))
        {
            let only: Vec<u64> = paired.difference(&joined).copied().collect();
            top_cutters.insert(id, joined.union(&paired).copied().collect());
            if !only.is_empty() {
                pair_only.insert(id, only);
            }
        }
        let steps = graph
            .objects
            .iter()
            .map(|object| (object.class_name.as_str(), &object.fields));
        if let Some(named) = base_joined_by_steps(steps).filter(|named| !named.is_empty()) {
            base_cutters.insert(id, named.into_iter().collect());
        }
        if graph.objects.iter().all(|object| {
            !object.class_name.ends_with("Step")
                || HARMLESS_STEPS.contains(&object.class_name.as_str())
        }) {
            whole.insert(id);
        }
        if graph.objects.iter().all(|object| {
            !object.class_name.ends_with("Step")
                || HARMLESS_STEPS.contains(&object.class_name.as_str())
                || BOUNDED_STEPS.contains(&object.class_name.as_str())
        }) {
            let named: Option<BTreeSet<u64>> = graph
                .objects
                .iter()
                .filter(|object| object.class_name == "JoinToRoofGStep")
                .map(|object| object.fields.get("m_ids")?.as_array())
                .collect::<Option<Vec<_>>>()
                .and_then(|lists| {
                    let mut named = BTreeSet::new();
                    for reference in lists.into_iter().flatten() {
                        let id = element_id_i64(reference)?;
                        if id > 0 {
                            named.insert(u64::try_from(id).ok()?);
                        }
                    }
                    Some(named)
                });
            if let Some(named) = named {
                bounded.insert(id, named.into_iter().collect());
            }
        }
        if class != "SWall" {
            return Ok(());
        }
        let extension = extension_distances(graph);
        if extension != [0.0; 2] {
            extensions.insert(id, extension);
        }
        if let Some((start, end)) = location_curve(graph) {
            let real = real_joined(graph, id);
            if real.iter().any(Option::is_some) {
                end_joins.insert(
                    id,
                    EndJoins {
                        curve: [start, end],
                        real,
                    },
                );
            }
        }
        let read = record_line(graph).map(|(start, end)| {
            let controls: Option<Vec<Fv>> = graph
                .objects
                .iter()
                .find(|object| object.class_name == "VWallDriver")
                .and_then(|driver| driver.fields.get("m_controlJoinsSet"))
                .and_then(Fv::as_array)
                .map(|items| items.to_vec());
            let joins_read = controls.is_some();
            let controls = controls.unwrap_or_default();
            let root = graph.objects.first().map(|object| &object.fields);
            let length = (end[0] - start[0]).hypot(end[1] - start[1]);
            let direction = [(end[0] - start[0]) / length, (end[1] - start[1]) / length];
            let planes: Vec<&Fv> = graph
                .objects
                .iter()
                .filter(|object| object.class_name == "Plane")
                .map(|object| &object.fields)
                .collect();
            let mut exposed = [Vec::new(), Vec::new()];
            let mut omitted = [None, None];
            let mut strong = [Vec::new(), Vec::new()];
            let mut stepped = [false, false];
            for step in graph
                .objects
                .iter()
                .filter(|object| object.class_name == "JoinEndGStep")
                .map(|object| &object.fields)
            {
                let Some(slot) = step
                    .get("m_end")
                    .and_then(Fv::as_u64)
                    .and_then(|end| usize::try_from(end).ok())
                    .filter(|end| *end < 2)
                else {
                    continue;
                };
                if !std::mem::replace(&mut stepped[slot], true) {
                    exposed[slot] = step
                        .get("m_exposedFaceMap")
                        .and_then(Fv::as_array)
                        .into_iter()
                        .flatten()
                        .filter_map(|face| identifier_u64(face.pointer("/second/m_elemId")?))
                        .collect();
                    omitted[slot] = step
                        .get("m_omittedTarget")
                        .and_then(|target| target.get("m_elemId"))
                        .and_then(identifier_u64);
                    let count = step.get("m_weakIdx").and_then(Fv::as_u64);
                    strong[slot] = step
                        .get("m_geomJoined")
                        .and_then(Fv::as_array)
                        .into_iter()
                        .flatten()
                        .take(count.map_or(0, |count| usize::try_from(count).unwrap_or(usize::MAX)))
                        .map(|wall| wall.get("m_elemId").and_then(identifier_u64))
                        .map(|id| id.unwrap_or(u64::MAX))
                        .collect();
                }
            }
            let side_joins = graph
                .objects
                .iter()
                .filter(|object| object.class_name == "CDJoinInfo")
                .flat_map(|join| {
                    join.fields
                        .get("m_info")
                        .and_then(Fv::as_array)
                        .into_iter()
                        .flatten()
                })
                .filter_map(|member| {
                    let other = identifier_u64(member.get("m_elemId")?)?;
                    let joined = u32::try_from(member.get("m_joinedEnd")?.as_u64()?).ok()?;
                    (other != id && joined < 2).then_some((other, joined))
                })
                .collect();
            // Read in either shape, unlike the ids of a step's top join above:
            // these only decide whether the cut-back length can be trusted
            // ([`trimmed_ends`] refuses one whose partner is not read).
            let partners = graph
                .objects
                .iter()
                .filter_map(|object| {
                    let field = match object.class_name.as_str() {
                        "CleanPairGStep" | "CutPairGStep" => "m_otherId",
                        "WallEmbedWallGStep" => "m_instId",
                        _ => return None,
                    };
                    Some(object.fields.get(field).and_then(identifier_u64))
                })
                .map(|other| other.unwrap_or(u64::MAX))
                .collect();
            let cut_by: BTreeSet<u64> = graph
                .objects
                .iter()
                .filter(|object| object.class_name == "CutPairGStep")
                .filter(|object| {
                    let apart = object.fields.get("m_bOutlinesOverlapWithoutInt");
                    apart.and_then(Fv::as_bool) != Some(true)
                })
                .filter_map(|object| object.fields.get("m_otherId").and_then(identifier_u64))
                .collect();
            let wall = NativeWall {
                start,
                end,
                flipped: root.and_then(|fields| fields.get("m_isFlipped")?.as_bool()),
                cross_section: root.and_then(|fields| fields.get("m_wallCrossSection")?.as_i64()),
                joins: [0, 1].map(|end| end_join(id, &controls, end)),
                joins_read,
                edited_profile: graph
                    .objects
                    .iter()
                    .any(|object| object.class_name == "ExtrusionGStep"),
                join_types: [0, 1].map(|end| end_join_type(id, &controls, end)),
                shells: None,
                faces: face_offsets(&planes, start, direction),
                exposed,
                omitted,
                strong,
                roof_joined: graph
                    .objects
                    .iter()
                    .any(|object| object.class_name == "JoinToRoofGStep"),
                side_joins,
                partners,
                cut_by: cut_by.into_iter().collect(),
                type_id: None,
                extended: None,
            };
            let type_id = root.and_then(|fields| identifier_u64(fields.get("m_WallAttributesId")?));
            (wall, type_id)
        });
        match read {
            Some(read) => {
                found.insert(id, read);
            }
            // A record holding another curve besides the one `m_pCrv` names
            // gives no wall, but the curve it names is still the wall's
            // location curve, which a curtain wall's `Length` is (RE-252).
            None => {
                if let Some(line) = location_curve(graph) {
                    located_lines.insert(id, line);
                }
            }
        }
        Ok(())
    })?;
    // #1498: the native records of the walls each wall's `m_realJoined` lists
    // name, where every one of them was read in this pass.
    if rf.recording_value_sources() {
        for (wall, joins) in &end_joins {
            let partners: BTreeSet<u32> = joins
                .real
                .iter()
                .flatten()
                .flatten()
                .filter_map(|partner| u32::try_from(*partner).ok())
                .collect();
            if let (Ok(owner), false) = (u32::try_from(*wall), partners.is_empty()) {
                rf.attribute_value_sources(
                    partners,
                    "native_wall",
                    owner,
                    "native_wall_joined",
                    crate::ifc::element_provenance::CopyRule::Native,
                );
            }
        }
    }
    reads.type_ids.extend(type_ids);
    reads.type_ids_read.extend(walls.iter().copied());
    reads.host_panels.extend(host_panels);
    reads.functions.extend(functions);
    reads.functions_read.extend(functions_read);
    reads.bearing.extend(bearing);
    reads.bearing_read.extend(walls.iter().copied());
    // The top joins too: on Revit 2015 to 2023, `read_wall_records` and
    // `attach_wall_top_joins` ask for them next, and would otherwise read every
    // wall's record again for this one member (#1824). Only the walls it found
    // one for count as read: a wall whose whole graph did not decode (over the
    // value budget, say) is left to the projected read, which builds far less.
    reads.top_joined.extend(&top_joined);
    reads.top_joins_read.extend(top_joined.keys().copied());
    // A wall read for its facts alone counts as read for them only where its
    // record was read, so one it did not decode is still read by the reader
    // that asks.
    let facts_read: Vec<u64> = facts_top_joined.keys().copied().collect();
    WALL_FACTS_ONLY.with(|count| count.set(count.get() + facts_read.len() as u64));
    reads.type_ids_read.extend(&facts_read);
    reads.bearing.extend(facts_bearing);
    reads.bearing_read.extend(&facts_read);
    reads.top_joined.extend(facts_top_joined);
    reads.top_joins_read.extend(facts_read);
    // Where this read fails, a join that names a line stays one that isn't read.
    let lines = drawn_lines(rf, &found, walls).unwrap_or_default();
    let walls = found
        .into_iter()
        .map(|(id, (mut wall, type_id))| {
            for join in wall.joins.iter_mut().flatten() {
                join.retain(|(member, _)| !lines.contains(member));
            }
            wall.shells = type_id.and_then(|type_id| types.get(&type_id).copied());
            // A top joined to a roof or a floor takes every layer up to that.
            let joined = top_joined.get(&id) == Some(&true);
            wall.extended = extensions
                .get(&id)
                .zip(type_id.and_then(|type_id| unlocked.get(&type_id)))
                .and_then(|([base, top], layers)| {
                    layer_extension([*base, if joined { 0.0 } else { *top }], layers)
                });
            wall.type_id = type_id;
            (id, wall)
        })
        .collect();
    Ok(WallRecords {
        walls,
        located_lines,
        top_joined,
        uncut,
        top_cutters,
        base_cutters,
        pair_only,
        whole,
        bounded,
        end_joins,
    })
}

/// How far past the `end` (0 its start, 1 its end) of wall `id`'s curve its
/// body reaches where the join there is a T joint: another wall, the host,
/// meets that end with its middle, and Revit's body stops half the host's
/// thickness short of the curve's end. Against Revit's bodies this is
/// Revit's end on 315 of the 396 such ends of the BIM4LCA office as built,
/// where the join lists' reach (RE-70, RE-73) gave 289, and on all 269 of
/// Core Interior's (RE-222). `None` where the join is not a T joint with
/// exactly one host, or the host's thickness is not known.
pub fn tee_reach(
    id: u64,
    end: usize,
    walls: &BTreeMap<u64, NativeWall>,
    thickness: impl Fn(u64) -> Option<f64>,
) -> Option<f64> {
    let join = walls.get(&id)?.joins.get(end)?.as_ref()?;
    let tees: Vec<u64> = join
        .iter()
        .filter(|(other, joined)| *other != id && matches!(joined, 2 | 3))
        .map(|(other, _)| *other)
        .collect();
    let [host] = tees.as_slice() else {
        return None;
    };
    thickness(*host)
        .filter(|t| t.is_finite() && *t > 0.0)
        .map(|t| -t / 2.0)
}

/// The walls joined at each end of each of `walls`: those its record's join
/// lists name there, and those whose `CDJoinInfo` pairs that end with their
/// middle.
pub fn joined_at_ends(walls: &BTreeMap<u64, NativeWall>) -> BTreeMap<(u64, u32), BTreeSet<u64>> {
    let mut out: BTreeMap<(u64, u32), BTreeSet<u64>> = BTreeMap::new();
    for (&id, wall) in walls {
        for (end, join) in (0u32..).zip(&wall.joins) {
            for &(other, _) in join.iter().flatten() {
                if other != id {
                    out.entry((id, end)).or_default().insert(other);
                }
            }
        }
        for &(other, end) in &wall.side_joins {
            out.entry((other, end)).or_default().insert(id);
        }
    }
    out
}

/// Where wall `id`'s curve, cut back where its body meets the walls joined
/// at its ends, starts and ends, as distances along it from its start, feet
/// (RE-252). Each end is read twice: from the record, as the curve's end
/// where no wall is joined there, the far face of the wall its end step's
/// exposed face map names, or else the nearest face of the walls joined
/// there; and from `reaches`, how far past that end the body reaches (RE-70,
/// RE-71, RE-73, RE-222). An end is taken where the two agree, or where no
/// wall is joined, no reach is given and nothing cuts the wall. `None`
/// where an end is not taken, or an element other than one of `walls` cuts
/// or joins the wall. Against Revit's exports of the BIM4LCA office (both
/// stages) and puzzbobb's Revit 2025 models, every wall whose cut-back curve
/// this gives is as long as its curve has that length as Revit's `Length`.
pub fn trimmed_ends(
    id: u64,
    walls: &BTreeMap<u64, NativeWall>,
    joined: &BTreeMap<(u64, u32), BTreeSet<u64>>,
    reaches: [Option<f64>; 2],
) -> Option<[f64; 2]> {
    const AGREE_FEET: f64 = 1e-4;
    let wall = walls.get(&id)?;
    if wall.partners.iter().any(|other| !walls.contains_key(other))
        || wall.joins.iter().any(Option::is_none)
    {
        return None;
    }
    let length = (wall.end[0] - wall.start[0]).hypot(wall.end[1] - wall.start[1]);
    let direction = [
        (wall.end[0] - wall.start[0]) / length,
        (wall.end[1] - wall.start[1]) / length,
    ];
    // Where this wall's curve crosses the other wall's face at `offset`.
    let crossing = |other: &NativeWall, offset: f64| {
        let span = (other.end[0] - other.start[0]).hypot(other.end[1] - other.start[1]);
        let along = [
            (other.end[0] - other.start[0]) / span,
            (other.end[1] - other.start[1]) / span,
        ];
        let point = [
            other.start[0] - along[1] * offset,
            other.start[1] + along[0] * offset,
        ];
        let cross = direction[0] * along[1] - direction[1] * along[0];
        (cross.abs() >= 1e-9).then(|| {
            ((point[0] - wall.start[0]) * along[1] - (point[1] - wall.start[1]) * along[0]) / cross
        })
    };
    let faces = |other: u64| -> Vec<f64> {
        walls
            .get(&other)
            .and_then(|o| Some((o, o.faces?)))
            .map(|(o, faces)| faces.iter().filter_map(|&f| crossing(o, f)).collect())
            .unwrap_or_default()
    };
    fn nearest(to: f64) -> impl Fn(&f64, &f64) -> std::cmp::Ordering {
        move |a, b| (a - to).abs().total_cmp(&(b - to).abs())
    }
    let end_of = |end: u32| -> Option<f64> {
        let (here, there) = if end == 0 {
            (0.0, length)
        } else {
            (length, 0.0)
        };
        let reach = reaches[end as usize].map(|r| if end == 0 { here - r } else { here + r });
        let read = match joined.get(&(id, end)) {
            None if reach.is_none() && wall.partners.is_empty() => return Some(here),
            None => Some(here),
            Some(named) => match wall.exposed[end as usize]
                .iter()
                .find(|other| walls.contains_key(other))
            {
                Some(&other) => faces(other).into_iter().max_by(nearest(there)),
                None => named
                    .iter()
                    .filter_map(|&other| faces(other).into_iter().min_by(nearest(there)))
                    .min_by(nearest(there)),
            },
        };
        let (read, reach) = (read?, reach?);
        ((read - reach).abs() <= AGREE_FEET).then_some(read)
    };
    Some([end_of(0)?, end_of(1)?])
}
