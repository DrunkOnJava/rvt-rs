//! Revit class / category → IFC4 entity type mapping table.
//!
//! Every concrete [`crate::walker::ElementDecoder`] implementation
//! ultimately needs to know "when I emit this as IFC, what entity
//! type should it be?" This module is the single source of truth for
//! that mapping. Keeping it data-driven (a static table) instead of
//! scattered through per-class code means:
//!
//! - Adding a new Revit class gets one line here.
//! - IFC2X3 / IFC4 / IFC4.3 migration is a table swap.
//! - Tests can sweep every entry for spec conformance.
//!
//! See buildingSMART's MVD / IDM documentation for the canonical
//! entity choices per class category.

/// Mapping entry: Revit class → IFC entity type + optional
/// `PredefinedType` enum value.
///
/// `ifc_type` is the uppercase STEP entity name (e.g. `"IFCWALL"`,
/// `"IFCSLAB"`). `predefined_type` is the value that goes into the
/// entity's `PredefinedType` attribute when present (e.g.
/// `"FLOOR"` / `"ROOF"` for IfcSlab, `"BEAM"` for IfcBeam).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Mapping {
    pub revit_class: &'static str,
    pub ifc_type: &'static str,
    pub predefined_type: Option<&'static str>,
}

/// Lookup table, checked at test time for uniqueness + completeness.
///
/// Ordered by a rough "primary Revit category" sort so reviewers
/// scanning the list see related entries together.
pub const MAPPINGS: &[Mapping] = &[
    // Spatial containers (project scaffolding — already handled by
    // the RvtDocExporter but listed here for the lookup to cover
    // the full Revit vocabulary).
    Mapping {
        revit_class: "Level",
        ifc_type: "IFCBUILDINGSTOREY",
        predefined_type: None,
    },
    Mapping {
        revit_class: "Grid",
        ifc_type: "IFCGRID",
        predefined_type: None,
    },
    // Architectural — walls and hosted elements.
    //
    // `.NOTDEFINED.` rather than `.STANDARD.` is the authoring
    // witness's own choice, not a shrug (#220): on
    // `2024_Core_Interior_slim.ifc` Revit's exporter writes
    // `.NOTDEFINED.` on all 360 `IFCWALL` rows, including the ones
    // whose body is a plain `SweptSolid` that `.STANDARD.` would
    // describe. Agreement with the recorded export is what the
    // verdicts score, so where an edge shows the witness's answer we
    // take it.
    Mapping {
        revit_class: "Wall",
        ifc_type: "IFCWALL",
        predefined_type: Some("NOTDEFINED"),
    },
    Mapping {
        revit_class: "ArcWall",
        ifc_type: "IFCWALL",
        predefined_type: Some("NOTDEFINED"),
    },
    // Also a wall a mullion names (RE-46). Revit's IFC4 export of Snowdon
    // Towers writes `.NOTDEFINED.` on all 60 of its `IFCCURTAINWALL` rows;
    // 42 are bodiless aggregates of their panels and mullions, and the
    // other 18 are panels that hold a basic wall (`CurtainPanelWall`).
    Mapping {
        revit_class: "CurtainWall",
        ifc_type: "IFCCURTAINWALL",
        predefined_type: Some("NOTDEFINED"),
    },
    // A curtain panel that holds a basic wall (RE-64). Revit's export of
    // Snowdon Towers writes all 18 as `IFCCURTAINWALL` with their own body,
    // nested under the curtain wall they are panels of (RE-72); these are
    // the only curtain walls there that carry a body.
    Mapping {
        revit_class: "CurtainPanelWall",
        ifc_type: "IFCCURTAINWALL",
        predefined_type: Some("NOTDEFINED"),
    },
    // Revit writes `.DOOR.` on all 132 `IFCDOOR` rows and `.WINDOW.`
    // on all 6 `IFCWINDOW` rows of the same export (#220); emitting
    // `$` there dropped a value the witness had already shown.
    Mapping {
        revit_class: "Door",
        ifc_type: "IFCDOOR",
        predefined_type: Some("DOOR"),
    },
    Mapping {
        revit_class: "Window",
        ifc_type: "IFCWINDOW",
        predefined_type: Some("WINDOW"),
    },
    // Architectural — horizontal elements.
    Mapping {
        revit_class: "Floor",
        ifc_type: "IFCSLAB",
        predefined_type: Some("FLOOR"),
    },
    // A Revit building pad is not a floor, but Revit's own exporter
    // emits it as `IfcSlab` with `PredefinedType = .FLOOR.` — see the
    // `Pad:Site Pad:21975` row in the Core Interior reference export
    // (#212, RE-22). The class stays `BuildingPad` so the mapping is
    // visible here rather than hidden behind a relabelled decode.
    Mapping {
        revit_class: "BuildingPad",
        ifc_type: "IFCSLAB",
        predefined_type: Some("FLOOR"),
    },
    Mapping {
        revit_class: "Roof",
        ifc_type: "IFCROOF",
        predefined_type: None,
    },
    Mapping {
        revit_class: "Ceiling",
        ifc_type: "IFCCOVERING",
        predefined_type: Some("CEILING"),
    },
    // Architectural — circulation.
    Mapping {
        revit_class: "Stair",
        ifc_type: "IFCSTAIR",
        predefined_type: None,
    },
    Mapping {
        revit_class: "Railing",
        ifc_type: "IFCRAILING",
        predefined_type: None,
    },
    // Curtain-wall parts (RE-33): Revit's IFC4 export writes a mullion as
    // `IfcMember` `.MULLION.` and a panel as `IfcPlate` `.CURTAIN_PANEL.`.
    Mapping {
        revit_class: "CurtainWallMullion",
        ifc_type: "IFCMEMBER",
        predefined_type: Some("MULLION"),
    },
    Mapping {
        revit_class: "CurtainWallPanel",
        ifc_type: "IFCPLATE",
        predefined_type: Some("CURTAIN_PANEL"),
    },
    // `OST_Cornices`: Revit's IFC4 export writes a wall sweep as
    // `IfcBuildingElementProxy` `.NOTDEFINED.` (RE-33).
    Mapping {
        revit_class: "WallSweep",
        ifc_type: "IFCBUILDINGELEMENTPROXY",
        predefined_type: Some("NOTDEFINED"),
    },
    Mapping {
        revit_class: "Ramp",
        ifc_type: "IFCRAMP",
        predefined_type: None,
    },
    // Structural — load-bearing elements.
    Mapping {
        revit_class: "Column",
        ifc_type: "IFCCOLUMN",
        predefined_type: Some("COLUMN"),
    },
    Mapping {
        revit_class: "StructuralColumn",
        ifc_type: "IFCCOLUMN",
        predefined_type: Some("COLUMN"),
    },
    Mapping {
        revit_class: "StructuralFraming",
        ifc_type: "IFCBEAM",
        predefined_type: Some("BEAM"),
    },
    Mapping {
        revit_class: "StructuralFoundation",
        ifc_type: "IFCFOOTING",
        predefined_type: None,
    },
    Mapping {
        revit_class: "Rebar",
        ifc_type: "IFCREINFORCINGBAR",
        predefined_type: None,
    },
    // Tracker: IFC-10.
    // Structural — secondary members.
    // IfcMember is IFC4's entity for structural elements that aren't
    // the primary load path: bracing, trusses, studs, girts, purlins,
    // mullions, posts. Revit distinguishes these via the Family
    // Symbol / PredefinedType on the StructuralFraming class. When
    // the walker can identify the subtype, route through one of these
    // entries; otherwise StructuralFraming stays on the IfcBeam row
    // above.
    Mapping {
        revit_class: "Brace",
        ifc_type: "IFCMEMBER",
        predefined_type: Some("BRACE"),
    },
    // RE-537: a beam system and a truss, each holding its beams, on the 106 and 2 of
    // four projects' IFC4 exports by Revit 2024 and 2026.
    Mapping {
        revit_class: "BeamSystem",
        ifc_type: "IFCELEMENTASSEMBLY",
        predefined_type: Some("BEAM_GRID"),
    },
    Mapping {
        revit_class: "Truss",
        ifc_type: "IFCELEMENTASSEMBLY",
        predefined_type: Some("TRUSS"),
    },
    // RE-600: an assembly of any elements, on the 3 of BIM-Speed's Vitoria in Revit 2024's export.
    Mapping {
        revit_class: "AssemblyInstance",
        ifc_type: "IFCELEMENTASSEMBLY",
        predefined_type: Some("NOTDEFINED"),
    },
    Mapping {
        revit_class: "StructuralTruss",
        ifc_type: "IFCMEMBER",
        predefined_type: Some("CHORD"),
    },
    Mapping {
        revit_class: "Purlin",
        ifc_type: "IFCMEMBER",
        predefined_type: Some("PURLIN"),
    },
    Mapping {
        revit_class: "Post",
        ifc_type: "IFCMEMBER",
        predefined_type: Some("POST"),
    },
    Mapping {
        revit_class: "Stud",
        ifc_type: "IFCMEMBER",
        predefined_type: Some("STUD"),
    },
    Mapping {
        revit_class: "Strut",
        ifc_type: "IFCMEMBER",
        predefined_type: Some("STRUT"),
    },
    Mapping {
        revit_class: "Girt",
        ifc_type: "IFCMEMBER",
        predefined_type: Some("MEMBER"),
    },
    Mapping {
        revit_class: "Rafter",
        ifc_type: "IFCMEMBER",
        predefined_type: Some("RAFTER"),
    },
    // Spatial zoning.
    //
    // `.SPACE.` rather than `.INTERNAL.` (#220): Revit writes
    // `.SPACE.` on all 116 `IFCSPACE` rows of
    // `2024_Core_Interior_slim.ifc`, and on the 30 Areas of the BIM4LCA
    // office (#763). `Space` keeps `None`: no recorded edge shows what
    // the witness does with that Revit class, and inventing a value is
    // the thing this table exists to avoid.
    Mapping {
        revit_class: "Room",
        ifc_type: "IFCSPACE",
        predefined_type: Some("SPACE"),
    },
    Mapping {
        revit_class: "Area",
        ifc_type: "IFCSPACE",
        predefined_type: Some("SPACE"),
    },
    // RE-528: `NOTDEFINED` on the 87 MEP spaces of Revit 2024's and 2026's IFC4
    // exports of `rme_basic` and `rme_advanced`.
    Mapping {
        revit_class: "Space",
        ifc_type: "IFCSPACE",
        predefined_type: Some("NOTDEFINED"),
    },
    // Furnishings / equipment.
    Mapping {
        revit_class: "Furniture",
        ifc_type: "IFCFURNITURE",
        predefined_type: None,
    },
    // RE-352: system furniture is `IfcSystemFurnitureElement` in Revit's exports.
    Mapping {
        revit_class: "FurnitureSystem",
        ifc_type: "IFCSYSTEMFURNITUREELEMENT",
        predefined_type: None,
    },
    Mapping {
        revit_class: "Casework",
        ifc_type: "IFCFURNITURE",
        predefined_type: None,
    },
    Mapping {
        revit_class: "LightingFixture",
        ifc_type: "IFCLIGHTFIXTURE",
        predefined_type: None,
    },
    Mapping {
        revit_class: "ElectricalEquipment",
        ifc_type: "IFCBUILDINGELEMENTPROXY",
        predefined_type: None,
    },
    Mapping {
        revit_class: "ElectricalFixture",
        ifc_type: "IFCBUILDINGELEMENTPROXY",
        predefined_type: None,
    },
    Mapping {
        revit_class: "MechanicalEquipment",
        ifc_type: "IFCBUILDINGELEMENTPROXY",
        predefined_type: None,
    },
    // #96: the IFC4 subtype of what Revit's export of RE1 Electrical (IFC2x3)
    // writes: fire alarm devices are IfcDistributionControlElement typed
    // IfcAlarmType, so IfcAlarm; data devices (its thermostats) are
    // IfcFlowTerminal typed IfcElectricApplianceType, so IfcElectricAppliance.
    // Lighting devices, electrical fixtures and electrical and mechanical
    // equipment are proxies there, and stay proxies.
    Mapping {
        revit_class: "LightingDevice",
        ifc_type: "IFCBUILDINGELEMENTPROXY",
        predefined_type: None,
    },
    Mapping {
        revit_class: "FireAlarmDevice",
        ifc_type: "IFCALARM",
        predefined_type: None,
    },
    Mapping {
        revit_class: "DataDevice",
        ifc_type: "IFCELECTRICAPPLIANCE",
        predefined_type: None,
    },
    // RE-531 (#792): the default of Revit 2024's and 2026's IFC4 exports, on every one
    // of the 345 fixtures of six files whose family asks for no other class. The ones
    // that are `IfcSanitaryTerminal` there carry that "Export to IFC As" value.
    Mapping {
        revit_class: "PlumbingFixture",
        ifc_type: "IFCFLOWTERMINAL",
        predefined_type: None,
    },
    Mapping {
        revit_class: "SpecialtyEquipment",
        ifc_type: "IFCBUILDINGELEMENTPROXY",
        predefined_type: None,
    },
    // Ducts and pipes (RE-33), as their IFC4 distribution-element types.
    Mapping {
        revit_class: "Duct",
        ifc_type: "IFCDUCTSEGMENT",
        predefined_type: None,
    },
    Mapping {
        revit_class: "DuctFitting",
        ifc_type: "IFCDUCTFITTING",
        predefined_type: None,
    },
    Mapping {
        revit_class: "Pipe",
        ifc_type: "IFCPIPESEGMENT",
        predefined_type: None,
    },
    Mapping {
        revit_class: "PipeFitting",
        ifc_type: "IFCPIPEFITTING",
        predefined_type: None,
    },
    // #2392: pipe and duct insulation are `IfcCovering`s of the element they
    // insulate, with the predefined type `IfcCoveringTypeEnum` gives them.
    Mapping {
        revit_class: "PipeInsulation",
        ifc_type: "IFCCOVERING",
        predefined_type: Some("INSULATION"),
    },
    Mapping {
        revit_class: "DuctInsulation",
        ifc_type: "IFCCOVERING",
        predefined_type: Some("INSULATION"),
    },
    // Sprinklers as the `IfcFireSuppressionTerminal` Revit 2024's IFC4 export
    // of `rme_basic` (2024), run on Autodesk's cloud engine, writes for all six
    // (#2245).
    Mapping {
        revit_class: "Sprinkler",
        ifc_type: "IFCFIRESUPPRESSIONTERMINAL",
        predefined_type: None,
    },
    // RE-319: conduits, their fittings and gutters, as the IFC4 subtypes of
    // the `IfcFlowSegment` and `IfcFlowFitting` Revit's IFC2X3 export of
    // BIM-Speed Vitoria `ALD26 Before` writes for all 102, 74 and 2 (revit-ifc's
    // `IFCCompatibilityType` writes the subtypes in IFC2X3 as those
    // supertypes). The same export types them by the IFC4 entities these are:
    // `IfcCableCarrierSegmentType` (102 of 102), `IfcCableCarrierFittingType`
    // (74 of 74) and `IfcPipeSegmentType` with `PredefinedType` `GUTTER` (2 of
    // 2). RE-526: Revit 2026's IFC4 exports of `rme_advanced` and Snowdon Towers
    // Electrical, and Revit 2024's of `rme_basic`, write a conduit as
    // `CONDUITSEGMENT` (19, 530 and 20) and the first its 17 cable trays as
    // `CABLETRAYSEGMENT`, the 14 tray fittings like conduit fittings with
    // `NOTDEFINED`.
    Mapping {
        revit_class: "Conduit",
        ifc_type: "IFCCABLECARRIERSEGMENT",
        predefined_type: Some("CONDUITSEGMENT"),
    },
    Mapping {
        revit_class: "ConduitFitting",
        ifc_type: "IFCCABLECARRIERFITTING",
        predefined_type: None,
    },
    Mapping {
        revit_class: "CableTray",
        ifc_type: "IFCCABLECARRIERSEGMENT",
        predefined_type: Some("CABLETRAYSEGMENT"),
    },
    Mapping {
        revit_class: "CableTrayFitting",
        ifc_type: "IFCCABLECARRIERFITTING",
        predefined_type: None,
    },
    // RE-526: a flexible duct as Revit 2024's and 2026's IFC4 exports write all
    // 113 of `rme_basic` and `rme_advanced` and 31 of Snowdon Towers HVAC.
    Mapping {
        revit_class: "FlexDuct",
        ifc_type: "IFCDUCTSEGMENT",
        predefined_type: Some("FLEXIBLESEGMENT"),
    },
    // RE-526: a pipe accessory, a valve or not (the 126 of Snowdon Towers
    // Plumbing hold water meters), as Revit 2024's IFC4 export writes all 126.
    Mapping {
        revit_class: "PipeAccessory",
        ifc_type: "IFCVALVE",
        predefined_type: None,
    },
    // RE-526: a duct accessory and a communication device as Revit 2019's IFC4
    // export of a contributor's MEP project writes them, all 1,805 and all 96
    // (#2400).
    Mapping {
        revit_class: "DuctAccessory",
        ifc_type: "IFCBUILDINGELEMENTPROXY",
        predefined_type: None,
    },
    Mapping {
        revit_class: "CommunicationDevice",
        ifc_type: "IFCBUILDINGELEMENTPROXY",
        predefined_type: None,
    },
    // RE-526: the 31 water heaters and 4 mains connections of Snowdon Towers
    // Plumbing, as Revit 2024's IFC4 export writes them.
    Mapping {
        revit_class: "PlumbingEquipment",
        ifc_type: "IFCBUILDINGELEMENTPROXY",
        predefined_type: None,
    },
    // RE-641: as the IFC4 exports of Revit 2024, 2025, 2026 and 2027 write one family of
    // each of these categories.
    Mapping {
        revit_class: "MedicalEquipment",
        ifc_type: "IFCMEDICALDEVICE",
        predefined_type: None,
    },
    Mapping {
        revit_class: "FireProtection",
        ifc_type: "IFCFIRESUPPRESSIONTERMINAL",
        predefined_type: None,
    },
    Mapping {
        revit_class: "AudioVisualDevice",
        ifc_type: "IFCAUDIOVISUALAPPLIANCE",
        predefined_type: None,
    },
    Mapping {
        revit_class: "Signage",
        ifc_type: "IFCBUILDINGELEMENTPROXY",
        predefined_type: None,
    },
    Mapping {
        revit_class: "TemporaryStructure",
        ifc_type: "IFCBUILDINGELEMENTPROXY",
        predefined_type: None,
    },
    Mapping {
        revit_class: "Road",
        ifc_type: "IFCBUILDINGELEMENTPROXY",
        predefined_type: None,
    },
    Mapping {
        revit_class: "StructuralStiffener",
        ifc_type: "IFCPLATE",
        predefined_type: None,
    },
    Mapping {
        revit_class: "SecurityDevice",
        ifc_type: "IFCBUILDINGELEMENTPROXY",
        predefined_type: None,
    },
    Mapping {
        revit_class: "NurseCallDevice",
        ifc_type: "IFCSWITCHINGDEVICE",
        predefined_type: None,
    },
    Mapping {
        revit_class: "TelephoneDevice",
        ifc_type: "IFCELECTRICAPPLIANCE",
        predefined_type: None,
    },
    Mapping {
        revit_class: "MechanicalControlDevice",
        ifc_type: "IFCCONTROLLER",
        predefined_type: None,
    },
    Mapping {
        revit_class: "BridgeAbutment",
        ifc_type: "IFCSLAB",
        predefined_type: Some("FLOOR"),
    },
    Mapping {
        revit_class: "BridgePier",
        ifc_type: "IFCCOLUMN",
        predefined_type: Some("COLUMN"),
    },
    Mapping {
        revit_class: "BridgeCable",
        ifc_type: "IFCBUILDINGELEMENTPROXY",
        predefined_type: None,
    },
    Mapping {
        revit_class: "BridgeDeck",
        ifc_type: "IFCSLAB",
        predefined_type: Some("FLOOR"),
    },
    Mapping {
        revit_class: "BridgeBearing",
        ifc_type: "IFCBUILDINGELEMENTPROXY",
        predefined_type: None,
    },
    Mapping {
        revit_class: "BridgeFraming",
        ifc_type: "IFCBUILDINGELEMENTPROXY",
        predefined_type: None,
    },
    Mapping {
        revit_class: "VibrationManagement",
        ifc_type: "IFCBUILDINGELEMENTPROXY",
        predefined_type: None,
    },
    Mapping {
        revit_class: "ExpansionJoint",
        ifc_type: "IFCBUILDINGELEMENTPROXY",
        predefined_type: None,
    },
    Mapping {
        revit_class: "StructuralTendon",
        ifc_type: "IFCBUILDINGELEMENTPROXY",
        predefined_type: None,
    },
    Mapping {
        revit_class: "FabricationDuctworkStiffener",
        ifc_type: "IFCBUILDINGELEMENTPROXY",
        predefined_type: None,
    },
    Mapping {
        revit_class: "MEPAncillaryFraming",
        ifc_type: "IFCBUILDINGELEMENTPART",
        predefined_type: None,
    },
    // #1989: Revit's IFC4 export writes a gutter whose own "Export to IFC As"
    // names no pipe segment as an `IfcFlowSegment`, typed by an
    // `IfcPipeSegmentType` `GUTTER` (the BIM4LCA housing's 3 gutters, in each of
    // its six files; BIM-Speed's Vitoria export of 2018 writes its 2 the same
    // way in IFC2X3). An `IfcPipeSegment` value is acted on
    // ([`EXPORT_OVERRIDE_TARGETS`]): the office's 24 gutters carry it with
    // `GUTTER`, and Revit writes them as that. `type_entity_for`
    // (`step_writer.rs`) types every `IFCFLOWSEGMENT` as that gutter type,
    // which holds only while this mapping is the one way to an
    // `IfcFlowSegment` (no override value names it): a class written as one
    // by another path needs its type keyed on its own class first.
    Mapping {
        revit_class: "Gutter",
        ifc_type: "IFCFLOWSEGMENT",
        predefined_type: None,
    },
    // Massing / abstract.
    Mapping {
        revit_class: "Mass",
        ifc_type: "IFCBUILDINGELEMENTPROXY",
        predefined_type: None,
    },
    Mapping {
        revit_class: "GenericModel",
        ifc_type: "IFCBUILDINGELEMENTPROXY",
        predefined_type: None,
    },
    // RE-37: the entities Revit's own IFC4 export writes for these
    // categories on Snowdon Towers (air terminals from the IFC4 subtype of
    // the IFC2x3 `IfcFlowTerminal` Revit writes on RE1 Mechanical).
    Mapping {
        revit_class: "DuctTerminal",
        ifc_type: "IFCAIRTERMINAL",
        predefined_type: None,
    },
    Mapping {
        revit_class: "FoodServiceEquipment",
        ifc_type: "IFCELECTRICAPPLIANCE",
        predefined_type: None,
    },
    Mapping {
        revit_class: "Planting",
        ifc_type: "IFCBUILDINGELEMENTPROXY",
        predefined_type: None,
    },
    Mapping {
        revit_class: "Parking",
        ifc_type: "IFCBUILDINGELEMENTPROXY",
        predefined_type: None,
    },
    Mapping {
        revit_class: "Entourage",
        ifc_type: "IFCBUILDINGELEMENTPROXY",
        predefined_type: None,
    },
    Mapping {
        revit_class: "Hardscape",
        ifc_type: "IFCBUILDINGELEMENTPROXY",
        predefined_type: None,
    },
    // RE-560: Revit's IFC4 exports of two buildings write all 5,562 as proxies.
    Mapping {
        revit_class: "StructuralConnection",
        ifc_type: "IFCBUILDINGELEMENTPROXY",
        predefined_type: None,
    },
    // RE-524: Revit's IFC4 export of the BIM4LCA terrain files writes every
    // toposolid and sub-division as terrain.
    Mapping {
        revit_class: "Toposolid",
        ifc_type: "IFCGEOGRAPHICELEMENT",
        predefined_type: Some("TERRAIN"),
    },
    // RE-643: the ground of a project from before toposolids, and its parts. Revit's exports
    // write those that aren't in the body of the `IfcSite` this way.
    Mapping {
        revit_class: "TopographySurface",
        ifc_type: "IFCGEOGRAPHICELEMENT",
        predefined_type: Some("NOTDEFINED"),
    },
    // RE-524, #2401: a site family whose own "Export to IFC As" and its type's
    // name no entity. Autodesk's exporter writes such a one as this from
    // `IFC_v26.1.0` on (`ExporterUtil.OverrideExportTypeForSites`, CLEANROOM.md
    // source 5). Revit 2024's wrote it as a further `IfcSite` contained in a
    // storey, which IFC4 forbids (`IfcRelContainedInSpatialStructure`, WR31).
    Mapping {
        revit_class: "Site",
        ifc_type: "IFCGEOGRAPHICELEMENT",
        predefined_type: None,
    },
    Mapping {
        revit_class: "VerticalCirculation",
        ifc_type: "IFCTRANSPORTELEMENT",
        predefined_type: None,
    },
    // RE-40: Revit's own IFC4 export writes every Snowdon slab edge outside
    // a non-primary design option as a proxy.
    Mapping {
        revit_class: "SlabEdge",
        ifc_type: "IFCBUILDINGELEMENTPROXY",
        predefined_type: None,
    },
    // #323: a stair's parts, aggregated under its `IfcStair` as in Revit's
    // IFC4 export of Snowdon Towers (flights, `.LANDING.` slabs,
    // `.STRINGER.` members).
    Mapping {
        revit_class: "StairsRun",
        ifc_type: "IFCSTAIRFLIGHT",
        predefined_type: None,
    },
    Mapping {
        revit_class: "StairsLanding",
        ifc_type: "IFCSLAB",
        predefined_type: Some("LANDING"),
    },
    Mapping {
        revit_class: "StairsStringer",
        ifc_type: "IFCMEMBER",
        predefined_type: Some("STRINGER"),
    },
];

