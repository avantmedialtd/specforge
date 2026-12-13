//! Opt-in Claude Code usage-quota tracking.
//!
//! Ports the approach of the `claude-quota` menu-bar widget into the headless
//! app layer: resolve the local Claude Code OAuth token (read-only), query
//! Anthropic's usage endpoint, and expose the 5-hour and weekly utilization for
//! both frontends to render as a status-line gauge.
//!
//! Everything here is gated behind the `claude_quota_enabled` setting — with the
//! feature off, no token is read and no request is made. The token is only ever
//! sent to the official endpoint and is never written to logs, and is accessed
//! strictly read-only (never refreshed or rewritten, so it cannot log the user
//! out).
//!
//! The poll loop runs on a plain `std::thread` (like `AppService::spawn_backfill`)
//! so the app layer stays runtime-agnostic — it is consumed by both the Tauri
//! runtime and the terminal frontend's runtime.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use openspec_core::{CacheEvent, WatcherManager};
use serde::Serialize;
use ureq::typestate::WithoutBody;
use ureq::RequestBuilder;

use crate::settings::SettingsStore;
use crate::usage_http::{self, Auth, Verdict};

/// The official usage endpoint — the same one Claude Code's `/usage` screen
/// queries. Internal/undocumented, so responses are parsed defensively.
const USAGE_URL: &str = "https://api.anthropic.com/api/oauth/usage";
/// OAuth beta header Claude Code sends with the usage request.
const OAUTH_BETA: &str = "oauth-2025-04-20";
/// Poller wake cadence: how often the loop re-checks the enabled flag and
/// whether a refresh is due. Independent of the (longer) refresh interval, this
/// is what lets a Settings toggle take effect within a couple of seconds.
const TICK: Duration = Duration::from_secs(2);
/// Floor for the configurable refresh interval, so a tiny/zero setting can't
/// hammer the endpoint.
const MIN_REFRESH_SECS: u64 = 30;
/// Fallback backoff when a 429 carries no `Retry-After`.
const DEFAULT_BACKOFF_SECS: u64 = 300;

/// Status of the latest quota fetch — drives whether (and how) the gauge renders.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum QuotaStatus {
    /// The feature is disabled — render nothing.
    Disabled,
    /// Enabled, but no usable token was found (missing or expired).
    Unauthenticated,
    /// Enabled, but usage could not be obtained or parsed.
    Unavailable,
    /// A usage snapshot is available.
    Ok,
}

/// One usage window: integer utilization percent plus an optional reset instant
/// (Unix epoch seconds) so each frontend can render a *live* countdown without
/// re-parsing a timestamp.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QuotaWindow {
    /// Utilization, clamped to `0..=100`.
    pub utilization: u8,
    /// When the window resets, as Unix epoch seconds (`None` if unknown).
    pub resets_at_unix: Option<u64>,
}

/// One per-model scoped weekly window: a [`QuotaWindow`] plus the display name
/// of the model the limit is scoped to (e.g. "Fable"). Sourced from the usage
/// response's `limits` array, so the label rides with the data rather than being
/// hardcoded.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScopedQuotaWindow {
    /// The model this weekly limit is scoped to, by display name.
    pub model: String,
    /// Utilization, clamped to `0..=100`.
    pub utilization: u8,
    /// When the window resets, as Unix epoch seconds (`None` if unknown).
    pub resets_at_unix: Option<u64>,
}

/// The quota snapshot both frontends render. `stale` marks a cached snapshot
/// served after a transient failure, so the gauge can de-emphasize it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClaudeQuotaState {
    pub status: QuotaStatus,
    pub stale: bool,
    pub five_hour: Option<QuotaWindow>,
    pub seven_day: Option<QuotaWindow>,
    /// Per-model scoped weekly windows (e.g. Fable), each labeled by its model
    /// display name. Empty when the response carries no scoped limits.
    #[serde(default)]
    pub scoped: Vec<ScopedQuotaWindow>,
}

impl ClaudeQuotaState {
    /// The initial / disabled snapshot: nothing to show.
    pub fn disabled() -> Self {
        Self {
            status: QuotaStatus::Disabled,
            stale: false,
            five_hour: None,
            seven_day: None,
            scoped: Vec::new(),
        }
    }

    /// A snapshot carrying only a status (no windows).
    fn status_only(status: QuotaStatus) -> Self {
        Self {
            status,
            stale: false,
            five_hour: None,
            seven_day: None,
            scoped: Vec::new(),
        }
    }
}

/// Cheaply-cloneable handle to the latest quota snapshot, shared between the
/// poller (writer) and the frontends (readers).
#[derive(Clone)]
pub struct QuotaHandle(Arc<Mutex<ClaudeQuotaState>>);

impl QuotaHandle {
    pub fn new() -> Self {
        Self(Arc::new(Mutex::new(ClaudeQuotaState::disabled())))
    }

    /// The current snapshot.
    pub fn get(&self) -> ClaudeQuotaState {
        self.0.lock().unwrap().clone()
    }

    fn set(&self, state: ClaudeQuotaState) {
        *self.0.lock().unwrap() = state;
    }
}

impl Default for QuotaHandle {
    fn default() -> Self {
        Self::new()
    }
}

// ---- credential resolution (read-only) ----

// coverage:off — the real process environment, home directory and (on macOS)
// the `security` child process that reads the login Keychain: a test process
// has none of them to script, and must never read the developer's own Claude
// Code token. Every decision they feed is made over injected values and
// tested there: `config_dir_from` (which directory), `resolve_token_in` (the
// file before the Keychain), `token_from_credentials` and `token_from_oauth`
// (the parse and the expiry, against a given instant).

