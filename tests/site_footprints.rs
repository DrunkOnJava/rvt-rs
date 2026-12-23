//! #2424: an element's saved site model lines are written as an IFC
//! `FootPrint` representation beside its Body: one `IfcGeometricSet` per
//! colour, its `IfcIndexedPolyCurve` items carrying true arcs and its
//! `IfcStyledItem` an `IfcCurveStyle` of the line colour.

use rvt::ifc::entities::{IfcEntity, SiteFootprint};
use rvt::ifc::step_writer::write_step;
use rvt::ifc::{ExportOptions, IfcModel};
use std::collections::BTreeMap;

fn element() -> IfcEntity {
    IfcEntity::BuildingElement {
        ifc_type: "IFCBUILDINGELEMENTPROXY".into(),
        name: "Site line work".into(),
        type_guid: Some("4562043".into()),
        predefined_type: None,
        storey_index: None,
        material_index: None,
        property_set: None,
        location_feet: Some([0.0, 0.0, 0.0]),
        rotation_radians: Some(0.0),
        extrusion: Some(rvt::ifc::entities::Extrusion::rectangle(100.0, 100.0, 1.0)),
        host_element_index: None,
        material_layer_set_index: None,
        material_profile_set_index: None,
        solid_shape: None,
        representation_map_index: None,
    }
}

/// A line, an arc and a full circle drawn as two half-circle arcs - the
/// shape `footprint_curve` builds from the sampled saved graphics. The
/// structs are `#[non_exhaustive]`, so the test builds them through their
/// serialized form.
fn footprint() -> SiteFootprint {
    serde_json::from_value(serde_json::json!({
        "rgb": [0, 0, 0],
        "curves": [
            {
                "points": [[0.0, 0.0], [10.0, 0.0]],
                "segments": [{"Line": [0, 1]}]
            },
            {
                "points": [[0.0, 0.0], [5.0, 5.0], [10.0, 0.0]],
                "segments": [{"Arc": [0, 1, 2]}]
            },
            {
                "points": [[1.0, 0.0], [0.0, 1.0], [-1.0, 0.0], [0.0, -1.0], [1.0, 0.0]],
                "segments": [{"Arc": [0, 1, 2]}, {"Arc": [2, 3, 4]}]
            }
        ]
    }))
    .expect("a site footprint")
}

fn model(site_footprints: BTreeMap<usize, Vec<SiteFootprint>>) -> IfcModel {
    IfcModel {
        entities: vec![element()],
        site_footprints,
        ..Default::default()
    }
}

#[test]
fn site_lines_are_off_by_default() {
    assert!(!ExportOptions::default().site_lines);
    assert!(ExportOptions::default().with_site_lines(true).site_lines);
}

#[test]
fn site_lines_become_a_footprint_of_lines_and_true_arcs() {
    let step = write_step(&model(BTreeMap::from([(0, vec![footprint()])])));

    let line_count = |needle: &str| step.lines().filter(|line| line.contains(needle)).count();
    assert_eq!(line_count("=IFCGEOMETRICSET("), 1);
    assert_eq!(
        line_count("=IFCSHAPEREPRESENTATION("),
        2,
        "Body and FootPrint"
    );
    let footprint = step
        .lines()
        .find(|line| line.contains("'FootPrint'"))
        .expect("a FootPrint representation");
    assert!(footprint.contains("'GeometricSet'"), "{footprint}");
    // One IfcIndexedPolyCurve per line, arc and circle.
    assert_eq!(line_count("=IFCINDEXEDPOLYCURVE("), 3);
    assert_eq!(line_count("IFCLINEINDEX((1,2))"), 1);
    assert_eq!(line_count("IFCARCINDEX((1,2,3))"), 2);
    assert_eq!(line_count("IFCARCINDEX((3,4,5))"), 1);
    // Ten feet is 3.048 m.
    assert!(step.contains("((0.000000,0.000000),(3.048000,0.000000))"));
    // The colour is black and an IfcStyledItem carries the IfcCurveStyle.
    assert_eq!(line_count("=IFCSTYLEDITEM("), 1);
    assert!(step.contains("IFCCOLOURRGB($,0.000000,0.000000,0.000000)"));
    assert_eq!(line_count("=IFCCURVESTYLE("), 1);
    // The FootPrint and Body representations share the product's shapes.
    let product = step
        .lines()
        .find(|line| line.contains("=IFCPRODUCTDEFINITIONSHAPE("))
        .expect("a product definition shape");
    let footprint_id = footprint
        .split('=')
        .next()
        .expect("the FootPrint id")
        .trim_start_matches('#');
    assert!(product.contains(&format!(",#{footprint_id}")), "{product}");
}

#[test]
fn an_element_without_site_lines_has_no_footprint() {
    let step = write_step(&model(BTreeMap::new()));
    assert!(!step.contains("'FootPrint'"));
    assert_eq!(step.matches("=IFCGEOMETRICSET(").count(), 0);
}