/// Look up the IFC entity type for a Revit class name.
///
/// Returns `None` when the class has no registered mapping — callers
/// should emit `IfcBuildingElementProxy` as the fallback.
pub fn lookup(revit_class: &str) -> Option<&'static Mapping> {
    MAPPINGS.iter().find(|m| m.revit_class == revit_class)
}

/// A floor of the Structural Foundations category, which Revit's export writes
/// as `IfcSlab` with `BASESLAB` and not as `IfcFooting` (#1841). Autodesk's
/// exporter source (revit-ifc, CLEANROOM.md source 5, cited and not quoted)
/// sends every `Floor` to `FloorExporter` whatever its category in
/// `Exporter.cs`, and only a `WallFoundation` to `FootingExporter`; any other
/// element's class comes from Revit's export class table, which is not in that
/// source, and the exports read write Floors as `IfcSlab` and the Structural
/// Foundations category as `IfcSlab` `BASESLAB`. A reporter's
/// Revit 2027 structural model, read with its Revit export (counts only),
/// has 59 such floors that Revit writes as `IfcSlab`, with `BASESLAB` on the
/// four types of them and none on the occurrences, which is what rvt-rs's
/// 2027 rule for slabs gives ([`predefined_type_left_out`]). No model with a
/// Revit export that Measure holds has a foundation of any kind.
///
/// A family instance of the category takes the same mapping (#2281, RE-512):
/// it takes its class from that table too, and three
/// IFC4 exports of two Autodesk samples write every one of their 109 (piles,
/// round foundations and pile caps) as `IfcSlab` `BASESLAB`: `rst_basic`'s
/// 2024 save by Revit 24.3 and by 26.5, and Snowdon Towers Structural by 26.5
/// (the issue's counts, paired by Tag). No isolated pad footing is in them.
pub static FOUNDATION_SLAB: Mapping = Mapping {
    revit_class: "StructuralFoundation",
    ifc_type: "IFCSLAB",
    predefined_type: Some("BASESLAB"),
};

