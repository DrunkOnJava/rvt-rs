//! #1158: on Revit 2015 to 2023 a beam whose saved mesh is cut back gets its
//! gross and net surface areas and volumes from that mesh, and no
//! `CrossSectionArea` or `OuterSurfaceArea` (RE-618).
//!
//! Comparing the Autodesk sample projects' older saves with their 2024 saves,
//! nine beams of `rst_basic_sample_project` had no base quantities before 2024.
//! Their saved bodies are cut back by a joined column, so the 2024 branch's
//! saved-mesh pass never selected them. The saved mesh is still a closed prism
//! and gives the same `GrossSurfaceArea`, `NetSurfaceArea`, `GrossVolume` and
//! `NetVolume` as the 2024 save.
//!
//! Revit 2020's own export writes `CrossSectionArea` and `OuterSurfaceArea`
//! for five cut beams (1417434 and 1417290, 1417323, 1417422, 1417436)
//! differently from its 2024 export, and nothing in the save tells those five
//! from the other cut beams. On the older saves both names are therefore left
//! out for every cut beam, all 171 that get base quantities here; the 2024
//! save keeps all six. `Length` is not changed: the five beams whose Length
//! differs from 2024 are a question of their own (RE-618).
//!
//! Runs against `RVT_SAMPLE_PROJECTS_DIR`, a folder holding the saved samples
//! (`tools/fetch-autodesk-samples.sh`). CI's pinned 2019 to 2023 sample set has
//! the 2019 save but not the 2024 one, so the 2024 anchor values are pinned in
//! `BASELINE` below; when the 2024 RVT is present it is exported and compared
//! live as well. Without `RVT_SAMPLE_PROJECTS_DIR` the test skips; a missing
//! 2019 save fails under `RVT_REQUIRE_CORPUS=1`, which CI sets.

use std::collections::BTreeMap;
use std::env;
use std::path::PathBuf;

use rvt::RevitFile;
use rvt::ifc::entities::{IfcEntity, PropertyValue};
use rvt::ifc::{ExportOptions, IfcModel, run_export};

/// The quantities 2024 writes that the four old-save quantities of RE-618 are.
const FOUR: [&str; 4] = [
    "GrossSurfaceArea",
    "NetSurfaceArea",
    "GrossVolume",
    "NetVolume",
];

/// The six base quantities of a beam in 2024.
const SIX: [&str; 6] = [
    "CrossSectionArea",
    "OuterSurfaceArea",
    "GrossSurfaceArea",
    "NetSurfaceArea",
    "GrossVolume",
    "NetVolume",
];

/// The two quantities RE-618 leaves out on the older saves of a cut beam.
const SECTION: [&str; 2] = ["CrossSectionArea", "OuterSurfaceArea"];

/// The five cut beams on which Revit 2020's export writes these two unlike its
/// 2024 export: the four saved-graphics beams that already had them, and
/// 1417434, one of the nine that had none.
const DISAGREEING: [&str; 5] = ["1417290", "1417323", "1417422", "1417436", "1417434"];

/// The beams that had none of the six quantities on the 2019 save.
const BEAMS: [&str; 9] = [
    "1175914", "1175953", "1176088", "1176129", "1196823", "1196827", "1196831", "1196835",
    "1417434",
];

