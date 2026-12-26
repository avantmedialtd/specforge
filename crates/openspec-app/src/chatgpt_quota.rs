//! Opt-in ChatGPT (Codex CLI) usage-quota tracking.
//!
//! A deliberate structural twin of `crate::quota` (the Claude Code poller) —
//! see `design.md`'s Decision 1 for why this isn't a shared provider
//! abstraction: the two providers differ in credential resolution (a JSON
//! file plus optional Keychain vs. a JWT-only file), expiry semantics
//! (`expiresAt` millis vs. a JWT `exp` claim), payload shape
//! (`five_hour`/`seven_day` vs. `rate_limit.primary_window`/
//! `secondary_window`), and headers — leaving only the ~50-line poll loop
//! genuinely shared.
//!
//! Resolves the Codex CLI's local OAuth token (read-only, from
//! `$CODEX_HOME/auth.json`), queries ChatGPT's usage endpoint, and exposes
//! the primary (5-hour) and secondary (weekly) window utilization for both
//! frontends to render as a status-line gauge.
//!
//! Everything here is gated behind the `chatgpt_quota_enabled` setting — with
//! the feature off, no file is read and no request is made. The token is only
//! ever sent to the official endpoint and is never written to logs, and is
//! accessed strictly read-only (never refreshed or rewritten — SpecForge can
//! never log the user out of Codex).
//!
//! The poll loop runs on a plain `std::thread` (like `quota::spawn_poller`)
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

use crate::quota::QuotaStatus;
use crate::settings::SettingsStore;
use crate::usage_http::{self, Auth, Verdict};

/// The usage endpoint the Codex CLI's own `/status` screen queries — internal
/// and undocumented, so responses are parsed defensively.
const USAGE_URL: &str = "https://chatgpt.com/backend-api/wham/usage";
/// Identifies SpecForge to the (Cloudflare-fronted) endpoint; an unlabelled
/// client is more likely to be challenged (design.md, Risks).
const USER_AGENT: &str = concat!("SpecForge/", env!("CARGO_PKG_VERSION"));
/// The claim under which OpenAI's tokens keep what they say about the ChatGPT
/// account — the account id among it.
const AUTH_CLAIM: &str = "https://api.openai.com/auth";
/// Poller wake cadence: how often the loop re-checks the enabled flag and
/// whether a refresh is due. Independent of the (longer) refresh interval —
/// see `quota.rs`'s identical constant.
const TICK: Duration = Duration::from_secs(2);
/// Floor for the configurable refresh interval, so a tiny/zero setting can't
/// hammer the endpoint.
const MIN_REFRESH_SECS: u64 = 30;
/// Fallback backoff when a 429 carries no `Retry-After`.
const DEFAULT_BACKOFF_SECS: u64 = 300;

/// One usage window: integer utilization percent, an optional reset instant
/// (Unix epoch seconds), and the server-reported window length in seconds
/// (`limit_window_seconds`) — unlike Claude's fixed 5h/7d windows, ChatGPT's
/// response states each window's actual length, so frontends derive the time
/// axis from `window_secs` instead of a hardcoded duration (falling back to
/// 5h/7d only when the server omits it).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatGptQuotaWindow {
    /// Utilization, clamped to `0..=100`.
    pub utilization: u8,
    /// When the window resets, as Unix epoch seconds (`None` if unknown).
    pub resets_at_unix: Option<u64>,
    /// The window's length in seconds, from `limit_window_seconds`. `None`
    /// when the response omits it.
    pub window_secs: Option<u64>,
}

/// The quota snapshot both frontends render. `stale` marks a cached snapshot
/// served after a transient failure, so the gauge can de-emphasize it.
/// Reuses [`QuotaStatus`] from `crate::quota` — one status enum for both
/// providers (design.md, Decision 1), so no `openspec-core` changes are
/// needed to add this second gauge.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatGptQuotaState {
    pub status: QuotaStatus,
    pub stale: bool,
    pub primary: Option<ChatGptQuotaWindow>,
    pub secondary: Option<ChatGptQuotaWindow>,
}

impl ChatGptQuotaState {
    /// The initial / disabled snapshot: nothing to show.
    pub fn disabled() -> Self {
        Self {
            status: QuotaStatus::Disabled,
            stale: false,
            primary: None,
            secondary: None,
        }
    }

    /// A snapshot carrying only a status (no windows).
    fn status_only(status: QuotaStatus) -> Self {
        Self {
            status,
            stale: false,
            primary: None,
            secondary: None,
        }
    }
}

/// Cheaply-cloneable handle to the latest ChatGPT quota snapshot, shared
/// between the poller (writer) and the frontends (readers). A twin of
/// `quota::QuotaHandle`.
#[derive(Clone)]
pub struct ChatGptQuotaHandle(Arc<Mutex<ChatGptQuotaState>>);

impl ChatGptQuotaHandle {
    pub fn new() -> Self {
        Self(Arc::new(Mutex::new(ChatGptQuotaState::disabled())))
    }

    /// The current snapshot.
    pub fn get(&self) -> ChatGptQuotaState {
        self.0.lock().unwrap().clone()
    }

