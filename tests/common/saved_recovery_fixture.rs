use rvt::compression::gzip_member_encode;
use rvt::ifc::IfcModel;
use rvt::ifc::entities::{Extrusion, IfcEntity, Property, PropertySet, PropertyValue};
use rvt::ifc::export_content::RECORD_BBOX_BODY_SOURCE;
use std::collections::BTreeMap;
use std::io::{Cursor, Write};

const ELEMENT_ID: u32 = 42;

// Minimal Revit 2023 record framing for a generated Hermite unit square.
// There is one channel-103 owner, one face, and a 5e-7-foot perimeter gap.
pub(super) fn synthetic_file() -> Vec<u8> {
    let schema = saved_schema();
    let body = saved_graph(&schema);
    let mut record = words([ELEMENT_ID, 0, body.len() as u32]);
    record.extend(&body);
    record.extend(words([body.len() as u32]));
    let member = gzip_member_encode(&record).expect("compress the Saved record");
    let mut partition = vec![0; 8];
    partition.extend(schema.tag("SegmentMarker").to_le_bytes());
    partition.extend(words([4, 1, 8 + member.len() as u32, body.len() as u32]));
    partition.extend(103u64.to_le_bytes());
    partition.extend(member);
    partition.extend(schema.tag("ContentMarker").to_le_bytes());
    partition.extend(words([0, u32::MAX]));

    // One indexed element in one storage increment and one creation episode.
    let mut history = tagged(&schema, "DocumentHistory");
    history.extend(words([0, 1]));
    history.extend([0; 16 + 4]); // Generated GUID and history terminator.
    let mut index = tagged(&schema, "ElemTable");
    index.extend(words([
        1,
        ELEMENT_ID,
        ELEMENT_ID,
        0,
        0,
        0,
        0,
        0,
        0,
        u32::MAX,
    ]));
    index.extend(schema.tag("IdentifierSource").to_le_bytes());
    index.extend([0; 1 + 4]); // Table flag and terminator.
    let mut increments = tagged(&schema, "DocumentIncrementTable");
    for _ in 0..2 {
        increments.extend(words([1, 0, 1, 1, 0])); // One equal global/local increment.
    }
    increments.extend(words([0, 0])); // No permutations and a terminator.

    let streams = [
        (
            "/BasicFileInfo",
            "2023  20230101_0000(x64)"
                .encode_utf16()
                .flat_map(u16::to_le_bytes)
                .collect(),
        ),
        (
            "/Formats/Latest",
            gzip_member_encode(&schema.bytes).expect("compress schema"),
        ),
        ("/Global/History", framed_member(&history)),
        ("/Global/ElemTable", framed_member(&index)),
        ("/Global/DocumentIncrementTable", framed_member(&increments)),
        ("/Partitions/0", partition),
    ];
    let mut file = cfb::CompoundFile::create(Cursor::new(Vec::new())).expect("create fixture CFB");
    for storage in ["/Formats", "/Global", "/Partitions"] {
        file.create_storage(storage)
            .expect("create fixture storage");
    }
    for (path, bytes) in streams {
        file.create_stream(path)
            .expect("create fixture stream")
            .write_all(&bytes)
            .expect("write fixture stream");
    }
    file.flush().expect("flush fixture CFB");
    file.into_inner().into_inner()
}

pub(super) fn boxed_model() -> IfcModel {
    let mut model = IfcModel::default();
    model.entities.push(IfcEntity::BuildingElement {
        ifc_type: "IFCFURNITURE".into(),
        name: "Generated recovery control".into(),
        type_guid: Some(ELEMENT_ID.to_string()),
        predefined_type: None,
        storey_index: None,
        material_index: None,
        property_set: Some(PropertySet {
            name: "GeneratedControl".into(),
            properties: vec![Property {
                name: "BodySource".into(),
                value: PropertyValue::Text(RECORD_BBOX_BODY_SOURCE.into()),
            }],
        }),
        location_feet: Some([0.; 3]),
        rotation_radians: None,
        extrusion: Some(Extrusion {
            width_feet: 1.,
            depth_feet: 1.,
            height_feet: 1.,
            profile_override: None,
        }),
        host_element_index: None,
        material_layer_set_index: None,
        material_profile_set_index: None,
        solid_shape: None,
        representation_map_index: None,
    });
    model
}

