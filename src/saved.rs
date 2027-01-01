//! Saved stacks are an authoring feature. Playback only sees native nodes.
//! Submit the edited project through the caller's revision-checked transaction.
use crate::model::{Authoring, Node, Project, Stack};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

const KEY: &str = "saved_stacks";
type Result<T> = std::result::Result<T, String>;
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Library {
    version: u32,
    next: u64,
    items: BTreeMap<String, Item>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Item {
    stack: Stack,
    uses: Vec<Link>,
}
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Target {
    fixture: String,
    layer: usize,
    node: Option<u64>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Link {
    target: Target,
    // Preorder identities and public instrument namespaces, never runtime state.
    ids: Vec<u64>,
    names: Vec<String>,
    local: BTreeMap<String, BTreeMap<String, Value>>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Package {
    version: u32,
    id: String,
    stack: Stack,
}

fn decode<T: serde::de::DeserializeOwned>(v: &Value) -> Result<T> {
    serde_json::from_value(v.clone()).map_err(|e| e.to_string())
}
fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
}
fn check(stack: &Stack) -> Result<()> {
    if stack.name.trim().is_empty() || stack.name.len() > 256 {
        return Err("Invalid saved stack name".into());
    }
    crate::scenic::validate(stack)?;
    crate::parameters::validate(std::iter::once(stack))
}
fn load(p: &Project) -> Result<Library> {
    let Some(data) = p.authoring.as_ref().and_then(|a| a.extra.get(KEY)) else {
        return Ok(Library {
            version: 1,
            next: 1,
            items: BTreeMap::new(),
        });
    };
    let lib: Library = decode(data)?;
    if lib.version != 1 {
        return Err("Unsupported saved stack version".into());
    }
    for (id, item) in &lib.items {
        if !valid_id(id) {
            return Err("Invalid saved stack ID".into());
        }
        check(&item.stack)?;
    }
    Ok(lib)
}
fn finish(p: &mut Project, mut next: Project, lib: Library) -> Result<()> {
    let a = next.authoring.get_or_insert_with(|| Authoring {
        version: 1,
        show: None,
        led: None,
        palette: None,
        extra: Default::default(),
    });
    a.extra.insert(
        KEY.into(),
        serde_json::to_value(lib).map_err(|e| e.to_string())?,
    );
    next.validate()?;
    *p = next;
    Ok(())
}
fn walk(n: &mut Node, path: &str, f: &mut impl FnMut(&mut Node, &str) -> Result<()>) -> Result<()> {
    f(n, path)?;
    for (i, c) in n.children.iter_mut().enumerate() {
        walk(c, &format!("{path}/children/{i}"), f)?
    }
    for (k, d) in &mut n.drivers {
        let k = k.replace('~', "~0").replace('/', "~1");
        walk(d, &format!("{path}/drivers/{k}"), f)?
    }
    Ok(())
}
fn fields(root: &Node) -> Vec<Value> {
    let mut fields = vec![];
    let _ = walk(&mut root.clone(), "", &mut |n, path| {
        let mut props = crate::scenic::node_defaults(n)?;
        props.extend(n.properties.clone());
        for (property, value) in props {
            fields.push(json!({"path":path,"property":property,"value":value}))
        }
        Ok(())
    });
    fields
}
impl Target {
    fn slot<'a>(&self, p: &'a Project) -> Result<&'a Option<Stack>> {
        p.content
            .get(&self.fixture)
            .and_then(|v| v.get(self.layer))
            .ok_or_else(|| "Unknown fixture or layer".into())
    }
    fn root<'a>(&self, p: &'a Project) -> Result<&'a Node> {
        let s = self.slot(p)?.as_ref().ok_or("Empty layer")?;
        match self.node {
            None => Ok(&s.root),
            Some(id) => s.root.find(id).ok_or_else(|| "Missing block".into()),
        }
    }
    fn capture(&self, p: &Project) -> Result<Stack> {
        let root = self.root(p)?.clone();
        let mut s = self.slot(p)?.clone().ok_or("Empty layer")?;
        if self.node.is_some() {
            s.name = root.behavior.clone();
            s.enabled = true;
        }
        s.root = root;
        Ok(s)
    }
    fn put(&self, p: &mut Project, mut s: Stack, replace: bool) -> Result<()> {
        let slot = p
            .content
            .get_mut(&self.fixture)
            .and_then(|v| v.get_mut(self.layer))
            .ok_or("Missing layer")?;
        if let Some(id) = self.node {
            *slot
                .as_mut()
                .and_then(|s| s.root.find_mut(id))
                .ok_or("Missing block")? = s.root;
        } else {
            if !replace {
                if let Some(old) = slot {
                    s.name = old.name.clone();
                    s.enabled = old.enabled;
                }
            }
            *slot = Some(s);
        }
        Ok(())
    }
    fn same_layer(&self, t: &Self) -> bool {
        self.fixture == t.fixture && self.layer == t.layer
    }
}
fn all_ids(n: &Node) -> Vec<u64> {
    let mut ids = vec![];
    let _ = walk(&mut n.clone(), "", &mut |node, _| {
        ids.push(node.id);
        Ok(())
    });
    ids
}
fn instances(n: &Node) -> Vec<String> {
    let mut names = Vec::new();
    let _ = walk(&mut n.clone(), "", &mut |node, _| {
        if let Some(i) = &node.instrument {
            for e in &i.parameters {
                if !names.contains(&e.reference.instance) {
                    names.push(e.reference.instance.clone());
                }
            }
        }
        Ok(())
    });
    names
}
fn rebind(n: &mut Node, names: &[String]) -> Result<()> {
    let old = instances(n);
    if old == names {
        return Ok(());
    }
    if old.len() != names.len() {
        return Err("Instrument layout changed".into());
    }
    // Match owners in traversal order even when the numeric namespace
    // crosses 9 -> 10. remap_copy requests replacements in lexical order.
    if names.iter().any(|v| old.contains(v)) {
        let mut index = 0;
        crate::parameters::remap_copy(n, || loop {
            index += 1;
            let k = format!("transfer-{index}");
            if !old.contains(&k) && !names.contains(&k) {
                return Ok(k);
            }
        })?;
    }
    let mapping: BTreeMap<_, _> = instances(n).into_iter().zip(names).collect();
    let mut names = mapping.into_values();
    crate::parameters::remap_copy(n, || {
        names
            .next()
            .cloned()
            .ok_or_else(|| "Missing instrument reference".into())
    })
}
impl Link {
    fn path(&self, p: &Project, node: u64) -> Result<String> {
        let mut result = None;
        walk(&mut self.target.root(p)?.clone(), "", &mut |n, path| {
            if n.id == node {
                result = Some(path.to_owned());
            }
            Ok(())
        })?;
        result.ok_or_else(|| "Missing linked block".into())
    }
    fn matches(&self, p: &Project, t: &Target) -> bool {
        self.target.same_layer(t)
            && (self.target.node == t.node
                || t.node.is_some() && self.ids.first() == t.node.as_ref()
                || t.node.is_none()
                    && t.root(p)
                        .is_ok_and(|root| self.ids.first() == Some(&root.id)))
    }
    fn render(&self, s: &Stack) -> Result<Stack> {
        let mut s = s.clone();
        rebind(&mut s.root, &self.names)?;
        let mut ids = self.ids.iter();
        let mut left = self.local.len();
        walk(&mut s.root, "", &mut |n, path| {
            n.id = *ids.next().ok_or("Incomplete saved binding")?;
            if let Some(props) = self.local.get(path) {
                n.properties.extend(props.clone());
                left -= 1;
            }
            Ok(())
        })?;
        if left != 0 || ids.next().is_some() {
            return Err("Unresolved saved path".into());
        }
        Ok(s)
    }
    fn verify(&self, p: &Project, s: &Stack) -> Result<()> {
        if self.target.root(p)? != &self.render(s)?.root {
            return Err(format!(
                "{} changed independently. Make unique or explicitly publish it first.",
                self.target.fixture
            ));
        }
        Ok(())
    }
}
/// Resolve a block in a materialized fixture graph to its definition-relative path.
pub fn node_path(p: &Project, id: &str, fixture: &str, layer: usize, node: u64) -> Result<String> {
    let lib = load(p)?;
    let item = lib.items.get(id).ok_or("Missing definition")?;
    let link = item
        .uses
        .iter()
        .find(|u| u.target.fixture == fixture && u.target.layer == layer && u.ids.contains(&node))
        .ok_or("Block is not linked to this definition")?;
    link.verify(p, &item.stack)?;
    link.path(p, node)
}

