//! RE-551 OPEN: where the family instances stand that rvt-rs has in no room. Revit's export of a
//! contributor's Revit 2019 project has 67 of them in rooms: 42 parking spaces, 24 seats and a
//! pool (#2411).
//!
//! By class, of the instances that are in no room in rvt-rs, it counts those with their origin in
//! a room, those with the centre of their box in one, and for the others how far up or down the
//! centre has to go to be in one, in steps from 0.01 to 30 ft:
//!
//! - `<class> <n> origin in a room=<n> centre: in a room=<n> up <feet>=<n> .. in none=<n>`.
//!
//! These are counts only, with no names or ElementIds. With `--elements` it writes a JSON line for
//! each of them instead, and with ElementIds one for each of those, whether or not it's in a room:
//! the room rvt-rs has it in, the rooms around its origin, those around the centre of its box
//! after that step with the heights they lie between, the size of its box and the heights that
//! lies between, its origin from that centre, its family's room calculation point where it has
//! one, its Level with its elevation, its host with its class and Level, and its group. With
//! ElementIds it also has the box of what the element draws, and the rooms around its centre.
//!
//! With `--rooms` it writes a line for each room and MEP space whose solid isn't meshed: why,
//! whether it's read by its floors and ceilings with the widest gap closed for that, or why it
//! isn't, and whether its outline is, where that's needed. With
//! `--check` it asks both readings of each solid that has both about 1,000 points in its box,
//! and counts where they differ.
//!
//! With `--centres` it looks up each instance by five points: the centre of its record's box,
//! which is what rvt-rs does, the centres of the boxes of what it draws at a coarse, a medium and
//! a fine level of detail, and the centre of mass of the last. Where they aren't in the same
//! rooms it writes a line. Revit's export says which one is right.
//!
//! No line says where in the plan an element or a room is.
//!
//! ```text
//! cargo run --release -p rvt-probes --example probe_re551_elements_without_a_room -- model.rvt
//! cargo run --release -p rvt-probes --example probe_re551_elements_without_a_room -- model.rvt --rooms
//! cargo run --release -p rvt-probes --example probe_re551_elements_without_a_room -- model.rvt 4483841 4665192
//! ```

use std::collections::{BTreeMap, BTreeSet};

use rvt::RevitFile;
use rvt::research::element_record_plan_profiles::plan_profile_from_fields;
use rvt::research::graph_value::Fv;
use rvt::research::native_document::{NATIVE_RELEASES, Options, extract_graphs};
use rvt::research::native_instance_rooms::{
    RoomSolid, own_points, room_solids, solids_by_their_levels,
};
use rvt::research::native_saved_scene::{SavedElement, extract_at_detail};
use rvt::research::partition_level_records::recover_partition_levels;
use rvt::research::partition_schema_mvp::{
    ROOM_ID_FIELD, TYPE_ID_FIELD, element_record_bbox, recover_partition_schema_mvp,
};
use rvt::walker::{InstanceField, WalkerLimits};

/// How far the centre is moved, feet, the nearest first.
const STEPS: [f64; 18] = [
    0.01, 0.02, 0.05, 0.1, 0.2, 0.33, 0.5, 0.75, 1.0, 1.5, 2.0, 3.0, 4.0, 6.0, 8.0, 12.0, 20.0,
    30.0,
];

/// Where an element's own record has it.
#[derive(Default)]
struct Own {
    class: String,
    level: Option<u64>,
    host: Option<u64>,
    group: Option<u64>,
    origin: Option<[f64; 3]>,
}

/// What the centres of a class's instances have around them.
#[derive(Default)]
struct Counts {
    all: usize,
    /// How many have their origin in a room.
    origin: usize,
    /// How many are in a room after a step up or down, in hundredths of a foot.
    after: BTreeMap<i64, usize>,
    none: usize,
}

/// The id a saved identifier holds, on every release, where it's one of an element.
fn id_of(value: &Fv) -> Option<u64> {
    ["m_id", "m_id64"]
        .into_iter()
        .find_map(|key| value.get(key))
        .map_or_else(|| u64::try_from(value.as_i64()?).ok(), id_of)
        .filter(|id| *id > 0)
}

