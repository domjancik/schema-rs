//! Portable Builder definitions shared by Studio hosts.
use schema_studio_extensions::{BOTH, Manifest};
pub const MANIFEST: Manifest = Manifest {
    id: "schema.builder",
    title: "Builder",
    command: "builder",
    version: env!("CARGO_PKG_VERSION"),
    api: (1, 1),
    schema: 1,
    requires: &[],
    platforms: BOTH,
};

use schema_studio_extensions::ObjectRule;
pub const OBJECTS: &[ObjectRule] = &[ObjectRule {
    kinds: &[
        "temple-original",
        "glb",
        "column",
        "short",
        "tall",
        "door",
        "panel",
        "corner",
        "lintel",
        "canopy",
        "box",
        "open-box",
        "dome",
        "shell",
    ],
    node_fields: &[],
    fixture_fields: &[],
    reflect_mesh: true,
}];
pub fn readable(data: &serde_json::Value) -> bool {
    data.as_object()
        .is_some_and(|obj| obj.iter().all(|(key, v)| key == "floor" && v.is_number()))
}
pub const KIT: [(&str, &str); 14] = [
    ("column", "Column"),
    ("short", "Short"),
    ("tall", "Tall"),
    ("door", "Door"),
    ("panel", "Panel"),
    ("corner", "Corner"),
    ("lintel", "Lintel"),
    ("canopy", "Canopy"),
    ("dome", "Dome"),
    ("shell", "Shell"),
    ("box", "Box"),
    ("open-box", "Open box"),
    ("group", "Group"),
    ("fixture", "Spotlight"),
];

// Metres, before instance scaling. Matches the face ranges of the Temple kit.
pub fn size(kind: &str) -> [f32; 3] {
    match kind {
        "column" => [1.2, 2.4, 1.2],
        "short" => [1.2, 1.8, 1.2],
        "tall" => [1.2, 3., 1.2],
        "panel" => [1.2, 2.4, 0.02],
        "corner" => [1.22, 2.4, 1.2],
        "lintel" => [1.2, 0.58, 0.02],
        "canopy" => [1.2, 0.035, 1.2],
        "door" => [1.2, 2.4, 0.05],
        "dome" | "shell" => [2.4, 1.2, 2.4],
        "fixture" | "group" => [0.24; 3],
        _ => [1.2; 3],
    }
}

#[test]
fn kit_has_positive_sizes_and_geometry_rules() {
    for (kind, _) in KIT {
        assert!(size(kind).iter().all(|x| *x > 0.));
        if !matches!(kind, "fixture" | "group") {
            assert!(OBJECTS.iter().any(|r| r.kinds.contains(&kind)));
        }
    }
    assert!(readable(&serde_json::json!({"floor":-1})));
    assert!(!readable(&serde_json::json!({"future":1})));
}