/// Return (definition ID, path, raw property). Numeric controls with units
/// must convert through ParameterEdit before writing the raw property.
pub fn linked_parameter(
    p: &Project,
    reference: &crate::parameters::ParameterRef,
) -> Result<Option<(String, String, String)>> {
    let d = crate::parameters::catalogue(p)
        .into_iter()
        .find(|d| &d.reference == reference)
        .ok_or("Unknown public parameter")?;
    let node = d.node.ok_or("Missing public parameter target")?;
    for (id, item) in load(p)?.items {
        if let Some(link) = item.uses.iter().find(|u| {
            u.target.fixture == d.fixture && u.target.layer == d.layer && u.ids.contains(&node)
        }) {
            link.verify(p, &item.stack)?;
            return Ok(Some((id, link.path(p, node)?, d.key)));
        }
    }
    Ok(None)
}

/// Write through a particular linked block without promoting its local overrides.
pub fn set_node_property(
    p: &mut Project,
    id: &str,
    fixture: &str,
    layer: usize,
    node: u64,
    property: &str,
    value: Value,
) -> Result<()> {
    let path = node_path(p, id, fixture, layer, node)?;
    edit(
        p,
        &json!({"action":"set","id":id,"path":path,"property":property,"value":value,"targets":[]}),
    )
}

