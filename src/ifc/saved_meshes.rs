//! Family-instance bodies from the meshes Revit saves for display (#255).
//!
//! A Revit file keeps the graphics it last drew for each element. rosejn's
//! native reader (#255: `native_saved_scene`, `native_saved_mesh` and the
//! schema, graph and identity code under them) decodes them in document
//! feet. Where rvt-rs has only an element record's bounding box, as for
//! doors, windows and furniture, [`attach`] replaces that box with the
//! element's saved mesh.
//!
//! On RE1's four models (Revit 2025) 207 of the 214 bodies replaced are
//! within 0.01 ft of Revit's export (Measure run 37231768480).
//!
//! On Core Interior the saved meshes coincide with the bodies rvt-rs already
//! draws exactly (walls 351 of 360, columns 256 of 256, slabs 80 of 80), and
//! a door's mesh is its panel and frame, 3.50 × 0.83 × 8.25 ft, where its
//! record box is 3.75 ft deep because it includes the swing: the 2.92 ft
//! difference #227 measured against Revit's own export.
//!
//! Every element drawn as its record's box is drawn from its saved mesh by
//! default on Revit 2015 to 2027 ([`default_scope`], [`SavedMeshScope::All`]:
//! on 2023 to 2027 since 0.18.0, #1191, and on 2015 to 2022 since 0.31.0,
//! #1158), as doors and windows were from
//! 2026-10-29 for the CLIs and 2026-10-30 for Python and the viewer, and only
//! where all of the mesh decodes (RE-224). Of the bodies scored on 31 models
//! (Measure run 42612357300), the meshes of 17 classes have every vertex of
//! Revit's export within 0.001 ft ("ref on ours"), windows among them; doors
//! are 675 of 681, sanitary terminals 68 of 94, flow fittings 71 of 89, flow
//! terminals 30 of 35 and walls 14 of 18. The cost is reading the saved
//! graphics of every boxed element: against 0.17.0 the BIM4LCA office as built
//! goes from 21.2 s and 913 MiB to 24.3 s and 944 MiB, with its IFC 114 MB
//! against 68, Core Interior from 4.2 s and 305 MiB to 4.4 s and 327 MiB and
//! Snowdon Towers Architectural from 28.3 s and 1,073 MiB to 39.2 s and 1,114
//! MiB, with its IFC 258 MB against 37 (Measure run 43152271314, the median of
//! three exports on one runner per file; the IFC sizes are 0.17.0's from
//! 0.18.0's notes and run 43152139337's); #1690 and #1694 stopped holding every
//! owner's graph at once and made a graph's fields a sixth of their size, and
//! the inflated partitions the handle keeps are now what is left of the peak.
//!
//! A roof drawn as the level block of its sketch outline at its record box's
//! full height is replaced too (#1612): the record box holds the roof's
//! reference surface, not its slope or its thickness, and its saved mesh is
//! what Revit drew. The outline's own properties (`ProfileSource`,
//! `ProfileVertexCount`, `ProfileVoidCount`) and the `SlabShapeRefusal` of
//! any body replaced go with the body they described.
//!
//! One kind of wall is drawn from its saved mesh in every scope that reads
//! graphics, on Revit 2024 to 2027, the releases whose wall records name what
//! embeds in them: a wall that embeds a curtain wall (`WallEmbedWallGStep`,
//! RE-335) whose saved mesh starts at least half a foot above the wall's base
//! (#1385, RE-340). Revit draws such a wall less the curtain wall's prism and less the
//! volumes of the elements that cut its end stubs, which no record read so far
//! tells apart from a wall that keeps them; the mesh Revit last drew is the
//! body, and its lowest vertex is Revit's lowest point on all 113 walls
//! measured. A wall with an opening hosted in it, a Tag shared with another
//! entity, a body that is neither a plain extrusion nor one with a stepped top
//! (RE-320) or a mesh that did not decode whole keeps the body it had, as does
//! one whose mesh starts at its base.

use super::IfcModel;
use super::body_geometry::{extrusion_rings, signed_area};
use super::entities::{
    BrepTriangle, IfcEntity, ProfileDef, Property, PropertySet, PropertyValue, SolidShape,
    WallReach, drawn_as_wall,
};
use super::export_content::{
    BEAM_AXIS_BODY_SOURCE, BEAM_BOX_BODY_SOURCE, INSTANCE_ORIENTED_BODY_SOURCE,
    INSTANCE_TURNED_BODY_SOURCE, RECORD_BBOX_BODY_SOURCE, SAVED_MESH_ELEMENT_ID_SHARED,
    SAVED_MESH_NO_GRAPHICS, SAVED_MESH_NO_MESH, SAVED_MESH_NO_TRIANGLES,
    SAVED_MESH_NOT_CANDIDATE_PREFIX, SAVED_MESH_NOT_CLOSED, SAVED_MESH_NOT_OFFERED_PREFIX,
    SAVED_MESH_PARTIAL_PREFIX, SAVED_MESH_REFUSAL_PROPERTY, SLAB_SHAPE_REFUSAL_PROPERTY,
    SPACE_KIND_FAMILY_INSTANCE, SPACE_KIND_PROPERTY, SPACE_OUTLINE_SAVED_MESH,
    SPACE_OUTLINE_SOURCE_PROPERTY, SPACE_OUTLINE_STORED_SOLID, SPACE_OUTLINE_STORED_SOLID_EDGES,
    SPACE_OUTLINE_STORED_SOLID_FACES, WALL_BASE_REFUSAL_PROPERTY, WALL_BASE_SOURCE_PROPERTY,
    WALL_END_NOT_MARKED_PROPERTY, WALL_END_ORDER_DEPENDENT_PROPERTY, WALL_END_REFUSAL_PROPERTY,
    WALL_END_SOURCE_PROPERTY, WALL_LAYER_JOIN_HEIGHT_SOURCE_PROPERTY, WALL_PROFILE_CHECK_PROPERTY,
    WALL_PROFILE_CUT_PROPERTY, WALL_PROFILE_REFUSAL_PROPERTY, WALL_PROFILE_SOURCE_PROPERTY,
    WALL_PROFILE_TOP_PROPERTY, WALL_TOP_SLOPED_BODY_HEIGHT_SOURCE,
    WALL_TOP_STEPPED_BODY_HEIGHT_SOURCE, WALL_TOP_STUB_PROPERTY,
};
use super::mesh_beam_ends::{self, BeamMesh, move_ends};
#[cfg(feature = "unstable-research")]
pub use super::mesh_beam_ends::{BeamMeshReading, beam_mesh_reading};
use super::mesh_outlines::{self, Compared};
use super::mesh_volume::{
    BeamQuantities, ColumnQuantities, MESH_LENGTH_REACH, Placed, Prism, all_faces_flat,
    beam_quantities, box_plan_width, closed_mesh_volume, closes, column_quantities,
    mullion_surface_area, partner_ends, partners_the_boxes_missed, prism_along, solids_volume,
};
use super::mesh_wall_arcs;
use super::mesh_wall_ends::{self, WallMesh, WallPrism};
use super::mesh_wall_layers;
use super::mesh_wall_quantities::{
    OpeningBox, WallFrame, WallMeshQuantities, wall_mesh_quantities,
};
use super::mesh_wall_tops;
use super::opening_voids::OpeningCutter;
use super::wall_axes;
use crate::native_saved_mesh::{GraphicsMeshes, Primitive, parts};
use crate::native_wall_cuts::WallCutKind;
use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroUsize;
use std::ops::Range;

/// `BodySource` of a body drawn from the element's saved graphics.
pub const SAVED_MESH_BODY_SOURCE: &str = "saved_graphics_mesh";

/// `BodySource` of a railing written with no body (#1635, RE-509): its saved
/// mesh was not drawn, and its record box, the box around its whole path and
/// height, holds a median 0.1% of Revit's body of it, so it is left out
/// rather than written. [`SAVED_MESH_REFUSAL_PROPERTY`] says why the mesh was
/// not drawn.
pub const RAILING_NO_BODY_SOURCE: &str = "none_railing_record_box_withheld";

/// `BodySource` of a toposolid or a sub-division of one written with no body
/// (RE-524), for the reason a railing is ([`RAILING_NO_BODY_SOURCE`]): on the
/// BIM4LCA terrain files the box around the largest holds 2.5 times Revit's body of
/// it, and the box around a thin sub-division up to 16,000 times.
pub const TOPOSOLID_NO_BODY_SOURCE: &str = "none_toposolid_record_box_withheld";

/// The releases a room takes its body from its saved mesh on (RE-529): those it's measured on.
/// Of a held-out Revit 2021 project's rooms 59 more have Revit's body drawn from their outline
/// than from their mesh, and so do the 2 drawn as their box (#1158).
const MESH_ROOM_REVIT_VERSIONS: std::ops::RangeInclusive<u32> = 2023..=2027;

/// The releases before [`MESH_ROOM_REVIT_VERSIONS`] whose uneven rooms read
/// `Qto_SpaceBaseQuantities.NetVolume` from their saved mesh while keeping the
/// outline body (RE-529): it is the volume of Revit's own room body, to 0.003 %,
/// on Autodesk's `rac_advanced` of 2015 to 2020 and `rac_basic` of 2016 to 2023
/// (RE-615, #1158).
const ROOM_MESH_VOLUME_REVIT_VERSIONS: std::ops::RangeInclusive<u32> = 2015..=2022;

/// The releases a wall takes its shape or its cuts (RE-520, RE-584 to RE-588, RE-593) and its
/// quantities (RE-388, RE-569, RE-596) from its saved mesh on.
const MESH_WALL_REVIT_VERSIONS: std::ops::RangeInclusive<u32> = 2015..=2027;

/// The releases on which a wall's `Length` has to be that of the shape saved for it, too (RE-593).
/// The joins alone gave one of 20 walls of a held-out Revit 2018 project a wrong one.
const LENGTH_NEEDS_MESH_REVIT_VERSIONS: std::ops::RangeInclusive<u32> = 2015..=2023;

/// The releases on which a wall that a floor runs into through its whole thickness
/// and out of its end keeps the body it has (`mesh_wall_ends::cut_through_end`).
/// Revit 2026's export leaves that cut out, where Revit 2024's writes it. 2025 is
/// held with them: no Revit 2025 export measured has such a wall, and a project
/// has to be drawn alike on its 2025, 2026 and 2027 saves
/// (`tools/re/readers_across_saves.py`).
const THROUGH_CUT_LEFT_OUT_REVIT_VERSIONS: std::ops::RangeInclusive<u32> = 2025..=2027;

/// The record property that says where a body's ends come from, on a beam drawn
/// along its line or a wall drawn from its own that Revit cut at its joins, or
/// ran on, elsewhere: [`SAVED_MESH_BODY_SOURCE`] (#1839, RE-520).
pub const BODY_ENDS_SOURCE_PROPERTY: &str = "BodyEndsSource";

/// The record-geometry property that says an element of the Roofs category is
/// written as another entity than `IfcRoof` by its "Export to IFC As" value
/// (#1713: the BIM4LCA timber office's 8 roofs written as `IfcSlab`). It is the
/// element's category kept past the redirect, which the record's schema class
/// (`ProfileRoof` for a footprint roof, RE-76) names for only some roofs.
pub const REDIRECTED_ROOF_PROPERTY: &str = "RedirectedRoof";

/// RE-443: only duct fittings meet the measured native-reference body bound.
const COLLAPSED_RULED_CATEGORY_REFUSAL: &str =
    "collapsed ruled profile outside the measured duct fittings";
/// Why a body with a face that a B-spline draws keeps its box where its mesh isn't closed (RE-311).
const OPEN_SPLINE_MESH_REFUSAL: &str = "a mesh with a B-spline profile doesn't close";

/// How far above its base a wall's saved mesh must start, and below its top,
/// for [`attach_scoped_with_control`] to draw a wall that embeds a curtain
/// wall from it, feet (#1385, RE-340). On the BIM4LCA office as built and at
/// building permit the lowest vertex of such a wall's saved mesh is Revit's
/// lowest point within 0.003 ft on 113 of 113 walls: 14 stand 8.2021 or
/// 9.514 ft above their base, the curtain wall's height, and the other 99 on
/// it to within 0.001 ft.
const EMBED_RAISE_MIN_FEET: f64 = 0.5;

/// The releases whose walls' native records name what embeds in them, and so
/// the releases a wall that embeds a curtain wall is drawn from its saved mesh
/// on (RE-340): the walls' records of 2023 name no embed step, so the rule
/// found none there and the scope's 2023 was never exercised (#1945).
const EMBED_HOST_REVIT_VERSIONS: std::ops::RangeInclusive<u32> = 2024..=2027;

/// What [`attach`] did.
#[derive(Debug, Default, Clone, PartialEq, Eq, serde::Serialize)]
#[non_exhaustive]
pub struct SavedMeshReport {
    /// Elements whose body was the record's bounding box, and the beams
    /// drawn along their line and the columns whose body is another section
    /// than their saved mesh's, which are drawn from it as a box is (#1710,
    /// #2158, section fill).
    pub candidates: usize,
    /// Of those, elements now drawn from their saved mesh.
    pub replaced: usize,
    /// Of those, elements keeping their box because part of their saved
    /// graphics did not decode (RE-224) or is outside the measured category (RE-443).
    pub partial: usize,
    /// Triangles written in all.
    pub triangles: usize,
    /// Walls that embed a curtain wall, drawn as plain or stepped extrusions with nothing
    /// hosted in them (#1385, RE-340).
    pub embed_hosts: usize,
    /// Of those, walls now drawn from their saved mesh, Revit having raised
    /// their base to the top of the curtain wall.
    pub embed_raised: usize,
    /// Of those, walls keeping their body because part of their saved
    /// graphics did not decode (RE-224) or is outside the measured category (RE-443).
    pub embed_partial: usize,
    /// Why the walls' native records were not read, where they were not: no
    /// wall that embeds a curtain wall is then drawn from its mesh.
    pub embed_error: Option<String>,
    /// The elements, by index into the model's entities, whose saved graphics decode cleanly to
    /// no surface and hold no rendered content (RE-557).
    #[serde(skip)]
    pub(crate) draw_nothing: BTreeSet<usize>,
    /// Which copies of a stair that repeats have each of its railings, as their drawings say
    /// (RE-642).
    #[serde(skip)]
    pub(crate) railing_copies: super::multistory_stairs::RailingCopies,
    /// Legacy sketch stairs whose one drawing held several storeys, written once per storey
    /// (#2559).
    pub legacy_stairs_split: usize,
    /// Storey copies those stairs added to the model.
    pub legacy_stair_copies: usize,
    /// Legacy stair railings whose one drawing held several storeys, split by storey (#2559).
    pub legacy_railings_split: usize,
    /// Storey copies those railings added to the model.
    pub legacy_railing_copies: usize,
}

/// Whether some face or branch of `meshes` did not decode (RE-224): on the
/// BIM4LCA office 357 such meshes, none of them Revit's body. Only branches
/// left out for their view semantics leave a mesh whole.
///
/// `strict` counts every diagnostic but a view's component as partial. A file
/// of Revit 2015 to 2022 is read with it (#1158): the nested detail filter,
/// which the pass tolerates too, was measured on 2023 to 2027 alone. The
/// component was measured on both (RE-577).
fn is_partial(meshes: &GraphicsMeshes, strict: bool) -> bool {
    meshes
        .diagnostics
        .iter()
        .any(|diagnostic| leaves_partial(diagnostic, strict))
}

/// Whether a decoder diagnostic leaves its mesh partial (see [`is_partial`]).
fn leaves_partial(diagnostic: &str, strict: bool) -> bool {
    use crate::native_graphics_traversal::{
        NESTED_DETAIL_FILTER_DIAGNOSTIC, VIEW_COMPONENT_DIAGNOSTIC,
    };
    !diagnostic.ends_with(VIEW_COMPONENT_DIAGNOSTIC)
        && (strict || !diagnostic.ends_with(NESTED_DETAIL_FILTER_DIAGNOSTIC))
}

/// The indices of those of `empties`, elements whose saved graphics came back with no surface,
/// that hold no rendered content either (RE-557). The first reading keeps no field that tells a
/// plant or a person of a render library, so these few are read again with the ones that do. An
/// element that isn't read whole here draws something for all that is known, and so do all of
/// them where the reading fails.
fn without_rendered_content(
    rf: &mut crate::RevitFile,
    options: &crate::native_document::Options,
    empties: BTreeMap<u64, usize>,
    strict: bool,
    recovery: Option<SavedMeshRecovery>,
    control: &crate::control::WalkerControl,
) -> anyhow::Result<BTreeSet<usize>> {
    let mut found = BTreeSet::new();
    if empties.is_empty() {
        return Ok(found);
    }
    let options = crate::native_document::Options {
        selected_ids: empties.keys().copied().collect(),
        ..options.clone()
    };
    let pass = crate::native_saved_scene::extract_in_batches_with_recovery(
        rf,
        &options,
        3,
        // Each of these elements is counted already.
        &control.without_progress(),
        recovery,
        crate::native_saved_scene::BatchPass {
            rendered_assets: true,
            site_marking_ids: None,
        },
        |element| {
            let meshes = &element.meshes;
            if meshes.primitives.is_empty()
                && meshes.excluded_rendered_assets == 0
                && !is_partial(meshes, strict)
            {
                found.extend(empties.get(&element.identity.element_id));
            }
            Ok(())
        },
    );
    if let Err(error) = pass {
        let cancelled = control.check().is_err()
            || matches!(
                error.downcast_ref::<crate::Error>(),
                Some(crate::Error::Cancelled)
            );
        if cancelled {
            return Err(error);
        }
        found.clear();
    }
    Ok(found)
}

/// Whether a wall's saved mesh failed to decode in a way that can leave out part
/// of the wall, so nothing is read from it (#1947): any diagnostic
/// [`leaves_partial`] counts but a view-resolved instance, which on every
/// measured wall leaves the wall's own solid whole (#2020), on Revit 2015 to 2022
/// too (RE-593). Bodies, beams and columns keep [`partial_refusal`]'s wider test.
fn wall_mesh_partial(meshes: &GraphicsMeshes) -> bool {
    meshes.diagnostics.iter().any(|diagnostic| {
        leaves_partial(diagnostic, false)
            && !diagnostic
                .ends_with(crate::native_graphics_traversal::VIEW_RESOLVED_INSTANCE_DIAGNOSTIC)
    })
}

/// A decoder diagnostic as [`SAVED_MESH_REFUSAL_PROPERTY`] says it: without the
/// object it names (the text before its first `: `) and with its digits written
/// as `#`, so that two elements with the same fault say it alike.
fn diagnostic_kind(message: &str) -> String {
    let text = message.split_once(": ").map_or(message, |(_, rest)| rest);
    text.chars()
        .map(|c| if c.is_ascii_digit() { '#' } else { c })
        .collect()
}

/// What [`SAVED_MESH_REFUSAL_PROPERTY`] says of a mesh that did not decode
/// whole: [`SAVED_MESH_PARTIAL_PREFIX`] and the distinct kinds of the
/// diagnostics that left it partial, in order, joined by `; `. None where
/// [`is_partial`] is false.
fn partial_refusal(meshes: &GraphicsMeshes, strict: bool) -> Option<String> {
    let kinds: BTreeSet<String> = meshes
        .diagnostics
        .iter()
        .filter(|diagnostic| leaves_partial(diagnostic, strict))
        .map(|diagnostic| diagnostic_kind(diagnostic))
        .collect();
    (!kinds.is_empty()).then(|| {
        format!(
            "{SAVED_MESH_PARTIAL_PREFIX}{}",
            kinds.into_iter().collect::<Vec<_>>().join("; ")
        )
    })
}

/// The `SpaceOutlineSource`s whose plan area is Revit's (docs/rooms.md): a room drawn
/// from its saved mesh for its ceiling alone keeps its own.
const EXACT_SPACE_OUTLINES: [&str; 3] = [
    SPACE_OUTLINE_STORED_SOLID,
    SPACE_OUTLINE_STORED_SOLID_FACES,
    SPACE_OUTLINE_STORED_SOLID_EDGES,
];

/// Why the room at `index` keeps the block its outline draws, `None` where its saved
/// mesh stands for it (RE-529). An outline that is only approximate yields to a
/// closed mesh alone: on the BIM4LCA office at permit an open one lacks the notch of
/// a column that room 2302311's approximate outline has, as Revit's does.
fn room_mesh_refusal(
    model: &IfcModel,
    index: usize,
    meshes: &GraphicsMeshes,
    strict: bool,
) -> Option<String> {
    if let Some(partial) = partial_refusal(meshes, strict) {
        return Some(partial);
    }
    if meshes.primitives.is_empty() {
        return Some(SAVED_MESH_NO_MESH.to_string());
    }
    let Some(IfcEntity::BuildingElement {
        property_set: Some(set),
        ..
    }) = model.entities.get(index)
    else {
        return Some(SAVED_MESH_NO_MESH.to_string());
    };
    let (vertices, triangles) = local_mesh(&meshes.primitives, [0.0; 3], None);
    let stands =
        has_exact_outline(&set.properties) || closed_mesh_volume(&vertices, &triangles).is_some();
    (!stands).then(|| SAVED_MESH_NOT_CLOSED.to_string())
}

/// Whether a space's outline is Revit's own ([`EXACT_SPACE_OUTLINES`]).
fn has_exact_outline(properties: &[Property]) -> bool {
    properties.iter().any(|property| {
        property.name == SPACE_OUTLINE_SOURCE_PROPERTY
            && matches!(&property.value, PropertyValue::Text(source)
                if EXACT_SPACE_OUTLINES.contains(&source.as_str()))
    })
}

/// Whether an element of `ifc_type` with `properties` is drawn as a box that
/// the pass can replace with its saved mesh: its record's box, a beam's box
/// (RE-328), a family instance's box turned to its angle (RE-87) or a curtain
/// mullion's box along its own axes (RE-106, RE-421: 327 mullions of the BIM4LCA
/// timber office at permit, whose Revit solids have mitred ends), each a
/// stand-in for the mesh; and a roof's level block, whose record box holds the
/// reference surface and not the slope or thickness (#1612), whatever entity the
/// roof is exported as: a roof whose "Export to IFC As" says `IfcSlab` is the
/// same element with the same record box and the same mesh, and carries
/// [`REDIRECTED_ROOF_PROPERTY`] (#1713). A resolved
/// outline is the body of any other class (a floor's plan, a ceiling's).
fn is_replaceable_box(ifc_type: &str, properties: &[Property]) -> bool {
    let source = properties
        .iter()
        .find_map(|property| match &property.value {
            PropertyValue::Text(text) if property.name == "BodySource" => Some(text.as_str()),
            _ => None,
        });
    let profile_resolved = properties.iter().any(|property| {
        property.name == "ProfileResolved" && matches!(property.value, PropertyValue::Boolean(true))
    });
    let roof = ifc_type == "IFCROOF"
        || properties.iter().any(|property| {
            property.name == REDIRECTED_ROOF_PROPERTY
                && matches!(property.value, PropertyValue::Boolean(true))
        });
    matches!(
        source,
        Some(
            RECORD_BBOX_BODY_SOURCE
                | BEAM_BOX_BODY_SOURCE
                | INSTANCE_TURNED_BODY_SOURCE
                | INSTANCE_ORIENTED_BODY_SOURCE
        )
    ) && !(profile_resolved && !roof)
}

/// Say on each box body that no pass offered a saved mesh why none did
/// (#1645): `why` follows [`SAVED_MESH_NOT_OFFERED_PREFIX`]. Returns how many
/// elements it said it on.
pub fn note_not_offered(model: &mut IfcModel, why: &str) -> usize {
    let boxed: Vec<usize> = model
        .entities
        .iter()
        .enumerate()
        .filter_map(|(index, entity)| match entity {
            IfcEntity::BuildingElement {
                ifc_type,
                property_set: Some(set),
                ..
            } if is_replaceable_box(ifc_type, &set.properties) => Some(index),
            _ => None,
        })
        .collect();
    for &index in &boxed {
        note_refusal(
            model,
            index,
            format!("{SAVED_MESH_NOT_OFFERED_PREFIX}{why}"),
        );
    }
    boxed.len()
}

/// #1635 (RE-509): take the body off every railing still drawn as its record
/// box, after the saved-mesh pass drew those it could, so that a railing is
/// written as Revit's body or with none. The railing keeps its placement, its
/// storey, its stair and its properties; its `BodySource` becomes
/// [`RAILING_NO_BODY_SOURCE`]. Returns how many railings lost their box.
pub fn withhold_railing_boxes(model: &mut IfcModel) -> usize {
    withhold_boxes(model, RAILING_NO_BODY_SOURCE, |ifc_type, _| {
        ifc_type == "IFCRAILING"
    })
}

/// RE-524: the same for a toposolid or a sub-division of one, whose record box
/// would bury what stands on it ([`TOPOSOLID_NO_BODY_SOURCE`]).
pub fn withhold_toposolid_boxes(rf: &crate::RevitFile, model: &mut IfcModel) -> usize {
    let categories = rf.walked_builtin_categories();
    withhold_boxes(model, TOPOSOLID_NO_BODY_SOURCE, |_, tag| {
        tag.and_then(|tag| tag.parse::<u32>().ok())
            .and_then(|id| categories.get(&id).copied().flatten())
            == Some(crate::partition_element_records::OST_TOPOSOLID)
    })
}

/// Take the body off every element `of` picks, by its entity and its `Tag`, that
/// is still drawn as its record box, its `BodySource` becoming `source`. Returns
/// how many lost their box.
fn withhold_boxes(
    model: &mut IfcModel,
    source: &str,
    of: impl Fn(&str, Option<&str>) -> bool,
) -> usize {
    let mut withheld = 0;
    for entity in &mut model.entities {
        let IfcEntity::BuildingElement {
            ifc_type,
            extrusion,
            solid_shape,
            representation_map_index,
            property_set: Some(set),
            type_guid,
            ..
        } = entity
        else {
            continue;
        };
        if !of(ifc_type, type_guid.as_deref()) || (extrusion.is_none() && solid_shape.is_none()) {
            continue;
        }
        let Some(held) = set
            .properties
            .iter_mut()
            .find(|property| property.name == "BodySource")
        else {
            continue;
        };
        if !matches!(&held.value, PropertyValue::Text(text) if text == RECORD_BBOX_BODY_SOURCE) {
            continue;
        }
        held.value = PropertyValue::Text(source.into());
        *extrusion = None;
        *solid_shape = None;
        *representation_map_index = None;
        // As where a mesh replaces the box: nothing describes an outline.
        for property in &mut set.properties {
            if property.name == "ProfileResolved" {
                property.value = PropertyValue::Boolean(false);
            }
        }
        set.properties.retain(|property| {
            !matches!(
                property.name.as_str(),
                "ProfileSource" | "ProfileVertexCount" | "ProfileVoidCount"
            )
        });
        withheld += 1;
    }
    withheld
}

