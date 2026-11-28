//! Isolated, output-disabled CPU timing. No server, GPU, socket or device API.
use schema_rs::{engine::Engine, model::Project};
use std::{hint::black_box, time::Instant};
fn main() {
    let path = std::env::args().nth(1).expect("spatial_bench PROJECT.json");
    let mut p: Project = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    p.output.enabled = false;
    let mut e = Engine::new(p).unwrap();
    for _ in 0..90 {
        e.tick(1. / 30.);
    }
    let mut times = vec![];
    for _ in 0..450 {
        let start = Instant::now();
        e.tick(1. / 30.);
        times.push(start.elapsed().as_secs_f64() * 1000.);
        black_box(e.current_snapshot());
    }
    times.sort_by(f64::total_cmp);
    let s = e.snapshot();
    assert!(s.diagnostics.is_empty(), "{:?}", s.diagnostics);
    println!(
        "{}",
        serde_json::json!({"scope":"full engine tick; excludes UI, output transport, checkpoint serialization and caller snapshot copy","frames":450,"warmup":90,"threads":1,"gpu":false,"p50_ms":times[225],"p95_ms":times[427],"fixtures":s.fixtures.len(),"mapped_pixels":s.fixtures.iter().map(|f|f.fixture.pixel_positions.len()).sum::<usize>(),"diagnostics":s.diagnostics})
    );
}
