use super::*;
use std::collections::BTreeMap;

// Rewrite only typed fixture and spatial references, never labels or script strings.
fn walk(
    n: &mut Node,
    f: &mut impl FnMut(&str) -> Result<Option<String>, String>,
) -> Result<(), String> {
    for key in ["Fixture", "System", "Heat system", "Emitters"] {
        if key != "Fixture" && spatial(n, key).is_none() {
            continue;
        }
        let Some(value) = n.properties.get_mut(key) else {
            continue;
        };
        let fields = match value {
            Value::Array(items) => items.as_mut_slice(),
            v => std::slice::from_mut(v),
        };
        for field in fields {
            let Some(text) = field.as_str().filter(|s| !s.is_empty()) else {
                continue;
            };
            if key == "Fixture" {
                if let Some(mapped) = f(text)? {
                    *field = json!(mapped)
                }
            } else if let Some((owner, l, id)) = parts(text)
                && let Some(mapped) = f(owner)?
            {
                *field = json!(format!("{mapped}/{l}/{id}"));
            }
        }
    }
    for child in n.children.iter_mut().chain(n.drivers.values_mut()) {
        walk(child, f)?
    }
    Ok(())
}
pub(crate) fn remap_branch(doc: &mut Doc, ids: &BTreeMap<String, String>) -> Result<(), String> {
    let p = &mut doc.project;
    let names: BTreeMap<_, _> = p
        .fixtures
        .iter()
        .filter(|f| ids.contains_key(&f.id))
        .map(|f| (f.name.as_str(), f.id.as_str()))
        .collect();
    let mut remap = |key: &str| {
        let id = if p.fixtures.iter().any(|f| f.id == key) {
            key
        } else {
            names.get(key).copied().unwrap_or(key)
        };
        Ok(ids.get(id).cloned())
    };
    for id in ids.values() {
        for stack in p
            .content
            .get_mut(id)
            .into_iter()
            .flatten()
            .flatten()
            .chain(doc.show.manual.get_mut(id))
        {
            walk(&mut stack.root, &mut remap)?;
        }
    }
    Ok(())
}
/// A cross-project paste must never fall back to the destination's namespace.
/// The caller owns a disposable candidate with fresh fixture IDs. Stack-local
/// block IDs are stable because entire stacks travel with their fixtures.
pub(crate) fn import_branch(
    source: &Doc,
    dest: &mut Doc,
    fixtures: &BTreeMap<String, String>,
) -> Result<(), String> {
    let links = Import {
        source: &source.project,
        fixtures,
    };
    for (from, to) in fixtures {
        let original = source
            .project
            .fixtures
            .iter()
            .find(|f| &f.id == from)
            .ok_or_else(|| format!("Missing source fixture {from}"))?;
        if !dest.project.fixtures.iter().any(|f| &f.id == to)
            || dest
                .project
                .fixtures
                .iter()
                .any(|f| &f.id != to && &f.name == to)
        {
            return Err(format!(
                "Choose a unique fixture identity for {}",
                original.name
            ));
        }
        for stack in dest
            .project
            .content
            .get_mut(to)
            .into_iter()
            .flatten()
            .flatten()
            .chain(dest.show.manual.get_mut(to))
        {
            links
                .node(&mut stack.root)
                .map_err(|error| format!("{} · {} · {error}", original.name, stack.name))?;
        }
    }
    Ok(())
}