/// Say on the element at `index` why its box was not replaced by the mesh Revit
/// saved for it (#1645).
fn note_refusal(model: &mut IfcModel, index: usize, reason: String) {
    let Some(IfcEntity::BuildingElement {
        property_set: Some(set),
        ..
    }) = model.entities.get_mut(index)
    else {
        return;
    };
    set.properties
        .retain(|property| property.name != SAVED_MESH_REFUSAL_PROPERTY);
    set.properties.push(Property {
        name: SAVED_MESH_REFUSAL_PROPERTY.into(),
        value: PropertyValue::Text(reason),
    });
}

/// The vertices and triangles of `primitives`, in the frame of an element at
/// `origin` turned `rotation_radians`, feet.
pub(super) fn local_mesh<'a>(
    primitives: impl IntoIterator<Item = &'a Primitive>,
    origin: [f64; 3],
    rotation_radians: Option<f64>,
) -> (Vec<[f64; 3]>, Vec<BrepTriangle>) {
    let (sin, cos) = (-rotation_radians.unwrap_or(0.0)).sin_cos();
    let mut vertices = Vec::new();
    let mut triangles = Vec::new();
    for primitive in primitives {
        let base = vertices.len() as u32;
        vertices.extend(primitive.vertices.iter().map(|p| {
            let (dx, dy) = (p[0] - origin[0], p[1] - origin[1]);
            [dx * cos - dy * sin, dx * sin + dy * cos, p[2] - origin[2]]
        }));
        triangles.extend(
            primitive
                .triangles
                .iter()
                .filter(|t| t.iter().all(|&v| (v as usize) < primitive.vertices.len()))
                .map(|t| BrepTriangle(base + t[0], base + t[1], base + t[2])),
        );
    }
    (vertices, triangles)
}

/// The storey standing at `z` feet, where exactly one does: the building storeys of a model can
/// share an elevation, and then a stair cell there isn't placed on either with certainty.
fn storey_at_elevation(model: &IfcModel, z: f64) -> Option<usize> {
    const ON_STOREY_FEET: f64 = 1e-3;
    let mut found = model
        .building_storeys
        .iter()
        .enumerate()
        .filter(|(_, storey)| (storey.elevation_feet - z).abs() <= ON_STOREY_FEET);
    let (index, _) = found.next()?;
    found.next().is_none().then_some(index)
}

/// One legacy sketch stair's saved drawing split by storey, ready to place (#2559).
struct LegacyStairSplit {
    /// The cell at the element's own placement: the primitives the element itself draws.
    own: Range<usize>,
    /// The other cells, lowest first, each as its own entity after the element.
    copies: Vec<LegacyStairCopy>,
}

/// A copy of a legacy sketch stair, drawn from its own storey cell.
struct LegacyStairCopy {
    /// Its vertices and triangles, in its own frame.
    vertices: Vec<[f64; 3]>,
    triangles: Vec<BrepTriangle>,
    /// Its render-style runs, by its own primitives.
    runs: Option<Vec<super::PartRun>>,
    /// The copy as it will be added: placement, name, GlobalId and property sets, checked
    /// before the element itself was changed.
    prepared: super::multistory_stairs::LegacyCopy,
}

/// Split the legacy sketch stair at `index` by storey, where its drawing says it repeats (#2559).
///
/// `None`, and the element keeps its whole drawing as before, unless all of these hold: it is an
/// `IFCSTAIR` the copy pass can write again; its placed cells are symbol instances that cover
/// every primitive exactly once (`legacy_storey_cells`); the element's own storey is one of the
/// model's; each other cell rises to exactly one other storey above it; and every copy's name,
/// GlobalId, body and render-style runs can be made. The element's placement may sit above or
/// below its storey's Level (a base offset): the element keeps the storey it is mapped to and
/// its copies rise from the element's own location by each cell's relative height.
/// Clean-room: the saved drawing and the public IFC/Revit data.
fn legacy_stair_split(
    model: &IfcModel,
    index: usize,
    element_id: u64,
    meshes: &GraphicsMeshes,
    styles: &BTreeMap<i64, usize>,
    reserved: &[(String, String)],
) -> Option<LegacyStairSplit> {
    let (origin, rotation_radians, storey_index) = match model.entities.get(index)? {
        IfcEntity::BuildingElement {
            ifc_type,
            location_feet: Some(origin),
            rotation_radians,
            storey_index: Some(storey_index),
            ..
        } if ifc_type == "IFCSTAIR" => (*origin, *rotation_radians, *storey_index),
        _ => return None,
    };
    let cells =
        super::multistory_stairs::legacy_storey_cells(&meshes.placed, meshes.primitives.len())?;
    // The element's own storey comes from the pass that placed it on its Level, so its location
    // may be off that Level by a base offset. Each other cell rises by its relative height
    // above the same Level, and must land on exactly one other storey: an elevation no storey or
    // several storeys stand at leaves the whole drawing to the element.
    let base_elevation = model.building_storeys.get(storey_index)?.elevation_feet;
    if !base_elevation.is_finite() {
        return None;
    }
    // The element keeps its own cell's body. A cell that draws no triangle keeps the whole
    // drawing with the element, as before, instead of leaving the element without a body.
    let self_primitives = &meshes.primitives[cells.own.clone()];
    let (_, self_triangles) = local_mesh(self_primitives, origin, rotation_radians);
    if self_triangles.is_empty() {
        return None;
    }
    let mut copies = Vec::with_capacity(cells.copies.len());
    for (offset, cell) in cells.copies.iter().enumerate() {
        let number = offset + 2;
        let shift_feet = cell.origin[2];
        let storey = storey_at_elevation(model, base_elevation + shift_feet)?;
        if storey == storey_index {
            return None;
        }
        let primitives = &meshes.primitives[cell.primitives.clone()];
        let runs = part_material_runs(primitives, styles);
        let shifted = [origin[0], origin[1], origin[2] + shift_feet];
        // As for the element's own body, faces split into regions of other
        // materials are drawn by those regions alone when the body has runs.
        let (vertices, triangles) = match &runs {
            Some(runs) if primitives.iter().any(|face| !face.regions.is_empty()) => {
                let (vertices, triangles) =
                    local_mesh(parts(primitives), shifted, rotation_radians);
                let total: usize = runs.iter().map(|run| run.triangles).sum();
                if triangles.len() != total {
                    return None;
                }
                (vertices, triangles)
            }
            _ => local_mesh(primitives, shifted, rotation_radians),
        };
        if triangles.is_empty() {
            return None;
        }
        let mut prepared = super::multistory_stairs::prepare_legacy_stair(
            model, index, number, shift_feet, storey, element_id, reserved,
        )?;
        // The copy was cloned before the element's own `BodySource` was stamped, so it still
        // says record box: give it the saved graphics source its body is actually drawn from.
        prepared.set_body_source(SAVED_MESH_BODY_SOURCE);
        copies.push(LegacyStairCopy {
            vertices,
            triangles,
            runs,
            prepared,
        });
    }
    Some(LegacyStairSplit {
        own: cells.own,
        copies,
    })
}

/// The own-storey drawing of one legacy sketch stair railing, with the pieces its copies draw
/// (#2559). Taken while the railing's full drawing is still its body; applied once every pass
/// has finished, after the legacy stair it belongs to has been split by storey.
struct LegacyRailingDrawing {
    /// The railing's entity index.
    index: usize,
    /// The stair's ElementId its record names (`BaseRailing.m_stairsId`).
    stair_id: u64,
    /// Where the railing's own cell is placed, feet.
    origin: [f64; 3],
    /// The railing's rotation about the vertical.
    rotation_radians: Option<f64>,
    /// The railing's own storey index.
    storey: usize,
    /// The primitives of the railing's own storey cell.
    own_primitives: Vec<Primitive>,
    /// Each other storey: its rise above the element's placement, feet, and its primitives.
    copies: Vec<(f64, Vec<Primitive>)>,
}

/// One body made from a legacy railing storey cell.
struct LegacyRailingBody {
    vertices: Vec<[f64; 3]>,
    triangles: Vec<BrepTriangle>,
    runs: Option<Vec<super::PartRun>>,
}

/// Make one storey cell's body, in the cell's own frame, from its primitives (#2559).
fn legacy_railing_body(
    primitives: &[Primitive],
    placement: [f64; 3],
    rotation_radians: Option<f64>,
    styles: &BTreeMap<i64, usize>,
) -> Option<LegacyRailingBody> {
    let runs = part_material_runs(primitives, styles);
    // As for the stair's own body, faces split into regions of other materials are drawn by
    // those regions alone when the body has runs.
    let (vertices, triangles) = match &runs {
        Some(runs) if primitives.iter().any(|face| !face.regions.is_empty()) => {
            let (vertices, triangles) = local_mesh(parts(primitives), placement, rotation_radians);
            let total: usize = runs.iter().map(|run| run.triangles).sum();
            if triangles.len() != total {
                return None;
            }
            (vertices, triangles)
        }
        _ => local_mesh(primitives, placement, rotation_radians),
    };
    if triangles.is_empty() {
        return None;
    }
    Some(LegacyRailingBody {
        vertices,
        triangles,
        runs,
    })
}

/// The primitives at `ranges` of a railing drawing, where they are non-empty.
fn legacy_railing_primitives(
    primitives: &[Primitive],
    ranges: &[Range<usize>],
) -> Option<Vec<Primitive>> {
    let mut out = Vec::new();
    for range in ranges {
        let piece = primitives.get(range.clone())?;
        if piece.is_empty() {
            return None;
        }
        out.extend(piece.iter().cloned());
    }
    (!out.is_empty()).then_some(out)
}

/// The one `IFCSTAIR` on `storey` whose ElementId is `stair_id`, where there is exactly one.
fn stair_on_storey(model: &IfcModel, stair_id: u64, storey: usize) -> Option<usize> {
    let tag = stair_id.to_string();
    let mut found = model
        .entities
        .iter()
        .enumerate()
        .filter_map(|(index, entity)| match entity {
            IfcEntity::BuildingElement {
                ifc_type,
                type_guid,
                storey_index,
                ..
            } if ifc_type == "IFCSTAIR"
                && type_guid.as_deref() == Some(tag.as_str())
                && *storey_index == Some(storey) =>
            {
                Some(index)
            }
            _ => None,
        });
    let first = found.next()?;
    found.next().is_none().then_some(first)
}

/// Add `part` to the aggregate of `whole`, making that aggregate where the stair has none yet.
fn aggregate_stair_part(model: &mut IfcModel, whole: usize, part: usize) {
    let aggregate = model.entities.iter_mut().find_map(|entity| match entity {
        IfcEntity::Aggregate {
            whole: aggregate_whole,
            parts,
        } if *aggregate_whole == whole => Some(parts),
        _ => None,
    });
    match aggregate {
        Some(parts) => {
            if !parts.contains(&part) {
                parts.push(part);
            }
        }
        None => model.entities.push(IfcEntity::Aggregate {
            whole,
            parts: vec![part],
        }),
    }
}

/// A body and placement for one copy of a legacy railing, ready to write (#2559).
struct PendingLegacyRailing {
    stair_index: usize,
    body: LegacyRailingBody,
    prepared: super::multistory_stairs::LegacyCopy,
}

/// Split the legacy stair railings in `drawings` by storey and aggregate each storey's railing
/// under that storey's `IFCSTAIR` (#2559).
///
/// A railing is only split when the legacy stair its record names was split by storey, the
/// railing's own storey has exactly one such stair, and every other height lands on exactly one
/// other storey with its own such stair, a body, and a free GlobalId. Otherwise the railing
/// keeps its whole drawing and stays a plain element of its storey, as before.
fn split_legacy_railings(
    model: &mut IfcModel,
    styles: &BTreeMap<i64, usize>,
    drawings: Vec<LegacyRailingDrawing>,
    split_stairs: &BTreeSet<u64>,
    report: &mut SavedMeshReport,
) {
    // Names and GlobalIds of the railing copies already written in this pass, so no two share
    // one.
    let mut reserved: Vec<(String, String)> = Vec::new();
    for drawing in drawings {
        if !split_stairs.contains(&drawing.stair_id) {
            continue;
        }
        let Some(own_body) = legacy_railing_body(
            &drawing.own_primitives,
            drawing.origin,
            drawing.rotation_radians,
            styles,
        ) else {
            continue;
        };
        let Some(base_elevation) = model
            .building_storeys
            .get(drawing.storey)
            .map(|storey| storey.elevation_feet)
            .filter(|elevation| elevation.is_finite())
        else {
            continue;
        };
        let Some(own_stair) = stair_on_storey(model, drawing.stair_id, drawing.storey) else {
            continue;
        };
        let mut plan: Vec<PendingLegacyRailing> = Vec::new();
        let mut storeys = BTreeSet::new();
        let mut reliable = true;
        for (offset, (shift, primitives)) in drawing.copies.iter().enumerate() {
            let number = offset + 2;
            let Some(storey) = storey_at_elevation(model, base_elevation + shift) else {
                reliable = false;
                break;
            };
            if storey == drawing.storey || !storeys.insert(storey) {
                reliable = false;
                break;
            }
            let Some(stair_index) = stair_on_storey(model, drawing.stair_id, storey) else {
                reliable = false;
                break;
            };
            let shifted = [
                drawing.origin[0],
                drawing.origin[1],
                drawing.origin[2] + shift,
            ];
            let Some(body) =
                legacy_railing_body(primitives, shifted, drawing.rotation_radians, styles)
            else {
                reliable = false;
                break;
            };
            let Some(mut prepared) = super::multistory_stairs::prepare_legacy_railing(
                model,
                drawing.index,
                number,
                *shift,
                storey,
                drawing.stair_id,
                &reserved,
            ) else {
                reliable = false;
                break;
            };
            prepared.set_body_source(SAVED_MESH_BODY_SOURCE);
            plan.push(PendingLegacyRailing {
                stair_index,
                body,
                prepared,
            });
        }
        if !reliable || plan.is_empty() {
            continue;
        }
        // Every check that could refuse a part of this railing has passed; only now change the
        // original, so a refused copy cannot leave it with half a drawing.
        let original_triangles = match model.entities.get(drawing.index) {
            Some(IfcEntity::BuildingElement {
                solid_shape: Some(SolidShape::TriangulatedFaceSet { triangles, .. }),
                ..
            }) => triangles.len(),
            _ => 0,
        };
        let Some(IfcEntity::BuildingElement { solid_shape, .. }) =
            model.entities.get_mut(drawing.index)
        else {
            continue;
        };
        *solid_shape = Some(SolidShape::TriangulatedFaceSet {
            vertices_feet: own_body.vertices,
            triangles: own_body.triangles.clone(),
        });
        report.legacy_railings_split += 1;
        report.triangles =
            report.triangles.saturating_sub(original_triangles) + own_body.triangles.len();
        model.part_materials.remove(&drawing.index);
        if let Some(runs) = own_body.runs {
            model.part_materials.insert(drawing.index, runs);
        }
        aggregate_stair_part(model, own_stair, drawing.index);
        for copy in plan {
            let name = copy.prepared.name().to_string();
            let global_id = copy.prepared.global_id().to_string();
            let copy_index = super::multistory_stairs::write_legacy_stair(model, copy.prepared);
            if let Some(IfcEntity::BuildingElement { solid_shape, .. }) =
                model.entities.get_mut(copy_index)
            {
                *solid_shape = Some(SolidShape::TriangulatedFaceSet {
                    vertices_feet: copy.body.vertices,
                    triangles: copy.body.triangles.clone(),
                });
            }
            report.legacy_railing_copies += 1;
            report.triangles += copy.body.triangles.len();
            if let Some(runs) = copy.body.runs {
                model.part_materials.insert(copy_index, runs);
            }
            aggregate_stair_part(model, copy.stair_index, copy_index);
            reserved.push((name, global_id));
        }
    }
}

/// What the Saved mesh pass reads beside the elements' ordinary graphics. The
/// default is what the export does. Available with `unstable-research` on
/// [`crate::ifc::ExportOptions`] and
/// [`attach_scoped_with_limits_recovery_fidelity_and_control`].
#[cfg(feature = "unstable-research")]
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct SavedMeshFidelity {
    /// Read again, at detail 3 with the rendered-asset reading on
    /// ([`crate::native_graphics_traversal::select_rendered_assets_with_resolver_at_detail`]),
    /// the Planting and Entourage elements whose detail-3 graphics draw
    /// nothing and decoded whole: a tree's, a shrub's or a person's display
    /// mesh sits beside its `GImposter` in a filter RE-300 sets aside as a
    /// light source's. A body the ordinary pass draws is never read again.
    /// On by default since RE-628, which held it to Revit's exports;
    /// `RVT_RESEARCH_RENDERED_ASSETS=0` turns it off.
    pub rendered_content: bool,
}

#[cfg(feature = "unstable-research")]
impl Default for SavedMeshFidelity {
    fn default() -> Self {
        Self {
            rendered_content: true,
        }
    }
}

#[cfg(feature = "unstable-research")]
impl SavedMeshFidelity {
    /// The settings a viewer asks for: [`Self::rendered_content`].
    #[must_use]
    pub fn viewer() -> Self {
        Self {
            rendered_content: true,
        }
    }
}

/// Each material's index in the model's materials, by its ElementId, where the
/// model holds a material of that name whose colour it read (#2112), as the glTF
/// writer takes a type's one material only where its colour was read.
fn part_style_materials(rf: &mut crate::RevitFile, model: &IfcModel) -> BTreeMap<i64, usize> {
    let Some(release) = model.global_ids.revit_version else {
        return BTreeMap::new();
    };
    let Ok(records) = crate::elem_table::parse_records(rf) else {
        return BTreeMap::new();
    };
    let declared = crate::elem_table::declared_ids(&records);
    // The 2024-onward layouts the frame scan reads are not those of the releases before:
    // there a render style is a 32-bit material record (RE-546).
    let names = if release < 2024 {
        crate::partition_materials::scan_materials_32(rf, release, &declared).1
    } else {
        let Ok(names) = crate::partition_materials::scan_material_names(rf, release, &declared)
        else {
            return BTreeMap::new();
        };
        names
    };
    let by_name: BTreeMap<&str, usize> = model
        .materials
        .iter()
        .enumerate()
        .filter(|(_, m)| m.color_packed.is_some())
        .map(|(index, m)| (m.name.as_str(), index))
        .collect();
    names
        .iter()
        .filter_map(|(id, name)| Some((i64::from(*id), *by_name.get(name.as_str())?)))
        .collect()
}

/// The runs of a body's triangles part by part, as [`local_mesh`] lays out its
/// [`parts`], each part's run naming the material its face's render style names
/// (RE-555, RE-589). Parts beside each other of one material are one run. `None` where no part
/// names one, and the body keeps one material.
///
/// A face can name a material that the element isn't made of; [`super::body_styles::settle`]
/// sees to that when the element's materials are known.
fn part_material_runs(
    primitives: &[Primitive],
    styles: &BTreeMap<i64, usize>,
) -> Option<Vec<super::PartRun>> {
    let mut runs: Vec<super::PartRun> = Vec::new();
    for primitive in parts(primitives) {
        let triangles = primitive
            .triangles
            .iter()
            .filter(|t| t.iter().all(|&v| (v as usize) < primitive.vertices.len()))
            .count();
        let material_index = styles.get(&primitive.render_style_id).copied();
        match runs.last_mut() {
            _ if triangles == 0 => {}
            Some(last) if last.material_index == material_index => last.triangles += triangles,
            _ => runs.push(super::PartRun {
                triangles,
                material_index,
            }),
        }
    }
    runs.iter()
        .any(|run| run.material_index.is_some())
        .then_some(runs)
}

/// Which bounding-box bodies [`attach_scoped_with_control`] replaces.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum SavedMeshScope {
    /// Every element drawn as its record's box: the default on Revit 2015 to
    /// 2027 ([`default_scope`]).
    All,
    /// Doors and windows only, which `rvt-ifc` and `rvt-gltf` drew by default
    /// before #1191. No switch selects it now; a caller of the library asks
    /// for it with [`attach_scoped_with_control`].
    DoorsAndWindows,
}

impl SavedMeshScope {
    fn includes(self, ifc_type: &str) -> bool {
        match self {
            Self::All => true,
            Self::DoorsAndWindows => matches!(ifc_type, "IFCDOOR" | "IFCWINDOW"),
        }
    }
}

/// The bodies drawn from saved graphics by default, by `rvt-ifc`, `rvt-gltf`,
/// the Python package and the viewer alike: every boxed element on Revit 2015
/// to 2027, the releases whose saved graphics are read, and none on any
/// other release. Until 0.30.0 it was 2023 to 2027 (#1158).
pub fn default_scope(rf: &mut crate::RevitFile) -> Option<SavedMeshScope> {
    let release = rf.basic_file_info().ok()?.version;
    crate::native_document::NATIVE_RELEASES
        .contains(&release)
        .then_some(SavedMeshScope::All)
}

#[cfg(not(feature = "unstable-research"))]
use crate::native_saved_mesh::recovery::SavedMeshRecovery;
#[cfg(feature = "unstable-research")]
pub use crate::native_saved_mesh::recovery::SavedMeshRecovery;

/// Resource limits for reading Saved graphics when attaching meshes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SavedMeshLimits {
    max_graph_values: NonZeroUsize,
}

impl Default for SavedMeshLimits {
    fn default() -> Self {
        Self {
            max_graph_values: NonZeroUsize::new(crate::native_saved_scene::GRAPH_VALUES).unwrap(),
        }
    }
}

impl SavedMeshLimits {
    /// Set the maximum number of field values read from one Saved graphics
    /// graph. A graph beyond the limit remains unavailable to the attach pass.
    /// The object, depth, and file budgets do not depend on this setting.
    pub fn with_max_graph_values(mut self, maximum: NonZeroUsize) -> Self {
        self.max_graph_values = maximum;
        self
    }
}

/// Replace each bounding-box body with the element's saved mesh, where the
/// file holds one and all of it decodes.
pub fn attach(rf: &mut crate::RevitFile, model: &mut IfcModel) -> anyhow::Result<SavedMeshReport> {
    attach_with_control(rf, model, &crate::control::WalkerControl::default())
}

/// Same as [`attach`], reading the saved graphics through
/// `research::native_saved_scene::extract_at_detail_with_control`.
pub fn attach_with_control(
    rf: &mut crate::RevitFile,
    model: &mut IfcModel,
    control: &crate::control::WalkerControl,
) -> anyhow::Result<SavedMeshReport> {
    attach_scoped_with_control(rf, model, SavedMeshScope::All, control)
}

/// Same as [`attach_with_control`], for the bodies `scope` names only, and
/// for the walls that embed a curtain wall whatever the scope (see the
/// module).
pub fn attach_scoped_with_control(
    rf: &mut crate::RevitFile,
    model: &mut IfcModel,
    scope: SavedMeshScope,
    control: &crate::control::WalkerControl,
) -> anyhow::Result<SavedMeshReport> {
    attach_scoped_with_limits_and_control(rf, model, scope, SavedMeshLimits::default(), control)
}

/// Same as [`attach_scoped_with_control`], with a caller-supplied Saved
/// graphics resource limit. A graph that does not fit keeps the normal
/// per-element Saved refusal and fallback.
pub fn attach_scoped_with_limits_and_control(
    rf: &mut crate::RevitFile,
    model: &mut IfcModel,
    scope: SavedMeshScope,
    limits: SavedMeshLimits,
    control: &crate::control::WalkerControl,
) -> anyhow::Result<SavedMeshReport> {
    attach_impl(
        rf,
        model,
        scope,
        limits,
        None,
        AttachSwitches::default(),
        control,
    )
}

/// The export's attach ([`crate::ifc::run_export_with_limits_and_control`]):
/// [`attach_scoped_with_limits_and_control`] with the rendered-content pass on
/// where its options ask for it.
pub(crate) fn attach_for_export(
    rf: &mut crate::RevitFile,
    model: &mut IfcModel,
    scope: SavedMeshScope,
    limits: SavedMeshLimits,
    switches: AttachSwitches<'_>,
    control: &crate::control::WalkerControl,
) -> anyhow::Result<SavedMeshReport> {
    attach_impl(rf, model, scope, limits, None, switches, control)
}

/// Attach Saved meshes with an explicit experimental recovery policy.
/// Available with `unstable-research`. The policy overrides the five Hermite
/// trim and shared-edge environment switches, `RVT_AGREEING_STRIP_PLAN`,
/// and `RVT_RESEARCH_PLANAR_CORNER` on the threads doing the meshing.
/// An explicit request enables the strip planner through
/// [`SavedMeshRecovery::SharedBoundaryWithAgreeingStrip`].
/// Graph limits, cancellation, progress reporting, and other meshing controls
/// work as in [`attach_scoped_with_limits_and_control`].
#[cfg(feature = "unstable-research")]
pub fn attach_scoped_with_limits_recovery_and_control(
    rf: &mut crate::RevitFile,
    model: &mut IfcModel,
    scope: SavedMeshScope,
    limits: SavedMeshLimits,
    recovery: SavedMeshRecovery,
    control: &crate::control::WalkerControl,
) -> anyhow::Result<SavedMeshReport> {
    attach_impl(
        rf,
        model,
        scope,
        limits,
        Some(recovery),
        AttachSwitches::default(),
        control,
    )
}

/// [`attach_scoped_with_limits_recovery_and_control`] with the switches of
/// [`SavedMeshFidelity`] as well: the one entry point that takes both, with
/// the caller's limits and control. Available with `unstable-research`.
#[cfg(feature = "unstable-research")]
pub fn attach_scoped_with_limits_recovery_fidelity_and_control(
    rf: &mut crate::RevitFile,
    model: &mut IfcModel,
    scope: SavedMeshScope,
    limits: SavedMeshLimits,
    recovery: SavedMeshRecovery,
    fidelity: &SavedMeshFidelity,
    control: &crate::control::WalkerControl,
) -> anyhow::Result<SavedMeshReport> {
    attach_impl(
        rf,
        model,
        scope,
        limits,
        Some(recovery),
        AttachSwitches {
            rendered_content: fidelity.rendered_content,
            ..AttachSwitches::default()
        },
        control,
    )
}

