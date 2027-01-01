//! A planner can only return data. Validation and mutation stay in Rust.
use super::*;
use std::sync::mpsc::{Receiver, channel};

pub(super) type Response = Receiver<Result<Plan, String>>;
const INSPECTION_NODES: usize = 256;
const REQUEST_BYTES: usize = 1_800_000;
pub(super) fn context(
    d: &Doc,
    prompt: &str,
    scope: &Scope,
    history: &[Turn],
    pending: bool,
) -> Value {
    fn blocks(
        node: &Node,
        route: Option<(&str, u64)>,
        editable: bool,
        in_stack: bool,
        out: &mut Vec<Value>,
    ) {
        if out.len() > INSPECTION_NODES {
            return;
        }
        let props = node
            .properties
            .iter()
            .filter(|(_, v)| {
                v.is_boolean()
                    || v.is_number()
                    || v.as_str()
                        .is_some_and(|s| s.starts_with('#') && s.len() <= 9)
                    || v.as_array()
                        .is_some_and(|a| a.len() <= 4 && a.iter().all(Value::is_number))
            })
            .collect::<BTreeMap<_, _>>();
        let scalar = node
            .properties
            .keys()
            .filter(|key| blocks::scalar(node, key))
            .collect::<Vec<_>>();
        out.push(json!({"id":node.id,"behavior":node.behavior,"properties":props,"bypassed":node.bypassed,
   "numericTargets":scalar,"ranges":node.driver_ranges,
   "driverOf":route,"driven":node.drivers.keys().collect::<Vec<_>>(),"inputs":node.children.iter().map(|n|n.id).collect::<Vec<_>>() }));
        if !node.vector_ranges.is_empty() {
            out.last_mut().unwrap()["vectorRanges"] = json!(node.vector_ranges);
        }
        if editable {
            let mut edits = blocks::describe(node, in_stack, out.len() == 1);
            let mut controls = serde_json::Map::new();
            for (key, _) in crate::select_block::parameters(node) {
                let Some((kind, options, _)) = schema_rs::parameters::property_info(node, &key)
                else {
                    continue;
                };
                if !matches!(kind, "bool" | "integer" | "float" | "color" | "enum") {
                    continue;
                }
                let reason = if node.drivers.contains_key(&key)
                    || node
                        .drivers
                        .keys()
                        .any(|k| k.starts_with(&format!("{key}.")))
                {
                    Some("driven")
                } else if !crate::select_block::active(node, &key) {
                    Some("inactive")
                } else if schema_rs::parameters::suggest_definition(node, &key).is_none() {
                    Some("unavailable")
                } else {
                    None
                };
                let mut meta = json!({"kind":kind,"writable":reason.is_none()});
                if let Some(reason) = reason {
                    meta["reason"] = json!(reason)
                }
                if !options.is_empty() {
                    meta["options"] = json!(options)
                }
                controls.insert(key, meta);
            }
            if !controls.is_empty() {
                edits["controls"] = Value::Object(controls);
            }
            out.last_mut().unwrap()["edits"] = edits;
        }
        for n in &node.children {
            blocks(n, None, editable, in_stack, out)
        }
        for (name, n) in &node.drivers {
            blocks(n, Some((name, node.id)), editable, false, out)
        }
    }
    let mut fixtures = vec![];
    let mut trees = vec![];
    for f in &d.project.fixtures {
        let layers = d
            .project
            .content
            .get(&f.id)
            .filter(|_| !scope.selected_only || scope.fixtures.contains(&f.id));
        let mut summary = vec![];
        if let Some(layers) = layers {
            for (i, stack) in layers.iter().take(3).enumerate() {
                if let Some(stack) = stack {
                    let mut nodes = vec![];
                    blocks(
                        &stack.root,
                        None,
                        scope.stack_access(d, &f.id).is_ok(),
                        true,
                        &mut nodes,
                    );
                    let truncated = nodes.len() > INSPECTION_NODES;
                    nodes.truncate(INSPECTION_NODES);
                    let bases = crate::base_colors::colors(&stack.root);
                    let colors=bases.iter().take(4).map(|n|json!({"node":n.id,"color":n.properties.get("Color").and_then(Value::as_str).filter(|s|crate::base_colors::rgb(s)),"driven":n.drivers.contains_key("Color")})).collect::<Vec<_>>();
                    let mut layer = json!({"layer":i+1,"name":stack.name,"root":stack.root.behavior,"enabled":stack.enabled,"baseCount":bases.len(),"bases":colors});
                    if nodes[0]["edits"]["graph"] == true {
                        layer["rootId"] = json!(stack.root.id);
                        layer["graph"] = json!(true);
                    }
                    summary.push(layer);
                    trees.push(json!({"id":f.id,"layer":i+1,"nodes":nodes,"truncated":truncated}));
                }
            }
        }
        let mut item = json!({"id":f.id,"name":f.name,"position":f.position,"rotation":f.rotation,
    "virtual":f.pixel_positions.is_empty(),"layers":summary});
        if !f.pixel_positions.is_empty() {
            let angle = d
                .project
                .scene
                .fixture_node(&f.id)
                .map(|_| crate::builder::angle(&d.project, &f.id));
            let rotation = crate::capture::rotation(V::from_array(f.rotation.map(|x| x as f32)));
            let (dir, spread) = crate::gpu::beam_axis(rotation, angle);
            item["beamDirection"] = json!(dir.to_array());
            item["angle"] = json!(angle.unwrap_or_else(|| 2. * spread.atan().to_degrees()));
        }
        fixtures.push(item);
    }
    let scene = d
        .project
        .scene
        .nodes
        .iter()
        .filter(|(_, n)| scope.builder || n.fixture.is_some() || n.kind == "group")
        .map(|(id, n)| {
            let mut item = json!({"id":id,"kind":n.kind,"name":n.name,"fixture":n.fixture,
                "parent":n.parent,"world":d.project.scene.world(id).ok()});
            if scope.builder {
                if crate::builder::finish::supported(n) && n.data["hidden"]!=true
                    && let Ok(world)=d.project.scene.world(id)
                    && let Ok(mut size)=crate::construction::top_bounds(d,n)
                    && size.iter().all(|x|*x>0.) {
                    if matches!(n.kind.as_str(),"dome"|"shell"){size=[2.4,1.2,2.4];}
                    let [w,h,z]=size.map(|v|v as f32);
                    let (lo,hi)=crate::scenery::Model::instance_bounds(crate::construction::mat(world),v(-w/2.,0.,-z/2.),v(w/2.,h,z/2.));
                    item["placementBounds"]=json!({"min":lo.to_array(),"max":hi.to_array(),"center":((lo+hi)*0.5).to_array()});
                }
                item["finish"] = json!(
                    crate::builder::finish::current(n)
                        .map(|i| crate::builder::finish::FINISHES[i].key)
                );
            }
            item
        })
        .collect::<Vec<_>>();
    // History receipts can name deleted or now out-of-scope objects. They are
    // private to the editor. The provider gets the usual conversational fields.
    let mut recent = history
        .iter()
        .rev()
        .filter(|t| t.publishable() || pending && t.pending())
        .take(8)
        .map(|t| json!({"prompt":t.prompt,"reply":t.reply,"status":t.status}))
        .collect::<Vec<_>>();
    recent.reverse();
    let stacks: Vec<_> = d
        .project
        .fixtures
        .iter()
        .filter(|f| scope.stack_access(d, &f.id).is_ok())
        .map(|f| &f.id)
        .collect();
    let mut request = json!({"prompt":prompt,"history":recent,
   "context":{"hierarchy":true,"draftRefs":true,"actionBatches":true,"batchRepair":true,"topSides":scope.builder,"allowOnce":true,"permissions":scope,"pending":pending,"fixtures":fixtures,"objects":scene,"effects":managed::cues(d),
   "selection":{"fixtures":scope.fixtures,"object":scope.object},
   "lightingTargets":if scope.lighting {scope.targets(d)} else {vec![]},
   "stackTargets":stacks,"virtualRemoval":true,"sharedSurface":1,"typedSurface":1,
   "sources":spatial::inspect_sources(d,scope),"active":{"fixture":d.fixture,"layer":d.layer+1,"node":d.selection}},
   "editorCommands":crate::commands::catalog().iter()
       .filter(|e|!stacks.is_empty() && matches!(e.id.as_str(),"keyinsert"|"keywrap"|"keymove"|"duplicate"|"bypass"|"remove:one"|"blockmenu"|"drivers"|"keystack"))
       .map(|e|(&e.id,&e.name)).collect::<BTreeMap<_,_>>(),
   "blockCatalog":blocks::catalog(),"trees":trees});
    // The separate authentication field is added only after this step.
    request["context"]["aimAt"] = json!(true);
    // Help for the designer only. Never export action IDs or user-entered arguments.
    let commands: Vec<_> = super::slash::COMMANDS
        .iter()
        .filter(|entry| {
            entry.0 != super::slash::Command::Copy
                || cfg!(any(target_os = "windows", target_arch = "wasm32"))
        })
        .map(|(_, id, description)| json!({"name":format!("/{id}"),"description":description}))
        .collect();
    request["context"]["localCommands"] = Value::Array(commands);
    request["context"]["studioCommands"] = json!(1);
    request["context"]["savedStacks"] = json!(1);
    request["context"]["savedReferences"] = json!(1);
    request["savedCatalog"] = saved_stacks::context(d, scope);
    // Review targets can be proposed, but never count as writable targets.
    if !scope.lighting || !scope.emitters {
        let review = scope.approved(&["Lighting", "Emitters"].into_iter().collect());
        let targets: Vec<_> = d
            .project
            .fixtures
            .iter()
            .filter(|f| review.stack_access(d, &f.id).is_ok() && !stacks.contains(&&f.id))
            .map(|f| &f.id)
            .collect();
        request["context"]["reviewTargets"] = json!(targets);
    }
    request["context"]["master"] = json!(d.project.dimming.master);
    privacy::mask(&mut request);
    request
}
// Preserve at least the previous 48-node window for every inspected layer.
// Shrink only expanded trees when a large rig exceeds the hosted byte limit.
fn request_body(mut data: Value) -> Result<String, String> {
    for limit in [INSPECTION_NODES, 128, 64, 48] {
        if limit < INSPECTION_NODES {
            for tree in data["trees"].as_array_mut().unwrap() {
                let nodes = tree["nodes"].as_array_mut().unwrap();
                if nodes.len() > limit {
                    nodes.truncate(limit);
                    tree["truncated"] = json!(true);
                }
            }
        }
        let body = data.to_string();
        if body.len() <= REQUEST_BYTES {
            return Ok(body);
        }
    }
    Err("Project is too large for AI inspection. Select fewer lights or use Local recipes.".into())
}

