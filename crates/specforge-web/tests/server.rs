//! HTTP-level tests driving the router via `oneshot` (no socket bound).
//!
//! Cover the command transport (round-trip + unknown-command rejection) and the
//! loopback trust boundary (cross-origin and non-loopback host refused,
//! same-origin loopback allowed), the review-action commands and the boundary
//! they hold to, the bundle's HTTP caching and response compression. The
//! `CacheEvent → SSE` wiring is covered by the in-crate `sse` tests; the
//! name/payload mapping by `openspec-app`'s `event_envelope` tests.

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use http_body_util::BodyExt;
use tower::ServiceExt;

fn test_router() -> (axum::Router, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let svc = openspec_app::AppService::bootstrap(dir.path().to_path_buf());
    (specforge_web::router(svc), dir)
}

/// The commands that stay off the web transport, with the argument shapes a
/// desktop frontend sends: the two credential setters, and the retired
/// `submit_review`, which no transport answers any more. The web transport
/// must answer every one of them as an unknown command, under every trust
/// mode (`web-ui`: *Read-Only Parity With the Desktop Frontend*;
/// `settings-view`: *Provider Credential Editing Is Desktop-Only*).
const DESKTOP_ONLY_COMMANDS: [(&str, &str); 3] = [
    ("set_github_token", r#"{"token":"ghp_s3cret"}"#),
    (
        "set_bitbucket_credentials",
        r#"{"username":"ada","apiToken":"s3cret-token"}"#,
    ),
    (
        "submit_review",
        r#"{"reference":{"provider":"github","owner":"acme","repo":"api","number":42},"expectedRevision":1}"#,
    ),
];

/// The review-action commands the web transport shares with the desktop,
/// with the argument shapes the frontend sends, and what a server that has
/// never listed the pull request answers each: the state read succeeds, and
/// each action reaches the service and is refused by it with this structured
/// kind. A refusal by the service is the proof the command ran; an unknown
/// command or a boundary refusal would mean it did not.
const SHARED_REVIEW_COMMANDS: [(&str, &str, Option<&str>); 5] = [
    (
        "act_on_pull_request",
        r#"{"reference":{"provider":"github","owner":"acme","repo":"api","number":42},"action":{"kind":"close"}}"#,
        Some("blocked"),
    ),
    (
        "act_on_pull_request",
        r#"{"reference":{"provider":"github","owner":"acme","repo":"api","number":42},"action":{"kind":"addInlineComment","path":"a.rs","side":"new","line":3,"body":"Here."}}"#,
        Some("blocked"),
    ),
    (
        "act_on_pull_request",
        r#"{"reference":{"provider":"github","owner":"acme","repo":"api","number":42},"action":{"kind":"replyToThread","threadId":"PRRT_1","body":"Agreed."}}"#,
        Some("blocked"),
    ),
    (
        "act_on_pull_request",
        r#"{"reference":{"provider":"github","owner":"acme","repo":"api","number":42},"action":{"kind":"submitReview","decision":"approve"}}"#,
        Some("blocked"),
    ),
    (
        "get_review_action_state",
        r#"{"reference":{"provider":"github","owner":"acme","repo":"api","number":42}}"#,
        None,
    ),
];

/// Every review-action command this transport answers, with arguments.
fn every_review_command() -> Vec<(&'static str, &'static str)> {
    SHARED_REVIEW_COMMANDS
        .iter()
        .map(|(command, args, _)| (*command, *args))
        .collect()
}

/// A router that also hands back the service it serves, so a refusal test can
/// prove nothing changed behind it.
fn router_and_service() -> (axum::Router, openspec_app::AppService, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let svc = openspec_app::AppService::bootstrap(dir.path().to_path_buf());
    (specforge_web::router(svc.clone()), svc, dir)
}

/// POST `body` to `/api/invoke` with an explicit authority, optional Origin
/// and optional Tailscale login — the request shape each trust mode sees.
fn invoke_request_as(
    host: &str,
    origin: Option<&str>,
    login: Option<&str>,
    body: &str,
) -> Request<Body> {
    let mut b = Request::builder()
        .method("POST")
        .uri("/api/invoke")
        .header(header::HOST, host)
        .header(header::CONTENT_TYPE, "application/json");
    if let Some(origin) = origin {
        b = b.header(header::ORIGIN, origin);
    }
    if let Some(login) = login {
        b = b.header("tailscale-user-login", login);
    }
    b.body(Body::from(body.to_string())).unwrap()
}

/// Every desktop-only command is refused as unknown through this trust mode,
/// with the exact error the command table produces — not a provider or action
/// error, which would mean the command ran.
async fn assert_desktop_only_refused(
    app: axum::Router,
    host: &str,
    origin: Option<&str>,
    login: Option<&str>,
) {
    for (command, args) in DESKTOP_ONLY_COMMANDS {
        let body = format!(r#"{{"command":"{command}","args":{args}}}"#);
        let res = app
            .clone()
            .oneshot(invoke_request_as(host, origin, login, &body))
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::UNPROCESSABLE_ENTITY, "{command}");
        let body = res.into_body().collect().await.unwrap().to_bytes();
        let value: serde_json::Value = serde_json::from_slice(&body).unwrap();
        let expected = format!("unknown command: {command}");
        assert_eq!(value["error"].as_str(), Some(expected.as_str()), "{value}");
    }
}

/// Nothing behind the router moved: settings are byte-for-byte what they
/// were, no credential became available, and the retired review-action
/// journal was never created.
fn assert_desktop_only_left_state_alone(
    svc: &openspec_app::AppService,
    settings_before: &serde_json::Value,
    dir: &std::path::Path,
) {
    assert_eq!(
        &serde_json::to_value(svc.settings.snapshot()).unwrap(),
        settings_before,
        "a desktop-only command changed settings"
    );
    assert!(
        !svc.settings.github_config_view().credential_available
            && !svc.settings.bitbucket_config_view().credential_available,
        "a credential setter stored a secret"
    );
    assert!(
        !dir.join("pull-request-actions.json").exists(),
        "a review command reached the action journal"
    );
}

/// A GET against `path` with a loopback `Host`, matching a real browser
/// navigation or asset fetch (no `Origin` — the authority guard only checks
/// it when present).
fn get_request(path: &str) -> Request<Body> {
    Request::builder()
        .method("GET")
        .uri(path)
        .header(header::HOST, "localhost:4317")
        .body(Body::empty())
        .unwrap()
}

/// `<repo root>/dist` — the same directory `assets::static_handler`'s
/// `RustEmbed` reads from at runtime in a debug build (see
/// `crates/specforge-web/src/assets.rs`), located the same way: relative to
/// this crate's own manifest directory.
fn dist_dir() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../dist")
}

fn index_html_bytes() -> Vec<u8> {
    std::fs::read(dist_dir().join("index.html"))
        .expect("dist/index.html must exist — run `bun run build` first")
}

/// One bundled asset's path relative to `dist/` (e.g. `assets/index-abc123.js`).
/// Vite content-hashes every filename under `dist/assets/`, so there is no
/// stable name to hardcode — discover a real one instead.
fn any_asset_path() -> String {
    let assets_dir = dist_dir().join("assets");
    let entry = std::fs::read_dir(&assets_dir)
        .expect("dist/assets must exist — run `bun run build` first")
        .filter_map(|e| e.ok())
        .find(|e| e.path().is_file())
        .expect("dist/assets must contain at least one file");
    format!("assets/{}", entry.file_name().to_string_lossy())
}

fn invoke_request(body: &str) -> Request<Body> {
    Request::builder()
        .method("POST")
        .uri("/api/invoke")
        .header(header::HOST, "localhost:4317")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .unwrap()
}

#[tokio::test]
async fn known_command_round_trips() {
    let (app, _dir) = test_router();
    // Empty registry → 0 active logical changes.
    let res = app
        .oneshot(invoke_request(
            r#"{"command":"get_active_count","args":{}}"#,
        ))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = res.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(&body[..], b"0");
}

