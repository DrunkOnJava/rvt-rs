//! Which room each family instance is in, for the export (RE-551).

use super::*;

/// The classes whose instances are looked up by a point where their record stores no room,
/// and whether only among the rooms on their own Level. Of the others one that stores none is
/// in none: a light or an air terminal, and a conduit fitting, which stores none either way.
const ROOM_BY_POINT: [(&str, bool); 13] = [
    ("Casework", false),
    ("DuctFitting", true),
    ("ElectricalEquipment", false),
    ("Entourage", false),
    ("Furniture", false),
    ("FurnitureSystem", false),
    ("GenericModel", false),
    ("Parking", false),
    ("PipeFitting", true),
    ("Planting", false),
    ("PlumbingFixture", true),
    ("Site", false),
    ("SpecialtyEquipment", false),
];

/// The centre of the element's record box.
fn box_centre(element: &DecodedElement) -> Option<[f64; 3]> {
    let read = |wanted: &str| {
        element.fields.iter().find_map(|(name, value)| match value {
            InstanceField::Float { value, .. } if name == wanted => Some(*value),
            _ => None,
        })
    };
    Some([
        read("m_locationX")?,
        read("m_locationY")?,
        read("m_locationZ")? + read("m_bboxHeight")? / 2.0,
    ])
}

/// Give each family instance the room its own record stores ([`ROOM_ID_FIELD`]), or, for the
/// classes of [`ROOM_BY_POINT`], the point its room is the one around ([`ROOM_POINT_FIELD`]):
/// its family's room calculation point, or the centre of its box
/// ([`crate::native_instance_rooms`], RE-551).
pub(super) fn attach_instance_rooms(rf: &mut RevitFile, products: &mut [DecodedElement]) {
    use crate::native_instance_rooms::{own_points, stored_rooms};
    let is_instance = |element: &DecodedElement| {
        element.fields.iter().any(|(name, value)| {
            name == REVIT_CLASS_FIELD
                && matches!(value, InstanceField::String(class) if class == "FamilyInstance")
        })
    };
    let ids: BTreeSet<u64> = products
        .iter()
        .filter(|element| is_instance(element))
        .filter_map(|element| element.id.map(u64::from))
        .collect();
    let Ok(stored) = stored_rooms(rf, &ids) else {
        return;
    };
    let by_point = |element: &DecodedElement| {
        let class = ROOM_BY_POINT
            .iter()
            .find(|(class, _)| *class == element.class);
        class.map(|(_, on_level)| *on_level)
    };
    let mut looked_up: BTreeMap<u64, u64> = BTreeMap::new();
    for element in products.iter() {
        let Some(id) = element.id.map(u64::from) else {
            continue;
        };
        let type_id = element.fields.iter().find_map(|(name, value)| match value {
            InstanceField::ElementId { id, .. } if name == TYPE_ID_FIELD => Some(u64::from(*id)),
            _ => None,
        });
        if ids.contains(&id) && !stored.contains_key(&id) && by_point(element).is_some() {
            looked_up.extend(type_id.map(|type_id| (id, type_id)));
        }
    }
    let Ok(own) = own_points(rf, &looked_up) else {
        return;
    };
    for element in products {
        let Some(id) = element.id.map(u64::from).filter(|id| ids.contains(id)) else {
            continue;
        };
        if let Some(room) = stored.get(&id) {
            element.fields.push((
                ROOM_ID_FIELD.into(),
                InstanceField::ElementId { tag: 0, id: *room },
            ));
            continue;
        }
        let Some(on_level) = by_point(element) else {
            continue;
        };
        let point = match own.get(&id) {
            Some(point) => *point,
            None => box_centre(element),
        };
        if let Some(point) = point {
            let point = point.map(|value| InstanceField::Float { value, size: 8 });
            element
                .fields
                .push((ROOM_POINT_FIELD.into(), InstanceField::Vector(point.into())));
            element
                .fields
                .push((ROOM_ON_LEVEL_FIELD.into(), InstanceField::Bool(on_level)));
        }
    }
}