/// A wall foundation (`ContFooting`) of the Structural Foundations category,
/// the one kind the exporter's source sends to `FootingExporter`
/// (`Exporter.cs`, cited and not quoted), and which the same three exports
/// write as `IfcFooting` with `STRIP_FOOTING`: all 13 of the two samples
/// (#2281, RE-512).
pub static FOUNDATION_STRIP_FOOTING: Mapping = Mapping {
    revit_class: "StructuralFoundation",
    ifc_type: "IFCFOOTING",
    predefined_type: Some("STRIP_FOOTING"),
};

/// The structural usage a framing instance's record stores (the field
/// `STRUCT_USAGE_FIELD` of `partition_schema_mvp`) for a horizontal
/// bracing. Read from a file and not from the API's enumeration: on a
/// reporter's Revit 2027 structural model (counts only), of 915 framing
/// instances the 485 with stored usage 3 (Girder in Revit's schedule) and the
/// 429 with 6 (Other) are `IfcBeam` in Revit's export, and the one with 8
/// (Horizontal Bracing) is `IfcMember`. The only evidence is that Revit 2027
/// save; the rule has no release gate. [`BRACE_USAGE`] is the one other value
/// observed to move (#2283).
pub const HORIZONTAL_BRACING_USAGE: u64 = 8;

