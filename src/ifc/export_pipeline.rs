//! The export every front end runs: [`run_export`], with its limits
//! ([`run_export_with_limits`]) and its control
//! ([`run_export_with_limits_and_control`]).
//!
//! `rvt-ifc`, `rvt-gltf`, the Python package, the viewer's WebAssembly
//! bindings and `rvt-rs-mcp` all build their model from this one function, so the
//! steps and their order are written once: the exporter, the phase, the
//! bodies drawn from saved graphics, Revit's own property sets and their
//! placement, the base-quantity switch, and the record of streams a resource
//! limit kept unread. What each front end adds on top (writing the file,
//! refusing an incomplete export, checking the quality mode) stays with it.

#[cfg(feature = "unstable-research")]
use super::saved_meshes::SavedMeshFidelity;
use super::saved_meshes::{
    AttachSwitches, SavedMeshLimits, SavedMeshScope, attach_for_export, default_scope,
    note_not_offered, withhold_railing_boxes, withhold_toposolid_boxes,
};
use super::{
    DiagnosticRvtDocExporter, ExportDiagnostics, ExportQualityMode, IfcModel, PlaceholderExporter,
    RvtDocExporter, leave_out_base_quantities, record_unread_streams, recount_exported,
};
use crate::control::WalkerControl;
use crate::reader::UnreadStream;
use crate::walker::WalkerLimits;
use crate::{Result, RevitFile};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// Which exporter builds the model.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum ExportKind {
    /// [`RvtDocExporter`]: the export `rvt-ifc` runs with no switch.
    #[default]
    Document,
    /// [`DiagnosticRvtDocExporter`]: also the low-confidence schema-scan hits,
    /// as proxies with diagnostic provenance (`rvt-ifc --diagnostic-proxies`).
    /// The quality mode does not apply.
    DiagnosticProxies,
    /// [`PlaceholderExporter`]: the project alone, no storeys or elements
    /// (`rvt-ifc --placeholder`). No bodies are drawn from saved graphics.
    Placeholder,
}

/// Which bodies are drawn from the mesh Revit saved for display.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum SavedMeshChoice {
    /// Every element whose body would be its record's bounding box, on Revit
    /// 2015 to 2027, the releases whose saved graphics are read
    /// ([`default_scope`]), and the walls that embed a curtain wall where
    /// Revit raised their base, on Revit 2024 to 2027, the releases whose wall
    /// records name what embeds in them (RE-340): `rvt-ifc` with no switch
    /// (#1191; doors and windows alone until then).
    #[default]
    Default,
    /// Every element whose body would be its record's bounding box (RE-342):
    /// `rvt-ifc --saved-meshes`. The same as [`Default`](Self::Default) since
    /// that takes in Revit 2015 to 2022 too (#1158).
    All,
    /// None: every element keeps its record's box, and walls that embed a
    /// curtain wall their record's body (`rvt-ifc --no-saved-meshes`).
    Off,
    /// Doors and windows only, on Revit 2015 to 2027, and the walls that embed a
    /// curtain wall as for [`Default`](Self::Default): what `Default` was until
    /// #1191, reading less of the file. No `rvt-ifc` switch selects it.
    DoorsAndWindows,
}

/// The `rvt-ifc` switches that change the model. [`Default`] is `rvt-ifc` with
/// no switch.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ExportOptions {
    /// Which exporter builds the model.
    pub kind: ExportKind,
    /// The quality mode's *content* policy (`--mode`). The mode's validation
    /// ([`ExportQualityMode::validate`]) is left to the caller, so the
    /// diagnostics can still be written when a stronger mode rejects the
    /// result.
    pub mode: ExportQualityMode,
    /// Which bodies are drawn from saved graphics.
    pub saved_meshes: SavedMeshChoice,
    /// Per-graph resource limits for the Saved mesh pass.
    pub saved_mesh_limits: SavedMeshLimits,
    /// What the Saved mesh pass reads beside the elements' ordinary graphics
    /// ([`SavedMeshFidelity`]). Available with `unstable-research`.
    #[cfg(feature = "unstable-research")]
    pub saved_mesh_fidelity: SavedMeshFidelity,
    /// Draw a family instance from its family's own extrusions where they
    /// reproduce its saved mesh (`--family-extrusions`): implies the saved
    /// graphics of every boxed element.
    pub family_extrusions: bool,
    /// Also write Revit's own parameter sets (`--revit-property-sets`).
    pub revit_property_sets: bool,
    /// Also place properties where Revit's exporter does
    /// (`--revit-set-placement`). This option places properties only, in the
    /// model it builds.
    ///
    /// The other half of `rvt-ifc --revit-set-placement` is not a setting of
    /// the model but of the writer: keeping the material Revit's export
    /// associates with an `IfcSpace`, which IFC4's
    /// `IfcRelAssociatesMaterial.AllowedElements` does not allow (#1430). It
    /// is the entry points
    /// [`write_step_with_space_materials`](super::step_writer::write_step_with_space_materials)
    /// and
    /// [`write_step_to_with_space_materials`](super::step_writer::write_step_to_with_space_materials),
    /// which `rvt-ifc` and the MCP server pick by this option. A caller of
    /// the library, Python or the wasm bindings that writes the IFC with
    /// `write_step` or `write_step_to` gets the default: no material on a
    /// space. The two are not one setting because a setting both read would
    /// be a field of [`StepOptions`](super::step_writer::StepOptions), a
    /// struct the crate's callers construct by literal (so a new field is a
    /// semver break), or of the model, which would also take the material
    /// from the glTF and the viewer, where a colour on a space's mesh is a
    /// drawing choice and not an association.
    pub revit_set_placement: bool,
    /// Leave out the base quantities (`--no-base-quantities`).
    pub no_base_quantities: bool,
    /// Leave out the reinforcing bars and the groups of them (`--no-reinforcement`, #1829),
    /// before their lines, shapes and types are read. The diagnostics count the elements left
    /// out, as the `skipped` item `element_record_reinforcement_off`.
    pub no_reinforcement: bool,
    /// Export this project phase, by its name (exactly) or its ElementId,
    /// instead of the project's last (`--phase`,
    /// [`RevitFile::set_export_phase`]). An unknown phase is
    /// [`Error::InvalidInput`](crate::Error::InvalidInput) listing the file's
    /// phases. A phase named is exact, the last included; with none named, a
    /// project whose last phase holds no room writes the rooms of the latest
    /// phase that holds any ([`ExportDiagnostics::room_phase_fallback`], #1359).
    pub phase: Option<String>,
    /// Also list where each decoded element was read from in the diagnostics
    /// (`decoded.element_provenance`, `rvt-ifc --element-provenance`, #1325).
    /// Off by default: the table is large (`docs/export-diagnostics.md`,
    /// "Provenance table size") and never goes into the IFC. While it is
    /// on, the readers also note the copy they take each value from (#1360).
    pub element_provenance: bool,
    /// Also list each fail-closed decision per element in the diagnostics
    /// (`export_decisions`, `rvt-ifc --export-decisions`, #1326): why an
    /// element, body, opening or outline was left out, bounded per reason. Off
    /// by default; the diagnostics are then the bytes they were. It is a
    /// switch of its own, not part of `element_provenance`, because the log
    /// is bounded (at most 5,000 entries a reason) where the table grows with
    /// the model (`docs/export-diagnostics.md`, "Provenance table size"), and it
    /// needs no table in the diagnostics: where an entry's evidence is an
    /// element the walk decoded, its stream and offset are read from a table
    /// built for the purpose and dropped.
    pub export_decisions: bool,
    /// Write the project's site latitude and longitude as `IfcSite`'s
    /// `RefLatitude` and `RefLongitude`, and turn the site's placement as
    /// Revit's export turns it (`rvt-ifc --site`, #2218, RE-505).
    /// Off by default: a real project's site gives its building's address
    /// away, and reading it is a pass over the file's records.
    pub site: bool,
    /// Write the model lines of each `OST_SITE` element whose saved graphics
    /// hold them as an `IfcGeometricSet` in the element's `FootPrint`
    /// representation (#2424). Off by default: the lines are a second read of
    /// the saved graphics and only plan-view annotations carry them.
    pub site_lines: bool,
    /// Relate each family instance to the shared family instances nested in it, as the whole of
    /// an `IfcRelAggregates` (`rvt-ifc --nested-parts`, #2368). Off by default: Revit's own
    /// export writes them unrelated.
    pub nested_parts: bool,
}