#[tokio::test]
async fn list_workspaces_round_trips_to_empty_array() {
    let (app, _dir) = test_router();
    let res = app
        .oneshot(invoke_request(r#"{"command":"list_workspaces","args":{}}"#))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = res.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(&body[..], b"[]");
}

/// The reading-width pair over the web transport.
///
/// This is the failure `src/CLAUDE.md` calls the likeliest one: a command
/// registered in the Tauri handler list but missing an arm here works in
/// `bun tauri dev` and fails at runtime in the browser with `unknown command`,
/// and neither `tsc` nor `cargo` says a word. Asserting the round trip is what
/// catches it.
#[tokio::test]
async fn document_width_round_trips_over_the_web_transport() {
    let (app, _dir) = test_router();

    let res = app
        .clone()
        .oneshot(invoke_request(
            r#"{"command":"get_document_width","args":{}}"#,
        ))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = res.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(
        &body[..],
        b"\"default\"",
        "unset settings read as the default rung"
    );

    let res = app
        .clone()
        .oneshot(invoke_request(
            r#"{"command":"set_document_width","args":{"width":"full"}}"#,
        ))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    let res = app
        .oneshot(invoke_request(
            r#"{"command":"get_document_width","args":{}}"#,
        ))
        .await
        .unwrap();
    let body = res.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(&body[..], b"\"full\"");
}

/// An unrecognised rung over the wire must not be an error either: the same
/// tolerance the settings file gets, for the same reason — the frontend and the
/// backend are hand-mirrored, so a value neither side agrees on should land on
/// the default rather than fail the call.
#[tokio::test]
async fn an_unknown_document_width_is_accepted_as_the_default_rung() {
    let (app, _dir) = test_router();

    let res = app
        .clone()
        .oneshot(invoke_request(
            r#"{"command":"set_document_width","args":{"width":"ultrawide"}}"#,
        ))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    let res = app
        .oneshot(invoke_request(
            r#"{"command":"get_document_width","args":{}}"#,
        ))
        .await
        .unwrap();
    let body = res.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(&body[..], b"\"default\"");
}

/// The appearance pair over the web transport, for the reason the reading
/// width's round trip above gives: a missing arm fails only at runtime in the
/// browser (`settings-view`: *Appearance is offered in the browser skin*).
#[tokio::test]
async fn appearance_round_trips_over_the_web_transport() {
    let (app, _dir) = test_router();

    let res = app
        .clone()
        .oneshot(invoke_request(r#"{"command":"get_appearance","args":{}}"#))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = res.into_body().collect().await.unwrap().to_bytes();
    let value: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(
        value,
        serde_json::json!({ "theme": "forge", "scheme": "system" }),
        "unset settings read as Forge in the System scheme"
    );

    let res = app
        .clone()
        .oneshot(invoke_request(
            r#"{"command":"set_appearance","args":{"appearance":{"theme":"mycelium","scheme":"dark"}}}"#,
        ))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    let res = app
        .oneshot(invoke_request(r#"{"command":"get_appearance","args":{}}"#))
        .await
        .unwrap();
    let body = res.into_body().collect().await.unwrap().to_bytes();
    let value: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(
        value,
        serde_json::json!({ "theme": "mycelium", "scheme": "dark" })
    );
}

#[tokio::test]
async fn unknown_command_is_rejected() {
    let (app, _dir) = test_router();
    let res = app
        .oneshot(invoke_request(r#"{"command":"bogus","args":{}}"#))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let body = res.into_body().collect().await.unwrap().to_bytes();
    let value: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert!(value["error"].as_str().unwrap().contains("unknown command"));
}

#[tokio::test]
async fn desktop_only_command_is_rejected_with_a_clear_message() {
    let (app, _dir) = test_router();
    let res = app
        .oneshot(invoke_request(
            r#"{"command":"get_launch_on_login","args":{}}"#,
        ))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let body = res.into_body().collect().await.unwrap().to_bytes();
    let value: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert!(value["error"].as_str().unwrap().contains("launch-on-login"));
}

/// Every credential setter, and the retired `submit_review`, is
/// unknown over HTTP, exactly as it is in the dispatch table, with or without
/// an `Origin` — and nothing behind the router moves: no credential becomes
/// available, no settings file appears, and the review-action journal is never
/// created (`web-ui`: *Command Transport Mirrors the In-Process Command
/// Surface*; `settings-view`: *Provider Credential Editing Is Desktop-Only*).
/// Reviewing from the browser did not bring credential entry with it, and its
/// submission is the page's own two steps, never the native command.
#[tokio::test]
async fn credential_setters_and_the_native_submit_are_unknown_over_http() {
    let (app, svc, dir) = router_and_service();
    let settings_before = serde_json::to_value(svc.settings.snapshot()).unwrap();
    assert_desktop_only_refused(app.clone(), "localhost:4317", None, None).await;
    assert_desktop_only_refused(app, "localhost:4317", Some("http://localhost:4317"), None).await;
    assert_desktop_only_left_state_alone(&svc, &settings_before, dir.path());
}

/// The artifact-link open operation is a deliberate carve-out from the
/// command-transport mirror contract (`web-ui` capability, *Link Handling in
/// the Browser Skin*): it acts on the *serving host's* filesystem/OS, so it
/// must never be reachable from a browser request. A regression guard against
/// some future change accidentally wiring a mirror arm for it.
#[tokio::test]
async fn open_artifact_link_is_not_mirrored() {
    let (app, _dir) = test_router();
    let res = app
        .oneshot(invoke_request(
            r#"{"command":"open_artifact_link","args":{"root":"/tmp","basePath":"a.md","href":"./x.html"}}"#,
        ))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let body = res.into_body().collect().await.unwrap().to_bytes();
    let value: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert!(
        value["error"]
            .as_str()
            .unwrap()
            .contains("not available in the web UI"),
        "must be refused as unsupported, not silently ignored: {value}"
    );
}

/// Opening a pull request goes one step further than `open_artifact_link`:
/// the web transport has no arm for it at all, so over `/api/invoke` it is
/// simply an unknown command (`bitbucket-pull-requests`: *Opening a Pull
/// Request* — "The web transport cannot open a pull request on the host").
#[tokio::test]
async fn open_pull_request_is_an_unknown_command_over_http() {
    let (app, _dir) = test_router();
    let res = app
        .oneshot(invoke_request(
            r#"{"command":"open_pull_request","args":{"url":"https://bitbucket.org/acme/app/pull-requests/7"}}"#,
        ))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let body = res.into_body().collect().await.unwrap().to_bytes();
    let value: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(
        value["error"].as_str(),
        Some("unknown command: open_pull_request"),
        "{value}"
    );
}

#[tokio::test]
async fn cross_origin_is_forbidden() {
    let (app, _dir) = test_router();
    let req = Request::builder()
        .method("POST")
        .uri("/api/invoke")
        .header(header::HOST, "localhost:4317")
        .header(header::ORIGIN, "http://evil.com")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            r#"{"command":"get_active_count","args":{}}"#.to_string(),
        ))
        .unwrap();
    let res = app.oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn non_loopback_host_is_forbidden() {
    let (app, _dir) = test_router();
    let req = Request::builder()
        .method("POST")
        .uri("/api/invoke")
        .header(header::HOST, "evil.com")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            r#"{"command":"get_active_count","args":{}}"#.to_string(),
        ))
        .unwrap();
    let res = app.oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn same_origin_loopback_is_allowed() {
    let (app, _dir) = test_router();
    let req = Request::builder()
        .method("POST")
        .uri("/api/invoke")
        .header(header::HOST, "127.0.0.1:4317")
        .header(header::ORIGIN, "http://127.0.0.1:4317")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            r#"{"command":"get_active_count","args":{}}"#.to_string(),
        ))
        .unwrap();
    let res = app.oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
}

// ---- Tailscale Serve access ------------------------------------------------

const TS_NAME: &str = "box.tailnet.ts.net";

/// A router with Tailscale Serve access enabled and a *manual* tailnet name
/// (so the test never shells out to `tailscale`).
fn tailscale_router(logins: &[&str]) -> (axum::Router, tempfile::TempDir) {
    let (app, _, dir) = tailscale_router_with_service(logins);
    (app, dir)
}

/// The same router, also handing back the service it serves.
fn tailscale_router_with_service(
    logins: &[&str],
) -> (axum::Router, openspec_app::AppService, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let svc = openspec_app::AppService::bootstrap(dir.path().to_path_buf());
    svc.settings.set_web_tailscale_enabled(true).unwrap();
    svc.settings
        .set_web_tailscale_name(Some(TS_NAME.to_string()))
        .unwrap();
    if !logins.is_empty() {
        svc.settings
            .set_web_tailscale_allowed_logins(logins.iter().map(|s| s.to_string()).collect())
            .unwrap();
    }
    (specforge_web::router(svc.clone()), svc, dir)
}

/// Build an invoke request with an explicit Host and optional Origin / login.
fn req(host: &str, origin: Option<&str>, login: Option<&str>) -> Request<Body> {
    let mut b = Request::builder()
        .method("POST")
        .uri("/api/invoke")
        .header(header::HOST, host)
        .header(header::CONTENT_TYPE, "application/json");
    if let Some(o) = origin {
        b = b.header(header::ORIGIN, o);
    }
    if let Some(l) = login {
        b = b.header("tailscale-user-login", l);
    }
    b.body(Body::from(
        r#"{"command":"get_active_count","args":{}}"#.to_string(),
    ))
    .unwrap()
}

#[tokio::test]
async fn tailnet_host_is_refused_when_tailscale_disabled() {
    let (app, _dir) = test_router();
    let res = app
        .oneshot(req(TS_NAME, Some(&format!("https://{TS_NAME}")), None))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn tailnet_request_is_allowed_when_enabled() {
    let (app, _dir) = tailscale_router(&[]);
    let res = app
        .oneshot(req(TS_NAME, Some(&format!("https://{TS_NAME}")), None))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
}

#[tokio::test]
async fn loopback_still_allowed_with_tailscale_enabled() {
    let (app, _dir) = tailscale_router(&[]);
    let res = app
        .oneshot(req("127.0.0.1:4317", Some("http://127.0.0.1:4317"), None))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
}

#[tokio::test]
async fn cross_origin_still_refused_with_tailscale_enabled() {
    let (app, _dir) = tailscale_router(&[]);
    let res = app
        .oneshot(req(TS_NAME, Some("https://evil.com"), None))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn other_tailnet_name_is_refused() {
    let (app, _dir) = tailscale_router(&[]);
    let res = app
        .oneshot(req("other.tailnet.ts.net", None, None))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn allowed_login_passes_the_identity_gate() {
    let (app, _dir) = tailscale_router(&["alice@example.com"]);
    let res = app
        .oneshot(req(
            TS_NAME,
            Some(&format!("https://{TS_NAME}")),
            Some("alice@example.com"),
        ))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
}

#[tokio::test]
async fn non_listed_login_is_refused() {
    let (app, _dir) = tailscale_router(&["alice@example.com"]);
    let res = app
        .oneshot(req(
            TS_NAME,
            Some(&format!("https://{TS_NAME}")),
            Some("bob@example.com"),
        ))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn missing_login_is_refused_when_allowlist_configured() {
    let (app, _dir) = tailscale_router(&["alice@example.com"]);
    let res = app
        .oneshot(req(TS_NAME, Some(&format!("https://{TS_NAME}")), None))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn loopback_never_requires_a_login() {
    // Even with a login allow-list set, loopback (desktop / SSH-tunnel) is exempt.
    let (app, _dir) = tailscale_router(&["alice@example.com"]);
    let res = app
        .oneshot(req("localhost:4317", Some("http://localhost:4317"), None))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
}

/// One request to `get_active_count` naming `host`, with the headers a reverse
/// proxy would add listed in `proxy`.
fn proxied_req(host: &str, proxy: &[(&str, &str)]) -> Request<Body> {
    let mut b = Request::builder()
        .method("POST")
        .uri("/api/invoke")
        .header(header::HOST, host)
        .header(header::ORIGIN, format!("http://{host}"))
        .header(header::CONTENT_TYPE, "application/json");
    for (name, value) in proxy {
        b = b.header(*name, *value);
    }
    b.body(Body::from(
        r#"{"command":"get_active_count","args":{}}"#.to_string(),
    ))
    .unwrap()
}

/// `Host` is the client's to choose. A tailnet client that names a loopback
/// host is still a request `tailscale serve` forwarded, and the proxy's own
/// headers say so: it is held to the login allow-list like any other
/// (`web-ui`: *Localhost Trust Boundary*).
#[tokio::test]
async fn a_forged_loopback_host_does_not_skip_the_login_gate() {
    // A tailnet user who is not on the list, naming localhost.
    let (app, _dir) = tailscale_router(&["alice@example.com"]);
    let res = app
        .oneshot(proxied_req(
            "localhost:4317",
            &[
                ("tailscale-user-login", "bob@example.com"),
                ("x-forwarded-for", "100.64.0.7"),
            ],
        ))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::FORBIDDEN);

    // Each mark of the proxy is enough by itself, with no login at all (a
    // tagged device has none).
    for name in [
        "x-forwarded-for",
        "x-forwarded-host",
        "x-forwarded-proto",
        "forwarded",
        "tailscale-user-name",
        "tailscale-headers-info",
    ] {
        let (app, _dir) = tailscale_router(&["alice@example.com"]);
        let res = app
            .oneshot(proxied_req("127.0.0.1:4317", &[(name, "x")]))
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::FORBIDDEN, "{name}");
    }

    // A login the list admits passes, forged host or not.
    let (app, _dir) = tailscale_router(&["alice@example.com"]);
    let res = app
        .oneshot(proxied_req(
            "localhost:4317",
            &[
                ("tailscale-user-login", "alice@example.com"),
                ("x-forwarded-for", "100.64.0.7"),
            ],
        ))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    // With no allow-list there is no gate to hold anyone to.
    let (app, _dir) = tailscale_router(&[]);
    let res = app
        .oneshot(proxied_req(
            "localhost:4317",
            &[("x-forwarded-for", "100.64.0.7")],
        ))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
}

/// The same forgery aimed at a review action is turned away by the guard,
/// before the review module is reached
/// (`pull-request-actions`: *Browser Review Actions Hold to the Trusted
/// Boundary*).
#[tokio::test]
async fn a_forged_loopback_host_reaches_no_review_action() {
    let (app, _svc, dir) = tailscale_router_with_service(&["alice@example.com"]);
    for (command, args) in every_review_command() {
        let body = format!(r#"{{"command":"{command}","args":{args}}}"#);
        let mut request = invoke_request_as(
            "localhost:4317",
            Some("http://localhost:4317"),
            Some("bob@example.com"),
            &body,
        );
        request
            .headers_mut()
            .insert("x-forwarded-for", "100.64.0.7".parse().unwrap());
        let res = app.clone().oneshot(request).await.unwrap();
        assert_eq!(res.status(), StatusCode::FORBIDDEN, "{command}");
    }
    assert!(
        !dir.path().join("pull-request-actions.json").exists(),
        "a refused request must not create the action journal"
    );
}

/// Tailscale Serve access changes who may reach the endpoint, never what the
/// endpoint offers: a tailnet request that passes the login gate still cannot
/// set a credential or call the desktop's native submission (`web-ui`:
/// *Read-Only Parity With the Desktop Frontend*; `settings-view`: *Provider
/// Credential Editing Is Desktop-Only*).
#[tokio::test]
async fn tailscale_serve_still_refuses_credential_setters_and_the_native_submit() {
    let (app, svc, dir) = tailscale_router_with_service(&[]);
    let settings_before = serde_json::to_value(svc.settings.snapshot()).unwrap();
    assert_desktop_only_refused(app, TS_NAME, Some(&format!("https://{TS_NAME}")), None).await;
    assert_desktop_only_left_state_alone(&svc, &settings_before, dir.path());
}

/// A server reached through Tailscale Serve is still bound to loopback, so it
/// is inside the trusted boundary: a login the allow-list admits reviews from
/// the browser, and one it does not is turned away by the authority guard
/// before any review command is looked at (`pull-request-actions`: *Browser
/// Review Actions Hold to the Trusted Boundary*).
#[tokio::test]
async fn tailscale_serve_answers_review_actions_for_an_admitted_login_only() {
    let (app, _svc, dir) = tailscale_router_with_service(&["alice@example.com"]);
    let origin = format!("https://{TS_NAME}");

    assert_shared_review_commands_answered(&app, TS_NAME, &origin, Some("alice@example.com")).await;

    for (command, args) in every_review_command() {
        let body = format!(r#"{{"command":"{command}","args":{args}}}"#);
        let res = app
            .clone()
            .oneshot(invoke_request_as(
                TS_NAME,
                Some(&origin),
                Some("bob@example.com"),
                &body,
            ))
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::FORBIDDEN, "{command}");
    }
    assert_no_action_sidecars(dir.path());
}

// ---- AnyAuthority (explicit non-loopback bind, design.md Decision 3) ------

/// A router built with an explicit non-loopback bind, so the guard runs under
/// `AnyAuthority` instead of the loopback allowlist.
fn any_authority_router() -> (axum::Router, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let svc = openspec_app::AppService::bootstrap(dir.path().to_path_buf());
    (
        specforge_web::router_with_bind(svc, "0.0.0.0".parse().unwrap()),
        dir,
    )
}

#[tokio::test]
async fn any_authority_accepts_arbitrary_host_and_origin() {
    let (app, _dir) = any_authority_router();
    let req = Request::builder()
        .method("POST")
        .uri("/api/invoke")
        .header(header::HOST, "evil.example:4317")
        .header(header::ORIGIN, "http://evil.example:4317")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            r#"{"command":"get_active_count","args":{}}"#.to_string(),
        ))
        .unwrap();
    let res = app.oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
}

#[tokio::test]
async fn default_allowlist_forbids_the_same_request_any_authority_would_allow() {
    // Same request shape as `any_authority_accepts_arbitrary_host_and_origin`,
    // through the default (loopback) router — existing behaviour must be
    // completely untouched by the `AnyAuthority` addition.
    let (app, _dir) = test_router();
    let req = Request::builder()
        .method("POST")
        .uri("/api/invoke")
        .header(header::HOST, "evil.example:4317")
        .header(header::ORIGIN, "http://evil.example:4317")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            r#"{"command":"get_active_count","args":{}}"#.to_string(),
        ))
        .unwrap();
    let res = app.oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn any_authority_still_refuses_open_artifact_link() {
    // AnyAuthority only bypasses gates 2/3 (Host/Origin/login); the dispatch
    // table's own refusals for host-effectful commands are untouched.
    let (app, _dir) = any_authority_router();
    let req = Request::builder()
        .method("POST")
        .uri("/api/invoke")
        .header(header::HOST, "evil.example:4317")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            r#"{"command":"open_artifact_link","args":{"root":"/tmp","basePath":"a.md","href":"./x.html"}}"#
                .to_string(),
        ))
        .unwrap();
    let res = app.oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let body = res.into_body().collect().await.unwrap().to_bytes();
    let value: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert!(
        value["error"]
            .as_str()
            .unwrap()
            .contains("not available in the web UI"),
        "must still be refused as unsupported: {value}"
    );
}

#[tokio::test]
async fn any_authority_still_refuses_launch_on_login() {
    let (app, _dir) = any_authority_router();
    let req = Request::builder()
        .method("POST")
        .uri("/api/invoke")
        .header(header::HOST, "evil.example:4317")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            r#"{"command":"get_launch_on_login","args":{}}"#.to_string(),
        ))
        .unwrap();
    let res = app.oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::UNPROCESSABLE_ENTITY);
}

