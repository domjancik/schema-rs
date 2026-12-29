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
    for frame in 1..=120 {
        let x = a.advance(0.025)?;
        let y = b.advance(0.025)?;
        count = x.snapshot.fixtures.len();
        if count == 0 || count != y.snapshot.fixtures.len() {
            return Err(format!(
                "Fixture count mismatch or empty rig at frame {frame}"
            ));
        }
        for (left, right) in x.snapshot.fixtures.iter().zip(&y.snapshot.fixtures) {
            let (f, g) = (&left.fixture, &right.fixture);
            if f.id != g.id || f.position != g.position || f.rotation != g.rotation {
                return Err(format!("Fixture {} pose mismatch at frame {frame}", f.id));
            }
        }
        if x.snapshot.universes.is_empty() || x.snapshot.universes != y.snapshot.universes {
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
    println!("{count} fixtures, 120 frames at 40 Hz, {changed} output changes. Poses and universe bytes identical.");
    Ok(())
}
