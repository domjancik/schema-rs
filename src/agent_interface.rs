use crate::{
    model::{Project, Result},
    runtime::EngineSession,
    wire,
};
use serde::{de::DeserializeOwned, Deserialize};
use serde_json::{json, Value};
use std::{
    io::Read,
    path::{Path, PathBuf},
    time::Duration,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Operation {
    Catalog,
    Recipes,
    Usage,
    Instruments,
    Instrument,
    State,
    Capture,
    Validate,
    Command,
    Import,
    Inspect,
    Bundle,
    History,
    PerformanceStatus,
    Performance,
    PreviewStatus,
    Preview,
}

pub(crate) struct Tool {
    pub operation: Operation,
    pub name: &'static str,
    pub description: &'static str,
    pub path: &'static str,
    pub mutates: bool,
}

use Operation::*;
pub(crate) const TOOLS: &[Tool] = &[
    Tool {
        operation: Instruments,
        name: "instruments",
        description: "Read assigned public parameters, accepted values, reset actions and revision.",
        path: crate::remote::INSTRUMENTS,
        mutates: false,
    },
    Tool {
        operation: Instrument,
        name: "instrument",
        description: "Set a public scalar in its declared unit or reset to default. Read instruments first. Use next_sequence for begin/update/end/cancel. Supply value except for reset and cancel.",
        path: crate::remote::INSTRUMENTS,
        mutates: true,
    },
    Tool {
        operation: Catalog,
        name: "catalog",
        description: "Read native block keys, defaults, property types, ranges and options.",
        path: "/api/catalog",
        mutates: false,
    },
    Tool {
        operation: Recipes,
        name: "recipes",
        description: "Discover editable driver recipes. Match catalog driver_targets suggestions by ID and attach root via SetDriver.",
        path: "/api/recipes",
        mutates: false,
    },
    Tool {
        operation: Usage,
        name: "usage",
        description: "Count authored blocks by key and scope, including drivers, cues and templates. No playback or personal tracking.",
        path: "/api/usage",
        mutates: false,
    },
    Tool {
        operation: State,
        name: "state",
        description: "Read the project, revision and current compact capture.",
        path: "/api/state/compact",
        mutates: false,
    },
    Tool {
        operation: Capture,
        name: "capture",
        description: "Return a compact captured frame. Offline accepts optional frames and dt in seconds. Connected reads the live frame.",
        path: "/api/state/compact",
        mutates: false,
    },
    Tool {
        operation: Validate,
        name: "validate",
        description: "Validate a ScenicScript YAML stack against this engine's catalog. Return the typed stack.",
        path: "/api/validate/stack",
        mutates: false,
    },
    Tool {
        operation: Command,
        name: "command",
        description: "Apply an engine command. Supply expected_revision from state and command, a typed object tagged with type. Batch is one edit.",
        path: "/api/command",
        mutates: true,
    },
    Tool {
        operation: Import,
        name: "import",
        description: "Import ScenicScript into a fixture's zero-based layer at the expected revision.",
        path: "/api/import",
        mutates: true,
    },
    Tool {
        operation: Inspect,
        name: "inspect",
        description: "Inspect fixture/layer/node targets. A connected engine may require a second call after evaluation.",
        path: "/api/inspection",
        mutates: false,
    },
    Tool {
        operation: Bundle,
        name: "bundle",
        description: "Export the project, embedded plugins and resources as a portable bundle.",
        path: "/api/projects/bundle",
        mutates: false,
    },
    Tool {
        operation: History,
        name: "history",
        description: "Read undo/redo entries and named checkpoints.",
        path: "/api/history",
        mutates: false,
    },
    Tool {
        operation: PerformanceStatus,
        name: "performance_status",
        description: "Read current Show playback and performance overrides.",
        path: "/api/performance",
        mutates: false,
    },
    Tool {
        operation: Performance,
        name: "performance",
        description: "Send a performance or Show action using the shared engine API.",
        path: "/api/performance",
        mutates: true,
    },
    Tool {
        operation: PreviewStatus,
        name: "preview_status",
        description: "Read the installation preview lease status.",
        path: "/api/preview",
        mutates: false,
    },
    Tool {
        operation: Preview,
        name: "preview",
        description: "Control a connected installation preview lease. Starts and updates are temporary. Commit is an explicit action.",
        path: "/api/preview",
        mutates: true,
    },
];

impl Tool {
    pub(crate) fn schema(&self, local: bool) -> Value {
        let string = json!({"type":"string"});
        match self.operation {
            Instrument => json!({"type":"object","additionalProperties":false,
                "required":["action","expected_revision","target"],"properties":{
                "action":{"type":"string","enum":["set","reset","begin","update","end","cancel"]},
                "sequence":{"type":"integer","minimum":1,"maximum":9_007_199_254_740_991u64},
                "expected_revision":{"type":"integer","minimum":0},
                "target":{"type":"object","additionalProperties":false,
                "required":["instance","parameter"],"properties":{"instance":string,"parameter":string}},
                "value":{"type":"number"}}}),
            Capture if local => json!({"type":"object","additionalProperties":false,"properties":{
                "frames":{"type":"integer","minimum":0,"maximum":CaptureOptions::MAX_FRAMES,"default":CaptureOptions::default().frames},
                "dt":{"type":"number","minimum":0,"maximum":CaptureOptions::MAX_DT,"default":CaptureOptions::default().dt}}}),
            Validate => wire::ValidateRequest::tool_schema(),
            Command => wire::CommandRequest::tool_schema(),
            Import => wire::ImportRequest::tool_schema(),
            Inspect => wire::InspectionRequest::tool_schema(),
            Performance | Preview => {
                json!({"type":"object","required":["action"],"properties":{"action":string}})
            }
            _ => json!({"type":"object","additionalProperties":false}),
        }
    }

    pub(crate) fn find(name: &str) -> Result<&'static Self> {
        TOOLS
            .iter()
            .find(|tool| tool.name == name)
            .ok_or_else(|| format!("Unknown operation: {name}"))
    }
}

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
struct CaptureOptions {
    frames: usize,
    dt: f64,
}
impl CaptureOptions {
    const MAX_FRAMES: usize = 10000;
    const MAX_DT: f64 = 0.25;
}