struct Import<'a> {
    source: &'a Project,
    fixtures: &'a BTreeMap<String, String>,
}
impl Import<'_> {
    fn mapped(&self, id: &str) -> Result<&str, String> {
        self.fixtures.get(id).map(String::as_str).ok_or_else(|| {
            format!(
                "Fixture {id} is outside this assembly. Include it or disconnect the reference."
            )
        })
    }
    fn fixture(&self, key: &str) -> Result<&str, String> {
        let mut matches = self
            .source
            .fixtures
            .iter()
            .filter(|f| f.id == key || f.name == key);
        let first = matches
            .next()
            .ok_or_else(|| format!("Repair missing fixture {key} in the source project"))?;
        if matches.next().is_some() {
            return Err(format!("Rename duplicate fixture {key} or use a unique ID"));
        }
        self.mapped(&first.id)
    }
    fn group(&self, key: &str) -> Result<(), String> {
        let mut found = false;
        for f in &self.source.fixtures {
            if f.groups.iter().any(|g| g == key) {
                self.mapped(&f.id)?;
                found = true;
            }
        }
        if !found {
            return Err(format!(
                "Include the source group {key} or remove its reference"
            ));
        }
        Ok(())
    }
    fn node(&self, n: &mut Node) -> Result<(), String> {
        let behavior = n.behavior.as_str();
        let spec = scenic::catalog()
            .iter()
            .find(|b| b.key == behavior)
            .ok_or_else(|| format!("Replace custom block {behavior} before importing"))?;
        if n.instrument.is_some() || external(behavior) {
            return Err(format!(
                "Detach {behavior} from external inputs or project controls before importing"
            ));
        }
        for key in [
            "Fixture",
            "System",
            "Heat system",
            "Emitters",
            "Group",
            "Cases",
            "Stack",
            "Sequence",
            "Content",
            "Resource",
        ] {
            if n.drivers.contains_key(key) {
                return Err(format!(
                    "Use a fixed {key} reference on {behavior} before importing"
                ));
            }
        }
        let selector = select_block::selector(n);
        if behavior == select_block::SWITCH && n.drivers.contains_key("Mode") {
            return Err("Set a fixed Switch mode before importing".into());
        }
        if let Some(kind) = selector
            && let Some(cases) = n.properties.get_mut("Cases")
        {
            for value in cases
                .as_array_mut()
                .ok_or("Repair Switch cases before importing")?
            {
                if value.is_null() || value == "" {
                    continue;
                }
                let key = value
                    .as_str()
                    .ok_or("Repair Switch references before importing")?;
                if kind == "Fixture" {
                    *value = json!(self.mapped(key)?);
                } else {
                    self.group(key)?;
                }
            }
        }
        for key in [
            "Fixture",
            "Group",
            "System",
            "Heat system",
            "Emitters",
            "Sequence",
            "Stack",
            "Content",
            "Resource",
        ] {
            let spatial_kind = spatial(n, key);
            let Some(mut value) = n
                .properties
                .get(key)
                .or_else(|| spec.defaults.get(key))
                .cloned()
            else {
                continue;
            };
            if key == "Group" && behavior == select_block::SWITCH && selector != Some("Group") {
                continue;
            }
            let fields = if key == "Emitters" {
                value
                    .as_array_mut()
                    .ok_or("Repair emitter links before importing")?
                    .as_mut_slice()
            } else {
                std::slice::from_mut(&mut value)
            };
            for field in fields {
                let key_value = field
                    .as_str()
                    .ok_or_else(|| format!("Invalid {key} on {behavior}"))?;
                if key_value.is_empty() {
                    if behavior == "Light.Receiver" && key == "Fixture" {
                        return Err(
                            "Select a specific emitter fixture before importing a receiver".into(),
                        );
                    }
                    continue;
                }
                if let Some(kind) = spatial_kind {
                    let (old, layer, id) = parts(key_value)
                        .filter(|_| {
                            resolve(self.source, key_value)
                                .is_some_and(|node| node.behavior == kind)
                        })
                        .ok_or_else(|| {
                            format!("Repair {key} link {key_value} in the source project")
                        })?;
                    let mapped = self.mapped(old)?;
                    *field = json!(format!("{mapped}/{layer}/{id}"));
                } else if key == "Fixture" {
                    *field = json!(self.fixture(key_value)?);
                } else if key == "Group" {
                    self.group(key_value)?;
                } else {
                    return Err(format!(
                        "Detach external {key} link {key_value} from {behavior} before importing"
                    ));
                }
            }
            if n.properties.get(key).or_else(|| spec.defaults.get(key)) != Some(&value) {
                n.properties.insert(key.into(), value);
            }
        }
        for child in n.children.iter_mut().chain(n.drivers.values_mut()) {
            self.node(child)?;
        }
        for preset in n.effect_presets.values_mut() {
            for driver in preset.drivers.values_mut() {
                self.node(driver)?;
            }
        }
        Ok(())
    }
}