/// The two passes a Saved-meshes attach can carry beside the ordinary one: the
/// rendered-asset reading (RE-628) and the site model lines (#2424). And the railings to read
/// one storey of, with how much higher each copy of their stair stands (RE-642).
#[derive(Clone, Copy)]
pub(crate) struct AttachSwitches<'a> {
    pub(crate) rendered_content: bool,
    pub(crate) site_lines: bool,
    pub(crate) railings: &'a super::multistory_stairs::RailingShifts,
}

impl Default for AttachSwitches<'_> {
    fn default() -> Self {
        static NONE: super::multistory_stairs::RailingShifts = BTreeMap::new();
        Self {
            rendered_content: true,
            site_lines: false,
            railings: &NONE,
        }
    }
}

fn attach_impl(
    rf: &mut crate::RevitFile,
    model: &mut IfcModel,
    scope: SavedMeshScope,
    limits: SavedMeshLimits,
    recovery: Option<SavedMeshRecovery>,
    switches: AttachSwitches<'_>,
    control: &crate::control::WalkerControl,
) -> anyhow::Result<SavedMeshReport> {
    let AttachSwitches {
        rendered_content,
        site_lines,
        railings,
    } = switches;
    let rendered_content =
        rendered_content && crate::native_saved_mesh::recovery::rendered_assets_enabled();
    let mut report = SavedMeshReport::default();
    // #1158: `SavedMeshScope::All` (`rvt-ifc --saved-meshes`) names every
    // release. The native reader is measured on 2015 to 2027 (RE-342); on a
    // file of 2015 to 2022 every diagnostic but one makes a mesh partial,
    // because the others the pass tolerates were measured on 2023 to 2027
    // alone (RE-577).
    let release = rf.layout_release()?;
    let strict = release < 2023;
    // Read the source record's category, never the possibly overridden IFC class.
    // An attach without a production walk cannot qualify a collapsed body.
    let categories = rf.walked_builtin_categories();

    let mut by_id: BTreeMap<u64, Vec<usize>> = BTreeMap::new();
    // A stair or curtain wall is drawn by its parts; its own saved graphics
    // would draw it twice. A ramp is not: its body is drawn on the ramp here,
    // and a container ramp's moves to its flight afterwards (#2007), beside the
    // railings that are its other parts (#1988).
    let wholes: BTreeSet<usize> = model
        .entities
        .iter()
        .filter_map(|entity| match entity {
            IfcEntity::Aggregate { whole, .. } => Some(*whole),
            _ => None,
        })
        .filter(|&whole| {
            !matches!(
                model.entities.get(whole),
                Some(IfcEntity::BuildingElement { ifc_type, .. }) if ifc_type == "IFCRAMP"
            )
        })
        .collect();
    // #1645: why each box that keeps its box does; a box the pass does not take
    // as a candidate says so before it looks at any saved graphics.
    let mut refusals: Vec<(usize, String)> = Vec::new();
    for (index, entity) in model.entities.iter().enumerate() {
        let IfcEntity::BuildingElement {
            ifc_type,
            type_guid,
            property_set: Some(set),
            location_feet,
            ..
        } = entity
        else {
            continue;
        };
        // On Snowdon Towers Electrical 116 of 130 receptacles, outlets, conduit
        // elbows and pendants drawn as a turned box have a whole saved mesh.
        if !is_replaceable_box(ifc_type, &set.properties) {
            continue;
        }
        let id = type_guid.as_deref().and_then(|tag| tag.parse::<u64>().ok());
        let room = set.properties.iter().any(|property| {
            property.name == SPACE_KIND_PROPERTY
                && !matches!(&property.value, PropertyValue::Text(kind) if kind == SPACE_KIND_FAMILY_INSTANCE)
        });
        let not_taken = if wholes.contains(&index) {
            Some("whole_drawn_by_its_parts")
        } else if room && !MESH_ROOM_REVIT_VERSIONS.contains(&release) {
            Some("room_mesh_not_measured")
        } else if location_feet.is_none() {
            Some("no_location")
        } else if id.is_none() {
            Some("no_element_id")
        } else if !scope.includes(ifc_type) {
            Some("class_not_in_scope")
        } else {
            None
        };
        match (id, not_taken) {
            (Some(id), None) => {
                report.candidates += 1;
                by_id.entry(id).or_default().push(index);
            }
            (_, Some(why)) => {
                refusals.push((index, format!("{SAVED_MESH_NOT_CANDIDATE_PREFIX}{why}")));
            }
            (None, None) => {}
        }
    }
    // RE-388: the walls whose quantities their saved mesh gives, whether or not
    // the wall's own body is drawn from it.
    let mut walls: BTreeMap<u64, Vec<usize>> = BTreeMap::new();
    for (index, entity) in model.entities.iter().enumerate() {
        if wholes.contains(&index) {
            continue;
        }
        let IfcEntity::BuildingElement {
            ifc_type,
            type_guid: Some(tag),
            ..
        } = entity
        else {
            continue;
        };
        if !entity.is_drawn_as_wall() || !scope.includes(ifc_type) {
            continue;
        }
        if let Ok(id) = tag.parse::<u64>() {
            walls.entry(id).or_default().push(index);
        }
    }
    // RE-529: the rooms under a ceiling that steps or slopes, which their outline
    // draws straight up to its highest point, and those whose outline is approximate.
    let release = rf.basic_file_info().map_or(0, |info| info.version);
    let uneven = rf
        .uneven_rooms()
        .filter(|_| {
            MESH_ROOM_REVIT_VERSIONS.contains(&release)
                || ROOM_MESH_VOLUME_REVIT_VERSIONS.contains(&release)
        })
        .unwrap_or_default();
    let mut rooms: BTreeMap<u64, Vec<usize>> = BTreeMap::new();
    for (index, entity) in model.entities.iter().enumerate() {
        let IfcEntity::BuildingElement {
            ifc_type,
            type_guid: Some(tag),
            location_feet: Some(_),
            property_set: Some(set),
            ..
        } = entity
        else {
            continue;
        };
        if ifc_type != "IFCSPACE"
            || wholes.contains(&index)
            || !scope.includes(ifc_type)
            || is_replaceable_box(ifc_type, &set.properties)
        {
            continue;
        }
        if let Some(id) = tag.parse::<u32>().ok().filter(|id| uneven.contains(id)) {
            rooms.entry(u64::from(id)).or_default().push(index);
        }
    }
    // RE-423: the beams drawn along their location line, whose base quantities
    // their saved mesh gives, whether or not the beam's own body is drawn from
    // it: that body is the extrusion of a resolved section and stays so, as a
    // wall's does. A framing element written as `IfcMember` is one (#2283).
    let framing_members = model.framing_members.clone();
    let mut beam_lines: BTreeMap<u64, Vec<usize>> = BTreeMap::new();
    for (index, entity) in model.entities.iter().enumerate() {
        if wholes.contains(&index) {
            continue;
        }
        let IfcEntity::BuildingElement {
            ifc_type,
            type_guid: Some(tag),
            property_set: Some(set),
            ..
        } = entity
        else {
            continue;
        };
        let along_its_line = set.properties.iter().any(|property| {
            property.name == "BodySource"
                && matches!(&property.value, PropertyValue::Text(text) if text == BEAM_AXIS_BODY_SOURCE)
        });
        if framing_quantity_set(ifc_type, Some(tag.as_str()), &framing_members).is_none()
            || !along_its_line
            || !scope.includes(ifc_type)
        {
            continue;
        }
        if let Ok(id) = tag.parse::<u64>() {
            beam_lines.entry(id).or_default().push(index);
        }
    }
    // RE-425: the columns whose body is the rectangle their type's section gives
    // over the record's height (a resolved profile, which the pass leaves alone:
    // `is_replaceable_box`), whose base quantities their saved mesh gives all the
    // same. That body is Revit's own form for a plain section and stays so, as a
    // beam's does, unless the mesh shows another section (#1710).
    let mut column_rectangles: BTreeMap<u64, Vec<usize>> = BTreeMap::new();
    // RE-609: the floors and ceilings drawn from their sketch, which their saved mesh is held
    // against. One that another element cuts stays as it is: its mesh has the hole and its
    // outline doesn't. A hole of its own sketch is in the outline.
    let mut outlines: BTreeMap<u64, Vec<usize>> = BTreeMap::new();
    let mut reshaped: BTreeMap<usize, mesh_outlines::SavedShape> = BTreeMap::new();
    let mut open_floors: BTreeSet<usize> = BTreeSet::new();
    // The floors whose sketch isn't read, which take their area from their saved mesh. A
    // foundation slab is a `Floor` of another category, and has no area either way.
    let mut unread_floors: BTreeMap<u64, Vec<usize>> = BTreeMap::new();
    let mut floor_shapes: Vec<(usize, mesh_outlines::SavedShape)> = Vec::new();
    let cut: BTreeSet<usize> = model
        .entities
        .iter()
        .filter_map(|entity| match entity {
            IfcEntity::BuildingElement {
                host_element_index: Some(host),
                ..
            }
            | IfcEntity::HostedCutOpening { host, .. } => Some(*host),
            _ => None,
        })
        .collect();
    for (index, entity) in model.entities.iter().enumerate() {
        if wholes.contains(&index) {
            continue;
        }
        let IfcEntity::BuildingElement {
            ifc_type,
            type_guid: Some(tag),
            property_set: Some(set),
            ..
        } = entity
        else {
            continue;
        };
        let boxed = set.properties.iter().any(|property| {
            property.name == "BodySource"
                && matches!(&property.value, PropertyValue::Text(source) if source == RECORD_BBOX_BODY_SOURCE)
        });
        let resolved = set.properties.iter().any(|property| {
            property.name == "ProfileResolved"
                && matches!(property.value, PropertyValue::Boolean(true))
        });
        if !boxed || !scope.includes(ifc_type) {
            continue;
        }
        let Ok(id) = tag.parse::<u64>() else {
            continue;
        };
        let uncut = !cut.contains(&index);
        let category = u32::try_from(id).ok().and_then(|id| categories.get(&id));
        let floor = category == Some(&Some(crate::partition_element_records::OST_FLOORS));
        let drawn = match ifc_type.to_ascii_uppercase().as_str() {
            "IFCCOLUMN" if resolved => &mut column_rectangles,
            "IFCSLAB" | "IFCCOVERING" if resolved && uncut => &mut outlines,
            "IFCSLAB" if !resolved && uncut && floor => &mut unread_floors,
            _ => continue,
        };
        drawn.entry(id).or_default().push(index);
    }
    // #1209: the ceilings with no `GrossArea`, which their saved mesh's face
    // gives where it is one piece, and the family instances Revit writes as
    // coverings (`ROOFING` units), which it gives where the mesh is one part.
    let ceilings = coverings_without_area(model, &wholes, scope, "Ceiling");
    let instances = coverings_without_area(model, &wholes, scope, "FamilyInstance");
    let hosts = match embed_hosts(rf, model, &by_id) {
        Ok(hosts) => hosts,
        Err(error) => {
            report.embed_error = Some(error);
            BTreeMap::new()
        }
    };
    report.embed_hosts = hosts.len();
    if by_id.is_empty()
        && hosts.is_empty()
        && walls.is_empty()
        && rooms.is_empty()
        && beam_lines.is_empty()
        && column_rectangles.is_empty()
        && outlines.is_empty()
        && ceilings.is_empty()
        && instances.is_empty()
    {
        for (index, reason) in refusals {
            note_refusal(model, index, reason);
        }
        return Ok(report);
    }
    let mut options = crate::native_document::Options {
        selected_ids: by_id
            .keys()
            .chain(hosts.keys())
            .chain(walls.keys())
            .chain(rooms.keys())
            .chain(beam_lines.keys())
            .chain(column_rectangles.keys())
            .chain(outlines.keys())
            .chain(ceilings.keys())
            .chain(instances.keys())
            .copied()
            .collect::<BTreeSet<_>>(),
        max_graph_values: limits.max_graph_values.get(),
        max_graph_objects: 1_000_000,
        value_source: Some("saved_graphics"),
        ..Default::default()
    };
    // #1158: the scope names the bodies; the reader gate names the releases
    // it is measured on. `All` is measured on every native release
    // (`NATIVE_RELEASES`, 2015 to 2027).
    if scope == SavedMeshScope::All {
        options.releases = crate::native_document::NATIVE_RELEASES;
    }
    // RE-387: the volume of each body drawn from a mesh of flat faces.
    let mut volumes: Vec<(usize, f64)> = Vec::new();
    // RE-418, RE-404: each curtain mullion's mesh read as a prism along its own axis.
    let mut members: Vec<MemberMesh> = Vec::new();
    // RE-418: the axis each curtain mullion runs along, by ElementId, in the model's frame.
    let mullion_axes = rf.mullion_axes();
    // RE-404: the end faces each curtain mullion's solid keeps, by ElementId.
    let kept_ends = rf.mullion_kept_ends();
    // RE-423: what each beam's mesh gives of its base quantities.
    let mut beams: Vec<(usize, BeamQuantities)> = Vec::new();
    // #1839: how far each beam drawn along its line has to move its ends to be
    // the beam its mesh shows, cut where it joins other elements.
    let mut beam_ends: Vec<(usize, [f64; 2])> = Vec::new();
    // RE-424: what each column's mesh gives of its base quantities.
    let mut columns: Vec<(usize, ColumnQuantities)> = Vec::new();
    // RE-416: the volume of each column's mesh, whatever its faces.
    let mut column_volumes: Vec<(usize, f64)> = Vec::new();
    let mut uneven_columns: Vec<usize> = Vec::new();
    // #1801: the height of each column's mesh, whatever its faces.
    let mut column_heights: Vec<(usize, f64)> = Vec::new();
    // RE-388: what the mesh of each wall gives of its quantities.
    let mut wall_quantities: Vec<(usize, WallMeshQuantities, Option<usize>)> = Vec::new();
    // RE-520: where the mesh of each one-layer wall stands it, and the walls an
    // opening is written in.
    let mut wall_stands: Vec<(usize, WallPrism)> = Vec::new();
    // RE-587: the plan of each curved wall of one layer between its mesh's ends.
    let mut wall_arcs: Vec<(usize, Vec<super::body_geometry::Point2>)> = Vec::new();
    // RE-585: the walls of several layers whose top one plane cuts.
    let mut wall_tops: Vec<(usize, SolidShape)> = Vec::new();
    // RE-588: the walls of several layers that take the cuts of their mesh.
    let mut wall_layers: Vec<(usize, SolidShape)> = Vec::new();
    // RE-522: the walls that give way to a column, which are cut there once this is done.
    let wall_columns = rf.wall_columns().unwrap_or_default();
    // RE-606: each wall's location line, and how far along it its mesh goes.
    let wall_courses = wall_axes::courses(model);
    let mut wall_reaches: BTreeMap<usize, WallReach> = BTreeMap::new();
    let mut wall_plans: BTreeMap<usize, wall_axes::Plan> = BTreeMap::new();
    // RE-593: where each wall stands, to see which of a wall's ends stop at another one.
    let wall_places = super::wall_columns::wall_places(model);
    // RE-584: every opening written in a wall, to see that its mesh has them already.
    let openings = OpeningCutter::new(model);
    // The height of the box of each wall drawn from its mesh, which its
    // quantities are still held to.
    let mut box_heights: BTreeMap<usize, f64> = BTreeMap::new();
    let layer_counts = rf
        .wall_layer_counts()
        .filter(|_| MESH_WALL_REVIT_VERSIONS.contains(&release))
        .unwrap_or_default();
    // RE-554: the one-layer walls that hold curtain walls alone and lack the opening of
    // one of them, and those that only doors and windows of other walls cut (RE-572).
    // Their mesh has every cut, so where it becomes the wall's body the openings written
    // for the others go.
    let cuts_left_out = rf.walls_with_cuts_left_out().unwrap_or_default();
    let mut openings_in_mesh: BTreeSet<usize> = BTreeSet::new();
    let through_left_out = THROUGH_CUT_LEFT_OUT_REVIT_VERSIONS.contains(&release);
    // #1046: what a wall's mesh needs besides itself to be read as a vertical
    // prism less the openings rvt-rs cuts in it, the wall's own axes and the
    // boxes of those openings, and whether its base is joined to a roof, floor
    // or footing, which takes the areas away.
    let wall_openings = wall_frame_and_openings(model);
    let wall_ids: BTreeSet<u64> = walls.keys().copied().collect();
    let no_base_join =
        crate::native_wall_cuts::walls_with_no_base_join(rf, &wall_ids).unwrap_or_default();
    // RE-396: the width of each curtain panel drawn from a mesh that is a vertical box.
    let mut plate_widths: Vec<(usize, f64)> = Vec::new();
    // #1209: the area of each covering's one-piece saved face.
    let mut covering_areas: Vec<(usize, f64)> = Vec::new();
    // #1645: the candidates the scene held graphics for.
    let mut seen: BTreeSet<u64> = BTreeSet::new();
    // #2112: each saved part's render style is a material's ElementId; its
    // transparency is that material's, as the model read it by name.
    let style_materials = part_style_materials(rf, model);
    let mut part_runs: Vec<(usize, Vec<super::PartRun>)> = Vec::new();
    // #2559: the legacy sketch stairs whose own drawing holds several storeys, by the entity
    // index of the element and its ElementId, with the copies each stands for. Written after
    // the pass, once the element is final.
    let mut legacy_copies: Vec<LegacyStairCopy> = Vec::new();
    // #2559: a legacy sketch stair's railings draw every storey the stair repeats on in one
    // element too, and their raw `BaseRailing.m_stairsId` names that stair. The sketch stair is
    // not carried by product parts, so read the link here from the same raw record the parts
    // path uses. A railing whose record names one of its stair's components is not aggregated.
    let railing_ids: BTreeSet<u64> = by_id
        .iter()
        .filter_map(|(id, indices)| {
            indices
                .iter()
                .any(|index| {
                    matches!(
                        model.entities.get(*index),
                        Some(IfcEntity::BuildingElement { ifc_type, .. })
                            if ifc_type == "IFCRAILING"
                    )
                })
                .then_some(*id)
        })
        .collect();
    let railing_stairs: BTreeMap<u64, u64> = if railing_ids.is_empty()
        || !crate::native_stairs::LEGACY_RAILING_STAIR_REVIT_VERSIONS.contains(&release)
    {
        BTreeMap::new()
    } else {
        // Only the raw `BaseRailing.m_stairsId` link is read; a refusal leaves the whole
        // drawing with its own storey, as before.
        crate::native_stairs::legacy_railing_stairs(rf, &railing_ids).unwrap_or_default()
    };
    // Legacy railings whose own storey cell was read, each to be split after the pass.
    let mut legacy_railings: Vec<LegacyRailingDrawing> = Vec::new();
    // ElementIds of the legacy stairs this pass split by storey; only their railings split.
    let mut legacy_stair_ids: BTreeSet<u64> = BTreeSet::new();
    // The Planting and Entourage candidates (rendered content: trees, shrubs,
    // people) whose detail-3 graphics draw nothing and decoded whole, read
    // again with the rendered-asset reading on (RE-628): their display mesh
    // sits beside a `GImposter`, which the ordinary reading skips as a light
    // source's (RE-300). A partial one keeps its own refusal (a graph
    // budget's, say).
    let rendered_retry = std::cell::RefCell::new(BTreeSet::<u64>::new());
    // RE-557: the elements whose saved graphics came back with no surface, by ElementId.
    let mut empties: BTreeMap<u64, usize> = BTreeMap::new();
    // #2424: the site model lines of OST_SITE elements, kept only when the
    // export asks for its FootPrint representation.
    let site_marking_ids: BTreeSet<u64> = if site_lines {
        by_id
            .keys()
            .copied()
            .filter(|id| {
                u32::try_from(*id)
                    .ok()
                    .and_then(|id| categories.get(&id).copied().flatten())
                    == Some(crate::research::partition_element_records::OST_SITE)
            })
            .collect()
    } else {
        BTreeSet::new()
    };
    let mut site_line_paths: super::site_footprints::SiteLinePaths = BTreeMap::new();
    let mut remaining_points: usize = 500_000;
    // One element's placement, shared by the ordinary pass and the
    // rendered-content pass (`rendered`), so an element the second draws is
    // drawn exactly as any other.
    let mut place = |mut element: crate::native_saved_scene::SavedElement,
                     rendered: bool|
     -> anyhow::Result<()> {
        let room_volume_only = rooms.contains_key(&element.identity.element_id)
            && ROOM_MESH_VOLUME_REVIT_VERSIONS.contains(&release);
        if let Some(shifts) = railings.get(&element.identity.element_id) {
            let whole = partial_refusal(&element.meshes, strict).is_none();
            if whole && !element.meshes.primitives.is_empty() {
                let copies = super::multistory_stairs::one_storey(&mut element.meshes, shifts);
                report
                    .railing_copies
                    .insert(element.identity.element_id, copies);
            }
        }
        if by_id.contains_key(&element.identity.element_id)
            || rooms.contains_key(&element.identity.element_id)
        {
            seen.insert(element.identity.element_id);
        }
        let category = u32::try_from(element.identity.element_id)
            .ok()
            .and_then(|id| categories.get(&id).copied().flatten());
        if !rendered
            && rendered_content
            && element.meshes.primitives.is_empty()
            && !is_partial(&element.meshes, strict)
            && by_id.contains_key(&element.identity.element_id)
            && !hosts.contains_key(&element.identity.element_id)
            && matches!(
                category,
                Some(
                    crate::partition_element_records::OST_PLANTING
                        | crate::partition_element_records::OST_ENTOURAGE
                )
            )
        {
            // No refusal noted yet: the rendered-content pass notes its own.
            rendered_retry
                .borrow_mut()
                .insert(element.identity.element_id);
            return Ok(());
        }
        let refusal = if element.meshes.has_collapsed_ruled_profile
            && category != Some(crate::partition_element_records::OST_DUCT_FITTING)
        {
            Some(COLLAPSED_RULED_CATEGORY_REFUSAL)
        } else if element.meshes.has_spline_profile {
            let (vertices, triangles) = local_mesh(&element.meshes.primitives, [0.0; 3], None);
            (!closes(&vertices, &triangles)).then_some(OPEN_SPLINE_MESH_REFUSAL)
        } else {
            None
        };
        if let Some(refusal) = refusal {
            // Preserve an existing decoder refusal for a body already partial.
            // Complete bodies that are refused here keep their boxes;
            // their meshes must not supply quantities or raised wall bodies either.
            let reason = partial_refusal(&element.meshes, strict).unwrap_or_else(|| refusal.into());
            if let Some(indices) = by_id.get(&element.identity.element_id) {
                report.partial += indices.len();
                refusals.extend(indices.iter().map(|index| (*index, reason.clone())));
            }
            if let Some(&index) = hosts.get(&element.identity.element_id) {
                report.embed_partial += 1;
                refusals.push((index, reason));
            }
            return Ok(());
        }
        let mut mesh_body: Option<[usize; 1]> = None;
        if let Some([index]) = walls.get(&element.identity.element_id).map(Vec::as_slice) {
            let id = u32::try_from(element.identity.element_id).ok();
            let layers = id.and_then(|id| layer_counts.get(&id).copied());
            let one_layer = layers == Some(1);
            let from_mesh = one_layer && id.is_some_and(|id| cuts_left_out.contains(&id));
            let held = wall_openings.get(index);
            let frame = held.map_or(WallFrame { turn: 0.0 }, |held| held.frame);
            let boxes: &[OpeningBox] = held
                .filter(|_| !from_mesh)
                .map_or(&[], |held| held.boxes.as_slice());
            // A mesh that decoded only in part can still hold one closed
            // solid (another of its solids is what failed), and its
            // quantities would be that solid's alone: refused, as a
            // beam's and a column's are (#1947), unless all that failed is
            // a view-resolved instance (#2020).
            if !wall_mesh_partial(&element.meshes) {
                let primitives = &element.meshes.primitives;
                let based = !no_base_join.contains(&element.identity.element_id);
                if let Some(mut found) = wall_mesh_quantities(primitives, &frame, boxes, based) {
                    // An opening that stays in the mesh isn't in `boxes`, and looks like a notch.
                    found.notched &= !from_mesh;
                    wall_quantities.push((*index, found, layers));
                }
                if let Some(course) = wall_courses.get(index) {
                    let plan = course.plan(primitives);
                    let reach = course.reach(primitives, plan.as_ref());
                    wall_reaches.extend(reach.map(|reach| (*index, reach)));
                    wall_plans.extend(plan.map(|plan| (*index, plan)));
                }
                let layered = layers.is_some_and(|count| count > 1);
                // Such a wall has no corner to lose. It stands where its mesh does, or is that
                // mesh, as a wall of a single layer is (RE-593).
                let layers_end_together = layered && mesh_wall_ends::ends_flat(model, *index);
                let as_one_layer = (one_layer || layers_end_together)
                    .then(|| {
                        let openings = (!from_mesh).then_some(&openings);
                        mesh_wall_ends::read(model, *index, primitives, openings, through_left_out)
                    })
                    .flatten();
                let under_plane = (layered && as_one_layer.is_none() && !openings.opens(*index))
                    .then(|| mesh_wall_tops::read(model, *index, primitives))
                    .flatten();
                let read = if let Some(solid) = under_plane {
                    wall_tops.push((*index, solid));
                    None
                } else if layered && as_one_layer.is_none() {
                    let at_columns = id.is_some_and(|id| wall_columns.contains_key(&id));
                    let index = *index;
                    if at_columns {
                        None
                    } else if mesh_wall_ends::shows_a_cut(
                        model,
                        index,
                        primitives,
                        &openings,
                        through_left_out,
                    ) {
                        Some(WallMesh::Other)
                    } else {
                        let solid = mesh_wall_layers::read(
                            model,
                            index,
                            primitives,
                            &openings,
                            &wall_places,
                            through_left_out,
                        );
                        wall_layers.extend(solid.map(|solid| (index, solid)));
                        None
                    }
                } else {
                    if one_layer {
                        let plan = mesh_wall_arcs::read(model, *index, primitives);
                        wall_arcs.extend(plan.map(|plan| (*index, plan)));
                    }
                    as_one_layer
                };
                match read {
                    Some(WallMesh::Stands(stands)) => wall_stands.push((*index, stands)),
                    // A view-resolved instance leaves the wall's own solid
                    // whole (#2020), and `read` asks for one closed piece.
                    Some(WallMesh::Other) => {
                        report.candidates += 1;
                        if let Some(height) = wall_body_height(model, *index) {
                            box_heights.insert(*index, height);
                        }
                        mesh_body = Some([*index]);
                        if from_mesh {
                            openings_in_mesh.insert(*index);
                        }
                    }
                    _ => {}
                }
            }
        }
        if let Some([index]) = beam_lines
            .get(&element.identity.element_id)
            .map(Vec::as_slice)
        {
            let whole = partial_refusal(&element.meshes, strict).is_none();
            // #2158: a body many times the beam's own mesh across its line
            // is a record box that holds more than the beam: drawn from its
            // mesh, as a box is.
            let hollow =
                whole && box_holds_hollow_mesh(&model.entities[*index], &element.meshes.primitives);
            // A beam whose saved graphics hold no surface (a family of
            // void forms only, which cuts its hosts and which Revit does
            // not draw) keeps its body here, and says so. The export leaves
            // it out (RE-557).
            if whole && element.meshes.primitives.is_empty() {
                empties.insert(element.identity.element_id, *index);
                refusals.push((*index, SAVED_MESH_NO_MESH.to_string()));
            }
            if whole
                && (box_section_holds_more(&model.entities[*index], &element.meshes.primitives)
                    || hollow)
            {
                report.candidates += 1;
                mesh_body = Some([*index]);
            } else if whole {
                let primitives = &element.meshes.primitives;
                let read = mesh_beam_ends::read(&model.entities[*index], primitives);
                if read == Some(BeamMesh::Other) {
                    report.candidates += 1;
                    mesh_body = Some([*index]);
                } else if let Some(found) = beam_mesh_quantities(primitives) {
                    beams.push((*index, found));
                }
                if let Some(BeamMesh::Ends(shifts)) = read {
                    beam_ends.push((*index, shifts));
                }
            }
        }
        // #1710: a column whose mesh is a vertical prism of another section
        // than its type's rectangle is drawn from its mesh, as a box is.
        if let Some([index]) = column_rectangles
            .get(&element.identity.element_id)
            .map(Vec::as_slice)
        {
            let found = partial_refusal(&element.meshes, strict)
                .is_none()
                .then(|| column_mesh_quantities(&element.meshes.primitives))
                .flatten();
            if let Some(found) = found {
                if section_not_rectangle(&model.entities[*index], found.cross_section_area) {
                    report.candidates += 1;
                    mesh_body = Some([*index]);
                } else {
                    columns.push((*index, found));
                }
            }
        }
        if let Some([index]) = outlines
            .get(&element.identity.element_id)
            .map(Vec::as_slice)
        {
            let whole = partial_refusal(&element.meshes, strict).is_none();
            let primitives = &element.meshes.primitives;
            let entity = &mut model.entities[*index];
            let as_mesh = match whole.then(|| mesh_outlines::compare(entity, primitives)) {
                Some(Compared::Another(shape)) => {
                    let redrawn = mesh_outlines::redraw(entity, &shape);
                    reshaped.insert(*index, shape);
                    !redrawn
                }
                Some(Compared::Open { slopes }) => {
                    open_floors.insert(*index);
                    slopes
                }
                Some(Compared::Same) | None => false,
            };
            if as_mesh {
                report.candidates += 1;
                mesh_body = Some([*index]);
            }
        }
        if let Some([index]) = unread_floors
            .get(&element.identity.element_id)
            .map(Vec::as_slice)
        {
            let whole = partial_refusal(&element.meshes, strict).is_none();
            let primitives = &element.meshes.primitives;
            let shape = whole
                .then(|| mesh_outlines::saved_shape(&model.entities[*index], primitives))
                .flatten();
            floor_shapes.extend(shape.map(|shape| (*index, shape)));
        }
        if let Some(&index) = ceilings
            .get(&element.identity.element_id)
            .and_then(|indices| indices.first())
        {
            let primitives = &element.meshes.primitives;
            let found = partial_refusal(&element.meshes, strict)
                .is_none()
                .then(|| {
                    one_piece_face_area(primitives).or_else(|| first_piece_face_area(primitives))
                })
                .flatten();
            if let Some(area) = found {
                covering_areas.push((index, area));
            }
        }
        if let Some([index]) = instances
            .get(&element.identity.element_id)
            .map(Vec::as_slice)
        {
            let found = (partial_refusal(&element.meshes, strict).is_none()
                && one_part(&element.meshes.primitives))
            .then(|| one_piece_face_area(&element.meshes.primitives))
            .flatten();
            if let Some(area) = found {
                covering_areas.push((*index, area));
            }
        }
        if let Some(&index) = hosts
            .get(&element.identity.element_id)
            .filter(|_| mesh_body.is_none())
        {
            raise_embed_host(model, index, &element.meshes, &mut report, strict);
            return Ok(());
        }
        if let Some([index]) = rooms.get(&element.identity.element_id).map(Vec::as_slice) {
            match room_mesh_refusal(model, *index, &element.meshes, strict) {
                None => {
                    if !room_volume_only {
                        report.candidates += 1;
                    }
                    mesh_body = Some([*index]);
                }
                Some(why) => refusals.push((*index, why)),
            }
        }
        let indices: &[usize] = match &mesh_body {
            Some(index) => index,
            None => match by_id.get(&element.identity.element_id) {
                Some(indices) => indices,
                None => return Ok(()),
            },
        };
        // A Tag carried by several entities (a slab's pieces) is ambiguous:
        // leave them as they are.
        let [index] = indices else {
            refusals.extend(
                indices
                    .iter()
                    .map(|index| (*index, SAVED_MESH_ELEMENT_ID_SHARED.to_string())),
            );
            return Ok(());
        };
        let primitives = &element.meshes.primitives;
        let partial = partial_refusal(&element.meshes, strict).filter(|_| mesh_body.is_none());
        if primitives.is_empty() {
            if partial.is_none() {
                empties.insert(element.identity.element_id, *index);
            }
            refusals.push((
                *index,
                partial.unwrap_or_else(|| SAVED_MESH_NO_MESH.to_string()),
            ));
            return Ok(());
        }
        if let Some(partial) = partial {
            report.partial += 1;
            refusals.push((*index, partial));
            return Ok(());
        }
        // #2559: a legacy sketch stair draws every storey it repeats on in the one element, as
        // one placed cell each: the element draws its own cell, and its copies are made for the
        // others once it is final. Where the drawing doesn't say so with certainty, `legacy` is
        // `None` and the element keeps all of it, as before. A face that failed to decode leaves
        // no placed cell of its own, so a partial drawing can't be split by counting primitives.
        // Copies made ready for earlier legacy stairs of this pass: their names and GlobalIds
        // are taken as well, so no two copies of the pass can be given the same one.
        let reserved: Vec<(String, String)> = legacy_copies
            .iter()
            .map(|copy| {
                (
                    copy.prepared.name().to_string(),
                    copy.prepared.global_id().to_string(),
                )
            })
            .collect();
        let legacy = partial_refusal(&element.meshes, strict)
            .is_none()
            .then(|| {
                legacy_stair_split(
                    model,
                    *index,
                    element.identity.element_id,
                    &element.meshes,
                    &style_materials,
                    &reserved,
                )
            })
            .flatten();
        let primitives: &[Primitive] = match &legacy {
            Some(split) => &element.meshes.primitives[split.own.clone()],
            None => &element.meshes.primitives,
        };
        let IfcEntity::BuildingElement {
            ifc_type,
            location_feet: Some(origin),
            rotation_radians,
            storey_index,
            solid_shape,
            property_set: Some(set),
            ..
        } = &mut model.entities[*index]
        else {
            return Ok(());
        };
        let (vertices, triangles) = local_mesh(primitives, *origin, *rotation_radians);
        if triangles.is_empty() {
            refusals.push((*index, SAVED_MESH_NO_TRIANGLES.to_string()));
            return Ok(());
        }
        // #2559: a legacy sketch stair railing whose raw record names a legacy sketch stair
        // draws all its storeys in one element too. Keep its cell ranges now; it is split and
        // aggregated after the pass, beside the stair's own storey copies.
        if legacy.is_none()
            && legacy_railings
                .iter()
                .all(|drawing| drawing.index != *index)
        {
            if let (Some(&stair_id), Some(storey)) = (
                railing_stairs.get(&element.identity.element_id),
                *storey_index,
            ) {
                if let Some(cells) = super::multistory_stairs::legacy_railing_cells(
                    &element.meshes.placed,
                    element.meshes.primitives.len(),
                ) {
                    if let Some(own_primitives) =
                        legacy_railing_primitives(&element.meshes.primitives, &cells.own)
                    {
                        let copies: Vec<(f64, Vec<Primitive>)> = cells
                            .copies
                            .iter()
                            .filter_map(|cell| {
                                Some((
                                    cell.origin[2],
                                    legacy_railing_primitives(
                                        &element.meshes.primitives,
                                        &cell.primitives,
                                    )?,
                                ))
                            })
                            .collect();
                        if copies.len() == cells.copies.len() {
                            legacy_railings.push(LegacyRailingDrawing {
                                index: *index,
                                stair_id,
                                origin: *origin,
                                rotation_radians: *rotation_radians,
                                storey,
                                own_primitives,
                                copies,
                            });
                        }
                    }
                }
            }
        }
        // #2424: a site element's saved graphics can be a family of
        // annotated model lines. Its sampled curves are turned into the
        // element's own frame and kept for its FootPrint representation.
        // Only the lines inside the element's own saved-mesh bounds count:
        // that is what places the element's curves, as the body's bounds do.
        if site_lines
            && category == Some(crate::research::partition_element_records::OST_SITE)
            && set.name == "RvtElementRecordGeometry"
            && remaining_points > 0
            && !element.site_markings.is_empty()
            && !vertices.is_empty()
        {
            let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
            for v in &vertices {
                for k in 0..3 {
                    lo[k] = lo[k].min(v[k]);
                    hi[k] = hi[k].max(v[k]);
                }
            }
            let (lo, hi) = (
                [lo[0] - 0.01, lo[1] - 0.01, lo[2] - 0.01],
                [hi[0] + 0.01, hi[1] + 0.01, hi[2] + 0.01],
            );
            let (sin, cos) = (-rotation_radians.unwrap_or(0.0)).sin_cos();
            for marking in &element.site_markings {
                let path: Vec<[f64; 3]> = marking
                    .points
                    .iter()
                    .map(|p| {
                        let (dx, dy) = (p[0] - origin[0], p[1] - origin[1]);
                        [dx * cos - dy * sin, dx * sin + dy * cos, p[2] - origin[2]]
                    })
                    .collect();
                if path.len() < 2
                    || path.len() > remaining_points
                    || !path.iter().all(|p| {
                        p.iter().all(|v| v.is_finite())
                            && (0..3).all(|k| p[k] >= lo[k] && p[k] <= hi[k])
                    })
                {
                    continue;
                }
                remaining_points -= path.len();
                site_line_paths
                    .entry(*index)
                    .or_default()
                    .push((marking.style, path));
            }
        }
        // #2426 option 2 (RE-555, RE-589): each part takes the material of its face.
        let mut split = None;
        if let Some(runs) =
            part_material_runs(primitives, &style_materials).filter(|_| !room_volume_only)
        {
            part_runs.push((*index, runs));
            // A face split into regions of other materials is drawn by those here alone. What's
            // measured below is measured on whole faces: a region's corner on the edge of its
            // face is none of the face beside it, so the mesh wouldn't be closed.
            if primitives.iter().any(|face| !face.regions.is_empty()) {
                split = Some(local_mesh(parts(primitives), *origin, *rotation_radians));
            }
        }
        let flat = all_faces_flat(primitives);
        let volume = flat
            .then(|| closed_mesh_volume(&vertices, &triangles))
            .flatten();
        // RE-603: solids that touch add up. What else is read off a mesh needs one that shares no edge.
        let net_volume =
            volume.or_else(|| flat.then(|| solids_volume(&vertices, &triangles)).flatten());
        // #1158: on these releases an uneven room keeps the body its outline
        // draws (RE-529); only the closed shell's volume is taken from the mesh.
        if room_volume_only {
            if let Some(volume) = net_volume {
                volumes.push((*index, volume));
            }
            return Ok(());
        }
        let plate_width = volume
            .filter(|_| ifc_type.eq_ignore_ascii_case("IFCPLATE"))
            .and_then(|volume| box_plan_width(&vertices, &triangles, volume));
        let column_volume = ifc_type
            .eq_ignore_ascii_case("IFCCOLUMN")
            .then(|| oriented_mesh_volume(primitives, *origin))
            .flatten();
        let column_height = ifc_type
            .eq_ignore_ascii_case("IFCCOLUMN")
            .then(|| {
                let (low, high) = vertices
                    .iter()
                    .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), v| {
                        (low.min(v[2]), high.max(v[2]))
                    });
                high - low
            })
            .filter(|height| height.is_finite() && *height > 0.0);
        let uneven_column = column_volume
            .zip(column_height)
            .is_some_and(|(volume, height)| section_varies(&vertices, &triangles, volume, height));
        // RE-418: the mullion's own axis, from its record, turned into the
        // element's frame as its mesh is.
        let framing = framing_quantity_set(
            ifc_type,
            Some(&element.identity.element_id.to_string()),
            &framing_members,
        );
        let member = volume
            .filter(|_| ifc_type.eq_ignore_ascii_case("IFCMEMBER") && framing.is_none())
            .and_then(|_| {
                let id = u32::try_from(element.identity.element_id).ok()?;
                let axis = *mullion_axes.as_deref()?.get(&id)?;
                let turn = (*rotation_radians).unwrap_or(0.0);
                let (sin, cos) = (-turn).sin_cos();
                let local = [
                    axis[0] * cos - axis[1] * sin,
                    axis[0] * sin + axis[1] * cos,
                    axis[2],
                ];
                let prism = prism_along(&vertices, &triangles, local)?;
                // The end faces' centres in the model's frame, where mullions
                // are compared with one another.
                let (sin, cos) = turn.sin_cos();
                let world = |p: [f64; 3]| {
                    [
                        origin[0] + p[0] * cos - p[1] * sin,
                        origin[1] + p[0] * sin + p[1] * cos,
                        origin[2] + p[2],
                    ]
                };
                let placed = Placed {
                    axis,
                    ends: prism.ends.map(|end| world(end.centre)),
                    areas: prism.ends.map(|end| end.area),
                };
                let kept = kept_ends.as_deref().and_then(|kept| kept.get(&id).copied());
                Some(MemberMesh {
                    index: *index,
                    kept,
                    prism,
                    placed,
                })
            });
        // RE-423: a beam's mesh, where it is a closed solid of flat faces, as
        // the prism Revit's export extrudes its profile into.
        let beam = volume
            .filter(|_| framing.is_some())
            .and_then(|_| beam_quantities(&vertices, &triangles));
        // RE-424: a column's mesh, where it is a closed solid of flat faces, as
        // the vertical prism Revit's export extrudes its profile into.
        let column = volume
            .filter(|_| ifc_type.eq_ignore_ascii_case("IFCCOLUMN"))
            .and_then(|_| column_quantities(&vertices, &triangles));
        let (vertices, triangles) = split.unwrap_or((vertices, triangles));
        report.replaced += 1;
        report.triangles += triangles.len();
        if let Some(split) = legacy {
            report.legacy_stairs_split += 1;
            legacy_stair_ids.insert(element.identity.element_id);
            legacy_copies.extend(split.copies);
        }
        *solid_shape = Some(SolidShape::TriangulatedFaceSet {
            vertices_feet: vertices,
            triangles,
        });
        if let Some(volume) = net_volume {
            volumes.push((*index, volume));
        }
        if let Some(member) = member {
            members.push(member);
        }
        if let Some(beam) = beam {
            beams.push((*index, beam));
        }
        if let Some(column) = column {
            columns.push((*index, column));
        }
        if let Some(volume) = column_volume {
            column_volumes.push((*index, volume));
        }
        if let Some(height) = column_height {
            column_heights.push((*index, height));
        }
        if uneven_column {
            uneven_columns.push(*index);
        }
        if let Some(width) = plate_width {
            plate_widths.push((*index, width));
        }
        // The outline of an uneven room is still its stored solid's (RE-529).
        let outlined = has_exact_outline(&set.properties);
        for property in &mut set.properties {
            if property.name == "BodySource" {
                property.value = PropertyValue::Text(SAVED_MESH_BODY_SOURCE.into());
            } else if property.name == SPACE_OUTLINE_SOURCE_PROPERTY {
                if !outlined {
                    property.value = PropertyValue::Text(SPACE_OUTLINE_SAVED_MESH.into());
                }
            } else if property.name == "ProfileResolved" {
                property.value = PropertyValue::Boolean(false);
            }
        }
        // What describes a body that is no longer the outline block or the
        // box: where its outline came from and why its shape was not drawn. An
        // uneven room keeps it, as the room schedule reads its area from it.
        let wall = drawn_as_wall(ifc_type, Some(&*set));
        set.properties.retain(|property| {
            if wall && BUILT_WALL_PROPERTIES.contains(&property.name.as_str()) {
                return false;
            }
            outlined
                || !matches!(
                    property.name.as_str(),
                    "ProfileSource"
                        | "ProfileVertexCount"
                        | "ProfileVoidCount"
                        | SLAB_SHAPE_REFUSAL_PROPERTY
                )
        });
        if rendered {
            // Attached after an export that turned the pass off, the box said
            // no pass was offered (#1645); this one drew it.
            let not_offered = format!("{SAVED_MESH_NOT_OFFERED_PREFIX}saved_meshes_off");
            set.properties.retain(|property| {
                !(property.name == SAVED_MESH_REFUSAL_PROPERTY
                    && matches!(&property.value, PropertyValue::Text(t) if *t == not_offered))
            });
        }
        Ok(())
    };
    // Each element is taken as it is meshed and its decoded graphs freed with
    // its batch of shared symbols, rather than all held until the last one is
    // meshed (#1075).
    crate::native_saved_scene::extract_in_batches_with_recovery(
        rf,
        &options,
        3,
        control,
        recovery,
        crate::native_saved_scene::BatchPass {
            rendered_assets: false,
            site_marking_ids: Some(&site_marking_ids),
        },
        |element| place(element, false),
    )?;
    // The candidates read again at detail 3 with the rendered-asset reading
    // on. One this reading leaves empty is refused as it was at detail 3 (no
    // primitive), as is every candidate it does not reach.
    let candidates = rendered_retry.take();
    let mut drawn = BTreeSet::new();
    if !candidates.is_empty() {
        let rendered_options = crate::native_document::Options {
            selected_ids: candidates.clone(),
            ..options.clone()
        };
        let pass = crate::native_saved_scene::extract_in_batches_with_recovery(
            rf,
            &rendered_options,
            3,
            control,
            recovery,
            crate::native_saved_scene::BatchPass {
                rendered_assets: true,
                site_marking_ids: Some(&site_marking_ids),
            },
            |element| {
                let id = element.identity.element_id;
                let empty = element.meshes.primitives.is_empty();
                place(element, true)?;
                if !empty {
                    drawn.insert(id);
                }
                Ok(())
            },
        );
        if let Err(error) = pass {
            // A cancellation ends the attach as the first pass's does. Any
            // other failure of this optional pass leaves the candidates it did
            // not draw with their boxes.
            let cancelled = control.check().is_err()
                || matches!(
                    error.downcast_ref::<crate::Error>(),
                    Some(crate::Error::Cancelled)
                );
            if cancelled {
                return Err(error);
            }
        }
    }
    // A candidate the pass did not hand back is refused as at detail 3. One it
    // handed back empty was refused by `place` already.
    for id in candidates.difference(&drawn) {
        if let Some(indices) = by_id.get(id) {
            for index in indices {
                if !refusals.iter().any(|(i, _)| i == index) {
                    refusals.push((*index, SAVED_MESH_NO_MESH.to_string()));
                }
            }
        }
    }
    report.draw_nothing =
        without_rendered_content(rf, &options, empties, strict, recovery, control)?;
    // #2424: the site model lines only become a FootPrint representation
    // when the export turns its saved site lines on.
    if site_lines {
        super::site_footprints::attach(rf, model, site_line_paths);
    }
    drop_column_box_quantities(model, &column_volumes);
    shorten_column_box_lengths(model, &column_heights);
    drop_uneven_column_lengths(model, &uneven_columns);
    model.part_materials.extend(part_runs);
    // #2559: each other storey of a legacy sketch stair becomes a copy of the element as the
    // passes left it, with its own cell's body and render-style runs. A copy takes the
    // element's GlobalId, name and property sets as a multistory stair copy does.
    for copy in legacy_copies {
        let LegacyStairCopy {
            vertices,
            triangles,
            runs,
            prepared,
        } = copy;
        let copy_index = super::multistory_stairs::write_legacy_stair(model, prepared);
        if let Some(IfcEntity::BuildingElement { solid_shape, .. }) =
            model.entities.get_mut(copy_index)
        {
            *solid_shape = Some(SolidShape::TriangulatedFaceSet {
                vertices_feet: vertices,
                triangles: triangles.clone(),
            });
        }
        report.legacy_stair_copies += 1;
        report.triangles += triangles.len();
        if let Some(runs) = runs {
            model.part_materials.insert(copy_index, runs);
        }
    }
    split_legacy_railings(
        model,
        &style_materials,
        legacy_railings,
        &legacy_stair_ids,
        &mut report,
    );
    let moved = add_mesh_volumes(model, &volumes, &members);
    mesh_outlines::take_quantities(model, &reshaped, &open_floors);
    mesh_outlines::add_areas(model, &floor_shapes);
    follow_mesh_span(model, &moved);
    add_mullion_surface_areas(model, &members);
    add_beam_quantities(model, &mut beams);
    move_ends(model, &beam_ends);
    add_column_quantities(model, &mut columns);
    if MESH_WALL_REVIT_VERSIONS.contains(&release) {
        add_wall_quantities(model, &wall_quantities, &box_heights);
    }
    if LENGTH_NEEDS_MESH_REVIT_VERSIONS.contains(&release) {
        keep_lengths_of_meshes(model, &wall_quantities);
    }
    leave_openings_to_mesh(model, &openings_in_mesh);
    mesh_wall_ends::stand(model, &wall_stands);
    mesh_wall_tops::stand(model, wall_tops);
    mesh_wall_layers::stand(model, wall_layers);
    wall_axes::set_reaches(model, &wall_reaches);
    mesh_wall_arcs::stand(model, wall_arcs);
    measure_along_axes(model, &wall_quantities, &wall_plans);
    add_plate_widths(model, &plate_widths);
    add_covering_areas(model, &covering_areas);
    // #1645: a candidate the scene held no graphics for keeps its box too.
    for (id, indices) in by_id.iter().chain(&rooms) {
        if !seen.contains(id) {
            refusals.extend(
                indices
                    .iter()
                    .map(|index| (*index, SAVED_MESH_NO_GRAPHICS.to_string())),
            );
        }
    }
    // A room that takes only its volume from its mesh is drawn from its outline either way.
    if ROOM_MESH_VOLUME_REVIT_VERSIONS.contains(&release) {
        let rooms: BTreeSet<usize> = rooms.values().flatten().copied().collect();
        refusals.retain(|(index, _)| !rooms.contains(index));
    }
    for (index, reason) in refusals {
        note_refusal(model, index, reason);
    }
    Ok(report)
}