impl Default for ExportOptions {
    fn default() -> Self {
        Self {
            kind: ExportKind::Document,
            mode: ExportQualityMode::Scaffold,
            saved_meshes: SavedMeshChoice::Default,
            saved_mesh_limits: SavedMeshLimits::default(),
            #[cfg(feature = "unstable-research")]
            saved_mesh_fidelity: SavedMeshFidelity::default(),
            family_extrusions: false,
            revit_property_sets: false,
            revit_set_placement: false,
            no_base_quantities: false,
            no_reinforcement: false,
            phase: None,
            element_provenance: false,
            export_decisions: false,
            site: false,
            site_lines: false,
            nested_parts: false,
        }
    }
}

impl ExportOptions {
    /// Which exporter builds the model.
    #[must_use]
    pub fn with_kind(mut self, kind: ExportKind) -> Self {
        self.kind = kind;
        self
    }

    /// The quality mode's content policy.
    #[must_use]
    pub fn with_mode(mut self, mode: ExportQualityMode) -> Self {
        self.mode = mode;
        self
    }

    /// Which bodies are drawn from saved graphics.
    #[must_use]
    pub fn with_saved_meshes(mut self, saved_meshes: SavedMeshChoice) -> Self {
        self.saved_meshes = saved_meshes;
        self
    }

    /// Set the fidelity switches of this export's Saved mesh pass. Available
    /// with `unstable-research`.
    #[cfg(feature = "unstable-research")]
    #[must_use]
    pub fn with_saved_mesh_fidelity(mut self, fidelity: SavedMeshFidelity) -> Self {
        self.saved_mesh_fidelity = fidelity;
        self
    }

    /// Set resource limits for this export's Saved mesh pass.
    ///
    /// The pass follows the policy set by [`with_saved_meshes`](Self::with_saved_meshes).
    #[must_use]
    pub fn with_saved_mesh_limits(mut self, limits: SavedMeshLimits) -> Self {
        self.saved_mesh_limits = limits;
        self
    }

    /// Whether a family instance is drawn from its family's own extrusions
    /// where they reproduce its saved mesh. Off by default; implies the saved
    /// graphics of every boxed element.
    #[must_use]
    pub fn with_family_extrusions(mut self, family_extrusions: bool) -> Self {
        self.family_extrusions = family_extrusions;
        self
    }

    /// Whether Revit's own parameter sets are written.
    #[must_use]
    pub fn with_revit_property_sets(mut self, revit_property_sets: bool) -> Self {
        self.revit_property_sets = revit_property_sets;
        self
    }

    /// Whether properties are placed where Revit's exporter places them.
    #[must_use]
    pub fn with_revit_set_placement(mut self, revit_set_placement: bool) -> Self {
        self.revit_set_placement = revit_set_placement;
        self
    }

    /// Whether the base quantities are left out.
    #[must_use]
    pub fn with_no_base_quantities(mut self, no_base_quantities: bool) -> Self {
        self.no_base_quantities = no_base_quantities;
        self
    }

    /// Whether the reinforcing bars are left out.
    #[must_use]
    pub fn with_no_reinforcement(mut self, no_reinforcement: bool) -> Self {
        self.no_reinforcement = no_reinforcement;
        self
    }

    /// The phase to export, by name or ElementId; `None` is the project's
    /// last.
    #[must_use]
    pub fn with_phase(mut self, phase: Option<String>) -> Self {
        self.phase = phase;
        self
    }

    /// Whether the diagnostics list where each decoded element was read from
    /// ([`ElementProvenanceTable`](super::element_provenance::ElementProvenanceTable)).
    /// Off by default; the diagnostics are then the bytes they were before
    /// the option existed.
    #[must_use]
    pub fn with_element_provenance(mut self, element_provenance: bool) -> Self {
        self.element_provenance = element_provenance;
        self
    }

    /// Whether the diagnostics list each fail-closed decision per element
    /// ([`ExportDecisionLog`](super::export_decisions::ExportDecisionLog)). Off
    /// by default; independent of
    /// [`with_element_provenance`](Self::with_element_provenance).
    #[must_use]
    pub fn with_export_decisions(mut self, export_decisions: bool) -> Self {
        self.export_decisions = export_decisions;
        self
    }