#[cfg(test)]
mod inspection_tests {
    use super::*;

    #[test]
    fn local_help_matches_registered_commands_without_exposing_actions() {
        let s = Studio::new();
        let data = context(&s.doc, "Help", &Scope::from_studio(&s), &[], false);
        let commands = data["context"]["localCommands"].as_array().unwrap();
        let mut expected = Vec::new();
        for &(_, id, description) in crate::stagehand::slash::COMMANDS {
            if id != "copy" || cfg!(any(target_os = "windows", target_arch = "wasm32")) {
                expected.push(json!({"name":format!("/{id}"),"description":description}));
            }
        }
        assert_eq!(commands, &expected);
        assert!(commands.iter().any(|c| c["name"] == "/help"));
    }

    #[test]
    fn inspect_past_the_old_limit_and_flag_bounded_trees() {
        let s = Studio::new();
        let mut d = s.doc.clone();
        let f = d.fixture.clone();
        d.switch(f.clone(), 0);
        let mut root = scenic::new_node("Combine.Add", 1).unwrap();
        for id in 2..=257 {
            root.children
                .push(scenic::new_node("Create.Color", id).unwrap());
        }
        d.set_root(Some(root)).unwrap();
        let data = context(&d, "inspect", &Scope::from_studio(&s), &[], false);
        let tree = data["trees"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["id"] == f && t["layer"] == 1)
            .unwrap();
        assert_eq!(tree["nodes"][127]["id"], 128);
        assert_eq!(data["context"]["typedSurface"], 1);
        let controls = &tree["nodes"][127]["edits"]["controls"];
        assert_eq!(controls["Color"]["kind"], "color");
        assert_eq!(controls["Dim by incoming value"]["kind"], "bool");
        assert_eq!(tree["nodes"].as_array().unwrap().len(), INSPECTION_NODES);
        assert_eq!(tree["truncated"], true);
    }