/// The records of `ids`, by ElementId.
fn own_places(rf: &mut RevitFile, ids: BTreeSet<u64>) -> anyhow::Result<BTreeMap<u64, Own>> {
    let mut found = BTreeMap::new();
    if ids.is_empty() {
        return Ok(found);
    }
    let options = Options {
        selected_ids: ids,
        graph_fields: Some(|_| {
            Some(&[
                "m_id",
                "m_assocLevelId",
                "m_hostId",
                "m_instOrigin",
                "m_groupId",
            ])
        }),
        releases: NATIVE_RELEASES,
        ..Options::default()
    };
    extract_graphs(rf, &options, |record| {
        let Some(graph) = &record.graph else {
            return Ok(());
        };
        let Some(first) = graph.objects.first() else {
            return Ok(());
        };
        let point = |value: &Fv| -> Option<[f64; 3]> {
            let [x, y, z] = value.as_array()? else {
                return None;
            };
            Some([x.as_f64()?, y.as_f64()?, z.as_f64()?])
        };
        let own = Own {
            class: first.class_name.clone(),
            level: first.fields.get("m_assocLevelId").and_then(id_of),
            host: first.fields.get("m_hostId").and_then(id_of),
            group: graph
                .objects
                .iter()
                .filter(|object| object.class_name.ends_with("GroupMembership"))
                .find_map(|object| id_of(object.fields.get("m_groupId")?)),
            origin: first.fields.get("m_instOrigin").and_then(point),
        };
        found.insert(record.identity.element_id, own);
        Ok(())
    })?;
    Ok(found)
}

/// The rooms, or else the MEP spaces, that hold `point`.
fn around(solids: &[(bool, RoomSolid)], point: [f64; 3]) -> Vec<u32> {
    let held = |of_rooms: bool| -> Vec<u32> {
        solids
            .iter()
            .filter(|(room, solid)| {
                *room == of_rooms && solid.box_holds(point) && solid.holds(point)
            })
            .map(|(_, solid)| solid.id)
            .collect()
    };
    let rooms = held(true);
    if rooms.is_empty() { held(false) } else { rooms }
}

/// The saved graphics of `ids` at a level of detail, 3 the finest, by ElementId.
fn drawn(
    rf: &mut RevitFile,
    ids: BTreeSet<u64>,
    detail: i64,
) -> anyhow::Result<BTreeMap<u64, SavedElement>> {
    if ids.is_empty() {
        return Ok(BTreeMap::new());
    }
    let options = Options {
        selected_ids: ids,
        releases: NATIVE_RELEASES,
        max_graph_values: 50_000_000,
        max_graph_objects: 1_000_000,
        ..Options::default()
    };
    let scene = extract_at_detail(rf, &options, detail)?;
    Ok(scene
        .elements
        .into_iter()
        .map(|element| (element.identity.element_id, element))
        .collect())
}

/// The box around what `element` draws: its lowest and its highest corner.
fn drawn_box(element: &SavedElement) -> Option<[[f64; 3]; 2]> {
    let corners = element
        .meshes
        .primitives
        .iter()
        .flat_map(|face| &face.vertices);
    corners.fold(None, |around, corner| {
        let [low, high] = around.unwrap_or([*corner; 2]);
        Some([
            [0, 1, 2].map(|axis| corner[axis].min(low[axis])),
            [0, 1, 2].map(|axis| corner[axis].max(high[axis])),
        ])
    })
}

/// The classes whose instances rvt-rs looks up by a point.
const BY_POINT: [&str; 13] = [
    "Casework",
    "DuctFitting",
    "ElectricalEquipment",
    "Entourage",
    "Furniture",
    "FurnitureSystem",
    "GenericModel",
    "MechanicalEquipment",
    "Parking",
    "PipeFitting",
    "PlumbingFixture",
    "Site",
    "SpecialtyEquipment",
];

