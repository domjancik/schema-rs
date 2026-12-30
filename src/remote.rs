#[derive(Default)]
pub(crate) struct PinAttempts {
    pub(crate) peers:
        std::collections::BTreeMap<std::net::IpAddr, std::collections::VecDeque<Instant>>,
    pub(crate) global: std::collections::VecDeque<Instant>,
}
impl PinAttempts {
    pub(crate) fn authorize(
        &mut self,
        peer: std::net::IpAddr,
        candidate: &str,
        expected: &str,
        now: Instant,
    ) -> StatusCode {
        self.peers.retain(|_, attempts| {
            while attempts
                .front()
                .is_some_and(|time| now.duration_since(*time) >= Duration::from_secs(60))
            {
                attempts.pop_front();
            }
            !attempts.is_empty()
        });
        while self
            .global
            .front()
            .is_some_and(|time| now.duration_since(*time) >= Duration::from_secs(60))
        {
            self.global.pop_front();
        }
        if self.global.len() >= 32
            || self
                .peers
                .get(&peer)
                .is_some_and(|attempts| attempts.len() >= 5)
        {
            return StatusCode::TOO_MANY_REQUESTS;
        }
        if candidate.len() == expected.len()
            && candidate
                .bytes()
                .zip(expected.bytes())
                .fold(0, |different, (a, b)| different | (a ^ b))
                == 0
        {
            self.peers.remove(&peer);
            return StatusCode::OK;
        }
        if !self.peers.contains_key(&peer) && self.peers.len() >= 256 {
            return StatusCode::TOO_MANY_REQUESTS;
        }
        self.peers.entry(peer).or_default().push_back(now);
        self.global.push_back(now);
        StatusCode::UNAUTHORIZED
    }
}

use crate::{
    engine::Engine,
    installation_preview::{self, Preview},
    model::Snapshot,
    runtime::{EngineSession, Published},
    wire::CommandRequest,
};
use axum::{
    extract::{ConnectInfo, Request},
    http::{header, Method, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    net::SocketAddr,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc, Mutex,
    },
    time::{Duration, Instant},
};
use tokio::sync::oneshot;
const TTL: Duration = Duration::from_secs(28800);
const TOKEN: &str = "x-schema-token";
const HOSTS: [&str; 2] = [
    "https://schema-studio.domj.net",
    "https://schema-preview.domj.net",
];
#[path = "remote/instruments.rs"]
pub(crate) mod instruments;
#[path = "remote/widgets.rs"]
mod widgets;
pub use widgets::{scope_targets, InstrumentScope};
#[cfg(test)]
#[path = "remote/scope_tests.rs"]
mod scope_tests;
use crate::parameters::ParameterRef;
pub(crate) const INSTRUMENTS: &str = "/api/remote/instruments";
/// Only the token leaves the host. Pair the epoch with the local selection owner.
pub struct InstrumentGrant {
    pub token: String,
    pub epoch: u64,
    grant: Grant,
}
impl InstrumentGrant {
    pub fn bank_lease(&self) -> crate::performance::banks::Lease {
        let grant = self.grant.clone();
        crate::performance::banks::Lease::new(grant.epoch, move || grant.valid())
    }
    pub fn valid(&self) -> bool {
        self.grant.valid()
    }
}
struct Assignment {
    approval: Option<widgets::Approval>,
    owner: String,
    targets: std::collections::BTreeSet<ParameterRef>,
    read: AtomicBool,
}
type Scope = Arc<Assignment>;