    /// Whether the site's latitude and longitude are written.
    #[must_use]
    pub fn with_site(mut self, site: bool) -> Self {
        self.site = site;
        self
    }

    /// Whether site elements' model lines are written as `FootPrint`.
    #[must_use]
    pub fn with_site_lines(mut self, site_lines: bool) -> Self {
        self.site_lines = site_lines;
        self
    }

    /// Whether a family instance is written as the whole of the ones nested in it.
    #[must_use]
    pub fn with_nested_parts(mut self, nested_parts: bool) -> Self {
        self.nested_parts = nested_parts;
        self
    }
}

/// One thing a step reports, which `rvt-ifc` prints on stderr as
/// `rvt-ifc: <note>` (the [`Display`](fmt::Display) of the note). The numbers
/// are those of the step's own report. A `...Skipped` note says the step could
/// not run, and why: the export went ahead without what the step adds.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ExportNote {
    /// Standalone family revolutions reconstructed from their saved records.
    FamilyRevolutions { added: usize },
    /// An unsupported standalone family was left unchanged.
    FamilyRevolutionsSkipped { error: String },
    /// Bodies drawn from the saved graphics of `candidates` boxed elements.
    #[non_exhaustive]
    SavedMeshes {
        /// Which bodies the step looked at.
        scope: SavedMeshScope,
        /// Elements whose body was the record's bounding box.
        candidates: usize,
        /// Of those, elements now drawn from their saved mesh.
        replaced: usize,
        /// Of those, elements keeping their box because part of their saved
        /// graphics did not decode.
        partial: usize,
        /// Triangles written in all.
        triangles: usize,
    },
    /// The saved graphics could not be read; the bodies are unchanged.
    #[non_exhaustive]
    SavedMeshesSkipped {
        /// The reason.
        error: String,
    },
    /// Legacy sketch `Stairs` elements whose one saved drawing held several storeys, written
    /// once per storey from their own placed cells (#2559).
    #[non_exhaustive]
    LegacyStairStoreys {
        /// Legacy stairs split into one entity per storey.
        stairs: usize,
        /// Storey copies those stairs added.
        copies: usize,
    },
    /// Revit's own parameter sets, written.
    #[non_exhaustive]
    RevitPropertySets {
        /// Elements given at least one property.
        elements: usize,
        /// Type objects' types given at least one property.
        types: usize,
        /// Elements given their type's sets, their type having no type
        /// object.
        untyped_elements: usize,
        /// Properties written, on elements and types.
        properties: usize,
        /// Named parameters left out.
        left_out: usize,
    },
    /// Revit's parameter sets could not be read; none were written.
    #[non_exhaustive]
    RevitPropertySetsSkipped {
        /// The reason.
        error: String,
    },
    /// Family instances related to the ones nested in them (#2368).
    #[non_exhaustive]
    NestedParts {
        /// The instances that others are nested in.
        wholes: usize,
        /// The instances nested in them.
        parts: usize,
    },
    /// What is nested in what could not be read; none is related.
    #[non_exhaustive]
    NestedPartsSkipped {
        /// The reason.
        error: String,
    },
    /// Properties placed where Revit's exporter places them.
    #[non_exhaustive]
    RevitSetPlacement {
        /// Elements given at least one property.
        elements: usize,
        /// Properties written.
        properties: usize,
        /// Parameters of a kind not written, left out.
        left_out: usize,
    },
    /// The parameters could not be read; no property was placed.
    #[non_exhaustive]
    RevitSetPlacementSkipped {
        /// The reason.
        error: String,
    },
    /// The copies of the stairs that repeat on other storeys (#1977, RE-642).
    #[non_exhaustive]
    MultistoryStairs {
        /// Stairs that repeat.
        groups: usize,
        /// Copies written, each of a stair with its parts on another Level.
        copies: usize,
        /// Entities the copies added.
        entities: usize,
        /// Copies not written.
        left_out: usize,
    },
    /// The multistory stairs could not be read; no copy was written.
    #[non_exhaustive]
    MultistoryStairsSkipped {
        /// The reason.
        error: String,
    },
    /// The base quantities left out.
    #[non_exhaustive]
    BaseQuantities {
        /// How many quantities were left out.
        left_out: usize,
    },
    /// Bodies drawn from their family's own extrusions.
    #[non_exhaustive]
    FamilyExtrusions {
        /// Instances drawn from a saved mesh, alone in their Tag.
        candidates: usize,
        /// Of those, instances now drawn from their family's extrusions.
        replaced: usize,
        /// The families of the candidates whose document was found.
        families: usize,
        /// Of those, families all of whose extrusions rebuilt.
        families_rebuilt: usize,
        /// Candidates whose family was not found or not rebuilt.
        not_rebuilt: usize,
        /// Candidates with no instance transform that reads.
        unplaced: usize,
        /// Candidates whose mesh is too large to compare.
        unchecked: usize,
        /// Candidates whose mesh the extrusions do not reproduce, by volume.
        volume_differs: usize,
        /// By a vertex of the mesh off the extrusions' surface.
        vertices_differ: usize,
        /// By a sampled point of the extrusions' surface off the mesh.
        surface_differs: usize,
        /// Reproduced, but their profile cannot be written.
        unwritable: usize,
        /// Of the replaced, instances with an arc written in a profile (an
        /// arc too flat to survive the writer's rounding is written as a line
        /// and not counted).
        with_arcs: usize,
        /// Instances left alone for sharing a Tag with another entity.
        ambiguous: usize,
    },
    /// The family extrusions could not be read; the bodies are unchanged.
    #[non_exhaustive]
    FamilyExtrusionsSkipped {
        /// The reason.
        error: String,
    },
    /// Walls that embed a curtain wall, drawn from their saved graphics where
    /// Revit raised their base, on Revit 2024 to 2027 (#1385, RE-340).
    #[non_exhaustive]
    EmbedHostBodies {
        /// Walls that embed a curtain wall, drawn as plain or stepped extrusions with
        /// nothing hosted in them.
        hosts: usize,
        /// Of those, walls now drawn from their saved mesh.
        raised: usize,
        /// Of those, walls keeping their body because part of their saved
        /// graphics did not decode (RE-224).
        partial: usize,
    },
    /// The records of the walls that may embed a curtain wall could not be
    /// read; their bodies are unchanged.
    #[non_exhaustive]
    EmbedHostBodiesSkipped {
        /// The reason.
        error: String,
    },
    /// The project's last phase holds no room and no phase was named, so the
    /// rooms of the latest phase that holds any are written (#1359). Every
    /// other element is of the last phase.
    #[non_exhaustive]
    RoomPhaseFallback {
        /// The phase the rooms are written from: its name, or `ElementId <n>`.
        phase: String,
        /// The placed rooms of that phase.
        rooms: usize,
    },
    /// Ramps Revit's export writes as a container were given the
    /// `IfcRampFlight` that carries their body (#2007, RE-499).
    #[non_exhaustive]
    RampFlights {
        /// Flights written, one per container ramp.
        written: usize,
        /// Container ramps given none: no body, no Revit GlobalId to derive the
        /// flight's from, or pieces, a layer usage or opening cuts of their own.
        left_out: usize,
    },
    /// Legacy sketched stairs were given the two flights per storey stair that
    /// Revit's export writes as their `IfcRelAggregates` parts (#2559).
    #[non_exhaustive]
    LegacyStairFlights {
        /// Stairs given flights.
        stairs: usize,
        /// Flights written.
        flights: usize,
        /// Stair entities left without flights.
        left_out: usize,
    },
    /// The site was asked for (`ExportOptions::site`) and its latitude and
    /// longitude were written on `IfcSite`, whose placement was turned as
    /// Revit's export turns it (RE-505). The note carries no value.
    SiteWritten,
    /// The site was asked for and none was read: a family, a release the
    /// reader does not read (before Revit 2023), or records it refuses.
    SiteNotRead,
    /// The site was written, and the project's internal origin sits away from
    /// its shared origin: Revit's shared-coordinates export moves the site by
    /// that offset, which this export does not, so the building lands that far
    /// from where that export places it (#2218). The note carries no value.
    SiteOffsetNotWritten,
    /// Without the saved graphics, what a device is nested in could not be read either: every
    /// device is written.
    #[non_exhaustive]
    NestedDevicesSkipped {
        /// The reason.
        error: String,
    },
    /// The project's information could not be read. The project is named by its file.
    #[non_exhaustive]
    ProjectNamesSkipped {
        /// The reason.
        error: String,
    },
}