    fn set(&self, state: ChatGptQuotaState) {
        *self.0.lock().unwrap() = state;
    }
}

impl Default for ChatGptQuotaHandle {
    fn default() -> Self {
        Self::new()
    }
}

// ---- credential resolution (read-only) ----

// coverage:off — the real process environment and home directory: a test
// process has neither to script, and must never read the developer's own
// Codex login. Every decision they feed is made over injected values and
// tested there: `home_dir_from` (which directory), `credentials_in` (the file
// read) and `credentials_from_auth_json` (the parse, and the expiry against a
// given instant).

/// The Codex CLI's config home: honor `CODEX_HOME`, else `~/.codex`.
fn codex_home_dir() -> Option<PathBuf> {
    home_dir_from(std::env::var_os("CODEX_HOME"), dirs::home_dir())
}

/// Read `<codex home>/auth.json` read-only and resolve usable OAuth
/// credentials, as of now. Never writes to the file.
fn resolve_credentials() -> Option<Credentials> {
    credentials_in(&codex_home_dir()?, now_unix())
}

// coverage:on

/// The wall clock, as Unix epoch seconds (the unit of a JWT's `exp`).
fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// The Codex home for a `CODEX_HOME` value and a home directory: the
/// configured one when set and non-empty, else `<home>/.codex`.
fn home_dir_from(configured: Option<OsString>, home: Option<PathBuf>) -> Option<PathBuf> {
    match configured {
        Some(dir) if !dir.is_empty() => Some(PathBuf::from(dir)),
        _ => home.map(|h| h.join(".codex")),
    }
}

/// Resolved OAuth credentials: the bearer access token plus an optional
/// account id. The token value is never logged.
struct Credentials {
    access_token: String,
    account_id: Option<String>,
}

/// Read `<dir>/auth.json` read-only and resolve usable OAuth credentials as
/// of `now` (Unix epoch seconds). `None` when the file can't be read/parsed,
/// carries no OAuth tokens (an API-key-only login), or the access token is
/// expired. Never writes to the file — see [`credentials_from_auth_json`]
/// for the parse.
fn credentials_in(dir: &Path, now: u64) -> Option<Credentials> {
    let raw = std::fs::read_to_string(dir.join("auth.json")).ok()?;
    credentials_from_auth_json(&raw, now)
}