impl Default for CaptureOptions {
    fn default() -> Self {
        Self {
            frames: 120,
            dt: 1. / 60.,
        }
    }
}

pub(crate) enum Backend {
    Offline(Box<EngineSession>),
    Connected(Connection),
}

pub(crate) struct Connection {
    client: reqwest::Client,
    base: reqwest::Url,
    headers: reqwest::header::HeaderMap,
}

pub(crate) fn read_value(path: &Path) -> Result<Value> {
    let input: Box<dyn Read> = if path == Path::new("-") {
        Box::new(std::io::stdin().lock())
    } else {
        Box::new(std::fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?)
    };
    let mut bytes = Vec::new();
    input
        .take(crate::migrations::MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    crate::migrations::parse(&bytes)
}

fn decode<T: DeserializeOwned>(value: Value) -> Result<T> {
    serde_json::from_value(value).map_err(|e| e.to_string())
}
fn encode<T: serde::Serialize>(value: T) -> Result<Value> {
    serde_json::to_value(value).map_err(|e| e.to_string())
}

impl Backend {
    pub(crate) fn offline(
        project: Option<PathBuf>,
        bundle: Option<PathBuf>,
        name: Option<&str>,
    ) -> Result<Self> {
        if project.is_some() && bundle.is_some() {
            return Err("Choose one of --project and --bundle".into());
        }
        if name.is_some() && !project.as_ref().is_some_and(|path| path.is_dir()) {
            return Err("--name requires a project directory".into());
        }
        let mut session = match project {
            Some(root) if root.join("schema.json").exists() && name.unwrap_or("init") == "init" => {
                let engine = crate::project_folder::Folder::load(&root)?.into_engine()?;
                EngineSession::from_engine(engine)
            }
            Some(root) if root.is_dir() => {
                let (plugins, _) = crate::plugin_host::load_configuration(&root)?;
                let project = crate::scenic::with_plugins(plugins.clone(), || {
                    crate::project::load(&root, name.unwrap_or("init"))
                })?;
                let mut session = EngineSession::new_with_plugins(project, plugins.clone())?;
                let mut bundle = session.bundle();
                bundle.collect(&root)?;
                if !bundle.resources.is_empty() {
                    session.import_bundle(bundle, None)?;
                }
                load_registry_inputs(&root, &mut session, plugins)?;
                session
            }
            path => {
                let mut project: Project = match path {
                    Some(path) => decode(read_value(&path)?)?,
                    None => Project::demo(),
                };
                project.output.enabled = false;
                EngineSession::new(project)?
            }
        };
        if let Some(path) = bundle {
            session.import_bundle(decode(read_value(&path)?)?, None)?;
        }
        Ok(Self::Offline(Box::new(session)))
    }

    pub(crate) fn connected(base: &str) -> Result<Self> {
        use reqwest::header::{HeaderMap, HeaderValue, COOKIE, ORIGIN};
        let base = reqwest::Url::parse(base).map_err(|e| e.to_string())?;
        if !matches!(base.scheme(), "http" | "https")
            || base.host().is_none()
            || !base.username().is_empty()
            || base.password().is_some()
            || base.path() != "/"
            || base.query().is_some()
            || base.fragment().is_some()
        {
            return Err("--server must be an HTTP(S) origin".into());
        }
        let mut headers = HeaderMap::new();
        let header = |text: &str| {
            HeaderValue::from_str(text)
                .map_err(|_| "Invalid authentication or Origin header".to_owned())
        };
        headers.insert(ORIGIN, header(&base.origin().ascii_serialization())?);
        if let Ok(token) = std::env::var("SCHEMA_TOKEN") {
            headers.insert("x-schema-token", header(&token)?);
        }
        if let Ok(session) = std::env::var("SCHEMA_PORTAL_SESSION") {
            if session.len() != 43
                || !session
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
            {
                return Err("Invalid SCHEMA_PORTAL_SESSION".into());
            }
            headers.insert(COOKIE, header(&format!("schema_admin={session}"))?);
        }
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Self::Connected(Connection {
            client,
            base,
            headers,
        }))
    }

    pub(crate) fn is_local(&self) -> bool {
        matches!(self, Self::Offline(_))
    }

    pub(crate) fn exported_bundle(&self) -> Result<crate::bundle::Bundle> {
        match self {
            Self::Offline(session) => Ok(session.bundle()),
            _ => Err("--output is available for offline operations".into()),
        }
    }

    pub(crate) async fn raw(&self, method: &str, path: &str, body: Option<Value>) -> Result<Value> {
        let Self::Connected(connection) = self else {
            return Err("Raw API requests require connected mode".into());
        };
        if !path.starts_with("/api/") {
            return Err("API path must start with /api/".into());
        }
        let url = connection.base.join(path).map_err(|e| e.to_string())?;
        if url.origin() != connection.base.origin()
            || !url.path().starts_with("/api/")
            || url.fragment().is_some()
        {
            return Err("Invalid API path".into());
        }
        let method = match method {
            "GET" => reqwest::Method::GET,
            "POST" => reqwest::Method::POST,
            _ => return Err("Use GET or POST".into()),
        };
        let mut headers = connection.headers.clone();
        if path == crate::remote::INSTRUMENTS {
            headers.remove(reqwest::header::ORIGIN);
            headers.remove(reqwest::header::COOKIE);
        }
        let request = connection.client.request(method, url).headers(headers);
        let request = if let Some(body) = body {
            request.json(&body)
        } else {
            request
        };
        let mut response = request
            .send()
            .await
            .map_err(|e| format!("HTTP request failed: {}", e.without_url()))?;
        let status = response.status();
        let mut bytes = Vec::new();
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|e| e.without_url().to_string())?
        {
            if bytes.len() + chunk.len() > crate::migrations::MAX_BYTES {
                return Err("API response too large".into());
            }
            bytes.extend_from_slice(&chunk);
        }
        let data = serde_json::from_slice::<Value>(&bytes)
            .unwrap_or_else(|_| json!(String::from_utf8_lossy(&bytes)));
        if !status.is_success() {
            let error = data
                .get("error")
                .and_then(Value::as_str)
                .or_else(|| data.as_str())
                .unwrap_or_default();
            return Err(format!(
                "HTTP {status}: {}",
                error.chars().take(1024).collect::<String>()
            ));
        }
        Ok(data)
    }

    pub(crate) async fn call(&mut self, tool: &Tool, body: Value) -> Result<Value> {
        if !body.is_object() {
            return Err("Operation arguments must be an object".into());
        }
        let op = tool.operation;
        if matches!(op, Command | Import | Instrument)
            && body
                .get("expected_revision")
                .and_then(Value::as_u64)
                .is_none()
        {
            return Err("Supply expected_revision from the current state".into());
        }
        match op {
            Catalog | Recipes | Usage | Instruments | State | Bundle | History
            | PerformanceStatus | PreviewStatus
                if body != json!({}) =>
            {
                return Err("This operation takes no arguments".into())
            }
            Capture if !self.is_local() && body != json!({}) => return Err(
                "Connected capture reads the current frame. Offline capture accepts frames and dt."
                    .into(),
            ),
            _ => {}
        }
        let Self::Offline(session) = self else {
            return match op {
                Catalog | Recipes | Usage | Instruments | State | Capture | Bundle | History
                | PerformanceStatus | PreviewStatus => self.raw("GET", tool.path, None).await,
                _ => self.raw("POST", tool.path, Some(body)).await,
            };
        };
        match op {
            Catalog => encode(session.catalog()),
            Recipes => Ok(crate::recipes::registry()),
            Usage => encode(session.usage()),
            Instruments | Instrument => {
                let edit = if op == Instrument {
                    Some(decode(body)?)
                } else {
                    None
                };
                crate::remote::instruments::execute(&mut session.engine, None, edit)
                    .map_err(|(_, error)| error)
            }
            State => encode(session.publication().compact()),
            Capture => {
                let CaptureOptions { frames, dt } = decode(body)?;
                if frames > CaptureOptions::MAX_FRAMES
                    || !(0. ..=CaptureOptions::MAX_DT).contains(&dt)
                {
                    return Err("Capture accepts 0–10000 frames and dt of 0–0.25 seconds".into());
                }
                for _ in 0..frames {
                    session.advance(dt)?;
                }
                encode(session.publication().compact())
            }
            Validate => {
                let request: wire::ValidateRequest = decode(body)?;
                encode(session.validate_stack(&request.yaml)?)
            }
            Command => {
                let mut request: wire::CommandRequest = decode(body)?;
                wire::enforce_capture_only(&mut request.command)?;
                Ok(json!({"revision":session.command(request.command,request.expected_revision)?}))
            }
            Import => {
                let request: wire::ImportRequest = decode(body)?;
                Ok(
                    json!({"revision":session.import_stack(request.fixture,request.layer,&request.yaml,request.expected_revision)?}),
                )
            }
            Inspect => {
                let request: wire::InspectionRequest = decode(body)?;
                session.inspection(request.targets.clone())?;
                session.advance(0.)?;
                encode(session.inspection(request.targets)?)
            }
            History => Ok(session.history()),
            PerformanceStatus => session.performance(None),
            Performance => session.performance(Some(decode(body)?)),
            Bundle => encode(session.bundle()),
            Preview | PreviewStatus => Err("Installation preview requires a connected node".into()),
        }
    }
}

