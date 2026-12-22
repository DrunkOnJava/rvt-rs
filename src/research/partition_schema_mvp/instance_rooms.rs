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

/// The centre of the bottom of the element's record box, and its height.
fn record_box(element: &DecodedElement) -> Option<([f64; 3], f64)> {
    let read = |wanted: &str| {
        element.fields.iter().find_map(|(name, value)| match value {
            InstanceField::Float { value, .. } if name == wanted => Some(*value),
            _ => None,
        })
    };
    Some((
        [
            read("m_locationX")?,
            read("m_locationY")?,
            read("m_locationZ")?,
        ],
        read("m_bboxHeight")?,
    ))
}

/// The most triangles the rooms' solids are tested with in all, elements times rooms times
/// triangles: a crafted file can stack every room around every element.
const ROOM_WORK_BUDGET: usize = 1_000_000_000;

/// Give each family instance the room its own record stores, or its MEP space, or, for the
/// classes of [`ROOM_BY_POINT`], the one of `rooms` around its family's room calculation
/// point or the centre of its box ([`crate::native_instance_rooms`], RE-551). A room whose
/// saved solid isn't read is its outline up to its height, where its solids are even. Where
/// an element is in a room and in a space it's the room, as in Revit's exports, and none
/// where it's in two rooms.
pub(super) fn attach_instance_rooms(
    rf: &mut RevitFile,
    rooms: &[DecodedElement],
    products: &mut [DecodedElement],
) {
    use crate::native_instance_rooms::{RoomSolid, own_points, room_solids, stored_rooms};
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
    let Ok(mut found) = stored_rooms(rf, &ids) else {
        return;
    };
    // The others that are looked up, with their family types.
    let by_point: BTreeMap<&str, bool> = ROOM_BY_POINT.into_iter().collect();
    let mut looked_up: Vec<(u64, bool, Option<u32>, [f64; 3])> = Vec::new();
    let mut types: BTreeMap<u64, u64> = BTreeMap::new();
    for element in products.iter() {
        let Some(id) = element.id.map(u64::from) else {
            continue;
        };
        if !ids.contains(&id) || found.contains_key(&id) {
            continue;
        }
        let on_level = by_point.get(element.class.as_str());
        let (Some(on_level), Some(([x, y, z], height))) = (on_level, record_box(element)) else {
            continue;
        };
        let centre = [x, y, z + height / 2.0];
        looked_up.push((id, *on_level, super::levels::record_level(element), centre));
        types.extend(element.fields.iter().find_map(|(name, value)| match value {
            InstanceField::ElementId { id: of, .. } if name == TYPE_ID_FIELD => {
                Some((id, u64::from(*of)))
            }
            _ => None,
        }));
    }
    if !looked_up.is_empty() {
        let spaces: BTreeMap<u64, (bool, Option<u32>)> = rooms
            .iter()
            .filter(|room| matches!(room.class.as_str(), "Room" | "Space"))
            .filter_map(|room| {
                let level = super::levels::record_level(room);
                Some((u64::from(room.id?), (room.class == "Room", level)))
            })
            .collect();
        let (Ok(own), Ok(mut solids)) = (
            own_points(rf, &types),
            room_solids(rf, &spaces.keys().copied().collect()),
        ) else {
            return;
        };
        let read: BTreeSet<u64> = solids.iter().map(|solid| solid.id).collect();
        let uneven = rf.uneven_rooms().unwrap_or_default();
        for room in rooms {
            let id = room.id.filter(|id| {
                spaces.contains_key(&u64::from(*id))
                    && !read.contains(&u64::from(*id))
                    && !uneven.contains(id)
            });
            let outline =
                crate::element_record_plan_profiles::plan_profile_from_fields(&room.fields);
            if let (Some(id), Some(outline), Some(([.., bottom], height))) =
                (id, outline, record_box(room))
            {
                solids.extend(RoomSolid::prism(
                    id.into(),
                    outline,
                    bottom,
                    bottom + height,
                ));
            }
        }
        let mut work = 0usize;
        for (id, on_level, level, centre) in looked_up {
            let point = match own.get(&id) {
                Some(Some(point)) => *point,
                // Its family's point isn't read.
                Some(None) => continue,
                None => centre,
            };
            let mut around: [Vec<u64>; 2] = Default::default();
            for solid in solids.iter().filter(|solid| solid.box_holds(point)) {
                let Some((is_room, its_level)) = spaces.get(&solid.id) else {
                    continue;
                };
                if on_level && (level.is_none() || *its_level != level) {
                    continue;
                }
                work = work.saturating_add(solid.work());
                if work > ROOM_WORK_BUDGET {
                    crate::budget::stopped("space_containment");
                    return;
                }
                if solid.holds(point) {
                    around[usize::from(!is_room)].push(solid.id);
                }
            }
            let room = around.iter().find(|around| !around.is_empty());
            if let Some([room]) = room.map(Vec::as_slice) {
                found.extend(u32::try_from(*room).ok().map(|room| (id, room)));
            }
        }
    }
    for element in products {
        let room = element.id.and_then(|id| found.get(&u64::from(id)));
        if let Some(room) = room {
            element.fields.push((
                ROOM_ID_FIELD.into(),
                InstanceField::ElementId { tag: 0, id: *room },
            ));
        }
    }
}