/// A horizontal bracing, which Revit's export writes as `IfcMember` and not as
/// `IfcBeam` (#1841). Autodesk's exporter source (revit-ifc, CLEANROOM.md
/// source 5, cited and not quoted: `ExporterUtil.GetSpecificCategoryForElement`)
/// swaps a framing instance's category for the sub-category of its structural
/// usage before the class is looked up, and the measured bracing is the
/// `IfcMember` that lookup gives it. Its
/// `PredefinedType` is not measured, so none is stated (the type object says
/// `NOTDEFINED`, and the occurrence of a Revit 2027 save none by the rule for
/// members, [`predefined_type_left_out`]).
pub static HORIZONTAL_BRACING_MEMBER: Mapping = Mapping {
    revit_class: "StructuralFraming",
    ifc_type: "IFCMEMBER",
    predefined_type: None,
};

/// [`HORIZONTAL_BRACING_MEMBER`] on the releases whose bracing type is
/// measured as `BRACE` (`partition_schema_mvp::BRACE_TYPE_REVIT_VERSIONS`,
/// #1841): a reporter's Revit 2027 model, whose `IfcMemberType` for the
/// bracing carries it. The occurrence of a member writes no `PredefinedType`
/// on those releases ([`predefined_type_left_out`]), so only the type object
/// takes the value.
pub static HORIZONTAL_BRACING_BRACE: Mapping = Mapping {
    revit_class: "StructuralFraming",
    ifc_type: "IFCMEMBER",
    predefined_type: Some("BRACE"),
};

/// A family of the Structural Framing category that was placed as an ordinary object
/// (`NOT_STRUCTURAL_FIELD` of `partition_schema_mvp`, RE-641): the category's own class in
/// Autodesk's exporter, which makes a beam or a member only of what is placed as one
/// (`ExporterUtil.OverrideExportTypeForStructuralFamilies`, CLEANROOM.md source 5).
pub static FRAMING_PROXY: Mapping = Mapping {
    revit_class: "StructuralFraming",
    ifc_type: "IFCBUILDINGELEMENTPROXY",
    predefined_type: Some("NOTDEFINED"),
};

/// The structural usage a framing instance's record stores for the braces
/// Revit's IFC4 exports write as `IfcMember` `BRACE` (#2283, RE-507). Read from the
/// files, not from the API's enumeration: by Tag, `rst_advanced` 2019's 22
/// framing instances with usage 12 are exactly the 22 `IfcMember` `BRACE` of
/// Revit 2024's export (24.3.60) and of Revit 2026's (26.5.0.14, upgrading the
/// file), all of one hollow-section type. The two engines disagree on other
/// usages, such as [`CHORD_USAGE`]. How Revit
/// 2024 classes a brace is a native call that isn't open source; Autodesk's
/// exporter source of 2025 on swaps a framing instance's category for its
/// usage's sub-category (`ExporterUtil.GetSpecificCategoryForElement`). The only
/// other files that hold usage 12 are `rst_advanced` 2015 and `rst_basic` 2015
/// (22 each), which no Revit IFC4 export here covers.
pub const BRACE_USAGE: u64 = 12;

/// A framing instance with [`BRACE_USAGE`], written as Revit 2024's export of
/// `rst_advanced` 2019 writes its 22: `IfcMember` with `BRACE` on the
/// occurrence and on its `IfcMemberType` (#2283). On a save of
/// [`PREDEFINED_TYPE_LEFT_OUT_FROM`] or later the occurrence of a member
/// writes none ([`predefined_type_left_out`]) and only the type takes it.
pub static BRACE_MEMBER: Mapping = Mapping {
    revit_class: "StructuralFraming",
    ifc_type: "IFCMEMBER",
    predefined_type: Some("BRACE"),
};

/// The structural usage a framing instance's record stores for the joists
/// Revit 2025's and 2026's IFC4 exports write as `IfcBeam` `JOIST` (RE-507): by
/// Tag, the 198 framing instances of `rst_basic`'s own 2026 save with usage 4
/// are exactly Revit 2026's export's 198 `JOIST`, and the 602 of Snowdon Towers
/// Structural's 2025 save Revit 25.4's 602, on occurrence and type. Revit
/// 2024's exports of the 2024 save of `rst_basic` and of `rst_advanced`'s 2019
/// save write their usage-4 framing as `BEAM`, so the class follows the usage
/// only on the releases of `partition_schema_mvp::USAGE_CLASS_REVIT_VERSIONS`,
/// the ones a Revit 2024 export cannot exist for.
pub const JOIST_USAGE: u64 = 4;

/// A framing instance with [`JOIST_USAGE`] on a save of
/// `partition_schema_mvp::USAGE_CLASS_REVIT_VERSIONS`: `IfcBeam` `JOIST`, as
/// Revit 2026's export of `rst_basic`'s own 2026 save writes its 198.
pub static JOIST_BEAM: Mapping = Mapping {
    revit_class: "StructuralFraming",
    ifc_type: "IFCBEAM",
    predefined_type: Some("JOIST"),
};

/// The structural usage a framing instance's record stores for the purlins
/// Revit 2025's and 2026's IFC4 exports write as `IfcMember` `PURLIN` (RE-507):
/// by Tag, the 102 framing instances of `rst_basic`'s own 2026 save with usage
/// 5 are exactly Revit 2026's export's 102 `PURLIN` members, and the 25 of
/// Snowdon Towers Structural's 2025 save Revit 25.4's 25, on occurrence and
/// type. Revit 2024's export of `rst_basic`'s 2024 save writes them `IfcBeam`
/// `BEAM`, so the class follows the usage only on the releases of
/// `partition_schema_mvp::USAGE_CLASS_REVIT_VERSIONS`.
pub const PURLIN_USAGE: u64 = 5;

/// A framing instance with [`PURLIN_USAGE`] on a save of
/// `partition_schema_mvp::USAGE_CLASS_REVIT_VERSIONS`: `IfcMember` `PURLIN`,
/// as Revit 2026's export of `rst_basic`'s own 2026 save writes its 102.
pub static PURLIN_MEMBER: Mapping = Mapping {
    revit_class: "StructuralFraming",
    ifc_type: "IFCMEMBER",
    predefined_type: Some("PURLIN"),
};

/// The structural usage a framing instance's record stores for the chords of a
/// truss, which Revit 2025's, 2026's and 2027's IFC4 exports write as
/// `IfcMember` `CHORD` (RE-507 §9): by Tag, the 4 framing instances with usage
/// 11 of `rst_advanced`'s own save of each of those years are exactly that
/// export's 4 `CHORD`, on the type and, where it's written, the occurrence.
/// Revit 2024's export of the 2019 save writes them `IfcBeam` `BEAM`, so the
/// class follows the usage only on the releases of
/// `partition_schema_mvp::USAGE_CLASS_REVIT_VERSIONS`.
pub const CHORD_USAGE: u64 = 11;

/// A framing instance with [`CHORD_USAGE`] on a save of
/// `partition_schema_mvp::USAGE_CLASS_REVIT_VERSIONS`: `IfcMember` `CHORD`.
pub static CHORD_MEMBER: Mapping = Mapping {
    revit_class: "StructuralFraming",
    ifc_type: "IFCMEMBER",
    predefined_type: Some("CHORD"),
};

/// [`lookup`] for an element whose record names its own class
/// (`record_class`, RE-76) and, for a framing instance, its structural usage:
/// a floor of the Structural Foundations category is a slab
/// ([`FOUNDATION_SLAB`]), and so is a family instance of the category (#2281);
/// a wall foundation, a `ContFooting`, is a strip footing
/// ([`FOUNDATION_STRIP_FOOTING`], #2281); a record that names no class keeps the
/// category's footing; a framing instance whose
/// usage is [`HORIZONTAL_BRACING_USAGE`] is a member
/// ([`HORIZONTAL_BRACING_MEMBER`], #1841), and so is one whose usage is
/// [`BRACE_USAGE`] ([`BRACE_MEMBER`], #2283), where every other stays a beam.
pub fn lookup_for_record(
    revit_class: &str,
    record_class: Option<&str>,
    structural_usage: Option<u64>,
) -> Option<&'static Mapping> {
    if revit_class == "StructuralFoundation" {
        match record_class {
            Some("Floor" | "FamilyInstance") => return Some(&FOUNDATION_SLAB),
            Some("ContFooting") => return Some(&FOUNDATION_STRIP_FOOTING),
            _ => {}
        }
    }
    if revit_class == "StructuralFraming" && structural_usage == Some(HORIZONTAL_BRACING_USAGE) {
        return Some(&HORIZONTAL_BRACING_MEMBER);
    }
    if revit_class == "StructuralFraming" && structural_usage == Some(BRACE_USAGE) {
        return Some(&BRACE_MEMBER);
    }
    lookup(revit_class)
}

