//! Geometry checks on disposable proposals. No physical or rendered light output.
use super::*;

fn point(value: &Value) -> V {
    V::from_array(serde_json::from_value(value.clone()).unwrap())
}

fn check_rig(offset: f32) {
    let mut studio = Studio::new();
    studio.builder_write("level", json!(offset)).unwrap();
    let grid = studio.builder_grid_context();
    let floor = grid["floorY"].as_f64().unwrap() as f32;
    let guide = grid["planeY"].as_f64().unwrap() as f32;
    let epsilon = 1e-4;
    assert!(floor.abs() < epsilon);
    assert!((guide - floor - offset).abs() < epsilon);

    let original = studio.doc.project.clone();
    let scope = Scope {
        lighting: true,
        lights: true,
        scene: true,
        builder: true,
        selected_only: false,
        ..Scope::from_studio(&studio)
    };
    let mut actions = vec![
        json!({"op":"place","kind":"group","name":"Rig","as":"rig",
            "position":[1.,2.,-1.],"rotation":[0.04,0.125,-0.03]}),
        json!({"op":"place","kind":"box","name":"Face test","as":"cube",
            "position":[2.,guide,-3.],"scale":[2.,2.,2.]}),
        json!({"op":"parent","id":{"ref":"cube"},"parent":{"ref":"rig"}}),
    ];
    let sides = [(0, 1.), (0, -1.), (2, 1.), (2, -1.)];
    for (i, (axis, sign)) in sides.into_iter().enumerate() {
        let mut pos = [2., floor, -3.];
        pos[axis] += sign * 4.;
        let handle = format!("lamp{i}");
        actions.push(json!({"op":"addLight","as":handle,"angle":34,"position":pos}));
        actions.push(json!({"op":"parent","id":{"ref":handle},"parent":{"ref":"rig"}}));
    }
    let (placed, _) = edits::candidate(&studio.doc, &actions, &scope).unwrap();
    let context = provider::context(&placed, "inspect", &scope, &[], true);
    let cube = context["context"]["objects"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["name"] == "Face test")
        .unwrap();
    let bounds = &cube["placementBounds"];
    let (lo, hi) = (point(&bounds["min"]), point(&bounds["max"]));
    let center = point(&bounds["center"]);
    assert!((lo.y - guide).abs() < epsilon);
    assert!(center.distance(v(2., guide + 1.2, -3.)) < epsilon);
    let start = original.fixtures.len();
    let aim: Vec<_> = placed.project.fixtures[start..]
        .iter()
        .map(|f| json!({"op":"light","id":f.id,"aimAt":center.to_array()}))
        .collect();
    assert_eq!(aim.len(), 4);
    let (aimed, _) = edits::candidate(&placed, &aim, &scope).unwrap();
    let scene = &aimed.project.scene;
    let parent = cube["parent"].as_str().unwrap();
    assert!(scene.world(parent).unwrap().rotation[1].abs() > 0.05);
    for (lamp, (axis, sign)) in aimed.project.fixtures[start..].iter().zip(sides) {
        let id = scene.fixture_node(&lamp.id).unwrap();
        assert_eq!(scene.nodes[id].parent.as_deref(), Some(parent));
        let world = scene.world(id).unwrap();
        let origin = V::from_array(world.position.map(|x| x as f32));
        assert!(origin.distance(V::from_array(lamp.position.map(|x| x as f32))) < epsilon);
        assert!((origin.y - floor).abs() < epsilon);
        let angle = crate::builder::angle(&aimed.project, &lamp.id);
        let axis_for = |rotation: [f64; 3]| {
            let q = crate::capture::rotation(V::from_array(rotation.map(|x| x as f32)));
            crate::gpu::beam_axis(q, Some(angle)).0
        };
        let ray = axis_for(lamp.rotation);
        assert!(ray.distance(axis_for(world.rotation)) < epsilon);
        assert!(ray.y > 0. && ray[axis] * sign < 0.);
        let plane = if sign > 0. { hi[axis] } else { lo[axis] };
        let t = (plane - origin[axis]) / ray[axis];
        assert!(t > 0.);
        let hit = origin + ray * t;
        // A ray can point inward yet miss the finite side or enter via the base.
        for k in (0..3).filter(|&k| k != axis) {
            assert!(
                lo[k] < hit[k] && hit[k] < hi[k],
                "missed face {axis}/{sign}: {hit:?}"
            );
        }
    }
    assert_eq!(studio.doc.project, original);
}

#[test]
fn four_parented_lights_hit_grounded_box_faces() {
    check_rig(0.);
}

#[test]
fn raised_placement_guide_does_not_lift_parented_lights() {
    check_rig(1.5);
}
