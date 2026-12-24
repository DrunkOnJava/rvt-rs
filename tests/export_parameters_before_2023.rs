//! What an element is exported as before Revit 2023, where a user's own parameters set it (RE-591,
//! #1695).
//!
//! Two files that Revit 2020 saved, in `corpus/original-furniture-2020`, hold six pieces of furniture.
//! `IfcExportAs` and `IfcExportType` are on the elements in one and on their types in the other. Every
//! element and every type must have the class and the predefined type of Revit's own export.

use rvt::RevitFile;
use rvt::ifc::{Exporter, RvtDocExporter, write_step};
use std::collections::BTreeMap;
use std::path::Path;

/// The class and the `PredefinedType` of each piece of furniture, each proxy and each of their
/// types in a STEP file, by `Tag`.
fn classes(step: &str) -> BTreeMap<String, String> {
    const CLASSES: [&str; 4] = [
        "IFCFURNITURE",
        "IFCFURNITURETYPE",
        "IFCBUILDINGELEMENTPROXY",
        "IFCBUILDINGELEMENTPROXYTYPE",
    ];
    let of_line = |line: &str| {
        let entity = line.split_once('=')?.1.trim().strip_suffix(");")?;
        let (class, values) = entity.split_once('(')?;
        let mut quoted = values.split('\'');
        let tag = quoted.find(|text| {
            !text.is_empty() && text.bytes().all(|character| character.is_ascii_digit())
        })?;
        let predefined = values.rsplit(',').next()?;
        let wanted = CLASSES.contains(&class);
        wanted.then(|| (tag.to_string(), format!("{class} {predefined}")))
    };
    step.lines().filter_map(of_line).collect()
}

#[test]
fn furniture_is_what_its_own_or_its_types_parameters_say() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("corpus/original-furniture-2020");
    for name in ["furniture-2020-instance", "furniture-2020-type"] {
        let revit = std::fs::read_to_string(folder.join(name).with_extension("ifc")).unwrap();
        let mut file = RevitFile::open(folder.join(name).with_extension("rvt")).unwrap();
        let ours = write_step(&RvtDocExporter.export(&mut file).unwrap());
        let expected = classes(&revit);
        assert_eq!(expected.len(), 12, "{name}: six elements and their types");
        assert_eq!(classes(&ours), expected, "{name}");
    }
}