/// IFC entity types a per-element Revit "IFC Export As" override may
/// redirect a decoded element to (#212, RE-22).
///
/// The override carrier is general —
/// `crate::partition_ifc_export_overrides` returns whatever value
/// string the parameter block holds — but acting on a value is a
/// claim, so only values proven against a reference export are
/// listed. An unlisted value leaves the element on its class mapping,
/// and the export diagnostics count it in their warnings, by value and
/// class, rather than guessing (#792).
///
/// `IfcShadingDevice` is proven on floors, not on every element: on
/// `2024_Core_Interior.rvt` the twenty `OST_Floors` instances that
/// carry it are exactly the twenty `IFCSHADINGDEVICE` rows in
/// Revit's own export, and the remaining seventy-nine plus the one
/// `OST_BuildingPad` instance are exactly its eighty `IFCSLAB` rows.
/// `PredefinedType` follows the authoring witness (#220 rule, #235):
/// Revit writes `.NOTDEFINED.` on all twenty `IFCSHADINGDEVICE` rows of
/// `IFC Exports/2024_Core_Interior_slim.ifc`, the same recorded choice
/// that moved `IFCWALL` off `.STANDARD.`. Before #235 this slot was `$`
/// on the grounds that rvt-rs decodes no value for it; the witness is
/// the value. On curtain walls it is disproven for Revit 2024: the 124
/// BIM4LCA office curtain walls that carry it are `IfcCurtainWall` in
/// Revit's export ([`export_override_applies`], RE-188).
///
/// RE-45 adds two targets, each proven against a reference export:
/// `IfcSlab`, which the two Core Interior floors carrying `ifcSlab` (with
/// predefined type `ROOF`) are in Revit's export, and `IfcCovering`, which
/// the three `teste_export_2025` walls whose type carries `IfcCoveringType`
/// (with `CLADDING`) are. The override's own predefined type replaces the
/// target's default when it is an enumerator of that entity
/// ([`predefined_type_for`]).
///
/// #792 adds five targets, proven on the two BIM4LCA office files (Revit
/// 2024) against Revit's export of each: `IfcWasteTerminal` on 78 plumbing
/// fixtures whose types carry `IfcWasteTerminalType` (Revit writes
/// `FLOORTRAP` on 62 and `ROOFDRAIN` on 16), `IfcElectricAppliance` on 51
/// items of electrical equipment, `IfcFireSuppressionTerminal` on 40 items of
/// specialty equipment (`HOSEREEL`), `IfcSanitaryTerminal` on 15 casework
/// elements (`WASHHANDBASIN`) and `IfcAirTerminal` on one item of electrical
/// equipment. Each value's elements are exactly the ones Revit's export
/// writes as its entity, and their predefined types are the ones it writes.
///
/// #792 adds two more: `IfcStair`, which 2 generic models of each office
/// file carry and Revit writes as `IfcStair .NOTDEFINED.`, and `IfcDoor`,
/// which a curtain panel carries with `DOOR` and Revit writes as
/// `IfcDoor .DOOR.`. Every element of Revit's export of either file that
/// carries one of the two values as its own is that entity there (16 and
/// 268), as the other elements carrying `IfcStair` or `IfcDoor` already were.
///
/// #763 adds `IfcSpace`, which 42 `Turning Free Space` family instances of
/// each office file carry, with `USERDEFINED` as their own predefined type,
/// and which Revit writes as `IfcSpace .USERDEFINED.` typed by an
/// `IfcSpaceType` named after the family type ([`space_predefined_type_for`]).
/// A Room, Area or Space is a space already and keeps its own mapping.
///
/// RE-417 adds four more, proven on the four large files of the BIM4LCA
/// housing (Revit 2024) against Revit's export of each, and limited to the
/// classes they were seen on ([`lookup_export_override_for`]): `IfcSpaceType`,
/// which the 42 `Turning Free Space` generic models of each file carry as
/// their own value and Revit writes as `IfcSpace`; `IfcFurniture`, on 3 generic
/// models of each file (`USERDEFINED`; [`predefined_type_for`] since RE-419); `IfcSolarDevice`, on 1 roof of each
/// (`SOLARPANEL`); and `IfcTransportElement`, on 1 item of specialty equipment
/// of each (`ELEVATOR`). Each takes its own predefined type where it is an
/// enumerator of the entity ([`override_predefined_type_for`] for the last
/// two).
///
/// #1772 adds `IfcGeographicElement`, which 9 furniture, 9 planting, 3
/// specialty equipment and 2 floor elements of the BIM4LCA housing terrain
/// model measured carry, and which Revit's export writes as that entity. Its
/// `PredefinedType` is the element's own or its type's "IFC Predefined Type"
/// where that is an `IfcGeographicElementTypeEnum` enumerator (`USERDEFINED`
/// on 20 of the 23, `NOTDEFINED` on 3). It is limited to those four classes
/// ([`lookup_export_override_for`]), and an element of one of them that
/// carries no such value is written with `$`: what Revit writes for one is
/// not measured.
pub const EXPORT_OVERRIDE_TARGETS: &[Mapping] = &[
    Mapping {
        revit_class: "IfcShadingDevice",
        ifc_type: "IFCSHADINGDEVICE",
        predefined_type: Some("NOTDEFINED"),
    },
    Mapping {
        revit_class: "IfcSlab",
        ifc_type: "IFCSLAB",
        predefined_type: Some("FLOOR"),
    },
    Mapping {
        revit_class: "IfcCovering",
        ifc_type: "IFCCOVERING",
        predefined_type: Some("NOTDEFINED"),
    },
    Mapping {
        revit_class: "IfcWasteTerminal",
        ifc_type: "IFCWASTETERMINAL",
        predefined_type: Some("NOTDEFINED"),
    },
    Mapping {
        revit_class: "IfcElectricAppliance",
        ifc_type: "IFCELECTRICAPPLIANCE",
        predefined_type: Some("NOTDEFINED"),
    },
    Mapping {
        revit_class: "IfcFireSuppressionTerminal",
        ifc_type: "IFCFIRESUPPRESSIONTERMINAL",
        predefined_type: Some("NOTDEFINED"),
    },
    Mapping {
        revit_class: "IfcSanitaryTerminal",
        ifc_type: "IFCSANITARYTERMINAL",
        predefined_type: Some("NOTDEFINED"),
    },
    Mapping {
        revit_class: "IfcAirTerminal",
        ifc_type: "IFCAIRTERMINAL",
        predefined_type: Some("NOTDEFINED"),
    },
    Mapping {
        revit_class: "IfcStair",
        ifc_type: "IFCSTAIR",
        predefined_type: Some("NOTDEFINED"),
    },
    Mapping {
        revit_class: "IfcDoor",
        ifc_type: "IFCDOOR",
        predefined_type: Some("DOOR"),
    },
    Mapping {
        revit_class: "IfcSpace",
        ifc_type: "IFCSPACE",
        predefined_type: Some("NOTDEFINED"),
    },
    Mapping {
        revit_class: "IfcSpaceType",
        ifc_type: "IFCSPACE",
        predefined_type: Some("NOTDEFINED"),
    },
    Mapping {
        revit_class: "IfcFurniture",
        ifc_type: "IFCFURNITURE",
        predefined_type: Some("NOTDEFINED"),
    },
    Mapping {
        revit_class: "IfcSolarDevice",
        ifc_type: "IFCSOLARDEVICE",
        predefined_type: Some("NOTDEFINED"),
    },
    Mapping {
        revit_class: "IfcTransportElement",
        ifc_type: "IFCTRANSPORTELEMENT",
        predefined_type: Some("NOTDEFINED"),
    },
    Mapping {
        revit_class: "IfcGeographicElement",
        ifc_type: "IFCGEOGRAPHICELEMENT",
        predefined_type: None,
    },
    // #1989: a gutter's own value, the only class it is acted on for (a pipe
    // is an `IfcPipeSegment` already). Its `PredefinedType` is the element's
    // own or its type's where it is an enumerator ([`predefined_type_for`]).
    Mapping {
        revit_class: "IfcPipeSegment",
        ifc_type: "IFCPIPESEGMENT",
        predefined_type: None,
    },
    // #1695: a chair that a contributor's Revit 2020 file sets so (RE-591).
    Mapping {
        revit_class: "IfcBuildingElementProxy",
        ifc_type: "IFCBUILDINGELEMENTPROXY",
        predefined_type: None,
    },
];

/// The Revit classes an [`EXPORT_OVERRIDE_TARGETS`] value is acted on for,
/// where it is proven on some and not on others (RE-417). Revit's exporter
/// takes the entity from the value on any product (`ExporterUtil.GetExportType`
/// restricts it to `IfcProduct`, CLEANROOM.md source 5), so the limit is what
/// has been measured and not what Revit does; a value with no entry here is
/// acted on for every class, as before.
const OVERRIDE_CLASS_LIMITS: &[(&str, &[&str])] = &[
    ("IfcSpaceType", &["GenericModel"]),
    ("IfcFurniture", &["GenericModel"]),
    ("IfcSolarDevice", &["Roof"]),
    ("IfcTransportElement", &["SpecialtyEquipment"]),
    (
        "IfcGeographicElement",
        &[
            "Floor",
            "Furniture",
            "Planting",
            "Site",
            "SpecialtyEquipment",
        ],
    ),
    ("IfcPipeSegment", &["Gutter"]),
    ("IfcBuildingElementProxy", &["Furniture"]),
];

