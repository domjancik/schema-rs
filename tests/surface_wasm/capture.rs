use schema_rs::{bindings, model::Project, parameters, surface};
#[no_mangle]
pub extern "C" fn capture(w: u32, h: u32) -> u32 {
    let mut project: Project = serde_json::from_str(include_str!("../breathing.json")).unwrap();
    assert!(!project.output.enabled);
    project.authoring = Some(
        surface::store(
            project.authoring.as_ref(),
            surface::parse(surface::EXAMPLE).unwrap(),
        )
        .unwrap(),
    );
    let stack = surface::load(project.authoring.as_ref()).unwrap().unwrap();
    let items = parameters::catalogue(&project);
    let size = [w as f32, h as f32];
    let view = surface::layout(&stack, size, |v| {
        surface::descriptor(&items, v).and_then(surface::level)
    })
    .unwrap();
    assert!(view[0].level.is_some());
    assert_eq!(view[2].bounds, [size[0] / 2., 0., size[0] / 2., size[1]]);
    let profile = bindings::Profile::mpd218();
    let grid = surface::replica(&profile, size).unwrap();
    assert_eq!(grid.len(), 22);
    let b = &bindings::assignments(&project).unwrap()[0];
    assert_eq!(b.source.control, grid[0].control.id);
    let (r, accepted) = b.read(&project).unwrap();
    assert_eq!(accepted, 0.25);
    assert!((r.map(0.5).unwrap() - 0.08_f64.sqrt()).abs() < 1e-10);
    view[0].bounds[2] as u32
}