fn external(key: &str) -> bool {
    [
        "Assign.",
        "Global.",
        "Script.",
        "Setup.",
        "Create.Value.Controller.",
        "Create.Value.OSC",
        "Create.Value.Audio.",
        "Create.Color.Audio.",
    ]
    .iter()
    .any(|p| key.starts_with(p))
        || matches!(
            key,
            "Modify.Memorize"
                | "Create.Remote"
                | "Create.Color.OSC"
                | "Create.Color.Global"
                | "Create.Color.Primary"
                | "Create.Color.External"
                | "Create.Value.Global"
                | "Create.Value.Control"
                | "Create.Value.Keyboard"
                | "Create.Value.XBox"
                | "Create.Value.System.FileExists"
                | "Create.Audio.Input"
                | "Create.Audio.Sample"
                | "Create.Color.Flash.Beat"
                | "Filter.Audio.Power"
                | "Create.Value.SequenceIndex"
                | "Create.Reference.SequenceOffset"
                | "Test.Widgets.FilePicker"
        )
}

#[cfg(test)]
mod import_tests {
    use super::*;

    #[test]
    fn source_fixture_names_drivers_switches_and_spatial_paths_remap() {
        let mut source = Studio::new().doc.clone();
        let sender = crate::builder::add_spot(&mut source, [0.; 3]).unwrap();
        let name = source.project.fixtures.last().unwrap().name.clone();
        let receiver = crate::builder::add_spot(&mut source, [1.; 3]).unwrap();
        let mut dest = source.clone();
        let copied = crate::builder::add_spot(&mut dest, [0.; 3]).unwrap();
        let follower = crate::builder::add_spot(&mut dest, [0.; 3]).unwrap();
        let ids = BTreeMap::from([
            (sender.clone(), copied.clone()),
            (receiver.clone(), follower.clone()),
        ]);
        let mut fire = crate::operator::basic([0.; 3]).unwrap();
        fire.root = scenic::new_node(FIRE, 17).unwrap();
        source.project.content.get_mut(&sender).unwrap()[0] = Some(fire.clone());
        dest.project.content.get_mut(&copied).unwrap()[0] = Some(fire);
        let mut switch = scenic::new_node(select_block::SWITCH, 1).unwrap();
        switch.properties.insert("Mode".into(), json!(2));
        switch
            .properties
            .insert("Cases".into(), json!([sender, null]));
        let mut distance = scenic::new_node("Spatial.Distance", 2).unwrap();
        distance.properties.insert("Fixture".into(), json!(name));
        switch.drivers.insert("Index".into(), distance);
        let mut sample = scenic::new_node("Spatial.Sample.Fire", 3).unwrap();
        sample
            .properties
            .insert("System".into(), json!(format!("{sender}/0/17")));
        switch.children.push(sample);
        let mut stack = crate::operator::basic([1.; 3]).unwrap();
        stack.root = switch;
        source.show.manual.insert(receiver.clone(), stack.clone());
        dest.show.manual.insert(follower.clone(), stack);
        let mut partial = dest.clone();
        assert!(
            import_branch(
                &source,
                &mut partial,
                &BTreeMap::from([(receiver.clone(), follower.clone())])
            )
            .unwrap_err()
            .contains("outside")
        );
        import_branch(&source, &mut dest, &ids).unwrap();
        let n = &dest.show.manual[&follower].root;
        assert_eq!(n.properties["Cases"], json!([copied, null]));
        assert_eq!(n.drivers["Index"].properties["Fixture"], json!(copied));
        assert_eq!(n.children[0].properties["System"], format!("{copied}/0/17"));
        assert_eq!(
            source.show.manual[&receiver].root.properties["Cases"],
            json!([sender, null])
        );
    }