/// The Revit classes an [`EXPORT_OVERRIDE_TARGETS`] value is not acted on for,
/// where Revit's export is measured to ignore it. Two of the BIM4LCA housing's
/// three gutters carry `IfcCovering` with `ROOFING`, as do the roofing elements
/// around them, and Revit's IFC4 export of each of its six files writes both
/// as `IfcFlowSegment`, as it does the third, which carries no value (#1989).
/// As for a wall sweep's, a curtain wall's ([`export_override_applies`]).
///
/// The BIM4LCA timber housing's ceiling type `AK-4.EI60` carries "Export Type
/// to IFC As" `IfcSlabType` with `USERDEFINED`, and Revit's export of the file
/// as built writes its one ceiling as `IfcCovering` `CEILING`, typed by an
/// `IfcCoveringType` `CEILING`: neither the entity nor the predefined type is
/// acted on (#2074, [`export_value_ignored`]).
const OVERRIDE_CLASS_EXCLUSIONS: &[(&str, &[&str])] =
    &[("IfcCovering", &["Gutter"]), ("IfcSlab", &["Ceiling"])];

/// Whether an element of `revit_class` carries an "Export to IFC As" value
/// that Revit's export is measured to ignore for that class
/// (`OVERRIDE_CLASS_EXCLUSIONS`). Its "IFC Predefined Type" goes with it: the
/// predefined type the value comes with is not acted on either (#2074).
pub fn export_value_ignored(value: &str, revit_class: &str) -> bool {
    lookup_export_override(value).is_some()
        && OVERRIDE_CLASS_EXCLUSIONS.iter().any(|(name, classes)| {
            name.eq_ignore_ascii_case(value.trim()) && classes.contains(&revit_class)
        })
}

/// [`lookup_export_override`] for an element of `revit_class`: `None` where
/// the value is limited to other classes (`OVERRIDE_CLASS_LIMITS`) or
/// ignored for this one (`OVERRIDE_CLASS_EXCLUSIONS`).
pub fn lookup_export_override_for(value: &str, revit_class: &str) -> Option<&'static Mapping> {
    let target = lookup_export_override(value)?;
    let excluded = OVERRIDE_CLASS_EXCLUSIONS.iter().any(|(name, classes)| {
        name.eq_ignore_ascii_case(value.trim()) && classes.contains(&revit_class)
    });
    if excluded {
        return None;
    }
    let limited = OVERRIDE_CLASS_LIMITS
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(value.trim()));
    match limited {
        Some((_, classes)) if !classes.contains(&revit_class) => None,
        _ => Some(target),
    }
}

/// The IFC4 `IfcSpaceTypeEnum` enumerator `value` names, for an element
/// written as `IfcSpace` through its own "Export to IFC As" value (#763):
/// Revit writes the 42 `Turning Free Space` instances of the office files,
/// whose own predefined type is `USERDEFINED`, as `IfcSpace .USERDEFINED.`.
/// Rooms are not looked up here: their own value is not measured against
/// Revit's export, so they keep [`Mapping::predefined_type`]. `None` for a
/// value that is not an enumerator.
pub fn space_predefined_type_for(value: &str) -> Option<&'static str> {
    const SPACE_TYPES: &[&str] = &[
        "SPACE",
        "PARKING",
        "GFA",
        "INTERNAL",
        "EXTERNAL",
        "USERDEFINED",
        "NOTDEFINED",
    ];
    let value = value.trim();
    SPACE_TYPES
        .iter()
        .copied()
        .find(|enumerator| enumerator.eq_ignore_ascii_case(value))
}

/// IFC4 `PredefinedType` enumerators of the entities an export override
/// can name, as the IFC4 schema lists them (`IfcSlabTypeEnum`,
/// `IfcCoveringTypeEnum`, `IfcShadingDeviceTypeEnum`, `IfcRoofTypeEnum`,
/// `IfcWasteTerminalTypeEnum`, `IfcElectricApplianceTypeEnum`,
/// `IfcFireSuppressionTerminalTypeEnum`, `IfcSanitaryTerminalTypeEnum`,
/// `IfcAirTerminalTypeEnum`) and of `IfcFurniture`, whose own predefined type
/// every furniture and casework element takes where it is an enumerator
/// (`IfcFurnitureTypeEnum`, RE-419). `IfcRailing` is listed for the same reason
/// (#1713): Revit's export of the BIM4LCA office writes one value per railing
/// type (`HANDRAIL` on its `KAI-4` and `KJO-1`, `GUARDRAIL` on its `KAI-1`,
/// `KAI-2`, `KAI-3` and `KAI-5`, `NOTDEFINED` on its `KAI-6`), and the railing's
/// host does not decide it: 26 of the 41 name a stair and 8 a ramp, where 32 are
/// `HANDRAIL`. `IfcStair`, honoured as a target since #792, is not listed,
/// because listing it would apply every stair's own predefined type as well,
/// which is not measured. An element exported as a stair through its value
/// takes the target's default, the one Revit writes on the elements measured.
/// `IfcDoor` is listed since #1713: Revit's export of the BIM4LCA files writes
/// `TRAPDOOR` on 52 doors (3 on each of the four housing files, 10 on each of
/// the four office files) and `DOOR` on every other door of every model
/// measured, where rvt-rs wrote `DOOR` on all.
/// `IfcBuildingElementProxy` is listed since #1713: in each of the twelve
/// BIM4LCA files (six housing, six office) one proxy carries `USERDEFINED` as
/// its own "IFC Predefined Type" under an "Export to IFC As" of
/// `IfcBuildingElementProxy`, and Revit's export writes `USERDEFINED` on it,
/// where rvt-rs left it unset because the value was not read for a proxy. A
/// proxy with no value keeps the `NOTDEFINED` of `NOTDEFINED_DEFAULTS`.
///
/// #1713 adds four more, each measured on the BIM4LCA office (Revit 2024)
/// against Revit's export of it: `IfcWall`, whose 607 walls Revit writes
/// `PARTITIONING` (450), `SOLIDWALL` (96), `SHEAR` (53), `PARAPET` (4),
/// `PLUMBINGWALL` (2) and `NOTDEFINED` (2); `IfcRamp`, whose 5 are
/// `STRAIGHT_RUN_RAMP`; `IfcLightFixture`, whose 43 are `SECURITYLIGHTING`;
/// and `IfcPipeSegment`, whose 12 are `GUTTER`. The value is the element's
/// own before its type's, as RE-45 reads it: Revit writes two type objects
/// for the wall type `KS-3`, `SOLIDWALL` and `STANDARD`, and types its 4
/// `SOLIDWALL` walls by the first and its 2 `NOTDEFINED` ones by the second.
/// The reason `IfcStair` is not listed does not apply to the
/// four: their elements are measured, and each class is reached by the rows
/// of one or two Revit categories (Wall and ArcWall, Ramp, LightingFixture,
/// Pipe and Gutter). A wall with no value keeps the mapping's `NOTDEFINED`,
/// which is what Revit writes there; a ramp, light fixture or pipe segment
/// with none has the `NOTDEFINED` of `NOTDEFINED_DEFAULTS` on the releases
/// it is measured on (RE-640).
const PREDEFINED_TYPE_ENUMERATORS: &[(&str, &[&str])] = &[
    (
        "IFCSLAB",
        &[
            "FLOOR",
            "ROOF",
            "LANDING",
            "BASESLAB",
            "USERDEFINED",
            "NOTDEFINED",
        ],
    ),
    (
        "IFCCOVERING",
        &[
            "CEILING",
            "FLOORING",
            "CLADDING",
            "ROOFING",
            "MOLDING",
            "SKIRTINGBOARD",
            "INSULATION",
            "MEMBRANE",
            "SLEEVING",
            "WRAPPING",
            "USERDEFINED",
            "NOTDEFINED",
        ],
    ),
    (
        "IFCSHADINGDEVICE",
        &["JALOUSIE", "SHUTTER", "AWNING", "USERDEFINED", "NOTDEFINED"],
    ),
    (
        "IFCROOF",
        &[
            "FLAT_ROOF",
            "SHED_ROOF",
            "GABLE_ROOF",
            "HIP_ROOF",
            "HIPPED_GABLE_ROOF",
            "GAMBREL_ROOF",
            "MANSARD_ROOF",
            "BARREL_ROOF",
            "RAINBOW_ROOF",
            "BUTTERFLY_ROOF",
            "PAVILION_ROOF",
            "DOME_ROOF",
            "FREEFORM",
            "USERDEFINED",
            "NOTDEFINED",
        ],
    ),
    (
        "IFCWASTETERMINAL",
        &[
            "FLOORTRAP",
            "FLOORWASTE",
            "GULLYSUMP",
            "GULLYTRAP",
            "ROOFDRAIN",
            "WASTEDISPOSALUNIT",
            "WASTETRAP",
            "USERDEFINED",
            "NOTDEFINED",
        ],
    ),
    (
        "IFCELECTRICAPPLIANCE",
        &[
            "DISHWASHER",
            "ELECTRICCOOKER",
            "FREESTANDINGELECTRICHEATER",
            "FREESTANDINGFAN",
            "FREESTANDINGWATERHEATER",
            "FREESTANDINGWATERCOOLER",
            "FREEZER",
            "FRIDGE_FREEZER",
            "HANDDRYER",
            "KITCHENMACHINE",
            "MICROWAVE",
            "PHOTOCOPIER",
            "REFRIGERATOR",
            "TUMBLEDRYER",
            "VENDINGMACHINE",
            "WASHINGMACHINE",
            "USERDEFINED",
            "NOTDEFINED",
        ],
    ),
    (
        "IFCFIRESUPPRESSIONTERMINAL",
        &[
            "BREECHINGINLET",
            "FIREHYDRANT",
            "HOSEREEL",
            "SPRINKLER",
            "SPRINKLERDEFLECTOR",
            "USERDEFINED",
            "NOTDEFINED",
        ],
    ),
    (
        "IFCSANITARYTERMINAL",
        &[
            "BATH",
            "BIDET",
            "CISTERN",
            "SHOWER",
            "SINK",
            "SANITARYFOUNTAIN",
            "TOILETPAN",
            "URINAL",
            "WASHHANDBASIN",
            "WCSEAT",
            "USERDEFINED",
            "NOTDEFINED",
        ],
    ),
    (
        "IFCAIRTERMINAL",
        &[
            "DIFFUSER",
            "GRILLE",
            "LOUVRE",
            "REGISTER",
            "USERDEFINED",
            "NOTDEFINED",
        ],
    ),
    (
        "IFCWALL",
        &[
            "MOVABLE",
            "PARAPET",
            "PARTITIONING",
            "PLUMBINGWALL",
            "SHEAR",
            "SOLIDWALL",
            "STANDARD",
            "POLYGONAL",
            "ELEMENTEDWALL",
            "USERDEFINED",
            "NOTDEFINED",
        ],
    ),
    (
        "IFCRAMP",
        &[
            "STRAIGHT_RUN_RAMP",
            "TWO_STRAIGHT_RUN_RAMP",
            "QUARTER_TURN_RAMP",
            "TWO_QUARTER_TURN_RAMP",
            "HALF_TURN_RAMP",
            "SPIRAL_RAMP",
            "USERDEFINED",
            "NOTDEFINED",
        ],
    ),
    (
        "IFCLIGHTFIXTURE",
        &[
            "POINTSOURCE",
            "DIRECTIONSOURCE",
            "SECURITYLIGHTING",
            "USERDEFINED",
            "NOTDEFINED",
        ],
    ),
    (
        "IFCPIPESEGMENT",
        &[
            "CULVERT",
            "FLEXIBLESEGMENT",
            "RIGIDSEGMENT",
            "GUTTER",
            "SPOOL",
            "USERDEFINED",
            "NOTDEFINED",
        ],
    ),
    (
        "IFCFURNITURE",
        &[
            "CHAIR",
            "TABLE",
            "DESK",
            "BED",
            "FILECABINET",
            "SHELF",
            "SOFA",
            "USERDEFINED",
            "NOTDEFINED",
        ],
    ),
    // RE-524: the site families and toposolids of the BIM4LCA terrain files, which
    // their categories map to it, take their own as the elements a value redirects
    // to it do.
    (
        "IFCGEOGRAPHICELEMENT",
        &["TERRAIN", "USERDEFINED", "NOTDEFINED"],
    ),
    (
        "IFCRAILING",
        &[
            "HANDRAIL",
            "GUARDRAIL",
            "BALUSTRADE",
            "USERDEFINED",
            "NOTDEFINED",
        ],
    ),
    (
        "IFCDOOR",
        &["DOOR", "GATE", "TRAPDOOR", "USERDEFINED", "NOTDEFINED"],
    ),
    (
        "IFCBUILDINGELEMENTPROXY",
        &[
            "COMPLEX",
            "ELEMENT",
            "PARTIAL",
            "PROVISIONFORVOID",
            "PROVISIONFORSPACE",
            "USERDEFINED",
            "NOTDEFINED",
        ],
    ),
];