impl ExportNote {
    /// The note with the project's own text replaced, as
    /// [`ExportDiagnostics::anonymize`] replaces it in the diagnostics: the
    /// phase a room fallback is written from. Every other note carries none.
    #[must_use]
    pub fn anonymized(&self) -> Self {
        match self {
            Self::RoomPhaseFallback { rooms, .. } => Self::RoomPhaseFallback {
                phase: crate::redact::ANONYMIZED.to_string(),
                rooms: *rooms,
            },
            other => other.clone(),
        }
    }

    /// Whether this is the room fallback of #1359.
    pub fn is_room_phase_fallback(&self) -> bool {
        matches!(self, Self::RoomPhaseFallback { .. })
    }

    /// Why the step did not run, for the `...Skipped` notes; `None` for a
    /// step that ran.
    pub fn skipped(&self) -> Option<&str> {
        match self {
            Self::SavedMeshesSkipped { error }
            | Self::FamilyRevolutionsSkipped { error }
            | Self::FamilyExtrusionsSkipped { error }
            | Self::RevitPropertySetsSkipped { error }
            | Self::NestedPartsSkipped { error }
            | Self::NestedDevicesSkipped { error }
            | Self::ProjectNamesSkipped { error }
            | Self::RevitSetPlacementSkipped { error }
            | Self::MultistoryStairsSkipped { error }
            | Self::EmbedHostBodiesSkipped { error } => Some(error),
            _ => None,
        }
    }
}

