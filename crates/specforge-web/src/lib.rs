//! The optional local web server for SpecForge.
//!
//! A transport adapter, not new behaviour: it wraps an [`openspec_app::AppService`]
//! (the same brain the desktop shell and terminal frontend render) with an HTTP
//! command endpoint and a one-way SSE event stream, and serves the same React
//! bundle the desktop app uses.
//!
//! Two entry points share one core ([`serve`]):
//! - **embedded** — the running desktop app calls `serve(svc.clone(), addr)` on
//!   the `AppService` it already holds, so the browser mirrors live desktop
//!   state with a single watcher and no second writer. Always loopback.
//! - **standalone** — the `specforge-serve` binary bootstraps its own
//!   `AppService` from the shared config dir and serves only the web UI.
//!   Binds loopback by default; an operator may explicitly request a
//!   non-loopback bind on the command line.
//!
//! While bound to loopback, the server validates request `Host`/`Origin`
//! against an allowlist, so an unrelated web page in the user's browser cannot
//! drive workspace registration or artifact reads against the local
//! filesystem. An explicit non-loopback bind (standalone binary only)
//! disables that allowlist entirely — see `design.md`'s Decision 3 in the
//! `add-network-bind-serve` change for exactly what that trades away.
//!
//! The browser skin reviews pull requests (`pull-request-actions`:
//! *Pull-Request Reviews in the Desktop App and the Browser Skin*): the
//! review-action commands live in [`review`], which the invoke handler
//! consults before the general command table, and the event stream carries
//! `review-action-changed` beside the shared cache events and service notices
//! (*Review Action State Synchronises Every Review Surface*). Those commands
//! are answered only under the allowlist (a loopback bind) and only for a
//! request that carries an `Origin`; a non-loopback bind refuses every one of
//! them with a 403 (*Browser Review Actions Hold to the Trusted Boundary*).
//! Three things stay off this transport altogether, with no
//! arm anywhere: the credential setters, the window and link openers, and the
//! desktop's native `submit_review`.

mod assets;
pub mod dispatch;
mod review;
mod sse;
pub mod tailscale;

use axum::{
    extract::{DefaultBodyLimit, State},
    http::{header, Extensions, HeaderMap, Request, StatusCode, Version},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use openspec_app::AppService;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex};
use tokio::sync::broadcast;
use tower_http::compression::{
    predicate::{DefaultPredicate, Predicate},
    CompressionLayer, CompressionLevel,
};

/// Shared server state. Cheaply cloneable — `AppService` shares its handles via
/// `Arc`, and `extra_tx` is a broadcast sender.
#[derive(Clone)]
pub struct AppState {
    pub svc: AppService,
    /// App-level events that are *not* derived from a `CacheEvent` (today only
    /// `workspace-presentation-updated`, emitted by the dispatch layer after a
    /// presentation write). The SSE stream merges this with the watcher's
    /// `CacheEvent` stream so the browser sees both.
    pub extra_tx: broadcast::Sender<(String, Value)>,
    /// How many event-stream connections each page currently holds.
    ///
    /// A page's document watches are released when its stream ends — but
    /// "ends" includes `EventSource`'s own reconnect after any transient drop,
    /// and the page is still very much alive on the other side of it. Counting
    /// connections is what tells a reconnect apart from a closed tab: the
    /// release only fires once a client has no connection left, and even then
    /// only after a grace period long enough for the browser's retry to land.
    /// See `sse::release_after_grace`.
    pub document_clients: Arc<Mutex<HashMap<String, usize>>>,
    /// What review actions need from the transport: whether this server's
    /// trust mode permits them at all, and the frozen draft revisions the
    /// page has been asked to confirm. See `review.rs`.
    pub(crate) review: review::ReviewState,
}