fn framed_member(bytes: &[u8]) -> Vec<u8> {
    let mut framed = vec![0; 8];
    framed.extend(gzip_member_encode(bytes).expect("compress fixture global stream"));
    framed
}

fn words<const N: usize>(values: [u32; N]) -> Vec<u8> {
    values.into_iter().flat_map(u32::to_le_bytes).collect()
}

fn tagged(schema: &Schema, name: &str) -> Vec<u8> {
    schema.tag(name).to_le_bytes().to_vec()
}

#[derive(Default)]
struct Schema {
    bytes: Vec<u8>,
    tags: BTreeMap<&'static str, u16>,
}

impl Schema {
    fn tag(&self, class: &str) -> u16 {
        self.tags[class]
    }

    fn class<const N: usize>(&mut self, name: &'static str, fields: [Vec<u8>; N]) {
        self.tags.insert(name, 12 + self.tags.len() as u16);
        self.bytes.extend([0; 2]);
        self.bytes.extend((name.len() as u16).to_le_bytes());
        self.bytes.extend(name.as_bytes());
        self.bytes.extend([0; 2 + 4]); // No parent, zero schema version.
        self.bytes.extend(words([N as u32]));
        self.bytes.extend(fields.into_iter().flatten());
        self.bytes.extend([0; 4]); // No opaque trailer entries.
    }

    fn inline(&self, name: &str, class: &str) -> Vec<u8> {
        field(name, 0x000e, self.tag(class).to_le_bytes())
    }

    fn inline_vector(&self, name: &str, class: &str) -> Vec<u8> {
        field(name, 0x500e, self.tag(class).to_le_bytes())
    }

    fn inline_array(&self, name: &str, class: &str, count: u32) -> Vec<u8> {
        let mut extra = words([count]);
        extra.extend(self.tag(class).to_le_bytes());
        field(name, 0x100e, extra)
    }
}

fn field(name: &str, descriptor: u32, extra: impl IntoIterator<Item = u8>) -> Vec<u8> {
    let mut bytes = words([name.len() as u32]);
    bytes.extend(name.as_bytes());
    bytes.extend(words([descriptor]));
    bytes.extend(extra);
    bytes
}

fn scalar(name: &str, descriptor: u32) -> Vec<u8> {
    field(name, descriptor, [])
}

fn array(name: &str, descriptor: u32, count: u32) -> Vec<u8> {
    field(name, 0x1000 | descriptor, words([count]))
}

fn matrix(name: &str, rows: u32, columns: u32) -> Vec<u8> {
    let mut extra = words([rows]);
    extra.extend(array("row", 7, columns));
    field(name, 0x100d, extra)
}

