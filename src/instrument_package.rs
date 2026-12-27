//! Restricted native instrument interchange. No filesystem, host or device access.
#[path = "instrument_package/export.rs"]
mod export;

use crate::{
    bundle::Bundle,
    model::{Authoring, Project, Result, Stack},
    parameters::{self, Definition, ParameterEdit, ParameterRef},
    plugins::{component_key, valid_name, Manifest, Registry},
    runtime::EngineSession,
    scenic, surface,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

const KEY: &str = "instrument_packages";
const LIMIT: usize = 1024 * 1024;
pub const BREATHING: &str = include_str!("instrument_package/breathing.json");
pub const FIREFLY: &str = include_str!("instrument_package/firefly.json");

/// Example project only. The package itself never selects a device or a port.
pub fn breathing_demo() -> Result<Bundle> {
    demo(BREATHING)
}

pub fn firefly_demo() -> Result<Bundle> {
    demo(FIREFLY)
}

fn demo(source: &str) -> Result<Bundle> {
    use crate::{
        bindings::{self, Binding, Source, Target},
        performance::banks::{Assignment, Bank, Plan, Plans},
    };
    let instrument = Instrument::decode(source)?;
    let mut host = EngineSession::new(instrument.editable_pair()?)?;
    let mut bindings = Vec::new();
    let mut banks = Vec::new();
    for instance in ["wash-a", "wash-b"] {
        let mut controls = BTreeMap::new();
        for (index, parameter) in instrument.0.interface.preferred_order.iter().enumerate() {
            let control = format!("K{}", index + 1);
            let id = format!("{instance}.{parameter}");
            controls.insert(control.clone(), Assignment::Fixed(id.clone()));
            bindings.push(Binding {
                id,
                source: Source {
                    device: "mpd218".into(),
                    control,
                },
                target: Target::Public(ParameterRef {
                    instance: instance.into(),
                    parameter: parameter.clone(),
                }),
                range: (parameter == "speed").then_some([0.1, 0.8]),
                log: None,
            });
        }
        banks.push(Bank {
            id: instance.into(),
            controls,
        });
    }
    let command = bindings::store(&host.publication().project, bindings)?;
    let revision = host.command(command, Some(0))?;
    Plans {
        version: 1,
        devices: BTreeMap::from([(
            "mpd218".into(),
            Plan {
                pins: BTreeMap::new(),
                banks,
            },
        )]),
    }
    .save(&mut host, revision)?;
    Ok(host.bundle())
}

#[derive(Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Interface {
    version: u32,
    properties: BTreeMap<String, String>,
    definitions: BTreeMap<String, Definition>,
    preferred_order: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    panels: BTreeMap<String, Value>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    interface: Interface,
    manifest: Manifest,
}

/// Validated definition. Instance values belong exclusively to ordinary scene nodes.
pub struct Instrument(Document);

// Constrain the raw graph before even invoking the component compiler. Free-form
// scripts, resource references and host extensions require separate trust decisions.
fn check_graph(graph: &Value, depth: usize) -> Result<()> {
    let (kind, fields) = graph
        .as_object()
        .filter(|m| m.len() == 1)
        .and_then(|m| m.iter().next())
        .ok_or("Expected one native block")?;
    let allowed: &[&str] = match kind.as_str() {
        "Create.Value.LFO" => &["Period", "Type", "Clock mode"],
        "Create.Value.Trigger" => &["Interval", "Randomness", "Hold"],
        "Modify.Value.RandomizeTrigger" => &["Probability", "Seed", "in"],
        "Modify.Value.AttackDecay" => &["Attack", "Decay", "in"],
        "Modify.Value.Map" => &["Source Min", "Source Max", "Minimum", "Maximum", "in"],
        "Modify.Value.MapTo" => &["Minimum", "Maximum", "in"],
        _ => return Err(format!("Unsupported portable block: {kind}")),
    };
    let fields = fields.as_object().ok_or("Expected native properties")?;
    if depth > 16 || fields.keys().any(|k| !allowed.contains(&k.as_str())) {
        return Err("Unsupported portable graph depth or field".into());
    }
    if allowed.contains(&"in") {
        let children = fields
            .get("in")
            .and_then(Value::as_array)
            .filter(|a| a.len() == 1)
            .ok_or("Portable modifier requires one input")?;
        check_graph(&children[0], depth + 1)?;
    }
    for (key, value) in fields {
        if key != "in"
            && !(value.is_number()
                || value
                    .as_str()
                    .and_then(|s| s.strip_prefix('$'))
                    .is_some_and(valid_name))
        {
            return Err(format!("Expected numeric property or binding for {key}"));
        }
    }
    Ok(())
}