/// Parse `auth.json`'s contents into usable credentials — split out from
/// [`credentials_in`] so parsing is unit-testable without touching the
/// filesystem. The account id is resolved from the stored `tokens.account_id`
/// first, else the `chatgpt_account_id` claim inside `tokens.id_token` (see
/// [`chatgpt_account_id_claim`] for where in the token that claim sits);
/// absent either way, credentials are still usable (the header is simply
/// omitted from the request).
fn credentials_from_auth_json(raw: &str, now: u64) -> Option<Credentials> {
    let json: serde_json::Value = serde_json::from_str(raw).ok()?;
    let tokens = json.get("tokens")?;
    let access_token = tokens
        .get("access_token")
        .and_then(serde_json::Value::as_str)
        .filter(|s| !s.is_empty())?;
    if is_expired(access_token, now) {
        return None;
    }
    let account_id = tokens
        .get("account_id")
        .and_then(serde_json::Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or_else(|| {
            tokens
                .get("id_token")
                .and_then(serde_json::Value::as_str)
                .and_then(chatgpt_account_id_claim)
        });
    Some(Credentials {
        access_token: access_token.to_string(),
        account_id,
    })
}

/// Whether an access token's JWT `exp` claim (Unix epoch seconds) is at or
/// past `now`. A token whose payload can't be decoded, or that carries no `exp`
/// claim, is treated as *not* expired — mirroring `quota.rs`'s Claude check,
/// which only rejects an expiry it can positively confirm.
fn is_expired(token: &str, now: u64) -> bool {
    let Some(payload) = jwt_payload(token) else {
        return false;
    };
    let Some(exp) = payload.get("exp").and_then(serde_json::Value::as_u64) else {
        return false;
    };
    exp <= now
}

/// Extract the `chatgpt_account_id` claim from an id-token JWT. The Codex
/// CLI's tokens keep it inside the [`AUTH_CLAIM`] object; a claim at the top
/// level is accepted as a second source.
fn chatgpt_account_id_claim(id_token: &str) -> Option<String> {
    let payload = jwt_payload(id_token)?;
    let account_id = |claims: &serde_json::Value| {
        claims
            .get("chatgpt_account_id")
            .and_then(serde_json::Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    };
    payload
        .get(AUTH_CLAIM)
        .and_then(account_id)
        .or_else(|| account_id(&payload))
}

/// Decode a JWT's payload segment (the middle `.`-delimited part) as JSON,
/// without verifying the signature — we are the client reading our own
/// token, not a verifier. `None` for a malformed token.
fn jwt_payload(token: &str) -> Option<serde_json::Value> {
    let payload = token.split('.').nth(1)?;
    let bytes = base64_url_decode(payload)?;
    serde_json::from_slice(&bytes).ok()
}

/// Minimal base64url (RFC 4648 §5) decoder, tolerant of missing padding —
/// just enough to read a JWT segment locally. Hand-rolled rather than adding
/// a dependency for one decode (this change adds no new dependencies; see
/// design.md's Impact section).
fn base64_url_decode(input: &str) -> Option<Vec<u8>> {
    fn sextet(b: u8) -> Option<u8> {
        match b {
            b'A'..=b'Z' => Some(b - b'A'),
            b'a'..=b'z' => Some(b - b'a' + 26),
            b'0'..=b'9' => Some(b - b'0' + 52),
            b'-' => Some(62),
            b'_' => Some(63),
            _ => None,
        }
    }
    let clean: Vec<u8> = input.bytes().filter(|&b| b != b'=').collect();
    let mut out = Vec::with_capacity(clean.len() * 3 / 4 + 3);
    for chunk in clean.chunks(4) {
        if chunk.len() < 2 {
            return None; // malformed: a final group needs at least 2 chars
        }
        let mut sx = [0u8; 4];
        for (i, &b) in chunk.iter().enumerate() {
            sx[i] = sextet(b)?;
        }
        out.push((sx[0] << 2) | (sx[1] >> 4));
        if chunk.len() > 2 {
            out.push(((sx[1] & 0x0F) << 4) | (sx[2] >> 2));
        }
        if chunk.len() > 3 {
            out.push(((sx[2] & 0x03) << 6) | sx[3]);
        }
    }
    Some(out)
}

// ---- usage fetch + parse ----

/// Outcome of one usage fetch attempt.
#[derive(Debug, PartialEq)]
enum FetchResult {
    /// A fresh snapshot with at least one window.
    Ok(ChatGptQuotaState),
    /// The endpoint rejected the token (401).
    Unauthenticated,
    /// 2xx but the body couldn't be parsed into any window.
    Unavailable,
    /// Rate-limited (429); back off for the hinted (or default) delay.
    RateLimited { retry_after: Option<u64> },
    /// Transient transport error (offline, timeout) — keep the last snapshot.
    Transient,
}

/// The usage request, not yet sent: the bearer token, and `account_id` as
/// `ChatGPT-Account-Id` only when resolved — the Codex CLI itself omits the
/// header rather than failing when it's absent (design.md, Decision 4).
fn request(access_token: &str, account_id: Option<&str>) -> RequestBuilder<WithoutBody> {
    let req = usage_http::get(USAGE_URL, Auth::Bearer(access_token))
        .header("User-Agent", USER_AGENT)
        .header("Content-Type", "application/json");
    match account_id {
        Some(id) => req.header("ChatGPT-Account-Id", id),
        None => req,
    }
}

// coverage:off — the one real HTTPS request, to the compile-time constant
// `USAGE_URL` (fixed so the token can reach only chatgpt.com), so no test can
// point it at a loopback server. What it sends is built by `request` and what
// comes back is read by `read_reply`, each tested without a network.

/// Fetch usage with the resolved credentials and map the response to a
/// [`FetchResult`].
fn send(credentials: &Credentials) -> FetchResult {
    read_reply(request(&credentials.access_token, credentials.account_id.as_deref()).call())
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
        // As in `quota.rs`: one resource, so 403 and 404 are just transient.
        Verdict::Forbidden | Verdict::NotFound | Verdict::Transient => FetchResult::Transient,
    }
}

/// Parse the (undocumented) usage response into windows, tolerant of missing
/// fields. Returns `None` when neither `rate_limit.primary_window` nor
/// `secondary_window` is present (→ `Unavailable`).
fn parse_usage(body: &str) -> Option<ChatGptQuotaState> {
    let json: serde_json::Value = serde_json::from_str(body).ok()?;
    let rate_limit = json.get("rate_limit");
    let primary = rate_limit.and_then(|rl| parse_window(rl.get("primary_window")));
    let secondary = rate_limit.and_then(|rl| parse_window(rl.get("secondary_window")));
    if primary.is_none() && secondary.is_none() {
        return None;
    }
    Some(ChatGptQuotaState {
        status: QuotaStatus::Ok,
        stale: false,
        primary,
        secondary,
    })
}

/// One window object: `{ "used_percent": <0..100>, "reset_at": <unix-secs>,
/// "limit_window_seconds": <secs> }`.
fn parse_window(v: Option<&serde_json::Value>) -> Option<ChatGptQuotaWindow> {
    let obj = v?;
    let util = obj.get("used_percent")?.as_f64()?;
    let utilization = util.round().clamp(0.0, 100.0) as u8;
    let resets_at_unix = obj.get("reset_at").and_then(serde_json::Value::as_u64);
    let window_secs = obj
        .get("limit_window_seconds")
        .and_then(serde_json::Value::as_u64);
    Some(ChatGptQuotaWindow {
        utilization,
        resets_at_unix,
        window_secs,
    })
}

// ---- poll loop ----

/// Derive the next snapshot when a previous fetch failed transiently: keep an
/// existing `Ok` snapshot but mark it stale; otherwise show `Unavailable`.
fn degrade_to_stale(prev: &ChatGptQuotaState) -> ChatGptQuotaState {
    if prev.status == QuotaStatus::Ok {
        ChatGptQuotaState {
            stale: true,
            ..prev.clone()
        }
    } else {
        ChatGptQuotaState::status_only(QuotaStatus::Unavailable)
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

/// One pass of the poll loop at `now`. Honors the enabled flag and the
/// refresh interval, caches the latest snapshot, and emits the existing
/// `CacheEvent::QuotaUpdated` whenever the snapshot changes — the same event
/// the Claude poller emits (design.md, Decision 2); every consumer re-reads
/// the snapshot it cares about, so a spurious cross-provider re-read is
/// harmless. `fetch` resolves the credentials and asks the endpoint — `None`
/// when no usable credentials were found — and is never called while
/// disabled, before a refresh is due, or inside a backoff.
fn tick(
    settings: &SettingsStore,
    watcher: &WatcherManager,
    handle: &ChatGptQuotaHandle,
    schedule: &mut Schedule,
    now: Instant,
    fetch: impl FnOnce() -> Option<FetchResult>,
) {
    if !settings.chatgpt_quota_enabled() {
        // Idle: collapse to Disabled once (announcing so the gauge hides),
        // then keep sleeping without ever touching the network.
        if handle.get().status != QuotaStatus::Disabled {
            handle.set(ChatGptQuotaState::disabled());
            watcher.emit(CacheEvent::QuotaUpdated);
        }
        *schedule = Schedule::default();
        return;
    }

    let refresh = Duration::from_secs(settings.chatgpt_quota_refresh_secs().max(MIN_REFRESH_SECS));
    let due = schedule
        .last_poll
        .is_none_or(|t| now.duration_since(t) >= refresh);
    let backed_off = schedule.backoff_until.is_some_and(|t| now < t);

    if due && !backed_off {
        let prev = handle.get();
        let next = match fetch() {
            None => ChatGptQuotaState::status_only(QuotaStatus::Unauthenticated),
            Some(FetchResult::Ok(state)) => state,
            Some(FetchResult::Unauthenticated) => {
                ChatGptQuotaState::status_only(QuotaStatus::Unauthenticated)
            }
            Some(FetchResult::Unavailable) => {
                ChatGptQuotaState::status_only(QuotaStatus::Unavailable)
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
// passes, and resolves the real credentials and sends the real request;
// spawning it starts that thread. Each pass is `tick`, tested over an
// injected instant and fetch.

/// Run the quota poll loop on the calling thread: one [`tick`] every
/// [`TICK`]. Never issues a request while disabled.
fn run_poller(settings: Arc<SettingsStore>, watcher: WatcherManager, handle: ChatGptQuotaHandle) {
    let mut schedule = Schedule::default();
    loop {
        tick(
            &settings,
            &watcher,
            &handle,
            &mut schedule,
            Instant::now(),
            || resolve_credentials().map(|credentials| send(&credentials)),
        );
        std::thread::sleep(TICK);
    }
}

/// Spawn the ChatGPT quota poll loop on a background thread (mirroring
/// `quota::spawn_poller`). The thread lives for the process; while the
/// feature is disabled it only re-checks the flag and never reaches the
/// network.
pub fn spawn_poller(
    settings: Arc<SettingsStore>,
    watcher: WatcherManager,
    handle: ChatGptQuotaHandle,
) {
    std::thread::spawn(move || run_poller(settings, watcher, handle));
}

// coverage:on

#[cfg(test)]
mod tests {
    use super::*;
    use crate::usage_http::test_response;

    /// The instant the credential tests read an expiry against, as Unix epoch
    /// seconds.
    const NOW: u64 = 1_800_000_000;

    // ---- base64url / JWT test helpers ----

    fn base64_url_encode(bytes: &[u8]) -> String {
        const ALPHABET: &[u8; 64] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
        let mut out = String::new();
        for chunk in bytes.chunks(3) {
            let b0 = chunk[0];
            let b1 = chunk.get(1).copied();
            let b2 = chunk.get(2).copied();
            out.push(ALPHABET[(b0 >> 2) as usize] as char);
            let c1 = ((b0 & 0x03) << 4) | (b1.unwrap_or(0) >> 4);
            out.push(ALPHABET[c1 as usize] as char);
            if let Some(byte1) = b1 {
                let c2 = ((byte1 & 0x0F) << 2) | (b2.unwrap_or(0) >> 6);
                out.push(ALPHABET[c2 as usize] as char);
            }
            if let Some(byte2) = b2 {
                out.push(ALPHABET[(byte2 & 0x3F) as usize] as char);
            }
        }
        out
    }

    /// A syntactically-valid JWT (`header.payload.signature`) carrying an
    /// arbitrary payload — the header and signature are never decoded by this
    /// module, so their content doesn't matter.
    fn make_jwt(payload_json: &str) -> String {
        format!("h.{}.s", base64_url_encode(payload_json.as_bytes()))
    }

    #[test]
    fn base64_url_round_trips() {
        // "{}" is a known short encoding, computed by hand: 2 bytes → 3
        // chars, no padding.
        assert_eq!(base64_url_encode(b"{}"), "e30");
        assert_eq!(base64_url_decode("e30").unwrap(), b"{}");
        // Round trip a longer, non-boundary-aligned payload too.
        let payload = br#"{"exp":123,"chatgpt_account_id":"acct-1"}"#;
        let encoded = base64_url_encode(payload);
        assert_eq!(base64_url_decode(&encoded).unwrap(), payload);
    }

    #[test]
    fn parses_both_windows() {
        let body = r#"{
            "rate_limit": {
                "primary_window": {"used_percent": 62.4, "reset_at": 2000000000, "limit_window_seconds": 18000},
                "secondary_window": {"used_percent": 18, "reset_at": 2000600000, "limit_window_seconds": 604800}
            }
        }"#;
        let state = parse_usage(body).expect("should parse");
        assert_eq!(state.status, QuotaStatus::Ok);
        assert!(!state.stale);
        let primary = state.primary.expect("primary window");
        assert_eq!(primary.utilization, 62); // rounded from 62.4
        assert_eq!(primary.resets_at_unix, Some(2_000_000_000));
        assert_eq!(primary.window_secs, Some(18_000));
        let secondary = state.secondary.expect("secondary window");
        assert_eq!(secondary.utilization, 18);
        assert_eq!(secondary.window_secs, Some(604_800));
    }

    #[test]
    fn tolerates_a_missing_secondary_window() {
        let body = r#"{"rate_limit": {"primary_window": {"used_percent": 100}}}"#;
        let state = parse_usage(body).expect("should parse with one window");
        assert_eq!(state.primary.expect("primary").utilization, 100);
        assert!(state.secondary.is_none());
    }

    #[test]
    fn unparseable_or_empty_response_is_unavailable() {
        assert!(parse_usage("not json").is_none());
        assert!(parse_usage("{}").is_none());
        assert!(parse_usage(r#"{"rate_limit": {}}"#).is_none());
        assert!(parse_usage(r#"{"plan_type": "plus"}"#).is_none());
    }

    #[test]
    fn clamps_out_of_range_utilization() {
        let body = r#"{"rate_limit": {
            "primary_window": {"used_percent": 250},
            "secondary_window": {"used_percent": -10}
        }}"#;
        let state = parse_usage(body).expect("should parse");
        assert_eq!(state.primary.unwrap().utilization, 100);
        assert_eq!(state.secondary.unwrap().utilization, 0);
    }

    #[test]
    fn missing_limit_window_seconds_yields_none() {
        let body = r#"{"rate_limit": {"primary_window": {"used_percent": 5, "reset_at": 100}}}"#;
        let state = parse_usage(body).expect("should parse");
        let primary = state.primary.expect("primary");
        assert_eq!(primary.resets_at_unix, Some(100));
        assert_eq!(primary.window_secs, None);
    }

    #[test]
    fn expired_access_token_is_rejected() {
        assert!(is_expired(&make_jwt(r#"{"exp": 1}"#), NOW));
    }

    #[test]
    fn unexpired_access_token_is_accepted() {
        assert!(!is_expired(&make_jwt(r#"{"exp": 9999999999}"#), NOW));
    }

    #[test]
    fn token_without_exp_claim_is_not_rejected() {
        assert!(!is_expired(&make_jwt(r#"{"sub": "abc"}"#), NOW));
    }

    #[test]
    fn malformed_token_is_not_rejected() {
        assert!(!is_expired("not-a-jwt", NOW));
    }

    #[test]
    fn api_key_only_auth_file_has_no_credentials() {
        let raw = r#"{"OPENAI_API_KEY": "sk-live-abc"}"#;
        assert!(credentials_from_auth_json(raw, NOW).is_none());
    }

    #[test]
    fn unreadable_auth_file_has_no_credentials() {
        assert!(credentials_from_auth_json("not json", NOW).is_none());
        assert!(credentials_from_auth_json("{}", NOW).is_none());
    }

    #[test]
    fn expired_token_in_auth_file_has_no_credentials() {
        let expired = make_jwt(r#"{"exp": 1}"#);
        let raw = format!(r#"{{"tokens": {{"access_token": "{expired}"}}}}"#);
        assert!(credentials_from_auth_json(&raw, NOW).is_none());
    }

    #[test]
    fn missing_account_id_still_yields_usable_credentials() {
        let token = make_jwt(r#"{"exp": 9999999999}"#);
        let raw = format!(r#"{{"tokens": {{"access_token": "{token}"}}}}"#);
        let creds = credentials_from_auth_json(&raw, NOW).expect("token alone is usable");
        assert_eq!(creds.access_token, token);
        assert!(creds.account_id.is_none());
    }

    #[test]
    fn stored_account_id_is_preferred_over_the_jwt_claim() {
        let token = make_jwt(r#"{"exp": 9999999999}"#);
        let id_token = make_jwt(r#"{"chatgpt_account_id": "from-claim"}"#);
        let raw = format!(
            r#"{{"tokens": {{"access_token": "{token}", "account_id": "from-store", "id_token": "{id_token}"}}}}"#
        );
        let creds = credentials_from_auth_json(&raw, NOW).expect("should resolve");
        assert_eq!(creds.account_id.as_deref(), Some("from-store"));
    }

    /// The account id `auth.json` resolves to when it stores none and its
    /// id token carries `id_token_payload`.
    fn account_id_from_id_token(id_token_payload: &str) -> Option<String> {
        let token = make_jwt(r#"{"exp": 9999999999}"#);
        let id_token = make_jwt(id_token_payload);
        let raw =
            format!(r#"{{"tokens": {{"access_token": "{token}", "id_token": "{id_token}"}}}}"#);
        credentials_from_auth_json(&raw, NOW)
            .expect("should resolve")
            .account_id
    }

    #[test]
    fn falls_back_to_the_id_token_claim_when_account_id_is_absent() {
        // Where the Codex CLI's own id tokens keep the claim: inside the
        // `https://api.openai.com/auth` object, beside the plan type.
        assert_eq!(
            account_id_from_id_token(
                r#"{"https://api.openai.com/auth": {"chatgpt_account_id": "from-claim", "chatgpt_plan_type": "plus"}}"#
            )
            .as_deref(),
            Some("from-claim")
        );
    }

    #[test]
    fn a_top_level_id_token_claim_is_a_second_source() {
        assert_eq!(
            account_id_from_id_token(r#"{"chatgpt_account_id": "at-the-top"}"#).as_deref(),
            Some("at-the-top")
        );
        // The auth object's claim wins when both are present...
        assert_eq!(
            account_id_from_id_token(
                r#"{"chatgpt_account_id": "at-the-top", "https://api.openai.com/auth": {"chatgpt_account_id": "in-auth"}}"#
            )
            .as_deref(),
            Some("in-auth")
        );
        // ...and an auth object that names no account, or an empty one, or
        // is no object at all, leaves the top-level claim to answer.
        for auth in [
            r#"{"chatgpt_plan_type": "plus"}"#,
            r#"{"chatgpt_account_id": ""}"#,
            r#""not-an-object""#,
        ] {
            assert_eq!(
                account_id_from_id_token(&format!(
                    r#"{{"chatgpt_account_id": "at-the-top", "https://api.openai.com/auth": {auth}}}"#
                ))
                .as_deref(),
                Some("at-the-top"),
                "auth claim: {auth}"
            );
        }
    }

    #[test]
    fn an_id_token_without_the_claim_names_no_account() {
        assert_eq!(account_id_from_id_token(r#"{"email": "a@b.c"}"#), None);
        assert_eq!(
            account_id_from_id_token(
                r#"{"https://api.openai.com/auth": {"chatgpt_account_id": ""}}"#
            ),
            None
        );
    }

    #[test]
    fn stale_keeps_ok_windows_but_flags_it() {
        let ok = ChatGptQuotaState {
            status: QuotaStatus::Ok,
            stale: false,
            primary: Some(ChatGptQuotaWindow {
                utilization: 40,
                resets_at_unix: Some(100),
                window_secs: Some(18_000),
            }),
            secondary: None,
        };
        let staled = degrade_to_stale(&ok);
        assert_eq!(staled.status, QuotaStatus::Ok);
        assert!(staled.stale);
        assert_eq!(staled.primary.unwrap().utilization, 40);

        let disabled = ChatGptQuotaState::disabled();
        assert_eq!(degrade_to_stale(&disabled).status, QuotaStatus::Unavailable);
    }

    // ---- base64url edges ----

    #[test]
    fn base64_url_decodes_its_two_url_safe_characters() {
        // `-` is 62 and `_` is 63: 111110 111111 111110 111111.
        assert_eq!(
            base64_url_decode("-_-_").unwrap(),
            [0b1111_1011, 0b1111_1111, 0b1011_1111]
        );
    }

    #[test]
    fn base64_url_rejects_other_alphabets_and_a_dangling_character() {
        // The standard alphabet's `+` and `/` are not base64url.
        assert_eq!(base64_url_decode("e3+0"), None);
        assert_eq!(base64_url_decode("e3/0"), None);
        // One character carries six bits, less than a byte.
        assert_eq!(base64_url_decode("e"), None);
        assert_eq!(base64_url_decode("e30ee"), None);
        // Padding is tolerated, present or not.
        assert_eq!(base64_url_decode("e30=").unwrap(), b"{}");
        assert_eq!(base64_url_decode("").unwrap(), b"");
    }

    // ---- credential resolution ----

    #[test]
    fn a_token_expires_at_its_instant_and_not_a_second_before() {
        let expiring = |at: u64| make_jwt(&format!(r#"{{"exp": {at}}}"#));
        assert!(!is_expired(&expiring(NOW + 1), NOW));
        assert!(is_expired(&expiring(NOW), NOW));
        assert!(is_expired(&expiring(NOW - 1), NOW));
    }

    #[test]
    fn the_codex_home_is_the_configured_one_else_dot_codex_under_home() {
        let home = || Some(PathBuf::from("/home/ada"));
        assert_eq!(
            home_dir_from(Some(OsString::from("/custom")), home()),
            Some(PathBuf::from("/custom"))
        );
        // An empty value is no value.
        assert_eq!(
            home_dir_from(Some(OsString::new()), home()),
            Some(PathBuf::from("/home/ada/.codex"))
        );
        assert_eq!(
            home_dir_from(None, home()),
            Some(PathBuf::from("/home/ada/.codex"))
        );
        // A configured directory needs no home; without either there is none.
        assert_eq!(
            home_dir_from(Some(OsString::from("/custom")), None),
            Some(PathBuf::from("/custom"))
        );
        assert_eq!(home_dir_from(None, None), None);
    }

    #[test]
    fn credentials_are_read_from_auth_json_in_the_codex_home() {
        let dir = tempfile::tempdir().unwrap();
        assert!(credentials_in(dir.path(), NOW).is_none(), "no file yet");
        let token = make_jwt(&format!(r#"{{"exp": {}}}"#, NOW + 1));
        std::fs::write(
            dir.path().join("auth.json"),
            format!(r#"{{"tokens": {{"access_token": "{token}", "account_id": "acct-1"}}}}"#),
        )
        .unwrap();
        let credentials = credentials_in(dir.path(), NOW).expect("a usable login");
        assert_eq!(credentials.access_token, token);
        assert_eq!(credentials.account_id.as_deref(), Some("acct-1"));
        // The expiry is read against the given instant.
        assert!(credentials_in(dir.path(), NOW + 1).is_none(), "expired");
    }

    #[test]
    fn an_empty_access_token_or_account_id_counts_as_absent() {
        assert!(credentials_from_auth_json(r#"{"tokens": {"access_token": ""}}"#, NOW).is_none());
        let id_token = make_jwt(r#"{"chatgpt_account_id": "from-claim"}"#);
        let raw = format!(
            r#"{{"tokens": {{"access_token": "tok", "account_id": "", "id_token": "{id_token}"}}}}"#
        );
        let credentials = credentials_from_auth_json(&raw, NOW).expect("should resolve");
        assert_eq!(credentials.account_id.as_deref(), Some("from-claim"));
        // An empty claim names no account either.
        let empty_claim = make_jwt(r#"{"chatgpt_account_id": ""}"#);
        let raw =
            format!(r#"{{"tokens": {{"access_token": "tok", "id_token": "{empty_claim}"}}}}"#);
        let credentials = credentials_from_auth_json(&raw, NOW).expect("should resolve");
        assert_eq!(credentials.account_id, None);
    }

    /// The live clock is the wall clock, in Unix epoch seconds: the unit a
    /// JWT's `exp` is written in.
    #[test]
    fn the_live_clock_reads_unix_epoch_seconds() {
        let epoch_secs = || {
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_secs()
        };
        let before = epoch_secs();
        let now = now_unix();
        let after = epoch_secs();
        assert!(
            (before..=after).contains(&now),
            "{now} is not between {before} and {after}"
        );
    }

    // ---- the request and its reply ----

    /// The token travels in the `Authorization` header alone, to the official
    /// endpoint alone, labelled as SpecForge; the account header is sent only
    /// when an account was resolved.
    #[test]
    fn the_request_is_a_bearer_get_of_the_usage_endpoint() {
        let with_account = request("tok-123", Some("acct-1"));
        assert_eq!(with_account.method_ref(), Some(&ureq::http::Method::GET));
        assert_eq!(
            with_account.uri_ref().map(ToString::to_string).as_deref(),
            Some("https://chatgpt.com/backend-api/wham/usage")
        );
        let headers = with_account.headers_ref().expect("a well-formed request");
        let header = |name: &str| headers.get(name).and_then(|v| v.to_str().ok());
        assert_eq!(header("Authorization"), Some("Bearer tok-123"));
        assert_eq!(
            header("User-Agent"),
            Some(concat!("SpecForge/", env!("CARGO_PKG_VERSION")))
        );
        assert_eq!(header("Content-Type"), Some("application/json"));
        assert_eq!(header("ChatGPT-Account-Id"), Some("acct-1"));

        let without_account = request("tok-123", None);
        let headers = without_account
            .headers_ref()
            .expect("a well-formed request");
        assert_eq!(
            headers.get("Authorization").and_then(|v| v.to_str().ok()),
            Some("Bearer tok-123")
        );
        assert!(headers.get("ChatGPT-Account-Id").is_none());
    }

    const PRIMARY_BODY: &str = r#"{"rate_limit": {"primary_window": {"used_percent": 40}}}"#;

    fn primary(utilization: u8) -> ChatGptQuotaState {
        ChatGptQuotaState {
            status: QuotaStatus::Ok,
            stale: false,
            primary: Some(ChatGptQuotaWindow {
                utilization,
                resets_at_unix: None,
                window_secs: None,
            }),
            secondary: None,
        }
    }

    /// `send`'s reading of what came back: a 2xx's windows, each status's
    /// outcome, a body that cannot be read or parsed, or no reply at all.
    #[test]
    fn a_reply_is_read_into_the_fetch_outcome() {
        assert_eq!(
            read_reply(Ok(test_response(200, &[], PRIMARY_BODY))),
            FetchResult::Ok(primary(40))
        );
        assert_eq!(
            read_reply(Ok(test_response(200, &[], "{}"))),
            FetchResult::Unavailable,
            "a 2xx without a window"
        );
        assert_eq!(
            read_reply(Ok(test_response(401, &[], PRIMARY_BODY))),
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
                read_reply(Ok(test_response(status, &[], PRIMARY_BODY))),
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
        handle: ChatGptQuotaHandle,
        schedule: Schedule,
        start: Instant,
    }

    impl Poller {
        /// Enabled, with the default refresh interval (60 s).
        fn enabled() -> Self {
            Self::with_settings(r#"{"chatgptQuotaEnabled": true}"#)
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
                handle: ChatGptQuotaHandle::new(),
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
        assert!(!poller.tick_at(0, Some(FetchResult::Ok(primary(40)))));
        assert_eq!(poller.handle.get(), ChatGptQuotaState::disabled());
        assert_eq!(poller.announced(), 0);
    }

    #[test]
    fn each_fetch_outcome_becomes_its_snapshot_and_is_announced_once() {
        let unauthenticated = ChatGptQuotaState::status_only(QuotaStatus::Unauthenticated);
        let unavailable = ChatGptQuotaState::status_only(QuotaStatus::Unavailable);
        let stale = ChatGptQuotaState {
            stale: true,
            ..primary(40)
        };
        // Each pass is a refresh interval after the last, so each fetches.
        let steps = [
            // No usable credentials.
            (None, unauthenticated.clone(), 1),
            (Some(FetchResult::Ok(primary(40))), primary(40), 1),
            // The same snapshot again is no news.
            (Some(FetchResult::Ok(primary(40))), primary(40), 0),
            // A transient failure keeps the windows, marked stale.
            (Some(FetchResult::Transient), stale.clone(), 1),
            (Some(FetchResult::Transient), stale, 0),
            (Some(FetchResult::Unauthenticated), unauthenticated, 1),
            // With no windows to keep, a transient failure is unavailable.
            (Some(FetchResult::Transient), unavailable.clone(), 1),
            (Some(FetchResult::Ok(primary(41))), primary(41), 1),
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
        assert!(poller.tick_at(0, Some(FetchResult::Ok(primary(40)))));
        assert!(!poller.tick_at(59, Some(FetchResult::Ok(primary(50)))));
        assert_eq!(poller.handle.get(), primary(40), "not fetched, not changed");
        assert!(poller.tick_at(60, Some(FetchResult::Ok(primary(50)))));
        assert_eq!(poller.handle.get(), primary(50));
        // The interval runs from the last fetch, not from the first.
        assert!(!poller.tick_at(119, None));
        assert!(poller.tick_at(120, None));
    }

    #[test]
    fn the_refresh_interval_is_the_setting_floored_at_thirty_seconds() {
        let mut slow = Poller::with_settings(
            r#"{"chatgptQuotaEnabled": true, "chatgptQuotaRefreshSecs": 120}"#,
        );
        assert!(slow.tick_at(0, None));
        assert!(!slow.tick_at(119, None));
        assert!(slow.tick_at(120, None));

        let mut hammering =
            Poller::with_settings(r#"{"chatgptQuotaEnabled": true, "chatgptQuotaRefreshSecs": 0}"#);
        assert!(hammering.tick_at(0, None));
        assert!(!hammering.tick_at(29, None));
        assert!(hammering.tick_at(30, None));
    }

    #[test]
    fn a_rate_limit_holds_the_next_fetch_for_the_hinted_delay() {
        let mut poller = Poller::enabled();
        assert!(poller.tick_at(0, Some(FetchResult::Ok(primary(40)))));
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
            ChatGptQuotaState {
                stale: true,
                ..primary(40)
            }
        );
        assert_eq!(poller.announced(), 1);
        // Due again at 120, but held until 160.
        assert!(!poller.tick_at(120, limited()));
        assert!(!poller.tick_at(159, limited()));
        assert!(poller.tick_at(160, Some(FetchResult::Ok(primary(45)))));
        assert_eq!(poller.handle.get(), primary(45));
    }

    #[test]
    fn a_rate_limit_without_a_hint_holds_for_five_minutes() {
        let mut poller = Poller::enabled();
        assert!(poller.tick_at(0, Some(FetchResult::RateLimited { retry_after: None })));
        assert_eq!(
            poller.handle.get(),
            ChatGptQuotaState::status_only(QuotaStatus::Unavailable)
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

        poller.settings.set_chatgpt_quota_enabled(false).unwrap();
        assert!(!poller.tick_at(2, None));
        assert_eq!(poller.handle.get(), ChatGptQuotaState::disabled());
        assert_eq!(poller.announced(), 1, "announced, so the gauge hides");
        assert!(!poller.tick_at(4, None));
        assert_eq!(poller.announced(), 0, "and only once");

        // Switched back on: neither the interval since the last fetch nor
        // the backoff it earned holds the first fetch back.
        poller.settings.set_chatgpt_quota_enabled(true).unwrap();
        assert!(poller.tick_at(6, Some(FetchResult::Ok(primary(40)))));
        assert_eq!(poller.handle.get(), primary(40));
        assert_eq!(poller.announced(), 1);
    }

    #[test]
    fn a_new_handle_starts_disabled() {
        assert_eq!(
            ChatGptQuotaHandle::new().get(),
            ChatGptQuotaState::disabled()
        );
        assert_eq!(
            ChatGptQuotaHandle::default().get(),
            ChatGptQuotaState::disabled()
        );
    }
}