fn saved_schema() -> Schema {
    let mut s = Schema::default();
    for name in [
        "ContentMarker",
        "ContentKey",
        "SegmentMarker",
        "SegmentCheckback",
    ] {
        s.class(name, []);
    }
    s.class("Identifier", [scalar("m_id", 4)]);
    s.class("EpisodeGuid", [scalar("m_guid", 9)]);
    s.class("EpisodeGuidWrapper", [s.inline("m_guid", "EpisodeGuid")]);
    s.class("Episode", [s.inline("m_eGUID", "EpisodeGuidWrapper")]);
    s.class("EpisodeList", [scalar("m_oEpisodes", 0x510e)]);
    s.class(
        "DocumentHistory",
        [s.inline("m_episodeList", "EpisodeList")],
    );
    s.class(
        "ElementHistory",
        [
            s.inline("m_originalElementId", "Identifier"),
            s.inline("m_creationDate", "Identifier"),
            s.inline("m_lastModificationDate", "Identifier"),
            s.inline("m_lastUserModificationDate", "Identifier"),
        ],
    );
    s.class(
        "ElemRec",
        [
            s.inline("m_id", "Identifier"),
            s.inline("m_history", "ElementHistory"),
            s.inline("m_OwningElementId", "Identifier"),
            s.inline("m_partitionId", "Identifier"),
        ],
    );
    s.class("IdentifierSource", []);
    s.class(
        "ElemTable",
        [
            s.inline_vector("m_elemArr", "ElemRec"),
            s.inline_vector("m_graveyardRecs", "ElemRec"),
            scalar("m_pSource", 0x020e),
            scalar("m_bExpandAllOnLoad", 1),
        ],
    );
    s.class(
        "Increment",
        [
            s.inline("m_greatest", "Identifier"),
            scalar("m_totalEpisodes", 5),
            scalar("m_totalElements", 5),
            scalar("m_incrementVersions", 0x5005),
        ],
    );
    s.class(
        "DocumentIncrementTable",
        [
            s.inline_vector("m_increments", "Increment"),
            s.inline_vector("m_localIncrements", "Increment"),
            scalar("m_permutation", 0x5005),
        ],
    );
    s.class("Envelope", [matrix("m_corners", 2, 2)]);
    s.class(
        "HermiteNode",
        [
            array("m_iPoint", 7, 3),
            matrix("m_iTangent", 2, 3),
            array("m_iMixedDer", 7, 3),
        ],
    );
    s.class(
        "HermiteSurf",
        [
            scalar("m_uParams", 0x5007),
            scalar("m_vParams", 0x5007),
            array("m_periodic", 1, 2),
            scalar("m_orientFlag", 1),
            s.inline("m_Envelope", "Envelope"),
            s.inline_vector("m_NodeArray", "HermiteNode"),
        ],
    );
    s.class("EdgePoint", [matrix("uv", 2, 2)]);
    s.class(
        "Edge",
        [
            array("m_pFace", 0x010e, 2),
            array("m_next", 0x010e, 2),
            s.inline_array("m_firstAndLastEdgePnts", "EdgePoint", 2),
            s.inline_vector("m_interiorEdgePnts", "EdgePoint"),
        ],
    );
    s.class(
        "EdgeLoop",
        [
            scalar("m_pFace", 0x010e),
            scalar("m_next", 0x010e),
            scalar("m_nextLoop", 0x010e),
            scalar("m_open", 1),
        ],
    );
    s.class(
        "Face",
        [
            scalar("m_pFirstLoop", 0x010e),
            scalar("m_pSurf", 0x010e),
            scalar("m_faceRegions", 0x510e),
            scalar("m_faceFlags_v9", 5),
            scalar("m_renderStyleId", 5),
        ],
    );
    s.class("Geometry", [scalar("m_pFaces", 0x510e)]);
    s.bytes.extend([0; 8]);
    s
}

fn saved_graph(schema: &Schema) -> Vec<u8> {
    fn pointer(bytes: &mut Vec<u8>, schema: &Schema, token: u32, class: &str) {
        bytes.extend(token.to_le_bytes());
        bytes.extend(schema.tag(class).to_le_bytes());
    }

    fn doubles<const N: usize>(values: [f64; N]) -> impl Iterator<Item = u8> {
        values.into_iter().flat_map(f64::to_le_bytes)
    }

    // Pointer objects follow the root in first-reference order. The first
    // objects are face (1), loop (2), surface (3) and then the five edges.
    let mut body = tagged(schema, "Geometry");
    body.extend(words([1]));
    pointer(&mut body, schema, 1, "Face");

    pointer(&mut body, schema, 2, "EdgeLoop");
    pointer(&mut body, schema, 3, "HermiteSurf");
    body.extend(words([0, 0, 0])); // No regions, face flags, or render style.

    pointer(&mut body, schema, 1, "Face");
    pointer(&mut body, schema, 4, "Edge");
    body.extend([0; 4 + 1]); // No next loop. The loop is marked closed.

    for _ in 0..2 {
        body.extend(words([2]));
        body.extend(doubles([0., 1.]));
    }
    body.extend([0, 0, 1]); // Not periodic, positive orientation.
    body.extend(doubles([0., 0., 1., 1.]));
    body.extend(words([4]));
    for y in [0., 1.] {
        for x in [0., 1.] {
            body.extend(doubles([x, y, 0., 1., 0., 0., 0., 1., 0., 0., 0., 0.]));
        }
    }

    for (start, end, next, class) in [
        ([0., 0.], [1., 0.], 5, "Edge"),
        ([1., 0.], [1., 0.5], 6, "Edge"),
        ([1., 0.5 + 5e-7], [1., 1.], 7, "Edge"),
        ([1., 1.], [0., 1.], 8, "Edge"),
        ([0., 1.], [0., 0.], 2, "EdgeLoop"),
    ] {
        pointer(&mut body, schema, 1, "Face");
        body.extend(words([0])); // No second face.
        pointer(&mut body, schema, next, class);
        body.extend(words([0])); // No successor on the second face.
        for [u, v] in [start, end] {
            body.extend(doubles([u, v, 0., 0.]));
        }
        body.extend(words([0])); // No interior edge points.
    }
    body
}