impl fmt::Display for ExportNote {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FamilyRevolutions { added } => write!(
                f,
                "{added} standalone family revolution bodies decoded from native records"
            ),
            Self::FamilyRevolutionsSkipped { error } => {
                write!(f, "family revolution bodies unchanged: {error}")
            }
            Self::SavedMeshes {
                scope,
                candidates,
                replaced,
                partial,
                triangles,
            } => {
                let what = if *scope == SavedMeshScope::All {
                    "bounding-box bodies"
                } else {
                    "door and window bounding-box bodies"
                };
                write!(
                    f,
                    "{replaced} of {candidates} {what} drawn from their saved graphics ({triangles} triangles); {partial} kept their box, their saved graphics not decoding whole"
                )
            }
            Self::SavedMeshesSkipped { error } => {
                write!(f, "saved graphics not read, bodies unchanged: {error}")
            }
            Self::LegacyStairStoreys { stairs, copies } => write!(
                f,
                "{stairs} legacy sketch stairs written once per storey: {copies} storey copies added from their own placed cells"
            ),
            Self::RevitPropertySets {
                elements,
                types,
                untyped_elements,
                properties,
                left_out,
            } => write!(
                f,
                "Revit property sets on {elements} elements and {types} types, and type sets on {untyped_elements} elements of types with no type object ({properties} properties, {left_out} named parameters left out)"
            ),
            Self::RevitPropertySetsSkipped { error } => {
                write!(f, "Revit property sets not written: {error}")
            }
            Self::NestedParts { wholes, parts } => write!(
                f,
                "{parts} nested family instances related to the {wholes} they are placed in"
            ),
            Self::NestedPartsSkipped { error } => {
                write!(f, "nested family instances not related: {error}")
            }
            Self::NestedDevicesSkipped { error } => write!(
                f,
                "devices nested in another not told apart, all are written: {error}"
            ),
            Self::ProjectNamesSkipped { error } => {
                write!(f, "the project is named by its file: {error}")
            }
            Self::RevitSetPlacement {
                elements,
                properties,
                left_out,
            } => write!(
                f,
                "{properties} properties on {elements} elements written where Revit's exporter writes them ({left_out} parameters of a kind not written left out)"
            ),
            Self::RevitSetPlacementSkipped { error } => write!(
                f,
                "properties not placed as Revit's exporter places them: {error}"
            ),
            Self::MultistoryStairs {
                groups,
                copies,
                entities,
                left_out,
            } => write!(
                f,
                "{groups} stairs repeat on other storeys: {copies} copies written ({entities} entities), {left_out} not written"
            ),
            Self::MultistoryStairsSkipped { error } => {
                write!(f, "multistory stairs written once: {error}")
            }
            Self::BaseQuantities { left_out } => {
                write!(f, "{left_out} base quantities left out")
            }
            Self::FamilyExtrusions {
                candidates,
                replaced,
                families,
                families_rebuilt,
                not_rebuilt,
                unplaced,
                unchecked,
                volume_differs,
                vertices_differ,
                surface_differs,
                unwritable,
                with_arcs,
                ambiguous,
            } => write!(
                f,
                "{replaced} of {candidates} saved-mesh bodies drawn from their family's extrusions ({families} families found, {families_rebuilt} rebuilt; {not_rebuilt} had no rebuilt family, {unplaced} no instance transform, {unchecked} a mesh too large to compare; the extrusions did not reproduce the mesh of {volume_differs} by volume, {vertices_differ} by vertices and {surface_differs} by surface; {unwritable} reproduced but not writable; {with_arcs} of the drawn ones have an arc written in a profile; {ambiguous} left alone for sharing a Tag)"
            ),
            Self::FamilyExtrusionsSkipped { error } => {
                write!(f, "family extrusions not read, bodies unchanged: {error}")
            }
            Self::EmbedHostBodies {
                hosts,
                raised,
                partial,
            } => write!(
                f,
                "{raised} of {hosts} walls that embed a curtain wall drawn from their saved graphics, Revit having raised their base; {partial} kept their body, their saved graphics not decoding whole"
            ),
            Self::EmbedHostBodiesSkipped { error } => write!(
                f,
                "walls that embed a curtain wall not read, bodies unchanged: {error}"
            ),
            Self::RoomPhaseFallback { phase, rooms } => write!(
                f,
                "the project's last phase holds no room, so the {rooms} room(s) of {phase:?}, the latest phase that holds any, are written; every other element is of the last phase. Naming the export phase (rvt-ifc --phase, Python's phase=, the MCP phase argument) is exact: naming the last writes no room"
            ),
            Self::RampFlights { written, left_out } => write!(
                f,
                "{written} ramp flights written, each carrying its container ramp's body ({left_out} container ramps given none)"
            ),
            Self::LegacyStairFlights {
                stairs,
                flights,
                left_out,
            } => write!(
                f,
                "{flights} legacy stair flights written on {stairs} stairs ({left_out} legacy stairs given none)"
            ),
            Self::SiteWritten => write!(
                f,
                "the site's latitude and longitude are written on IfcSite, and its placement is turned as Revit's export turns it"
            ),
            Self::SiteNotRead => write!(
                f,
                "no site was read (a family, a release before Revit 2023, or records the reader refuses), so IfcSite carries no latitude or longitude"
            ),
            Self::SiteOffsetNotWritten => write!(
                f,
                "the project's internal origin sits away from its shared origin: Revit's shared-coordinates export moves the site by that offset, which this export does not, so the building lands that far from where that export places it"
            ),
        }
    }
}

/// The model of an export, its diagnostics and what the run noted.
#[derive(Debug)]
#[non_exhaustive]
pub struct ExportRun {
    /// The model to write the IFC (or glTF) from.
    pub model: IfcModel,
    /// What was read, approximated and left out, as `rvt-ifc --diagnostics`
    /// writes it. It already counts the saved meshes, the property
    /// placement, the base quantities and the unread streams.
    pub diagnostics: ExportDiagnostics,
    /// Streams a resource limit kept from being read whole
    /// ([`RevitFile::unread_streams`]), after every step: the model is
    /// missing what they hold. The caller decides whether to write it.
    pub unread: Vec<UnreadStream>,
    /// What the steps reported, in step order.
    pub notes: Vec<ExportNote>,
}

/// The model `rvt-ifc` writes the IFC from, built as `rvt-ifc` builds it, under
/// the default walker limits and with no control. See
/// [`run_export_with_limits_and_control`] for the steps.
///
/// # Errors
///
/// As [`run_export_with_limits_and_control`].
///
/// # Examples
///
/// ```
/// use rvt::RevitFile;
/// use rvt::ifc::{ExportOptions, run_export};
///
/// let mut rf = RevitFile::open("corpus/tier1/architectural-2024/architectural-2024.rvt")?;
/// let run = run_export(&mut rf, &ExportOptions::default())?;
/// println!("{} entities", run.model.entities.len());
/// for note in &run.notes {
///     println!("{note}");
/// }
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn run_export(rf: &mut RevitFile, options: &ExportOptions) -> Result<ExportRun> {
    run_export_with_limits(rf, options, WalkerLimits::default())
}

/// [`run_export`] under the resource limits of `limits`, with no control.
///
/// # Errors
///
/// As [`run_export_with_limits_and_control`].
pub fn run_export_with_limits(
    rf: &mut RevitFile,
    options: &ExportOptions,
    limits: WalkerLimits,
) -> Result<ExportRun> {
    run_export_with_limits_and_control(rf, options, limits, &WalkerControl::default())
}

