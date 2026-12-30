//! Derive a capture-only runtime bundle without changing the editable original.
use super::*;
use crate::{model::Stack, show::Item};
use std::collections::BTreeSet;

impl Bundle {
    /// Keep all fixture ancestors, even non-fixture pivots between two animated
    /// fixtures. Baking world poses alone would change subsequent frames.
    pub fn into_playback(mut self) -> Result<Self> {
        if self.version != crate::migrations::BUNDLE_VERSION {
            return Err("Unsupported playback bundle version".into());
        }
        let p = &mut self.project;
        p.output.enabled = false;
        p.map_images.clear();
        p.project_scene()?;
        let scene = &mut p.scene;
        let mut keep = BTreeSet::new();
        for (id, node) in &scene.nodes {
            if node.fixture.is_none() {
                continue;
            }
            let mut current = Some(id);
            while let Some(key) = current {
                if !keep.insert(key.clone()) {
                    break;
                }
                current = scene.nodes[key].parent.as_ref();
            }
        }
        scene.nodes.retain(|id, _| keep.contains(id));
        for node in scene.nodes.values_mut() {
            node.kind = if node.fixture.is_some() {
                "fixture"
            } else {
                "group"
            }
            .into();
            node.name = node.fixture.clone().unwrap_or_else(|| "Pivot".into());
            node.data = serde_json::Value::Null;
        }
        scene.extensions.clear();
        scene.extension_versions.clear();
        if let Some(a) = &mut p.authoring {
            a.palette = None;
            a.led = None;
            a.extra.retain(|k, _| {
                matches!(
                    k.as_str(),
                    "instrument_bindings"
                        | "controller_profiles"
                        | "instrument_packages"
                        | "instrument_templates"
                        | "instrument_banks"
                        | "instrument_surfaces"
                )
            });
        }
        let registry = Arc::new(plugins::Registry::compile(self.plugins.clone())?);
        crate::scenic::with_plugins(registry.clone(), || {
            let mut inputs = Inputs::default();
            merge_assets(&mut inputs, &self.assets)?;
            let cues = cue_stacks(p)?;
            p.validate()?;
            for stack in &cues {
                crate::scenic::validate(stack)?;
            }
            let (names, deployable) = registry.stack_resources(
                p.content
                    .values()
                    .chain(std::iter::once(&p.director))
                    .flatten()
                    .flatten()
                    .chain(cues.iter())
                    .chain(self.assets.stacks.values())
                    .chain(
                        self.assets
                            .content
                            .values()
                            .flatten()
                            .filter_map(|entry| entry.stack.as_ref()),
                    ),
            );
            deployable?;
            self.resources.retain(|k, _| names.contains(k));
            validate_resources(&self.resources)
        })?;
        Ok(self)
    }
}