/// The explicit network bind disables the Host/Origin allowlist, never the
/// command table's desktop-only refusals: a peer that can reach the port still
/// cannot set a credential or call the native submission (`web-ui`:
/// *Read-Only Parity With the Desktop Frontend*; `settings-view`: *Provider
/// Credential Editing Is Desktop-Only*). The review actions themselves are
/// refused there too, at their own boundary:
/// `a_network_bind_refuses_every_review_action` below.
#[tokio::test]
async fn any_authority_still_refuses_credential_setters_and_the_native_submit() {
    let dir = tempfile::tempdir().unwrap();
    let svc = openspec_app::AppService::bootstrap(dir.path().to_path_buf());
    let settings_before = serde_json::to_value(svc.settings.snapshot()).unwrap();
    let app = specforge_web::router_with_bind(svc.clone(), "0.0.0.0".parse().unwrap());
    assert_desktop_only_refused(
        app,
        "evil.example:4317",
        Some("http://evil.example:4317"),
        None,
    )
    .await;
    assert_desktop_only_left_state_alone(&svc, &settings_before, dir.path());
}

#[tokio::test]
async fn any_authority_still_refuses_unknown_command() {
    let (app, _dir) = any_authority_router();
    let req = Request::builder()
        .method("POST")
        .uri("/api/invoke")
        .header(header::HOST, "evil.example:4317")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(r#"{"command":"bogus","args":{}}"#.to_string()))
        .unwrap();
    let res = app.oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::UNPROCESSABLE_ENTITY);
}