/// The centre of mass of what `element` draws. `None` where it has none: no volume, or a surface
/// so open that the centre comes out outside its box.
fn centre_of_mass(element: &SavedElement) -> Option<[f64; 3]> {
    let [low, high] = drawn_box(element)?;
    let (mut volume, mut sums) = (0.0, [0.0; 3]);
    for face in &element.meshes.primitives {
        for corners in &face.triangles {
            // From the box's corner, to keep the numbers small.
            let [a, b, c] = corners.map(|at| {
                let corner = face.vertices[at as usize];
                [0, 1, 2].map(|axis| corner[axis] - low[axis])
            });
            let part = a[0] * (b[1] * c[2] - b[2] * c[1])
                + a[1] * (b[2] * c[0] - b[0] * c[2])
                + a[2] * (b[0] * c[1] - b[1] * c[0]);
            volume += part;
            for axis in 0..3 {
                sums[axis] += part * (a[axis] + b[axis] + c[axis]) / 4.0;
            }
        }
    }
    let at = [0, 1, 2].map(|axis| low[axis] + sums[axis] / volume);
    let inside = (0..3).all(|axis| (low[axis]..=high[axis]).contains(&at[axis]));
    (volume.abs() > 1e-6 && inside).then_some(at)
}

/// A line for each instance whose five centres aren't in the same rooms.
fn print_centres(
    rf: &mut RevitFile,
    products: &[rvt::walker::DecodedElement],
    solids: &[(bool, RoomSolid)],
) -> anyhow::Result<()> {
    let listed: BTreeMap<u64, &rvt::walker::DecodedElement> = products
        .iter()
        .filter(|element| BY_POINT.contains(&element.class.as_str()))
        .filter_map(|element| Some((u64::from(element.id?), element)))
        .collect();
    let own = own_places(rf, listed.keys().copied().collect())?;
    let instances: BTreeSet<u64> = own
        .iter()
        .filter(|(_, own)| own.class == "FamilyInstance")
        .map(|(id, _)| *id)
        .collect();
    let levels = [(1, "coarse"), (2, "medium"), (3, "fine")];
    let mut graphics = Vec::new();
    for (level, _) in levels {
        graphics.push(drawn(rf, instances.clone(), level)?);
    }
    let (mut with_body, mut alike) = (0, 0);
    let mut lines = Vec::new();
    for id in &instances {
        let Some((element, bounds)) = listed
            .get(id)
            .and_then(|element| Some((element, element_record_bbox(element)?)))
        else {
            continue;
        };
        let middle = |low: [f64; 3], high: [f64; 3]| {
            let at = [0, 1, 2].map(|axis| (low[axis] + high[axis]) / 2.0);
            (at[2], around(solids, at))
        };
        let [a, b, c, d, e, f] = bounds;
        let boxed = middle([a, b, c], [d, e, f]);
        let mut drawn: Vec<Option<(f64, Vec<u32>)>> = graphics
            .iter()
            .map(|level| {
                let [low, high] = level.get(id).and_then(drawn_box)?;
                Some(middle(low, high))
            })
            .collect();
        if drawn.iter().all(Option::is_none) {
            continue;
        }
        let mass = graphics
            .last()
            .and_then(|fine| centre_of_mass(fine.get(id)?));
        drawn.push(mass.map(|at| (at[2], around(solids, at))));
        with_body += 1;
        // One that isn't there is a difference too.
        if drawn
            .iter()
            .all(|at| at.as_ref().is_some_and(|(_, rooms)| *rooms == boxed.1))
        {
            alike += 1;
            continue;
        }
        let room = element.fields.iter().find_map(|(name, value)| match value {
            InstanceField::ElementId { id, .. } if name == ROOM_ID_FIELD => Some(*id),
            _ => None,
        });
        let shown = |(height, rooms): &(f64, Vec<u32>)| serde_json::json!({"height": height, "rooms": rooms});
        let mut line = serde_json::json!({
            "id": id, "class": element.class, "room": room, "heights": [bounds[2], bounds[5]],
            "box": shown(&boxed),
        });
        let names = levels.iter().map(|(_, name)| *name).chain(["mass"]);
        for (name, at) in names.zip(&drawn) {
            line[name] = serde_json::json!(at.as_ref().map(shown));
        }
        lines.push(line);
    }
    println!(
        "instances {} with a body {with_body} in the same rooms by all five {alike} others {}",
        instances.len(),
        lines.len()
    );
    for line in lines {
        println!("{line}");
    }
    Ok(())
}