fn cue_stacks(p: &Project) -> Result<Vec<Stack>> {
    let mut stacks = vec![];
    let Some(cues) = p
        .authoring
        .as_ref()
        .and_then(|a| a.show.as_ref())
        .and_then(|show| show.get("cues"))
    else {
        return Ok(stacks);
    };
    for cue in cues.as_array().ok_or("Invalid playback cues")? {
        for item in cue
            .get("items")
            .and_then(|v| v.as_object())
            .ok_or("Invalid playback cue items")?
            .values()
        {
            match Item::deserialize(item).map_err(|e| format!("Invalid playback cue: {e}"))? {
                Item::Layers { layers } => stacks.extend(layers.into_iter().flatten()),
                Item::Legacy(stack) => stacks.push(*stack),
            }
        }
    }
    Ok(stacks)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{runtime::EngineSession, scene::Node};
    use serde_json::json;

    fn load(bundle: Bundle) -> EngineSession {
        let mut engine = EngineSession::new(Project::demo()).unwrap();
        engine.import_bundle(bundle, None).unwrap();
        engine
    }

    #[test]
    fn playback_preserves_animated_parent_chain_and_timed_capture_without_editors() {
        let mut p = Project::demo();
        let parent = p.ensure_fixture_node("fixture-2").unwrap();
        let child = p.ensure_fixture_node("fixture-1").unwrap();
        let mut door = Node::new("Door", "temple-door", Default::default());
        door.data = json!({"texture":"door.png"});
        let pivot = p.scene.insert(door);
        p.scene
            .insert(Node::new("Unlinked", "box", Default::default()));
        p.scene.reparent(&pivot, Some(&parent), true).unwrap();
        p.scene.reparent(&child, Some(&pivot), true).unwrap();
        p.scene.extensions.insert(
            "schema.stagehand".into(),
            json!({"prompt":"private dialogue"}),
        );
        p.scene
            .extensions
            .insert("schema.builder".into(), json!({"kit":"door.png"}));
        p.scene
            .extension_versions
            .insert("schema.builder".into(), 7);
        p.content.get_mut("fixture-2").unwrap()[0]=Some(crate::scenic::parse(
            "name: Move\nstack:\n  Create.Position.XYZ:\n    X:\n      Create.Value.LFO: {Period: 2, Type: 2}\n    Y: 3\n    Z: 2\n"
        ).unwrap());
        let mut full = EngineSession::new(p).unwrap().bundle();
        full.resources.insert("door.png".into(), vec![1, 2]);
        full.project.output.enabled = true;
        let package = full.clone().into_playback().unwrap();
        assert!(full.project.output.enabled);
        assert!(!package.project.output.enabled);
        assert_eq!(package.project.scene.nodes.len(), 3);
        assert_eq!(package.project.scene.nodes[&pivot].kind, "group");
        let bytes = serde_json::to_string(&package).unwrap();
        for marker in [
            "door.png",
            "private dialogue",
            "schema.builder",
            "schema.stagehand",
            "temple-door",
            "Unlinked",
        ] {
            assert!(!bytes.contains(marker), "{marker}");
        }
        let mut source = load(full);
        let mut compact = load(serde_json::from_str(&bytes).unwrap());
        let mut poses = vec![];
        let mut captures = vec![];
        for _ in 0..120 {
            let a = source.advance(1. / 40.).unwrap();
            let b = compact.advance(1. / 40.).unwrap();
            assert_eq!(a.snapshot.universes, b.snapshot.universes);
            assert_eq!(a.snapshot.fixtures.len(), b.snapshot.fixtures.len());
            for (x, y) in a.snapshot.fixtures.iter().zip(&b.snapshot.fixtures) {
                assert_eq!(x.fixture.id, y.fixture.id);
                assert_eq!(x.fixture.position, y.fixture.position);
                assert_eq!(x.fixture.rotation, y.fixture.rotation);
            }
            poses.push(b.snapshot.fixtures[0].fixture.position);
            captures.push(b.snapshot.universes.clone());
        }
        assert!(poses.windows(2).any(|w| w[0] != w[1]));
        assert!(captures.windows(2).any(|w| w[0] != w[1]));
    }
    #[test]
    fn bound_component_file_survives_and_unused_mesh_is_removed() {
        let manifest = json!({"api_version":1,"id":"demo","version":"1","components":[{"name":"File","description":"Check a project file","defaults":{"Path":"example.dat"},"graph":{"Create.Value.System.FileExists":{"File":"$Path"}}}]});
        let registry = Arc::new(
            plugins::Registry::default()
                .load_json("demo", &manifest.to_string())
                .unwrap(),
        );
        let mut b = EngineSession::new(Project::demo()).unwrap().bundle();
        b.plugins = (*registry.state).clone();
        b.resources.insert("mapped.dat".into(), vec![4, 5]);
        b.resources.insert("mesh.glb".into(), vec![1]);
        b.project.content.get_mut("fixture-1").unwrap()[0] = Some(
            crate::scenic::with_plugins(registry.clone(), || {
                crate::scenic::parse(
                    "name: Check\nstack:\n  Plugin.demo.File: {Path: mapped.dat}\n",
                )
            })
            .unwrap(),
        );
        let packed = b.clone().into_playback().unwrap();
        assert_eq!(
            packed.resources,
            BTreeMap::from([("mapped.dat".into(), vec![4, 5])])
        );
        load(packed).advance(0.05).unwrap();
        b.plugins.packages.get_mut("demo").unwrap().enabled = false;
        assert!(b.into_playback().is_err());
    }
    #[test]
    fn missing_component_prevents_playback_export() {
        let mut bundle = EngineSession::new(Project::demo()).unwrap().bundle();
        bundle.project.content.get_mut("fixture-1").unwrap()[0]
            .as_mut()
            .unwrap()
            .root
            .behavior = "Plugin.lost.Wash".into();
        assert!(bundle
            .into_playback()
            .err()
            .unwrap()
            .contains("Plugin.lost.Wash"));
    }
}
