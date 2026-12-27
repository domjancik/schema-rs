//! Export one authored owner, never the whole project or engine session.
use super::*;
use crate::model::Node;
use serde_json::json;

const TEMPLATES: &str = "instrument_templates";

// Only identity and the unused layout need to survive outside the native graph.
// Edited controls, defaults, graph fields and active layout come from the project.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Template {
    version: u32,
    instances: BTreeSet<String>,
    id: String,
    package_version: String,
    component: String,
    description: String,
    category: String,
    properties: BTreeMap<String, String>,
    active: String,
    alternate: BTreeMap<String, Value>,
}

impl Instrument {
    pub(super) fn remember(&self, authoring: &mut Authoring, active: &str) -> Result<()> {
        let m = &self.0.manifest;
        let c = &m.components[0];
        let mut alternate = self.0.interface.panels.clone();
        alternate.remove(active);
        let template = Template {
            version: 1,
            instances: BTreeSet::from(["wash-a".into(), "wash-b".into()]),
            id: m.id.clone(),
            package_version: m.version.clone(),
            component: c.name.clone(),
            description: c.description.clone(),
            category: c.category.clone(),
            properties: self.0.interface.properties.clone(),
            active: active.into(),
            alternate,
        };
        authoring.extra.insert(TEMPLATES.into(), json!(template));
        authoring.validate()
    }

    /// Use the authored scalar bases as defaults for the new package.
    /// Rebind by P1 anchors even when labels, order or numeric node IDs changed.
    pub fn from_editable(project: &Project, instance: &str) -> Result<Self> {
        parameters::validate(project.content.values().flatten().flatten())?;
        let controls = parameters::catalogue(project);
        let first = controls
            .iter()
            .find(|d| d.reference.instance == instance)
            .ok_or("Unknown instrument instance")?;
        let stack = project.content[&first.fixture][first.layer]
            .as_ref()
            .ok_or("Missing layer")?;
        scenic::validate(stack)?;
        if !stack.enabled
            || stack.root.id != first.owner
            || controls.iter().any(|d| {
                d.fixture == first.fixture
                    && d.layer == first.layer
                    && d.reference.instance != instance
            })
        {
            return Err("Export requires one enabled root instrument per layer".into());
        }
        let template = project
            .authoring
            .as_ref()
            .and_then(|a| a.extra.get(TEMPLATES))
            .map(|v| serde_json::from_value::<Template>(v.clone()))
            .transpose()
            .map_err(|e| e.to_string())?
            .filter(|t| t.instances.contains(instance));
        let template = template.unwrap_or_else(|| Template {
            version: 1,
            instances: Default::default(),
            id: "authored".into(),
            package_version: "1.0.0".into(),
            component: "Instrument".into(),
            description: "Native instrument".into(),
            category: "Plugin".into(),
            properties: Default::default(),
            active: "performance".into(),
            alternate: Default::default(),
        });
        if template.version != 1
            || !matches!(template.active.as_str(), "performance" | "compact")
            || template.alternate.contains_key(&template.active)
        {
            return Err("Incompatible instrument template metadata".into());
        }
        let mut panels = template.alternate;
        if let Some(mut panel) = surface::load(project.authoring.as_ref())? {
            if isolate(&mut panel.root, instance)? {
                // Remove only the row/column wrapper created by pair(). This
                // prevents another nesting level on each import/export cycle.
                let children = &mut panel.root.children;
                if children.len() == 1
                    && children[0].behavior == "Row"
                    && children[0].children.len() == 1
                    && children[0].children[0].behavior == "Column"
                {
                    *children = std::mem::take(&mut children[0].children[0].children);
                }
                surface::remap_instance(&mut panel, instance, "self")?;
                panels.insert(
                    template.active,
                    serde_yaml::from_str(&scenic::encode(&panel)?).map_err(|e| e.to_string())?,
                );
            }
        }
        let mut interface = Interface {
            version: 1,
            properties: BTreeMap::new(),
            definitions: BTreeMap::new(),
            preferred_order: vec![],
            panels,
        };
        let mut defaults = BTreeMap::new();
        let mut reserved = template
            .properties
            .values()
            .cloned()
            .collect::<BTreeSet<_>>();
        let mut fresh = (1..).map(|n| format!("Control{n}"));
        let mut graph = stack.clone();
        let owner = stack
            .root
            .instrument
            .as_ref()
            .ok_or("Missing root metadata")?;
        for d in controls.iter().filter(|d| d.reference.instance == instance) {
            if !d.writable {
                return Err(d.reason.clone().unwrap_or("Unwritable control".into()));
            }
            let parameter = &d.reference.parameter;
            let property = match template.properties.get(parameter) {
                Some(key) => key.clone(),
                None => fresh
                    .find(|key| reserved.insert(key.clone()))
                    .ok_or("Too many properties")?,
            };
            let mut definition = owner.parameters[d.order].definition.clone();
            definition.default = d.value.ok_or("Missing parameter value")?;
            let node = graph
                .root
                .find_mut(d.node.ok_or("Missing target")?)
                .ok_or("Missing target node")?;
            let base = node.properties.get_mut(&d.key).ok_or("Missing property")?;
            if !base.is_number() || defaults.contains_key(&property) {
                return Err("Expected one numeric base per public parameter".into());
            }
            defaults.insert(
                property.clone(),
                std::mem::replace(base, json!(format!("${property}"))),
            );
            interface.preferred_order.push(parameter.clone());
            interface.properties.insert(parameter.clone(), property);
            interface.definitions.insert(parameter.clone(), definition);
        }
        fn clear(node: &mut Node) -> Result<()> {
            if node.bypassed
                || !node.drivers.is_empty()
                || !node.driver_ranges.is_empty()
                || !node.effect_presets.is_empty()
            {
                return Err(format!(
                    "Cannot package bypass, drivers or presets on {}",
                    node.behavior
                ));
            }
            node.instrument = None;
            for child in &mut node.children {
                clear(child)?;
            }
            Ok(())
        }
        clear(&mut graph.root)?;
        let mut encoded: Value =
            serde_yaml::from_str(&scenic::encode(&graph)?).map_err(|e| e.to_string())?;
        let document = json!({"interface":interface,"manifest":{
            "api_version":1,"id":template.id,"version":template.package_version,
            "components":[{"name":template.component,"category":template.category,"description":template.description,
            "defaults":defaults,"graph":encoded["stack"].take()}]
        }});
        Self::decode(&document.to_string())
    }
}

// Keep matching leaves in authored order. A mixed XY or read driver cannot
// be separated from its widget without changing the author's intent.
fn isolate(node: &mut Node, instance: &str) -> Result<bool> {
    if node.children.is_empty() {
        let mut owners = BTreeSet::new();
        for n in std::iter::once(&*node).chain(node.drivers.values()) {
            for value in ["Target", "X", "Y"]
                .iter()
                .filter_map(|k| n.properties.get(*k))
            {
                owners.insert(surface::target(value)?.instance);
            }
        }
        if owners.contains(instance) && owners.len() > 1 {
            return Err("Surface widget spans multiple instruments".into());
        }
        return Ok(owners.contains(instance));
    }
    for mut child in std::mem::take(&mut node.children) {
        if isolate(&mut child, instance)? {
            node.children.push(child);
        }
    }
    Ok(!node.children.is_empty())
}