/// Leave out the openings written in those of `walls` whose body is their saved mesh,
/// which has them cut already, and count them (RE-554).
fn leave_openings_to_mesh(model: &mut IfcModel, walls: &BTreeSet<usize>) {
    let drawn: BTreeSet<usize> = walls
        .iter()
        .copied()
        .filter(|&index| {
            matches!(
                model.entities.get(index),
                Some(IfcEntity::BuildingElement {
                    solid_shape: Some(SolidShape::TriangulatedFaceSet { .. }),
                    ..
                })
            )
        })
        .collect();
    let curtains: BTreeSet<usize> = model
        .entities
        .iter()
        .enumerate()
        .filter(|(_, entity)| {
            matches!(entity, IfcEntity::BuildingElement { ifc_type, .. }
                if ifc_type == "IFCCURTAINWALL")
        })
        .map(|(index, _)| index)
        .collect();
    for entity in &mut model.entities {
        if let IfcEntity::WallCutOpening {
            host,
            outline_feet,
            reference_from,
            ..
        } = entity
        {
            if drawn.contains(host) && !outline_feet.is_empty() {
                outline_feet.clear();
                let why = if curtains.contains(reference_from) {
                    super::wall_cut_openings::reason::CURTAIN_MESH
                } else {
                    super::wall_cut_openings::reason::FILLER_MESH
                };
                *model
                    .wall_cut_openings_left_out
                    .entry(why.to_string())
                    .or_insert(0) += 1;
            }
        }
    }
}

/// How far, relative to the rectangle's, the section of a column's mesh may
/// differ from its type's rectangle and the rectangle still be the column's
/// section (#1710): the mesh's single-precision corners move a section's area
/// by far less, and the BIM4LCA housing's chamfered columns are 0.3% and 1.1%
/// under their rectangles.
const COLUMN_SECTION_TOLERANCE: f64 = 1e-3;

/// Whether `entity`, a column drawn as its type's rectangle, has a mesh whose
/// section, of area `mesh_area` (square feet), is not that rectangle (#1710):
/// a chamfered or thin-walled section, which the mesh draws and the rectangle
/// does not. False where the body is not a rectangle's extrusion.
fn section_not_rectangle(entity: &IfcEntity, mesh_area: f64) -> bool {
    let IfcEntity::BuildingElement {
        extrusion: Some(extrusion),
        ..
    } = entity
    else {
        return false;
    };
    let (width, depth) = match &extrusion.profile_override {
        None => (extrusion.width_feet, extrusion.depth_feet),
        Some(ProfileDef::Rectangle {
            width_feet,
            depth_feet,
        }) => (*width_feet, *depth_feet),
        Some(_) => return false,
    };
    let area = width * depth;
    area.is_finite()
        && area > 0.0
        && mesh_area.is_finite()
        && (mesh_area - area).abs() > COLUMN_SECTION_TOLERANCE * area
}

/// How many times a beam's body drawn along its line may be as wide or as deep
/// as its own saved mesh across the line before the record box it was solved
/// from is taken to hold more than the beam (#2158). The census of
/// `probe_re328_beam_meshes` over the 101 models Measure reads (Autodesk's
/// samples of Revit 2015 to 2027, Snowdon Towers, BIM4LCA, RE1 and puzzbobb's
/// 2025 models; run 45997957951) puts every such body at most 4.425 times its
/// mesh's depth (16 of Snowdon Towers Structural's 923 beams are over 3, its
/// other beams and every other model's at most 2.125) and 2.365 times its
/// width. The nine beams reported on #2158, solved 8.3 m deep from their record
/// box, are 0.29 to 0.60 m deep by their types' names: 14 to 29 times.
const BEAM_BOX_SECTION_MESH_RATIO: f64 = 5.0;