pub fn catalog(p: &Project) -> Value {
    let lib = match load(p) {
        Ok(v) => v,
        Err(e) => return json!({"items":[],"error":e}),
    };
    let items:Vec<_>=lib.items.iter().map(|(id,item)|{
 let uses:Vec<_>=item.uses.iter().map(|u|json!({"fixture":u.target.fixture,"layer":u.target.layer,"node":u.ids.first(),"diverged":u.verify(p,&item.stack).is_err(),"overrides":u.local})).collect();
 json!({"id":id,"name":item.stack.name,"behavior":item.stack.root.behavior,"uses":uses,"fields":fields(&item.stack.root)})
 }).collect();
    json!({"items":items})
}
pub fn export(p: &Project, id: &str) -> Result<Value> {
    let lib = load(p)?;
    let item = lib.items.get(id).ok_or("Missing definition")?;
    Ok(json!({"version":1,"id":id,"stack":item.stack}))
}
pub fn import(p: &mut Project, package: &Value) -> Result<()> {
    let mut lib = load(p)?;
    let pkg: Package = decode(package)?;
    if pkg.version != 1 || !valid_id(&pkg.id) || lib.items.contains_key(&pkg.id) {
        return Err("Invalid or duplicate saved definition".into());
    }
    check(&pkg.stack)?;
    lib.items.insert(
        pkg.id,
        Item {
            stack: pkg.stack,
            uses: vec![],
        },
    );
    finish(p, p.clone(), lib)
}
fn mint(next: &mut u64, prefix: &str) -> Result<String> {
    let id = format!("{prefix}-{next}");
    *next = next.checked_add(1).ok_or("Saved ID limit")?;
    Ok(id)
}
fn available(p: &Project, t: &Target, lib: &Library) -> Result<()> {
    t.slot(p)?;
    for u in lib
        .items
        .values()
        .flat_map(|i| &i.uses)
        .filter(|u| u.target.same_layer(t))
    {
        let overlaps = match (u.target.node, t.node) {
            (Some(a), Some(b)) => {
                u.target.root(p)?.find(b).is_some() || t.root(p)?.find(a).is_some()
            }
            _ => true,
        };
        if overlaps {
            return Err("Make the existing link unique first".into());
        }
    }
    Ok(())
}
// Preserve existing per-owner namespaces by graph path, allowing a definition
// to acquire more controls (including a new owner before an existing one).
fn owner_paths(root: &Node) -> Result<BTreeMap<String, String>> {
    let mut owners = BTreeMap::new();
    walk(&mut root.clone(), "", &mut |node, path| {
        if let Some(e) = node.instrument.as_ref().and_then(|i| i.parameters.first()) {
            owners.insert(path.to_owned(), e.reference.instance.clone());
        }
        Ok(())
    })?;
    Ok(owners)
}
fn check_bindings(old: &Node, new: &Node) -> Result<()> {
    let mut anchors = BTreeMap::new();
    walk(&mut new.clone(), "", &mut |n, path| {
        if let Some(i) = &n.instrument {
            anchors.insert(path.to_owned(), (n.behavior.clone(), i.clone()));
        }
        Ok(())
    })?;
    walk(&mut old.clone(), "", &mut |n, path| {
        if let Some(i) = &n.instrument {
            if !anchors.get(path).is_some_and(|(behavior, meta)| {
                behavior == &n.behavior
                    && i.parameters.iter().all(|e| meta.parameters.contains(e))
                    && i.anchors.iter().all(|a| meta.anchors.contains(a))
            }) {
                return Err("Replacement would change an exposed parameter binding".into());
            }
        }
        Ok(())
    })
}
fn instantiate(p: &Project, t: &Target, s: &Stack, counter: &mut u64) -> Result<Link> {
    let layer = t.slot(p)?.as_ref();
    let old = if t.node.is_some() {
        Some(t.root(p)?)
    } else {
        layer.map(|s| &s.root)
    };
    let mut next = layer.map_or(0, |s| s.root.max_id());
    let mut ids = vec![];
    let mut paths = BTreeMap::new();
    if let Some(n) = old {
        walk(&mut n.clone(), "", &mut |n, path| {
            paths.insert(path.to_string(), (n.id, n.behavior.clone()));
            Ok(())
        })?;
    }
    walk(&mut s.root.clone(), "", &mut |n, path| {
        let id = match paths.get(path) {
            Some((id, b)) if path.is_empty() || b == &n.behavior => *id,
            _ => {
                next = next.checked_add(1).ok_or("Block ID limit")?;
                next
            }
        };
        ids.push(id);
        Ok(())
    })?;
    let mut names = Vec::new();
    if !instances(&s.root).is_empty() {
        let owners = old.map(owner_paths).transpose()?.unwrap_or_default();
        let used: BTreeSet<_> = crate::parameters::catalogue(p)
            .into_iter()
            .map(|d| d.reference.instance)
            .chain(instances(&s.root))
            .collect();
        walk(&mut s.root.clone(), "", &mut |n, path| {
            if !n
                .instrument
                .as_ref()
                .is_some_and(|i| !i.parameters.is_empty())
            {
                return Ok(());
            }
            if let Some(name) = owners.get(path) {
                names.push(name.clone());
                return Ok(());
            }
            loop {
                let name = mint(counter, "saved-owner")?;
                if !used.contains(&name) {
                    names.push(name);
                    return Ok(());
                }
            }
        })?;
    }
    if let Some(old) = old {
        let mut incoming = s.root.clone();
        rebind(&mut incoming, &names)?;
        check_bindings(old, &incoming)?;
    }
    Ok(Link {
        target: t.clone(),
        ids,
        names,
        local: BTreeMap::new(),
    })
}
fn consolidate(p: &Project, t: &Target, s: &Stack) -> Result<Link> {
    let n = t.root(p)?;
    let mut u = Link {
        target: t.clone(),
        ids: all_ids(n),
        names: instances(n),
        local: BTreeMap::new(),
    };
    let mut expected = u.render(s)?;
    walk(&mut expected.root, "", &mut |block, path| {
        let actual = n.find(block.id).ok_or("Incompatible structure")?;
        for (k, v) in &actual.properties {
            if block.properties.get(k) != Some(v) {
                u.local
                    .entry(path.into())
                    .or_default()
                    .insert(k.clone(), v.clone());
            }
        }
        Ok(())
    })?;
    u.verify(p, s)?;
    Ok(u)
}
fn publish(p: &mut Project, item: &mut Item, t: &Target, counter: &mut u64) -> Result<()> {
    let mut s = t.capture(p)?;
    s.name = item.stack.name.clone();
    s.enabled = item.stack.enabled;
    for u in &item.uses {
        if u.matches(p, t) {
            // A local exception must never become every fixture's default
            // simply because its owner was chosen as the publishing source.
            let mut defaults = BTreeMap::new();
            walk(&mut item.stack.root.clone(), "", &mut |n, path| {
                if u.local.contains_key(path) {
                    defaults.insert(path.to_owned(), n.properties.clone());
                }
                Ok(())
            })?;
            walk(&mut s.root, "", &mut |n, path| {
                if let Some(props) = u.local.get(path) {
                    for (key, value) in props {
                        if n.properties.get(key) != Some(value) {
                            return Err(
                                "Resolve the changed local override before publishing".into()
                            );
                        }
                        if let Some(original) = defaults.get(path).and_then(|v| v.get(key)) {
                            n.properties.insert(key.clone(), original.clone());
                        } else {
                            n.properties.remove(key);
                        }
                    }
                }
                Ok(())
            })?;
            let old = u.render(&item.stack)?;
            check_bindings(&old.root, &s.root)?;
            // Position alone cannot distinguish reordered siblings of the
            // same behavior. Keep every overridden or anchored node in place.
            let mut protected = BTreeMap::new();
            walk(&mut old.root.clone(), "", &mut |n, path| {
                if n.instrument.is_some()
                    || item.uses.iter().any(|other| other.local.contains_key(path))
                {
                    protected.insert(path.to_owned(), n.id);
                }
                Ok(())
            })?;
            walk(&mut s.root, "", &mut |n, path| {
                if protected.remove(path).is_some_and(|id| id != n.id) {
                    return Err("Reordered a linked override or parameter binding".into());
                }
                Ok(())
            })?;
            if !protected.is_empty() {
                return Err("Missing linked override or parameter binding".into());
            }
        } else {
            u.verify(p, &item.stack)?;
        }
    }
    check(&s)?;
    for u in &mut item.uses {
        let mut replacement = instantiate(p, &u.target, &s, counter)?;
        replacement.local = u.local.clone();
        if !u.local.is_empty() {
            let mut old = BTreeMap::new();
            walk(&mut item.stack.root.clone(), "", &mut |n, path| {
                old.insert(path.to_string(), n.behavior.clone());
                Ok(())
            })?;
            walk(&mut s.root.clone(), "", &mut |n, path| {
                if u.local.contains_key(path) && old.get(path) != Some(&n.behavior) {
                    return Err("Override target changed".into());
                }
                Ok(())
            })?;
        }
        let updated = replacement.render(&s)?;
        replacement.target.put(p, updated, false)?;
        *u = replacement;
    }
    item.stack = s;
    Ok(())
}
fn one(ts: &[Target]) -> Result<&Target> {
    match ts {
        [t] => Ok(t),
        _ => Err("Select exactly one source".into()),
    }
}