impl Instrument {
    pub fn decode(text: &str) -> Result<Self> {
        if text.len() > LIMIT {
            return Err("Instrument exceeds 1 MiB".into());
        }
        let doc: Document = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let [c] = doc.manifest.components.as_slice() else {
            return Err("Expected one component".into());
        };
        let i = &doc.interface;
        let ids: BTreeSet<_> = i.preferred_order.iter().collect();
        let keys: BTreeSet<_> = i.properties.values().collect();
        if i.version != 1
            || i.properties.is_empty()
            || i.properties.len() != i.preferred_order.len()
            || ids != i.properties.keys().collect()
            || ids != i.definitions.keys().collect()
            || keys.len() != ids.len()
            || keys != c.defaults.keys().collect()
            // Public IDs are validated by P1 during materialization. Only
            // implementation keys use the stricter plugin name alphabet.
            || i.properties.values().any(|key| !valid_name(key))
            || c.defaults.values().any(|v| !v.is_number())
            || !c.effect_modes.is_empty()
            || c.domain != "Value"
            || doc.manifest.id == "wled"
        {
            return Err("Expected a version 1 ordered, one-to-one numeric interface".into());
        }
        check_graph(&c.graph, 0)?;
        let instrument = Self(doc);
        instrument.encode()?;
        let registry = instrument.registry()?;
        instrument.materialize(&registry)?;
        for name in instrument.0.interface.panels.keys() {
            if !matches!(name.as_str(), "compact" | "performance") {
                return Err("Unknown instrument panel".into());
            }
            instrument.panel(name, "self")?;
        }
        Ok(instrument)
    }

    pub fn encode(&self) -> Result<String> {
        let text = serde_json::to_string(&self.0).map_err(|e| e.to_string())?;
        if text.len() > LIMIT {
            return Err("Instrument exceeds 1 MiB".into());
        }
        Ok(text)
    }

    fn key(&self) -> String {
        component_key(&self.0.manifest.id, &self.0.manifest.components[0].name)
    }

    fn registry(&self) -> Result<Registry> {
        let m = &self.0.manifest;
        Registry::default().load_json(&m.id, &serde_json::to_string(m).map_err(|e| e.to_string())?)
    }

    /// Recover only the selected definition, excluding project edits and machine state.
    pub fn extract(bundle: &Bundle, id: &str) -> Result<Self> {
        let package = bundle
            .plugins
            .packages
            .get(id)
            .filter(|p| p.manifest.id == id)
            .ok_or_else(|| format!("Missing instrument package: {id}"))?;
        let key = component_key(
            id,
            &package
                .manifest
                .components
                .first()
                .ok_or("Missing component")?
                .name,
        );
        let interface = bundle
            .project
            .authoring
            .as_ref()
            .and_then(|a| a.extra.get(KEY))
            .and_then(|v| v.get(&key))
            .ok_or("Missing instrument interface")?;
        Self::decode(
            &serde_json::json!({"manifest":package.manifest,"interface":interface}).to_string(),
        )
    }

    /// Stage an offline implementation change. Live registry updates remain the
    /// engine's responsibility, including generation and undo history validation.
    pub fn replace_in(&self, bundle: &mut Bundle) -> Result<()> {
        let id = &self.0.manifest.id;
        let current = Self::extract(bundle, id)?;
        if current.key() != self.key()
            || current.0.interface != self.0.interface
            || current.0.manifest.components[0].defaults != self.0.manifest.components[0].defaults
        {
            return Err("Incompatible instrument interface or defaults".into());
        }
        let mut state = bundle.plugins.clone();
        state
            .packages
            .get_mut(id)
            .ok_or("Missing package")?
            .manifest = self.0.manifest.clone();
        let registry = Arc::new(Registry::compile(state.clone())?);
        scenic::with_plugins(registry, || bundle.project.validate())?;
        bundle.plugins = state;
        Ok(())
    }

