//! Check the identity delta before a draft is previewed or committed. Inactive
//! providers cannot approve a remap. Never try to infer links by searching JSON.
use super::*;

// Block IDs are local to a fixture and layer. Moving a branch within that
// stack is fine, including between child and driver slots. Reusing its ID
// for a different behavior is not a safe way to preserve an opaque link.
fn lost_block(old: &Project, new: &Project) -> Option<String> {
    fn index<'a>(node: &'a Node, out: &mut BTreeMap<u64, &'a str>) {
        out.insert(node.id, &node.behavior);
        for child in node.children.iter().chain(node.drivers.values()) {
            index(child, out);
        }
    }
    for (fixture, layers) in &old.content {
        for (i, stack) in layers.iter().enumerate() {
            let Some(stack) = stack else { continue };
            let next = new
                .content
                .get(fixture)
                .and_then(|v| v.get(i))
                .and_then(Option::as_ref);
            if next == Some(stack) {
                continue;
            }
            let mut before = BTreeMap::new();
            let mut after = BTreeMap::new();
            index(&stack.root, &mut before);
            if let Some(next) = next {
                index(&next.root, &mut after)
            }
            if let Some((id, _)) = before
                .iter()
                .find(|(id, kind)| after.get(id) != Some(*kind))
            {
                return Some(format!("block {id} in {fixture} layer {}", i + 1));
            }
        }
    }
    None
}

pub(crate) struct Record {
    pub id: &'static str,
    pub version: u32,
    // Read-only classifications remain usable with the panel turned off.
    // A missing, ambiguous or unrecognized declaration fails closed.
    pub links: fn(&Value) -> Option<Links>,
}
pub(crate) enum Links {
    Independent,
    FixtureRows,
    #[allow(dead_code)]
    Required {
        nodes: BTreeSet<String>,
        fixtures: BTreeSet<String>,
    },
}