/// The active account's Claude Code config directory: honor `CLAUDE_CONFIG_DIR`,
/// else `~/.claude`.
fn claude_config_dir() -> Option<PathBuf> {
    config_dir_from(std::env::var_os("CLAUDE_CONFIG_DIR"), dirs::home_dir())
}

/// Read the OAuth access token without modifying any store. Tries the
/// credentials file first (Linux/Windows, and macOS when present), then the
/// macOS Keychain. Returns `None` when no usable (present, unexpired) token can
/// be resolved. The token value is never logged.
fn resolve_token() -> Option<String> {
    let now_ms = now_unix_ms();
    resolve_token_in(&claude_config_dir()?, now_ms, |dir| {
        token_from_keychain(dir, now_ms)
    })
}

/// macOS Keychain fallback: read the Claude Code credentials item read-only via
/// the `security` CLI (never writing or refreshing it). `None` off macOS, when
/// the item is absent, or for a non-default config dir (whose path-hashed
/// service name is out of scope for v1 — the credentials file covers it).
#[cfg(target_os = "macos")]
fn token_from_keychain(dir: &Path, now_ms: u64) -> Option<String> {
    let service = keychain_service(dir)?;
    let out = std::process::Command::new("security")
        .args(["find-generic-password", "-s", &service, "-w"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let raw = String::from_utf8(out.stdout).ok()?;
    token_from_credentials(raw.trim(), now_ms)
}

#[cfg(not(target_os = "macos"))]
fn token_from_keychain(_dir: &Path, _now_ms: u64) -> Option<String> {
    None
}

// coverage:on

/// The wall clock, as Unix epoch milliseconds (the unit of `expiresAt`).
fn now_unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// The config directory for a `CLAUDE_CONFIG_DIR` value and a home directory:
/// the configured one when set and non-empty, else `<home>/.claude`.
fn config_dir_from(configured: Option<OsString>, home: Option<PathBuf>) -> Option<PathBuf> {
    match configured {
        Some(dir) if !dir.is_empty() => Some(PathBuf::from(dir)),
        _ => home.map(|h| h.join(".claude")),
    }
}

/// The token for the account whose config directory is `dir`, as of `now_ms`:
/// the credentials file's when it holds a usable one, else whatever `keychain`
/// resolves for that directory. The Keychain is not consulted while the file
/// answers.
fn resolve_token_in(
    dir: &Path,
    now_ms: u64,
    keychain: impl FnOnce(&Path) -> Option<String>,
) -> Option<String> {
    token_from_file(dir, now_ms).or_else(|| keychain(dir))
}

/// Parse `<dir>/.credentials.json` → `claudeAiOauth.accessToken`, rejecting an
/// expired token. Read-only; never writes.
fn token_from_file(dir: &Path, now_ms: u64) -> Option<String> {
    let raw = std::fs::read_to_string(dir.join(".credentials.json")).ok()?;
    token_from_credentials(&raw, now_ms)
}

/// Parse a credentials document — the file's contents, or the Keychain item's
/// — into its `claudeAiOauth` access token, rejecting an expired one.
fn token_from_credentials(raw: &str, now_ms: u64) -> Option<String> {
    let json: serde_json::Value = serde_json::from_str(raw).ok()?;
    token_from_oauth(json.get("claudeAiOauth")?, now_ms)
}

/// Extract a non-expired access token from a `claudeAiOauth` JSON object.
/// `expiresAt` is epoch milliseconds; a token at or past expiry at `now_ms` is
/// rejected, and one that names no expiry is taken as it is.
fn token_from_oauth(oauth: &serde_json::Value, now_ms: u64) -> Option<String> {
    let expires_ms = oauth.get("expiresAt").and_then(serde_json::Value::as_u64);
    if expires_ms.is_some_and(|expires_ms| expires_ms <= now_ms) {
        return None;
    }
    oauth
        .get("accessToken")
        .and_then(serde_json::Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

/// The Keychain service name Claude Code uses for the *default* `~/.claude`
/// account. A custom `CLAUDE_CONFIG_DIR` uses a path-hashed suffix upstream;
/// that is out of scope for v1, so we return `None` and rely on the file.
#[cfg(target_os = "macos")]
fn keychain_service(dir: &Path) -> Option<String> {
    if dir.file_name().map(|n| n == ".claude").unwrap_or(false) {
        Some("Claude Code-credentials".to_string())
    } else {
        None
    }
}

// ---- usage fetch + parse ----

/// Outcome of one usage fetch attempt.
#[derive(Debug, PartialEq)]
enum FetchResult {
    /// A fresh snapshot with at least one window.
    Ok(ClaudeQuotaState),
    /// The endpoint rejected the token (401).
    Unauthenticated,
    /// 2xx but the body couldn't be parsed into any window.
    Unavailable,
    /// Rate-limited (429); back off for the hinted (or default) delay.
    RateLimited { retry_after: Option<u64> },
    /// Transient transport error (offline, timeout) — keep the last snapshot.
    Transient,
}

/// The usage request, not yet sent: the bearer token and the OAuth beta
/// header Claude Code sends.
fn request(token: &str) -> RequestBuilder<WithoutBody> {
    usage_http::get(USAGE_URL, Auth::Bearer(token))
        .header("anthropic-beta", OAUTH_BETA)
        .header("Content-Type", "application/json")
}

// coverage:off — the one real HTTPS request, to the compile-time constant
// `USAGE_URL` (fixed so the token can reach only api.anthropic.com), so no
// test can point it at a loopback server. What it sends is built by `request`
// and what comes back is read by `read_reply`, each tested without a network.

/// Fetch usage with the bearer token and map the response to a [`FetchResult`].
fn send(token: &str) -> FetchResult {
    read_reply(request(token).call())
}

// coverage:on

/// What one request came to: no reply at all, or its status's verdict and,
/// for a 2xx, what its body parses to.
fn read_reply(called: Result<ureq::http::Response<ureq::Body>, ureq::Error>) -> FetchResult {
    // A transport error (offline, timeout, TLS) never reaches `classify` — it
    // has no status to classify — and is transient like any other: keep showing
    // the last known snapshot.
    let Ok(mut r) = called else {
        return FetchResult::Transient;
    };
    let retry_after = r
        .headers()
        .get("Retry-After")
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    match usage_http::classify(r.status().as_u16(), retry_after.as_deref()) {
        Verdict::Read => match r.body_mut().read_to_string() {
            Ok(body) => match parse_usage(&body) {
                Some(state) => FetchResult::Ok(state),
                None => FetchResult::Unavailable,
            },
            Err(_) => FetchResult::Unavailable,
        },
        Verdict::Unauthenticated => FetchResult::Unauthenticated,
        Verdict::RateLimited { retry_after } => FetchResult::RateLimited { retry_after },
        // A gauge has one resource, not a list to skip entries of, so 403 and
        // 404 are no different from any other transient failure here.
        Verdict::Forbidden | Verdict::NotFound | Verdict::Transient => FetchResult::Transient,
    }
}

/// Parse the (undocumented) usage response into windows, tolerant of missing
/// fields. Returns `None` when neither top-level window is present
/// (→ `Unavailable`). Per-model scoped weekly windows, when present, are read
/// from the response's `limits` array.
fn parse_usage(body: &str) -> Option<ClaudeQuotaState> {
    let json: serde_json::Value = serde_json::from_str(body).ok()?;
    let five_hour = parse_window(json.get("five_hour"));
    let seven_day = parse_window(json.get("seven_day"));
    if five_hour.is_none() && seven_day.is_none() {
        return None;
    }
    Some(ClaudeQuotaState {
        status: QuotaStatus::Ok,
        stale: false,
        five_hour,
        seven_day,
        scoped: parse_scoped_windows(&json),
    })
}

/// One window object: `{ "utilization": <0..100>, "resets_at": <rfc3339> }`.
fn parse_window(v: Option<&serde_json::Value>) -> Option<QuotaWindow> {
    let obj = v?;
    let util = obj.get("utilization")?.as_f64()?;
    let utilization = util.round().clamp(0.0, 100.0) as u8;
    let resets_at_unix = obj
        .get("resets_at")
        .and_then(serde_json::Value::as_str)
        .and_then(parse_rfc3339_to_unix);
    Some(QuotaWindow {
        utilization,
        resets_at_unix,
    })
}

/// Per-model scoped weekly windows, read from the response's `limits` array.
/// Each entry of kind `weekly_scoped` carries an integer `percent`, a
/// `resets_at` instant, and a `scope.model.display_name` label. Non-scoped
/// entries (`session`, `weekly_all`) — which duplicate the top-level windows —
/// are skipped, as are entries without a usable model name. `is_active` marks
/// the currently-binding limit, not display eligibility, so it is ignored here.
/// A missing or malformed `limits` array yields an empty list.
fn parse_scoped_windows(json: &serde_json::Value) -> Vec<ScopedQuotaWindow> {
    json.get("limits")
        .and_then(serde_json::Value::as_array)
        .map(|limits| limits.iter().filter_map(parse_scoped_window).collect())
        .unwrap_or_default()
}

/// One `weekly_scoped` limit → a labeled window. `None` for any other kind, a
/// missing/empty model display name, or a missing `percent`.
fn parse_scoped_window(entry: &serde_json::Value) -> Option<ScopedQuotaWindow> {
    if entry.get("kind").and_then(serde_json::Value::as_str) != Some("weekly_scoped") {
        return None;
    }
    let model = entry
        .get("scope")?
        .get("model")?
        .get("display_name")
        .and_then(serde_json::Value::as_str)
        .filter(|s| !s.is_empty())?
        .to_string();
    let percent = entry.get("percent")?.as_f64()?;
    let utilization = percent.round().clamp(0.0, 100.0) as u8;
    let resets_at_unix = entry
        .get("resets_at")
        .and_then(serde_json::Value::as_str)
        .and_then(parse_rfc3339_to_unix);
    Some(ScopedQuotaWindow {
        model,
        utilization,
        resets_at_unix,
    })
}

/// Parse an RFC-3339 timestamp to Unix epoch seconds (negative clamped to 0).
/// Shared with the BitBucket poller, which reads `updated_on` the same way.
pub(crate) fn parse_rfc3339_to_unix(s: &str) -> Option<u64> {
    chrono::DateTime::parse_from_rfc3339(s)
        .ok()
        .map(|dt| dt.timestamp().max(0) as u64)
}

// ---- poll loop ----

/// Derive the next snapshot when a previous fetch failed transiently: keep an
/// existing `Ok` snapshot but mark it stale; otherwise show `Unavailable`.
fn degrade_to_stale(prev: &ClaudeQuotaState) -> ClaudeQuotaState {
    if prev.status == QuotaStatus::Ok {
        ClaudeQuotaState {
            stale: true,
            ..prev.clone()
        }
    } else {
        ClaudeQuotaState::status_only(QuotaStatus::Unavailable)
    }
}

/// What the poll loop remembers between ticks.
#[derive(Default)]
struct Schedule {
    /// When the last fetch was attempted.
    last_poll: Option<Instant>,
    /// Until when a 429 holds the next one back.
    backoff_until: Option<Instant>,
}

/// One pass of the poll loop at `now`. Honors the enabled flag and the refresh
/// interval, caches the latest snapshot, and emits `CacheEvent::QuotaUpdated`
/// whenever the snapshot changes. `fetch` resolves the token and asks the
/// endpoint — `None` when no usable token was found — and is never called
/// while disabled, before a refresh is due, or inside a backoff.
fn tick(
    settings: &SettingsStore,
    watcher: &WatcherManager,
    handle: &QuotaHandle,
    schedule: &mut Schedule,
    now: Instant,
    fetch: impl FnOnce() -> Option<FetchResult>,
) {
    if !settings.claude_quota_enabled() {
        // Idle: collapse to Disabled once (announcing so the gauge hides),
        // then keep sleeping without ever touching the network.
        if handle.get().status != QuotaStatus::Disabled {
            handle.set(ClaudeQuotaState::disabled());
            watcher.emit(CacheEvent::QuotaUpdated);
        }
        *schedule = Schedule::default();
        return;
    }

    let refresh = Duration::from_secs(settings.claude_quota_refresh_secs().max(MIN_REFRESH_SECS));
    let due = schedule
        .last_poll
        .is_none_or(|t| now.duration_since(t) >= refresh);
    let backed_off = schedule.backoff_until.is_some_and(|t| now < t);

    if due && !backed_off {
        let prev = handle.get();
        let next = match fetch() {
            None => ClaudeQuotaState::status_only(QuotaStatus::Unauthenticated),
            Some(FetchResult::Ok(state)) => state,
            Some(FetchResult::Unauthenticated) => {
                ClaudeQuotaState::status_only(QuotaStatus::Unauthenticated)
            }
            Some(FetchResult::Unavailable) => {
                ClaudeQuotaState::status_only(QuotaStatus::Unavailable)
            }
            Some(FetchResult::RateLimited { retry_after }) => {
                let secs = retry_after.unwrap_or(DEFAULT_BACKOFF_SECS);
                schedule.backoff_until = Some(now + Duration::from_secs(secs));
                degrade_to_stale(&prev)
            }
            Some(FetchResult::Transient) => degrade_to_stale(&prev),
        };
        schedule.last_poll = Some(now);
        if next != prev {
            handle.set(next);
            watcher.emit(CacheEvent::QuotaUpdated);
        }
    }
}

// coverage:off — the loop never returns, sleeps on the real clock between
// passes, and resolves the real token and sends the real request; spawning it
// starts that thread. Each pass is `tick`, tested over an injected instant
// and fetch.

/// Run the quota poll loop on the calling thread: one [`tick`] every
/// [`TICK`]. Never issues a request while disabled.
fn run_poller(settings: Arc<SettingsStore>, watcher: WatcherManager, handle: QuotaHandle) {
    let mut schedule = Schedule::default();
    loop {
        tick(
            &settings,
            &watcher,
            &handle,
            &mut schedule,
            Instant::now(),
            || resolve_token().map(|token| send(&token)),
        );
        std::thread::sleep(TICK);
    }
}

/// Spawn the quota poll loop on a background thread (mirroring
/// `AppService::spawn_backfill`). The thread lives for the process; while the
/// feature is disabled it only re-checks the flag and never reaches the network.
pub fn spawn_poller(settings: Arc<SettingsStore>, watcher: WatcherManager, handle: QuotaHandle) {
    std::thread::spawn(move || run_poller(settings, watcher, handle));
}

// coverage:on

#[cfg(test)]
mod tests {
    use super::*;
    use crate::usage_http::test_response;

    /// The instant the credential tests read an expiry against, as Unix epoch
    /// milliseconds.
    const NOW_MS: u64 = 1_800_000_000_000;

    #[test]
    fn parses_both_windows() {
        let body = r#"{
            "five_hour": {"utilization": 62.4, "resets_at": "2030-01-01T00:00:00Z"},
            "seven_day": {"utilization": 18, "resets_at": "2030-01-08T00:00:00+00:00"},
            "seven_day_opus": {"utilization": 5}
        }"#;
        let state = parse_usage(body).expect("should parse");
        assert_eq!(state.status, QuotaStatus::Ok);
        assert!(!state.stale);
        let five = state.five_hour.expect("five-hour window");
        assert_eq!(five.utilization, 62); // rounded from 62.4
        assert!(five.resets_at_unix.is_some());
        assert_eq!(state.seven_day.expect("weekly window").utilization, 18);
    }

    /// An RFC 3339 instant is read to its Unix second, whatever offset it is
    /// written in. One before the epoch clamps to zero, and text that is no
    /// instant is none.
    #[test]
    fn an_rfc3339_instant_is_read_to_its_unix_second() {
        assert_eq!(
            parse_rfc3339_to_unix("2026-01-01T00:00:00Z"),
            Some(1_767_225_600)
        );
        assert_eq!(
            parse_rfc3339_to_unix("2026-01-01T01:00:00+01:00"),
            Some(1_767_225_600)
        );
        assert_eq!(parse_rfc3339_to_unix("1969-12-31T23:59:59Z"), Some(0));
        assert_eq!(parse_rfc3339_to_unix("tomorrow"), None);
    }

    #[test]
    fn tolerates_a_missing_weekly_window() {
        let body = r#"{"five_hour": {"utilization": 100}}"#;
        let state = parse_usage(body).expect("should parse with one window");
        assert_eq!(state.five_hour.expect("five-hour").utilization, 100);
        assert!(state.seven_day.is_none());
    }

    #[test]
    fn unparseable_or_empty_response_is_unavailable() {
        assert!(parse_usage("not json").is_none());
        assert!(parse_usage("{}").is_none());
        assert!(parse_usage(r#"{"extra_usage": {"is_enabled": true}}"#).is_none());
    }

    #[test]
    fn clamps_out_of_range_utilization() {
        let body = r#"{"five_hour": {"utilization": 250}, "seven_day": {"utilization": -10}}"#;
        let state = parse_usage(body).expect("should parse");
        assert_eq!(state.five_hour.unwrap().utilization, 100);
        assert_eq!(state.seven_day.unwrap().utilization, 0);
    }

    #[test]
    fn expired_token_is_rejected() {
        let oauth = serde_json::json!({"accessToken": "tok", "expiresAt": 1u64});
        assert!(token_from_oauth(&oauth, NOW_MS).is_none());
    }

    #[test]
    fn unexpired_token_is_accepted() {
        // Far-future expiry (year ~2286 in epoch millis).
        let oauth = serde_json::json!({"accessToken": "tok", "expiresAt": 9_999_999_999_000u64});
        assert_eq!(token_from_oauth(&oauth, NOW_MS).as_deref(), Some("tok"));
    }

    #[test]
    fn stale_keeps_ok_windows_but_flags_it() {
        let ok = ClaudeQuotaState {
            status: QuotaStatus::Ok,
            stale: false,
            five_hour: Some(QuotaWindow {
                utilization: 40,
                resets_at_unix: Some(100),
            }),
            seven_day: None,
            scoped: vec![ScopedQuotaWindow {
                model: "Fable".to_string(),
                utilization: 59,
                resets_at_unix: Some(200),
            }],
        };
        let staled = degrade_to_stale(&ok);
        assert_eq!(staled.status, QuotaStatus::Ok);
        assert!(staled.stale);
        assert_eq!(staled.five_hour.unwrap().utilization, 40);
        // The stale snapshot carries the scoped windows through unchanged.
        assert_eq!(staled.scoped.len(), 1);
        assert_eq!(staled.scoped[0].model, "Fable");
        assert_eq!(staled.scoped[0].utilization, 59);

        // A previous non-Ok snapshot degrades to Unavailable.
        let disabled = ClaudeQuotaState::disabled();
        assert_eq!(degrade_to_stale(&disabled).status, QuotaStatus::Unavailable);
    }

    #[test]
    fn parses_scoped_weekly_window_from_limits() {
        // Shape mirrors the live response: pooled `session` / `weekly_all`
        // entries (which duplicate the top-level windows) plus a `weekly_scoped`
        // Fable entry. Only the scoped one becomes a scoped window.
        let body = r#"{
            "five_hour": {"utilization": 5, "resets_at": "2030-01-01T00:00:00Z"},
            "seven_day": {"utilization": 39, "resets_at": "2030-01-08T00:00:00Z"},
            "limits": [
                {"kind": "session", "group": "session", "percent": 5, "is_active": false, "scope": null},
                {"kind": "weekly_all", "group": "weekly", "percent": 39, "is_active": false, "scope": null},
                {"kind": "weekly_scoped", "group": "weekly", "percent": 59,
                 "resets_at": "2030-01-08T00:00:00Z", "is_active": true,
                 "scope": {"model": {"id": null, "display_name": "Fable"}, "surface": null}}
            ]
        }"#;
        let state = parse_usage(body).expect("should parse");
        // session / weekly_all are NOT scoped windows.
        assert_eq!(state.scoped.len(), 1, "only the weekly_scoped entry");
        let fable = &state.scoped[0];
        assert_eq!(fable.model, "Fable");
        assert_eq!(fable.utilization, 59);
        assert!(fable.resets_at_unix.is_some());
        // The pooled windows still come from the top-level fields.
        assert_eq!(state.five_hour.expect("5h").utilization, 5);
        assert_eq!(state.seven_day.expect("wk").utilization, 39);
    }

    #[test]
    fn no_limits_array_yields_no_scoped_windows() {
        // Today's shape (no `limits` key) parses to an empty scoped list while
        // the top-level windows still populate.
        let body = r#"{
            "five_hour": {"utilization": 20},
            "seven_day": {"utilization": 30}
        }"#;
        let state = parse_usage(body).expect("should parse");
        assert!(state.scoped.is_empty());
        assert_eq!(state.five_hour.expect("5h").utilization, 20);
        assert_eq!(state.seven_day.expect("wk").utilization, 30);
    }

    #[test]
    fn scoped_entry_without_model_name_is_skipped() {
        // A `weekly_scoped` entry lacking a usable model display name is skipped
        // rather than panicking or producing an unlabeled window.
        let body = r#"{
            "five_hour": {"utilization": 10},
            "limits": [
                {"kind": "weekly_scoped", "group": "weekly", "percent": 42,
                 "scope": {"model": {"id": null, "display_name": ""}}},
                {"kind": "weekly_scoped", "group": "weekly", "percent": 42, "scope": null}
            ]
        }"#;
        let state = parse_usage(body).expect("should parse on the 5h window");
        assert!(state.scoped.is_empty());
    }

    // ---- credential resolution ----

    #[test]
    fn a_token_expires_at_its_instant_and_not_a_millisecond_before() {
        let expiring = |at: u64| serde_json::json!({"accessToken": "tok", "expiresAt": at});
        assert_eq!(
            token_from_oauth(&expiring(NOW_MS + 1), NOW_MS).as_deref(),
            Some("tok")
        );
        assert_eq!(token_from_oauth(&expiring(NOW_MS), NOW_MS), None);
        assert_eq!(token_from_oauth(&expiring(NOW_MS - 1), NOW_MS), None);
    }

    #[test]
    fn a_token_without_an_expiry_is_taken_and_an_empty_or_missing_one_is_not() {
        let no_expiry = serde_json::json!({"accessToken": "tok"});
        assert_eq!(token_from_oauth(&no_expiry, NOW_MS).as_deref(), Some("tok"));
        // An expiry that is not a number is no expiry either.
        let odd_expiry = serde_json::json!({"accessToken": "tok", "expiresAt": "soon"});
        assert_eq!(
            token_from_oauth(&odd_expiry, NOW_MS).as_deref(),
            Some("tok")
        );
        assert_eq!(
            token_from_oauth(&serde_json::json!({"accessToken": ""}), NOW_MS),
            None
        );
        assert_eq!(
            token_from_oauth(&serde_json::json!({"accessToken": 7}), NOW_MS),
            None
        );
        assert_eq!(token_from_oauth(&serde_json::json!({}), NOW_MS), None);
    }

    #[test]
    fn a_credentials_document_yields_its_claude_oauth_token() {
        assert_eq!(
            token_from_credentials(r#"{"claudeAiOauth": {"accessToken": "tok"}}"#, NOW_MS)
                .as_deref(),
            Some("tok")
        );
        // The expiry inside it is read against the given instant.
        let expired =
            format!(r#"{{"claudeAiOauth": {{"accessToken": "tok", "expiresAt": {NOW_MS}}}}}"#);
        assert_eq!(token_from_credentials(&expired, NOW_MS), None);
        assert_eq!(
            token_from_credentials(&expired, NOW_MS - 1).as_deref(),
            Some("tok")
        );
        assert_eq!(token_from_credentials("not json", NOW_MS), None);
        assert_eq!(
            token_from_credentials(r#"{"accessToken": "tok"}"#, NOW_MS),
            None,
            "a token outside claudeAiOauth is not Claude Code's"
        );
    }

    #[test]
    fn the_config_dir_is_the_configured_one_else_dot_claude_under_home() {
        let home = || Some(PathBuf::from("/home/ada"));
        assert_eq!(
            config_dir_from(Some(OsString::from("/custom")), home()),
            Some(PathBuf::from("/custom"))
        );
        // An empty value is no value.
        assert_eq!(
            config_dir_from(Some(OsString::new()), home()),
            Some(PathBuf::from("/home/ada/.claude"))
        );
        assert_eq!(
            config_dir_from(None, home()),
            Some(PathBuf::from("/home/ada/.claude"))
        );
        // A configured directory needs no home; without either there is none.
        assert_eq!(
            config_dir_from(Some(OsString::from("/custom")), None),
            Some(PathBuf::from("/custom"))
        );
        assert_eq!(config_dir_from(None, None), None);
    }

    #[test]
    fn the_credentials_file_is_read_from_the_config_dir() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(token_from_file(dir.path(), NOW_MS), None, "no file yet");
        std::fs::write(
            dir.path().join(".credentials.json"),
            format!(
                r#"{{"claudeAiOauth": {{"accessToken": "from-file", "expiresAt": {}}}}}"#,
                NOW_MS + 1
            ),
        )
        .unwrap();
        assert_eq!(
            token_from_file(dir.path(), NOW_MS).as_deref(),
            Some("from-file")
        );
        assert_eq!(token_from_file(dir.path(), NOW_MS + 1), None, "expired");
    }

    #[test]
    fn the_keychain_is_asked_only_when_the_file_has_no_usable_token() {
        let dir = tempfile::tempdir().unwrap();
        // No file: the Keychain answers, asked about this same directory.
        let asked = std::cell::RefCell::new(Vec::new());
        let keychain = |dir: &Path| {
            asked.borrow_mut().push(dir.to_path_buf());
            Some("from-keychain".to_string())
        };
        assert_eq!(
            resolve_token_in(dir.path(), NOW_MS, keychain).as_deref(),
            Some("from-keychain")
        );
        assert_eq!(*asked.borrow(), [dir.path().to_path_buf()]);
        // Neither source: no token.
        assert_eq!(resolve_token_in(dir.path(), NOW_MS, |_| None), None);

        // A usable file wins, and the Keychain is never touched.
        std::fs::write(
            dir.path().join(".credentials.json"),
            r#"{"claudeAiOauth": {"accessToken": "from-file"}}"#,
        )
        .unwrap();
        assert_eq!(
            resolve_token_in(dir.path(), NOW_MS, |_| panic!(
                "the Keychain is not read while the file answers"
            ))
            .as_deref(),
            Some("from-file")
        );
    }

    /// Only the default account's item has a fixed service name; a custom
    /// config directory's is path-hashed upstream and left to the file.
    #[cfg(target_os = "macos")]
    #[test]
    fn only_the_default_config_dir_has_a_keychain_service() {
        assert_eq!(
            keychain_service(Path::new("/Users/ada/.claude")).as_deref(),
            Some("Claude Code-credentials")
        );
        assert_eq!(keychain_service(Path::new("/Users/ada/.claude-work")), None);
        assert_eq!(keychain_service(Path::new("/")), None);
    }

    /// The live clock is the wall clock, in Unix epoch milliseconds: the
    /// unit `expiresAt` is written in.
    #[test]
    fn the_live_clock_reads_unix_epoch_milliseconds() {
        let epoch_ms = || {
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_millis() as u64
        };
        let before = epoch_ms();
        let now = now_unix_ms();
        let after = epoch_ms();
        assert!(
            (before..=after).contains(&now),
            "{now} is not between {before} and {after}"
        );
    }

    // ---- the request and its reply ----

    /// The token travels in the `Authorization` header alone, to the official
    /// endpoint alone, with the beta header that endpoint requires.
    #[test]
    fn the_request_is_a_bearer_get_of_the_usage_endpoint() {
        let request = request("tok-123");
        assert_eq!(request.method_ref(), Some(&ureq::http::Method::GET));
        assert_eq!(
            request.uri_ref().map(ToString::to_string).as_deref(),
            Some("https://api.anthropic.com/api/oauth/usage")
        );
        let headers = request.headers_ref().expect("a well-formed request");
        let header = |name: &str| headers.get(name).and_then(|v| v.to_str().ok());
        assert_eq!(header("Authorization"), Some("Bearer tok-123"));
        assert_eq!(header("anthropic-beta"), Some("oauth-2025-04-20"));
        assert_eq!(header("Content-Type"), Some("application/json"));
    }

    const FIVE_HOUR_BODY: &str = r#"{"five_hour": {"utilization": 40}}"#;

    fn five_hour(utilization: u8) -> ClaudeQuotaState {
        ClaudeQuotaState {
            status: QuotaStatus::Ok,
            stale: false,
            five_hour: Some(QuotaWindow {
                utilization,
                resets_at_unix: None,
            }),
            seven_day: None,
            scoped: Vec::new(),
        }
    }

    /// `send`'s reading of what came back: a 2xx's windows, each status's
    /// outcome, a body that cannot be read or parsed, or no reply at all.
    #[test]
    fn a_reply_is_read_into_the_fetch_outcome() {
        assert_eq!(
            read_reply(Ok(test_response(200, &[], FIVE_HOUR_BODY))),
            FetchResult::Ok(five_hour(40))
        );
        assert_eq!(
            read_reply(Ok(test_response(200, &[], "{}"))),
            FetchResult::Unavailable,
            "a 2xx without a window"
        );
        assert_eq!(
            read_reply(Ok(test_response(401, &[], FIVE_HOUR_BODY))),
            FetchResult::Unauthenticated
        );
        assert_eq!(
            read_reply(Ok(test_response(429, &[("Retry-After", "30")], "slow"))),
            FetchResult::RateLimited {
                retry_after: Some(30)
            }
        );
        assert_eq!(
            read_reply(Ok(test_response(429, &[], "slow"))),
            FetchResult::RateLimited { retry_after: None }
        );
        // One resource, so a 403 and a 404 are as transient as a 503: none of
        // their bodies is read as usage.
        for status in [403, 404, 503] {
            assert_eq!(
                read_reply(Ok(test_response(status, &[], FIVE_HOUR_BODY))),
                FetchResult::Transient,
                "{status}"
            );
        }
        assert_eq!(
            read_reply(Err(ureq::Error::HostNotFound)),
            FetchResult::Transient
        );
    }

    #[test]
    fn a_body_cut_short_is_unavailable() {
        struct Stalled;
        impl std::io::Read for Stalled {
            fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
                Err(std::io::Error::from(std::io::ErrorKind::TimedOut))
            }
        }
        let cut_short = ureq::http::Response::builder()
            .status(200)
            .body(ureq::Body::builder().reader(Stalled))
            .unwrap();
        assert_eq!(read_reply(Ok(cut_short)), FetchResult::Unavailable);
    }

    // ---- one pass of the poll loop ----

    /// A poller's world: its settings file, the watcher whose events it
    /// emits, the handle it writes, and what it remembers between passes.
    struct Poller {
        _cfg: tempfile::TempDir,
        settings: SettingsStore,
        watcher: WatcherManager,
        events: tokio::sync::broadcast::Receiver<CacheEvent>,
        handle: QuotaHandle,
        schedule: Schedule,
        start: Instant,
    }

    impl Poller {
        /// Enabled, with the default refresh interval (60 s).
        fn enabled() -> Self {
            Self::with_settings(r#"{"claudeQuotaEnabled": true}"#)
        }

        fn with_settings(json: &str) -> Self {
            let cfg = tempfile::tempdir().unwrap();
            let path = cfg.path().join("settings.json");
            std::fs::write(&path, json).unwrap();
            let watcher = WatcherManager::new(Duration::from_millis(50));
            Self {
                settings: SettingsStore::load(path),
                events: watcher.subscribe(),
                watcher,
                handle: QuotaHandle::new(),
                schedule: Schedule::default(),
                start: Instant::now(),
                _cfg: cfg,
            }
        }

        /// One pass, `secs` after the start, whose fetch — if the pass makes
        /// one — answers `result`. Returns whether it fetched.
        fn tick_at(&mut self, secs: u64, result: Option<FetchResult>) -> bool {
            let mut fetched = false;
            tick(
                &self.settings,
                &self.watcher,
                &self.handle,
                &mut self.schedule,
                self.start + Duration::from_secs(secs),
                || {
                    fetched = true;
                    result
                },
            );
            fetched
        }

        /// How many `QuotaUpdated` events were emitted since last asked; any
        /// other event fails the test.
        fn announced(&mut self) -> usize {
            let mut count = 0;
            while let Ok(event) = self.events.try_recv() {
                assert!(matches!(event, CacheEvent::QuotaUpdated), "{event:?}");
                count += 1;
            }
            count
        }
    }

    #[test]
    fn a_disabled_pass_fetches_nothing_and_announces_nothing() {
        let mut poller = Poller::with_settings("{}");
        assert!(!poller.tick_at(0, Some(FetchResult::Ok(five_hour(40)))));
        assert_eq!(poller.handle.get(), ClaudeQuotaState::disabled());
        assert_eq!(poller.announced(), 0);
    }

    #[test]
    fn each_fetch_outcome_becomes_its_snapshot_and_is_announced_once() {
        let unauthenticated = ClaudeQuotaState::status_only(QuotaStatus::Unauthenticated);
        let unavailable = ClaudeQuotaState::status_only(QuotaStatus::Unavailable);
        let stale = ClaudeQuotaState {
            stale: true,
            ..five_hour(40)
        };
        // Each pass is a refresh interval after the last, so each fetches.
        let steps = [
            // No usable token.
            (None, unauthenticated.clone(), 1),
            (Some(FetchResult::Ok(five_hour(40))), five_hour(40), 1),
            // The same snapshot again is no news.
            (Some(FetchResult::Ok(five_hour(40))), five_hour(40), 0),
            // A transient failure keeps the windows, marked stale.
            (Some(FetchResult::Transient), stale.clone(), 1),
            (Some(FetchResult::Transient), stale, 0),
            (Some(FetchResult::Unauthenticated), unauthenticated, 1),
            // With no windows to keep, a transient failure is unavailable.
            (Some(FetchResult::Transient), unavailable.clone(), 1),
            (Some(FetchResult::Ok(five_hour(41))), five_hour(41), 1),
            (Some(FetchResult::Unavailable), unavailable, 1),
        ];
        let mut poller = Poller::enabled();
        for (step, (result, snapshot, announced)) in steps.into_iter().enumerate() {
            assert!(poller.tick_at(step as u64 * 60, result), "step {step}");
            assert_eq!(poller.handle.get(), snapshot, "step {step}");
            assert_eq!(poller.announced(), announced, "step {step}");
        }
    }

    #[test]
    fn a_refresh_is_due_once_the_interval_has_elapsed() {
        let mut poller = Poller::enabled();
        assert!(poller.tick_at(0, Some(FetchResult::Ok(five_hour(40)))));
        assert!(!poller.tick_at(59, Some(FetchResult::Ok(five_hour(50)))));
        assert_eq!(
            poller.handle.get(),
            five_hour(40),
            "not fetched, not changed"
        );
        assert!(poller.tick_at(60, Some(FetchResult::Ok(five_hour(50)))));
        assert_eq!(poller.handle.get(), five_hour(50));
        // The interval runs from the last fetch, not from the first.
        assert!(!poller.tick_at(119, None));
        assert!(poller.tick_at(120, None));
    }

    #[test]
    fn the_refresh_interval_is_the_setting_floored_at_thirty_seconds() {
        let mut slow =
            Poller::with_settings(r#"{"claudeQuotaEnabled": true, "claudeQuotaRefreshSecs": 120}"#);
        assert!(slow.tick_at(0, None));
        assert!(!slow.tick_at(119, None));
        assert!(slow.tick_at(120, None));

        let mut hammering =
            Poller::with_settings(r#"{"claudeQuotaEnabled": true, "claudeQuotaRefreshSecs": 0}"#);
        assert!(hammering.tick_at(0, None));
        assert!(!hammering.tick_at(29, None));
        assert!(hammering.tick_at(30, None));
    }

    #[test]
    fn a_rate_limit_holds_the_next_fetch_for_the_hinted_delay() {
        let mut poller = Poller::enabled();
        assert!(poller.tick_at(0, Some(FetchResult::Ok(five_hour(40)))));
        assert_eq!(poller.announced(), 1);
        let limited = || {
            Some(FetchResult::RateLimited {
                retry_after: Some(100),
            })
        };
        assert!(poller.tick_at(60, limited()));
        // The last snapshot stays up, marked stale.
        assert_eq!(
            poller.handle.get(),
            ClaudeQuotaState {
                stale: true,
                ..five_hour(40)
            }
        );
        assert_eq!(poller.announced(), 1);
        // Due again at 120, but held until 160.
        assert!(!poller.tick_at(120, limited()));
        assert!(!poller.tick_at(159, limited()));
        assert!(poller.tick_at(160, Some(FetchResult::Ok(five_hour(45)))));
        assert_eq!(poller.handle.get(), five_hour(45));
    }

    #[test]
    fn a_rate_limit_without_a_hint_holds_for_five_minutes() {
        let mut poller = Poller::enabled();
        assert!(poller.tick_at(0, Some(FetchResult::RateLimited { retry_after: None })));
        assert_eq!(
            poller.handle.get(),
            ClaudeQuotaState::status_only(QuotaStatus::Unavailable)
        );
        assert!(!poller.tick_at(299, None));
        assert!(poller.tick_at(300, None));
    }

    #[test]
    fn disabling_collapses_the_snapshot_once_and_forgets_the_schedule() {
        let mut poller = Poller::enabled();
        assert!(poller.tick_at(
            0,
            Some(FetchResult::RateLimited {
                retry_after: Some(1_000)
            })
        ));
        assert_eq!(poller.announced(), 1);

        poller.settings.set_claude_quota_enabled(false).unwrap();
        assert!(!poller.tick_at(2, None));
        assert_eq!(poller.handle.get(), ClaudeQuotaState::disabled());
        assert_eq!(poller.announced(), 1, "announced, so the gauge hides");
        assert!(!poller.tick_at(4, None));
        assert_eq!(poller.announced(), 0, "and only once");

        // Switched back on: neither the interval since the last fetch nor
        // the backoff it earned holds the first fetch back.
        poller.settings.set_claude_quota_enabled(true).unwrap();
        assert!(poller.tick_at(6, Some(FetchResult::Ok(five_hour(40)))));
        assert_eq!(poller.handle.get(), five_hour(40));
        assert_eq!(poller.announced(), 1);
    }

    #[test]
    fn a_new_handle_starts_disabled() {
        assert_eq!(QuotaHandle::new().get(), ClaudeQuotaState::disabled());
        assert_eq!(QuotaHandle::default().get(), ClaudeQuotaState::disabled());
    }
}