/// Whether `entity`, a beam drawn along its line ([`BEAM_AXIS_BODY_SOURCE`]),
/// is more than [`BEAM_BOX_SECTION_MESH_RATIO`] times as wide or as deep as the
/// mesh `primitives` across its line (#2158). Its width and depth are its
/// `SectionWidth` and `SectionDepth`; its line runs along its swept body's
/// directrix, its I or tube section's extrusion axis, or, for a level
/// rectangle, at its rotation in plan. False where any of these is missing,
/// the body is another shape, or the mesh has no extent across the line.
fn box_section_holds_more(entity: &IfcEntity, primitives: &[Primitive]) -> bool {
    let IfcEntity::BuildingElement {
        rotation_radians,
        solid_shape,
        property_set: Some(set),
        ..
    } = entity
    else {
        return false;
    };
    let length = |name: &str| {
        set.properties
            .iter()
            .find(|property| property.name == name)
            .and_then(|property| match property.value {
                PropertyValue::LengthFeet(value) => Some(value),
                _ => None,
            })
    };
    let (Some(width), Some(depth)) = (length("SectionWidth"), length("SectionDepth")) else {
        return false;
    };
    let unit = |v: [f64; 3]| {
        let norm = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        (norm.is_finite() && norm > 0.0).then(|| [v[0] / norm, v[1] / norm, v[2] / norm])
    };
    // A sloped beam is swept along its centreline, an I or tube section is
    // extruded along its line, and a level rectangle is the extrusion turned
    // to its line in plan; any other body is not one this solves.
    let d = match solid_shape {
        Some(SolidShape::SweptPath {
            directrix_points_feet,
            ..
        }) => match directrix_points_feet.as_slice() {
            [a, b] => unit([b[0] - a[0], b[1] - a[1], b[2] - a[2]]),
            _ => None,
        },
        Some(SolidShape::PlacedExtrusion { axis, .. }) => unit(*axis),
        Some(_) => None,
        None => {
            let (sin, cos) = rotation_radians.unwrap_or(0.0).sin_cos();
            Some([cos, sin, 0.0])
        }
    };
    let Some(d) = d else {
        return false;
    };
    let plan = d[0].hypot(d[1]);
    if !plan.is_finite() || plan <= 0.0 {
        return false;
    }
    // The axes `beam_body` solves the section on: across the line level, and
    // across it in its vertical plane.
    let across = [-d[1] / plan, d[0] / plan, 0.0];
    let up = [-d[2] * d[0] / plan, -d[2] * d[1] / plan, plan];
    let extent = |axis: [f64; 3]| {
        let (low, high) = primitives
            .iter()
            .flat_map(|primitive| primitive.vertices.iter())
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), v| {
                let along = v[0] * axis[0] + v[1] * axis[1] + v[2] * axis[2];
                (low.min(along), high.max(along))
            });
        high - low
    };
    let exceeds = |size: f64, mesh: f64| {
        mesh.is_finite() && mesh > 0.0 && size > BEAM_BOX_SECTION_MESH_RATIO * mesh
    };
    exceeds(width, extent(across)) || exceeds(depth, extent(up))
}

/// How much of the rectangle a beam drawn along its line is swept as its own
/// saved mesh must fill, section for section, for the rectangle to
/// stay its body. A hollow, open or arched section modelled as structural
/// framing (a tunnel lining's ring, an arched end wall, a segment-shaped fill,
/// a light-gauge or open-web joist) fills well under that, and Revit draws the
/// ring, the arch or the joist. A plain rectangular beam's mesh can fill under
/// it too: on Snowdon Towers' structural sample, 35 rectangular concrete beams
/// do, for a reason not read yet (their meshes are also 0.9 to 6.2 ft shorter
/// than their lines). A cloud export of that sample by Revit 2026 draws them as
/// their meshes do; the changelog entry states that check's limits.
const BEAM_SECTION_FILL_MIN: f64 = 0.9;

/// The volume of a mesh, cubic feet, measured from its vertices' centre.
fn mesh_volume(primitives: &[Primitive]) -> Option<f64> {
    let (mut sum, mut n) = ([0.0; 3], 0.0);
    for v in primitives.iter().flat_map(|p| p.vertices.iter()) {
        sum = [sum[0] + v[0], sum[1] + v[1], sum[2] + v[2]];
        n += 1.0;
    }
    if n == 0.0 {
        return None;
    }
    oriented_mesh_volume(primitives, [sum[0] / n, sum[1] / n, sum[2] / n])
}

/// How much of the rectangle `entity` (a beam drawn along its line as a plain
/// `SectionWidth` by `SectionDepth` rectangle) its mesh `primitives` fills:
/// the mesh's volume over its run along the line, divided by the rectangle's
/// area. The line runs at the beam's rotation in plan for a level extrusion,
/// along its directrix for a sweep and along its axis for a placed extrusion.
/// None where the body is not such a rectangle, or where the width, the
/// depth, the line or the mesh's volume is missing.
fn beam_section_fill(entity: &IfcEntity, primitives: &[Primitive]) -> Option<f64> {
    let IfcEntity::BuildingElement {
        property_set: Some(set),
        extrusion,
        solid_shape,
        rotation_radians,
        ..
    } = entity
    else {
        return None;
    };
    let rectangle = |profile: &ProfileDef| matches!(profile, ProfileDef::Rectangle { .. });
    let unit = |v: [f64; 3]| {
        let norm = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        (norm.is_finite() && norm > 0.0).then(|| [v[0] / norm, v[1] / norm, v[2] / norm])
    };
    let d = match solid_shape {
        Some(SolidShape::SweptPath {
            profile,
            directrix_points_feet,
            ..
        }) if rectangle(profile) => match directrix_points_feet.as_slice() {
            [a, b] => unit([b[0] - a[0], b[1] - a[1], b[2] - a[2]])?,
            _ => return None,
        },
        Some(SolidShape::PlacedExtrusion { profile, axis, .. }) if rectangle(profile) => {
            unit(*axis)?
        }
        None if extrusion
            .as_ref()
            .is_some_and(|e| e.profile_override.as_ref().is_none_or(rectangle)) =>
        {
            let (sin, cos) = rotation_radians.unwrap_or(0.0).sin_cos();
            [cos, sin, 0.0]
        }
        _ => return None,
    };
    let length = |name: &str| {
        set.properties
            .iter()
            .find(|property| property.name == name)
            .and_then(|property| match property.value {
                PropertyValue::LengthFeet(value) => Some(value),
                _ => None,
            })
    };
    let area = length("SectionWidth")? * length("SectionDepth")?;
    let (low, high) = primitives
        .iter()
        .flat_map(|primitive| primitive.vertices.iter())
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), v| {
            let along = v[0] * d[0] + v[1] * d[1] + v[2] * d[2];
            (low.min(along), high.max(along))
        });
    let run = high - low;
    let volume = mesh_volume(primitives)?;
    let fill = volume / (run * area);
    (fill.is_finite() && area > 0.0 && run > 0.0).then_some(fill)
}

/// Whether `entity`, a beam drawn along its line as a plain rectangle, holds
/// a mesh that fills less than [`BEAM_SECTION_FILL_MIN`] of that rectangle
/// ([`beam_section_fill`]): its section is another shape (a ring, a
/// horseshoe, an arch, a joist's), which the mesh draws and the rectangle
/// does not, or its mesh is not the rectangle for a reason not read yet
/// ([`BEAM_SECTION_FILL_MIN`]). A beam drawn as an I or tube
/// section, or any other profile, keeps that form, Revit's own for its
/// section.
///
/// A beam not drawn as a level extrusion (swept along a sloped line, or
/// extruded along a placed axis) is taken only when every face of its mesh
/// is flat ([`all_faces_flat`]), or both its ends are cut square to its line
/// ([`mesh_beam_ends::cut_square`]), as on 93 rectangular steel tubes of a
/// contributor's model (#1839). A level beam is cut at its joins across its
/// faces, and a cut across a curved face (a hollow section's, a fillet's)
/// leaves the vertices its profile already has. A sloped beam is cut plumb,
/// across its faces at a slant, and the curve that cut leaves on a curved
/// face is drawn by the release that saved the file: on Autodesk's
/// `rst_basic` sample, 14 braces of a universal-beam type at 45 degrees hold
/// meshes whose cut ends Revit 2025, 2026 and 2027 save with about 70 fewer
/// vertices than Revit 2024, up to 0.0032 ft from them, so their bodies would
/// differ by release. Flat faces cut at a slant give the same vertices in
/// every save.
fn box_holds_hollow_mesh(entity: &IfcEntity, primitives: &[Primitive]) -> bool {
    let level = matches!(
        entity,
        IfcEntity::BuildingElement {
            solid_shape: None,
            ..
        }
    );
    beam_section_fill(entity, primitives).is_some_and(|fill| fill < BEAM_SECTION_FILL_MIN)
        && (level || all_faces_flat(primitives) || mesh_beam_ends::cut_square(entity, primitives))
}

/// How far a column's box volume may differ from the volume of the mesh Revit
/// saved for it, as a fraction of the mesh's, and still be its solid (RE-416):
/// the mesh of a cylinder drawn with chords is within 1% of it, and a round
/// column's box (the circle's bounding square) is 27% over it.
const COLUMN_BOX_MESH_TOLERANCE: f64 = 0.02;

/// The volume, cubic feet, of the surface `primitives` make, each triangle
/// turned outward by its vertices' normals and measured from `origin`, or none
/// where a primitive has no normals for its vertices or the volume is not
/// positive. It does not need the surface closed or its faces flat, so it reads
/// the chord-drawn side of a cylinder to the accuracy of its chords.
fn oriented_mesh_volume(primitives: &[Primitive], origin: [f64; 3]) -> Option<f64> {
    let sub = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let cross = |a: [f64; 3], b: [f64; 3]| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let mut total = 0.0;
    for primitive in primitives {
        if primitive.normals.len() != primitive.vertices.len() {
            return None;
        }
        for triangle in &primitive.triangles {
            let [i, j, k] = triangle.map(|index| index as usize);
            let a = sub(*primitive.vertices.get(i)?, origin);
            let mut b = sub(*primitive.vertices.get(j)?, origin);
            let mut c = sub(*primitive.vertices.get(k)?, origin);
            let outward = [i, j, k].map(|index| primitive.normals[index]);
            let sum = [
                outward[0][0] + outward[1][0] + outward[2][0],
                outward[0][1] + outward[1][1] + outward[2][1],
                outward[0][2] + outward[1][2] + outward[2][2],
            ];
            if dot(cross(sub(b, a), sub(c, a)), sum) < 0.0 {
                std::mem::swap(&mut b, &mut c);
            }
            total += dot(a, cross(b, c)) / 6.0;
        }
    }
    (total.is_finite() && total > 0.0).then_some(total)
}

/// Take from each column of `found` (an index into the entities and the volume
/// of the mesh its body was drawn from) the quantities its record's box gave
/// where the box is not its solid (RE-416): its `CrossSectionArea`,
/// `OuterSurfaceArea`, `GrossVolume` and `NetVolume`, written for a type whose
/// length parameter `b` is both sides of its box (RE-291), which a round column
/// of that type is as well. Its `Length` stays. The box is its solid where its
/// held `NetVolume`, or its `GrossVolume` where it holds no other, is within
/// [`COLUMN_BOX_MESH_TOLERANCE`] of its mesh's volume. On Autodesk's
/// rac_advanced sample 6 round columns of 450 mm and as many in each of its
/// three later saves hold the square's areas and volumes, 4/pi of the circle's.
fn drop_column_box_quantities(model: &mut IfcModel, found: &[(usize, f64)]) {
    if found.is_empty() {
        return;
    }
    let mut held: BTreeMap<usize, usize> = BTreeMap::new();
    for (position, entity) in model.entities.iter().enumerate() {
        if let IfcEntity::ElementPropertySet { element, set } = entity {
            if set.name == "Qto_ColumnBaseQuantities" {
                held.entry(*element).or_insert(position);
            }
        }
    }
    for &(index, mesh_volume) in found {
        let Some(&position) = held.get(&index) else {
            continue;
        };
        let Some(IfcEntity::ElementPropertySet { set, .. }) = model.entities.get_mut(position)
        else {
            continue;
        };
        let volume_of = |wanted: &str| {
            set.properties
                .iter()
                .find_map(|property| match &property.value {
                    PropertyValue::VolumeCubicFeet(volume) if property.name == wanted => {
                        Some(*volume)
                    }
                    _ => None,
                })
        };
        let Some(box_volume) = volume_of("NetVolume").or_else(|| volume_of("GrossVolume")) else {
            continue;
        };
        if (box_volume - mesh_volume).abs() > COLUMN_BOX_MESH_TOLERANCE * mesh_volume {
            set.properties.retain(|property| {
                !matches!(
                    property.name.as_str(),
                    "CrossSectionArea" | "OuterSurfaceArea" | "GrossVolume" | "NetVolume"
                )
            });
        }
    }
}

/// How far a column's volume may differ from its end face's area times its height, as a fraction of
/// the volume, for its section to be the same all the way up (RE-645).
const COLUMN_EVEN_TOLERANCE: f64 = 0.001;

/// Whether an upright column's section isn't the same all the way up, as with a capital or a base.
/// `volume` and `height` are its mesh's, in feet. A mesh without a level face at both ends says
/// nothing.
fn section_varies(
    vertices: &[[f64; 3]],
    triangles: &[BrepTriangle],
    volume: f64,
    height: f64,
) -> bool {
    let bottom = vertices.iter().map(|v| v[2]).fold(f64::INFINITY, f64::min);
    let end_area = |at: f64| -> f64 {
        triangles
            .iter()
            .filter_map(|triangle| {
                let corner = |index: u32| vertices.get(index as usize);
                let (a, b, c) = (
                    corner(triangle.0)?,
                    corner(triangle.1)?,
                    corner(triangle.2)?,
                );
                let level = [a, b, c]
                    .iter()
                    .all(|p| (p[2] - at).abs() < COLUMN_LENGTH_TOLERANCE_FEET);
                let twice = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
                level.then_some(0.5 * twice.abs())
            })
            .sum()
    };
    let ends = [end_area(bottom), end_area(bottom + height)];
    let differs = |area: &f64| (area * height - volume).abs() > COLUMN_EVEN_TOLERANCE * volume;
    ends.iter().all(|area| *area > 0.0) && ends.iter().any(differs)
}

/// Take the `Length` from the columns at `found` ([`section_varies`]). Revit's export takes it from
/// the extrusion that it finds a column to be, and gives such a column none (RE-645).
fn drop_uneven_column_lengths(model: &mut IfcModel, found: &[usize]) {
    let found: BTreeSet<usize> = found.iter().copied().collect();
    for entity in &mut model.entities {
        if let IfcEntity::ElementPropertySet { element, set } = entity {
            if set.name == "Qto_ColumnBaseQuantities" && found.contains(element) {
                set.properties.retain(|property| property.name != "Length");
            }
        }
    }
}

/// How much shorter than its box's height a column's mesh must be for the
/// box's height not to be its `Length`, feet (about 0.3 mm).
const COLUMN_LENGTH_TOLERANCE_FEET: f64 = 0.001;

/// Give each column of `found` (an index into the entities and the height of
/// the mesh its body was drawn from) its mesh's height as its `Length` where
/// the `Length` it holds is its record box's height and the mesh is shorter
/// (#1801). revit-ifc takes a column's `Length` from the extrusion its exporter
/// finds, which is the column's solid. Over the exports Measure kept (RE-444,
/// Measure 43115049478), no written `Length` is shorter than its column's mesh
/// by 2 mm, and one is longer only on 786 columns of the Revit 2025 to 2027
/// saves of Autodesk's rme samples (and 5 BIM4LCA elements RE-444 itself
/// fixed). Those saves record boxes up to 7.3 m taller than the meshes, which
/// are the same as in each project's 2024 save, whose box is the mesh's height.
/// It applies to any column drawn from its mesh, on the releases whose meshes
/// are drawn (Revit 2023 to 2027), with flat faces or curved: a round column's
/// mesh is left out of the quantities read from a mesh of flat faces (RE-424),
/// and a flat-faced one's `Length` from that reading is never written over a
/// held value, so either kept the box's height. A `Length` from anything but
/// the box (a clean pair's, RE-291 and #1203) is left as it is.
fn shorten_column_box_lengths(model: &mut IfcModel, found: &[(usize, f64)]) {
    if found.is_empty() {
        return;
    }
    let mut held: BTreeMap<usize, usize> = BTreeMap::new();
    for (position, entity) in model.entities.iter().enumerate() {
        if let IfcEntity::ElementPropertySet { element, set } = entity {
            if set.name == "Qto_ColumnBaseQuantities" {
                held.entry(*element).or_insert(position);
            }
        }
    }
    for &(index, mesh_height) in found {
        let Some(IfcEntity::BuildingElement {
            extrusion: Some(body),
            ..
        }) = model.entities.get(index)
        else {
            continue;
        };
        let box_height = body.height_feet;
        let Some(&position) = held.get(&index) else {
            continue;
        };
        let Some(IfcEntity::ElementPropertySet { set, .. }) = model.entities.get_mut(position)
        else {
            continue;
        };
        for property in &mut set.properties {
            if let PropertyValue::PositiveLengthFeet(length) = &mut property.value {
                if property.name == "Length"
                    && (*length - box_height).abs() <= 1e-9 * box_height.max(1.0)
                    && mesh_height < *length - COLUMN_LENGTH_TOLERANCE_FEET
                {
                    *length = mesh_height;
                }
            }
        }
    }
}

/// Give each element of `volumes` (an index into the entities and the volume,
/// cubic feet, of the closed mesh of flat faces its body was drawn from) the
/// `NetVolume` that Revit's export writes for it, in the base quantity set of
/// its entity, where it holds none (RE-387): revit-ifc's `NetVolumeCalculator`
/// takes the volume of the solid it writes (CLEANROOM.md source 5, RE-243),
/// and the mesh is that solid, which a body of flat faces gives exactly. A
/// column gets no `GrossVolume` here: Revit's export omits it on the 18 columns of
/// the BIM4LCA office at building permit that it draws as a cut mesh, and the
/// volume alone does not tell them from the rest ([`add_column_quantities`]
/// gives it where the mesh is a vertical prism, RE-424). A curtain mullion, a curtain
/// panel and a column are the entities measured equal to Revit's on every element
/// (RE-387), and a building element proxy since (256 values on 26 models with a
/// Revit export, eight held-out pairs of 2024 to 2027 among them, none different:
/// Measure run 43086493417). A slab, a stair landing written as one among them, and a stair
/// flight are since RE-603. A body of another entity gets none. A proxy's saved
/// mesh is a tessellation wherever its solid has a curved face, which
/// [`all_faces_flat`] refuses, so on the BIM4LCA office as built 8 of its 12
/// proxies take Revit's `NetVolume` and the ones drawn from a profile with rounded
/// folds get none. A curtain mullion
/// whose `NetVolume` the box gave and whose mesh has another volume is not an
/// extrusion of its box, and takes the mesh's (RE-403) and the mesh's length
/// (RE-418): the mullions of `members` whose `Length` it changed are returned with
/// the new one, for [`follow_mesh_span`].
fn add_mesh_volumes(
    model: &mut IfcModel,
    volumes: &[(usize, f64)],
    members: &[MemberMesh],
) -> Vec<(usize, f64)> {
    let mut moved = Vec::new();
    if volumes.is_empty() {
        return moved;
    }
    let extents: BTreeMap<usize, f64> = members
        .iter()
        .map(|member| (member.index, member.prism.extent))
        .collect();
    let mut held: BTreeMap<(usize, String), usize> = BTreeMap::new();
    for (position, entity) in model.entities.iter().enumerate() {
        if let IfcEntity::ElementPropertySet { element, set } = entity {
            if set.name.starts_with("Qto_") {
                held.entry((*element, set.name.clone())).or_insert(position);
            }
        }
    }
    for &(index, volume) in volumes {
        let Some(IfcEntity::BuildingElement {
            ifc_type,
            type_guid,
            ..
        }) = model.entities.get(index)
        else {
            continue;
        };
        // #2283: a framing member's volume comes with a beam's quantities
        // ([`add_beam_quantities`]), as a beam's does.
        if ifc_type.eq_ignore_ascii_case("IFCMEMBER")
            && framing_quantity_set(ifc_type, type_guid.as_deref(), &model.framing_members)
                .is_some()
        {
            continue;
        }
        let (set_name, names): (&str, &[&str]) = match ifc_type.to_ascii_uppercase().as_str() {
            "IFCMEMBER" => ("Qto_MemberBaseQuantities", &["NetVolume"]),
            "IFCPLATE" => ("Qto_PlateBaseQuantities", &["NetVolume"]),
            "IFCCOLUMN" => ("Qto_ColumnBaseQuantities", &["NetVolume"]),
            "IFCBUILDINGELEMENTPROXY" => ("Qto_BuildingElementProxyQuantities", &["NetVolume"]),
            "IFCSPACE" => ("Qto_SpaceBaseQuantities", &["NetVolume"]),
            "IFCSLAB" => ("Qto_SlabBaseQuantities", &["NetVolume"]),
            "IFCSTAIRFLIGHT" => ("Qto_StairFlightBaseQuantities", &["NetVolume"]),
            _ => continue,
        };
        let volume_property = |name: &str| Property {
            name: name.into(),
            value: PropertyValue::VolumeCubicFeet(volume),
        };
        let key = (index, set_name.to_string());
        match held.get(&key) {
            Some(&position) => {
                if let Some(IfcEntity::ElementPropertySet { set, .. }) =
                    model.entities.get_mut(position)
                {
                    for &name in names {
                        if !has_property(set, name) {
                            set.properties.push(volume_property(name));
                        }
                    }
                    if set_name == "Qto_MemberBaseQuantities" {
                        let extent = extents.get(&index).copied();
                        if let Some(length) = follow_mesh_over_box(set, volume, extent) {
                            moved.push((index, length));
                        }
                    }
                }
            }
            None => {
                held.insert(key, model.entities.len());
                model.entities.push(IfcEntity::ElementPropertySet {
                    element: index,
                    set: PropertySet {
                        name: set_name.into(),
                        properties: names.iter().map(|&name| volume_property(name)).collect(),
                    },
                });
            }
        }
    }
    moved
}

/// How far a curtain mullion's box volume may differ from the volume of the
/// mesh Revit saved for it, as a fraction of the mesh's, before the box is not
/// its solid (RE-403). A mullion whose `NetVolume` is Revit's from its box has
/// the mesh's volume to within 1e-4; one with a 45 degree end differs by 2.6 to
/// 3.7%.
const BOX_MESH_VOLUME_TOLERANCE: f64 = 1e-3;

/// How far, feet, the extent of a mullion's mesh must differ from its written
/// `Length` to replace it (RE-418): the mesh's corners are single precision,
/// which moves an extent by 1e-5 ft, and the box overruns the solid by 0.03 ft
/// or more where it does.
const MESH_LENGTH_MOVES_FEET: f64 = 1e-4;

/// A curtain mullion whose `NetVolume` was written from its box (RE-243) and
/// whose saved mesh has another volume is not an extrusion of that box, as a
/// mullion with a 45 degree end is not: Revit's `NetVolume` is the mesh's
/// (RE-387), and the box's `NetSurfaceArea`, its sides and the end faces its
/// neighbours leave, is not Revit's, so it is left out (RE-403). Its `Length` is
/// the extent of the mesh along its own axis (RE-418): Revit's `Length` is the
/// extent of its own body, which the saved mesh is, and a box that overruns the
/// solid gives a longer one. `extent` is that of the mesh along the mullion's own
/// axis, where it is a prism along it ([`prism_along`]); it replaces the `Length`
/// where it is within `MESH_LENGTH_REACH` of it, and otherwise the written
/// `Length` stays. Returns the new `Length`, where there is one.
fn follow_mesh_over_box(
    set: &mut PropertySet,
    mesh_volume: f64,
    extent: Option<f64>,
) -> Option<f64> {
    if !(mesh_volume.is_finite() && mesh_volume > 0.0) {
        return None;
    }
    let box_volume = set
        .properties
        .iter()
        .find_map(|property| match &property.value {
            PropertyValue::VolumeCubicFeet(volume) if property.name == "NetVolume" => Some(*volume),
            _ => None,
        })?;
    if (box_volume - mesh_volume).abs() <= BOX_MESH_VOLUME_TOLERANCE * mesh_volume {
        return None;
    }
    for property in &mut set.properties {
        if property.name == "NetVolume" {
            property.value = PropertyValue::VolumeCubicFeet(mesh_volume);
        }
    }
    set.properties
        .retain(|property| property.name != "NetSurfaceArea");
    let length = set
        .properties
        .iter_mut()
        .find(|property| property.name == "Length")?;
    let PropertyValue::PositiveLengthFeet(written) = &mut length.value else {
        return None;
    };
    let extent = extent?;
    let off = (extent - *written).abs();
    if off > MESH_LENGTH_REACH * *written || off <= MESH_LENGTH_MOVES_FEET {
        return None;
    }
    *written = extent;
    Some(extent)
}

/// A curtain mullion drawn from its saved mesh, closed and of flat faces, read as
/// a prism along its own axis (RE-418, RE-404).
struct MemberMesh {
    /// The mullion's index into the entities.
    index: usize,
    /// How many of its two end faces its Revit solid keeps, and which of those
    /// ends have a partner, where its curtain wall's boxes say (RE-268, RE-439).
    kept: Option<crate::partition_schema_mvp::KeptEnds>,
    /// The mesh as a prism along the mullion's axis.
    prism: Prism,
    /// Where its two end faces are, in the model's frame.
    placed: Placed,
}