#[path = "agent_mcp.rs"]
mod mcp;

pub async fn run(args: &[String]) -> Result<()> {
    use std::{
        collections::BTreeMap,
        io::{BufWriter, Write},
    };
    let kind = args.first().map(String::as_str).ok_or("Missing mode")?;
    if args.iter().any(|arg| arg == "--help") {
        println!("schema-rs offline [--project FILE|DIR | --bundle FILE] OPERATION [--input FILE|-] [--output FILE]\nschema-rs connected [--server ORIGIN] OPERATION [--input FILE|-]\nschema-rs connected [--server ORIGIN] api GET|POST /api/path [--input FILE|-]\nschema-rs mcp offline|connected [MODE OPTIONS] [--allow-write]\nschema-rs capture [SOURCE OPTIONS] [--frames COUNT] [--dt SECONDS]");
        println!(
            "Operations: {}",
            TOOLS
                .iter()
                .map(|tool| tool.name)
                .collect::<Vec<_>>()
                .join(", ")
        );
        return Ok(());
    }
    let mcp = kind == "mcp";
    let mode = if mcp {
        args.get(1)
            .map(String::as_str)
            .ok_or("Usage: schema-rs mcp offline|connected [options]")?
    } else {
        kind
    };
    let mut options = BTreeMap::new();
    let mut positionals = Vec::new();
    let mut allow_write = false;
    let mut rest = args.iter().skip(if mcp { 2 } else { 1 });
    while let Some(arg) = rest.next() {
        if arg == "--allow-write" && mcp && mode == "connected" && !allow_write {
            allow_write = true;
        } else if matches!(
            arg.as_str(),
            "--project"
                | "--bundle"
                | "--name"
                | "--server"
                | "--input"
                | "--output"
                | "--frames"
                | "--dt"
                | "--yaml"
        ) {
            let value = rest
                .next()
                .filter(|value| !value.starts_with("--"))
                .ok_or_else(|| format!("Missing value for {arg}"))?;
            if options.insert(arg.as_str(), value.as_str()).is_some() {
                return Err(format!("Duplicate option {arg}"));
            }
        } else if arg.starts_with('-') {
            return Err(format!("Unknown option {arg}"));
        } else {
            positionals.push(arg.as_str());
        }
    }
    let connected = mode == "connected" || (kind == "capture" && options.contains_key("--server"));
    let server = options.remove("--server");
    let project = options.remove("--project").map(PathBuf::from);
    let bundle = options.remove("--bundle").map(PathBuf::from);
    let name = options.remove("--name");
    if options.get("--input") == Some(&"-")
        && project
            .iter()
            .chain(bundle.iter())
            .any(|p| p == Path::new("-"))
    {
        return Err("Only one input may read from stdin".into());
    }
    let unsupported = |options: &BTreeMap<&str, &str>| match options.keys().next() {
        Some(key) => Err(format!("Option {key} is unavailable for this operation")),
        None => Ok(()),
    };
    let mut backend = if connected {
        if project.is_some() || bundle.is_some() || name.is_some() {
            return Err("Project and bundle inputs require offline mode".into());
        }
        Backend::connected(server.unwrap_or("http://127.0.0.1:8787"))?
    } else if mode == "offline" || kind == "capture" {
        if server.is_some() {
            return Err("--server requires connected mode".into());
        }
        if mcp
            && project
                .iter()
                .chain(bundle.iter())
                .any(|p| p == Path::new("-"))
        {
            return Err("MCP reserves stdin for JSON-RPC".into());
        }
        Backend::offline(project, bundle, name)?
    } else {
        return Err("Choose offline or connected mode".into());
    };
    if mcp {
        unsupported(&options)?;
        if !positionals.is_empty() {
            return Err("MCP serves operations over stdio".into());
        }
        return mcp::serve(&mut backend, allow_write).await;
    }
    let input = options.remove("--input");
    let output = options.remove("--output");
    if output.is_some() && !backend.is_local() {
        return Err("--output requires offline mode".into());
    }
    let action = if kind == "capture" {
        "capture"
    } else {
        positionals.first().copied().ok_or("Specify an operation: catalog, recipes, usage, instruments, instrument, state, capture, validate, command, import, inspect, bundle, history, performance, preview, or api")?
    };
    let args = if kind == "capture" {
        &positionals[..]
    } else {
        &positionals[1..]
    };
    let body = input.map(|path| read_value(Path::new(path))).transpose()?;
    let result = if action == "api" {
        unsupported(&options)?;
        if let [method, path] = args {
            backend.raw(method, path, body).await?
        } else {
            return Err("Usage: schema-rs connected api GET|POST /api/path [--input FILE]".into());
        }
    } else {
        if !args.is_empty() {
            return Err("Unexpected positional arguments".into());
        }
        let mut body = body.unwrap_or_else(|| json!({}));
        let fields = body
            .as_object_mut()
            .ok_or("Operation input must be a JSON object")?;
        if action == "capture" {
            if let Some(frames) = options.remove("--frames") {
                if fields.contains_key("frames") {
                    return Err("Set frames once".into());
                }
                fields.insert(
                    "frames".into(),
                    json!(frames.parse::<usize>().map_err(|_| "Invalid --frames")?),
                );
            }
            if let Some(dt) = options.remove("--dt") {
                if fields.contains_key("dt") {
                    return Err("Set dt once".into());
                }
                let dt = dt
                    .parse::<f64>()
                    .ok()
                    .filter(|v| v.is_finite())
                    .ok_or("Invalid --dt")?;
                fields.insert("dt".into(), json!(dt));
            }
        }
        if matches!(action, "import" | "validate") {
            if let Some(yaml) = options.remove("--yaml") {
                if fields.contains_key("yaml") {
                    return Err("Supply YAML once".into());
                }
                let mut text = String::new();
                let file = std::fs::File::open(yaml).map_err(|e| e.to_string())?;
                file.take(crate::migrations::MAX_BYTES as u64 + 1)
                    .read_to_string(&mut text)
                    .map_err(|e| e.to_string())?;
                if text.len() > crate::migrations::MAX_BYTES {
                    return Err("ScenicScript is too large".into());
                }
                fields.insert("yaml".into(), json!(text));
            }
        }
        unsupported(&options)?;
        let mut result = backend.call(Tool::find(action)?, body).await?;
        // Keep the original top-level capture JSON shape.
        if kind == "capture" {
            result = if let Backend::Offline(session) = &backend {
                encode(session.publication().snapshot)?
            } else {
                result
                    .get_mut("snapshot")
                    .ok_or("Missing capture snapshot")?
                    .take()
            };
        }
        result
    };
    if let Some(path) = output {
        let bundle = backend.exported_bundle()?;
        let bytes = serde_json::to_vec_pretty(&bundle).map_err(|e| e.to_string())?;
        if bytes.len() > crate::migrations::MAX_BYTES {
            return Err("Bundle exceeds the portable document limit".into());
        }
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map_err(|e| format!("Output must be a new file: {e}"))?;
        if let Err(error) = file.write_all(&bytes).and_then(|_| file.sync_all()) {
            drop(file);
            let _ = std::fs::remove_file(path);
            return Err(error.to_string());
        }
    }
    let mut stdout = BufWriter::new(std::io::stdout().lock());
    serde_json::to_writer_pretty(&mut stdout, &result).map_err(|e| e.to_string())?;
    writeln!(stdout)
        .and_then(|_| stdout.flush())
        .map_err(|e| e.to_string())
}

