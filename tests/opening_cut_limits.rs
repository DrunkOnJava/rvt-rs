//! Cutting openings out of a body for the GLB is bounded (#2341).
//!
//! The openings of a body, and their outlines, come from the file. The pieces
//! they cut a face into grow with the square of their number, so a hostile
//! file can ask for any amount of work. Past a limit far above what any real
//! model takes, a body is drawn whole and the GLB says so, and every other
//! body of the model is still cut.

use rvt::ifc::IfcModel;
use rvt::ifc::entities::{Extrusion, IfcEntity};
use rvt::ifc::gltf::{GltfDocument, bodies_not_cut, build_gltf};

/// The triangles of a plain box.
const BOX: usize = 12;

fn slab(x: f64) -> IfcEntity {
    IfcEntity::BuildingElement {
        ifc_type: "IFCSLAB".into(),
        name: "Slab".into(),
        type_guid: None,
        predefined_type: None,
        storey_index: None,
        material_index: None,
        property_set: None,
        location_feet: Some([x, 0.0, 0.0]),
        rotation_radians: Some(0.0),
        extrusion: Some(Extrusion::rectangle(1000.0, 1000.0, 1.0)),
        host_element_index: None,
        material_layer_set_index: None,
        material_profile_set_index: None,
        solid_shape: None,
        representation_map_index: None,
    }
}

/// A rectangle cut through the slab at `host`.
fn opening(host: usize, [x, y]: [f64; 2], [width, depth]: [f64; 2]) -> IfcEntity {
    IfcEntity::VoidOpening {
        host,
        tag: String::new(),
        name: String::new(),
        outline_feet: vec![
            (x, y),
            (x + width, y),
            (x + width, y + depth),
            (x, y + depth),
        ],
        depth_feet: 1.0,
    }
}

/// The triangles the element at `index` is drawn with.
fn triangles(doc: &GltfDocument, index: usize) -> usize {
    doc.nodes
        .iter()
        .filter(|node| {
            node.extras
                .as_ref()
                .is_some_and(|extras| extras.entity_index == index)
        })
        .filter_map(|node| node.mesh)
        .flat_map(|mesh| &doc.meshes[mesh].primitives)
        .map(|primitive| doc.accessors[primitive.indices.expect("indexed")].count / 3)
        .sum()
}

/// Two slabs, `cuts` in the first and one plain hole in the second.
fn model(cuts: Vec<IfcEntity>) -> IfcModel {
    let mut entities = vec![slab(0.0), slab(2000.0)];
    entities.extend(cuts);
    entities.push(opening(1, [0.0, 0.0], [10.0, 10.0]));
    IfcModel {
        entities,
        ..Default::default()
    }
}

#[test]
fn a_slab_crossed_by_a_thousand_slits_is_drawn_whole() {
    // Five hundred slits each way: a quarter of a million crossings.
    let slits = (0..500)
        .flat_map(|i| {
            let at = f64::from(i) * 2.0 - 499.5;
            [
                opening(0, [at, -500.0], [1.0, 1000.0]),
                opening(0, [-500.0, at], [1000.0, 1.0]),
            ]
        })
        .collect();
    let (doc, _) = build_gltf(&model(slits));
    assert_eq!(triangles(&doc, 0), BOX, "the crossed slab is drawn whole");
    assert!(triangles(&doc, 1) > BOX, "the other slab is still cut");
    assert_eq!(bodies_not_cut(&doc), 1, "and the GLB says which");
}

#[test]
fn a_slab_with_more_openings_than_are_compared_is_drawn_whole() {
    let holes = (0..5000)
        .map(|i| {
            let (row, column) = (f64::from(i / 100), f64::from(i % 100));
            opening(0, [column * 5.0 - 250.0, row * 5.0 - 125.0], [1.0, 1.0])
        })
        .collect();
    let (doc, _) = build_gltf(&model(holes));
    assert_eq!(triangles(&doc, 0), BOX, "the crowded slab is drawn whole");
    assert!(triangles(&doc, 1) > BOX, "the other slab is still cut");
    assert_eq!(bodies_not_cut(&doc), 1, "and the GLB says which");
}