    fn materialize(&self, registry: &Registry) -> Result<Project> {
        let compiled = registry.component(&self.key()).ok_or("Missing component")?;
        let mut project = Project::demo();
        let component = &self.0.manifest.components[0];
        project.name = match self.0.manifest.id.as_str() {
            "breathing" => "Breathing pair".into(),
            "firefly" => "Firefly Colony".into(),
            _ => format!("{} pair", component.name),
        };
        project.output.enabled = false;
        for layers in project.content.values_mut() {
            layers.fill(None);
        }
        let fixture = "fixture-1";
        project
            .content
            .get_mut(fixture)
            .ok_or("Missing example fixture")?[0] = Some(Stack {
            name: format!("{} A", component.name),
            enabled: true,
            root: (*compiled.root).clone(),
        });
        let i = &self.0.interface;
        for id in &i.preferred_order {
            let mut targets = compiled
                .bindings
                .iter()
                .flat_map(|(node, fields)| fields.iter().map(move |(k, v)| (*node, k, v)))
                .filter(|(_, _, v)| *v == &i.properties[id]);
            let (node, key, _) = targets.next().ok_or("Missing scalar target")?;
            if targets.next().is_some() {
                return Err("Multiple destinations require a macro".into());
            }
            let reference = ParameterRef {
                instance: "wash-a".into(),
                parameter: id.clone(),
            };
            parameters::apply(
                &mut project,
                ParameterEdit::Expose {
                    reference: reference.clone(),
                    fixture: fixture.into(),
                    layer: 0,
                    owner: compiled.root.id,
                    node,
                    definition: i.definitions[id].clone(),
                },
            )?;
            let d = parameters::catalogue(&project)
                .into_iter()
                .find(|d| d.reference == reference)
                .ok_or("Missing exposure")?;
            if d.key != *key || !d.writable || d.value != Some(d.default) {
                return Err(format!("Incompatible binding or public default for {id}"));
            }
        }
        Ok(project)
    }

    /// Explicitly replace one whole instrument layer as one authored edit.
    /// Retain project labels, order and accepted values. Never guess a missing owner.
    pub fn replace_editable(
        &self,
        host: &mut EngineSession,
        instance: &str,
        expected: u64,
    ) -> Result<u64> {
        let frame = host.publication();
        let all = parameters::catalogue(&frame.project);
        let controls: Vec<_> = all
            .iter()
            .filter(|d| d.reference.instance == instance)
            .collect();
        let first = *controls.first().ok_or("Unknown instrument instance")?;
        let old = frame.project.content[&first.fixture][first.layer]
            .as_ref()
            .ok_or("Missing instrument layer")?;
        if first.owner != old.root.id
            || controls.len() != self.0.interface.definitions.len()
            || all.iter().any(|d| {
                d.fixture == first.fixture
                    && d.layer == first.layer
                    && d.reference.instance != instance
            })
        {
            return Err("Expected a single instrument owner for the entire layer".into());
        }
        let meta = old
            .root
            .instrument
            .as_ref()
            .ok_or("Missing instrument owner")?;
        let mut draft = self.materialize(&self.registry()?)?;
        for d in controls {
            let mut def = meta.parameters[d.order].definition.clone();
            let package = self
                .0
                .interface
                .definitions
                .get(&d.reference.parameter)
                .ok_or("Missing public ID")?;
            def.label.clone_from(&package.label);
            if &def != package || !d.writable {
                return Err("Incompatible or driven parameter".into());
            }
            parameters::apply(
                &mut draft,
                ParameterEdit::Set {
                    reference: ParameterRef {
                        instance: "wash-a".into(),
                        parameter: d.reference.parameter.clone(),
                    },
                    value: d.value.ok_or("Missing public value")?,
                },
            )?;
        }
        let mut stack = draft
            .content
            .remove("fixture-1")
            .and_then(|v| v.into_iter().next().flatten())
            .ok_or("Missing template")?;
        // Replacement keeps its public identity. Only rebase a template from a different instance.
        if instance != "wash-a" {
            parameters::remap_copy(&mut stack.root, || Ok(instance.into()))?;
        }
        stack
            .root
            .instrument
            .as_mut()
            .ok_or("Missing template owner")?
            .parameters
            .clone_from(&meta.parameters);
        stack.enabled = old.enabled;
        stack.name.clone_from(&old.name);
        stack.root.bypassed = old.root.bypassed;
        host.command(
            crate::engine::Command::ReplaceLayer {
                fixture: first.fixture.clone(),
                layer: first.layer,
                stack: Some(stack),
            },
            Some(expected),
        )
    }