    #[test]
    fn refuse_implicit_receivers_and_external_bindings_in_drivers() {
        let mut source = Studio::new().doc.clone();
        let lamp = crate::builder::add_spot(&mut source, [0.; 3]).unwrap();
        let mut dest = source.clone();
        let copy = crate::builder::add_spot(&mut dest, [1.; 3]).unwrap();
        let ids = BTreeMap::from([(lamp, copy.clone())]);
        import_branch(&source, &mut dest, &ids).unwrap();
        for key in ["Light.Receiver", "Create.Value.Global"] {
            let mut stack = crate::operator::basic([0.; 3]).unwrap();
            stack
                .root
                .drivers
                .insert("Value".into(), scenic::new_node(key, 4).unwrap());
            dest.show.manual.insert(copy.clone(), stack);
            assert!(import_branch(&source, &mut dest, &ids).is_err());
        }
    }
}

pub(crate) fn check_branch_removal(doc: &Doc, removed: &BTreeSet<String>) -> Result<(), String> {
    if removed.is_empty() {
        return Ok(());
    }
    let p = &doc.project;
    // Receiver filters may match a virtual emitter by channel alone. Include
    // driver subtrees, and only compare surviving receivers with deleted sources.
    fn channels(n: &Node, out: &mut BTreeSet<String>) {
        if n.behavior == "Light.Emitter" {
            out.insert(
                n.properties
                    .get("Channel")
                    .and_then(Value::as_str)
                    .unwrap_or("default")
                    .to_owned(),
            );
        }
        for child in n.children.iter().chain(n.drivers.values()) {
            channels(child, out);
        }
    }
    let mut deleted_channels = BTreeSet::new();
    for source in removed
        .iter()
        .filter_map(|id| p.content.get(id))
        .flatten()
        .flatten()
    {
        channels(&source.root, &mut deleted_channels);
    }
    fn implicit(n: &Node, channels: &BTreeSet<String>, removed: &BTreeSet<String>) -> bool {
        if n.behavior == "Light.Receiver"
            && n.properties
                .get("Fixture")
                .and_then(Value::as_str)
                .unwrap_or("")
                .is_empty()
            && !channels.is_empty()
        {
            let channel = n
                .properties
                .get("Channel")
                .and_then(Value::as_str)
                .unwrap_or("default");
            if channel.is_empty() || channels.contains(channel) {
                return true;
            }
        }
        if select_block::selector(n) == Some("Fixture")
            && n.properties
                .get("Cases")
                .and_then(Value::as_array)
                .is_some_and(|cases| {
                    cases
                        .iter()
                        .filter_map(Value::as_str)
                        .any(|v| removed.contains(v))
                })
        {
            return true;
        }
        n.children
            .iter()
            .chain(n.drivers.values())
            .any(|c| implicit(c, channels, removed))
    }
    let check = |stack: &Stack| {
        if implicit(&stack.root, &deleted_channels, removed) {
            return Err(format!(
                "{} still uses a removed fixture. Disconnect its receiver or switch first.",
                stack.name
            ));
        }
        walk(&mut stack.root.clone(), &mut |key| {
            if let Some(target) = fixture(p, key)
                && removed.contains(&target.id)
            {
                return Err(format!(
                    "{} still uses {}. Disconnect it first.",
                    stack.name, target.name
                ));
            }
            Ok(None)
        })
    };
    for s in p
        .content
        .iter()
        .filter(|(id, _)| !removed.contains(*id))
        .flat_map(|(_, layers)| layers.iter().flatten())
        .chain(p.director.iter().flatten())
        .chain(
            doc.show
                .manual
                .iter()
                .filter(|(id, _)| !removed.contains(*id))
                .map(|(_, s)| s),
        )
        .chain(
            doc.show
                .original
                .iter()
                .filter(|(id, _)| !removed.contains(*id))
                .filter_map(|(_, s)| s.as_ref()),
        )
    {
        check(s)?;
    }
    for cue in &doc.show.cues {
        for (id, item) in &cue.items {
            if removed.contains(id) {
                continue;
            }
            match item {
                operator::CueTarget::Layers { layers, .. } => {
                    for stack in layers.iter().flatten() {
                        check(stack)?
                    }
                }
                operator::CueTarget::Attributes(stack) => check(stack)?,
            }
        }
    }
    Ok(())
}