/// How the two readings of `meshed` agree on points spread over its box: how many points, on how
/// many they differ, and on how many of those also a hundredth of a foot to every side.
fn compared(meshed: &RoomSolid, levels: &RoomSolid) -> [usize; 3] {
    let (low, high) = meshed.extents();
    let differ = |point: [f64; 3]| meshed.holds(point) != levels.holds(point);
    let mut counts = [0; 3];
    // The multiples of these three numbers spread evenly over a box.
    let spread = [0.819_172_513, 0.671_043_606, 0.549_700_477];
    for n in 1..=1000u32 {
        let point = [0, 1, 2].map(|axis| {
            let share = (f64::from(n) * spread[axis]).fract();
            low[axis] + share * (high[axis] - low[axis])
        });
        counts[0] += 1;
        if differ(point) {
            counts[1] += 1;
            let beside = (0..6).map(|side| {
                let mut moved = point;
                moved[side / 2] += if side % 2 == 0 { 0.01 } else { -0.01 };
                moved
            });
            counts[2] += usize::from(beside.into_iter().all(differ));
        }
    }
    counts
}

/// A line for each of `rooms`, by ElementId with whether it's a room and its record's heights,
/// whose solid isn't meshed: why, how else it's read, and whether its outline is.
fn print_unread_rooms(
    rf: &mut RevitFile,
    rooms: &BTreeMap<u32, (bool, Option<[f64; 2]>)>,
    outlined: &BTreeSet<u32>,
) -> anyhow::Result<()> {
    let ids: BTreeSet<u64> = rooms.keys().copied().map(u64::from).collect();
    let levels = solids_by_their_levels(rf, &ids)?;
    let saved = drawn(rf, ids, 3)?;
    for (id, (is_room, heights)) in rooms {
        let element = saved.get(&u64::from(*id));
        let mut why: BTreeMap<&str, usize> = BTreeMap::new();
        for reason in element
            .iter()
            .flat_map(|element| &element.meshes.diagnostics)
        {
            *why.entry(reason.as_str()).or_default() += 1;
        }
        println!(
            "{}",
            serde_json::json!({
                "id": id, "room": is_room, "outline": outlined.contains(id), "heights": heights,
                "graphics": element.map(|element| element.status.as_str()), "why": why,
                "faces": element.map(|element| element.meshes.primitives.len()),
                "faces without an edge": element.map(|element| element.meshes.unbounded_faces),
                "by its floors": levels.get(&u64::from(*id)).map(|read| match read {
                    Ok(_) => "read",
                    Err(why) => why.as_str(),
                }),
                "widest gap closed": levels
                    .get(&u64::from(*id))
                    .and_then(|read| read.as_ref().ok()?.gap_feet),
            })
        );
    }
    Ok(())
}

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let Some(path) = args.next() else {
        anyhow::bail!(
            "usage: probe_re551_elements_without_a_room MODEL.rvt [--elements | --rooms | --check | --centres | ElementId ..]"
        );
    };
    let rest: Vec<String> = args.collect();
    let list_all = rest.iter().any(|arg| arg == "--elements");
    let asked: BTreeSet<u64> = rest.iter().filter_map(|arg| arg.parse().ok()).collect();
    let mut rf = RevitFile::open(&path)?;
    let release = rf.basic_file_info()?.version;
    let decoded = recover_partition_schema_mvp(&mut rf, release, WalkerLimits::default())?;
    let levels: BTreeMap<u64, f64> = recover_partition_levels(&mut rf, release)?
        .iter()
        .map(|level| (u64::from(level.element_id), level.elevation_feet))
        .collect();
    let is_room: BTreeMap<u32, bool> = decoded
        .rooms
        .iter()
        .filter(|room| matches!(room.class.as_str(), "Room" | "Space"))
        .filter_map(|room| Some((room.id?, room.class == "Room")))
        .collect();
    let mut solids = room_solids(&mut rf, &is_room.keys().copied().map(u64::from).collect())?;
    let saved: BTreeSet<u32> = solids.iter().map(|solid| solid.id).collect();
    let meshed: BTreeSet<u32> = solids
        .iter()
        .filter(|solid| solid.is_meshed())
        .map(|solid| solid.id)
        .collect();
    if rest.iter().any(|arg| arg == "--check") {
        let levels =
            solids_by_their_levels(&mut rf, &meshed.iter().copied().map(u64::from).collect())?;
        let (mut both, mut points) = (0, [0; 3]);
        let mut unread: BTreeMap<&str, usize> = BTreeMap::new();
        for solid in solids.iter().filter(|solid| solid.is_meshed()) {
            match levels.get(&u64::from(solid.id)) {
                Some(Ok(by_levels)) => {
                    both += 1;
                    let counts = compared(solid, by_levels);
                    points = [0, 1, 2].map(|n| points[n] + counts[n]);
                }
                Some(Err(why)) => *unread.entry(why).or_default() += 1,
                None => *unread.entry("no record").or_default() += 1,
            }
        }
        println!(
            "meshed {} also by their floors {both} points {} differ {} and beside too {} unread {unread:?}",
            meshed.len(),
            points[0],
            points[1],
            points[2]
        );
        return Ok(());
    }
    for room in &decoded.rooms {
        let id = room
            .id
            .filter(|id| is_room.contains_key(id) && !saved.contains(id));
        if let (Some(id), Some(outline), Some([_, _, low, _, _, high])) = (
            id,
            plan_profile_from_fields(&room.fields),
            element_record_bbox(room),
        ) {
            solids.extend(RoomSolid::prism(id, false, outline, [low, high]));
        }
    }
    let outlined: BTreeSet<u32> = solids.iter().map(|solid| solid.id).collect();
    let outlined: BTreeSet<u32> = outlined.difference(&saved).copied().collect();
    println!(
        "rooms and spaces {} with a solid {} of them by its floors {} by their outline {} with neither {}",
        is_room.len(),
        saved.len(),
        saved.len() - meshed.len(),
        outlined.len(),
        is_room.len() - saved.len() - outlined.len()
    );
    let heights: BTreeMap<u32, [f64; 2]> = decoded
        .rooms
        .iter()
        .filter_map(|room| {
            let [_, _, low, _, _, high] = element_record_bbox(room)?;
            Some((room.id?, [low, high]))
        })
        .collect();
    if rest.iter().any(|arg| arg == "--rooms") {
        let unread = is_room
            .iter()
            .filter(|(id, _)| !meshed.contains(id))
            .map(|(id, room)| (*id, (*room, heights.get(id).copied())))
            .collect();
        return print_unread_rooms(&mut rf, &unread, &outlined);
    }
    let solids: Vec<(bool, RoomSolid)> = solids
        .into_iter()
        .map(|solid| (is_room.get(&solid.id) == Some(&true), solid))
        .collect();
    if rest.iter().any(|arg| arg == "--centres") {
        return print_centres(&mut rf, &decoded.products, &solids);
    }
    let elements: Vec<_> = decoded
        .products
        .iter()
        .filter_map(|element| {
            let room = element.fields.iter().find_map(|(name, value)| match value {
                InstanceField::ElementId { id, .. } if name == ROOM_ID_FIELD => Some(*id),
                _ => None,
            });
            let id = u64::from(element.id?);
            let wanted = asked.contains(&id) || (asked.is_empty() && room.is_none());
            let bounds = element_record_bbox(element).filter(|_| wanted)?;
            Some((id, element.class.as_str(), room, bounds))
        })
        .collect();
    let types: BTreeMap<u64, u64> = decoded
        .products
        .iter()
        .filter_map(|element| {
            let of_type = element
                .fields
                .iter()
                .find_map(|(name, value)| match value {
                    InstanceField::ElementId { id, .. } if name == TYPE_ID_FIELD => Some(*id),
                    _ => None,
                })?;
            Some((u64::from(element.id?), u64::from(of_type)))
        })
        .filter(|(id, _)| list_all || asked.contains(id))
        .collect();
    let family_points = own_points(&mut rf, &types)?;
    let graphics = drawn(&mut rf, asked.clone(), 3)?;
    let own = own_places(&mut rf, elements.iter().map(|(id, ..)| *id).collect())?;
    let hosts = own_places(&mut rf, own.values().filter_map(|own| own.host).collect())?;
    let mut classes: BTreeMap<&str, Counts> = BTreeMap::new();
    for (id, class, room, bounds) in elements {
        let Some(own) = own.get(&id) else {
            continue;
        };
        if own.class != "FamilyInstance" && asked.is_empty() {
            continue;
        }
        let [x, y, z] = [0, 1, 2].map(|axis| (bounds[axis] + bounds[axis + 3]) / 2.0);
        let moved = [0.0]
            .into_iter()
            .chain(STEPS.into_iter().flat_map(|step| [step, -step]))
            .find_map(|step| {
                let rooms = around(&solids, [x, y, z + step]);
                (!rooms.is_empty()).then_some((step, rooms))
            });
        let at_origin = own.origin.map(|origin| around(&solids, origin));
        let of_class = classes.entry(class).or_default();
        of_class.all += 1;
        of_class.origin += usize::from(at_origin.as_ref().is_some_and(|rooms| !rooms.is_empty()));
        match &moved {
            Some((step, _)) => {
                let step = (step * 100.0).round() as i64;
                *of_class.after.entry(step).or_default() += 1;
            }
            None => of_class.none += 1,
        }
        if list_all || !asked.is_empty() {
            let level = |level: Option<u64>| {
                level.map(|id| serde_json::json!({"id": id, "elevation": levels.get(&id)}))
            };
            let host = own.host.map(|id| {
                let host = hosts.get(&id);
                serde_json::json!({
                    "id": id,
                    "class": host.map(|host| host.class.as_str()),
                    "level": level(host.and_then(|host| host.level)),
                })
            });
            let size = [0, 1, 2].map(|axis| bounds[axis + 3] - bounds[axis]);
            let from_centre = own.origin.map(|at| [at[0] - x, at[1] - y, at[2] - z]);
            let (step, rooms) = moved.unzip();
            let of_rooms: Vec<_> = rooms
                .iter()
                .flatten()
                .map(|room| heights.get(room))
                .collect();
            let from = |at: [f64; 3]| [at[0] - x, at[1] - y, at[2] - z];
            let family_point = family_points.get(&id).map(|point| {
                serde_json::json!({
                    "from the centre": point.map(from),
                    "rooms": point.map(|point| around(&solids, point)),
                })
            });
            let draws = graphics.get(&id).and_then(drawn_box).map(|[low, high]| {
                let centre = [0, 1, 2].map(|axis| (low[axis] + high[axis]) / 2.0);
                let size = [0, 1, 2].map(|axis| high[axis] - low[axis]);
                serde_json::json!({
                    "size": size,
                    "heights": [low[2], high[2]],
                    "centre from the box's": from(centre),
                    "rooms": around(&solids, centre),
                })
            });
            println!(
                "{}",
                serde_json::json!({
                    "id": id, "class": class, "room": room, "rooms at its origin": at_origin,
                    "step": step, "rooms": rooms, "heights of the rooms": of_rooms,
                    "family's room point": family_point, "draws": draws,
                    "size": size,
                    "heights": [bounds[2], bounds[5]],
                    "origin from the centre": from_centre,
                    "level": level(own.level), "host": host, "group": own.group,
                })
            );
        }
    }
    if !list_all && asked.is_empty() {
        for (class, counts) in classes {
            let Counts {
                all,
                origin,
                after,
                none,
            } = counts;
            let mut line = format!("{class} {all} origin in a room={origin} centre:");
            for (step, count) in after {
                line += &match step {
                    0 => format!(" in a room={count}"),
                    up if up > 0 => format!(" up {}={count}", up as f64 / 100.0),
                    down => format!(" down {}={count}", -down as f64 / 100.0),
                };
            }
            println!("{line} in none={none}");
        }
    }
    Ok(())
}