/// The 2024 `rst_basic_sample_project` beams that carry all six quantities:
/// tag, `GrossSurfaceArea` == `NetSurfaceArea` (ft²) and `GrossVolume` ==
/// `NetVolume` (ft³) of their `Qto_BeamBaseQuantities`. Exported from the 2024
/// save; these are the values the older saves give for the four agreed names.
const BASELINE: [(&str, f64, f64); 171] = [
    ("1175807", 7.5724109781552835, 0.4827514940827528),
    ("1175809", 7.5724109781552915, 0.48275149408275436),
    ("1175811", 7.572410978155287, 0.48275149408275414),
    ("1175813", 7.572410978155288, 0.48275149408275375),
    ("1175815", 7.572410978155288, 0.48275149408275375),
    ("1175817", 7.572410978155286, 0.4827514940827535),
    ("1175819", 7.572410978155288, 0.4827514940827538),
    ("1175821", 7.572410978155288, 0.48275149408275375),
    ("1175823", 7.572410978155286, 0.48275149408275353),
    ("1175871", 15.6453437906876, 1.0124714949050881),
    ("1175873", 15.645343790687608, 1.012471494905091),
    ("1175875", 15.645343790687608, 1.012471494905091),
    ("1175877", 15.645343790687601, 1.0124714949050893),
    ("1175879", 15.645343790687601, 1.0124714949050897),
    ("1175881", 15.645343790687601, 1.0124714949050897),
    ("1175883", 15.645343790687601, 1.0124714949050897),
    ("1175885", 15.645343790687601, 1.0124714949050897),
    ("1175887", 15.645343790687601, 1.0124714949050897),
    ("1175914", 7.572410978155288, 0.48275149408275314),
    ("1175916", 7.5724109781552915, 0.4827514940827544),
    ("1175918", 7.5724109781552915, 0.4827514940827544),
    ("1175920", 7.5724109781552915, 0.4827514940827544),
    ("1175922", 7.572410978155289, 0.4827514940827537),
    ("1175953", 7.572410978155288, 0.48275149408275314),
    ("1175955", 7.572630990078742, 0.48276593056067113),
    ("1175957", 7.572630990078742, 0.4827659305606711),
    ("1175959", 7.572630990078742, 0.48276593056067113),
    ("1175961", 7.572630990078739, 0.48276593056067046),
    ("1176088", 7.572410978155287, 0.4827514940827531),
    ("1176090", 7.572410978155288, 0.4827514940827531),
    ("1176092", 7.5724109781552915, 0.4827514940827544),
    ("1176094", 7.5724109781552915, 0.4827514940827544),
    ("1176096", 7.57241097815529, 0.4827514940827538),
    ("1176129", 7.572410978155288, 0.48275149408275314),
    ("1176131", 7.572630990078781, 0.48276593056067263),
    ("1176133", 7.572630990078785, 0.48276593056067396),
    ("1176135", 7.572630990078785, 0.48276593056067396),
    ("1176137", 7.572630990078783, 0.48276593056067324),
    ("1176222", 15.6453437906876, 1.0124714949050881),
    ("1176224", 15.645343790687608, 1.012471494905091),
    ("1176226", 15.645343790687614, 1.0124714949050915),
    ("1176228", 15.64534379068761, 1.01247149490509),
    ("1176230", 15.64534379068761, 1.01247149490509),
    ("1176232", 15.64534379068761, 1.0124714949050901),
    ("1176234", 15.64534379068761, 1.0124714949050901),
    ("1176236", 15.645343790687601, 1.0124714949050893),
    ("1176238", 15.645343790687601, 1.0124714949050893),
    ("1176627", 15.64512377876418, 1.0124570584271735),
    ("1176629", 15.64512377876419, 1.0124570584271764),
    ("1176631", 15.64512377876419, 1.0124570584271764),
    ("1176633", 15.645123778764184, 1.0124570584271748),
    ("1176635", 15.645123778764184, 1.0124570584271748),
    ("1176637", 15.645123778764184, 1.0124570584271748),
    ("1176639", 15.645123778764184, 1.0124570584271748),
    ("1176641", 15.645123778764184, 1.0124570584271748),
    ("1176643", 15.645123778764184, 1.0124570584271748),
    ("1176698", 15.6453437906876, 1.0124714949050881),
    ("1176700", 15.645343790687608, 1.0124714949050906),
    ("1176702", 15.645343790687608, 1.0124714949050908),
    ("1176704", 15.645343790687601, 1.0124714949050897),
    ("1176706", 15.645343790687601, 1.0124714949050897),
    ("1176708", 15.645343790687601, 1.0124714949050897),
    ("1176710", 15.645343790687601, 1.0124714949050897),
    ("1176712", 15.645343790687601, 1.0124714949050897),
    ("1176714", 15.645343790687601, 1.0124714949050897),
    ("1176734", 7.5724109781552835, 0.4827514940827528),
    ("1176736", 7.572410978155292, 0.48275149408275536),
    ("1176738", 7.572410978155287, 0.48275149408275414),
    ("1176740", 7.572410978155287, 0.48275149408275414),
    ("1176742", 7.572410978155286, 0.48275149408275353),
    ("1176744", 7.572410978155286, 0.48275149408275353),
    ("1176746", 7.572410978155286, 0.4827514940827535),
    ("1176748", 7.572410978155286, 0.48275149408275353),
    ("1176750", 7.572410978155286, 0.48275149408275353),
    ("1196738", 7.5724109781552915, 0.48275149408275436),
    ("1196740", 7.5724109781552915, 0.4827514940827544),
    ("1196742", 7.572410978155279, 0.48275149408275153),
    ("1196744", 7.572410978155286, 0.48275149408275303),
    ("1196813", 15.645343790687608, 1.012471494905091),
    ("1196815", 15.645343790687608, 1.012471494905091),
    ("1196817", 15.645343790687608, 1.012471494905091),
    ("1196819", 15.6453437906876, 1.0124714949050881),
    ("1196821", 7.572410978155289, 0.4827514940827537),
    ("1196823", 6.7193710776310684, 0.4267777473291954),
    ("1196825", 7.572630990078739, 0.4827659305606704),
    ("1196827", 6.719591089554532, 0.426792183807113),
    ("1196829", 7.572410978155288, 0.48275149408275375),
    ("1196831", 6.719371077631075, 0.4267777473291959),
    ("1196833", 7.572630990078783, 0.48276593056067324),
    ("1196835", 6.71959108955453, 0.42679218380711265),
    ("1196837", 15.645343790687608, 1.012471494905091),
    ("1196839", 15.645343790687614, 1.0124714949050915),
    ("1196841", 15.645343790687614, 1.0124714949050915),
    ("1196843", 15.645343790687605, 1.0124714949050884),
    ("1196845", 15.64512377876419, 1.0124570584271766),
    ("1196847", 15.64512377876419, 1.0124570584271766),
    ("1196849", 15.64512377876419, 1.0124570584271766),
    ("1196851", 15.64512377876418, 1.0124570584271735),
    ("1196853", 15.645343790687608, 1.012471494905091),
    ("1196855", 15.645343790687608, 1.012471494905091),
    ("1196857", 15.645343790687608, 1.012471494905091),
    ("1196859", 15.6453437906876, 1.0124714949050881),
    ("1196861", 7.572410978155286, 0.48275149408275353),
    ("1196863", 7.572410978155287, 0.48275149408275403),
    ("1196865", 7.572410978155287, 0.4827514940827542),
    ("1196867", 7.5724109781552835, 0.48275149408275286),
    ("1417290", 12.686775373550722, 0.7705042271961116),
    ("1417292", 12.686775373550743, 0.7705042271961129),
    ("1417294", 12.686775373550722, 0.7705042271961116),
    ("1417296", 12.686775373550722, 0.7705042271961116),
    ("1417298", 12.686775373550743, 0.7705042271961129),
    ("1417300", 12.686775373550722, 0.7705042271961116),
    ("1417302", 12.686775373550722, 0.7705042271961116),
    ("1417304", 12.686775373550812, 0.7705042271961294),
    ("1417306", 12.686775373550795, 0.7705042271961284),
    ("1417308", 12.686775373550795, 0.7705042271961284),
    ("1417310", 12.686775373550812, 0.7705042271961294),
    ("1417312", 12.686775373550795, 0.7705042271961284),
    ("1417314", 12.686775373550795, 0.7705042271961284),
    ("1417323", 12.505511122133147, 0.7593536211787905),
    ("1417325", 12.505511122133147, 0.7593536211787905),
    ("1417327", 12.505511122133147, 0.7593536211787905),
    ("1417329", 12.505511122133147, 0.7593536211787905),
    ("1417331", 12.505511122133147, 0.7593536211787905),
    ("1417333", 12.505511122133147, 0.7593536211787905),
    ("1417335", 12.505511122133147, 0.7593536211787905),
    ("1417337", 12.505511122133218, 0.759353621178807),
    ("1417339", 12.505511122133218, 0.759353621178807),
    ("1417341", 12.505511122133218, 0.759353621178807),
    ("1417343", 12.505511122133218, 0.759353621178807),
    ("1417345", 12.505511122133218, 0.759353621178807),
    ("1417347", 12.505511122133218, 0.759353621178807),
    ("1417356", 12.505511122133147, 0.7593536211787905),
    ("1417358", 12.505511122133147, 0.7593536211787905),
    ("1417360", 12.505511122133147, 0.7593536211787905),
    ("1417362", 12.505511122133147, 0.7593536211787905),
    ("1417364", 12.505511122133147, 0.7593536211787905),
    ("1417366", 12.505511122133147, 0.7593536211787905),
    ("1417368", 12.505511122133147, 0.7593536211787905),
    ("1417370", 12.505511122133218, 0.759353621178807),
    ("1417372", 12.505511122133218, 0.759353621178807),
    ("1417374", 12.505511122133218, 0.759353621178807),
    ("1417376", 12.505511122133218, 0.759353621178807),
    ("1417378", 12.505511122133218, 0.759353621178807),
    ("1417380", 12.505511122133218, 0.759353621178807),
    ("1417389", 12.505511122133147, 0.7593536211787905),
    ("1417391", 12.505511122133147, 0.7593536211787905),
    ("1417393", 12.505511122133147, 0.7593536211787905),
    ("1417395", 12.505511122133147, 0.7593536211787905),
    ("1417397", 12.505511122133147, 0.7593536211787905),
    ("1417399", 12.505511122133147, 0.7593536211787905),
    ("1417401", 12.505511122133147, 0.7593536211787905),
    ("1417403", 12.505511122133218, 0.759353621178807),
    ("1417405", 12.505511122133218, 0.759353621178807),
    ("1417407", 12.505511122133218, 0.759353621178807),
    ("1417409", 12.505511122133218, 0.759353621178807),
    ("1417411", 12.505511122133218, 0.759353621178807),
    ("1417413", 12.505511122133218, 0.759353621178807),
    ("1417422", 12.686775373551232, 0.770504227196143),
    ("1417424", 12.686775373551233, 0.770504227196143),
    ("1417426", 12.686775373551232, 0.770504227196143),
    ("1417428", 12.686775373551232, 0.770504227196143),
    ("1417430", 12.686775373551233, 0.770504227196143),
    ("1417432", 12.68677537355123, 0.7705042271961428),
    ("1417434", 12.79183113659332, 0.7769668110446964),
    ("1417436", 12.189052155882313, 0.7398864111486083),
    ("1417438", 12.18905215588231, 0.739886411148608),
    ("1417440", 12.189052155882312, 0.7398864111486082),
    ("1417442", 12.189052155882312, 0.7398864111486082),
    ("1417444", 12.189052155882312, 0.7398864111486082),
    ("1417446", 12.189052155882312, 0.7398864111486082),
];