/// Build the HTTP application for an `AppService`, with the trust boundary set
/// for a **loopback** bind (today's default allowlist semantics). Pure and
/// socket-free, so existing tests can drive it via `oneshot` without naming a
/// bind address. A real, possibly non-loopback, address goes through
/// [`router_with_bind`] instead — [`serve`] does this for you.
pub fn router(svc: AppService) -> Router {
    router_with_bind(svc, IpAddr::V4(std::net::Ipv4Addr::LOCALHOST))
}

/// Build the HTTP application for an `AppService`, with the trust boundary
/// resolved for `bind`: a loopback address keeps today's allowlist; a
/// non-loopback address switches the guard to [`TrustMode::AnyAuthority`]
/// (see `design.md` Decision 3). Pure and socket-free, so tests can drive it
/// via `oneshot`.
///
/// Resolves the trust boundary inline, which may run Tailscale discovery for
/// up to its bound; [`serve`] resolves it on the blocking pool instead.
pub fn router_with_bind(svc: AppService, bind: IpAddr) -> Router {
    // Resolve the trust-boundary inputs once (discovery may shell out) before
    // the service moves into `AppState`.
    let guard = build_guard_config(&svc, bind);
    router_with_guard(svc, guard)
}

/// Build the HTTP application around trust-boundary inputs already resolved,
/// so a caller on an async runtime can resolve them off it first (`web-ui`:
/// *Bounded Tailscale Name Discovery*).
fn router_with_guard(svc: AppService, guard: GuardConfig) -> Router {
    let (extra_tx, _) = broadcast::channel(64);
    let state = AppState {
        svc,
        extra_tx,
        document_clients: Arc::new(Mutex::new(HashMap::new())),
        // Review actions follow the trust mode: on under the allowlist, off
        // under the any-authority mode of an explicit network bind.
        review: review::ReviewState::new(guard.trust.is_allowlist()),
    };
    Router::new()
        .route(
            "/api/invoke",
            post(invoke_handler).layer(DefaultBodyLimit::max(INVOKE_BODY_LIMIT)),
        )
        .route("/api/events", get(sse::events_handler))
        .fallback(assets::static_handler)
        .layer(middleware::from_fn_with_state(guard, authority_guard))
        // Outside the guard, so every response the router produces — the
        // bundle, the shell, `/api/invoke` results and their error envelopes,
        // and the guard's own refusals — is eligible.
        .layer(compression_layer())
        .with_state(state)
}

/// Response compression (`web-ui`: *Compressed Responses Except the Event
/// Stream*): Brotli or gzip, whichever the client's `Accept-Encoding`
/// prefers; identity when it advertises neither.
///
/// The predicate is what keeps `/api/events` unbuffered: `DefaultPredicate`
/// skips `text/event-stream` (an encoder would hold events until it flushed),
/// raster images, gRPC and bodies under 32 bytes, and
/// [`assets::is_compressible`] — the same rule the static handler uses for
/// `Vary` — also skips the already-compressed WOFF fonts.
///
/// The quality is explicit, not the library default, and one level applies
/// to both encodings. Measured on the bundle's 1.07 MB main chunk: Brotli q4
/// gives 322.6 KB, no smaller than gzip at 6 (321.7 KB), so it would buy
/// nothing for the codec's added binary size; q5 gives 295.3 KB (8% smaller)
/// for about 19 ms of CPU per MB in a release build, and q6 only reaches
/// 292.7 KB. At 5, gzip gives 324.5 KB. A maximum-quality Brotli pass would
/// cost on the order of a second per megabyte; immutable caching means each
/// client pays the chosen cost once per build anyway.
///
/// Compression as a length side channel (BREACH) needs a response that
/// reflects attacker-chosen input next to a secret, and an attacker able to
/// make the browser send requests and observe their sizes. `/api/invoke`
/// returns no credential — provider tokens are write-only — and the
/// authority guard still runs inside this layer: under a loopback bind its
/// `Origin` check stops a cross-origin page from driving the endpoint, and an
/// explicit network bind has already set that check aside by design
/// (`web-ui`: *Localhost Trust Boundary*). Compressing the results changes
/// neither, so it is accepted under every bind.
fn compression_layer() -> CompressionLayer<impl Predicate> {
    let content_type_rule = |_: StatusCode, _: Version, headers: &HeaderMap, _: &Extensions| {
        headers
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .is_none_or(assets::is_compressible)
    };
    CompressionLayer::new()
        .br(true)
        .gzip(true)
        .quality(CompressionLevel::Precise(5))
        .compress_when(DefaultPredicate::new().and(content_type_rule))
}