/// Explicit conversion into a fresh destination. Never rewrite the source on open.
pub fn migrate_project(source: &Path, destination: &Path, name: Option<&str>) -> Result<String> {
    use crate::project_folder::{new_id, Folder};
    if destination.try_exists().map_err(|e| e.to_string())? {
        return Err("Choose a new folder for migration".into());
    }
    let mut history = None;
    let mut extras = Default::default();
    let bundle = if source.is_dir() && name.is_none() && source.join("schema.json").is_file() {
        let mut f = Folder::load(source)?;
        let path = crate::project_library::guarded(source, ".schema/legacy-session.json")?;
        if path.try_exists().map_err(|e| e.to_string())? {
            let mut s = crate::session::load(&path)?;
            s.disarm_output();
            history = Some(s);
        }
        extras = std::mem::take(&mut f.extras);
        f.into_bundle()?
    } else if source.is_dir() {
        if let Some(id) = name {
            if let Some(f) = crate::project_library::load_folder(source, id)? {
                f.save(destination)?;
                return Ok(f.id);
            }
            if let Some(dir) = crate::project_library::generation_dir(source, id)? {
                let (plugins, _) = crate::plugin_host::load_configuration(source)?;
                let project = crate::scenic::with_plugins(plugins.clone(), || {
                    crate::project_library::load(source, id)
                })?;
                let mut session = EngineSession::new_with_plugins(project, plugins.clone())?;
                load_registry_inputs(&dir, &mut session, plugins)?;
                let mut b = session.bundle();
                b.collect(source)?;
                b
            } else {
                Backend::offline(Some(source.into()), None, name)?.exported_bundle()?
            }
        } else {
            Backend::offline(Some(source.into()), None, None)?.exported_bundle()?
        }
    } else {
        let v = read_value(source)?;
        if v.get("snapshot").is_some() && v.get("undo").is_some() {
            let mut s: crate::session::Session = decode(v)?;
            s.validate()?;
            s.disarm_output();
            let b = crate::bundle::Bundle::from_session(&s);
            history = Some(s);
            b
        } else if v.get("project").is_some() {
            decode(v)?
        } else {
            let mut project: Project = decode(v)?;
            project.output.enabled = false;
            EngineSession::new(project)?.bundle()
        }
    };
    let id = match crate::project_folder::project_id(&bundle.project) {
        Some(id) => id.to_owned(),
        None => new_id()?,
    };
    let folder = Folder {
        id: id.clone(),
        bundle,
        extras,
    };
    let expected = folder.files()?;
    folder.save(destination)?;
    let loaded = Folder::load(destination)?;
    if expected != loaded.files()? {
        return Err("Reopened folder differs from source".into());
    }
    loaded.into_engine()?;
    if let Some(mut session) = history {
        for project in std::iter::once(&mut session.project)
            .chain(&mut session.undo)
            .chain(&mut session.redo)
            .chain(session.checkpoints.values_mut())
        {
            if crate::project_folder::project_id(project).is_none() {
                crate::project_folder::bind_id(std::sync::Arc::make_mut(project), &id);
            }
        }
        session.validate()?;
        let dir = destination.join(".schema");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        crate::project::write(
            dir.join("legacy-session.json"),
            &serde_json::to_vec(&session).map_err(|e| e.to_string())?,
        )?;
    }
    Ok(id)
}