/// The beam quantities of one element, feet-based, by quantity name.
fn quantities(model: &IfcModel, tag: &str) -> BTreeMap<String, f64> {
    let index = model
        .entities
        .iter()
        .position(|entity| {
            matches!(entity, IfcEntity::BuildingElement { type_guid: Some(own), .. } if own == tag)
        })
        .unwrap_or_else(|| panic!("beam {tag} is exported"));
    let mut out = BTreeMap::new();
    for entity in &model.entities {
        let IfcEntity::ElementPropertySet { element, set } = entity else {
            continue;
        };
        if *element != index || !set.name.starts_with("Qto_") {
            continue;
        }
        for property in &set.properties {
            let value = match property.value {
                PropertyValue::AreaSquareFeet(v)
                | PropertyValue::VolumeCubicFeet(v)
                | PropertyValue::LengthFeet(v)
                | PropertyValue::PositiveLengthFeet(v) => v,
                _ => continue,
            };
            out.insert(property.name.clone(), value);
        }
    }
    out
}

/// The beams of the model that carry every quantity in `names`.
fn with_names(model: &IfcModel, names: &[&str]) -> Vec<String> {
    let mut tags: Vec<String> = model
        .entities
        .iter()
        .filter_map(|entity| match entity {
            IfcEntity::BuildingElement {
                ifc_type,
                type_guid: Some(tag),
                ..
            } if ifc_type.eq_ignore_ascii_case("IfcBeam") => {
                let quantities = quantities(model, tag);
                names
                    .iter()
                    .all(|name| quantities.contains_key(*name))
                    .then(|| tag.clone())
            }
            _ => None,
        })
        .collect();
    tags.sort();
    tags
}