/// Gate 2 (`Host`/`Origin`) trust mode. `Allowlist` is today's behaviour: only
/// the listed authorities pass. `AnyAuthority` is the explicit-network-bind
/// bypass (see `design.md` Decision 3) — a two-variant enum rather than a
/// `"*"` sentinel pushed into the allowlist `Vec`, so the bypass is a branch a
/// reader has to see, not a magic string they have to already know about.
#[derive(Clone)]
enum TrustMode {
    Allowlist(Arc<Vec<String>>),
    AnyAuthority,
}

impl TrustMode {
    /// Whether requests are held to the allowlist, which is to say the server
    /// is bound to loopback. Review actions are answered only then: under
    /// `AnyAuthority` anyone who can reach the port would otherwise be able to
    /// review as the configured account.
    fn is_allowlist(&self) -> bool {
        matches!(self, TrustMode::Allowlist(_))
    }
}

/// Per-request trust-boundary inputs, resolved once when the router is built.
#[derive(Clone)]
struct GuardConfig {
    /// Gate 2: which `Host`/`Origin` values are accepted.
    trust: TrustMode,
    /// Gate 3: Tailscale logins permitted for non-loopback (tailnet) requests.
    /// Empty = trust the whole tailnet. Always empty when `trust` is
    /// `AnyAuthority` — startup refuses that combination before the router is
    /// ever built (see [`login_gate_would_be_voided`] and `design.md`
    /// Decision 5).
    allowed_logins: Arc<Vec<String>>,
}

/// Build the guard inputs from settings and the resolved bind address: a
/// non-loopback bind yields [`TrustMode::AnyAuthority`] (gate 2 disabled —
/// `design.md` Decision 3); a loopback bind yields today's allowlist,
/// unchanged, plus the resolved tailnet name when Tailscale Serve access is
/// on. Tailscale discovery (which may shell `tailscale status`) happens here,
/// once, not per request — and is skipped entirely under `AnyAuthority`,
/// since the allowlist it would feed is bypassed anyway.
fn build_guard_config(svc: &AppService, bind: IpAddr) -> GuardConfig {
    let ts = svc.settings.web_config().tailscale;
    let allowed_logins = Arc::new(ts.allowed_logins);

    if !is_loopback_bind(bind) {
        return GuardConfig {
            trust: TrustMode::AnyAuthority,
            allowed_logins,
        };
    }

    let mut allowed = vec![
        "localhost".to_string(),
        "127.0.0.1".to_string(),
        "::1".to_string(),
    ];
    if ts.enabled {
        if let Some(name) = tailscale::resolve_name(ts.name.as_deref()) {
            allowed.push(name);
        }
    }
    GuardConfig {
        trust: TrustMode::Allowlist(Arc::new(allowed)),
        allowed_logins,
    }
}

/// Whether `bind` is a loopback address — gate 1, who can open a socket at
/// all. Not to be confused with [`is_loopback_authority`], which classifies a
/// `Host`/`Origin` *string* (gate 2). `IpAddr::is_loopback` already implements
/// exactly this classification (`127.0.0.0/8` and `::1`; `0.0.0.0`/`::` are
/// "unspecified", not loopback) — named and exported so `specforge-serve`'s
/// startup checks and this crate's guard share one definition.
pub fn is_loopback_bind(bind: IpAddr) -> bool {
    bind.is_loopback()
}