/// The IFC4 enumerator `value` names for `ifc_type`'s `PredefinedType`
/// (RE-45), compared case-insensitively because the Revit parameter is
/// user-entered text. `None` when the entity is not listed or the value is
/// not one of its enumerators, so the caller keeps its own default.
pub fn predefined_type_for(ifc_type: &str, value: &str) -> Option<&'static str> {
    let value = value.trim();
    PREDEFINED_TYPE_ENUMERATORS
        .iter()
        .find(|(entity, _)| *entity == ifc_type)?
        .1
        .iter()
        .copied()
        .find(|enumerator| enumerator.eq_ignore_ascii_case(value))
}

/// Whether an "Export to IFC As" value writes an element of `revit_class` as
/// an `IfcSpace` (#763, RE-417): `IfcSpace`, and `IfcSpaceType` on a generic
/// model.
pub fn export_value_is_space(value: &str, revit_class: &str) -> bool {
    lookup_export_override_for(value, revit_class)
        .is_some_and(|target| target.ifc_type == "IFCSPACE")
}

/// IFC4 `PredefinedType` enumerators of the entities an element reaches
/// only through its "Export to IFC As" value (RE-417): `IfcSolarDeviceTypeEnum`
/// and `IfcTransportElementTypeEnum`, and `IfcGeographicElementTypeEnum`
/// (#1772). They are not in
/// [`PREDEFINED_TYPE_ENUMERATORS`], which would apply the own predefined type of
/// any element a category maps to them as well, and none is. (`IfcFurniture`,
/// first here, is in it since RE-419, which measured its own predefined type
/// on the BIM4LCA housing and office.)
const OVERRIDE_ONLY_ENUMERATORS: &[(&str, &[&str])] = &[
    (
        "IFCSOLARDEVICE",
        &["SOLARCOLLECTOR", "SOLARPANEL", "USERDEFINED", "NOTDEFINED"],
    ),
    (
        "IFCTRANSPORTELEMENT",
        &[
            "ELEVATOR",
            "ESCALATOR",
            "MOVINGWALKWAY",
            "CRANEWAY",
            "LIFTINGGEAR",
            "USERDEFINED",
            "NOTDEFINED",
        ],
    ),
];

/// The IFC4 enumerator `value` names for the `PredefinedType` of an element
/// redirected to `ifc_type` by its "Export to IFC As" value, where that entity
/// is one of `OVERRIDE_ONLY_ENUMERATORS` (RE-417); `None` otherwise.
pub fn override_predefined_type_for(ifc_type: &str, value: &str) -> Option<&'static str> {
    let value = value.trim();
    OVERRIDE_ONLY_ENUMERATORS
        .iter()
        .find(|(entity, _)| *entity == ifc_type)?
        .1
        .iter()
        .copied()
        .find(|enumerator| enumerator.eq_ignore_ascii_case(value))
}

/// Whether Revit's exporter acts on an "Export to IFC As" value on an
/// element of `revit_class`, in a file Revit `revit_version` saved (RE-188).
///
/// Revit 2024's exporter never reads a curtain wall's value: revit-ifc's
/// `CurtainSystemExporter.ExportBase`, from `IFC_v24.1.0` to `IFC_v24.3.40`,
/// creates every curtain wall as `IfcCurtainWall`. The 124 curtain walls
/// of the two BIM4LCA office files set to `IfcShadingDevice` are
/// `IfcCurtainWall` in Revit's export of each. From `IFC_v25.2.0` on,
/// `ExportBase` takes the entity from the same lookup as other elements,
/// so a 2025 or 2026 curtain wall keeps its value here. That is read from
/// the exporter's source: no Revit 2025 or 2026 export of a curtain wall
/// carrying a value has been measured. The file's release stands for the
/// exporter's, since exporting from a later Revit upgrades the file first.
/// An unknown release keeps the value.
///
/// Nor does Revit 2024's export act on a wall sweep's value (RE-192). On
/// both BIM4LCA office files 9 wall sweeps each carry their own
/// `IfcCovering` (predefined type `ROOFING`) in their own data object, and
/// Revit's export of each file writes all 9 as `IfcBuildingElementProxy`.
/// This is measured, not read from the exporter's source: revit-ifc's
/// `WallSweepExporter` exports a sweep through `GenericElementExporter`,
/// which takes the entity from the same lookup as other elements, so the
/// value seems not to reach that lookup. No other release's wall sweep
/// carrying a value has been measured.
pub fn export_override_applies(revit_class: &str, revit_version: Option<u32>) -> bool {
    !(matches!(
        revit_class,
        crate::partition_schema_mvp::CURTAIN_WALL_CLASS | "WallSweep"
    ) && revit_version == Some(2024))
}

/// The first release whose saves are written without a `PredefinedType` on the
/// occurrence of [`PREDEFINED_TYPE_LEFT_OUT_CLASSES`] and
/// [`PREDEFINED_TYPE_LEFT_OUT_CLASSES_FROM_SOURCE`] (#1692, #1716). On the two
/// held-out pairs saved by 2027 (hemanth1986's house and office, counts only),
/// Revit's own export writes none on 71 elements of those ten classes (stairs 1,
/// stair flights 1, slabs 3, members 2, furniture 12, doors 7, windows 22, walls
/// 19, railings 2, roofs 2), where its export of the same projects saved by 2024
/// to 2026 writes one on each (`DOOR`, `WINDOW`, `FLOOR`, `STRINGER`,
/// `NOTDEFINED` ...). It still writes one on the 88 building element proxies
/// (`NOTDEFINED`), the 29 opening elements (`OPENING`), the 8 spaces
/// (`NOTDEFINED`) and on every type object, which are as before. A 2027 save can
/// only be exported by Revit 2027 or later, as #1472 found for `ObjectType`.
pub const PREDEFINED_TYPE_LEFT_OUT_FROM: u32 = 2027;