    #[test]
    fn oversized_inspection_keeps_small_layers_and_marks_only_shortened_lists() {
        let nodes = vec![json!({"data":"x".repeat(8000)}); 256];
        let body = request_body(json!({"trees":[{"nodes":nodes,"truncated":false},
            {"nodes":[{"id":9}],"truncated":false}]}))
        .unwrap();
        assert!(body.len() <= REQUEST_BYTES);
        let data: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(data["trees"][0]["nodes"].as_array().unwrap().len(), 128);
        assert_eq!(data["trees"][0]["truncated"], true);
        assert_eq!(
            data["trees"][1],
            json!({"nodes":[{"id":9}],"truncated":false})
        );
    }
}

pub(super) fn start(
    studio: &Studio,
    d: &Doc,
    prompt: &str,
    scope: &Scope,
    history: &[Turn],
    pending: bool,
) -> Result<Response, String> {
    let mut data = context(d, prompt, scope, history, pending);
    let hints = &studio.stagehand.hints.sent;
    data["context"]["focusHints"] = hints.clone();
    privacy::mask(&mut data["context"]["focusHints"]);
    if hints.get("block").is_none() {
        data["context"].as_object_mut().unwrap().remove("active");
    }
    if hints.get("selection").is_none() {
        data["context"].as_object_mut().unwrap().remove("selection");
    }
    data["context"]["revision"] = json!(studio.serial);
    if let Some(draft) = &studio.stagehand.draft {
        data["context"]["draftSummary"] = json!({"revision":draft.revision,"changeCount":draft.impact.len(),"toolCount":draft.tools.len()});
    }
    if let Some(issue) = &studio.stagehand.validation {
        data["context"]["validation"] = issue.clone();
        privacy::mask(&mut data["context"]["validation"]);
    }
    if hints.get("block").is_some()
        && capture::allowed(d, scope)
        && studio.stagehand.window_target == Some((d.fixture.clone(), d.layer, d.selection))
    {
        data["context"]["animation"] = json!({"fixture":d.fixture,"layer":d.layer+1,"block":d.selection,"remaining":2usize.saturating_sub(studio.stagehand.windows.len()),"measurements":studio.stagehand.windows});
        privacy::mask(&mut data["context"]["animation"]);
    }
    if scope.builder {
        data["context"]["grid"] = studio.builder_grid_context();
    }
    let invite =
        invite().ok_or("AI needs a Stagehand invite. Open an invite link or use Local recipes.")?;
    data["invite"] = json!(invite);
    let body = request_body(data)?;
    let (sender, rx) = channel();
    #[cfg(target_arch = "wasm32")]
    wasm_bindgen_futures::spawn_local(async move {
        let _ = sender.send(send(body).await);
    });
    #[cfg(not(target_arch = "wasm32"))]
    {
        let url = std::env::var("STAGEHAND_URL")
            .map_err(|_| "Set STAGEHAND_URL to the trusted Stagehand API or use Local recipes.")?;
        if !(url.starts_with("https://") || url.starts_with("http://127.0.0.1:")) {
            return Err("Stagehand requires HTTPS or loopback.".into());
        }
        std::thread::spawn(move || {
            let _ = sender.send(send(&url, body));
        });
    }
    Ok(rx)
}
fn invite() -> Option<String> {
    #[cfg(target_arch = "wasm32")]
    let invite = web_sys::window()?
        .session_storage()
        .ok()??
        .get_item("temple.invite")
        .ok()??;
    #[cfg(not(target_arch = "wasm32"))]
    let invite = std::env::var("STAGEHAND_INVITE").ok()?;
    (!invite.trim().is_empty()).then_some(invite)
}
pub(super) fn available() -> bool {
    #[cfg(not(target_arch = "wasm32"))]
    if std::env::var("STAGEHAND_URL").is_err() {
        return false;
    }
    invite().is_some()
}
fn parse(text: &str, status: u16) -> Result<Plan, String> {
    let value: Value = serde_json::from_str(text)
        .map_err(|_| "Stagehand service unavailable. Use Local recipes.")?;
    if status != 200 || value.get("error").is_some() {
        return Err(short(
            value["error"]
                .as_str()
                .unwrap_or("Stagehand couldn't draft these edits."),
            240,
        ));
    }
    if text.len() > 120_000 {
        return Err("AI draft too large.".into());
    }
    serde_json::from_value(value)
        .map_err(|_| "AI returned an unsupported draft. Nothing was changed.".into())
}
#[cfg(not(target_arch = "wasm32"))]
fn send(url: &str, body: String) -> Result<Plan, String> {
    let options = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .max_redirects(0)
        .timeout_global(Some(std::time::Duration::from_secs(75)))
        .build();
    let mut r = ureq::Agent::new_with_config(options)
        .post(url)
        .header("Content-Type", "application/json")
        .header("X-Stagehand-Client", "desktop")
        .send(body.as_str())
        .map_err(|_| "Stagehand service unavailable.")?;
    let status = r.status().as_u16();
    let text = r
        .body_mut()
        .with_config()
        .limit(120000)
        .read_to_string()
        .map_err(|_| "Invalid Stagehand response.")?;
    parse(&text, status)
}
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
extern "C" {
    #[wasm_bindgen(catch, js_name = stagehandRecordingSession)]
    async fn recording_session() -> Result<wasm_bindgen::JsValue, wasm_bindgen::JsValue>;
}
#[cfg(target_arch = "wasm32")]
async fn send(body: String) -> Result<Plan, String> {
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;
    let opts = web_sys::RequestInit::new();
    opts.set_method("POST");
    opts.set_body(&JsValue::from_str(&body));
    let req = web_sys::Request::new_with_str_and_init("/api/stagehand", &opts)
        .map_err(|_| "Could not prepare Stagehand.")?;
    let session = recording_session()
        .await
        .map_err(|_| "Stagehand request cancelled. No message sent.")?;
    if let Some(id) = session.as_string() {
        req.headers()
            .set("X-Stagehand-Recording", &id)
            .map_err(|_| "Invalid recording session")?;
    }
    req.headers()
        .set("Content-Type", "application/json")
        .map_err(|_| "Invalid Stagehand headers")?;
    let window = web_sys::window().ok_or("Missing browser context")?;
    let response = JsFuture::from(window.fetch_with_request(&req))
        .await
        .map_err(|_| "Unable to contact Stagehand.")?
        .dyn_into::<web_sys::Response>()
        .map_err(|_| "Invalid response.")?;
    let text = JsFuture::from(response.text().map_err(|_| "Invalid response")?)
        .await
        .map_err(|_| "Invalid response")?
        .as_string()
        .ok_or("Missing reply")?;
    parse(&text, response.status())
}