/// The model `rvt-ifc` writes the IFC from, built as `rvt-ifc` builds it:
///
/// 1. the phase, when `options.phase` names one (before anything is read);
/// 2. the exporter `options.kind` names, under `limits`;
/// 3. the element provenance table in the diagnostics, when asked, from the
///    walk step 2 made;
/// 4. the bodies drawn from saved graphics, for the Document and
///    DiagnosticProxies kinds;
/// 5. Revit's parameter sets and their placement, when asked;
/// 6. the base quantities left out, when asked;
/// 7. the log of per-element decisions in the diagnostics, when asked, from the
///    decisions step 2 made and the final model;
/// 8. the unread streams recorded in the diagnostics, which steps 4 and 5 may
///    have added to.
///
/// The saved graphics, the parameter sets and the placement only add to the
/// export: when one cannot be read, the export goes ahead without it and the
/// note says so. A cancelled `control` ends the run with
/// [`Error::Cancelled`](crate::Error::Cancelled) and nothing is kept;
/// `control` also receives the walk's progress. The document exporter and the
/// steps after it use it; the diagnostic-proxies and placeholder exporters
/// take none, as before.
///
/// A handle may be exported at one phase and then at another: choosing a
/// different phase drops the memoised walk that holds what the phase leaves
/// out ([`RevitFile::set_export_phase`]), so each export is the one a handle
/// opened for that phase gives, and giving the phase the handle already has
/// keeps what it read. `options.phase` of `None` leaves the handle's phase as
/// it is; [`RevitFile::clear_export_phase`] goes back to the default, the
/// project's last with the rooms' fallback where the last holds no room
/// ([`RevitFile::room_phase_fallback`], #1359), which a phase named, the last
/// included, does not have.
///
/// # Errors
///
/// The errors of reading the file, as
/// [`RvtDocExporter::export_with_diagnostics`] lists them; a phase the file
/// does not have as [`Error::InvalidInput`](crate::Error::InvalidInput);
/// [`Error::Cancelled`](crate::Error::Cancelled) once `control` is cancelled.
pub fn run_export_with_limits_and_control(
    rf: &mut RevitFile,
    options: &ExportOptions,
    limits: WalkerLimits,
    control: &WalkerControl,
) -> Result<ExportRun> {
    // A reader that stops at its work budget in any step is kept with the
    // file, and the diagnostics report every stop it holds (#1833): a step
    // that reads back what an earlier export memoised stops nowhere itself.
    let stops = crate::budget::Notes::open();
    let run = run_export_steps(rf, options, limits, control);
    rf.keep_budget_stops(stops.close());
    let mut run = run?;
    super::record_work_budget_stops(&mut run.diagnostics, rf.budget_stops());
    Ok(run)
}

