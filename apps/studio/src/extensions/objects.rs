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
        if !fixtures.is_empty() {
            for (key, value) in &mut scene.extensions {
                let version = scene.extension_versions.get(key).copied().unwrap_or(1);
                let mut readers = self
                    .modules
                    .iter()
                    .filter(|m| self.issue(m.id).is_none())
                    .flat_map(|m| m.records)
                    .filter(|r| r.id == key && r.version == version);
                let rule = readers.next().and_then(|r| (r.links)(value));
                if readers.next().is_some() || rule.is_none() {
                    return Err(format!(
                        "Open with a compatible {key} extension to copy lights"
                    ));
                }
                if matches!(rule, Some(Links::FixtureRows)) {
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