// ---- The served shell's headers (web-ui's Localhost Trust Boundary) -------
//
// Every response serving `index.html` refuses to be framed and turns DNS
// prefetching off, and the trust boundary's configuration changes none of it:
// unlike the authority allowlist, an explicit network bind does not set these
// aside and Tailscale Serve support does not relax them.

/// The shell's three headers, each sent once with exactly this value.
const SHELL_HEADERS: [(header::HeaderName, &str); 3] = [
    (header::CONTENT_SECURITY_POLICY, "frame-ancestors 'none'"),
    (header::X_FRAME_OPTIONS, "DENY"),
    (header::X_DNS_PREFETCH_CONTROL, "off"),
];

/// Requests the root, `/index.html` and a pull request's deep address with
/// `host`, and asserts each serves the shell with exactly its headers.
async fn assert_the_shell_carries_its_headers(app: axum::Router, host: &str) {
    for path in ["/", "/index.html", "/pr/github/acme/api/42"] {
        let request = Request::builder()
            .method("GET")
            .uri(path)
            .header(header::HOST, host)
            .body(Body::empty())
            .unwrap();
        let res = app.clone().oneshot(request).await.unwrap();
        assert_eq!(res.status(), StatusCode::OK, "{path} via {host}");
        for (name, value) in &SHELL_HEADERS {
            let sent: Vec<&str> = res
                .headers()
                .get_all(name)
                .iter()
                .map(|v| v.to_str().unwrap())
                .collect();
            assert_eq!(sent, [*value], "{path} via {host}: {name}");
        }
        let etag = res.headers()[header::ETAG].to_str().unwrap().to_string();
        let body = res.into_body().collect().await.unwrap().to_bytes();
        assert_eq!(
            &body[..],
            &index_html_bytes()[..],
            "{path} serves the shell"
        );

        // The `304` that revalidates the shell is the same document as far as
        // the trust boundary goes: it must not lose a header the `200` sent.
        let request = Request::builder()
            .method("GET")
            .uri(path)
            .header(header::HOST, host)
            .header(header::IF_NONE_MATCH, &etag)
            .body(Body::empty())
            .unwrap();
        let res = app.clone().oneshot(request).await.unwrap();
        assert_eq!(
            res.status(),
            StatusCode::NOT_MODIFIED,
            "{path} via {host} revalidated"
        );
        for (name, value) in &SHELL_HEADERS {
            let sent: Vec<&str> = res
                .headers()
                .get_all(name)
                .iter()
                .map(|v| v.to_str().unwrap())
                .collect();
            assert_eq!(sent, [*value], "{path} via {host} (304): {name}");
        }
    }
}

#[tokio::test]
async fn the_shell_carries_its_headers_under_a_loopback_bind() {
    let (app, _dir) = test_router();
    assert_the_shell_carries_its_headers(app, "localhost:4317").await;
}

#[tokio::test]
async fn the_shell_carries_its_headers_under_a_network_bind() {
    let (app, _dir) = any_authority_router();
    assert_the_shell_carries_its_headers(app, "192.168.1.5:4317").await;
}

#[tokio::test]
async fn the_shell_carries_its_headers_with_tailscale_support_on() {
    let (app, _dir) = tailscale_router(&[]);
    assert_the_shell_carries_its_headers(app, TS_NAME).await;
}

/// The policy governs who frames the shell, never what it loads: the header
/// is the one directive, so remote images in the user's own artifacts still
/// load in the browser skin.
#[tokio::test]
async fn the_served_policy_governs_framing_only() {
    let (app, _dir) = test_router();
    let res = app
        .oneshot(get_request("/w/myproject/add-thing/design"))
        .await
        .unwrap();
    let policy = res.headers()[header::CONTENT_SECURITY_POLICY]
        .to_str()
        .unwrap();
    assert_eq!(policy, "frame-ancestors 'none'");
    assert!(!policy.contains(';'), "one directive: {policy}");
    assert!(!policy.contains("img-src"), "{policy}");
}

// ---- Static asset serving (view-routing's Deep-Link Durability pin) -------
//
// `assets::static_handler` itself is unchanged by `add-view-routing` — these
// tests pin the behaviour the `web-ui` capability's *Deep-Link Durability of
// the Served Bundle* requirement now specifies, so a future change can't
// quietly drop it as dead weight.

#[tokio::test]
async fn a_deep_address_that_matches_no_bundled_asset_is_served_the_shell() {
    let (app, _dir) = test_router();
    // A realistic view-routing deep link — the server never understands the
    // address grammar itself; it just doesn't match a bundled asset path.
    let res = app
        .oneshot(get_request("/r/some-repo/some-change/proposal"))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(
        res.headers().get(header::CONTENT_TYPE).unwrap(),
        "text/html",
    );
    let body = res.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(
        &body[..],
        &index_html_bytes()[..],
        "an unmatched deep path must render the exact app shell"
    );
}

#[tokio::test]
async fn reloading_at_a_deep_address_still_works() {
    // *Reloading a deep address works* — a second independent request at the
    // same deep path (simulating a reload) must behave identically.
    let (app, _dir) = test_router();
    for _ in 0..2 {
        let res = app
            .clone()
            .oneshot(get_request("/w/myproject/add-thing/design"))
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        assert_eq!(
            res.headers().get(header::CONTENT_TYPE).unwrap(),
            "text/html",
        );
    }
}

