//! Guarded changes to the workspace engine in OUT_DIR only. Keep the source export pristine.
use std::{env, fs, path::Path};
fn patch(file: &str, changes: &[(&str, &str)]) {
    let path = format!("../../../src/{file}");
    println!("cargo:rerun-if-changed={path}");
    let mut src = fs::read_to_string(path).unwrap().replacen("//!", "//", 1);
    for &(needle, replacement) in changes {
        let count = if needle.starts_with("performance_parameters: &self.") {
            2
        } else {
            1
        };
        assert_eq!(
            src.matches(needle).count(),
            count,
            "Review downstream change to {file} at {needle}"
        );
        src = src.replacen(needle, replacement, count);
    }
    fs::write(Path::new(&env::var_os("OUT_DIR").unwrap()).join(file), src).unwrap();
}
fn main() {
    // Re-evaluate generated engine sources when a labeled preview changes
    // revisions, even if a sibling checkout has already populated the cache.
    println!("cargo:rerun-if-env-changed=SCHEMA_PREVIEW_REVISION");
    patch(
        "engine.rs",
        &[
            (
                "live.result =",
                r#"for (key,node) in &staged.nodes {
            if node.progress.is_some(){ live.nodes.insert(format!("show/{key}"),node.clone()); }
        }
        live.result ="#,
            ),
            (
                "performance_parameters: crate::performance::Parameters,",
                "performance_parameters: crate::performance::Parameters, pub(crate) trims: crate::live::Trims,",
            ),
            (
                "performance_parameters: self.performance_parameters.clone(),",
                "performance_parameters: self.performance_parameters.clone(), trims:self.trims.clone(),",
            ),
            (
                "performance_parameters: BTreeMap::new(),",
                "performance_parameters: BTreeMap::new(), trims:Default::default(),",
            ),
            (
                "self.performance_gains.clone_from(&live.performance_gains);",
                "self.trims.clone_from(&live.trims); self.performance_gains.clone_from(&live.performance_gains);",
            ),
            (
                "performance_parameters: &'a crate::performance::Parameters,",
                "performance_parameters: &'a crate::performance::Parameters, trims: crate::live::Bound<'a>,",
            ),
            (
                "performance_parameters: &self.performance_parameters,",
                "performance_parameters: &self.performance_parameters, trims: crate::live::bind(&self.trims,&fixture.id,layer,&stack.root),",
            ),
            (
                "props.extend(state.driven.clone());",
                "props.extend(state.driven.clone()); if !c.prefix.contains(\"@plugin/\"){ crate::live::apply(&c.trims,n,&mut props); }",
            ),
            (
                // Apply live ranges only during evaluation. Snapshot restore shares the latch.
                "let bank = evaluate(driver, c);",
                "let bank = evaluate(driver, c); let changed = crate::live::range(&c.trims,n,key); let n = changed.as_ref().unwrap_or(n);",
            ),
        ],
    );
    // The injected EngineSession methods still share this module's private
    // fields. Strip the inner doc comment for include! without changing code.
    patch("runtime.rs", &[]);
}
