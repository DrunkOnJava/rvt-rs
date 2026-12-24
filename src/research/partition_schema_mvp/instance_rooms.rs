//! Which room each family instance is in, for the export (RE-551).

use super::*;

/// The classes whose instances are looked up by a point where their record stores no room,
/// and whether only among those on their own Level where a room is no more than its outline:
/// one of the storey above can stand in that where the room's solid ends lower. Of the others
/// one that stores none is in none: a conduit fitting, which Revit's exports have in none
/// whatever is around it, and a light, an air terminal or a plant, since no export at hand has
/// one that stores none in a room. Mechanical equipment stores its room in an MEP model; the
/// 151 solar collectors of an architectural one from Revit 2019 store none, and Revit's export
/// has each in the room around it (#2411).
const ROOM_BY_POINT: [(&str, bool); 13] = [
    ("Casework", false),
    ("DuctFitting", true),
    ("ElectricalEquipment", false),
    ("Entourage", false),
    ("Furniture", false),
    ("FurnitureSystem", false),
    ("GenericModel", false),
    ("MechanicalEquipment", false),
    ("Parking", false),
    ("PipeFitting", true),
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

/// How far the centre of an instance's box is moved towards the elevation of its associated
/// Level when its room is looked up, feet: Revit's test point for a family instance that
/// takes no host, stores no room and has no room calculation point (RE-551, #2411). Revit has
/// another point for one on a wall, a floor, a ceiling or a work plane; this one is taken for
/// those as well, since the host isn't read here. It says why a fitting a quarter of a foot
/// over a floor laid above its Level is in no room.
pub const LEVEL_PULL_FEET: f64 = 0.5;

/// The centre of an instance's box for the room lookup: moved by at most [`LEVEL_PULL_FEET`]
/// towards `level_elevation`, the elevation of its associated Level. The centre stands still
/// when that elevation is unknown or already at it.
///
/// Revit reports the room of an instance with no room calculation point at the centre of the
/// box of its own geometry moved this way. A family instance with a room calculation point is
/// looked up at that point instead, and never here.
pub fn room_lookup_centre(centre: [f64; 3], level_elevation: Option<f64>) -> [f64; 3] {
    let Some(elevation) = level_elevation else {
        return centre;
    };
    let delta = elevation - centre[2];
    if !delta.is_finite() || delta.abs() <= 1e-9 {
        return centre;
    }
    let mut moved = centre;
    moved[2] += delta.signum() * LEVEL_PULL_FEET.min(delta.abs());
    moved
}

/// An element whose room is looked up.
struct LookedUp {
    id: u64,
    /// Its family type.
    of_type: Option<u64>,
    level: Option<u32>,
    /// Whether a room that's no more than its outline has to be on its Level.
    on_level: bool,
    /// The centre of its box, moved towards the elevation of its associated Level
    /// ([`room_lookup_centre`]); the room lookup's point where its family stores no room
    /// calculation point that could be read.
    centre: [f64; 3],
}

/// The most triangles the rooms' solids are tested with in all, elements times rooms times
/// triangles: a crafted file can stack every room around every element.
const ROOM_WORK_BUDGET: usize = 1_000_000_000;

/// The room of `rooms`, or else the MEP space, around each of `elements`: around its family's
/// room calculation point where its family carries one, else around the centre of its box
/// moved up to half a foot towards the elevation of its associated Level (the point of
/// [`LookedUp::centre`]). A room whose saved solid isn't read is its outline up to its height,
/// and a fitting or a plumbing fixture is in that on its own Level alone. Where its solid isn't
/// even that holds only what stands on its Level and isn't a fitting, which may run above its
/// ceiling. An element in two rooms has none.
fn rooms_around(
    rf: &mut RevitFile,
    rooms: &[DecodedElement],
    elements: &[LookedUp],
) -> anyhow::Result<BTreeMap<u64, u32>> {
    use crate::native_instance_rooms::{RoomSolid, own_points, room_solids};
    let mut found = BTreeMap::new();
    if elements.is_empty() {
        return Ok(found);
    }
    // Whether each is a room, and its Level.
    let spaces: BTreeMap<u32, (bool, Option<u32>)> = rooms
        .iter()
        .filter(|room| matches!(room.class.as_str(), "Room" | "Space"))
        .filter_map(|room| {
            let level = record_level(room);
            Some((room.id?, (room.class == "Room", level)))
        })
        .collect();
    let mut solids = room_solids(rf, &spaces.keys().copied().map(u64::from).collect())?;
    let read: BTreeSet<u32> = solids.iter().map(|solid| solid.id).collect();
    let uneven = rf.uneven_rooms().unwrap_or_default();
    for room in rooms {
        let id = room
            .id
            .filter(|id| spaces.contains_key(id) && !read.contains(id));
        let outline = crate::element_record_plan_profiles::plan_profile_from_fields(&room.fields);
        if let (Some(id), Some(outline), Some(([.., bottom], height))) =
            (id, outline, record_box(room))
        {
            let ends = [bottom, bottom + height];
            solids.extend(RoomSolid::prism(id, uneven.contains(&id), outline, ends));
        }
    }
    let types = elements
        .iter()
        .filter_map(|element| Some((element.id, element.of_type?)))
        .collect();
    let own = own_points(rf, &types)?;
    let mut work = 0usize;
    for element in elements {
        let point = match own.get(&element.id) {
            Some(Some(point)) => *point,
            // Its family's point isn't read.
            Some(None) => continue,
            None => element.centre,
        };
        let mut around: [Vec<u32>; 2] = Default::default();
        for solid in solids.iter().filter(|solid| solid.box_holds(point)) {
            let Some((is_room, level)) = spaces.get(&solid.id) else {
                continue;
            };
            // On its own Level where its class or an uneven room asks for it, and never where
            // both do: a fitting may run above the ceiling that ends such a room.
            let held = match (element.on_level && solid.is_outline(), solid.uneven) {
                (false, false) => true,
                (true, true) => false,
                _ => element.level.is_some() && element.level == *level,
            };
            if !held {
                continue;
            }
            work = work.saturating_add(solid.work());
            if work > ROOM_WORK_BUDGET {
                crate::budget::stopped("space_containment");
                return Ok(BTreeMap::new());
            }
            if solid.holds(point) {
                around[usize::from(!is_room)].push(solid.id);
            }
        }
        if let Some([room]) = around
            .iter()
            .find(|around| !around.is_empty())
            .map(Vec::as_slice)
        {
            found.insert(element.id, *room);
        }
    }
    Ok(found)
}

/// Give each family instance the room its own record stores, or its MEP space, or, for the
/// classes of [`ROOM_BY_POINT`], the one around it ([`rooms_around`],
/// [`crate::native_instance_rooms`], RE-551). Where one is in a room and in a space it's the
/// room, as in Revit's exports.
///
/// The same read gives where each of these and of `others` is by its own record, for
/// [`place_on_storeys`].
pub(super) fn attach_instance_rooms(
    rf: &mut RevitFile,
    rooms: &[DecodedElement],
    products: &mut [DecodedElement],
    others: &BTreeSet<u32>,
    level_elevations: &BTreeMap<u32, f64>,
) -> BTreeMap<u32, crate::native_instance_rooms::StoredPlace> {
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
    let mut wanted = ids.clone();
    wanted.extend(others.iter().copied().map(u64::from));
    let Ok(places) = crate::native_instance_rooms::stored_places(rf, &wanted) else {
        return BTreeMap::new();
    };
    let mut found: BTreeMap<u64, u32> = places
        .iter()
        .filter(|(id, _)| ids.contains(id))
        .filter_map(|(id, place)| Some((*id, place.room?)))
        .collect();
    let by_point: BTreeMap<&str, bool> = ROOM_BY_POINT.into_iter().collect();
    let looked_up: Vec<LookedUp> = products
        .iter()
        .filter_map(|element| {
            let id = u64::from(element.id?);
            let on_level = *by_point.get(element.class.as_str())?;
            if !ids.contains(&id) || found.contains_key(&id) {
                return None;
            }
            let ([x, y, z], height) = record_box(element)?;
            let level = record_level(element);
            let elevation = level.and_then(|level| level_elevations.get(&level).copied());
            Some(LookedUp {
                id,
                of_type: element.fields.iter().find_map(|(name, value)| match value {
                    InstanceField::ElementId { id, .. } if name == TYPE_ID_FIELD => {
                        Some(u64::from(*id))
                    }
                    _ => None,
                }),
                level,
                on_level,
                centre: room_lookup_centre([x, y, z + height / 2.0], elevation),
            })
        })
        .collect();
    found.extend(rooms_around(rf, rooms, &looked_up).unwrap_or_default());
    for element in products {
        let room = element.id.and_then(|id| found.get(&u64::from(id)));
        if let Some(room) = room {
            element.fields.push((
                ROOM_ID_FIELD.into(),
                InstanceField::ElementId { tag: 0, id: *room },
            ));
        }
    }
    places
        .into_iter()
        .filter_map(|(id, place)| Some((u32::try_from(id).ok()?, place)))
        .collect()
}
