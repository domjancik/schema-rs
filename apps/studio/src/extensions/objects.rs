//! Declarative object links. Data outside registered fields remains untouched.
use super::*;
#[cfg(test)]
mod tests;
pub(super) struct ObjectRule {
    pub kinds: &'static [&'static str],
    pub node_fields: &'static [&'static str],
    pub fixture_fields: &'static [&'static str],
    pub reflect_mesh: bool,
}
type Map = BTreeMap<String, String>;

#[cfg(test)]
#[test]
fn import_keeps_only_selected_rows_and_preserves_destination_conversation() {
    let mut modules = MODULES.to_vec();
    modules.push(Extension {
        id: "example.fixturelinks",
        title: "Fixture links",
        command: "example.fixturelinks",
        records: &[Record {
            id: "example.fixturelinks",
            version: 1,
            links: |v| v.is_object().then_some(Links::FixtureRows),
        }],
        ..BASE
    });
    let host = Host::discover(&modules);
    let mut source = Studio::new().doc.clone();
    let mut dest = source.clone();
    let id = "example.fixturelinks";
    let chat = "schema.stagehand";
    *source.project.scene.extension_mut(id, 1).unwrap() = json!({"a":{"level":4},"b":{"level":2}});
    *dest.project.scene.extension_mut(id, 1).unwrap() = json!({"a":{"level":9}});
    *source.project.scene.extension_mut(chat, 1).unwrap() = json!({"version":1,"messages":[]});
    let remap = Map::from([("a".into(), "fresh".into())]);
    host.import_branch(&source, &mut dest, &Map::new(), &remap)
        .unwrap();
    assert_eq!(
        dest.project.scene.extensions[id],
        json!({"fresh":{"level":4},"a":{"level":9}})
    );
    assert!(!dest.project.scene.extensions.contains_key(chat));
    assert!(
        host.import_branch(&source, &mut dest, &Map::new(), &remap)
            .is_err()
    );
    *source
        .project
        .scene
        .extension_mut("unknown.records", 1)
        .unwrap() = json!({"a":42});
    assert!(
        host.import_branch(&source, &mut dest, &Map::new(), &Map::new())
            .unwrap_err()
            .contains("unknown.records")
    );
}
impl Host {
    fn object_rule(&self, kind: &str) -> Result<Option<&ObjectRule>, String> {
        let mut rules = self
            .modules
            .iter()
            .filter(|m| self.issue(m.id).is_none())
            .flat_map(|m| m.objects)
            .filter(|r| r.kinds.contains(&kind));
        let rule = rules.next();
        if rules.next().is_some() {
            return Err(format!("Multiple extensions own {kind}"));
        }
        Ok(rule)
    }
    pub(crate) fn remap_branch(
        &self,
        doc: &mut Doc,
        nodes: &Map,
        fixtures: &Map,
        mirror: bool,
    ) -> Result<(), String> {
        self.remap_objects(doc, nodes, fixtures, mirror)?;
        let scene = &mut doc.project.scene;
        if !fixtures.is_empty() {
            for (key, value) in &mut scene.extensions {
                let version = scene.extension_versions.get(key).copied().unwrap_or(1);
                if matches!(self.record_links(key, version, value)?, Links::FixtureRows) {
                    let rows = value.as_object_mut().ok_or("Invalid fixture rows")?;
                    for (from, to) in fixtures {
                        if let Some(row) = rows.get(from).cloned() {
                            if rows.insert(to.clone(), row).is_some() {
                                return Err(format!("Existing links for {to}"));
                            }
                        }
                    }
                }
            }
        }
        Ok(())
    }
    fn remap_objects(
        &self,
        doc: &mut Doc,
        nodes: &Map,
        fixtures: &Map,
        mirror: bool,
    ) -> Result<(), String> {
        let scene = &mut doc.project.scene;
        for to in nodes.values() {
            let n = scene.nodes.get_mut(to).ok_or("Copy missing")?;
            if n.fixture.is_some() || n.kind == "group" {
                continue;
            }
            let rule = self
                .object_rule(&n.kind)?
                .ok_or_else(|| format!("Open with the {} provider to copy this branch", n.kind))?;
            for (fields, map) in [(rule.node_fields, nodes), (rule.fixture_fields, fixtures)] {
                for &field in fields {
                    if let Some(v) = n.data.get_mut(field).filter(|v| !v.is_null()) {
                        let id = v.as_str().ok_or("Invalid object link")?;
                        let mapped=map.get(id).ok_or_else(||format!("{} links outside this branch to {id}. Include that target in the group.",n.name))?;
                        *v = json!(mapped);
                    }
                }
            }
            if mirror && rule.reflect_mesh {
                if n.data["mirrorX"] == true {
                    n.data.as_object_mut().unwrap().remove("mirrorX");
                } else if n.data.is_null() || n.data.is_object() {
                    n.data["mirrorX"] = json!(true)
                } else {
                    return Err("Unsupported mirror data".into());
                }
            }
        }
        Ok(())
    }
    fn record_links(&self, key: &str, version: u32, value: &Value) -> Result<Links, String> {
        let mut readers = self
            .modules
            .iter()
            .filter(|m| self.issue(m.id).is_none())
            .flat_map(|m| m.records)
            .filter(|r| r.id == key && r.version == version);
        readers
            .next()
            .and_then(|r| (r.links)(value))
            .filter(|_| readers.next().is_none())
            .ok_or_else(|| format!("Open with a compatible {key} extension to copy lights"))
    }
    /// Destination is a disposable candidate. Only selected fixture rows
    /// cross this boundary. Project preferences and conversations stay put.
    pub(crate) fn import_branch(
        &self,
        source: &Doc,
        dest: &mut Doc,
        nodes: &Map,
        fixtures: &Map,
    ) -> Result<(), String> {
        let original = &source.project.scene;
        for (from, to) in nodes {
            let old = original.nodes.get(from).ok_or("Missing source object")?;
            let new = dest
                .project
                .scene
                .nodes
                .get(to)
                .ok_or("Missing imported object")?;
            if old.kind != new.kind
                || old.fixture.as_ref().and_then(|id| fixtures.get(id)) != new.fixture.as_ref()
                || old.fixture.is_some() != new.fixture.is_some()
            {
                return Err(format!("Check the assembly mapping for {}", old.name));
            }
            if old.fixture.is_none() && old.kind != "group" {
                let rule = self.object_rule(&old.kind)?.ok_or_else(|| {
                    format!("Open with the {} provider to import {}", old.kind, old.name)
                })?;
                for &key in rule.node_fields.iter().chain(rule.fixture_fields) {
                    if old.data.get(key) != new.data.get(key) {
                        return Err(format!("Check the {key} link on {}", old.name));
                    }
                }
            }
        }
        self.remap_objects(dest, nodes, fixtures, false)?;
        let target = &mut dest.project.scene;
        for (key, value) in &original.extensions {
            let version = original.extension_versions.get(key).copied().unwrap_or(1);
            match self.record_links(key, version, value)? {
                Links::Independent => {}
                Links::Required {
                    nodes: objects,
                    fixtures: lights,
                } => {
                    if objects.iter().any(|id| nodes.contains_key(id))
                        || lights.iter().any(|id| fixtures.contains_key(id))
                    {
                        return Err(format!("Detach {key} links before importing this assembly"));
                    }
                }
                Links::FixtureRows => {
                    let rows = value.as_object().ok_or("Invalid fixture rows")?;
                    if !fixtures.keys().any(|id| rows.contains_key(id)) {
                        continue;
                    }
                    if let Some(existing) = target.extension(key, version)?
                        && !matches!(
                            self.record_links(key, version, existing)?,
                            Links::FixtureRows
                        )
                    {
                        return Err(format!("Incompatible destination records for {key}"));
                    }
                    let incoming = target
                        .extension_mut(key, version)?
                        .as_object_mut()
                        .ok_or("Invalid destination rows")?;
                    for (from, to) in fixtures {
                        if let Some(row) = rows.get(from) {
                            if incoming.contains_key(to) {
                                return Err(format!("Existing {key} links for {to}"));
                            }
                            incoming.insert(to.clone(), row.clone());
                        }
                    }
                }
            }
        }
        Ok(())
    }
    pub(super) fn check_object_links(&self, before: &Doc, after: &Doc) -> Result<(), String> {
        let a = &before.project;
        let b = &after.project;
        if a.scene
            .nodes
            .keys()
            .all(|id| b.scene.nodes.contains_key(id))
            && a.fixtures.iter().map(|f| &f.id).eq(b
                .fixtures
                .iter()
                .take(a.fixtures.len())
                .map(|f| &f.id))
        {
            return Ok(());
        }
        for n in b.scene.nodes.values() {
            if n.fixture.is_some() || n.kind == "group" {
                continue;
            }
            let Some(rule) = self.object_rule(&n.kind)? else {
                if !n.data.is_null() {
                    return Err(format!("Open with the {} provider to check links", n.kind));
                }
                continue;
            };
            for &key in rule.node_fields {
                if let Some(id) = n.data[key].as_str()
                    && !b.scene.nodes.contains_key(id)
                {
                    return Err(format!("{} still uses object {id}", n.name));
                }
            }
            for &key in rule.fixture_fields {
                if let Some(id) = n.data[key].as_str()
                    && !b.fixtures.iter().any(|f| f.id == id)
                {
                    return Err(format!("{} still uses fixture {id}", n.name));
                }
            }
        }
        Ok(())
    }
}