#[derive(Clone)]
pub(crate) struct Grant {
    epoch: u64,
    sequence: Arc<std::sync::atomic::AtomicU64>,
    alive: Arc<AtomicBool>,
    expires: Instant,
    origin: Option<String>,
    targets: Option<Scope>,
}
impl Grant {
    pub(crate) fn same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.alive, &other.alive)
    }
    pub(crate) fn valid(&self) -> bool {
        self.alive.load(Ordering::Acquire) && Instant::now() < self.expires
    }
    fn revoke(&self) {
        self.alive.store(false, Ordering::Release)
    }
}
enum Op {
    Instruments(Option<instruments::Request>),
    Widget(widgets::Event),
    Recipes,
    Catalog,
    State(bool),
    Output,
    Command(Box<CommandRequest>),
    Preview(Option<installation_preview::Control>),
    History(Option<crate::history::Control>),
    Timeline(Option<crate::timeline::Control>),
    Performance(Option<crate::performance::Control>),
}
enum Data {
    State(Box<Published>),
    Json(Value),
}
type Reply = Result<Data, (StatusCode, String)>;
pub(crate) struct Pending {
    op: Op,
    grant: Grant,
    reply: oneshot::Sender<Reply>,
}
fn failure(error: String) -> (StatusCode, String) {
    (
        if error.contains("Revision conflict") {
            StatusCode::CONFLICT
        } else {
            StatusCode::BAD_REQUEST
        },
        error,
    )
}
impl Pending {
    pub(crate) fn execute(
        mut self,
        engine: &mut Engine,
        preview: &mut Preview,
        output: Option<&Value>,
        updating: bool,
    ) {
        if self.reply.is_closed() {
            return;
        }
        let reply = if !self.grant.valid() {
            Err((StatusCode::UNAUTHORIZED, "Session ended".into()))
        } else if updating {
            Err((StatusCode::SERVICE_UNAVAILABLE, "Node updating".into()))
        } else {
            self.run(engine, preview, output)
        };
        let _ = self.reply.send(reply);
    }
    fn run(&mut self, engine: &mut Engine, preview: &mut Preview, output: Option<&Value>) -> Reply {
        let now = Instant::now();
        let busy = preview.active(engine, now);
        let conflict = || {
            (
                StatusCode::CONFLICT,
                "Close the active preview first".into(),
            )
        };
        let data = match std::mem::replace(&mut self.op, Op::Output) {
            Op::Widget(event) => {
                if busy {
                    return Err(conflict());
                }
                widgets::execute(engine, &self.grant, event)?;
                instruments::execute(engine, Some(&self.grant), None)?
            }
            Op::Instruments(edit) => {
                if busy && edit.is_some() {
                    return Err(conflict());
                }
                let scope = self.grant.targets.as_deref();
                let snapshot = instruments::execute(engine, Some(&self.grant), edit)?;
                if let Some(a) = scope {
                    a.read.store(true, Ordering::Release)
                }
                snapshot
            }
            Op::Recipes => crate::recipes::registry(),
            Op::Catalog => json!(crate::wire::catalog(&engine.plugins())),
            Op::State(compact) => {
                let state = Published::capture(engine);
                return Ok(Data::State(Box::new(if compact {
                    state.compact()
                } else {
                    state
                })));
            }
            Op::Output => output.cloned().unwrap_or_else(
                || json!({"active":engine.project().output.enabled,"stopping":false}),
            ),
            Op::Command(body) => {
                if busy {
                    return Err(conflict());
                }
                if !installation_preview::editable(&body.command, 0) {
                    return Err((StatusCode::FORBIDDEN, "Local operator required".into()));
                }
                if body.expected_revision != Some(engine.revision()) {
                    return Err((StatusCode::CONFLICT, "Expected current revision".into()));
                }
                engine.remote_edit(body.command, false).map_err(failure)?;
                json!({"revision":engine.revision()})
            }
            Op::History(None) => crate::history::view(&engine.checkpoint()),
            Op::History(Some(control)) => {
                if busy {
                    return Err(conflict());
                }
                json!({"revision":engine.remote_history(control).map_err(failure)?})
            }
            Op::Preview(control) => json!(preview.paired(engine, now, control, &self.grant)?),
            Op::Timeline(control) => engine.timeline_request(control, busy).map_err(failure)?,
            Op::Performance(control) => preview.performance(engine, control).map_err(failure)?,
        };
        Ok(Data::Json(data))
    }
}
#[derive(Clone)]
enum Queue {
    Local(mpsc::SyncSender<Box<Pending>>),
    #[cfg(feature = "native")]
    Node(crate::server::Controller),
}
#[derive(Clone)]
pub(crate) struct Gateway {
    queue: Queue,
    secret: Arc<String>,
    origins: Arc<Vec<String>>,
    attempts: Arc<Mutex<PinAttempts>>,
    sessions: Arc<Mutex<HashMap<String, Grant>>>,
}
fn error(status: StatusCode, text: &str) -> Response {
    (status, Json(json!({"error":text}))).into_response()
}
fn allowed(path: &str, method: &str) -> bool {
    match path {
        INSTRUMENTS | "/api/remote/login" | "/api/history" | "/api/performance"
        | "/api/timeline" | "/api/preview" => {
            matches!(method, "GET" | "POST")
        }
        "/api/recipes" | "/api/catalog" | "/api/state" | "/api/state/compact"
        | "/api/remote/output" => method == "GET",
        "/api/command" | "/api/remote/logout" => method == "POST",
        _ => false,
    }
}
impl Gateway {
    pub(crate) fn issue_instrument_token(
        &self,
        owner: &str,
        origin: Option<String>,
        targets: Vec<ParameterRef>,
    ) -> Result<InstrumentGrant, String> {
        if owner.trim().is_empty()
            || targets.is_empty()
            || origin.as_ref().is_some_and(|v| !self.origins.contains(v))
        {
            return Err("Expected assigned targets and an enabled origin".into());
        }
        self.issue(
            origin,
            Some(Arc::new(Assignment {
                approval: None,
                owner: owner.into(),
                targets: targets.into_iter().collect(),
                read: AtomicBool::new(false),
            })),
        )
    }
    fn issue(
        &self,
        origin: Option<String>,
        targets: Option<Scope>,
    ) -> Result<InstrumentGrant, String> {
        let mut random = [0u8; 32];
        if getrandom::fill(&mut random).is_err() {
            return Err("Session unavailable".into());
        }
        let token = format!(
            "sr1_{}",
            random
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>()
        );
        let mut sessions = self.sessions.lock().unwrap();
        sessions.retain(|_, g| g.valid());
        if let Some(new) = &targets {
            sessions.retain(|_, grant| {
                if grant
                    .targets
                    .as_ref()
                    .is_some_and(|old| old.owner == new.owner)
                {
                    grant.revoke();
                    false
                } else {
                    true
                }
            });
        }
        if sessions.len() >= 64 {
            return Err("Session unavailable".into());
        }
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let grant = Grant {
            epoch: NEXT.fetch_add(1, Ordering::Relaxed),
            sequence: Default::default(),
            alive: Arc::new(AtomicBool::new(true)),
            expires: Instant::now() + TTL,
            origin,
            targets,
        };
        sessions.insert(token.clone(), grant.clone());
        Ok(InstrumentGrant {
            token,
            epoch: grant.epoch,
            grant,
        })
    }
    pub(crate) fn revoke_instrument_token(&self, token: &str) {
        let mut sessions = self.sessions.lock().unwrap();
        if sessions
            .get(token)
            .is_some_and(|grant| grant.targets.is_some())
        {
            sessions.remove(token).unwrap().revoke()
        }
    }
    fn new(
        queue: Queue,
        secret: String,
        origins: Vec<String>,
        attempts: Arc<Mutex<PinAttempts>>,
    ) -> Result<Self, String> {
        if origins.iter().any(|v| !HOSTS.contains(&v.as_str())) {
            return Err("Unknown Studio HTTPS origin".into());
        }
        Ok(Self {
            queue,
            secret: Arc::new(secret),
            origins: Arc::new(origins),
            attempts,
            sessions: Default::default(),
        })
    }
    #[cfg(feature = "native")]
    pub(crate) fn node(
        c: crate::server::Controller,
        secret: String,
        origins: Vec<String>,
        attempts: Arc<Mutex<PinAttempts>>,
    ) -> Result<Self, String> {
        if !crate::server::valid_lan_token(&secret) {
            return Err("Invalid Studio secret".into());
        }
        Self::new(Queue::Node(c), secret, origins, attempts)
    }
    #[cfg(feature = "native")]
    pub(crate) fn handles(&self, r: &Request) -> bool {
        let h = r.headers();
        r.uri().path().starts_with("/api/remote/")
            || h.get(TOKEN).is_some_and(|v| {
                v.as_bytes().starts_with(b"sr1_") && v.as_bytes() != self.secret.as_bytes()
            })
            || h.get_all(header::ORIGIN)
                .iter()
                .any(|o| self.origins.iter().any(|v| v.as_bytes() == o.as_bytes()))
    }
    fn revoke(&self) {
        for (_, grant) in self.sessions.lock().unwrap().drain() {
            grant.revoke()
        }
    }
    pub(crate) async fn handle(&self, r: Request) -> Response {
        let h = r.headers();
        if r.uri().query().is_some()
            || h.get_all(header::ORIGIN).iter().count() > 1
            || h.get_all(TOKEN).iter().count() > 1
        {
            return StatusCode::BAD_REQUEST.into_response();
        }
        let origin = h.get(header::ORIGIN).cloned();
        if origin
            .as_ref()
            .is_some_and(|o| !self.origins.iter().any(|v| v.as_bytes() == o.as_bytes()))
        {
            return StatusCode::FORBIDDEN.into_response();
        }
        let pre = r.method() == Method::OPTIONS;
        let method = if pre {
            h.get("access-control-request-method")
                .and_then(|v| v.to_str().ok())
                .unwrap_or("")
        } else {
            r.method().as_str()
        };
        if !allowed(r.uri().path(), method) {
            return StatusCode::FORBIDDEN.into_response();
        }
        let private = h
            .get("access-control-request-private-network")
            .is_some_and(|v| v == "true");
        let mut response = if pre {
            if origin.is_none()
                || h.get_all("access-control-request-headers").iter().any(|v| {
                    v.to_str().map_or(true, |s| {
                        s.split(',').any(|name| {
                            !matches!(
                                name.trim().to_ascii_lowercase().as_str(),
                                "content-type" | "x-schema-token"
                            )
                        })
                    })
                })
            {
                return StatusCode::FORBIDDEN.into_response();
            }
            let mut res = StatusCode::NO_CONTENT.into_response();
            let headers = res.headers_mut();
            headers.insert(
                header::ACCESS_CONTROL_ALLOW_METHODS,
                "GET, POST".parse().unwrap(),
            );
            headers.insert(
                header::ACCESS_CONTROL_ALLOW_HEADERS,
                "Content-Type, X-Schema-Token".parse().unwrap(),
            );
            if private {
                headers.insert(
                    "access-control-allow-private-network",
                    "true".parse().unwrap(),
                );
            }
            res
        } else {
            self.dispatch(r, origin.as_ref().map(|o| o.to_str().unwrap().to_owned()))
                .await
        };
        let headers = response.headers_mut();
        headers.insert(header::CACHE_CONTROL, "no-store".parse().unwrap());
        headers.insert(header::VARY,"Origin, Access-Control-Request-Method, Access-Control-Request-Headers, Access-Control-Request-Private-Network".parse().unwrap());
        if let Some(o) = origin {
            headers.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, o);
        }
        response
    }

    async fn dispatch(&self, r: Request, origin: Option<String>) -> Response {
        let path = r.uri().path().to_owned();
        let login = path == "/api/remote/login";
        if login && r.method() == Method::GET {
            return Json(json!({"version":1,"auth":if self.secret.len()==4{"pin"}else{"token"}}))
                .into_response();
        }
        let peer = r
            .extensions()
            .get::<ConnectInfo<SocketAddr>>()
            .map(|c| c.0.ip())
            .unwrap_or([0, 0, 0, 0].into());
        let token = r
            .headers()
            .get(TOKEN)
            .and_then(|s| s.to_str().ok())
            .unwrap_or("")
            .to_owned();
        let auth = self
            .sessions
            .lock()
            .unwrap()
            .get(&token)
            .filter(|g| g.valid() && g.origin == origin)
            .cloned();
        if !login && auth.is_none() {
            return error(StatusCode::UNAUTHORIZED, "Pairing required");
        }
        if path == "/api/remote/logout" {
            if let Some(g) = self.sessions.lock().unwrap().remove(&token) {
                g.revoke()
            }
            return StatusCode::NO_CONTENT.into_response();
        }
        let scope = auth.as_ref().and_then(|g| g.targets.as_deref());
        if scope.is_some() && path != INSTRUMENTS {
            return error(StatusCode::FORBIDDEN, "Instrument access only");
        }
        let post = r.method() == Method::POST;
        let bytes = if post {
            if !r.headers().get(header::CONTENT_TYPE).is_some_and(|v| {
                v.to_str().unwrap_or("").split(';').next() == Some("application/json")
            }) {
                return StatusCode::UNSUPPORTED_MEDIA_TYPE.into_response();
            }
            match axum::body::to_bytes(r.into_body(), if login { 1024 } else { 512 * 1024 }).await {
                Ok(b) => b,
                Err(_) => return StatusCode::PAYLOAD_TOO_LARGE.into_response(),
            }
        } else {
            Default::default()
        };
        macro_rules! parse {
            () => {
                match serde_json::from_slice(&bytes) {
                    Ok(v) => v,
                    Err(_) => return error(StatusCode::BAD_REQUEST, "Invalid JSON request"),
                }
            };
        }
        if login {
            #[derive(serde::Deserialize)]
            #[serde(deny_unknown_fields)]
            struct Login {
                pin: String,
            }
            let login: Login = parse!();
            let status = self.attempts.lock().unwrap().authorize(
                peer,
                &login.pin,
                &self.secret,
                Instant::now(),
            );
            if status != StatusCode::OK {
                return error(status, "Pairing rejected");
            }
            let Ok(InstrumentGrant { token, .. }) = self.issue(origin, None) else {
                return StatusCode::SERVICE_UNAVAILABLE.into_response();
            };
            return Json(json!({"token":token,"expires_in":TTL.as_secs()})).into_response();
        }
        let op = match path.as_str() {
            INSTRUMENTS if post && scope.is_some_and(|s| s.surface().is_some()) => {
                if !scope.unwrap().read.load(Ordering::Acquire) {
                    return error(StatusCode::CONFLICT, "Read an initial snapshot first");
                }
                let Ok(event) = serde_json::from_slice(&bytes) else {
                    return error(StatusCode::FORBIDDEN, "Approved widgets only");
                };
                Op::Widget(event)
            }
            INSTRUMENTS if post => {
                let edit: instruments::Request = parse!();
                if scope.is_some_and(|allowed| !allowed.targets.contains(edit.target())) {
                    return error(StatusCode::FORBIDDEN, "Target not assigned");
                }
                if scope.is_some_and(|a| !a.read.load(Ordering::Acquire)) {
                    return error(StatusCode::CONFLICT, "Read an initial snapshot first");
                }
                Op::Instruments(Some(edit))
            }
            INSTRUMENTS => Op::Instruments(None),
            "/api/recipes" => Op::Recipes,
            "/api/catalog" => Op::Catalog,
            "/api/state" => Op::State(false),
            "/api/state/compact" => Op::State(true),
            "/api/remote/output" => Op::Output,
            "/api/command" => Op::Command(parse!()),
            "/api/history" => Op::History(if post { Some(parse!()) } else { None }),
            "/api/preview" => Op::Preview(if post { Some(parse!()) } else { None }),
            "/api/timeline" => Op::Timeline(if post { Some(parse!()) } else { None }),
            "/api/performance" => Op::Performance(if post { Some(parse!()) } else { None }),
            _ => return StatusCode::NOT_FOUND.into_response(),
        };
        let (reply, rx) = oneshot::channel();
        let request = Box::new(Pending {
            grant: auth.unwrap(),
            op,
            reply,
        });
        let sent = match &self.queue {
            Queue::Local(tx) => tx.try_send(request).is_ok(),
            #[cfg(feature = "native")]
            Queue::Node(c) => c.submit_remote(request),
        };
        if !sent {
            return StatusCode::SERVICE_UNAVAILABLE.into_response();
        }
        match tokio::time::timeout(Duration::from_secs(3), rx).await {
            Ok(Ok(Ok(Data::State(v)))) => Json(v).into_response(),
            Ok(Ok(Ok(Data::Json(v)))) => Json(v).into_response(),
            Ok(Ok(Err((s, e)))) => error(s, &e),
            _ => StatusCode::SERVICE_UNAVAILABLE.into_response(),
        }
    }
}