impl Studio {
    pub(crate) fn guard_extension_links(&self, next: &mut Doc) -> Result<(), String> {
        self.guard_records(next)?;
        self.providers.check_object_links(&self.doc, next)
    }
    fn guard_records(&self, next: &mut Doc) -> Result<(), String> {
        let old = &self.doc.project;
        let new = &mut next.project;
        let original = &old.scene;
        let legacy = self
            .doc
            .source
            .as_ref()
            .and_then(|a| a.extra.get("extensions"))
            .and_then(Value::as_object)
            .filter(|e| !e.is_empty());
        if original.extensions.is_empty() && legacy.is_none() && self.doc.portable_files.is_empty()
        {
            return Ok(());
        }
        let changed_node = original
            .nodes
            .iter()
            .find(|(key, n)| {
                new.scene
                    .nodes
                    .get(*key)
                    .is_none_or(|v| v.fixture != n.fixture)
            })
            .map(|(key, _)| key.as_str());
        let remaining: BTreeSet<_> = new.fixtures.iter().map(|f| f.id.as_str()).collect();
        let removed: Vec<_> = old
            .fixtures
            .iter()
            .map(|f| f.id.as_str())
            .filter(|k| !remaining.contains(k))
            .collect();
        let opaque = legacy
            .and_then(|e| e.keys().next())
            .or_else(|| self.doc.portable_files.keys().next())
            .or_else(|| self.protected_records().first());
        let Some(target) = removed.first().copied().or(changed_node) else {
            if let Some(name) = opaque
                && let Some(block) = lost_block(old, new)
            {
                return Err(format!(
                    "Cannot replace or remove {block} · {name} may reference it. Export a lighting-only copy to continue."
                ));
            }
            return Ok(());
        };
        let blocked = |name: &str| {
            format!(
                "Cannot remove or relink {target} · {name} may reference it. Open with compatible tools or export a lighting-only copy."
            )
        };
        if let Some(name) = legacy.and_then(|e| e.keys().next()) {
            return Err(blocked(name));
        }
        if let Some(name) = self.doc.portable_files.keys().next() {
            return Err(blocked(name));
        }
        for (id, data) in &original.extensions {
            let version = original.extension_versions.get(id).copied().unwrap_or(1);
            let mut declarations = self
                .providers
                .modules
                .iter()
                .filter(|m| self.providers.issue(m.id).is_none())
                .flat_map(|m| m.records.iter().map(move |r| (m, r)))
                .filter(|(_, r)| r.id == id && r.version == version);
            let opaque = || blocked(&format!("{id} v{version}"));
            let (owner, record) = declarations.next().ok_or_else(opaque)?;
            if declarations.next().is_some() {
                return Err(opaque());
            }
            match (record.links)(data).ok_or_else(opaque)? {
                Links::Independent => {}
                Links::Required { nodes, fixtures } => {
                    if let Some(key) = removed.iter().find(|key| fixtures.contains(**key)) {
                        return Err(format!("{} still uses fixture {key}", owner.title));
                    }
                    if let Some(key) = nodes.iter().find(|key| {
                        original.nodes.get(*key).is_some_and(|n| {
                            new.scene
                                .nodes
                                .get(*key)
                                .is_none_or(|v| v.fixture != n.fixture)
                        })
                    }) {
                        return Err(format!("{} still uses object {key}", owner.title));
                    }
                }
                Links::FixtureRows => {
                    for key in &removed {
                        if data.get(*key).is_some() {
                            if !self.extension_enabled(owner.id) {
                                return Err(format!(
                                    "Enable {} to remove {key} and its links",
                                    owner.title
                                ));
                            }
                            if let Some(rows) = new.scene.extensions.get_mut(id) {
                                rows.as_object_mut()
                                    .ok_or("Invalid effect links")?
                                    .remove(*key);
                            }
                        }
                    }
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn opaque_links_protect_layer_local_blocks_and_drivers_but_allow_values() {
        let mut s = Studio::new();
        s.load_temple(true).unwrap();
        *s.doc.project.scene.extension_mut("vendor.link", 2).unwrap() = json!({"block":1});
        s.extensions_reset();
        let (id, layer) = s
            .doc
            .project
            .content
            .iter()
            .find_map(|(id, layers)| {
                layers
                    .iter()
                    .position(Option::is_some)
                    .map(|i| (id.clone(), i))
            })
            .unwrap();
        let mut allowed = s.doc.clone();
        let stack = allowed.project.content.get_mut(&id).unwrap()[layer]
            .as_mut()
            .unwrap();
        stack.root.bypassed = !stack.root.bypassed;
        s.guard_extension_links(&mut allowed).unwrap();
        let history = s.undo.len();
        let error = s
            .edit("Remove stack", |d| {
                d.project.content.get_mut(&id).unwrap()[layer] = None;
                Ok(())
            })
            .unwrap_err();
        assert!(error.contains("vendor.link v2") && error.contains("block"));
        assert_eq!(s.undo.len(), history);
        let mut next = s.doc.clone();
        let stack = next.project.content.get_mut(&id).unwrap()[layer]
            .as_mut()
            .unwrap();
        stack.root.behavior = "changed".into();
        assert!(s.guard_extension_links(&mut next).is_err());
        let mut old = s.doc.project.clone();
        let root = &mut old.content.get_mut(&id).unwrap()[layer]
            .as_mut()
            .unwrap()
            .root;
        let mut driver = root.clone();
        driver.id = 9999999;
        driver.children.clear();
        driver.drivers.clear();
        root.drivers.insert("probe".into(), driver);
        assert!(
            lost_block(&old, &s.doc.project)
                .unwrap()
                .contains("9999999")
        );
    }
    #[test]
    fn unreadable_records_suspend_owner_and_survive_explicit_transfer() {
        for (key, version, data) in [
            ("schema.effects", 3, json!({"lamp":{}})),
            ("schema.effects", 1, json!({"lamp":{"rain":{"root":42}}})),
            (
                "schema.stagehand",
                1,
                json!({"version":1,"messages":[{"prompt":"p","reply":"r","status":"ok","new":true}]}),
            ),
            ("schema.stagehand", 9, json!({"future":"private marker"})),
        ] {
            let mut s = Studio::new();
            *s.doc.project.scene.extension_mut(key, version).unwrap() = data.clone();
            s.extensions_reset();
            assert!(!s.extension_enabled("schema.stagehand"));
            assert!(s.extension_enabled("schema.builder"));
            assert!(
                s.protected_records()
                    .iter()
                    .any(|name| name.starts_with(key))
            );
            let mut t = Studio::new();
            t.open_portable(&s.portable_project().unwrap()).unwrap();
            if key == "schema.stagehand" {
                assert!(t.doc.project.scene.extension(key, 1).unwrap().is_none());
            }
            s.projects.portable_chat = true;
            t.open_portable(&s.portable_project().unwrap()).unwrap();
            for doc in [&t.doc, &s.doc] {
                assert_eq!(
                    doc.project.scene.extension(key, version).unwrap(),
                    Some(&data)
                );
            }
        }
    }
    #[test]
    fn declared_links_protect_only_the_named_object_even_without_the_panel() {
        let mut s = Studio::new();
        s.action("builder:add:box");
        let anchor = s.hierarchy.selected.clone().unwrap();
        s.action("builder:add:door");
        let door = s.hierarchy.selected.clone().unwrap();
        let module = Extension {
            id: "vendor.note",
            command: "vendor.note",
            title: "Notes",
            records: &[Record {
                id: "vendor.note",
                version: 1,
                links: |v| {
                    Some(Links::Required {
                        nodes: BTreeSet::from([v["anchor"].as_str()?.to_string()]),
                        fixtures: BTreeSet::new(),
                    })
                },
            }],
            ..BASE
        };
        *s.doc.project.scene.extension_mut("vendor.note", 1).unwrap() = json!({"anchor":anchor});
        s.providers = Host::discover(&[module]);
        s.set_extension_enabled("vendor.note", false).unwrap();
        s.edit("Delete door", |d| d.project.scene.remove(&door))
            .unwrap();
        let err = s
            .edit("Delete anchor", |d| d.project.scene.remove(&anchor))
            .unwrap_err();
        assert!(err.contains("Notes") && err.contains(&anchor));
        assert!(s.doc.project.scene.nodes.contains_key(&anchor));
        assert!(!s.doc.project.scene.nodes.contains_key(&door));
    }
    #[test]
    fn opaque_data_protects_ids_but_allows_movement_and_independent_edits() {
        for id in ["test.unknown", "schema.effects", "schema.builder"] {
            let mut s = Studio::new();
            s.load_temple(true).unwrap();
            s.action("builder:add:door");
            let key = s.hierarchy.selected.clone().unwrap();
            let mut d = s.doc.clone();
            d.project
                .scene
                .extensions
                .insert(id.into(), json!({"opaque":{"target":key}}));
            d.project.scene.extension_versions.insert(id.into(), 7);
            s.commit(d, "Bundle loaded").unwrap();
            s.edit("Move", |d| {
                d.project.scene.nodes.get_mut(&key).unwrap().local.position[0] += 1.;
                Ok(())
            })
            .unwrap();
            let before = s.doc.project.clone();
            let depth = s.undo.len();
            let serial = s.serial;
            let err = s
                .edit("Delete", |d| d.project.scene.remove(&key))
                .unwrap_err();
            assert!(err.contains(id) && err.contains(&key));
            let mut next = s.doc.clone();
            next.project.fixtures.remove(0);
            assert!(s.guard_extension_links(&mut next).unwrap_err().contains(id));
            assert_eq!(s.doc.project, before);
            assert_eq!(s.undo.len(), depth);
            assert_eq!(s.serial, serial);
        }
    }
    #[test]
    fn disabled_effect_owner_blocks_only_affected_fixtures() {
        let mut s = Studio::new();
        let id = s.doc.project.fixtures[0].id.clone();
        *s.doc
            .project
            .scene
            .extension_mut("schema.effects", 1)
            .unwrap() = json!({(id.clone()):{"pulse":{"root":42,"phase":0.,"cue":{
            "effect":"pulse","color":"#ffffff","second":"#000000","period":3.,
            "level":1.,"minimum":0.,"spread":0.
        }}}});
        s.set_extension_enabled("schema.stagehand", false).unwrap();
        let mut unrelated = s.doc.clone();
        unrelated.project.fixtures.remove(1);
        s.guard_extension_links(&mut unrelated).unwrap();
        let mut d = s.doc.clone();
        d.project.fixtures.remove(0);
        assert!(
            s.guard_extension_links(&mut d)
                .unwrap_err()
                .contains("Stagehand")
        );
        s.set_extension_enabled("schema.stagehand", true).unwrap();
        s.guard_extension_links(&mut d).unwrap();
        assert!(
            d.project.scene.extensions["schema.effects"]
                .get(&id)
                .is_none()
        );
        assert!(
            s.doc.project.scene.extensions["schema.effects"]
                .get(&id)
                .is_some()
        );
    }
}