#[test]
fn rst_basic_2019_beams_have_the_four_agreed_quantities_of_the_2024_save() {
    let strict = env::var("RVT_REQUIRE_CORPUS").is_ok_and(|value| value == "1" || value == "true");
    let Some(dir) = env::var_os("RVT_SAMPLE_PROJECTS_DIR").map(PathBuf::from) else {
        eprintln!("skipping: RVT_SAMPLE_PROJECTS_DIR is unset");
        return;
    };
    let old = dir.join("2019-rst_basic_sample_project.rvt");
    if !old.is_file() {
        let message = format!("{} is absent", old.display());
        if strict {
            panic!("{message}, and RVT_REQUIRE_CORPUS is set");
        }
        eprintln!("skipping: {message}");
        return;
    }
    let mut old_rf = RevitFile::open(&old).expect("open the 2019 save");
    let old_model = run_export(&mut old_rf, &ExportOptions::default())
        .expect("export the 2019 save")
        .model;

    let baseline: BTreeMap<&str, (f64, f64)> = BASELINE
        .iter()
        .map(|(tag, area, volume)| (*tag, (*area, *volume)))
        .collect();
    let mut expected: Vec<String> = BASELINE.iter().map(|(tag, _, _)| tag.to_string()).collect();
    expected.sort();

    // The 2019 save writes the four agreed quantities for those 171 and for
    // no other beam; neither section area is written for any beam.
    let old_with_four = with_names(&old_model, &FOUR);
    assert_eq!(
        old_with_four, expected,
        "the 2019 save has the four quantities on the same 171 beams as the 2024 baseline"
    );
    assert!(
        with_names(&old_model, &SIX).is_empty(),
        "the 2019 save writes all six quantities for no beam"
    );
    assert!(
        with_names(&old_model, &SECTION).is_empty(),
        "the 2019 save writes no CrossSectionArea or OuterSurfaceArea for any beam"
    );

    // The four agreed quantities are the 2024 baseline's on all 171.
    for tag in &old_with_four {
        let old_q = quantities(&old_model, tag);
        let (area, volume) = baseline[tag.as_str()];
        let old_area = old_q["GrossSurfaceArea"];
        let old_volume = old_q["GrossVolume"];
        assert!(
            (old_area - area).abs() <= 1e-9,
            "{tag} GrossSurfaceArea: 2019 {old_area}, 2024 baseline {area}"
        );
        assert!(
            (old_q["NetSurfaceArea"] - area).abs() <= 1e-9,
            "{tag} NetSurfaceArea: 2019 {}, 2024 baseline {area}",
            old_q["NetSurfaceArea"]
        );
        assert!(
            (old_volume - volume).abs() <= 1e-9,
            "{tag} GrossVolume: 2019 {old_volume}, 2024 baseline {volume}"
        );
        assert!(
            (old_q["NetVolume"] - volume).abs() <= 1e-9,
            "{tag} NetVolume: 2019 {}, 2024 baseline {volume}",
            old_q["NetVolume"]
        );
        assert!(
            (old_area - old_q["NetSurfaceArea"]).abs() <= 1e-9
                && (old_volume - old_q["NetVolume"]).abs() <= 1e-9,
            "{tag}: the gross and net quantities differ on a prism without voids"
        );
        assert!(old_q.contains_key("Length"), "2019 beam {tag} lost Length");
    }

    // The nine beams that had none on the 2019 save now get the four.
    for tag in BEAMS {
        let old_q = quantities(&old_model, tag);
        for name in FOUR {
            assert!(
                old_q.contains_key(name),
                "2019 beam {tag} is missing {name}"
            );
        }
        assert!(
            !old_q.contains_key("CrossSectionArea") && !old_q.contains_key("OuterSurfaceArea"),
            "2019 beam {tag} carries a section area RE-618 leaves out"
        );
    }

    // The five cut beams where Revit 2020's own export disagrees with 2024 on
    // the section areas keep them out on the older save.
    for tag in DISAGREEING {
        let old_q = quantities(&old_model, tag);
        for name in SECTION {
            assert!(
                !old_q.contains_key(name),
                "2019 beam {tag} has {name}, which RE-618 leaves out"
            );
        }
    }

    // The 2024 save is not in CI's pinned sample set. When it is present,
    // confirm the pinned baseline against it and against the older save.
    let new = dir.join("2024-rstbasicsampleproject.rvt");
    if !new.is_file() {
        return;
    }
    let mut new_rf = RevitFile::open(&new).expect("open the 2024 save");
    let new_model = run_export(&mut new_rf, &ExportOptions::default())
        .expect("export the 2024 save")
        .model;
    let new_with_six = with_names(&new_model, &SIX);
    assert_eq!(
        new_with_six, expected,
        "the 2024 save has all six on the 171 beams pinned in BASELINE"
    );
    assert_eq!(
        with_names(&new_model, &SECTION),
        new_with_six,
        "the 2024 save writes the two section areas for those 171"
    );
    for tag in &new_with_six {
        let new_q = quantities(&new_model, tag);
        let (area, volume) = baseline[tag.as_str()];
        for name in FOUR {
            let pinned = if name.contains("Area") { area } else { volume };
            let theirs = new_q[name];
            assert!(
                (theirs - pinned).abs() <= 1e-9,
                "{tag} {name}: 2024 {theirs}, pinned {pinned}"
            );
        }
        for name in SECTION {
            assert!(
                new_q.contains_key(name),
                "2024 beam {tag} lost {name}, which RE-618 keeps"
            );
        }
        let old_q = quantities(&old_model, tag);
        for name in FOUR {
            let (ours, theirs) = (old_q[name], new_q[name]);
            assert!(
                (ours - theirs).abs() <= 1e-9,
                "{tag} {name}: 2019 {ours}, 2024 {theirs}"
            );
        }
        assert!(
            (old_q["Length"] - new_q["Length"]).abs() <= 1e-9,
            "{tag} Length: 2019 {}, 2024 {}",
            old_q["Length"],
            new_q["Length"]
        );
        for name in SECTION {
            assert!(
                !old_q.contains_key(name),
                "2019 beam {tag} has {name}, which RE-618 leaves out"
            );
        }
    }
    for tag in DISAGREEING {
        let new_q = quantities(&new_model, tag);
        for name in SECTION {
            assert!(
                new_q.contains_key(name),
                "2024 beam {tag} lost {name}, which RE-618 keeps"
            );
        }
    }
}