/// Give each curtain mullion of `members` that holds no `NetSurfaceArea` the one
/// Revit's export writes, from its mesh (RE-404): the area of its faces along
/// its own axis and of the end faces its solid keeps
/// ([`mullion_surface_area`]). The mesh is Revit's solid, so its lateral and end
/// areas are Revit's; `kept` is RE-268's rule on the boxes of the mullion's
/// curtain wall, which is read for a mullion on any host, where the box's own
/// `NetSurfaceArea` is written only for one on a plain host. A mullion whose
/// box gave a `NetSurfaceArea` that its mesh did not contradict (RE-403) keeps
/// it. Where a mullion has a partner at an end that `kept` counts, the count
/// misses a continuation on another curtain wall, and the mullion gets none:
/// `kept` must leave every end with a partner (`partner_ends`) among the ends it
/// does not count, but for the ends at which the boxes saw the partner and kept
/// the end, as an oblique mullion or one across inside keeps it (RE-438,
/// RE-439). The mesh's two ends are matched to the boxes' by which side of the
/// mullion's axis each lies on ([`partners_the_boxes_missed`]), so that a partner
/// at the end the boxes saw none at is missed whatever lies at the other.
fn add_mullion_surface_areas(model: &mut IfcModel, members: &[MemberMesh]) {
    let mut held: BTreeMap<usize, usize> = BTreeMap::new();
    for (position, entity) in model.entities.iter().enumerate() {
        if let IfcEntity::ElementPropertySet { element, set } = entity {
            if set.name == "Qto_MemberBaseQuantities" {
                held.entry(*element).or_insert(position);
            }
        }
    }
    let placed: Vec<Placed> = members.iter().map(|member| member.placed).collect();
    let partners = partner_ends(&placed);
    for (member, partners) in members.iter().zip(partners) {
        let (Some(ends), Some(&position)) = (member.kept, held.get(&member.index)) else {
            continue;
        };
        let kept = ends.kept;
        // The partners the boxes saw at the ends they keep are no continuation they
        // missed; a partner at any other end is.
        let missed = partners_the_boxes_missed(&member.placed, partners, ends.partnered);
        if missed > usize::from(2 - kept.min(2)) {
            continue;
        }
        let Some(IfcEntity::ElementPropertySet { set, .. }) = model.entities.get_mut(position)
        else {
            continue;
        };
        if has_property(set, "NetSurfaceArea") {
            continue;
        }
        let Some(area) = mullion_surface_area(&member.prism, kept) else {
            continue;
        };
        set.properties.push(Property {
            name: "NetSurfaceArea".into(),
            value: PropertyValue::AreaSquareFeet(area),
        });
    }
}

/// What the saved mesh of a beam drawn along its line gives of its base
/// quantities (RE-423), where all its faces are planes and it is one closed
/// solid that is a prism. The quantities are lengths, areas and a volume, which
/// where the mesh is placed does not change.
fn beam_mesh_quantities(primitives: &[Primitive]) -> Option<BeamQuantities> {
    if !all_faces_flat(primitives) {
        return None;
    }
    let (vertices, triangles) = local_mesh(primitives, [0.0; 3], None);
    beam_quantities(&vertices, &triangles)
}

/// What the saved mesh of a column drawn as its type's rectangle gives of its
/// base quantities (RE-425), where all its faces are planes and it is one closed
/// solid that is a prism along the vertical (RE-424). Where the mesh is placed
/// does not change the lengths, areas and volume.
fn column_mesh_quantities(primitives: &[Primitive]) -> Option<ColumnQuantities> {
    if !all_faces_flat(primitives) {
        return None;
    }
    let (vertices, triangles) = local_mesh(primitives, [0.0; 3], None);
    column_quantities(&vertices, &triangles)
}

/// The base quantity set a framing element's mesh gives values to (#2283): a
/// beam's `Qto_BeamBaseQuantities`, or `Qto_MemberBaseQuantities` for a framing
/// element written as `IfcMember` (`IfcModel::framing_members`, `tag` its
/// ElementId). `None` for any other element.
fn framing_quantity_set(
    ifc_type: &str,
    tag: Option<&str>,
    framing_members: &BTreeSet<u32>,
) -> Option<&'static str> {
    if ifc_type.eq_ignore_ascii_case("IFCBEAM") {
        return Some("Qto_BeamBaseQuantities");
    }
    let id = tag?.parse::<u32>().ok()?;
    (ifc_type.eq_ignore_ascii_case("IFCMEMBER") && framing_members.contains(&id))
        .then_some("Qto_MemberBaseQuantities")
}

/// Give each beam of `found` (an index into the entities and what its mesh gives
/// of its base quantities) the quantities Revit's export writes for it, in the
/// base quantity set it holds or a new one, where that holds none of them
/// (RE-423): `CrossSectionArea`, `OuterSurfaceArea`, `GrossSurfaceArea`,
/// `NetSurfaceArea`, `GrossVolume` and `NetVolume`. They are taken in the order
/// of the entities, so that the sets a beam that has none gets are appended in
/// one order whichever order the elements were meshed in.
fn add_beam_quantities(model: &mut IfcModel, found: &mut [(usize, BeamQuantities)]) {
    if found.is_empty() {
        return;
    }
    found.sort_by_key(|(index, _)| *index);
    // #2283: a framing member's go in its own set.
    let set_of: BTreeMap<usize, &'static str> = found
        .iter()
        .filter_map(|(index, _)| match model.entities.get(*index) {
            Some(IfcEntity::BuildingElement {
                ifc_type,
                type_guid,
                ..
            }) => framing_quantity_set(ifc_type, type_guid.as_deref(), &model.framing_members)
                .map(|name| (*index, name)),
            _ => None,
        })
        .collect();
    let mut held: BTreeMap<usize, usize> = BTreeMap::new();
    for (position, entity) in model.entities.iter().enumerate() {
        if let IfcEntity::ElementPropertySet { element, set } = entity {
            if set_of.get(element) == Some(&set.name.as_str()) {
                held.entry(*element).or_insert(position);
            }
        }
    }
    for (index, quantities) in found.iter() {
        let Some(&set_name) = set_of.get(index) else {
            continue;
        };
        let values = [
            (
                "CrossSectionArea",
                PropertyValue::AreaSquareFeet(quantities.cross_section_area),
            ),
            (
                "OuterSurfaceArea",
                PropertyValue::AreaSquareFeet(quantities.outer_surface_area),
            ),
            (
                "GrossSurfaceArea",
                PropertyValue::AreaSquareFeet(quantities.surface_area),
            ),
            (
                "NetSurfaceArea",
                PropertyValue::AreaSquareFeet(quantities.surface_area),
            ),
            (
                "GrossVolume",
                PropertyValue::VolumeCubicFeet(quantities.volume),
            ),
            (
                "NetVolume",
                PropertyValue::VolumeCubicFeet(quantities.volume),
            ),
        ];
        match held.get(index) {
            Some(&position) => {
                if let Some(IfcEntity::ElementPropertySet { set, .. }) =
                    model.entities.get_mut(position)
                {
                    for (name, value) in values {
                        if !has_property(set, name) {
                            set.properties.push(Property {
                                name: name.into(),
                                value,
                            });
                        }
                    }
                }
            }
            None => {
                held.insert(*index, model.entities.len());
                model.entities.push(IfcEntity::ElementPropertySet {
                    element: *index,
                    set: PropertySet {
                        name: set_name.into(),
                        properties: values
                            .into_iter()
                            .map(|(name, value)| Property {
                                name: name.into(),
                                value,
                            })
                            .collect(),
                    },
                });
            }
        }
    }
}

/// Give each column of `found` (an index into the entities and what its mesh
/// gives of its base quantities) the quantities Revit's export writes for a
/// column it draws as an extrusion (RE-424): `CrossSectionArea`,
/// `OuterSurfaceArea` and `GrossVolume`, and `Length`, in the base quantity set it
/// holds. A column whose set holds none of the three gets all four, and one
/// that holds all three gets the `Length` it lacks; one that holds some of the
/// three is left as it is, because the cut-column rule writes a
/// `CrossSectionArea` and no more for a column Revit draws as a cut mesh, which has
/// no `OuterSurfaceArea` or `GrossVolume` (RE-291, RE-353). A column drawn from
/// its mesh holds the set: [`add_mesh_volumes`] gave every column whose mesh is
/// a closed solid of flat faces its `NetVolume`. A column that keeps its body,
/// the rectangle its type gives (RE-425), may hold none, and then gets the set
/// with all of them, its `NetVolume` the volume of the prism as Revit's is of an
/// extrusion. A value a column holds is never replaced.
fn add_column_quantities(model: &mut IfcModel, found: &mut [(usize, ColumnQuantities)]) {
    if found.is_empty() {
        return;
    }
    found.sort_by_key(|(index, _)| *index);
    let mut held: BTreeMap<usize, usize> = BTreeMap::new();
    for (position, entity) in model.entities.iter().enumerate() {
        if let IfcEntity::ElementPropertySet { element, set } = entity {
            if set.name == "Qto_ColumnBaseQuantities" {
                held.entry(*element).or_insert(position);
            }
        }
    }
    for (index, quantities) in found.iter() {
        let section = [
            (
                "CrossSectionArea",
                PropertyValue::AreaSquareFeet(quantities.cross_section_area),
            ),
            (
                "OuterSurfaceArea",
                PropertyValue::AreaSquareFeet(quantities.outer_surface_area),
            ),
            (
                "GrossVolume",
                PropertyValue::VolumeCubicFeet(quantities.volume),
            ),
        ];
        let rest = [
            (
                "Length",
                PropertyValue::PositiveLengthFeet(quantities.length),
            ),
            (
                "NetVolume",
                PropertyValue::VolumeCubicFeet(quantities.volume),
            ),
        ];
        let Some(&position) = held.get(index) else {
            held.insert(*index, model.entities.len());
            model.entities.push(IfcEntity::ElementPropertySet {
                element: *index,
                set: PropertySet {
                    name: "Qto_ColumnBaseQuantities".into(),
                    properties: section
                        .into_iter()
                        .chain(rest)
                        .map(|(name, value)| Property {
                            name: name.into(),
                            value,
                        })
                        .collect(),
                },
            });
            continue;
        };
        let Some(IfcEntity::ElementPropertySet { set, .. }) = model.entities.get_mut(position)
        else {
            continue;
        };
        let held_of_three = section
            .iter()
            .filter(|(name, _)| has_property(set, name))
            .count();
        let wanted = match held_of_three {
            0 => section.into_iter().chain(rest).collect::<Vec<_>>(),
            3 => rest.into_iter().collect::<Vec<_>>(),
            _ => continue,
        };
        for (name, value) in wanted {
            if !has_property(set, name) {
                set.properties.push(Property {
                    name: name.into(),
                    value,
                });
            }
        }
    }
}

/// Give the `Span` of each mullion of `moved` (an index into the entities and its
/// new `Length`, feet) the same length, as it has at the record (RE-418).
fn follow_mesh_span(model: &mut IfcModel, moved: &[(usize, f64)]) {
    if moved.is_empty() {
        return;
    }
    let lengths: BTreeMap<usize, f64> = moved.iter().copied().collect();
    for entity in &mut model.entities {
        let IfcEntity::ElementPropertySet { element, set } = entity else {
            continue;
        };
        let Some(&length) = lengths.get(&*element) else {
            continue;
        };
        if set.name != "Pset_MemberCommon" {
            continue;
        }
        for property in &mut set.properties {
            if property.name == "Span" {
                property.value = PropertyValue::PositiveLengthFeet(length);
            }
        }
    }
}

/// How far a wall's held `NetVolume` may differ from the volume of its mesh,
/// relative to the mesh's, and still be the solid's (RE-405): the mesh's corners
/// are single precision, which moves the volume of a small wall at 190 ft by
/// about 1e-4 of it (RE-388).
const WALL_BOX_MESH_TOLERANCE: f64 = 1e-3;

/// How far the vertical span of a wall's mesh may differ from the height of its
/// body, feet, and still confirm it (RE-405): the span is within 1e-4 ft of
/// Revit's `Height` on every wall of the BIM4LCA office (RE-388), and the
/// smallest difference between a body's height and Revit's measured on the
/// BIM4LCA housing is 0.11 ft.
const WALL_HEIGHT_AGREE_FEET: f64 = 5e-4;

/// How far, radians, an element's turn may lie off its wall's own axes for its
/// rectangle's corners to give that element's extent in the wall's frame: a
/// rectangle turned with the wall, or across it (#1046).
const OPENING_TURN_TOLERANCE: f64 = 1e-6;

/// How far, feet, a corner of a wall opening's outline may lie off the
/// rectangle its ranges make and the outline still be that rectangle (#1046).
const OUTLINE_CORNER_TOLERANCE_FEET: f64 = 1e-6;

/// A wall's own axes and the openings rvt-rs cuts in it (#1046).
struct WallOpenings {
    frame: WallFrame,
    boxes: Vec<OpeningBox>,
}

/// #1046: each wall's frame, by its index in `model.entities`, and the boxes of
/// the openings written in it: the rectangle of every element the wall hosts,
/// with the axis across the wall cut to the wall's thickness, placed on that
/// element's own placement and extruded up its height, as the writer emits it
/// (#227, RE-84), and the rectangle of every opening rvt-rs cuts through the wall
/// with nothing filling it (`WallCutOpening`). A wall whose element is not read,
/// and an opening whose turn is not one of its wall's, is left out, so the wall
/// gets no areas of the mesh for them.
fn wall_frame_and_openings(model: &IfcModel) -> BTreeMap<usize, WallOpenings> {
    let mut out: BTreeMap<usize, WallOpenings> = BTreeMap::new();
    for (index, entity) in model.entities.iter().enumerate() {
        let IfcEntity::BuildingElement {
            rotation_radians, ..
        } = entity
        else {
            continue;
        };
        if entity.is_drawn_as_wall() {
            out.insert(
                index,
                WallOpenings {
                    frame: WallFrame {
                        turn: rotation_radians.unwrap_or(0.0),
                    },
                    boxes: Vec::new(),
                },
            );
        }
    }
    for (index, entity) in model.entities.iter().enumerate() {
        let IfcEntity::BuildingElement {
            host_element_index: Some(host),
            location_feet: Some(location),
            rotation_radians,
            extrusion: Some(body),
            solid_shape: None,
            ..
        } = entity
        else {
            continue;
        };
        // Only a body of a plain rectangle is the opening the writer emits
        // from it; a profile or a solid of another shape explains nothing.
        if body.profile_override.is_some() {
            continue;
        }
        let Some(hosted) = out.get_mut(host) else {
            continue;
        };
        let turn = rotation_radians.unwrap_or(0.0) - hosted.frame.turn;
        if (2.0 * turn).sin().abs() > OPENING_TURN_TOLERANCE {
            continue;
        }
        let cut = model.opening_cuts.get(&index);
        let [x_dim, y_dim] = cut.map_or([body.width_feet, body.depth_feet], |cut| {
            [cut.x_dim_feet, cut.y_dim_feet]
        });
        let [cx, cy] = cut.map_or([0.0, 0.0], |cut| cut.centre_feet);
        // `z_range_feet` is where the opening starts and how high it is (RE-93),
        // as the writer extrudes it: its top is `start + height`, so the start
        // is added once, below.
        let [start, height] = cut
            .and_then(|cut| cut.z_range_feet)
            .unwrap_or([0.0, body.height_feet]);
        let (sin, cos) = rotation_radians.unwrap_or(0.0).sin_cos();
        let corners =
            [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]].map(|[side_x, side_y]| {
                let (px, py) = (cx + side_x * x_dim / 2.0, cy + side_y * y_dim / 2.0);
                [
                    location[0] + px * cos - py * sin,
                    location[1] + px * sin + py * cos,
                ]
            });
        let opening = OpeningBox {
            corners,
            heights: [location[2] + start, location[2] + start + height],
        };
        if opening
            .corners
            .iter()
            .flatten()
            .chain(&opening.heights)
            .all(|value| value.is_finite())
        {
            hosted.boxes.push(opening);
        }
    }
    // The openings rvt-rs cuts in a wall with nothing filling them (#1165,
    // RE-321): a rectangle in the wall's vertical plane, along an axis turned
    // with the wall's, extruded through it. A recess does not pass through, so
    // its back face is no jamb, and an outline that is not a rectangle makes
    // faces no box explains: both are left out.
    for entity in &model.entities {
        let IfcEntity::WallCutOpening {
            host,
            outline_feet,
            axis_turn_radians,
            plane_offset_feet,
            thickness_feet,
            recess: false,
            ..
        } = entity
        else {
            continue;
        };
        let Some(IfcEntity::BuildingElement {
            location_feet: Some(location),
            rotation_radians,
            ..
        }) = model.entities.get(*host)
        else {
            continue;
        };
        let Some(hosted) = out.get_mut(host) else {
            continue;
        };
        if (2.0 * axis_turn_radians).sin().abs() > OPENING_TURN_TOLERANCE {
            continue;
        }
        let Some((along, up)) = outline_rectangle(outline_feet) else {
            continue;
        };
        let left = [
            plane_offset_feet - thickness_feet / 2.0,
            plane_offset_feet + thickness_feet / 2.0,
        ];
        let (sin, cos) = (rotation_radians.unwrap_or(0.0) + axis_turn_radians).sin_cos();
        let corners = [
            [along[0], left[0]],
            [along[1], left[0]],
            [along[1], left[1]],
            [along[0], left[1]],
        ]
        .map(|[a, l]| {
            [
                location[0] + a * cos - l * sin,
                location[1] + a * sin + l * cos,
            ]
        });
        let opening = OpeningBox {
            corners,
            heights: [location[2] + up[0], location[2] + up[1]],
        };
        if opening
            .corners
            .iter()
            .flatten()
            .chain(&opening.heights)
            .all(|value| value.is_finite())
        {
            hosted.boxes.push(opening);
        }
    }
    out
}

/// The ranges, feet, of the outline `outline` along its first axis and its
/// second, where it is a rectangle on them: four corners, each at an end of
/// both ranges and no two at the same. `None` for any other outline.
fn outline_rectangle(outline: &[(f64, f64)]) -> Option<([f64; 2], [f64; 2])> {
    let [_, _, _, _] = outline else {
        return None;
    };
    let fold = |pick: fn(&(f64, f64)) -> f64| {
        outline
            .iter()
            .map(pick)
            .fold([f64::INFINITY, f64::NEG_INFINITY], |[low, high], v| {
                [low.min(v), high.max(v)]
            })
    };
    let (x, y) = (fold(|p| p.0), fold(|p| p.1));
    let at_end = |v: f64, range: [f64; 2]| {
        (v - range[0]).abs() <= OUTLINE_CORNER_TOLERANCE_FEET
            || (v - range[1]).abs() <= OUTLINE_CORNER_TOLERANCE_FEET
    };
    let corners: BTreeSet<(bool, bool)> = outline
        .iter()
        .map(|&(px, py)| {
            (
                (px - x[0]).abs() <= OUTLINE_CORNER_TOLERANCE_FEET,
                (py - y[0]).abs() <= OUTLINE_CORNER_TOLERANCE_FEET,
            )
        })
        .collect();
    (x[1] - x[0] > OUTLINE_CORNER_TOLERANCE_FEET
        && y[1] - y[0] > OUTLINE_CORNER_TOLERANCE_FEET
        && corners.len() == 4
        && outline
            .iter()
            .all(|&(px, py)| at_end(px, x) && at_end(py, y)))
    .then_some((x, y))
}

/// Give each wall of `found` (an index into the entities and what the mesh
/// Revit saved for it gives) the quantities Revit's export writes from its
/// solid, in the base quantity set it holds, where that holds none of them
/// (RE-388): `NetVolume`, and, of a wall with no more than four vertical faces
/// or of one whose mesh is a vertical prism less the openings cut in it and
/// whose base is not attached (#1046), `NetSideArea` and, where its two sides
/// agree on it, `GrossSideArea` and, the wall type's `Width` times it,
/// `GrossVolume`
/// (revit-ifc's `PropertyUtil.CreateWallBaseQuantities`, CLEANROOM.md source 5,
/// RE-270). A wall with no base quantity set, as a wall Revit's export writes
/// none for may be, gets none.
///
/// The quantities of a wall's box (RE-270, RE-293) hold only where the box is
/// the solid (RE-405). A wall whose held `NetVolume` is not the mesh's, by more
/// than [`WALL_BOX_MESH_TOLERANCE`] of it, is a box that is not Revit's solid (a
/// wall joined at an angle, whose footprint is a pentagon, or a box longer than
/// the wall): the quantities taken from the box are dropped, and the mesh gives
/// those it can. The footprint stays where the mesh's vertical span is not the
/// box's height, which says the wall is cut in height and not in plan. A
/// `Height` is the box's, and is written for a wall that gets its areas, where
/// the mesh's vertical span confirms it and is dropped where the span does not
/// (a wall whose lower part a door as wide as the wall cuts away).
///
/// `box_heights` gives that height for a wall whose box the mesh has replaced
/// (RE-520), so that its quantities are those it would have as the box.
///
/// A wall of one layer that has the areas has a `GrossFootprintArea` too, its plan's area, and
/// one with a sloped top and a mitred end has none of them (RE-569). [`measure_along_axes`] gives a
/// layered wall its own.
///
/// A wall of one layer that has a `Height` or that footprint has a `Length` too: how long its plan
/// is along its line (RE-601). Revit writes the length of the line cut back at the wall's joins, and
/// on all 497 such walls of three projects that's how long the body is. On others of one layer it
/// writes the whole line's.
fn add_wall_quantities(
    model: &mut IfcModel,
    found: &[(usize, WallMeshQuantities, Option<usize>)],
    box_heights: &BTreeMap<usize, f64>,
) {
    if found.is_empty() {
        return;
    }
    let mut held: BTreeMap<usize, usize> = BTreeMap::new();
    for (position, entity) in model.entities.iter().enumerate() {
        if let IfcEntity::ElementPropertySet { element, set } = entity {
            if set.name == "Qto_WallBaseQuantities" {
                held.entry(*element).or_insert(position);
            }
        }
    }
    for (index, quantities, layers) in found {
        let Some(&position) = held.get(index) else {
            continue;
        };
        let one_layer = *layers == Some(1);
        let sides = quantities
            .sides
            .filter(|_| !(one_layer && quantities.sloped_and_mitred));
        let plan = one_layer
            .then(|| confirmed_plan(model, *index, quantities))
            .flatten();
        let body_height = box_heights
            .get(index)
            .copied()
            .or_else(|| wall_body_height(model, *index));
        let Some(IfcEntity::ElementPropertySet { set, .. }) = model.entities.get_mut(position)
        else {
            continue;
        };
        let height_agrees = body_height
            .map(|height| (quantities.height_feet - height).abs() <= WALL_HEIGHT_AGREE_FEET);
        let held_volume = set
            .properties
            .iter()
            .find_map(|property| match &property.value {
                PropertyValue::VolumeCubicFeet(volume) if property.name == "NetVolume" => {
                    Some(*volume)
                }
                _ => None,
            });
        if held_volume.is_some_and(|held| {
            (held - quantities.net_volume).abs() > WALL_BOX_MESH_TOLERANCE * quantities.net_volume
        }) {
            // The footprint is the plan's: a box whose height the mesh does not
            // have (a wall cut away from below or above) may still have Revit's.
            let keep_footprint = height_agrees == Some(false);
            set.properties
                .retain(|property| match property.name.as_str() {
                    "NetVolume" | "NetSideArea" | "GrossSideArea" | "GrossVolume" => false,
                    "GrossFootprintArea" => keep_footprint,
                    _ => true,
                });
        }
        // RE-621: to Revit a wall of one layer with a notch is no extrusion. It has no `Height` in
        // its export, no footprint, and the whole line's length.
        let notched = one_layer && quantities.notched && box_heights.contains_key(index);
        if let Some(height) = body_height {
            if height_agrees == Some(false) || notched {
                set.properties.retain(|property| property.name != "Height");
            } else if sides.is_some() && !has_property(set, "Height") {
                set.properties.push(Property {
                    name: "Height".into(),
                    value: PropertyValue::PositiveLengthFeet(height),
                });
            }
        }
        let width = set
            .properties
            .iter()
            .find_map(|property| match &property.value {
                PropertyValue::PositiveLengthFeet(width) if property.name == "Width" => {
                    Some(*width)
                }
                _ => None,
            });
        let footprint = plan
            .and_then(|plan| plan.rectangle_area)
            .filter(|_| sides.is_some());
        let length = plan
            .filter(|_| footprint.is_some() || has_property(set, "Height"))
            .zip(width)
            .and_then(|(plan, width)| plan.length_feet(width));
        if let Some(length) = length {
            set.properties
                .retain(|property| match (property.name.as_str(), &property.value) {
                    ("Length", PropertyValue::PositiveLengthFeet(held)) => {
                        (held - length).abs() <= PLAN_AGREES_FEET
                    }
                    _ => true,
                });
            if !has_property(set, "Length") {
                set.properties.push(Property {
                    name: "Length".into(),
                    value: PropertyValue::PositiveLengthFeet(length),
                });
            }
        }
        let mut add = |name: &str, value: PropertyValue| {
            if !has_property(set, name) {
                set.properties.push(Property {
                    name: name.into(),
                    value,
                });
            }
        };
        add(
            "NetVolume",
            PropertyValue::VolumeCubicFeet(quantities.net_volume),
        );
        let Some(sides) = sides else {
            continue;
        };
        add("NetSideArea", PropertyValue::AreaSquareFeet(sides.net));
        if let Some(area) = footprint {
            add("GrossFootprintArea", PropertyValue::AreaSquareFeet(area));
        }
        if let Some(gross) = sides.gross {
            add("GrossSideArea", PropertyValue::AreaSquareFeet(gross));
            if let Some(width) = width {
                add("GrossVolume", PropertyValue::VolumeCubicFeet(width * gross));
            }
        }
    }
}

/// Give each wall of `found` that has a `Height` and side areas the length of its `Axis` as its
/// `Length`, and the area of its plan as its `GrossFootprintArea` (RE-621): that length times its
/// thickness, less what a mitre takes off its ends. One without side areas has them where its ends
/// are square and its top or its base is that whole plan, and one with a sloped top and a mitred
/// end has neither (RE-569).
///
/// That's what Revit's export writes wherever it draws a wall as one solid: its line cut back at
/// its joins. Its Reference View draws a wall of several layers one layer at a time and then has
/// the whole line's length there, which isn't how long the wall is. So a layered wall keeps no
/// other `Length` than its `Axis`'s.
fn measure_along_axes(
    model: &mut IfcModel,
    found: &[(usize, WallMeshQuantities, Option<usize>)],
    plans: &BTreeMap<usize, wall_axes::Plan>,
) {
    let found: BTreeMap<usize, (&WallMeshQuantities, bool)> = found
        .iter()
        .map(|(index, mesh, layers)| (*index, (mesh, layers.is_some_and(|layers| layers > 1))))
        .collect();
    for entity in &mut model.entities {
        let IfcEntity::ElementPropertySet { element, set } = entity else {
            continue;
        };
        if set.name != "Qto_WallBaseQuantities" {
            continue;
        }
        let (Some(plan), Some(&(mesh, layered))) = (plans.get(element), found.get(element)) else {
            continue;
        };
        let length = plan.along_feet[1] - plan.along_feet[0];
        let feet = |name: &str| {
            set.properties
                .iter()
                .find_map(|property| match property.value {
                    PropertyValue::PositiveLengthFeet(feet) if property.name == name => Some(feet),
                    _ => None,
                })
        };
        let width = feet("Height").and(feet("Width"));
        let area = width.and_then(|width| {
            let whole =
                (mesh.plan_area - length * width).abs() <= PLAN_AGREES_FEET * (length + width);
            let square = plan.mitres_feet <= PLAN_AGREES_FEET;
            let known = mesh.sides.is_some() || square && whole;
            let as_thick = (plan.thickness_feet - width).abs() <= PLAN_AGREES_FEET;
            (known && as_thick && !mesh.sloped_and_mitred)
                .then_some((length - plan.mitres_feet) * width)
        });
        let another = feet("Length").is_some_and(|held| (held - length).abs() > PLAN_AGREES_FEET);
        if layered && another {
            set.properties.retain(|property| property.name != "Length");
        }
        let Some(area) = area else {
            continue;
        };
        for (name, value) in [
            ("Length", PropertyValue::PositiveLengthFeet(length)),
            ("GrossFootprintArea", PropertyValue::AreaSquareFeet(area)),
        ] {
            if !has_property(set, name) {
                set.properties.push(Property {
                    name: name.into(),
                    value,
                });
            }
        }
    }
}

