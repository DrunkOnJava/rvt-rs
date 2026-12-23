//! Which room each family instance is in, for the export (RE-551).

use super::*;

/// The classes whose instances are looked up by a point where their record stores no room,
/// and whether only among the rooms on their own Level. Of the others one that stores none is
/// in none: a light or an air terminal, and a conduit fitting, which stores none either way.
/// A plant isn't looked up either, since no export at hand has one in a room. Mechanical
/// equipment stores its room in an MEP model; the 151 solar collectors of an architectural one
/// from Revit 2019 store none, and Revit's export has each in the room around it (#2411).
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

/// A duct or pipe fitting less than this far over a floor laid on its room's Level, feet, is in
/// no room. In such rooms of Autodesk's MEP samples, Revit's exports have the four fittings up to
/// 0.29 ft over the floor in none, and the next one, 2.02 ft over it, in the room (RE-551).
const FITTING_OVER_FLOOR_FEET: f64 = 2.0;

/// An element whose room is looked up.
struct LookedUp {
    id: u64,
    /// Its family type.
    of_type: Option<u64>,
    level: Option<u32>,
    /// Whether its room has to be on its Level.
    on_level: bool,
    /// Whether it's a duct or a pipe fitting.
    fitting: bool,
    /// The centre of its box.
    centre: [f64; 3],
}

/// The most triangles the rooms' solids are tested with in all, elements times rooms times
/// triangles: a crafted file can stack every room around every element.
const ROOM_WORK_BUDGET: usize = 1_000_000_000;

/// The room of `rooms`, or else the MEP space, around each of `elements`: around its family's
/// room calculation point where its family carries one, else around the centre of its box. A
/// room whose saved solid isn't read is its outline up to its height. Where its solid isn't
/// even that holds only what stands on its Level and isn't a fitting, which may run above its
/// ceiling. An element in two rooms has none, and neither has a fitting just over a floor laid
/// in its room ([`FITTING_OVER_FLOOR_FEET`]).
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
    'elements: for element in elements {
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
            let held = match (element.on_level, solid.uneven) {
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
                if element.fitting
                    && solid.is_just_over_a_laid_floor(point, FITTING_OVER_FLOOR_FEET)
                {
                    continue 'elements;
                }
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
/// The same read gives the Level each of `unplaced` is on by its own record, or that it's on
/// none, for [`place_on_storeys`].
pub(super) fn attach_instance_rooms(
    rf: &mut RevitFile,
    rooms: &[DecodedElement],
    products: &mut [DecodedElement],
    unplaced: BTreeSet<u32>,
) -> BTreeMap<u32, Option<u32>> {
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
    wanted.extend(unplaced.iter().copied().map(u64::from));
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
            let ([x, y, z], height) = record_box(element)?;
            (ids.contains(&id) && !found.contains_key(&id)).then(|| LookedUp {
                id,
                of_type: element.fields.iter().find_map(|(name, value)| match value {
                    InstanceField::ElementId { id, .. } if name == TYPE_ID_FIELD => {
                        Some(u64::from(*id))
                    }
                    _ => None,
                }),
                level: record_level(element),
                on_level,
                fitting: element.class.ends_with("Fitting"),
                centre: [x, y, z + height / 2.0],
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
    unplaced
        .into_iter()
        .filter_map(|id| Some((id, places.get(&u64::from(id))?.level)))
        .collect()
}