/// Whether starting would silently defeat the configured Tailscale login
/// gate: a non-loopback bind combined with a non-empty login allow-list. That
/// gate's trust in the `Tailscale-User-Login` header depends entirely on the
/// server binding loopback (`design.md` Decision 5, and the `Tailscale Serve
/// Access` requirement) — once any peer can reach the port directly, the
/// header is forgeable, so the honest response is to refuse to start rather
/// than silently serve with the restriction no longer enforced. Pure and
/// unit-testable without a socket or an `AppService`.
pub fn login_gate_would_be_voided(bind: IpAddr, allowed_logins: &[String]) -> bool {
    !is_loopback_bind(bind) && !allowed_logins.is_empty()
}

/// Bind `addr` and serve until the process exits. `addr`'s interface decides
/// the trust boundary: loopback keeps the request-authority allowlist in
/// force; a non-loopback bind (standalone binary only — see
/// [`login_gate_would_be_voided`] for the startup check that must run first)
/// disables it, per `design.md` Decision 3.
///
/// The trust boundary is resolved on the blocking pool, because Tailscale
/// discovery shells out and may take up to its bound: a hung Tailscale CLI
/// delays start-up by at most that bound and never stalls an async worker.
pub async fn serve(svc: AppService, addr: SocketAddr) -> std::io::Result<()> {
    let svc_for_guard = svc.clone();
    let guard = tokio::task::spawn_blocking(move || build_guard_config(&svc_for_guard, addr.ip()))
        .await
        .map_err(std::io::Error::other)?;
    let app = router_with_guard(svc, guard);
    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await
}

/// The `{ command, args }` request body — mirrors Tauri's `invoke(command, args)`.
#[derive(Deserialize)]
struct InvokeRequest {
    command: String,
    /// Absent / `null` for no-arg commands.
    #[serde(default)]
    args: Value,
}

/// `POST /api/invoke` — dispatch one command and return its JSON result, or a
/// `{ "error": "..." }` envelope with a 4xx status the frontend turns into a
/// thrown error (matching how a rejected Tauri command surfaces).
///
/// Review actions are answered by [`review`] and never reach the command
/// table. They are the one place the envelope differs: a refusal the composer
/// must read carries `refusal` beside `error`, and a request the boundary
/// turns away is answered 403.
async fn invoke_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<InvokeRequest>,
) -> Response {
    if review::is_review_command(&req.command) {
        // Read exactly as the authority guard reads it, so a present `Origin`
        // here is one the guard checked: a value that is not text is skipped
        // there, and counts as absent here.
        let origin = headers.get(header::ORIGIN).and_then(|v| v.to_str().ok());
        return match review::invoke(&state.svc, &state.review, origin, &req.command, req.args).await
        {
            Ok(value) => (StatusCode::OK, Json(value)).into_response(),
            Err(error) => error.into_response(),
        };
    }
    match dispatch::dispatch(&state.svc, &state.extra_tx, &req.command, req.args).await {
        Ok(value) => (StatusCode::OK, Json(value)).into_response(),
        Err(message) => (
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({ "error": message })),
        )
            .into_response(),
    }
}

