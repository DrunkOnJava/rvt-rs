use rvt::research::native_parameters::ObjectGraph;
use rvt::research::native_saved_mesh::{FaceMesh, face, face_parts};
use serde_json::{Value, json};

fn reference(index: Option<usize>) -> Value {
    json!({"pointer_token": index.map_or(0, |value| value + 1), "offset": 0})
}

fn face_fields(surface: usize, ring: usize, style: i64, regions: &[Value]) -> Value {
    json!({
        "m_pFirstLoop": reference(Some(ring)),
        "m_pSurf": reference(Some(surface)),
        "m_faceRegions": regions,
        "m_faceFlags_v9": 0,
        "m_renderStyleId": style,
    })
}

fn ring_fields(owner: usize, start: usize) -> Value {
    json!({
        "m_pFace": reference(Some(owner)),
        "m_next": reference(Some(start)),
        "m_nextLoop": reference(None),
        "m_open": false,
    })
}

fn single_sided(owner: usize, successor: usize, from: [f64; 2], to: [f64; 2]) -> Value {
    json!({
        "m_pFace": [reference(Some(owner)), reference(None)],
        "m_next": [reference(Some(successor)), reference(None)],
        "m_firstAndLastEdgePnts": [
            {"uv": [from, [0., 0.]]},
            {"uv": [to, [0., 0.]]},
        ],
        "m_interiorEdgePnts": [],
    })
}