#[tokio::test]
async fn a_bundled_asset_path_is_served_as_itself_not_shadowed_by_the_fallback() {
    let (app, _dir) = test_router();
    let asset_path = any_asset_path();
    let res = app
        .oneshot(get_request(&format!("/{asset_path}")))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let content_type = res
        .headers()
        .get(header::CONTENT_TYPE)
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    assert_ne!(
        content_type, "text/html",
        "a real asset must be served with its own content type, not the shell's"
    );
    let body = res.into_body().collect().await.unwrap().to_bytes();
    assert_ne!(
        &body[..],
        &index_html_bytes()[..],
        "a real asset's body must not be the shell — the fallback must not have shadowed it"
    );
}

// ---- Static-asset namespace boundary (web-ui's Deep-Link Durability) ------
//
// The shell fallback is bounded by the bundle's own static-asset namespace: a
// miss inside it is a 404, not an HTML document served under an image request.
// These tests are the only safety net for that boundary — `.cargo/mutants.toml`
// scopes the mutation gate to `openspec-core` and `openspec-app`, so a diff
// touching only this crate reports green without running anything.

/// Every root-level icon path the built document actually declares.
fn declared_icon_paths() -> Vec<String> {
    let html = String::from_utf8(index_html_bytes()).unwrap();
    html.split("href=\"/")
        .skip(1)
        .filter_map(|rest| rest.split('"').next())
        .filter(|p| {
            p.starts_with("favicon")
                || p.starts_with("apple-touch-icon")
                || p.starts_with("icon-")
                || p.ends_with(".webmanifest")
        })
        .map(str::to_string)
        .collect()
}

#[tokio::test]
async fn the_document_declares_an_icon_set_and_a_manifest() {
    let html = String::from_utf8(index_html_bytes()).unwrap();
    assert!(
        html.contains(r#"rel="icon" href="/favicon.svg""#),
        "the document must declare a scalable icon"
    );
    assert!(
        html.contains(r#"rel="icon" href="/favicon.ico""#),
        "the document must declare a raster icon fallback"
    );
    assert!(
        html.contains(r#"rel="apple-touch-icon""#),
        "the document must declare an Apple touch icon"
    );
    assert!(
        html.contains(r#"rel="manifest""#),
        "the document must link its web app manifest"
    );
}

#[tokio::test]
async fn every_declared_icon_resolves_to_a_bundled_asset() {
    let (app, _dir) = test_router();
    let declared = declared_icon_paths();
    assert!(
        declared.len() >= 4,
        "expected the document to declare an icon set, found {declared:?}"
    );
    for path in declared {
        let res = app
            .clone()
            .oneshot(get_request(&format!("/{path}")))
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK, "/{path} must be bundled");
        let content_type = res
            .headers()
            .get(header::CONTENT_TYPE)
            .unwrap()
            .to_str()
            .unwrap()
            .to_string();
        assert_ne!(
            content_type, "text/html",
            "/{path} must be served as itself, not the shell"
        );
    }
}

#[tokio::test]
async fn a_missing_asset_in_the_static_namespace_is_not_answered_with_the_shell() {
    let (app, _dir) = test_router();
    // iOS probes this variant at the root whether or not the document names it.
    // Before the namespace boundary existed this returned 200 text/html.
    let res = app
        .oneshot(get_request("/apple-touch-icon-precomposed.png"))
        .await
        .unwrap();
    assert_eq!(
        res.status(),
        StatusCode::NOT_FOUND,
        "a miss inside the asset namespace must be a 404"
    );
    let content_type = res
        .headers()
        .get(header::CONTENT_TYPE)
        .map(|v| v.to_str().unwrap().to_string())
        .unwrap_or_default();
    assert!(
        !content_type.starts_with("text/html"),
        "a missing image must not be answered with an HTML content type, got {content_type:?}"
    );
    let body = res.into_body().collect().await.unwrap().to_bytes();
    assert_ne!(
        &body[..],
        &index_html_bytes()[..],
        "a missing image must not be answered with the app shell"
    );
}

#[tokio::test]
async fn a_deep_address_containing_a_dot_is_still_served_the_shell() {
    let (app, _dir) = test_router();
    // The namespace is an explicit set, not an extension test: a change named
    // `v1.2` must not be mistaken for a static asset.
    for path in [
        "/w/myproject/v1.2/proposal",
        "/w/myproject/change/mockup.html",
    ] {
        let res = app.clone().oneshot(get_request(path)).await.unwrap();
        assert_eq!(
            res.status(),
            StatusCode::OK,
            "{path} deep-links into the UI and must render the shell"
        );
        let body = res.into_body().collect().await.unwrap().to_bytes();
        assert_eq!(
            &body[..],
            &index_html_bytes()[..],
            "{path} must render the exact app shell"
        );
    }
}

#[tokio::test]
async fn the_manifest_is_served_as_itself_and_names_no_origin() {
    let (app, _dir) = test_router();
    let res = app
        .oneshot(get_request("/manifest.webmanifest"))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let content_type = res
        .headers()
        .get(header::CONTENT_TYPE)
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    assert_ne!(
        content_type, "text/html",
        "the manifest must be served as itself, not the shell"
    );
    let body = res.into_body().collect().await.unwrap().to_bytes();
    let manifest: serde_json::Value = serde_json::from_slice(&body).expect("manifest must be JSON");

    // *Web App Manifest Is Origin-Agnostic*: one build is served from a
    // loopback address on a configurable port and from a Tailscale name, so a
    // start URL naming any origin would be correct on at most one of them.
    let start_url = manifest["start_url"].as_str().expect("start_url");
    let scope = manifest["scope"].as_str().expect("scope");
    for (field, value) in [("start_url", start_url), ("scope", scope)] {
        assert!(
            !value.contains("://") && !value.starts_with("//"),
            "{field} must not name an origin, got {value:?}"
        );
    }
    assert_eq!(manifest["display"], "standalone");

    // *Icon Set Serves Masked Installers*: a maskable entry alongside full-bleed
    // ones, since a mask would crop the illustration's edge-to-edge frame.
    let icons = manifest["icons"].as_array().expect("icons");
    let purposes: Vec<&str> = icons
        .iter()
        .map(|i| i["purpose"].as_str().unwrap_or("any"))
        .collect();
    assert!(
        purposes.contains(&"maskable"),
        "the manifest must declare a maskable icon, found {purposes:?}"
    );
    assert!(
        purposes.iter().any(|p| *p != "maskable"),
        "the manifest must also declare full-bleed icons, found {purposes:?}"
    );
    for icon in icons {
        let src = icon["src"].as_str().expect("icon src");
        assert!(
            !src.contains("://"),
            "icon src must not name an origin, got {src:?}"
        );
    }
}

// ---- HTTP caching of the served bundle (web-ui) ---------------------------
//
// `.cargo/mutants.toml` does not gate this crate, so these are the only
// safety net for the caching policy and the `304` path.

const IMMUTABLE: &str = "public, max-age=31536000, immutable";

fn is_png(path: &str) -> bool {
    std::path::Path::new(path)
        .extension()
        .is_some_and(|x| x.eq_ignore_ascii_case("png"))
}

/// A GET with a loopback `Host` and extra request headers.
fn get_with(path: &str, extra: &[(header::HeaderName, &str)]) -> Request<Body> {
    let mut builder = Request::builder()
        .method("GET")
        .uri(path)
        .header(header::HOST, "localhost:4317");
    for (name, value) in extra {
        builder = builder.header(name, *value);
    }
    builder.body(Body::empty()).unwrap()
}

fn header_str(res: &axum::response::Response, name: header::HeaderName) -> Option<&str> {
    res.headers().get(name).map(|v| v.to_str().unwrap())
}

/// A bundled JavaScript chunk large enough for the compression layer to
/// encode (Vite emits several; any one over a kilobyte will do).
fn any_js_asset_path() -> String {
    let assets_dir = dist_dir().join("assets");
    let entry = std::fs::read_dir(&assets_dir)
        .expect("dist/assets must exist — run `bun run build` first")
        .filter_map(|e| e.ok())
        .find(|e| {
            e.path().extension().is_some_and(|x| x == "js")
                && e.metadata().is_ok_and(|m| m.len() > 1024)
        })
        .expect("dist/assets must contain a JavaScript chunk");
    format!("assets/{}", entry.file_name().to_string_lossy())
}

/// The immutable policy is only safe because a path under `assets/` never
/// changes content. Vite names every file it emits there
/// `<name>-<8-char hash>.<ext>`; a file copied in unhashed would be cached
/// for a year under a name a rebuild reuses.
#[test]
fn every_file_under_assets_is_content_hashed() {
    let assets_dir = dist_dir().join("assets");
    let mut seen = 0;
    for entry in std::fs::read_dir(&assets_dir)
        .expect("dist/assets must exist — run `bun run build` first")
        .filter_map(|e| e.ok())
    {
        let name = entry.file_name().to_string_lossy().into_owned();
        // The hash is base64url and may itself contain `-`
        // (`chunk-75Z2AOVW-Q-NeWuTK.js`), so locate it by position rather
        // than by the last `-`.
        let stem = name
            .rsplit_once('.')
            .map_or(name.as_str(), |(stem, _)| stem);
        let bytes = stem.as_bytes();
        assert!(
            bytes.len() > 9 && bytes[bytes.len() - 9] == b'-',
            "{name} has no `-<hash>` suffix"
        );
        assert!(
            bytes[bytes.len() - 8..]
                .iter()
                .all(|b| b.is_ascii_alphanumeric() || *b == b'_' || *b == b'-'),
            "{name}'s hash is not 8 base64url characters"
        );
        seen += 1;
    }
    assert!(seen > 0, "dist/assets must contain files");
    // Vite copies `public/` into `dist/` verbatim, unhashed: a
    // `public/assets/` would land stable-named files in the immutable
    // namespace.
    let public_assets =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../public/assets");
    assert!(
        !public_assets.exists(),
        "public/assets would be served immutable without a content hash"
    );
}

#[tokio::test]
async fn a_hashed_asset_is_cached_as_immutable_with_its_own_content_type() {
    let (app, _dir) = test_router();
    let res = app
        .oneshot(get_request(&format!("/{}", any_js_asset_path())))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(header_str(&res, header::CACHE_CONTROL), Some(IMMUTABLE));
    assert!(header_str(&res, header::ETAG).is_some_and(|t| t.starts_with("W/\"")));
    let content_type = header_str(&res, header::CONTENT_TYPE).unwrap();
    assert!(content_type.contains("javascript"), "{content_type}");
}

#[tokio::test]
async fn the_shell_is_revalidated_at_every_address_it_is_served_from() {
    let (app, _dir) = test_router();
    for path in ["/", "/index.html", "/w/myproject/add-thing/design"] {
        let res = app.clone().oneshot(get_request(path)).await.unwrap();
        assert_eq!(res.status(), StatusCode::OK, "{path}");
        assert_eq!(
            header_str(&res, header::CACHE_CONTROL),
            Some("no-cache"),
            "{path}"
        );
        let etag = header_str(&res, header::ETAG).expect("an entity tag");
        assert!(etag.starts_with("W/\"") && etag.ends_with('"'), "{etag}");
    }
}

#[tokio::test]
async fn stable_path_root_files_are_revalidated_not_immutable() {
    let (app, _dir) = test_router();
    let icon = declared_icon_paths()
        .into_iter()
        .find(|p| p.starts_with("icon-") && is_png(p))
        .unwrap_or_else(|| "icon-192.png".to_string());
    for path in ["favicon.svg", icon.as_str(), "manifest.webmanifest"] {
        let res = app
            .clone()
            .oneshot(get_request(&format!("/{path}")))
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK, "/{path}");
        let policy = header_str(&res, header::CACHE_CONTROL).unwrap();
        assert_eq!(policy, "no-cache", "/{path}");
        assert!(!policy.contains("immutable"), "/{path}");
        assert!(header_str(&res, header::ETAG).is_some(), "/{path}");
    }
}

#[tokio::test]
async fn a_namespace_miss_is_not_stored() {
    let (app, _dir) = test_router();
    for path in [
        "/apple-touch-icon-precomposed.png",
        "/assets/gone-abc123.js",
    ] {
        let res = app.clone().oneshot(get_request(path)).await.unwrap();
        assert_eq!(res.status(), StatusCode::NOT_FOUND, "{path}");
        assert_eq!(
            header_str(&res, header::CACHE_CONTROL),
            Some("no-store"),
            "{path}"
        );
        assert!(header_str(&res, header::ETAG).is_none(), "{path}");
    }
}

#[tokio::test]
async fn a_matching_tag_on_the_shell_is_answered_not_modified() {
    let (app, _dir) = test_router();
    let res = app.clone().oneshot(get_request("/")).await.unwrap();
    let etag = header_str(&res, header::ETAG).unwrap().to_string();

    let res = app
        .oneshot(get_with(
            "/",
            &[
                (header::IF_NONE_MATCH, etag.as_str()),
                (header::ACCEPT_ENCODING, "br, gzip"),
            ],
        ))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::NOT_MODIFIED);
    assert_eq!(header_str(&res, header::ETAG), Some(etag.as_str()));
    assert_eq!(header_str(&res, header::CACHE_CONTROL), Some("no-cache"));
    let vary: Vec<&str> = res
        .headers()
        .get_all(header::VARY)
        .iter()
        .map(|v| v.to_str().unwrap())
        .collect();
    assert_eq!(
        vary,
        ["accept-encoding"],
        "Vary: Accept-Encoding exactly once"
    );
    assert!(header_str(&res, header::CONTENT_ENCODING).is_none());
    let body = res.into_body().collect().await.unwrap().to_bytes();
    assert!(body.is_empty(), "a 304 carries no body");
}

#[tokio::test]
async fn a_matching_tag_on_a_hashed_asset_is_answered_not_modified() {
    let (app, _dir) = test_router();
    let path = format!("/{}", any_js_asset_path());
    let res = app.clone().oneshot(get_request(&path)).await.unwrap();
    let etag = header_str(&res, header::ETAG).unwrap().to_string();

    let res = app
        .oneshot(get_with(&path, &[(header::IF_NONE_MATCH, etag.as_str())]))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::NOT_MODIFIED);
    assert_eq!(header_str(&res, header::CACHE_CONTROL), Some(IMMUTABLE));
    assert_eq!(header_str(&res, header::ETAG), Some(etag.as_str()));
    let body = res.into_body().collect().await.unwrap().to_bytes();
    assert!(body.is_empty());
}