/// Configurable trust boundary. Reachability (the bind address, gate 1) and
/// origin defense (gates 2/3) are separate jobs; this enforces the latter:
///
/// - under [`TrustMode::Allowlist`] (loopback bind): the `Host` must be an
///   allowed authority — always a loopback name, plus the host's own tailnet
///   name when Tailscale Serve access is on. Blocks DNS-rebinding;
///   `tailscale serve` preserves the original `Host`, so the tailnet name
///   must be allowed for serve-proxied requests to pass. The `Origin`, when
///   present, must also be allowed — blocks a cross-origin page's
///   `fetch`/`EventSource`. The allowlist is specific names only, never a
///   wildcard, so relaxing reachability never relaxes this check. When a
///   login allow-list is configured, a request that did not come straight
///   from this machine must additionally carry an allowed
///   `Tailscale-User-Login`. That header is trustworthy only because the
///   server binds loopback — `tailscale serve` is then the sole non-local
///   path and it strips any client-supplied copy. Whether a request came
///   through that proxy is read from what the proxy adds
///   ([`arrived_through_a_proxy`]) as well as from its `Host`: `Host` is the
///   client's to choose, and a tailnet client naming a loopback host must
///   not be taken for the desktop.
/// - under [`TrustMode::AnyAuthority`] (explicit non-loopback bind): `Host`
///   and `Origin` are accepted unconditionally — the operator asking for a
///   network bind has declared that network trusted (`design.md` Decision
///   3). The login gate (gate 3) is unreachable in this mode by
///   construction: startup already refused to combine a non-loopback bind
///   with a non-empty login allow-list (`login_gate_would_be_voided`), so
///   `allowed_logins` is guaranteed empty here.
async fn authority_guard(
    State(guard): State<GuardConfig>,
    req: Request<axum::body::Body>,
    next: Next,
) -> Response {
    let headers = req.headers();
    let host = headers.get(header::HOST).and_then(|v| v.to_str().ok());

    let allowed = match &guard.trust {
        TrustMode::AnyAuthority => {
            // Gate 2 is deliberately bypassed here (`design.md` Decision 3).
            // Gate 3 must be unreachable too: startup refuses to start if a
            // non-loopback bind carries a non-empty login allow-list, so this
            // can only be empty. If it ever isn't, that invariant broke
            // upstream of this request — fail loudly in debug/test builds
            // rather than silently trusting a now-forgeable header.
            debug_assert!(
                guard.allowed_logins.is_empty(),
                "AnyAuthority must never carry a non-empty login allow-list; \
                 startup should have refused to start"
            );
            return next.run(req).await;
        }
        TrustMode::Allowlist(allowed) => allowed,
    };

    let host_ok = host
        .map(|h| is_allowed_authority(h, allowed))
        .unwrap_or(false);
    if !host_ok {
        return (StatusCode::FORBIDDEN, "forbidden: host not allowed").into_response();
    }

    if let Some(origin) = headers.get(header::ORIGIN).and_then(|v| v.to_str().ok()) {
        if !is_allowed_authority(origin, allowed) {
            return (StatusCode::FORBIDDEN, "forbidden: cross-origin request").into_response();
        }
    }

    // Per-user gate: a request that reached this server through a proxy must
    // carry an allowed Tailscale identity when a login allow-list is
    // configured. A request made directly on this machine (the desktop / an
    // SSH tunnel) never requires a login. A loopback `Host` alone does not
    // prove that: it is the client's to send, so a request carrying a
    // proxy's headers is held to the gate whatever host it names.
    let host_is_loopback = host.map(is_loopback_authority).unwrap_or(false);
    let direct = host_is_loopback && !arrived_through_a_proxy(headers);
    if !direct && !guard.allowed_logins.is_empty() {
        let authorized = headers
            .get("tailscale-user-login")
            .and_then(|v| v.to_str().ok())
            .map(|login| {
                guard
                    .allowed_logins
                    .iter()
                    .any(|allowed| allowed.eq_ignore_ascii_case(login))
            })
            .unwrap_or(false);
        if !authorized {
            return (StatusCode::FORBIDDEN, "forbidden: user not authorized").into_response();
        }
    }

    next.run(req).await
}

/// The largest `/api/invoke` body accepted. A whole-draft edit resends every
/// item: a draft may hold 100 comments and replies of 30 KiB each, and a
/// summary, about 3 MiB of prose, and JSON writes a control character as six
/// bytes. The framework's default of 2 MiB would refuse a draft the service
/// accepts, with an answer the composer cannot word.
const INVOKE_BODY_LIMIT: usize = 20 * 1024 * 1024;

/// The headers a reverse proxy adds to a request it forwards. `tailscale
/// serve` sets the `X-Forwarded-*` trio on every request and the
/// `Tailscale-*` identity headers for a tailnet user, and removes any copy the
/// client sent.
const PROXY_HEADERS: [&str; 7] = [
    "x-forwarded-for",
    "x-forwarded-host",
    "x-forwarded-proto",
    "forwarded",
    "tailscale-user-login",
    "tailscale-user-name",
    "tailscale-headers-info",
];