/// Shared QR and browser destination for a bound desktop LAN listener.
/// The endpoint is a fragment, never a credential or an HTTP query.
pub fn pairing_url(addr: SocketAddr, origins: &[String]) -> Option<String> {
    let SocketAddr::V4(v4) = addr else {
        return None;
    };
    if v4.port() == 0 || !(v4.ip().is_private() || v4.ip().is_link_local()) {
        return None;
    }
    HOSTS
        .into_iter()
        .find(|host| origins.iter().any(|o| o == host))
        .map(|host| format!("{host}/#connect={addr}"))
}

// Never trust Host or forwarded headers to supply the pairing address.
fn desktop_router(addr: SocketAddr, gateway: Gateway) -> axum::Router {
    let target = pairing_url(addr, &gateway.origins);
    axum::Router::new().fallback(move |request: Request| {
        let gateway = gateway.clone();
        let target = target.clone();
        async move {
            if request.uri().path() == "/"
                && request.uri().query().is_none()
                && matches!(*request.method(), Method::GET | Method::HEAD)
            {
                if let Some(location) = target {
                    return (
                        [
                            (header::CACHE_CONTROL, "no-store"),
                            (header::REFERRER_POLICY, "no-referrer"),
                        ],
                        axum::response::Redirect::temporary(&location),
                    )
                        .into_response();
                }
            }
            gateway.handle(request).await
        }
    })
}