fn load_registry_inputs(
    root: &Path,
    session: &mut EngineSession,
    plugins: std::sync::Arc<crate::plugins::Registry>,
) -> Result<()> {
    for (folder, is_stack) in crate::io::REGISTRY_INPUTS {
        let mut paths = match std::fs::read_dir(crate::project_library::guarded(root, folder)?) {
            Ok(entries) => entries
                .filter_map(|entry| {
                    let entry = entry.ok()?;
                    let path = entry.path();
                    (entry.file_type().ok()?.is_file() && crate::io::registry_file(&path, is_stack))
                        .then_some(path)
                })
                .take(513)
                .collect::<Vec<_>>(),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error.to_string()),
        };
        if paths.len() > 512 {
            return Err(format!("{folder} exceeds 512 registry entries"));
        }
        paths.sort();
        for path in paths {
            let file = std::fs::File::open(&path).map_err(|error| error.to_string())?;
            let mut bytes = Vec::new();
            file.take(1024 * 1024 + 1)
                .read_to_end(&mut bytes)
                .map_err(|error| error.to_string())?;
            if bytes.len() > 1024 * 1024 {
                return Err(format!("{} exceeds 1 MiB", path.display()));
            }
            let event = crate::io::registry_event(&path, is_stack, &bytes, plugins.clone())
                .map_err(|error| format!("{}: {error}", path.display()))?;
            session.command(crate::engine::Command::Input { event }, None)?;
        }
    }
    Ok(())
}