/// Whether `headers` carry any mark of a reverse proxy, which is to say the
/// request did not come straight from a client on this machine. A local
/// client that forges one only holds itself to the login gate.
fn arrived_through_a_proxy(headers: &header::HeaderMap) -> bool {
    PROXY_HEADERS.iter().any(|name| headers.contains_key(*name))
}

/// Whether an authority/origin string matches one of the allowed names, ignoring
/// scheme, port, and ASCII case.
fn is_allowed_authority(value: &str, allowed: &[String]) -> bool {
    let host = host_part(value);
    allowed.iter().any(|a| a.eq_ignore_ascii_case(host))
}

/// Whether an authority/origin string names a loopback host, ignoring scheme and
/// port (`http://localhost:4317` → `localhost`, `127.0.0.1:4317` → `127.0.0.1`,
/// `[::1]:4317` → `::1`).
fn is_loopback_authority(value: &str) -> bool {
    matches!(host_part(value), "localhost" | "127.0.0.1" | "::1")
}

/// Extract the bare host from a scheme/authority/port string.
fn host_part(value: &str) -> &str {
    let value = value
        .strip_prefix("http://")
        .or_else(|| value.strip_prefix("https://"))
        .unwrap_or(value);
    // Drop any path (Origin is host-only, but be defensive).
    let value = value.split('/').next().unwrap_or(value);
    // IPv6 literal: `[::1]` or `[::1]:port`.
    if let Some(rest) = value.strip_prefix('[') {
        return rest.split(']').next().unwrap_or(rest);
    }
    // `host:port` → `host`. No colon → the whole string.
    value.rsplit_once(':').map(|(h, _)| h).unwrap_or(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loopback_authorities_recognised() {
        for v in [
            "localhost",
            "localhost:4317",
            "127.0.0.1:4317",
            "http://localhost:4317",
            "https://127.0.0.1",
            "[::1]:4317",
            "http://[::1]:4317",
        ] {
            assert!(is_loopback_authority(v), "{v} should be loopback");
        }
    }

    #[test]
    fn non_loopback_authorities_rejected() {
        for v in [
            "evil.com",
            "evil.com:4317",
            "http://evil.com",
            "169.254.1.1:4317",
            "example.localhost.evil.com",
        ] {
            assert!(!is_loopback_authority(v), "{v} should be rejected");
        }
    }

    // ---- is_loopback_bind (gate 1: who can open a socket) -----------------

    #[test]
    fn loopback_binds_recognised() {
        for v in ["127.0.0.1", "127.0.0.42", "::1"] {
            let addr: IpAddr = v.parse().unwrap();
            assert!(is_loopback_bind(addr), "{v} should be loopback");
        }
    }

    #[test]
    fn non_loopback_binds_recognised() {
        for v in ["0.0.0.0", "192.168.1.5", "::"] {
            let addr: IpAddr = v.parse().unwrap();
            assert!(!is_loopback_bind(addr), "{v} should not be loopback");
        }
    }

    // ---- login_gate_would_be_voided (design.md Decision 5) ----------------

    #[test]
    fn login_gate_voided_only_when_non_loopback_bind_meets_configured_logins() {
        let logins = vec!["alice@example.com".to_string()];
        let none: Vec<String> = Vec::new();
        let non_loopback: IpAddr = "0.0.0.0".parse().unwrap();
        let loopback: IpAddr = "127.0.0.1".parse().unwrap();

        assert!(
            login_gate_would_be_voided(non_loopback, &logins),
            "non-loopback bind + configured logins must refuse to start"
        );
        assert!(
            !login_gate_would_be_voided(non_loopback, &none),
            "non-loopback bind + empty allow-list must be allowed"
        );
        assert!(
            !login_gate_would_be_voided(loopback, &logins),
            "loopback bind + configured logins must be allowed"
        );
        assert!(!login_gate_would_be_voided(loopback, &none));
    }
}