    pub fn panel(&self, name: &str, instance: &str) -> Result<Stack> {
        fn check(node: &crate::model::Node, interface: &Interface) -> Result<()> {
            for value in ["Target", "X", "Y"]
                .iter()
                .filter_map(|k| node.properties.get(*k))
            {
                let r = surface::target(value)?;
                if r.instance != "self" || !interface.definitions.contains_key(&r.parameter) {
                    return Err("Package panels require a local public parameter".into());
                }
            }
            for child in node.children.iter().chain(node.drivers.values()) {
                check(child, interface)?;
            }
            Ok(())
        }
        let i = &self.0.interface;
        let mut stack = surface::parse(&i.panels.get(name).ok_or("Missing panel")?.to_string())?;
        check(&stack.root, i)?;
        surface::remap_instance(&mut stack, "self", instance)?;
        Ok(stack)
    }

    /// Independent native copies retain the public interface without a plugin registry.
    pub fn editable_pair(&self) -> Result<Project> {
        let panel = ["performance", "compact"]
            .into_iter()
            .find(|n| self.0.interface.panels.contains_key(*n));
        self.pair(panel)
    }

    pub fn editable_pair_with_panel(&self, name: &str) -> Result<Project> {
        self.pair(Some(name))
    }

    fn pair(&self, panel: Option<&str>) -> Result<Project> {
        let mut project = self.materialize(&self.registry()?)?;
        let mut copy = project.content["fixture-1"][0]
            .clone()
            .ok_or("Missing template")?;
        parameters::remap_copy(&mut copy.root, || Ok("wash-b".into()))?;
        copy.name = format!("{} B", self.0.manifest.components[0].name);
        project
            .content
            .get_mut("fixture-2")
            .ok_or("Missing second fixture")?[0] = Some(copy);
        if let Some(name) = panel {
            let mut pair = self.panel(name, "wash-a")?;
            let mut left = pair.root.clone();
            let mut right = self.panel(name, "wash-b")?.root;
            left.behavior = "Column".into();
            right.behavior = "Column".into();
            let mut row = pair.root.clone();
            row.behavior = "Row".into();
            row.children = vec![left, right];
            pair.root.children = vec![row];
            pair.root.reidentify(&mut 1);
            project.authoring = Some(surface::store(project.authoring.as_ref(), pair)?);
        }
        let authoring = project.authoring.get_or_insert_with(|| Authoring {
            version: 1,
            palette: None,
            show: None,
            led: None,
            extra: Default::default(),
        });
        self.remember(authoring, panel.unwrap_or("performance"))?;
        project.validate()?;
        Ok(project)
    }

    /// Linked component version for hosts with a plugin registry.
    pub fn example_pair(&self) -> Result<Bundle> {
        let registry = Arc::new(self.registry()?);
        let mut project = Project::demo();
        project.name = "Instrument pair".into();
        project.output.enabled = false;
        for layers in project.content.values_mut() {
            layers.fill(None);
        }
        let key = self.key();
        scenic::with_plugins(registry.clone(), || -> Result<()> {
            for (fixture, name) in [("fixture-1", "Pulse A"), ("fixture-2", "Pulse B")] {
                project
                    .content
                    .get_mut(fixture)
                    .ok_or("Missing example fixture")?[0] = Some(Stack {
                    enabled: true,
                    name: name.into(),
                    root: scenic::new_node(&key, 1)?,
                });
            }
            Ok(())
        })?;
        project.authoring = Some(Authoring {
            version: 1,
            palette: None,
            show: None,
            led: None,
            extra: BTreeMap::from([(KEY.into(), serde_json::json!({key:self.0.interface}))]),
        });
        Ok(EngineSession::new_with_plugins(project, registry)?.bundle())
    }
}