/// Take back the `Length` of each wall that isn't as long as the mesh saved for it, or that has no
/// mesh in `found` (RE-593).
fn keep_lengths_of_meshes(
    model: &mut IfcModel,
    found: &[(usize, WallMeshQuantities, Option<usize>)],
) {
    let plans: BTreeMap<usize, [f64; 2]> = found
        .iter()
        .map(|(index, mesh, _)| (*index, mesh.plan_feet))
        .collect();
    let near = |a: f64, b: f64| (a - b).abs() <= PLAN_AGREES_FEET;
    for entity in &mut model.entities {
        let IfcEntity::ElementPropertySet { element, set } = entity else {
            continue;
        };
        if set.name != "Qto_WallBaseQuantities" {
            continue;
        }
        let feet = |name: &str| {
            set.properties
                .iter()
                .find_map(|property| match property.value {
                    PropertyValue::PositiveLengthFeet(feet) if property.name == name => Some(feet),
                    _ => None,
                })
        };
        // A wall drawn from its record's box can have its thickness first.
        let as_long = feet("Length")
            .zip(feet("Width"))
            .zip(plans.get(element))
            .is_some_and(|((length, width), &[first, second])| {
                near(first, length) && near(second, width)
                    || near(second, length) && near(first, width)
            });
        if !as_long {
            set.properties.retain(|property| property.name != "Length");
        }
    }
}

/// How far the length and the thickness of a wall's mesh may lie from those of the plan it's
/// drawn from, feet, for the plan to be Revit's (RE-569). The mesh's corners are single
/// precision, which is 6e-5 ft at 1,000 ft; the nearest plan that isn't Revit's is 7.5e-4 ft
/// longer.
const PLAN_AGREES_FEET: f64 = 2e-4;

/// The plan that a wall is drawn from, along the axes of its body.
#[derive(Clone, Copy)]
struct WallPlan {
    /// Its two sides, feet, a mitred end's to its tip.
    sides: [f64; 2],
    /// Its area, square feet, where it's a rectangle. A mitred end is as long as a square one and
    /// has less.
    rectangle_area: Option<f64>,
}

impl WallPlan {
    /// How long it is along the wall, feet, where its other side is `width`, the thickness of the
    /// wall's type. A wall drawn from its record's box can have that one first.
    fn length_feet(&self, width: f64) -> Option<f64> {
        let [first, second] = self.sides;
        let is_width = |side: f64| (side - width).abs() <= PLAN_AGREES_FEET;
        if is_width(second) {
            Some(first)
        } else {
            is_width(first).then_some(second)
        }
    }
}

/// The plan that the wall at `index` is drawn from, where `mesh` is as long and as thick. Its area
/// is given only where `mesh` has the same at its top or its base.
fn confirmed_plan(model: &IfcModel, index: usize, mesh: &WallMeshQuantities) -> Option<WallPlan> {
    let IfcEntity::BuildingElement {
        extrusion: Some(body),
        ..
    } = model.entities.get(index)?
    else {
        return None;
    };
    let (ring, holes) = extrusion_rings(body)?;
    let range = |axis: fn(&(f64, f64)) -> f64| {
        let (low, high) = ring
            .iter()
            .map(axis)
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), at| {
                (low.min(at), high.max(at))
            });
        high - low
    };
    let sides = [range(|p| p.0), range(|p| p.1)];
    let area = sides[0] * sides[1];
    let as_large = sides
        .iter()
        .zip(&mesh.plan_feet)
        .all(|(side, mesh)| (side - mesh).abs() <= PLAN_AGREES_FEET);
    if !(area.is_finite() && area > 0.0 && as_large) {
        return None;
    }
    let rectangle = holes.is_empty()
        && (signed_area(&ring).abs() - area).abs() <= 1e-9 * area
        && (mesh.plan_area - area).abs() <= PLAN_AGREES_FEET * (sides[0] + sides[1]);
    Some(WallPlan {
        sides,
        rectangle_area: rectangle.then_some(area),
    })
}

/// Give each curtain panel of `widths` (an index into the entities and the
/// longer horizontal side, feet, of the box its body was drawn from a mesh as)
/// the `Width` of its `Qto_PlateBaseQuantities`, where that holds none
/// (RE-396). Revit's export writes it on the panels it draws as a box and on no
/// other, and `add_mesh_volumes` has made the set by now for each of these.
fn add_plate_widths(model: &mut IfcModel, widths: &[(usize, f64)]) {
    if widths.is_empty() {
        return;
    }
    let mut held: BTreeMap<usize, usize> = BTreeMap::new();
    for (position, entity) in model.entities.iter().enumerate() {
        if let IfcEntity::ElementPropertySet { element, set } = entity {
            if set.name == "Qto_PlateBaseQuantities" {
                held.entry(*element).or_insert(position);
            }
        }
    }
    for &(index, width) in widths {
        let Some(&position) = held.get(&index) else {
            continue;
        };
        if let Some(IfcEntity::ElementPropertySet { set, .. }) = model.entities.get_mut(position) {
            if !has_property(set, "Width") {
                set.properties.push(Property {
                    name: "Width".into(),
                    value: PropertyValue::LengthFeet(width),
                });
            }
        }
    }
}

/// The coverings of `model` (by ElementId) that hold no
/// `Qto_CoveringBaseQuantities.GrossArea`: an `IfcCovering` whose `RevitClass`
/// is `class` (#1209). Of `Ceiling`, they are the ceilings
/// `add_ceiling_quantities` leaves out: those a step cuts, and the uncut ones
/// whose sketch it does not read. Of `FamilyInstance`, they are the family
/// instances Revit writes as `IfcCovering` `ROOFING` (ventilation units, snow
/// guards, downpipes and their casings on the BIM4LCA office and housing).
/// rvt-rs writes a ceiling sketched in pieces as one covering per piece, all
/// with its ElementId (#331), where Revit's export writes one covering: such a
/// ceiling is listed only where none of its coverings holds `GrossArea`, its
/// own covering first and its pieces after it, in the order they were written.
fn coverings_without_area(
    model: &IfcModel,
    wholes: &BTreeSet<usize>,
    scope: SavedMeshScope,
    class: &str,
) -> BTreeMap<u64, Vec<usize>> {
    let with_area: BTreeSet<usize> = model
        .entities
        .iter()
        .filter_map(|entity| match entity {
            IfcEntity::ElementPropertySet { element, set }
                if set.name == "Qto_CoveringBaseQuantities" && has_property(set, "GrossArea") =>
            {
                Some(*element)
            }
            _ => None,
        })
        .collect();
    let mut out: BTreeMap<u64, Vec<usize>> = BTreeMap::new();
    let mut ids_with_area: BTreeSet<u64> = BTreeSet::new();
    for (index, entity) in model.entities.iter().enumerate() {
        let IfcEntity::BuildingElement {
            ifc_type,
            type_guid: Some(tag),
            property_set: Some(set),
            ..
        } = entity
        else {
            continue;
        };
        if ifc_type != "IFCCOVERING"
            || !scope.includes(ifc_type)
            || wholes.contains(&index)
            || !has_text_property(set, "RevitClass", class)
        {
            continue;
        }
        let Ok(id) = tag.parse::<u64>() else {
            continue;
        };
        if with_area.contains(&index) {
            ids_with_area.insert(id);
        } else {
            out.entry(id).or_default().push(index);
        }
    }
    out.retain(|id, _| !ids_with_area.contains(id));
    out
}

/// The area of a ceiling's saved face where it is one piece (#1209): the
/// largest upward and the largest downward horizontal face of `primitives`,
/// each the triangles at one height (0.001 ft) whose outward normal is
/// vertical, must each be one connected piece (triangles sharing a vertex
/// 1e-6 ft apart), and the two must be the same area to 0.1%. Revit's export
/// gives such a ceiling that area as its `GrossArea` on all 370 one-piece
/// ceilings of the eight BIM4LCA office and housing files, cut or uncut. On a
/// ceiling in pieces it gives one piece's, and not always the largest
/// ([`first_piece_face_area`]); a sloped ceiling, which has no horizontal
/// face, gets none. The holes in the face are counted in (RE-620).
fn one_piece_face_area(primitives: &[Primitive]) -> Option<f64> {
    const SAME_AREA: f64 = 1e-3;
    type Level = Vec<[[f64; 3]; 3]>;
    let mut levels: BTreeMap<(i64, bool), (f64, Level)> = BTreeMap::new();
    for primitive in primitives {
        for triangle in horizontal_triangles(primitive).into_iter().flatten() {
            let level = levels
                .entry((triangle.height, triangle.up))
                .or_insert_with(|| (0.0, Vec::new()));
            level.0 += triangle.area;
            level.1.push(triangle.corners);
        }
    }
    let largest = |up: bool| {
        levels
            .iter()
            .filter(|((_, direction), _)| *direction == up)
            .max_by(|x, y| x.1.0.total_cmp(&y.1.0))
            .map(|(_, level)| level)
    };
    let (upper, lower) = (largest(true)?, largest(false)?);
    if pieces(&upper.1) != 1 || pieces(&lower.1) != 1 {
        return None;
    }
    if (upper.0 - lower.0).abs() > SAME_AREA * upper.0.max(lower.0) {
        return None;
    }
    Some(lower.0 + mesh_outlines::holes(&lower.1)?)
}

/// A horizontal triangle of a saved mesh: its height (0.001 ft), whether its
/// outward normal points up, its corners, counterclockwise as seen from outside, and its area.
struct Horizontal {
    height: i64,
    up: bool,
    corners: [[f64; 3]; 3],
    area: f64,
}