#[tokio::test]
async fn a_stale_tag_gets_the_full_current_shell() {
    let (app, _dir) = test_router();
    let res = app
        .oneshot(get_with(
            "/w/myproject/add-thing/design",
            &[(header::IF_NONE_MATCH, "W/\"0000-from-an-older-build\"")],
        ))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let etag = header_str(&res, header::ETAG).unwrap();
    assert_ne!(etag, "W/\"0000-from-an-older-build\"");
    let body = res.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(&body[..], &index_html_bytes()[..]);
}

// ---- Compressed responses except the event stream (web-ui) ----------------

fn gunzip(bytes: &[u8]) -> Vec<u8> {
    use std::io::Read;
    let mut out = Vec::new();
    flate2::read::GzDecoder::new(bytes)
        .read_to_end(&mut out)
        .expect("a valid gzip body");
    out
}

fn unbrotli(bytes: &[u8]) -> Vec<u8> {
    use std::io::Read;
    let mut out = Vec::new();
    brotli::Decompressor::new(bytes, 4096)
        .read_to_end(&mut out)
        .expect("a valid brotli body");
    out
}

fn invoke_with_encoding(body: &str, encoding: Option<&str>) -> Request<Body> {
    let mut builder = Request::builder()
        .method("POST")
        .uri("/api/invoke")
        .header(header::HOST, "localhost:4317")
        .header(header::CONTENT_TYPE, "application/json");
    if let Some(encoding) = encoding {
        builder = builder.header(header::ACCEPT_ENCODING, encoding);
    }
    builder.body(Body::from(body.to_string())).unwrap()
}

#[tokio::test]
async fn a_bundle_script_is_compressed_for_a_client_that_accepts_it() {
    let (app, _dir) = test_router();
    let path = any_js_asset_path();
    let on_disk = std::fs::read(dist_dir().join(&path)).unwrap();

    let res = app
        .clone()
        .oneshot(get_with(
            &format!("/{path}"),
            &[(header::ACCEPT_ENCODING, "br")],
        ))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(header_str(&res, header::CONTENT_ENCODING), Some("br"));
    let vary: Vec<&str> = res
        .headers()
        .get_all(header::VARY)
        .iter()
        .map(|v| v.to_str().unwrap())
        .collect();
    assert_eq!(vary, ["accept-encoding"]);
    let body = res.into_body().collect().await.unwrap().to_bytes();
    assert!(body.len() < on_disk.len(), "the encoded body is smaller");
    assert_eq!(unbrotli(&body), on_disk, "decodes to the bundled file");

    let res = app
        .oneshot(get_with(
            &format!("/{path}"),
            &[(header::ACCEPT_ENCODING, "gzip")],
        ))
        .await
        .unwrap();
    assert_eq!(header_str(&res, header::CONTENT_ENCODING), Some("gzip"));
    let body = res.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(gunzip(&body), on_disk);
}