/// The entities whose occurrence is written without a `PredefinedType` from
/// [`PREDEFINED_TYPE_LEFT_OUT_FROM`], measured: the ten classes the 2027 pairs
/// hold and Revit's export writes none on. A class the pairs do not hold
/// (columns, beams, coverings, curtain walls, plates, footings, ramps, shading
/// devices, the MEP terminals ...) is not measured on 2027; the ones the
/// exporter's source leaves out as well are in
/// [`PREDEFINED_TYPE_LEFT_OUT_CLASSES_FROM_SOURCE`], and the rest keep their
/// value. A member is read on two stringers only, so a mullion is left out with
/// them on the strength of its class.
pub const PREDEFINED_TYPE_LEFT_OUT_CLASSES: [&str; 10] = [
    "IFCDOOR",
    "IFCFURNITURE",
    "IFCMEMBER",
    "IFCRAILING",
    "IFCROOF",
    "IFCSLAB",
    "IFCSTAIR",
    "IFCSTAIRFLIGHT",
    "IFCWALL",
    "IFCWINDOW",
];

/// The entities the exporter's source leaves out as well, and no measured 2027
/// export holds one of (#1716): a beam, a column, a plate and a covering whose
/// element has a type object. Autodesk's public exporter source (revit-ifc,
/// `Source/Revit.IFC.Export/Toolkit/IFCInstanceExporter.cs`, tag
/// `IFC_v27.4.0.30`; CLEANROOM.md source 5, cited and not quoted) writes an
/// occurrence's `PredefinedType` only where the element has no type object when
/// it is created, and the creators of these four classes call that helper as the
/// creators of the ten measured ones do. This is taken from the source and not
/// from a measured export: the 2027 samples hold beams, columns, plates and
/// coverings that rvt-rs writes a value on, and no Revit 2027 export of them
/// exists. The same source leaves out a typed ramp, ramp flight, pile, mechanical
/// fastener and grid, and rvt-rs writes no `PredefinedType` on any of them (no
/// mapping row carries one, and none is in `PREDEFINED_TYPE_ENUMERATORS` or an
/// export-override target), so none is listed. Nor is `IFCCURTAINWALL`: the
/// source's family-based curtain wall is not the system curtain wall and curtain
/// panel wall rvt-rs writes as that entity, which keep their value.
pub const PREDEFINED_TYPE_LEFT_OUT_CLASSES_FROM_SOURCE: [&str; 4] =
    ["IFCBEAM", "IFCCOLUMN", "IFCCOVERING", "IFCPLATE"];

/// The first release whose own export is known to write a `PredefinedType` on the
/// occurrence of a cable tray, a conduit or a flexible duct (RE-526, #2400). Revit 2019's
/// own IFC4 export of a contributor's MEP project writes none on any of its 810 cable
/// trays and 6,075 ducts, nor on any other MEP element, where Revit 2024's writes one on
/// every tray, conduit and flexible duct. What the releases between the two write isn't
/// known, so theirs is left out too.
pub const MEP_SEGMENT_TYPE_FROM: u32 = 2024;

/// Whether the occurrence of `ifc_type` in a file Revit `revit_version` saved is
/// written without a `PredefinedType` (#1692, #1716): the entity is one of
/// [`PREDEFINED_TYPE_LEFT_OUT_CLASSES`] or
/// [`PREDEFINED_TYPE_LEFT_OUT_CLASSES_FROM_SOURCE`] and the release
/// [`PREDEFINED_TYPE_LEFT_OUT_FROM`] or later, or it is a cable tray, a conduit or a duct
/// and the release is before [`MEP_SEGMENT_TYPE_FROM`]. The occurrence only: the type
/// objects, their GlobalIds and the property sets that depend on a predefined type
/// take the element's value as before, and so does the model; whatever reports
/// the `PredefinedType` an element has in the export (the writer, the viewer's
/// panel, the schedule, the MCP server) asks here, so that they agree.
pub fn predefined_type_left_out(ifc_type: &str, revit_version: Option<u32>) -> bool {
    let Some(version) = revit_version else {
        return false;
    };
    let is = |class: &str| class.eq_ignore_ascii_case(ifc_type);
    if is("IFCCABLECARRIERSEGMENT") || is("IFCDUCTSEGMENT") {
        return version < MEP_SEGMENT_TYPE_FROM;
    }
    version >= PREDEFINED_TYPE_LEFT_OUT_FROM
        && PREDEFINED_TYPE_LEFT_OUT_CLASSES
            .iter()
            .chain(PREDEFINED_TYPE_LEFT_OUT_CLASSES_FROM_SOURCE.iter())
            .any(|class| is(class))
}

/// The first release whose saves have a flight type that rvt-rs would write
/// `NOTDEFINED` written `USERDEFINED` instead, with `NOTDEFINED` as its
/// `ElementType` (#2110). Three IFC4 exports of a Revit 2027 structural model, by
/// Revit 27.3 and 27.4, write every such type so (#2110, counts only: 1 flight type
/// of 3, and 2 stair types of 3). Autodesk's public exporter source (revit-ifc,
/// `Source/Revit.IFC.Export/Utility/IFCExportInfoPair.cs`, CLEANROOM.md source 5,
/// cited and not quoted) turns a predefined type assigned as `NOTDEFINED` into
/// `USERDEFINED` and keeps the value, which `IFCInstanceExporter.SetElementType`
/// writes as `ElementType`, from its tag `IFC_v27.3.0.12`; the tags `IFC_v24.3.40`
/// to `IFC_v27.0.1.1` read do not. It applies only where the exporter assigns
/// `NOTDEFINED`: a type with no value set keeps none, and
/// `GetPredefinedTypeOrDefault` writes `NOTDEFINED` without that step, which is why
/// the held-out 2027 exports keep `NOTDEFINED` on wall, railing, furniture and
/// proxy types (their exporter is taken to be 27.3 or later from a separate change at
/// the same tag, which leaves their occurrences without a `PredefinedType`, #1692;
/// their headers are not read). `StairsExporter.ExportStairsAsContainer` assigns a
/// flight type the shape `GetValidatedStairFlightType` names, `NOTDEFINED` for a run
/// style it cannot name. On the 15 stair models Measure scores, every stair flight's
/// `PredefinedType` equals Revit's, paired by Tag (`predefined_types_vs_ifc`), and the
/// flight type objects' tallies are equal (Measure 47625249630); on the 2027 model the
/// 9 flights whose types rvt-rs writes `NOTDEFINED` are the 9 Revit writes
/// `USERDEFINED`. rvt-rs reads a run's style only as straight or spiral, so a winder
/// run, which revit-ifc names `WINDER`, would be `NOTDEFINED` too: the step is taken
/// only for a type all of whose flights are runs whose native graph holds a sketched
/// run cell (`native_stairs::SKETCHED_RUN_CELL`, `IfcModel::sketched_runs`),
/// the style revit-ifc leaves `NOTDEFINED`. That cell is measured on one building,
/// the BIM4LCA timber office's two runs Revit 24.0.5 writes `NOTDEFINED`; the 2027
/// model's runs' cells are not read (RE-217 §14). A stair type is taken only
/// where every stair it types has no run `StairsExporter.GetValidatedStairType`
/// counts as a flight (`IfcModel::stairs_without_flights`, RE-217 §16): it
/// counts a sketched run as a flight only where its path is one segment, so a
/// stair all of whose runs are sketched on paths of several segments falls
/// through to `NOTDEFINED`, whatever its landings, and `StairsExporter` hands
/// that to the same `IFCExportInfoPair` step. A stair of straight runs alone
/// falls through too where its landings do not fit their number
/// (`native_stairs::straight_runs_unnamed`, RE-217 §17). The path is the run's
/// `StairsSketchedRunCell.m_oPathSegments`, the centre line of the run's body:
/// on the BIM4LCA timber office's two such runs it sits half the run's width
/// inside three sides of Revit's own flight body, whose stairs Revit 24.0.5
/// writes `NOTDEFINED`. Floors and ladders written as `IfcStair` have no runs and
/// are never taken. No Revit 2027 export of a stair with a sketched run is
/// held; on the models Measure reads the step changes one stair type, on
/// Autodesk's `rac_basic` 2027 save. An exporter build
/// older than 27.3 writes `NOTDEFINED` on a 2027 save, and the file does not say
/// which exporter read it; no such export is held. A 2027 save can only be exported
/// by Revit 2027 or later, as #1472 found.
pub const UNNAMED_FLIGHT_TYPE_USERDEFINED_FROM: u32 = 2027;

/// The type entities [`UNNAMED_FLIGHT_TYPE_USERDEFINED_FROM`] applies to.
pub const UNNAMED_TYPE_USERDEFINED_CLASSES: [&str; 2] = ["IFCSTAIRFLIGHTTYPE", "IFCSTAIRTYPE"];

/// Whether a `type_entity` that rvt-rs would write `NOTDEFINED` in a file Revit
/// `revit_version` saved is written `USERDEFINED`, with `NOTDEFINED` as its
/// `ElementType` (#2110).
pub fn unnamed_type_written_userdefined(type_entity: &str, revit_version: Option<u32>) -> bool {
    revit_version.is_some_and(|version| version >= UNNAMED_FLIGHT_TYPE_USERDEFINED_FROM)
        && UNNAMED_TYPE_USERDEFINED_CLASSES
            .iter()
            .any(|class| class.eq_ignore_ascii_case(type_entity))
}

/// Look up the IFC entity type a "IFC Export As" override value names.
///
/// The comparison is case-insensitive because the parameter value is
/// user-entered text; everything else about it is exact.
pub fn lookup_export_override(value: &str) -> Option<&'static Mapping> {
    EXPORT_OVERRIDE_TARGETS
        .iter()
        .find(|m| m.revit_class.eq_ignore_ascii_case(value.trim()))
}