/// [`run_export_with_limits_and_control`]'s steps.
fn run_export_steps(
    rf: &mut RevitFile,
    options: &ExportOptions,
    limits: WalkerLimits,
    control: &WalkerControl,
) -> Result<ExportRun> {
    if let Some(phase) = &options.phase {
        rf.set_export_phase(phase)?;
    }
    rf.set_reinforcement_off(options.no_reinforcement);
    // #1360: the readers note the copy they take each value from only when the
    // table that lists them is asked for.
    rf.record_value_sources(options.element_provenance && options.kind != ExportKind::Placeholder);
    // #1389: the frames of a Revit 2008 to 2023 file that stop are listed only
    // for the log of decisions; their counts are kept either way.
    rf.record_frame_decisions(options.export_decisions);
    let result = match options.kind {
        ExportKind::Document => RvtDocExporter.export_with_diagnostics_mode_limits_and_control(
            rf,
            options.mode,
            limits,
            control,
        )?,
        ExportKind::DiagnosticProxies => {
            DiagnosticRvtDocExporter.export_with_diagnostics_and_limits(rf, limits)?
        }
        ExportKind::Placeholder => PlaceholderExporter.export_with_diagnostics(rf)?,
    };
    let mut model = result.model;
    let mut diagnostics = result.diagnostics;
    let mut decisions = result.decisions;
    let mut notes = Vec::new();
    // #1359: the rooms of an earlier phase, written because the last phase
    // holds none.
    if let Some(fallback) = &diagnostics.room_phase_fallback {
        notes.push(ExportNote::RoomPhaseFallback {
            phase: fallback.phase.clone(),
            rooms: fallback.rooms,
        });
    }

    // #1325: built from the walk the exporter just made, which the handle
    // memoised, before the steps below touch the handle again. The log of
    // decisions (#1326) reads the same table for the place of an element's
    // record, so where it is asked for without the table in the diagnostics
    // the table is built here and kept apart, then dropped.
    let mut log_provenance = None;
    if options.kind != ExportKind::Placeholder {
        if options.element_provenance {
            control.check()?;
            diagnostics.decoded.element_provenance =
                Some(super::element_provenance::build(rf, limits));
        } else if options.export_decisions {
            control.check()?;
            log_provenance = Some(super::element_provenance::build(rf, limits));
        }
    }

    // #1977: the stairs that repeat are read here, while the
    // handle still holds the partitions' inflated copies, which the
    // saved-graphics pass below lets go: a read after it inflates the whole
    // file again for these records alone.
    let multistory = if options.kind == ExportKind::Document {
        super::multistory_stairs::read(rf, &model)
    } else {
        Ok(None)
    };
    // #2559: the flights of legacy sketched stairs come from their
    // symbols' run and tread records, read here for the same reason as the
    // multistory records above.
    let legacy_flights = if options.kind == ExportKind::Document {
        super::legacy_stair_flights::read(rf, &model)
    } else {
        None
    };
    let railings = match &multistory {
        Ok(Some(read)) => read.railings(&model),
        _ => BTreeMap::new(),
    };
    let mut railing_copies = super::multistory_stairs::RailingCopies::new();

    // RE-565: a wall's layers don't go on past a floor that covers its whole end. Before the
    // saved graphics, whose pass writes a wall's quantities by the height it's drawn with.
    if super::wall_columns::end_layers_at_floors(&mut model) > 0 {
        recount_exported(&mut diagnostics, &model);
    }

    let scope = match (options.kind, options.saved_meshes) {
        (ExportKind::Placeholder, _) | (_, SavedMeshChoice::Off) => None,
        (_, SavedMeshChoice::All) => Some(SavedMeshScope::All),
        (_, SavedMeshChoice::Default | SavedMeshChoice::DoorsAndWindows)
            if options.family_extrusions =>
        {
            Some(SavedMeshScope::All)
        }
        (_, SavedMeshChoice::Default) => default_scope(rf),
        (_, SavedMeshChoice::DoorsAndWindows) => {
            default_scope(rf).map(|_| SavedMeshScope::DoorsAndWindows)
        }
    };
    // The elements that draw nothing, by index, where the saved graphics are read.
    let mut draw_nothing: BTreeSet<usize> = BTreeSet::new();
    let mut graphics_read = false;
    if let Some(scope) = scope {
        #[cfg(feature = "unstable-research")]
        let rendered_content = options.saved_mesh_fidelity.rendered_content;
        #[cfg(not(feature = "unstable-research"))]
        let rendered_content = true;
        match attach_for_export(
            rf,
            &mut model,
            scope,
            options.saved_mesh_limits,
            AttachSwitches {
                rendered_content,
                site_lines: options.site_lines,
                railings: &railings,
            },
            control,
        ) {
            Ok(report) => {
                railing_copies.extend(report.railing_copies);
                draw_nothing.extend(&report.draw_nothing);
                graphics_read = scope == SavedMeshScope::All;
                recount_exported(&mut diagnostics, &model);
                if report.candidates > 0 {
                    notes.push(ExportNote::SavedMeshes {
                        scope,
                        candidates: report.candidates,
                        replaced: report.replaced,
                        partial: report.partial,
                        triangles: report.triangles,
                    });
                }
                if report.legacy_stairs_split > 0 {
                    notes.push(ExportNote::LegacyStairStoreys {
                        stairs: report.legacy_stairs_split,
                        copies: report.legacy_stair_copies,
                    });
                }
                if report.embed_hosts > 0 {
                    notes.push(ExportNote::EmbedHostBodies {
                        hosts: report.embed_hosts,
                        raised: report.embed_raised,
                        partial: report.embed_partial,
                    });
                }
                if let Some(error) = report.embed_error {
                    notes.push(ExportNote::EmbedHostBodiesSkipped { error });
                }
            }
            Err(error) => {
                control.check()?;
                notes.push(ExportNote::SavedMeshesSkipped {
                    error: error.to_string(),
                });
                // #1645: the boxes the pass was to look at keep their body, and say why.
                if note_not_offered(&mut model, "pass_failed") > 0 {
                    recount_exported(&mut diagnostics, &model);
                }
            }
        }
    } else if options.kind != ExportKind::Placeholder {
        // #1645: no pass was offered, so each box says why it is one: the caller
        // turned the pass off, or the release's saved graphics are not read.
        let why = if matches!(options.saved_meshes, SavedMeshChoice::Off) {
            "saved_meshes_off"
        } else if rf.basic_file_info().is_ok() {
            "release_outside_2015_to_2027"
        } else {
            "release_not_read"
        };
        if note_not_offered(&mut model, why) > 0 {
            recount_exported(&mut diagnostics, &model);
        }
    }

    // Without the saved graphics nobody can tell whether a device nested in another draws
    // anything. Most don't (RE-79).
    if !graphics_read && options.kind != ExportKind::Placeholder {
        let nested = match super::left_out::nested_devices(rf, &model) {
            Ok(nested) => nested,
            Err(error) => {
                control.check()?;
                notes.push(ExportNote::NestedDevicesSkipped {
                    error: format!("{error:#}"),
                });
                BTreeSet::new()
            }
        };
        let left_out = super::left_out::leave_out(&mut model, &nested);
        if !left_out.is_empty() {
            super::record_left_out(
                &mut diagnostics.skipped,
                &mut decisions,
                super::left_out::NESTED_REASON,
                None,
                left_out,
                super::ClassesBy::Class,
            );
            recount_exported(&mut diagnostics, &model);
        }
    }

    // #2368: a family instance is the whole of the ones nested in it, where that's asked for.
    if options.nested_parts && options.kind != ExportKind::Placeholder {
        match super::nested_parts::attach(rf, &mut model, &mut draw_nothing) {
            Ok(report) => {
                recount_exported(&mut diagnostics, &model);
                notes.push(ExportNote::NestedParts {
                    wholes: report.wholes,
                    parts: report.parts,
                });
            }
            Err(error) => {
                control.check()?;
                notes.push(ExportNote::NestedPartsSkipped {
                    error: format!("{error:#}"),
                });
            }
        }
    }
    // RE-557: one that draws nothing is no element of Revit's export.
    let left_out = super::left_out::leave_out(&mut model, &draw_nothing);
    if !left_out.is_empty() {
        super::record_left_out(
            &mut diagnostics.skipped,
            &mut decisions,
            super::left_out::DRAWS_NOTHING_REASON,
            None,
            left_out,
            super::ClassesBy::Class,
        );
        recount_exported(&mut diagnostics, &model);
    }

    // #1635 (RE-509), RE-524: a railing or a toposolid the pass did not draw from
    // its mesh is written with no body rather than its record box.
    if withhold_railing_boxes(&mut model) + withhold_toposolid_boxes(rf, &mut model) > 0 {
        recount_exported(&mut diagnostics, &model);
    }

    // RE-565: a wall's layers don't go on past a floor that covers its whole end.
    if super::wall_columns::end_layers_at_floors(&mut model) > 0 {
        recount_exported(&mut diagnostics, &model);
    }
    // RE-522: a wall gives way to the columns joined to it. After the saved
    // meshes, which stand a wall of one layer where Revit cut it already.
    if let Some(columns) = rf.wall_columns() {
        if super::wall_columns::cut_walls_at_columns(&mut model, &columns) > 0 {
            recount_exported(&mut diagnostics, &model);
        }
    }
    // RE-558: an opening is the solid its door's or window's family cuts.
    if let Some(solids) = rf.opening_solids() {
        super::opening_solids::attach(&mut model, &solids);
    }
    // RE-521: a wall's layers don't go on past an opening that takes its end.
    if super::wall_columns::end_layers_at_openings(&mut model) > 0 {
        recount_exported(&mut diagnostics, &model);
    }

    if options.family_extrusions && options.kind != ExportKind::Placeholder {
        match super::family_extrusions::attach_with_control(rf, &mut model, control) {
            Ok(report) => {
                recount_exported(&mut diagnostics, &model);
                notes.push(ExportNote::FamilyExtrusions {
                    candidates: report.candidates,
                    replaced: report.replaced,
                    families: report.families,
                    families_rebuilt: report.families_rebuilt,
                    not_rebuilt: report.not_rebuilt,
                    unplaced: report.unplaced,
                    unchecked: report.unchecked,
                    volume_differs: report.volume_differs,
                    vertices_differ: report.vertices_differ,
                    surface_differs: report.surface_differs,
                    unwritable: report.unwritable,
                    with_arcs: report.with_arcs,
                    ambiguous: report.ambiguous,
                });
            }
            Err(error) => {
                control.check()?;
                notes.push(ExportNote::FamilyExtrusionsSkipped {
                    error: format!("{error:#}"),
                });
            }
        }
    }

    // The standalone form has validated geometry but no measured IFC product
    // category. Modes requiring mapped types must not gain a proxy here.
    if options.kind == ExportKind::Document && options.mode == ExportQualityMode::Scaffold {
        match super::family_revolutions::attach(rf, &mut model, control) {
            Ok(0) => {}
            Ok(added) => {
                recount_exported(&mut diagnostics, &model);
                diagnostics.warnings.retain(|warning| {
                    warning != "No building elements were exported; output is scaffold-only."
                });
                diagnostics.confidence = super::export_confidence_summary(
                    diagnostics.mode,
                    &diagnostics.exported,
                    diagnostics.confidence.has_project_metadata,
                    0,
                    diagnostics.warnings.len(),
                    diagnostics.confidence.unexported_element_records,
                );
                notes.push(ExportNote::FamilyRevolutions { added });
            }
            Err(error) => {
                control.check()?;
                notes.push(ExportNote::FamilyRevolutionsSkipped {
                    error: format!("{error:#}"),
                });
            }
        }
    }

    if options.revit_property_sets {
        match super::revit_property_sets::attach_counting_local_only(rf, &mut model) {
            Ok((report, local_only_values)) => {
                // The sets are entities of the model: the counts follow them,
                // as after every other step that changes the model.
                recount_exported(&mut diagnostics, &model);
                diagnostics.revit_property_sets_local_only_values = Some(local_only_values);
                notes.push(ExportNote::RevitPropertySets {
                    elements: report.elements,
                    types: report.types,
                    untyped_elements: report.untyped_elements,
                    properties: report.properties,
                    left_out: report.left_out,
                });
            }
            Err(error) => {
                control.check()?;
                notes.push(ExportNote::RevitPropertySetsSkipped {
                    error: format!("{error:#}"),
                });
            }
        }
    }

    if options.revit_set_placement {
        match super::revit_set_placement::attach(rf, &mut model) {
            Ok(report) => {
                recount_exported(&mut diagnostics, &model);
                notes.push(ExportNote::RevitSetPlacement {
                    elements: report.elements,
                    properties: report.properties,
                    left_out: report.left_out,
                });
            }
            Err(error) => {
                control.check()?;
                notes.push(ExportNote::RevitSetPlacementSkipped {
                    error: format!("{error:#}"),
                });
            }
        }
    }

    // #2007: a container ramp's body moves to its one IfcRampFlight, after
    // every step above that sets or replaces a body.
    let flights = super::ramp_flights::attach(&mut model);
    if flights.written > 0 {
        recount_exported(&mut diagnostics, &model);
    }
    if flights.written > 0 || flights.left_out > 0 {
        notes.push(ExportNote::RampFlights {
            written: flights.written,
            left_out: flights.left_out,
        });
    }

    // RE-658: Revit's export names the project and its building by the project's information.
    if options.kind != ExportKind::Placeholder {
        match super::project_names::attach(rf, &mut model) {
            Ok(true) => recount_exported(&mut diagnostics, &model),
            Ok(false) => {}
            Err(error) => {
                control.check()?;
                notes.push(ExportNote::ProjectNamesSkipped {
                    error: format!("{error:#}"),
                });
            }
        }
    }

    if options.site {
        match rf.site_location() {
            Some(site) => {
                model.site_reference = Some(super::SiteReference::new(
                    site.latitude_degrees,
                    site.longitude_degrees,
                    site.internal_x_axis_turn_degrees,
                ));
                notes.push(ExportNote::SiteWritten);
                // The offset is not written yet (#2218); say so rather than
                // let a turned, located site pass for Revit's placement.
                if site
                    .internal_origin_in_shared_feet
                    .iter()
                    .any(|v| v.abs() > 1e-6)
                {
                    notes.push(ExportNote::SiteOffsetNotWritten);
                }
            }
            None => notes.push(ExportNote::SiteNotRead),
        }
    }

    // #1977: Revit's export writes a multistory stair once per storey. The
    // stairs were read above; the copies are written after the passes above, so
    // that a copy is its original as they left it, and before the base
    // quantities are left out, which reaches the copies too.
    match multistory {
        Ok(Some(read)) => {
            let report = super::multistory_stairs::attach(&mut model, &read, &railing_copies);
            if report.copies > 0 {
                recount_exported(&mut diagnostics, &model);
            }
            notes.push(ExportNote::MultistoryStairs {
                groups: report.stairs,
                copies: report.copies,
                entities: report.entities,
                left_out: report.left_out.values().sum(),
            });
        }
        Ok(None) => {}
        Err(error) => {
            control.check()?;
            notes.push(ExportNote::MultistoryStairsSkipped {
                error: format!("{error:#}"),
            });
        }
    }

    // #2559: a legacy stair's flights hang off the stair, one pair per storey
    // stair (the storey-split pass above made the copies), and are not
    // contained in a storey.
    if let Some(read) = &legacy_flights {
        let report = super::legacy_stair_flights::attach(&mut model, read);
        if report.stairs > 0 {
            recount_exported(&mut diagnostics, &model);
        }
        notes.push(ExportNote::LegacyStairFlights {
            stairs: report.stairs,
            flights: report.written,
            left_out: report.left_out,
        });
    }

    if options.no_base_quantities {
        let left_out = leave_out_base_quantities(&mut model);
        recount_exported(&mut diagnostics, &model);
        notes.push(ExportNote::BaseQuantities { left_out });
    }

    // RE-589: every element's materials are known, so its body's parts can be held to them.
    super::body_styles::settle(&mut model);

    // #1360: the model is final, so the bodies the saved graphics and the
    // family extrusions replaced name their own sources.
    if let Some(table) = diagnostics.decoded.element_provenance.as_mut() {
        super::element_provenance::attach_value_sources(table, rf, &model);
    }

    // #1326: the decisions the `skipped` counts were made from, and those
    // behind the final model's box bodies and outlines.
    if options.export_decisions && options.kind != ExportKind::Placeholder {
        control.check()?;
        let mut all = decisions;
        all.extend(super::model_decisions(&model));
        let table = diagnostics
            .decoded
            .element_provenance
            .as_ref()
            .or(log_provenance.as_ref());
        let log = super::export_decisions::ExportDecisionLog::build(all, table);
        diagnostics.export_decisions = Some(log);
    }

    // #1075: the steps above may have read more streams than the export did.
    record_unread_streams(&mut diagnostics, rf.unread_streams());
    let unread = rf.unread_streams().to_vec();
    Ok(ExportRun {
        model,
        diagnostics,
        unread,
        notes,
    })
}