#[tokio::test]
async fn a_client_without_compression_gets_the_plain_body() {
    let (app, _dir) = test_router();
    let path = any_js_asset_path();
    let res = app.oneshot(get_request(&format!("/{path}"))).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert!(header_str(&res, header::CONTENT_ENCODING).is_none());
    let body = res.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(
        &body[..],
        &std::fs::read(dist_dir().join(&path)).unwrap()[..]
    );
}

#[tokio::test]
async fn a_command_result_is_compressed_without_changing_its_shape() {
    let (app, _dir) = test_router();
    // The dashboard is well over the 32-byte floor even for an empty registry.
    let command = r#"{"command":"get_dashboard","args":{}}"#;

    let plain = app
        .clone()
        .oneshot(invoke_with_encoding(command, None))
        .await
        .unwrap();
    assert_eq!(plain.status(), StatusCode::OK);
    assert!(header_str(&plain, header::CONTENT_ENCODING).is_none());
    let plain = plain.into_body().collect().await.unwrap().to_bytes();
    assert!(
        plain.len() > 32,
        "the result must be large enough to encode"
    );

    let res = app
        .oneshot(invoke_with_encoding(command, Some("gzip")))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(header_str(&res, header::CONTENT_ENCODING), Some("gzip"));
    let vary: Vec<&str> = res
        .headers()
        .get_all(header::VARY)
        .iter()
        .map(|v| v.to_str().unwrap())
        .collect();
    assert_eq!(vary, ["accept-encoding"]);
    let body = res.into_body().collect().await.unwrap().to_bytes();
    let decoded: serde_json::Value = serde_json::from_slice(&gunzip(&body)).unwrap();
    let expected: serde_json::Value = serde_json::from_slice(&plain).unwrap();
    assert_eq!(decoded, expected);
}

#[tokio::test]
async fn a_failing_command_still_decodes_to_the_error_envelope() {
    let (app, _dir) = test_router();
    let res = app
        .oneshot(invoke_with_encoding(
            r#"{"command":"a-command-that-does-not-exist","args":{}}"#,
            Some("gzip"),
        ))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::UNPROCESSABLE_ENTITY);
    // The envelope is above the 32-byte floor, so it is encoded too.
    assert_eq!(header_str(&res, header::CONTENT_ENCODING), Some("gzip"));
    let body = res.into_body().collect().await.unwrap().to_bytes();
    let value: serde_json::Value = serde_json::from_slice(&gunzip(&body)).unwrap();
    assert!(value["error"].as_str().unwrap().contains("unknown command"));
}

#[tokio::test]
async fn the_event_stream_is_never_compressed() {
    let (app, _dir) = test_router();
    let res = app
        .oneshot(get_with(
            "/api/events",
            &[(header::ACCEPT_ENCODING, "br, gzip")],
        ))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert!(header_str(&res, header::CONTENT_ENCODING).is_none());
    assert!(header_str(&res, header::CONTENT_TYPE)
        .unwrap()
        .starts_with("text/event-stream"));
}

#[tokio::test]
async fn a_raster_icon_is_not_recompressed() {
    let (app, _dir) = test_router();
    let icon = declared_icon_paths()
        .into_iter()
        .find(|p| is_png(p))
        .expect("the document declares a raster icon");
    let res = app
        .oneshot(get_with(
            &format!("/{icon}"),
            &[(header::ACCEPT_ENCODING, "gzip")],
        ))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert!(header_str(&res, header::CONTENT_ENCODING).is_none());
    assert!(
        res.headers().get(header::VARY).is_none(),
        "an image never varies by encoding"
    );
}

// ---- Review actions on the web transport -----------------------------------

