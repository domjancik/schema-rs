//! Compare two Studio exports in the engine alone. No server or output sender.
use schema_rs::{bundle::Bundle, model::Project, runtime::EngineSession};
use std::{env, fs, path::PathBuf};

fn open(path: PathBuf) -> Result<EngineSession, String> {
    let bytes = fs::read(path).map_err(|e| e.to_string())?;
    let bundle: Bundle = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    if bundle.project.output.enabled {
        return Err("Disarm output before comparing".into());
    }
    let mut engine = EngineSession::new(Project::demo())?;
    engine.import_bundle(bundle, None)?;
    Ok(engine)
}

fn main() -> Result<(), String> {
    let [full, compact]: [PathBuf; 2] = env::args_os()
        .skip(1)
        .map(PathBuf::from)
        .collect::<Vec<_>>()
        .try_into()
        .map_err(|_| "Expected full.bundle.json lighting.bundle.json")?;
    let mut a = open(full)?;
    let mut b = open(compact)?;
    let mut previous = None;
    let mut changed = 0;
    let mut count = 0;
    let mut previews = 0;
    for frame in 1..=120 {
        let x = a.advance(0.025)?;
        let y = b.advance(0.025)?;
        count = x.snapshot.fixtures.len();
        // Virtual helpers also have no spans, but their preview vectors are
        // empty. Count only explicit preview fixtures with physical pixels.
        previews = 0;
        if x.snapshot.unpatched_preview != y.snapshot.unpatched_preview
            || x.snapshot
                .destination_universes
                .contains_key(schema_rs::output_patch::NO_OUTPUT)
        {
            return Err(format!(
                "Unpatched preview mismatch or invalid route at frame {frame}"
            ));
        }
        if count == 0 || count != y.snapshot.fixtures.len() {
            return Err(format!(
                "Fixture count mismatch or empty rig at frame {frame}"
            ));
        }
        for (left, right) in x.snapshot.fixtures.iter().zip(&y.snapshot.fixtures) {
            let (f, g) = (&left.fixture, &right.fixture);
            if (f.output.as_str(), f.universe, f.address)
                != (g.output.as_str(), g.universe, g.address)
            {
                return Err(format!("Fixture {} patch mismatch at frame {frame}", f.id));
            }
            if f.output == schema_rs::output_patch::NO_OUTPUT && !f.pixel_positions.is_empty() {
                if x.snapshot
                    .unpatched_preview
                    .get(&f.id)
                    .is_none_or(Vec::is_empty)
                {
                    return Err(format!("Missing preview for {} at frame {frame}", f.id));
                }
                previews += 1;
            }
            if f.id != g.id
                || left.result.position.unwrap_or(f.position)
                    != right.result.position.unwrap_or(g.position)
                || left.result.rotation.unwrap_or(f.rotation)
                    != right.result.rotation.unwrap_or(g.rotation)
            {
                return Err(format!("Fixture {} pose mismatch at frame {frame}", f.id));
            }
        }
        if x.snapshot.emitters != y.snapshot.emitters {
            return Err(format!("Emitter mismatch at frame {frame}"));
        }
        if x.snapshot.universes.is_empty()
            || x.snapshot.universes != y.snapshot.universes
            || x.snapshot.destination_universes != y.snapshot.destination_universes
        {
            return Err(format!("Empty or unequal capture at frame {frame}"));
        }
        if previous
            .as_ref()
            .is_some_and(|data| data != &x.snapshot.universes)
        {
            changed += 1
        }
        previous = Some(x.snapshot.universes.clone());
    }
    println!("{count} fixtures, 120 frames at 40 Hz, {changed} output changes. Poses and universe bytes identical. Matched {previews} unpatched fixture(s).");
    Ok(())
}