/// Each triangle of `primitive`, in order, where its outward normal is
/// vertical to 0.999 (none where it is not, has no area or names a vertex the
/// primitive lacks). The direction of a triangle is its winding turned outward
/// by its saved normals, where the primitive has one per vertex.
fn horizontal_triangles(primitive: &Primitive) -> Vec<Option<Horizontal>> {
    const HORIZONTAL: f64 = 0.999;
    let oriented = primitive.normals.len() == primitive.vertices.len();
    primitive
        .triangles
        .iter()
        .map(|triangle| {
            let corners = triangle.map(|i| primitive.vertices.get(i as usize).copied());
            let [Some(a), Some(b), Some(c)] = corners else {
                return None;
            };
            let mut corners = [a, b, c];
            let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
            let mut normal = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            let length =
                (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
            if !length.is_finite() || length < 1e-12 {
                return None;
            }
            if oriented {
                let outward = triangle.iter().fold([0.0; 3], |sum, i| {
                    let n = primitive.normals[*i as usize];
                    [sum[0] + n[0], sum[1] + n[1], sum[2] + n[2]]
                });
                if normal[0] * outward[0] + normal[1] * outward[1] + normal[2] * outward[2] < 0.0 {
                    normal = [-normal[0], -normal[1], -normal[2]];
                    corners.swap(1, 2);
                }
            }
            (normal[2].abs() / length >= HORIZONTAL).then(|| Horizontal {
                height: (a[2] * 1000.0).round() as i64,
                up: normal[2] > 0.0,
                corners,
                area: length / 2.0,
            })
        })
        .collect()
}

/// The area of a ceiling's piece that Revit's export names, where its saved
/// face is in pieces (#1209, RE-486). revit-ifc 24.2's `BodyExporter.ExportBody`
/// sets the body's `ScaledArea` from each extrusion as it creates it, so a
/// ceiling in pieces gets the area of the piece it creates last as its
/// `GrossArea`. The saved mesh stores the slab one face per primitive, the
/// pieces as connected parts of each face (triangles sharing a vertex 1e-6 ft
/// apart). The part of the first primitive that holds its first triangle is
/// Revit's piece on all 78 ceilings in pieces of the four BIM4LCA office
/// files (73 uncut, 5 cut), where the largest piece is Revit's on 45. The
/// first primitive must be one horizontal face, every triangle at
/// one height facing one way, in more than one part. A horizontal face facing
/// the other way must hold a part of the same area to 0.1%. Anything else
/// gets none. The holes in the piece are counted in (RE-620).
fn first_piece_face_area(primitives: &[Primitive]) -> Option<f64> {
    const SAME_AREA: f64 = 1e-3;
    let first = primitives.first()?;
    let face: Vec<Horizontal> = horizontal_triangles(first)
        .into_iter()
        .collect::<Option<Vec<Horizontal>>>()?;
    let (height, up) = face.first().map(|t| (t.height, t.up))?;
    if face.iter().any(|t| t.height != height || t.up != up) {
        return None;
    }
    let corners: Vec<[[f64; 3]; 3]> = face.iter().map(|t| t.corners).collect();
    let roots = part_roots(&corners);
    if roots.iter().collect::<BTreeSet<_>>().len() < 2 {
        return None;
    }
    let piece: Vec<&Horizontal> = face
        .iter()
        .zip(&roots)
        .filter(|(_, root)| **root == roots[0])
        .map(|(t, _)| t)
        .collect();
    let area: f64 = piece.iter().map(|t| t.area).sum();
    let mut opposite: BTreeMap<i64, Vec<Horizontal>> = BTreeMap::new();
    for primitive in &primitives[1..] {
        for triangle in horizontal_triangles(primitive).into_iter().flatten() {
            if triangle.up != up {
                opposite.entry(triangle.height).or_default().push(triangle);
            }
        }
    }
    let matched = opposite.values().any(|level| {
        let corners: Vec<[[f64; 3]; 3]> = level.iter().map(|t| t.corners).collect();
        let mut parts: BTreeMap<usize, f64> = BTreeMap::new();
        for (triangle, root) in level.iter().zip(part_roots(&corners)) {
            *parts.entry(root).or_insert(0.0) += triangle.area;
        }
        parts
            .values()
            .any(|part| (part - area).abs() <= SAME_AREA * part.max(area))
    });
    if !matched {
        return None;
    }
    let corners: Vec<[[f64; 3]; 3]> = piece.iter().map(|t| t.corners).collect();
    Some(area + mesh_outlines::holes(&corners)?)
}

/// Whether `primitives` make one connected part (#1209). A family instance
/// that Revit writes as a covering is given the area of the extrusion its body
/// was exported as (revit-ifc 24.2's `GrossAreaCalculator`). Where the body is
/// one part with one-piece faces, that area is its face's, on all 72 such
/// coverings of the BIM4LCA office and housing with Revit's export. A body of
/// several solids, such as a vent's plate and duct, is given one solid's
/// instead (0.338 ft² against a face of 1.012 ft²), so it gets none.
fn one_part(primitives: &[Primitive]) -> bool {
    let triangles: Vec<[[f64; 3]; 3]> = primitives
        .iter()
        .flat_map(|primitive| {
            primitive.triangles.iter().filter_map(|triangle| {
                match triangle.map(|i| primitive.vertices.get(i as usize).copied()) {
                    [Some(a), Some(b), Some(c)] => Some([a, b, c]),
                    _ => None,
                }
            })
        })
        .collect();
    !triangles.is_empty() && pieces(&triangles) == 1
}

/// How many connected parts `triangles` make, two triangles joined where they
/// share a vertex 1e-6 ft apart.
fn pieces(triangles: &[[[f64; 3]; 3]]) -> usize {
    part_roots(triangles)
        .into_iter()
        .collect::<BTreeSet<usize>>()
        .len()
}

/// The connected part of each of `triangles`, as one triangle index per part,
/// two triangles joined where they share a vertex 1e-6 ft apart.
fn part_roots(triangles: &[[[f64; 3]; 3]]) -> Vec<usize> {
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    let key = |p: [f64; 3]| p.map(|v| (v * 1e6).round() as i64);
    let mut parent: Vec<usize> = (0..triangles.len()).collect();
    let mut seen: BTreeMap<[i64; 3], usize> = BTreeMap::new();
    for (index, corners) in triangles.iter().enumerate() {
        for corner in corners {
            match seen.get(&key(*corner)) {
                Some(&other) => {
                    let (a, b) = (root(&mut parent, index), root(&mut parent, other));
                    if a != b {
                        parent[a] = b;
                    }
                }
                None => {
                    seen.insert(key(*corner), index);
                }
            }
        }
    }
    (0..triangles.len())
        .map(|index| root(&mut parent, index))
        .collect()
}

/// Give each covering of `found` (an index into the entities and the area of
/// its saved face, or of the piece of it Revit names) the `GrossArea` of its
/// `Qto_CoveringBaseQuantities` (#1209),
/// in the set it holds or a new one. A value a covering holds is never
/// replaced.
fn add_covering_areas(model: &mut IfcModel, found: &[(usize, f64)]) {
    if found.is_empty() {
        return;
    }
    let mut held: BTreeMap<usize, usize> = BTreeMap::new();
    for (position, entity) in model.entities.iter().enumerate() {
        if let IfcEntity::ElementPropertySet { element, set } = entity {
            if set.name == "Qto_CoveringBaseQuantities" {
                held.entry(*element).or_insert(position);
            }
        }
    }
    for &(index, area) in found {
        let gross = Property {
            name: "GrossArea".into(),
            value: PropertyValue::AreaSquareFeet(area),
        };
        match held.get(&index) {
            Some(&position) => {
                if let Some(IfcEntity::ElementPropertySet { set, .. }) =
                    model.entities.get_mut(position)
                {
                    if !has_property(set, "GrossArea") {
                        set.properties.push(gross);
                    }
                }
            }
            None => {
                held.insert(index, model.entities.len());
                model.entities.push(IfcEntity::ElementPropertySet {
                    element: index,
                    set: PropertySet {
                        name: "Qto_CoveringBaseQuantities".into(),
                        properties: vec![gross],
                    },
                });
            }
        }
    }
}

/// Whether `set` has a property called `name`.
fn has_property(set: &PropertySet, name: &str) -> bool {
    set.properties.iter().any(|property| property.name == name)
}

/// Whether `set` has the text property `name` with the value `text`.
fn has_text_property(set: &PropertySet, name: &str, text: &str) -> bool {
    set.properties.iter().any(|property| {
        property.name == name && matches!(&property.value, PropertyValue::Text(t) if t == text)
    })
}

/// Whether a wall's body is a plain extrusion, one with RE-320's stepped top,
/// which a saved mesh includes, or one whose layers interlock with another wall's
/// over a part of its height (RE-521). A base cut at a floor (#1384) is neither.
fn plain_or_stepped(solid_shape: &Option<SolidShape>, property_set: &Option<PropertySet>) -> bool {
    match (solid_shape, property_set) {
        (None, Some(set)) => !has_property(set, WALL_BASE_SOURCE_PROPERTY),
        (Some(_), Some(set)) => {
            (has_text_property(set, "BodyHeightSource", WALL_TOP_STEPPED_BODY_HEIGHT_SOURCE)
                || has_property(set, WALL_LAYER_JOIN_HEIGHT_SOURCE_PROPERTY))
                && !has_property(set, WALL_BASE_SOURCE_PROPERTY)
        }
        _ => false,
    }
}

/// What a wall's record says of the body rvt-rs builds for it: where its ends,
/// its base, its top and its profile come from, and why one was kept. None of it
/// holds of the mesh the wall is drawn from instead (RE-520).
pub(super) const BUILT_WALL_PROPERTIES: [&str; 13] = [
    "BodyHeightSource",
    WALL_BASE_SOURCE_PROPERTY,
    WALL_BASE_REFUSAL_PROPERTY,
    WALL_END_SOURCE_PROPERTY,
    WALL_END_REFUSAL_PROPERTY,
    WALL_END_ORDER_DEPENDENT_PROPERTY,
    WALL_END_NOT_MARKED_PROPERTY,
    WALL_TOP_STUB_PROPERTY,
    WALL_PROFILE_CHECK_PROPERTY,
    WALL_PROFILE_SOURCE_PROPERTY,
    WALL_PROFILE_REFUSAL_PROPERTY,
    WALL_PROFILE_TOP_PROPERTY,
    WALL_PROFILE_CUT_PROPERTY,
];

/// The height of the body of the wall at `index`, where it is the extrusion of
/// its box, that extrusion in pieces (RE-521), or where its top is cut along a
/// sloped roof (#1478): that solid keeps the box's extrusion, whose height is the
/// record's, and Revit's export writes that height as the wall's `Height` (25 of
/// 25 on the R2025 models, which matched it before the cut).
fn wall_body_height(model: &IfcModel, index: usize) -> Option<f64> {
    let IfcEntity::BuildingElement {
        extrusion: Some(body),
        solid_shape,
        property_set,
        ..
    } = model.entities.get(index)?
    else {
        return None;
    };
    let built = solid_shape.is_none()
        || property_set.as_ref().is_some_and(|own| {
            has_text_property(own, "BodyHeightSource", WALL_TOP_SLOPED_BODY_HEIGHT_SOURCE)
                || has_text_property(own, "BodyHeightSource", SAVED_MESH_BODY_SOURCE)
                || has_property(own, WALL_LAYER_JOIN_HEIGHT_SOURCE_PROPERTY)
        });
    built.then_some(body.height_feet)
}

/// The elements an opening is written in, by index: whatever another element is
/// hosted in, and whatever an opening of its own cuts. The region of an edited
/// elevation profile that is cut in the wall's body has no outline left and is no
/// opening (RE-380).
pub(super) fn opened_hosts(entities: &[IfcEntity]) -> BTreeSet<usize> {
    entities
        .iter()
        .filter_map(|entity| match entity {
            IfcEntity::WallProfileOpening { outline_feet, .. }
            | IfcEntity::WallCutOpening { outline_feet, .. }
                if outline_feet.is_empty() =>
            {
                None
            }
            IfcEntity::BuildingElement {
                host_element_index: Some(host),
                ..
            }
            | IfcEntity::VoidOpening { host, .. }
            | IfcEntity::WallProfileOpening { host, .. }
            | IfcEntity::HostedCutOpening { host, .. }
            | IfcEntity::WallCutOpening { host, .. } => Some(*host),
            _ => None,
        })
        .collect()
}

/// The walls that embed a curtain wall (`WallEmbedWallGStep`), ElementId to
/// entity index: drawn as plain or stepped extrusions, alone in their Tag
/// (no other entity of any kind has it), not in `taken`, and with nothing
/// hosted in them but the opening their own curtain wall cuts (an
/// `IfcEntity::WallCutOpening` whose Tag is the curtain wall's: Revit's export
/// holds that void and the raised strip both). Nothing where the model has no
/// curtain wall, so a file without one reads no wall record here, and nothing
/// on a release outside [`EMBED_HOST_REVIT_VERSIONS`]. An `Err`
/// names why the walls' native records were not read.
fn embed_hosts(
    rf: &mut crate::RevitFile,
    model: &IfcModel,
    taken: &BTreeMap<u64, Vec<usize>>,
) -> Result<BTreeMap<u64, usize>, String> {
    if !rf
        .basic_file_info()
        .is_ok_and(|info| EMBED_HOST_REVIT_VERSIONS.contains(&info.version))
    {
        return Ok(BTreeMap::new());
    }
    let element_id = |entity: &IfcEntity, wanted: &str| match entity {
        IfcEntity::BuildingElement {
            ifc_type,
            type_guid: Some(tag),
            ..
        } if ifc_type == wanted => tag.parse::<u64>().ok(),
        _ => None,
    };
    let curtain: BTreeSet<u64> = model
        .entities
        .iter()
        .filter_map(|entity| element_id(entity, "IFCCURTAINWALL"))
        .collect();
    if curtain.is_empty() {
        return Ok(BTreeMap::new());
    }
    // Alone in the Tag is decided over every entity that has it, before any
    // piece is dropped for what it is hosting or how its base was cut.
    let mut by_tag: BTreeMap<u64, Vec<usize>> = BTreeMap::new();
    for (index, entity) in model.entities.iter().enumerate() {
        if let IfcEntity::BuildingElement {
            type_guid: Some(tag),
            ..
        } = entity
        {
            if let Ok(id) = tag.parse::<u64>() {
                by_tag.entry(id).or_default().push(index);
            }
        }
    }
    let mut walls: BTreeMap<u64, usize> = BTreeMap::new();
    for (id, indices) in &by_tag {
        let [index] = indices.as_slice() else {
            continue;
        };
        let entity = &model.entities[*index];
        let IfcEntity::BuildingElement {
            location_feet: Some(_),
            extrusion: Some(_),
            solid_shape,
            property_set,
            ..
        } = entity
        else {
            continue;
        };
        if entity.is_drawn_as_wall()
            && !taken.contains_key(id)
            && plain_or_stepped(solid_shape, property_set)
        {
            walls.insert(*id, *index);
        }
    }
    let ids: BTreeSet<u64> = walls.keys().copied().collect();
    let steps =
        crate::native_wall_cuts::wall_cut_steps(rf, &ids).map_err(|error| format!("{error:#}"))?;
    // What is hosted in a wall: a mesh already holds the holes Revit cuts in
    // it, so an opening that voids it again would cut twice.
    let mut foreign: BTreeSet<usize> = BTreeSet::new();
    let mut cut_by: BTreeMap<usize, BTreeSet<u64>> = BTreeMap::new();
    for entity in &model.entities {
        match entity {
            IfcEntity::BuildingElement {
                host_element_index: Some(host),
                ..
            }
            | IfcEntity::VoidOpening { host, .. }
            | IfcEntity::WallProfileOpening { host, .. }
            | IfcEntity::HostedCutOpening { host, .. } => {
                foreign.insert(*host);
            }
            IfcEntity::WallCutOpening { host, tag, .. } => match tag.parse::<u64>() {
                Ok(cutter) => {
                    cut_by.entry(*host).or_default().insert(cutter);
                }
                Err(_) => {
                    foreign.insert(*host);
                }
            },
            _ => {}
        }
    }
    Ok(walls
        .into_iter()
        .filter_map(|(id, index)| {
            let cutters: BTreeSet<u64> = steps
                .get(&id)
                .into_iter()
                .flatten()
                .filter(|step| step.kind == WallCutKind::Embed && curtain.contains(&step.cutter))
                .map(|step| step.cutter)
                .collect();
            let own_only = cut_by
                .get(&index)
                .is_none_or(|openings| openings.is_subset(&cutters));
            (!cutters.is_empty() && own_only && !foreign.contains(&index)).then_some((id, index))
        })
        .collect())
}

/// Draw the wall at `index`, one that embeds a curtain wall, from its saved
/// `meshes` where they start [`EMBED_RAISE_MIN_FEET`] above its base and end
/// as far below its top: Revit has cut its end stubs away and raised its base
/// (#1385, RE-340). A wall whose mesh starts at its base keeps its body, as
/// does one whose mesh did not decode whole.
fn raise_embed_host(
    model: &mut IfcModel,
    index: usize,
    meshes: &GraphicsMeshes,
    report: &mut SavedMeshReport,
    strict: bool,
) {
    if meshes.primitives.is_empty() {
        return;
    }
    if is_partial(meshes, strict) {
        report.embed_partial += 1;
        return;
    }
    let IfcEntity::BuildingElement {
        location_feet: Some(origin),
        rotation_radians,
        extrusion: Some(body),
        solid_shape,
        property_set,
        ..
    } = &mut model.entities[index]
    else {
        return;
    };
    let lowest = meshes
        .primitives
        .iter()
        .flat_map(|primitive| primitive.vertices.iter())
        .map(|vertex| vertex[2])
        .fold(f64::INFINITY, f64::min);
    let (base, top) = (origin[2], origin[2] + body.height_feet);
    if !(lowest - base >= EMBED_RAISE_MIN_FEET && top - lowest >= EMBED_RAISE_MIN_FEET) {
        return;
    }
    let (vertices, triangles) = local_mesh(&meshes.primitives, *origin, *rotation_radians);
    if triangles.is_empty() {
        return;
    }
    report.embed_raised += 1;
    *solid_shape = Some(SolidShape::TriangulatedFaceSet {
        vertices_feet: vertices,
        triangles,
    });
    if let Some(set) = property_set {
        let mut named = false;
        for property in &mut set.properties {
            if property.name == "BodySource" {
                property.value = PropertyValue::Text(SAVED_MESH_BODY_SOURCE.into());
                named = true;
            }
        }
        if !named {
            set.properties.push(Property {
                name: "BodySource".into(),
                value: PropertyValue::Text(SAVED_MESH_BODY_SOURCE.into()),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ifc::body_styles;
    use crate::ifc::entities::MaterialConstituentSet;
    use crate::ifc::{MaterialInfo, Storey};
    use crate::native_graphics_traversal::Placed;

    const STYLE_FINISH: i64 = 10;
    const STYLE_STRINGER: i64 = 11;
    const STYLE_OTHER: i64 = 12;

    fn storeys(elevations: &[f64]) -> Vec<Storey> {
        elevations
            .iter()
            .enumerate()
            .map(|(index, &elevation_feet)| Storey {
                name: format!("Level {}", index + 1),
                elevation_feet,
            })
            .collect()
    }

    fn stair(
        name: &str,
        type_guid: Option<&str>,
        storey_index: Option<usize>,
        location_feet: [f64; 3],
    ) -> IfcEntity {
        IfcEntity::BuildingElement {
            ifc_type: "IFCSTAIR".to_string(),
            name: name.to_string(),
            type_guid: type_guid.map(str::to_string),
            predefined_type: None,
            storey_index,
            material_index: None,
            property_set: Some(PropertySet {
                name: "RvtElementRecordGeometry".to_string(),
                properties: vec![
                    Property {
                        name: "Reference".to_string(),
                        value: PropertyValue::Text(name.to_string()),
                    },
                    Property {
                        name: "BodySource".to_string(),
                        value: PropertyValue::Text(RECORD_BBOX_BODY_SOURCE.to_string()),
                    },
                ],
            }),
            location_feet: Some(location_feet),
            rotation_radians: None,
            extrusion: None,
            host_element_index: None,
            material_layer_set_index: None,
            material_profile_set_index: None,
            solid_shape: None,
            representation_map_index: None,
        }
    }

    fn stair_model(
        storey_index: Option<usize>,
        location_feet: [f64; 3],
        elevations: &[f64],
    ) -> IfcModel {
        let mut model = IfcModel {
            building_storeys: storeys(elevations),
            ..IfcModel::default()
        };
        model
            .entities
            .push(stair("Stair", Some("42"), storey_index, location_feet));
        model
            .global_ids
            .elements
            .insert(0, "G-ORIGINAL".to_string());
        model
    }

    fn triangle(owner: u64, style: i64, points: [[f64; 3]; 3]) -> Primitive {
        Primitive {
            source_owner_id: Some(owner),
            object_index: 0,
            face_tag: 0,
            render_style_id: style,
            material_id: None,
            vertices: points.to_vec(),
            normals: vec![[0.0, 0.0, 1.0]; 3],
            triangles: vec![[0, 1, 2]],
            hidden: false,
            filtered: false,
            regions: Vec::new(),
        }
    }

    /// A face split into regions of other styles: the whole face has one triangle of its own,
    /// and the regions have the triangles the body and the runs are made from.
    fn region_face(owner: u64, regions: Vec<Primitive>) -> Primitive {
        let mut face = triangle(
            owner,
            STYLE_OTHER,
            [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        );
        face.regions = regions;
        face
    }

    fn styles() -> BTreeMap<i64, usize> {
        BTreeMap::from([(STYLE_FINISH, 0), (STYLE_STRINGER, 1), (STYLE_OTHER, 2)])
    }

    fn placed(symbol: u64, origin: [f64; 3]) -> Option<Placed> {
        Some(Placed {
            symbol: Some(symbol),
            origin,
        })
    }

    fn two_cells() -> GraphicsMeshes {
        GraphicsMeshes {
            primitives: vec![
                triangle(
                    7,
                    STYLE_FINISH,
                    [[0.0, 0.0, 0.0], [2.0, 0.0, 0.0], [0.0, 2.0, 2.0]],
                ),
                triangle(
                    7,
                    STYLE_STRINGER,
                    [[0.0, 0.0, 10.0], [2.0, 0.0, 10.0], [0.0, 2.0, 12.0]],
                ),
            ],
            placed: vec![
                (placed(7, [0.0, 0.0, 0.0]), 1),
                (placed(7, [0.0, 0.0, 10.0]), 2),
            ],
            ..GraphicsMeshes::default()
        }
    }

    fn json<T: serde::Serialize>(value: &T) -> String {
        serde_json::to_string(value).unwrap()
    }

    #[test]
    fn legacy_copies_rise_from_a_base_offset_stair_and_keep_its_own_storey() {
        let mut model = stair_model(Some(0), [0.0, 0.0, -0.5], &[0.0, 10.0]);
        let meshes = two_cells();
        let before = json(&model);
        let mut split = legacy_stair_split(&model, 0, 200, &meshes, &styles(), &[])
            .expect("the base-offset stair splits by storey");
        assert_eq!(split.own, 0..1);
        assert_eq!(split.copies.len(), 1);
        assert_eq!(
            json(&model),
            before,
            "preparing copies leaves the model alone"
        );
        let copy = split.copies.remove(0);
        assert_eq!(copy.triangles.len(), 1);
        // The copy's body is in its own frame: the second cell moved from the element's
        // location plus the cell's relative height, not from the Level's elevation.
        assert_eq!(
            copy.vertices,
            vec![[0.0, 0.0, 0.5], [2.0, 0.0, 0.5], [0.0, 2.0, 2.5]]
        );
        let copy_index =
            super::super::multistory_stairs::write_legacy_stair(&mut model, copy.prepared);
        assert_eq!(copy_index, 1);
        let IfcEntity::BuildingElement {
            name,
            storey_index,
            location_feet,
            property_set,
            ..
        } = &model.entities[copy_index]
        else {
            panic!("the copy is a building element");
        };
        assert_eq!(name, "Stair:2");
        assert_eq!(*storey_index, Some(1));
        assert_eq!(location_feet.unwrap(), [0.0, 0.0, 9.5]);
        assert!(
            property_set
                .as_ref()
                .unwrap()
                .properties
                .iter()
                .any(|property| {
                    property.name == super::super::multistory_stairs::MULTISTORY_COPY_PROPERTY
                        && matches!(property.value, PropertyValue::Integer(value) if value == 200)
                })
        );
        assert!(
            property_set
                .as_ref()
                .unwrap()
                .properties
                .iter()
                .any(|property| {
                    property.name == "BodySource"
                        && matches!(&property.value, PropertyValue::Text(text) if text == SAVED_MESH_BODY_SOURCE)
                }),
            "the copy's body is the saved graphics mesh, not a record box"
        );
        let expected_id =
            super::super::multistory_stairs::copy_global_id("IFCSTAIR", "G-ORIGINAL", 2).unwrap();
        assert_eq!(
            model.global_ids.elements.get(&copy_index),
            Some(&expected_id)
        );
        // The element itself keeps its own storey and placement.
        let IfcEntity::BuildingElement {
            storey_index,
            location_feet,
            ..
        } = &model.entities[0]
        else {
            panic!("the original is a building element");
        };
        assert_eq!(*storey_index, Some(0));
        assert_eq!(location_feet.unwrap(), [0.0, 0.0, -0.5]);
    }

    #[test]
    fn legacy_split_stays_unsplit_when_a_cell_does_not_land_on_exactly_one_other_storey() {
        let mut meshes = two_cells();
        meshes.placed[1].0.as_mut().unwrap().origin[2] = 12.0;
        let model = stair_model(Some(0), [0.0, 0.0, 0.0], &[0.0, 10.0]);
        assert!(legacy_stair_split(&model, 0, 200, &meshes, &styles(), &[]).is_none());
        // Two storeys at the cell's elevation: no single storey to land on.
        let meshes = two_cells();
        let doubled = stair_model(Some(0), [0.0, 0.0, 0.0], &[0.0, 10.0, 10.0]);
        assert!(legacy_stair_split(&doubled, 0, 200, &meshes, &styles(), &[]).is_none());
        // The element has no storey, or a storey the model doesn't hold.
        let without_storey = stair_model(None, [0.0, 0.0, 0.0], &[0.0, 10.0]);
        assert!(legacy_stair_split(&without_storey, 0, 200, &meshes, &styles(), &[]).is_none());
        let outside = stair_model(Some(9), [0.0, 0.0, 0.0], &[0.0, 10.0]);
        assert!(legacy_stair_split(&outside, 0, 200, &meshes, &styles(), &[]).is_none());
    }

    #[test]
    fn legacy_split_refuses_a_copy_whose_name_or_global_id_is_already_taken() {
        let model = stair_model(Some(0), [0.0, 0.0, 0.0], &[0.0, 10.0]);
        let meshes = two_cells();
        let copy_id =
            super::super::multistory_stairs::copy_global_id("IFCSTAIR", "G-ORIGINAL", 2).unwrap();
        // The copy's name is held by another stair.
        let mut name_taken = model.clone();
        name_taken
            .entities
            .push(stair("Stair:2", None, Some(1), [5.0, 0.0, 10.0]));
        let before = json(&name_taken);
        assert!(legacy_stair_split(&name_taken, 0, 200, &meshes, &styles(), &[]).is_none());
        assert_eq!(json(&name_taken), before, "a refused split changes nothing");
        // The copy's GlobalId is held in any of the model's GlobalId maps.
        for place in 0..4 {
            let mut id_taken = model.clone();
            match place {
                0 => {
                    id_taken.global_ids.elements.insert(99, copy_id.clone());
                }
                1 => {
                    id_taken.global_ids.storeys.insert(0, copy_id.clone());
                }
                2 => {
                    id_taken.global_ids.types.insert(1, copy_id.clone());
                }
                _ => id_taken.global_ids.document = Some(copy_id.clone()),
            }
            assert!(legacy_stair_split(&id_taken, 0, 200, &meshes, &styles(), &[]).is_none());
        }
        // A name or GlobalId an earlier copy of the same pass was given.
        assert!(
            legacy_stair_split(
                &model,
                0,
                200,
                &meshes,
                &styles(),
                &[("Stair:2".to_string(), "another-id".to_string())],
            )
            .is_none()
        );
        assert!(
            legacy_stair_split(
                &model,
                0,
                200,
                &meshes,
                &styles(),
                &[("Stair:3".to_string(), copy_id.clone())],
            )
            .is_none()
        );
        // A reservation that conflicts with neither lets the split through.
        assert!(
            legacy_stair_split(
                &model,
                0,
                200,
                &meshes,
                &styles(),
                &[("Other:2".to_string(), "another-id".to_string())],
            )
            .is_some()
        );
    }

    #[test]
    fn legacy_copies_of_region_split_faces_keep_body_runs_and_settled_materials_consistent() {
        let mut model = stair_model(Some(0), [0.0, 0.0, 0.0], &[0.0, 10.0]);
        model.materials = vec![
            MaterialInfo {
                name: "Finish".to_string(),
                color_packed: Some(0x00_80_80_80),
                transparency: None,
            },
            MaterialInfo {
                name: "Stringer".to_string(),
                color_packed: Some(0x00_40_40_40),
                transparency: None,
            },
            MaterialInfo {
                name: "Other".to_string(),
                color_packed: Some(0x00_20_20_20),
                transparency: None,
            },
        ];
        let own = region_face(
            7,
            vec![
                triangle(
                    7,
                    STYLE_FINISH,
                    [[0.0, 0.0, 0.0], [2.0, 0.0, 0.0], [0.0, 2.0, 0.0]],
                ),
                triangle(
                    7,
                    STYLE_FINISH,
                    [[0.0, 0.0, 0.0], [2.0, 0.0, 0.0], [0.0, 0.0, 3.0]],
                ),
                triangle(
                    7,
                    STYLE_STRINGER,
                    [[0.0, 0.0, 0.0], [0.5, 0.0, 0.0], [0.0, 0.5, 0.0]],
                ),
            ],
        );
        let copy_face = region_face(
            7,
            vec![
                triangle(
                    7,
                    STYLE_OTHER,
                    [[0.0, 0.0, 10.0], [0.5, 0.0, 10.0], [0.0, 0.5, 10.0]],
                ),
                triangle(
                    7,
                    STYLE_FINISH,
                    [[0.0, 0.0, 10.0], [2.0, 0.0, 10.0], [0.0, 2.0, 10.0]],
                ),
                triangle(
                    7,
                    STYLE_FINISH,
                    [[0.0, 0.0, 10.0], [2.0, 0.0, 10.0], [0.0, 0.0, 13.0]],
                ),
                triangle(
                    7,
                    STYLE_STRINGER,
                    [[0.0, 0.0, 10.0], [0.5, 0.0, 10.0], [0.0, 0.5, 10.0]],
                ),
            ],
        );
        let meshes = GraphicsMeshes {
            primitives: vec![own, copy_face],
            placed: vec![
                (placed(7, [0.0, 0.0, 0.0]), 1),
                (placed(7, [0.0, 0.0, 10.0]), 2),
            ],
            ..GraphicsMeshes::default()
        };
        let mut split = legacy_stair_split(&model, 0, 200, &meshes, &styles(), &[])
            .expect("region-split faces split by storey");
        assert_eq!(split.own, 0..1);
        let LegacyStairCopy {
            vertices,
            triangles,
            runs,
            prepared,
        } = split.copies.remove(0);
        // Whole faces alone would draw one triangle per cell; the regions draw four in the copy.
        assert_eq!(
            local_mesh(&meshes.primitives[1..], [0.0, 0.0, 0.0], None)
                .1
                .len(),
            1
        );
        assert_eq!(triangles.len(), 4);
        let runs = runs.expect("styled runs");
        let shapes: Vec<(usize, Option<usize>)> = runs
            .iter()
            .map(|run| (run.triangles, run.material_index))
            .collect();
        assert_eq!(shapes, vec![(1, Some(2)), (2, Some(0)), (1, Some(1))]);
        assert_eq!(
            runs.iter().map(|run| run.triangles).sum::<usize>(),
            triangles.len()
        );
        // Put the element and the copy into the model as the saved-mesh pass does.
        let (own_vertices, own_triangles) = local_mesh(
            parts(&meshes.primitives[split.own.clone()]),
            [0.0, 0.0, 0.0],
            None,
        );
        if let IfcEntity::BuildingElement { solid_shape, .. } = &mut model.entities[0] {
            *solid_shape = Some(SolidShape::TriangulatedFaceSet {
                vertices_feet: own_vertices,
                triangles: own_triangles,
            });
        }
        let own_runs = part_material_runs(&meshes.primitives[split.own.clone()], &styles())
            .expect("the own cell has styled runs");
        model.part_materials.insert(0, own_runs);
        let copy_index = super::super::multistory_stairs::write_legacy_stair(&mut model, prepared);
        if let IfcEntity::BuildingElement { solid_shape, .. } = &mut model.entities[copy_index] {
            *solid_shape = Some(SolidShape::TriangulatedFaceSet {
                vertices_feet: vertices,
                triangles,
            });
        }
        model.part_materials.insert(copy_index, runs);
        model
            .material_constituent_sets
            .push(MaterialConstituentSet {
                material_indices: vec![0, 1],
                names: Vec::new(),
                elements: vec![0, copy_index],
            });
        let before: Vec<Option<usize>> = model.part_materials[&copy_index]
            .iter()
            .map(|run| run.material_index)
            .collect();
        assert_eq!(before, vec![Some(2), Some(0), Some(1)]);
        body_styles::settle(&mut model);
        let settled: Vec<Option<usize>> = model.part_materials[&copy_index]
            .iter()
            .map(|run| run.material_index)
            .collect();
        assert_eq!(
            settled,
            vec![Some(0), Some(0), Some(1)],
            "the foreign run takes the own material that covers the most area"
        );
    }

    #[test]
    fn partial_saved_drawing_from_diagnostic_is_refused() {
        let mut meshes = two_cells();
        meshes
            .diagnostics
            .push("saved graphics of element 42: face 3 failed to decode".to_string());
        assert!(partial_refusal(&meshes, false).is_some());
        let clean = two_cells();
        assert!(partial_refusal(&clean, false).is_none());
    }

    fn railing_entity(tag: &str, storey: usize, location: [f64; 3]) -> IfcEntity {
        let mut entity = stair(
            "Railing:900mm Pipe:173057",
            Some(tag),
            Some(storey),
            location,
        );
        if let IfcEntity::BuildingElement {
            ifc_type,
            solid_shape,
            ..
        } = &mut entity
        {
            *ifc_type = "IFCRAILING".to_string();
            // The whole drawing before this slice: both storeys' triangles in one body.
            *solid_shape = Some(SolidShape::TriangulatedFaceSet {
                vertices_feet: vec![
                    [0.0, 0.0, 0.5],
                    [1.0, 0.0, 0.5],
                    [0.0, 1.0, 1.5],
                    [0.0, 0.0, 12.5],
                    [1.0, 0.0, 12.5],
                    [0.0, 1.0, 13.5],
                ],
                triangles: vec![BrepTriangle(0, 1, 2), BrepTriangle(3, 4, 5)],
            });
        }
        entity
    }

    fn legacy_railing_drawing() -> LegacyRailingDrawing {
        LegacyRailingDrawing {
            index: 1,
            stair_id: 42,
            origin: [0.0, 0.0, 0.0],
            rotation_radians: None,
            storey: 0,
            own_primitives: vec![triangle(
                7,
                STYLE_FINISH,
                [[0.0, 0.0, 0.5], [1.0, 0.0, 0.5], [0.0, 1.0, 1.5]],
            )],
            copies: vec![(
                12.0,
                vec![triangle(
                    7,
                    STYLE_FINISH,
                    [[0.0, 0.0, 12.5], [1.0, 0.0, 12.5], [0.0, 1.0, 13.5]],
                )],
            )],
        }
    }

    fn legacy_railing_model() -> IfcModel {
        let mut model = IfcModel {
            building_storeys: storeys(&[0.0, 12.0]),
            ..IfcModel::default()
        };
        model
            .entities
            .push(stair("Stair", Some("42"), Some(0), [0.0, 0.0, 0.0]));
        model
            .entities
            .push(railing_entity("173057", 0, [0.0, 0.0, 0.0]));
        model
            .entities
            .push(stair("Stair:2", Some("42"), Some(1), [0.0, 0.0, 12.0]));
        model.global_ids.elements.insert(0, "G-STAIR".to_string());
        model.global_ids.elements.insert(1, "G-RAILING".to_string());
        model.global_ids.elements.insert(
            2,
            super::super::multistory_stairs::copy_global_id("IFCSTAIR", "G-STAIR", 2).unwrap(),
        );
        model
    }

    fn aggregates_of_railings(model: &IfcModel) -> Vec<(usize, Vec<usize>)> {
        model
            .entities
            .iter()
            .filter_map(|entity| match entity {
                IfcEntity::Aggregate { whole, parts }
                    if parts.iter().all(|&part| {
                        matches!(
                            &model.entities[part],
                            IfcEntity::BuildingElement { ifc_type, .. } if ifc_type == "IFCRAILING"
                        )
                    }) =>
                {
                    Some((*whole, parts.clone()))
                }
                _ => None,
            })
            .collect()
    }

    #[test]
    fn legacy_stair_railing_splits_by_storey_and_aggregates_under_each_storey_stair() {
        let mut model = legacy_railing_model();
        let mut report = SavedMeshReport {
            // The pass wrote and counted the whole railing drawing before the split.
            triangles: 2,
            ..SavedMeshReport::default()
        };
        split_legacy_railings(
            &mut model,
            &styles(),
            vec![legacy_railing_drawing()],
            &BTreeSet::from([42]),
            &mut report,
        );
        assert_eq!(report.legacy_railings_split, 1);
        assert_eq!(report.legacy_railing_copies, 1);
        assert_eq!(
            report.triangles, 2,
            "one own triangle plus one copy triangle"
        );
        // The original keeps its index, name and storey and draws only its own cell's body.
        let IfcEntity::BuildingElement {
            ifc_type,
            name,
            type_guid,
            storey_index,
            solid_shape,
            ..
        } = &model.entities[1]
        else {
            panic!("the original is a building element");
        };
        assert_eq!(ifc_type, "IFCRAILING");
        assert_eq!(name, "Railing:900mm Pipe:173057");
        assert_eq!(type_guid.as_deref(), Some("173057"));
        assert_eq!(*storey_index, Some(0));
        let Some(SolidShape::TriangulatedFaceSet {
            vertices_feet,
            triangles,
        }) = solid_shape
        else {
            panic!("the original's own cell is its body");
        };
        assert_eq!(triangles.len(), 1);
        assert_eq!(
            vertices_feet,
            &vec![[0.0, 0.0, 0.5], [1.0, 0.0, 0.5], [0.0, 1.0, 1.5]]
        );
        // The copy rises by the cell height, keeps the name and Tag, and names its stair.
        // Each stair's aggregate and each storey's railing copy is one more entity.
        let copy_index = model
            .entities
            .iter()
            .position(|entity| {
                matches!(entity, IfcEntity::BuildingElement { name, storey_index: Some(1), .. }
                    if name == "Railing:900mm Pipe:173057")
            })
            .expect("the upper storey has a railing copy");
        assert_eq!(model.entities.len(), 6);
        let copy_id =
            super::super::multistory_stairs::copy_global_id("IFCRAILING", "G-RAILING", 2).unwrap();
        assert_eq!(model.global_ids.elements.get(&copy_index), Some(&copy_id));
        let IfcEntity::BuildingElement {
            ifc_type,
            name,
            type_guid,
            storey_index,
            location_feet,
            property_set,
            solid_shape,
            ..
        } = &model.entities[copy_index]
        else {
            panic!("the copy is a building element");
        };
        assert_eq!(ifc_type, "IFCRAILING");
        assert_eq!(name, "Railing:900mm Pipe:173057");
        assert_eq!(type_guid.as_deref(), Some("173057"));
        assert_eq!(*storey_index, Some(1));
        assert_eq!(location_feet.unwrap(), [0.0, 0.0, 12.0]);
        assert!(
            property_set
                .as_ref()
                .unwrap()
                .properties
                .iter()
                .any(|property| {
                    property.name == super::super::multistory_stairs::MULTISTORY_COPY_PROPERTY
                        && matches!(property.value, PropertyValue::Integer(value) if value == 42)
                })
        );
        let Some(SolidShape::TriangulatedFaceSet {
            vertices_feet,
            triangles,
        }) = solid_shape
        else {
            panic!("the copy's own cell is its body");
        };
        assert_eq!(triangles.len(), 1);
        assert_eq!(
            vertices_feet,
            &vec![[0.0, 0.0, 0.5], [1.0, 0.0, 0.5], [0.0, 1.0, 1.5]]
        );
        // Each railing is aggregated under its own storey's stair, which carries the same Tag.
        assert_eq!(
            aggregates_of_railings(&model),
            vec![(0, vec![1]), (2, vec![copy_index])]
        );
    }

    #[test]
    fn legacy_railing_stays_whole_when_its_storeys_stair_is_not_split() {
        let mut model = legacy_railing_model();
        let before = json(&model.entities);
        let mut report = SavedMeshReport {
            triangles: 2,
            ..SavedMeshReport::default()
        };
        // The stair was not split by storey (e.g. the pass refused it): the railing stays put.
        split_legacy_railings(
            &mut model,
            &styles(),
            vec![legacy_railing_drawing()],
            &BTreeSet::new(),
            &mut report,
        );
        assert_eq!(json(&model.entities), before);
        assert_eq!(report.legacy_railings_split, 0);
        assert_eq!(report.legacy_railing_copies, 0);
        assert_eq!(report.triangles, 2);
        // A split stair, but no stair on the railing's copy storey: nothing changes either.
        let mut no_target = legacy_railing_model();
        no_target.entities.remove(2);
        let before = json(&no_target.entities);
        split_legacy_railings(
            &mut no_target,
            &styles(),
            vec![legacy_railing_drawing()],
            &BTreeSet::from([42]),
            &mut report,
        );
        assert_eq!(json(&no_target.entities), before);
        assert_eq!(report.legacy_railings_split, 0);
        assert_eq!(report.legacy_railing_copies, 0);
    }
}
