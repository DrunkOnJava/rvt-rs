//! Which curtain mullions Revit's export draws as an extrusion of their
//! section along their length (#1016, RE-243).
//!
//! A curtain mullion's `Qto_MemberBaseQuantities.NetVolume` is its solid's
//! volume. Revit's export draws a mullion as an extrusion of its section,
//! whose volume is that section's area times its length, except where the
//! mullion is curved or cut: on the BIM4LCA office as built every mullion it
//! writes as a mesh stands on a curved curtain wall (an `ArcWall` record) or
//! on one whose record holds an edited profile (an `ExtrusionGStep`). A
//! mullion's host is the `m_hostId` and its type the `m_masterSymbolId` its
//! native record names; a type whose `SysMullionFamSym.m_profileId` is set
//! draws a profile family's section rather than its own. A type's record
//! holds one section object whose class names its shape (RE-246), the same
//! in every language: [`BOX_SECTION_CLASSES`] are those whose section is a
//! full rectangle, which the mullion's box gives. The mullions of one curtain
//! wall are those that name it as their host (`m_hostId`), which
//! [`mullion_hosts`] returns with the plain ones (`NetSurfaceArea` groups
//! them by it, RE-268).

use crate::native_json::{agree, identifier_i64, identifier_u64};
use crate::{RevitFile, native_document};
use std::collections::{BTreeMap, BTreeSet};

/// The section classes of a rectangular mullion type and a quad corner
/// mullion type's square (RE-246); the others are `SysCircMullionProfile`,
/// `SysLMullionProfile`, `SysVMullionProfile`, `SysTrapMullionProfile` and,
/// for a profile family's section, `SysCustMullionProfile`.
pub const BOX_SECTION_CLASSES: [&str; 2] = ["SysRectMullionProfile", "SysQuadMullionProfile"];

/// The older releases this reader is measured on (#1158).
///
/// The plain-host classification was measured on the architectural samples
/// of these releases: every mullion naming a host and a type is linked, and
/// the host, type and section fields of those samples are read in both
/// ElementId shapes. The releases outside this list and the default range
/// remain unmeasured and are refused.
pub const MEASURED_OLD_RELEASES: [u32; 2] = [2019, 2020];

/// The releases the default measurement covers (Revit 2024 to 2027's
/// shape); its range is named explicitly so a refusal says which releases
/// were measured.
const MEASURED_DEFAULT_RELEASES: std::ops::RangeInclusive<u32> = 2023..=2027;

/// The first id `field` of any of `graph`'s objects names, where positive.
fn linked(graph: &crate::native_parameters::ObjectGraph, field: &str) -> Option<u64> {
    graph
        .objects
        .iter()
        .find_map(|object| object.fields.get(field).and_then(identifier_u64))
}

/// The curtain wall each mullion's native record names, and the mullions
/// among them that stand on plain hosts.
#[derive(Debug, Clone, Default)]
pub struct MullionHosts {
    /// A mullion's host: the `m_hostId` of its native record, where every
    /// copy of the record agrees on it and on its type.
    pub host: BTreeMap<u64, u64>,
    /// A mullion's type: the `m_masterSymbolId` of its native record, read
    /// with its host (RE-403).
    pub kind: BTreeMap<u64, u64>,
    /// The mullions whose host, the curtain wall their native
    /// record names, is a straight wall (`SWall`) whose record holds neither an
    /// `ArcWall` nor an `ExtrusionGStep`, and whose type's record
    /// (`SysMullionFamSym`) sets no profile and holds a
    /// [`BOX_SECTION_CLASSES`] section.
    pub plain: BTreeSet<u64>,
}

/// The hosts of `mullions`, and those that stand on plain hosts, read in one
/// pass. A mullion, host or type whose copies disagree is left out.
pub fn mullion_hosts(rf: &mut RevitFile, mullions: &BTreeSet<u64>) -> anyhow::Result<MullionHosts> {
    if mullions.is_empty() {
        return Ok(MullionHosts::default());
    }
    let release = rf.layout_release()?;
    // Revit 2019, 2020 and 2023 save an ElementId's value as a 4-byte
    // `m_id`; 2024 to 2027 save it as `m_id64`. `identifier_u64` reads
    // either shape. Admit the older releases one at a time, only where
    // this reader was measured; the remaining default keeps 2023 to 2027.
    let releases = if MEASURED_OLD_RELEASES.contains(&release) {
        release..=release
    } else {
        MEASURED_DEFAULT_RELEASES
    };
    let options = native_document::Options {
        selected_ids: mullions.clone(),
        selected_classes: ["SWall", "ArcWall", "SysMullionFamSym"]
            .map(String::from)
            .into_iter()
            .collect(),
        releases,
        ..native_document::Options::default()
    };
    let mut links: BTreeMap<u64, Option<(u64, u64)>> = BTreeMap::new();
    let mut plain: BTreeMap<u64, Option<bool>> = BTreeMap::new();
    native_document::extract_graphs(rf, &options, |record| {
        let (Some(class), Some(graph)) = (record.class_name.as_deref(), record.graph.as_ref())
        else {
            return Ok(());
        };
        let id = record.identity.element_id;
        match class {
            "SWall" | "ArcWall" => {
                let straight = class == "SWall"
                    && !graph.objects.iter().any(|object| {
                        matches!(object.class_name.as_str(), "ArcWall" | "ExtrusionGStep")
                    });
                agree(&mut plain, id, Some(straight));
            }
            "SysMullionFamSym" => {
                let own = graph
                    .objects
                    .iter()
                    .find(|object| object.class_name == "SysMullionFamSym")
                    .and_then(|object| object.fields.get("m_profileId").and_then(identifier_i64))
                    .map(|profile| profile < 0);
                let boxed = graph
                    .objects
                    .iter()
                    .any(|object| BOX_SECTION_CLASSES.contains(&object.class_name.as_str()));
                agree(&mut plain, id, own.map(|own| own && boxed));
            }
            _ => {}
        }
        if mullions.contains(&id) {
            let link = linked(graph, "m_hostId").zip(linked(graph, "m_masterSymbolId"));
            agree(&mut links, id, link);
        }
        Ok(())
    })?;
    let is_plain = |id: &u64| plain.get(id).copied().flatten() == Some(true);
    let mut out = MullionHosts::default();
    for (mullion, link) in links {
        let Some((host, mullion_type)) = link else {
            continue;
        };
        out.host.insert(mullion, host);
        out.kind.insert(mullion, mullion_type);
        if is_plain(&host) && is_plain(&mullion_type) {
            out.plain.insert(mullion);
        }
    }
    Ok(out)
}

/// The mullions of `mullions` that stand on plain hosts
/// ([`MullionHosts::plain`]).
pub fn mullions_on_plain_hosts(
    rf: &mut RevitFile,
    mullions: &BTreeSet<u64>,
) -> anyhow::Result<BTreeSet<u64>> {
    Ok(mullion_hosts(rf, mullions)?.plain)
}