/// Pure authoring transaction. The caller owns revision checks and undo.
pub fn edit(project: &mut Project, r: &Value) -> Result<()> {
    let action = r["action"].as_str().ok_or("Missing action")?;
    let mut lib = load(project)?;
    let mut p = project.clone();
    let ts: Vec<Target> = match r.get("targets") {
        Some(v) => decode(v)?,
        None => vec![],
    };
    if action == "set" && !ts.is_empty() {
        return Err("Edit the definition without selecting individual targets".into());
    }
    if ts.len() > 512 || (!matches!(action, "delete" | "set") && ts.is_empty()) {
        return Err("Select 1 to 512 targets".into());
    }
    let mut seen = BTreeSet::new();
    for t in &ts {
        if !seen.insert((&t.fixture, t.layer, t.node)) {
            return Err("Duplicate target".into());
        }
    }
    let create = matches!(action, "save" | "consolidate" | "share");
    let id = match r.get("id") {
        Some(Value::String(id)) if valid_id(id) => id.clone(),
        None if create => loop {
            let candidate = mint(&mut lib.next, "stack")?;
            if !lib.items.contains_key(&candidate) {
                break candidate;
            }
        },
        _ => return Err("Missing or invalid saved stack ID".into()),
    };
    if create {
        if lib.items.contains_key(&id) {
            return Err("Definition already exists".into());
        }
        let source = if action == "save" { one(&ts)? } else { &ts[0] };
        let mut stack = source.capture(&p)?;
        if let Some(name) = r.get("name") {
            stack.name = name.as_str().ok_or("Invalid name")?.trim().into();
        }
        check(&stack)?;
        lib.items.insert(
            id.clone(),
            Item {
                stack,
                uses: vec![],
            },
        );
    }
    match action {
        "save" => {}
        "link" | "copy" | "consolidate" | "share" => {
            for t in &ts {
                available(&p, t, &lib)?;
                let item = lib.items.get_mut(&id).ok_or("Unknown definition")?;
                if action == "consolidate" {
                    item.uses.push(consolidate(&p, t, &item.stack)?);
                } else {
                    let u = instantiate(&p, t, &item.stack, &mut lib.next)?;
                    t.put(&mut p, u.render(&item.stack)?, true)?;
                    if matches!(action, "link" | "share") {
                        item.uses.push(u)
                    }
                }
            }
        }
        "set" => {
            let item = lib.items.get_mut(&id).ok_or("Unknown definition")?;
            let path = r["path"].as_str().ok_or("Missing definition path")?;
            let key = r["property"]
                .as_str()
                .ok_or("Missing definition property")?;
            let value = r.get("value").ok_or("Missing definition value")?;
            for u in &item.uses {
                u.verify(&p, &item.stack)?;
            }
            let mut changed = false;
            walk(&mut item.stack.root, "", &mut |n, at| {
                if at == path {
                    if !crate::scenic::node_defaults(n)?.contains_key(key) {
                        return Err("Unknown saved property".into());
                    }
                    if n.drivers.contains_key(key)
                        || n.drivers.keys().any(|k| k.starts_with(&format!("{key}.")))
                    {
                        return Err("Edit the driver of this property instead".into());
                    }
                    n.properties.insert(key.into(), value.clone());
                    changed = true;
                }
                Ok(())
            })?;
            if !changed {
                return Err("Unknown definition path".into());
            }
            check(&item.stack)?;
            for u in &item.uses {
                u.target.put(&mut p, u.render(&item.stack)?, false)?;
            }
        }
        "update" => publish(
            &mut p,
            lib.items.get_mut(&id).ok_or("Unknown definition")?,
            one(&ts)?,
            &mut lib.next,
        )?,
        "unique" | "override" | "reset" => {
            let item = lib.items.get_mut(&id).ok_or("Unknown definition")?;
            for t in ts {
                let index = item
                    .uses
                    .iter()
                    .position(|u| u.matches(&p, &t))
                    .ok_or("Not linked to this definition")?;
                if action == "unique" {
                    item.uses.remove(index);
                    continue;
                }
                let u = &mut item.uses[index];
                u.verify(&p, &item.stack)?;
                let path = r
                    .get("path")
                    .map_or(Some(""), Value::as_str)
                    .ok_or("Invalid path")?;
                let property = r["property"].as_str().ok_or("Missing property")?;
                if !fields(&item.stack.root)
                    .iter()
                    .any(|f| f["path"] == path && f["property"] == property)
                {
                    return Err("Unknown saved property".into());
                }
                if action == "override" {
                    u.local.entry(path.into()).or_default().insert(
                        property.into(),
                        r.get("value").ok_or("Missing override")?.clone(),
                    );
                } else if let Some(props) = u.local.get_mut(path) {
                    props.remove(property);
                    if props.is_empty() {
                        u.local.remove(path);
                    }
                }
                u.target.put(&mut p, u.render(&item.stack)?, false)?;
            }
        }
        "delete" => {
            if !lib
                .items
                .remove(&id)
                .ok_or("Missing definition")?
                .uses
                .is_empty()
            {
                return Err("Detach linked uses before deleting".into());
            }
        }
        _ => return Err("Unknown saved stack action".into()),
    }
    finish(project, p, lib)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn target(i: usize) -> Value {
        json!({"fixture":format!("fixture-{i}"),"layer":0})
    }
    fn request(action: &str, targets: Vec<Value>) -> Value {
        json!({"action":action,"id":"wash","targets":targets})
    }
    fn root(p: &mut Project, i: usize) -> &mut Node {
        &mut p.content.get_mut(&format!("fixture-{i}")).unwrap()[0]
            .as_mut()
            .unwrap()
            .root
    }
    fn set(p: &mut Project, i: usize, v: f64) {
        root(p, i).drivers.get_mut("Value").unwrap().children[0].children[0]
            .properties
            .insert("Period".into(), json!(v));
    }
    fn period(p: &mut Project, i: usize) -> Value {
        root(p, i).drivers["Value"].children[0].children[0].properties["Period"].clone()
    }
    #[test]
    fn five_linked_lights_one_definition() {
        let mut p = Project::demo();
        edit(&mut p, &request("share", (1..=5).map(target).collect())).unwrap();
        let path = "/drivers/Value/children/0/children/0";
        let mut local = request("override", vec![target(3)]);
        local["path"] = json!(path);
        local["property"] = json!("Period");
        local["value"] = json!(3.);
        edit(&mut p, &local).unwrap();
        let mut p: Project = decode(&json!(p)).unwrap();
        let id = root(&mut p, 3).drivers["Value"].children[0].children[0].id;
        assert_eq!(node_path(&p, "wash", "fixture-3", 0, id).unwrap(), path);
        set_node_property(&mut p, "wash", "fixture-3", 0, id, "Period", json!(6.)).unwrap();
        for i in 1..=5 {
            assert_eq!(
                period(&mut p, i),
                if i == 3 { json!(3.) } else { json!(6.) }
            );
        }
        edit(&mut p, &request("link", vec![target(6)])).unwrap();
        assert_eq!(period(&mut p, 6), json!(6.));
        let before = p.clone();
        assert!(
            set_node_property(&mut p, "wash", "fixture-3", 0, id, "Period", json!("bad")).is_err()
        );
        assert_eq!(p, before);
        set(&mut p, 5, 7.);
        let before = p.clone();
        assert!(
            set_node_property(&mut p, "wash", "fixture-1", 0, id, "Period", json!(2.)).is_err()
        );
        assert_eq!(p, before);
    }
    #[test]
    fn publish_first_exposure_to_five_lights() {
        use crate::parameters::{catalogue, promote, Definition, ParameterRef};
        let mut p = Project::demo();
        edit(&mut p, &request("share", (1..=5).map(target).collect())).unwrap();
        let owner = root(&mut p, 1);
        let id = owner.drivers["Value"].children[0].children[0].id;
        let r = ParameterRef {
            instance: "lamp".into(),
            parameter: "speed".into(),
        };
        promote(owner, id, r.clone(), Definition::breathing_speed()).unwrap();
        edit(&mut p, &request("update", vec![target(1)])).unwrap();
        let refs = |p: &Project| {
            catalogue(p)
                .into_iter()
                .map(|d| d.reference)
                .collect::<BTreeSet<_>>()
        };
        let before = refs(&p);
        assert_eq!(before.len(), 5);
        assert!(before.contains(&r));
        for reference in &before {
            let (name, _, property) = linked_parameter(&p, reference).unwrap().unwrap();
            assert_eq!(name, "wash");
            assert_eq!(property, "Period");
        }
        edit(&mut p, &request("update", vec![target(4)])).unwrap();
        assert_eq!(refs(&p), before);
    }
    #[test]
    fn twenty_lamps() {
        let mut p = Project::demo();
        for i in 9..=21 {
            let mut f = p.fixtures[0].clone();
            f.id = format!("fixture-{i}");
            f.address = (i * 3) as _;
            p.content
                .insert(f.id.clone(), p.content["fixture-1"].clone());
            p.fixtures.push(f);
        }
        edit(&mut p, &request("save", vec![target(1)])).unwrap();
        edit(&mut p, &request("link", (2..=21).map(target).collect())).unwrap();
        let mut r = request("override", vec![target(2)]);
        r["path"] = json!("/drivers/Value/children/0/children/0");
        r["property"] = json!("Period");
        r["value"] = json!(3.);
        edit(&mut p, &r).unwrap();
        let ids = all_ids(root(&mut p, 3));
        let mut p: Project = decode(&json!(p)).unwrap();
        set(&mut p, 1, 7.);
        let authored = p.clone();
        edit(&mut p, &request("update", vec![target(1)])).unwrap();
        // Studio can submit all layer edits and metadata as one transaction.
        use crate::{engine::Command, runtime::EngineSession};
        let mut host = EngineSession::new(authored.clone()).unwrap();
        let mut commands = vec![Command::SetAuthoring {
            authoring: p.authoring.clone(),
        }];
        for (fixture, layers) in &p.content {
            if layers != &authored.content[fixture] {
                commands.push(Command::ReplaceLayer {
                    fixture: fixture.clone(),
                    layer: 0,
                    stack: layers[0].clone(),
                });
            }
        }
        let rev = host.command(Command::Batch { commands }, Some(0)).unwrap();
        assert_eq!(host.engine.project(), &p);
        host.command(Command::Undo, Some(rev)).unwrap();
        assert_eq!(host.engine.project(), &authored);
        edit(&mut p, &request("update", vec![target(2)])).unwrap();
        assert_eq!(period(&mut p, 2), json!(3.));
        for i in 3..=21 {
            assert_eq!(period(&mut p, i), json!(7.));
        }
        assert_eq!(all_ids(root(&mut p, 3)), ids);
        r["action"] = json!("reset");
        edit(&mut p, &r).unwrap();
        assert_eq!(period(&mut p, 2), json!(7.));
        set(&mut p, 21, 9.);
        let before = p.clone();
        assert!(edit(&mut p, &request("update", vec![target(1)])).is_err());
        assert_eq!(before, p);
        edit(&mut p, &request("unique", vec![target(21)])).unwrap();
        edit(&mut p, &request("update", vec![target(1)])).unwrap();
        assert_eq!(period(&mut p, 21), json!(9.));
    }
    #[test]
    fn binding_identity_and_subtree() {
        let mut p = crate::instrument_package::breathing_demo().unwrap().project;
        let refs = |p: &Project| {
            crate::parameters::catalogue(p)
                .into_iter()
                .map(|d| d.reference)
                .collect::<Vec<_>>()
        };
        let before = refs(&p);
        assert!(!before.is_empty());
        edit(&mut p, &request("save", vec![target(1)])).unwrap();
        edit(&mut p, &request("link", vec![target(2)])).unwrap();
        edit(&mut p, &request("update", vec![target(1)])).unwrap();
        assert_eq!(refs(&p), before);
        let mut p = Project::demo();
        let mut a = target(1);
        let mut b = target(2);
        a["node"] = json!(root(&mut p, 1).drivers["Value"].children[0].children[0].id);
        b["node"] = json!(root(&mut p, 2).drivers["Value"].children[0].children[0].id);
        edit(&mut p, &request("save", vec![a.clone()])).unwrap();
        edit(&mut p, &request("link", vec![b])).unwrap();
        set(&mut p, 1, 8.);
        edit(&mut p, &request("update", vec![a])).unwrap();
        assert_eq!(period(&mut p, 2), json!(8.));
    }
    #[test]
    fn portable_and_independent() {
        let mut p = Project::demo();
        set(&mut p, 2, 6.);
        let original = p.content.clone();
        edit(&mut p, &request("consolidate", vec![target(1), target(2)])).unwrap();
        assert_eq!(p.content, original);
        let pkg = export(&p, "wash").unwrap();
        assert_eq!(pkg.as_object().unwrap().len(), 3);
        let mut q = Project::demo();
        import(&mut q, &pkg).unwrap();
        assert!(import(&mut q, &pkg).is_err());
        edit(&mut q, &request("copy", vec![target(3)])).unwrap();
        edit(&mut q, &request("delete", vec![])).unwrap();
        assert!(edit(&mut p, &request("delete", vec![])).is_err());
    }
}