/// POST one command to `/api/invoke` and read the answer: its status and its
/// JSON body.
async fn invoke_as(
    app: &axum::Router,
    host: &str,
    origin: Option<&str>,
    login: Option<&str>,
    command: &str,
    args: &str,
) -> (StatusCode, serde_json::Value) {
    let body = format!(r#"{{"command":"{command}","args":{args}}}"#);
    let res = app
        .clone()
        .oneshot(invoke_request_as(host, origin, login, &body))
        .await
        .unwrap();
    let status = res.status();
    let body = res.into_body().collect().await.unwrap().to_bytes();
    let value = serde_json::from_slice(&body)
        .unwrap_or_else(|e| panic!("{command}: the body is not JSON ({e}): {body:?}"));
    (status, value)
}

/// Each shared review command reaches the service through this
/// authority: the state read answers the state, and each action is refused
/// by the service itself, as a 422 whose envelope carries the structured
/// refusal beside its words.
async fn assert_shared_review_commands_answered(
    app: &axum::Router,
    host: &str,
    origin: &str,
    login: Option<&str>,
) {
    for (command, args, refusal) in SHARED_REVIEW_COMMANDS {
        let (status, body) = invoke_as(app, host, Some(origin), login, command, args).await;
        match refusal {
            None => {
                assert_eq!(status, StatusCode::OK, "{command}: {body}");
                assert_eq!(
                    body["reference"],
                    serde_json::json!({
                        "provider": "github", "owner": "acme", "repo": "api", "number": 42
                    }),
                    "{command}: {body}"
                );
                assert!(body["capabilities"].is_array(), "{command}: {body}");
                assert!(body["blockedReason"].is_string(), "{command}: {body}");
                assert_eq!(body.as_object().unwrap().len(), 3, "{command}: {body}");
            }
            Some(kind) => {
                assert_eq!(
                    status,
                    StatusCode::UNPROCESSABLE_ENTITY,
                    "{command}: {body}"
                );
                assert_eq!(body["refusal"]["kind"], kind, "{command}: {body}");
                let error = body["error"].as_str().expect("the refusal is worded");
                assert!(!error.is_empty(), "{command}");
                assert!(
                    !error.contains("unknown command"),
                    "{command} never reached the service: {body}"
                );
            }
        }
    }
}

/// `pull-request-actions`: *Pull-Request Reviews in the Desktop App and the
/// Browser Skin*; `web-ui`: the review-action commands on the web transport.
/// On a loopback bind, a request from the served page (it carries the page's
/// `Origin`) is answered by both review commands.
#[tokio::test]
async fn a_loopback_server_answers_the_shared_review_commands() {
    let (app, _svc, _dir) = router_and_service();
    assert_shared_review_commands_answered(&app, "localhost:4317", "http://localhost:4317", None)
        .await;
    assert_shared_review_commands_answered(&app, "127.0.0.1:4317", "http://127.0.0.1:4317", None)
        .await;
}

/// Every review-action command, refused through this authority with a 403 and
/// the plain envelope: a reason in words, and no `refusal`, because no
/// service method ran to produce one.
async fn assert_every_review_action_forbidden(
    app: &axum::Router,
    host: &str,
    origin: Option<&str>,
    reason: &str,
) {
    for (command, args) in every_review_command() {
        let (status, body) = invoke_as(app, host, origin, None, command, args).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{command}: {body}");
        let object = body.as_object().expect("an error envelope");
        assert_eq!(object.len(), 1, "{command}: only `error` — {body}");
        let error = body["error"].as_str().expect("a reason in words");
        assert!(error.contains(reason), "{command}: {error}");
    }
}

/// `pull-request-actions`: *Browser Review Actions Hold to the Trusted
/// Boundary*. A server bound to a non-loopback address accepts any authority
/// and is unauthenticated, so it refuses every review-action command,
/// whatever `Origin` the request carries, before any service method runs. A
/// journal an older version left is never read, rewritten or locked.
#[tokio::test]
async fn a_network_bind_refuses_every_review_action() {
    let dir = tempfile::tempdir().unwrap();
    let svc = openspec_app::AppService::bootstrap(dir.path().to_path_buf());
    let app = specforge_web::router_with_bind(svc, "0.0.0.0".parse().unwrap());
    for (host, origin) in [
        ("evil.example:4317", Some("http://evil.example:4317")),
        ("192.168.1.5:4317", Some("http://192.168.1.5:4317")),
        ("localhost:4317", Some("http://localhost:4317")),
        ("192.168.1.5:4317", None),
    ] {
        assert_every_review_action_forbidden(&app, host, origin, "non-loopback").await;
    }
    assert!(!dir.path().join("pull-request-actions.json").exists());
    assert_no_action_sidecars(dir.path());

    let interrupted = tempfile::tempdir().unwrap();
    let path = interrupted.path().join("pull-request-actions.json");
    seed_old_journal(&path);
    let before = std::fs::read(&path).unwrap();
    let svc = openspec_app::AppService::bootstrap(interrupted.path().to_path_buf());
    let app = specforge_web::router_with_bind(svc, "0.0.0.0".parse().unwrap());
    assert_every_review_action_forbidden(
        &app,
        "192.168.1.5:4317",
        Some("http://192.168.1.5:4317"),
        "non-loopback",
    )
    .await;
    assert_eq!(
        std::fs::read(&path).unwrap(),
        before,
        "a refused review action rewrote the retired journal"
    );
    assert_no_action_sidecars(interrupted.path());
}

/// The other half of the boundary: on a loopback bind, a request with no
/// `Origin` is one the origin check could not see, so no review action is
/// taken from it. Refused before any service method runs, as above.
#[tokio::test]
async fn a_request_without_an_origin_is_refused_every_review_action() {
    let (app, _svc, dir) = router_and_service();
    assert_every_review_action_forbidden(&app, "localhost:4317", None, "Origin").await;
    assert!(!dir.path().join("pull-request-actions.json").exists());
    assert_no_action_sidecars(dir.path());

    let interrupted = tempfile::tempdir().unwrap();
    let path = interrupted.path().join("pull-request-actions.json");
    seed_old_journal(&path);
    let before = std::fs::read(&path).unwrap();
    let svc = openspec_app::AppService::bootstrap(interrupted.path().to_path_buf());
    let app = specforge_web::router(svc);
    assert_every_review_action_forbidden(&app, "localhost:4317", None, "Origin").await;
    assert_eq!(
        std::fs::read(&path).unwrap(),
        before,
        "a refused review action rewrote the retired journal"
    );
    assert_no_action_sidecars(interrupted.path());
}

/// A cross-origin page is still turned away by the authority guard, review
/// command or not: the boundary's "a present `Origin`" means one the guard
/// accepted.
#[tokio::test]
async fn a_cross_origin_review_action_is_refused_by_the_guard() {
    let (app, _svc, dir) = router_and_service();
    for (command, args) in every_review_command() {
        let body = format!(r#"{{"command":"{command}","args":{args}}}"#);
        let res = app
            .clone()
            .oneshot(invoke_request_as(
                "localhost:4317",
                Some("http://evil.example"),
                None,
                &body,
            ))
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::FORBIDDEN, "{command}");
    }
    assert!(!dir.path().join("pull-request-actions.json").exists());
}

/// `web-ui`: structured refusals in the error envelope. The view words a
/// refused action from the refusal itself, so an action the service refuses
/// is answered 422 with `{ error, refusal }`, in the wire shape the desktop
/// command rejects with. Malformed arguments keep the plain envelope.
#[tokio::test]
async fn a_refused_review_command_carries_its_structured_refusal() {
    let (app, _svc, _dir) = router_and_service();
    let host = "localhost:4317";
    let origin = Some("http://localhost:4317");
    let reference = r#"{"provider":"github","owner":"acme","repo":"api","number":42}"#;

    // This host lists no such pull request and holds no credential, so the
    // gate blocks the reply with its reason.
    let (status, body) = invoke_as(
        &app,
        host,
        origin,
        None,
        "act_on_pull_request",
        &format!(
            r#"{{"reference":{reference},"action":{{"kind":"replyToThread","threadId":"PRRT_1","body":"Private prose."}}}}"#
        ),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["refusal"]["kind"], "blocked");
    assert!(body["refusal"]["reason"].is_string(), "{body}");
    let error = body["error"].as_str().expect("the refusal is worded");
    assert!(!error.is_empty());
    assert!(!error.contains("Private prose"), "{error}");
    assert_eq!(
        body.as_object().unwrap().len(),
        2,
        "exactly `error` and `refusal`: {body}"
    );

    // A body that is blank is refused before the gate, as its own kind.
    let (status, body) = invoke_as(
        &app,
        host,
        origin,
        None,
        "act_on_pull_request",
        &format!(
            r#"{{"reference":{reference},"action":{{"kind":"replyToThread","threadId":"PRRT_1","body":" "}}}}"#
        ),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["refusal"]["kind"], "invalidBody");

    // Malformed arguments are not a refusal by the service.
    let (status, body) = invoke_as(
        &app,
        host,
        origin,
        None,
        "act_on_pull_request",
        &format!(r#"{{"reference":{reference}}}"#),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert!(body["error"]
        .as_str()
        .unwrap()
        .starts_with("invalid arguments: "));
    assert!(body.get("refusal").is_none(), "{body}");
}

/// A journal an older version of the app left behind, when reviews were
/// drafted and submitted. Nothing reads it any more.
fn seed_old_journal(path: &std::path::Path) {
    std::fs::write(
        path,
        br#"{"drafts":{},"operations":{"operation-1":{"phase":"running"}}}"#,
    )
    .expect("the old journal is written");
}

/// An operation-execution lock file was the trace of the retired submission
/// workflow touching its journal; nothing creates one any more.
fn assert_no_action_sidecars(dir: &std::path::Path) {
    let names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.contains(".execution"))
        .collect();
    assert!(names.is_empty(), "action execution sidecars: {names:?}");
}

/// `pull-request-actions`: *Review Action State Synchronises Every Review
/// Surface*. Starting the web server and opening its event stream, which
/// subscribes to the review-action broadcast, keeps no action state on disk:
/// no journal is created, and one an older version left stays byte-for-byte
/// as it was.
#[tokio::test]
async fn starting_the_web_server_opens_and_normalises_no_action_journal() {
    // A fresh configuration directory: the server never creates the journal.
    let (app, dir) = test_router();
    let res = app.oneshot(get_request("/api/events")).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = res.into_body();
    assert!(!dir.path().join("pull-request-actions.json").exists());
    assert_no_action_sidecars(dir.path());
    drop(body);

    // A journal an older version left: unchanged, and unlocked.
    let interrupted = tempfile::tempdir().unwrap();
    let path = interrupted.path().join("pull-request-actions.json");
    seed_old_journal(&path);
    let before = std::fs::read(&path).unwrap();

    let svc = openspec_app::AppService::bootstrap(interrupted.path().to_path_buf());
    let app = specforge_web::router(svc);
    let res = app.oneshot(get_request("/api/events")).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = res.into_body();

    assert_eq!(
        std::fs::read(&path).unwrap(),
        before,
        "the web server rewrote the retired journal"
    );
    assert_no_action_sidecars(interrupted.path());
    drop(body);
}

/// The browser skin's provider-write surface is one file. Both review-action
/// service methods are called from `review.rs` alone, behind its boundary: the
/// command table (`dispatch.rs`), the server's wiring (`lib.rs`) and the event
/// stream (`sse.rs`) call neither, so no second path can reach a provider
/// write without the allowlist and the `Origin` check
/// (`pull-request-actions`: *Browser Review Actions Hold to the Trusted
/// Boundary*). The event stream's part is the subscription alone, mapped
/// through the shared envelope (*Review Action State Synchronises Every Review
/// Surface*). Test code may name them, so the scan stops at each file's test
/// module.
#[test]
fn review_action_service_calls_live_in_the_review_module_alone() {
    const SERVICE_CALLS: [&str; 2] = [".act_on_pull_request(", ".review_action_state("];
    let production = |source: &'static str| source.split("mod tests").next().unwrap_or(source);

    for (file, source) in [
        ("dispatch.rs", include_str!("../src/dispatch.rs")),
        ("lib.rs", include_str!("../src/lib.rs")),
        ("sse.rs", include_str!("../src/sse.rs")),
        ("main.rs", include_str!("../src/main.rs")),
    ] {
        for call in SERVICE_CALLS {
            assert!(
                !production(source).contains(call),
                "{file} calls `{call}` outside review.rs"
            );
        }
        // Only the event stream hears the review-action broadcast.
        assert_eq!(
            production(source).contains(".subscribe_action_notices("),
            file == "sse.rs",
            "{file} and the review-action broadcast"
        );
    }

    // And the review module does make them, so the scan above is looking for
    // the right spellings.
    let review = production(include_str!("../src/review.rs"));
    for call in SERVICE_CALLS {
        assert!(review.contains(call), "review.rs and `{call}`");
    }

    // The handler reaches the review module before the command table.
    let lib = production(include_str!("../src/lib.rs"));
    let review_at = lib
        .find("review::invoke(")
        .expect("the invoke handler consults review.rs");
    let dispatch_at = lib
        .find("dispatch::dispatch(")
        .expect("the invoke handler falls back to the command table");
    assert!(review_at < dispatch_at);

    // The stream subscribes to the action broadcast and emits through the
    // shared envelope, never a name or payload of its own.
    let sse = production(include_str!("../src/sse.rs"));
    assert!(sse.contains("subscribe_action_notices()"));
    assert!(sse.contains("action_envelope(&invalidation)"));
    assert!(!sse.contains("\"review-action-changed\""));
}