struct Builder {
    objects: Vec<(&'static str, Value)>,
}

impl Builder {
    fn new() -> Self {
        Self {
            objects: vec![(
                "Plane",
                json!({
                    "m_origin": [0., 0., 0.], "m_xVec": [1., 0., 0.],
                    "m_yVec": [0., 1., 0.], "m_orientFlag": false,
                }),
            )],
        }
    }
    fn push(&mut self, class: &'static str, fields: Value) -> usize {
        let index = self.objects.len();
        self.objects.push((class, fields));
        index
    }
    fn face(&mut self) -> usize {
        self.push("Face", face_fields(0, 0, 0, &[]))
    }
    fn body(&mut self, face: usize, style: i64, regions: &[usize]) -> usize {
        let regions: Vec<_> = regions.iter().map(|&i| reference(Some(i))).collect();
        let ring = self.objects[face].1["m_pFirstLoop"].clone();
        let mut fields = face_fields(0, 0, style, &regions);
        fields["m_pFirstLoop"] = ring;
        self.objects[face].1 = fields;
        face
    }
    fn ring(&mut self, owner: usize, points: &[[f64; 2]]) -> usize {
        let ring = self.push("EdgeLoop", json!({}));
        let first = self.objects.len();
        for (i, &from) in points.iter().enumerate() {
            let successor = if i + 1 == points.len() {
                ring
            } else {
                first + i + 1
            };
            self.push(
                "Edge",
                single_sided(owner, successor, from, points[(i + 1) % points.len()]),
            );
        }
        self.objects[ring].1 = ring_fields(owner, first);
        ring
    }
    fn finish(self) -> ObjectGraph {
        let objects: Vec<_> = self
            .objects
            .into_iter()
            .enumerate()
            .map(|(index, (class, fields))| {
                json!({
                    "class_tag": 0, "class_name": class, "token": index + 1,
                    "start": 0, "fields_end": 0, "fields": fields,
                })
            })
            .collect();
        serde_json::from_value(json!({"consumed_bytes": 0, "objects": objects, "edges": []}))
            .expect("generated face graph")
    }
}

fn area(mesh: &FaceMesh) -> f64 {
    mesh.triangles
        .iter()
        .map(|&[a, b, c]| {
            let a = mesh.vertices[a as usize];
            let b = mesh.vertices[b as usize];
            let c = mesh.vertices[c as usize];
            let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
            let cross = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            cross.iter().map(|x| x * x).sum::<f64>().sqrt() / 2.
        })
        .sum()
}

/// A parent face with two regions in different render styles: one region is a
/// frame with a ring of its own and a hole, the other fills that hole. The
/// meshes of the regions must tile the parent, and each keeps its own style.
#[test]
fn tiled_frame_and_infill_regions_keep_their_own_render_styles() {
    let mut b = Builder::new();
    let parent = b.face();
    let frame = b.face();
    let infill = b.face();
    let outer = [[0., 0.], [6., 0.], [6., 2.], [0., 2.]];
    let hole = [[1., 0.5], [3., 0.5], [3., 1.5], [1., 1.5]];
    let parent_outer = b.ring(parent, &outer);
    let frame_outer = b.ring(frame, &outer);
    let frame_hole = b.ring(frame, &hole);
    b.objects[frame_outer].1["m_nextLoop"] = reference(Some(frame_hole));
    let infill_ring = b.ring(infill, &hole);
    b.structural_ring(parent, parent_outer);
    b.structural_ring(frame, frame_outer);
    b.structural_ring(infill, infill_ring);
    b.body(parent, 10, &[frame, infill]);
    b.body(frame, 10, &[]);
    b.body(infill, 20, &[]);
    let graph = b.finish();

    let parts = face_parts(&graph, parent).unwrap().expect("decoded parts");
    assert_eq!(parts.len(), 2);
    assert_eq!(parts[0].render_style_id, 10);
    assert_eq!(parts[1].render_style_id, 20);
    assert!(
        (area(&parts[0]) - 10.).abs() < 1e-6,
        "frame area {}",
        area(&parts[0])
    );
    assert!(
        (area(&parts[1]) - 2.).abs() < 1e-6,
        "infill area {}",
        area(&parts[1])
    );
    assert!(!parts[0].triangles.is_empty() && !parts[1].triangles.is_empty());
    // The single-mesh reader cannot hold two styles for this face yet.
    let error = face(&graph, parent).expect_err("the single-mesh reader must not lose a style");
    assert!(
        error.to_string().contains("face regions need subdivision"),
        "{error}"
    );
}

fn split_rectangles(styles: [i64; 3]) -> (ObjectGraph, usize, usize, usize) {
    let mut b = Builder::new();
    let parent = b.face();
    let left = b.face();
    let right = b.face();
    let rect = [[0., 0.], [4., 0.], [4., 2.], [0., 2.]];
    let left_rect = [[0., 0.], [2., 0.], [2., 2.], [0., 2.]];
    let right_rect = [[2., 0.], [4., 0.], [4., 2.], [2., 2.]];
    for (face, points, style) in [
        (parent, rect, styles[0]),
        (left, left_rect, styles[1]),
        (right, right_rect, styles[2]),
    ] {
        let ring = b.ring(face, &points);
        b.structural_ring(face, ring);
        b.body(face, style, &[]);
    }
    b.objects[parent].1["m_faceRegions"] = json!([reference(Some(left)), reference(Some(right))]);
    (b.finish(), parent, left, right)
}

impl Builder {
    fn structural_ring(&mut self, face: usize, ring: usize) {
        self.objects[face].1["m_pFirstLoop"] = reference(Some(ring));
    }
}

#[test]
fn single_ring_regions_in_other_styles_are_parts_with_those_styles() {
    let (graph, parent, _, _) = split_rectangles([10, 20, 30]);
    let parts = face_parts(&graph, parent).unwrap().expect("decoded parts");
    assert_eq!(parts.len(), 2);
    assert_eq!(parts[0].render_style_id, 20);
    assert_eq!(parts[1].render_style_id, 30);
    assert!((area(&parts[0]) - 4.).abs() < 1e-6);
    assert!((area(&parts[1]) - 4.).abs() < 1e-6);
    // The single-mesh reader still describes the whole face in the parent's style.
    let whole = face(&graph, parent).unwrap().expect("single mesh");
    assert_eq!(whole.render_style_id, 10);
    assert!((area(&whole) - 8.).abs() < 1e-6);
}

#[test]
fn regions_in_the_parent_style_leave_one_mesh_with_the_face() {
    let (graph, parent, _, _) = split_rectangles([10, 10, 10]);
    let parts = face_parts(&graph, parent).unwrap().expect("decoded parts");
    assert_eq!(parts.len(), 1);
    assert_eq!(parts[0].render_style_id, 10);
    assert!((area(&parts[0]) - 8.).abs() < 1e-6);
}

#[test]
fn overlapping_or_gapped_regions_are_still_refused() {
    let mut b = Builder::new();
    let parent = b.face();
    let all = b.face();
    let inside = b.face();
    let rect = [[0., 0.], [4., 0.], [4., 4.], [0., 4.]];
    let small = [[1., 1.], [2., 1.], [2., 2.], [1., 2.]];
    let (pr, ar, ir) = (
        b.ring(parent, &rect),
        b.ring(all, &rect),
        b.ring(inside, &small),
    );
    b.structural_ring(parent, pr);
    b.structural_ring(all, ar);
    b.structural_ring(inside, ir);
    b.body(parent, 10, &[all, inside]);
    b.body(all, 20, &[]);
    b.body(inside, 30, &[]);
    let graph = b.finish();
    let error =
        face_parts(&graph, parent).expect_err("overlapping regions must not be drawn twice");
    assert!(
        error.to_string().contains("face regions need subdivision"),
        "{error}"
    );

    let mut b = Builder::new();
    let parent = b.face();
    let left = b.face();
    let right = b.face();
    let left_rect = [[0., 0.], [2., 0.], [2., 4.], [0., 4.]];
    let right_rect = [[2., 0.], [3., 0.], [3., 4.], [2., 4.]];
    let (pr, lr, rr) = (
        b.ring(parent, &rect),
        b.ring(left, &left_rect),
        b.ring(right, &right_rect),
    );
    b.structural_ring(parent, pr);
    b.structural_ring(left, lr);
    b.structural_ring(right, rr);
    b.body(parent, 10, &[left, right]);
    b.body(left, 20, &[]);
    b.body(right, 30, &[]);
    let graph = b.finish();
    let error =
        face_parts(&graph, parent).expect_err("a gap means the regions do not tile the face");
    assert!(
        error.to_string().contains("face regions need subdivision"),
        "{error}"
    );
}