/// Owns only the HTTP listener, its bounded mailbox and the temporary draft.
/// The application continues to own the live session, frame clock and sender.
pub struct Server {
    addr: SocketAddr,
    gateway: Gateway,
    rx: mpsc::Receiver<Box<Pending>>,
    preview: Preview,
    shutdown: Option<oneshot::Sender<()>>,
    thread: Option<std::thread::JoinHandle<()>>,
}
impl Server {
    /// Host only. Give each client a fresh grant and revoke it on reassignment.
    pub fn issue_instrument_token(
        &self,
        owner: &str,
        origin: Option<String>,
        targets: Vec<ParameterRef>,
    ) -> Result<InstrumentGrant, String> {
        self.gateway.issue_instrument_token(owner, origin, targets)
    }
    pub fn revoke_instrument_token(&self, token: &str) {
        self.gateway.revoke_instrument_token(token)
    }
    pub fn start(addr: SocketAddr, pin: String, origins: Vec<String>) -> Result<Self, String> {
        if pin.len() != 4 || !pin.bytes().all(|b| b.is_ascii_digit()) {
            return Err("Expected four PIN digits".into());
        }
        let (tx, rx) = mpsc::sync_channel(32);
        let gateway = Gateway::new(Queue::Local(tx), pin, origins, Default::default())?;
        let listener = std::net::TcpListener::bind(addr).map_err(|e| e.to_string())?;
        let addr = listener.local_addr().map_err(|e| e.to_string())?;
        listener.set_nonblocking(true).map_err(|e| e.to_string())?;
        let (shutdown, done) = oneshot::channel();
        let handler = gateway.clone();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| e.to_string())?;
        let thread = std::thread::Builder::new()
            .name("studio-http".into())
            .spawn(move || {
                runtime.block_on(async move {
                    let Ok(listener) = tokio::net::TcpListener::from_std(listener) else {return};
                    let app = desktop_router(addr, handler);
                    tokio::select! {
                        _ = done => {},
                        _ = axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>()) => {}
                    }
                })
            })
            .map_err(|e| e.to_string())?;
        Ok(Self {
            addr,
            gateway,
            rx,
            preview: Preview::default(),
            shutdown: Some(shutdown),
            thread: Some(thread),
        })
    }
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }
    pub fn pump(&mut self, session: &mut EngineSession, output: Value) {
        self.gateway.check_scopes(&session.engine);
        session.engine.gestures.prune(session.engine.revision());
        for request in self.rx.try_iter().take(4) {
            request.execute(&mut session.engine, &mut self.preview, Some(&output), false)
        }
    }
    pub fn preview_snapshot(&mut self, session: &EngineSession, dt: f64) -> Option<Snapshot> {
        if !dt.is_finite() || dt < 0. || !self.preview.active(&session.engine, Instant::now()) {
            return None;
        }
        self.preview
            .evaluate(
                &session.engine,
                Instant::now(),
                dt,
                &session.engine.current_snapshot(),
            )
            .map(|(_, s)| s)
    }
    pub fn revoke(&mut self) {
        self.gateway.revoke();
        self.preview.clear();
    }
    pub fn stop(&mut self) {
        if let Some(tx) = self.shutdown.take() {
            let _ = tx.send(());
        }
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
        self.revoke()
    }
}
impl Drop for Server {
    fn drop(&mut self) {
        self.stop()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn desktop_pairing_uses_only_the_bound_private_address() {
        use tower::ServiceExt;
        async fn request(addr: &str, origins: &[&str], method: Method, path: &str) -> Response {
            let (tx, _rx) = mpsc::sync_channel(1);
            let g = Gateway::new(
                Queue::Local(tx),
                "1234".into(),
                origins.iter().map(|o| o.to_string()).collect(),
                Default::default(),
            )
            .unwrap();
            desktop_router(addr.parse().unwrap(), g)
                .oneshot(
                    Request::builder()
                        .method(method)
                        .uri(path)
                        .header("host", "other.invalid:1234")
                        .header("x-forwarded-host", "attacker.invalid")
                        .body(axum::body::Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap()
        }
        let addr = "192.168.7.3:49832";
        for method in [Method::GET, Method::HEAD] {
            for (origins, preferred) in [
                (vec![HOSTS[1], HOSTS[0]], HOSTS[0]),
                (vec![HOSTS[1]], HOSTS[1]),
            ] {
                let response = request(addr, &origins, method.clone(), "/").await;
                assert_eq!(response.status(), 307);
                assert_eq!(
                    response.headers()[header::LOCATION],
                    format!("{preferred}/#connect={addr}")
                );
                assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
                assert_eq!(response.headers()[header::REFERRER_POLICY], "no-referrer");
                assert!(axum::body::to_bytes(response.into_body(), 0)
                    .await
                    .unwrap()
                    .is_empty());
            }
        }
        assert_eq!(
            request("169.254.1.2:8080", &HOSTS, Method::GET, "/")
                .await
                .headers()[header::LOCATION],
            "https://schema-studio.domj.net/#connect=169.254.1.2:8080"
        );
        for other in [
            "192.168.1.20:0",
            "0.0.0.0:8080",
            "127.0.0.1:8080",
            "203.0.113.1:8080",
            "[::1]:8080",
        ] {
            assert!(!request(other, &HOSTS, Method::GET, "/")
                .await
                .status()
                .is_redirection());
        }
        assert!(!request(addr, &[], Method::GET, "/")
            .await
            .status()
            .is_redirection());
        assert!(!request(addr, &HOSTS, Method::POST, "/")
            .await
            .status()
            .is_redirection());
        assert!(!request(addr, &HOSTS, Method::GET, "/?pin=1234")
            .await
            .status()
            .is_redirection());
        assert_eq!(
            request(addr, &HOSTS, Method::GET, "/api/state")
                .await
                .status(),
            401
        );
    }

    #[test]
    fn revoked_commands_already_in_the_queue_are_inert() {
        let mut session = EngineSession::new(crate::model::Project::demo()).unwrap();
        let rev = session.engine.revision();
        let (tx, mut rx) = oneshot::channel();
        let grant = Grant {
            epoch: 0,
            sequence: Default::default(),
            alive: Arc::new(AtomicBool::new(true)),
            expires: Instant::now() + TTL,
            origin: None,
            targets: None,
        };
        let request = Pending {
            grant: grant.clone(),
            reply: tx,
            op: Op::Command(Box::new(CommandRequest {
                expected_revision: Some(rev),
                command: crate::engine::Command::SetDimmer {
                    fixture: "fixture-1".into(),
                    value: 0.1,
                },
            })),
        };
        grant.revoke();
        request.execute(&mut session.engine, &mut Preview::default(), None, false);
        assert!(matches!(
            rx.try_recv(),
            Ok(Err((StatusCode::UNAUTHORIZED, _)))
        ));
        assert_eq!(session.engine.revision(), rev);
    }
}
