use super::*;

#[test]
fn matching_layers_preserve_differences_and_exclude_existing_links() {
    let mut d = Doc::new(Project::demo());
    d.switch("fixture-1".into(), 0);
    let mut other = d.stack().unwrap().clone();
    other.root.id = other.root.max_id() + 1;
    other.name = "Alternate".into();
    d.project.content.get_mut("fixture-2").unwrap()[0] = Some(other);
    let content = d.project.content.clone();
    let candidates = d.saved_matches(&d.saved_catalog());
    assert!(candidates.iter().any(|t| t["fixture"] == "fixture-2"));
    assert_eq!(candidates[0]["fixture"], "fixture-1");
    d.saved_edit(&json!({"action":"consolidate","targets":candidates,"name":"Unified"}))
        .unwrap();
    assert!(d.saved_matches(&d.saved_catalog()).is_empty());
    assert_eq!(d.project.content, content);
}

fn same_structure(a: &Node, b: &Node) -> bool {
    a.behavior == b.behavior
        && a.bypassed == b.bypassed
        && a.children.len() == b.children.len()
        && a.drivers.len() == b.drivers.len()
        && a.children
            .iter()
            .zip(&b.children)
            .all(|(a, b)| same_structure(a, b))
        && a.drivers.iter().all(|(key, branch)| {
            b.drivers
                .get(key)
                .is_some_and(|other| same_structure(branch, other))
        })
}

impl Doc {
    // Only offer an automatic group when the actual engine accepts the whole
    // set. Revalidate on submission. No project mutations during discovery.
    pub(crate) fn saved_matches(&self, catalog: &Value) -> Vec<Value> {
        let Some(source) = self.stack() else {
            return vec![];
        };
        let Some(owner) = self.project.fixtures.iter().find(|f| f.id == self.fixture) else {
            return vec![];
        };
        let linked: BTreeSet<_> = catalog["items"]
            .as_array()
            .into_iter()
            .flatten()
            .flat_map(|v| v["uses"].as_array().into_iter().flatten())
            .filter(|v| v["layer"] == self.layer)
            .filter_map(|v| v["fixture"].as_str())
            .collect();
        if linked.contains(self.fixture.as_str()) {
            return vec![];
        }
        let mut group = vec![json!({"fixture":self.fixture,"layer":self.layer})];
        for f in &self.project.fixtures {
            if f.id == self.fixture || linked.contains(f.id.as_str()) || f.model != owner.model {
                continue;
            }
            if let Some(Some(s)) = self
                .project
                .content
                .get(&f.id)
                .and_then(|l| l.get(self.layer))
                && same_structure(&source.root, &s.root)
            {
                group.push(json!({"fixture":f.id,"layer":self.layer}));
            }
        }
        if group.len() < 2 || group.len() > 512 {
            return vec![];
        }
        let mut draft = self.clone();
        if draft
            .saved_edit(&json!({"action":"consolidate","targets":group,"name":"Matching layers"}))
            .is_ok()
        {
            group
        } else {
            vec![]
        }
    }
}
