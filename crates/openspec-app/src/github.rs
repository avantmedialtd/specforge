//! Opt-in GitHub pull-request tracking.
//!
//! Lists the open pull requests the token's account authored, and the open pull
//! requests awaiting its review, for the desktop app and the browser skin to
//! render as a side-pane panel (the `github-pull-requests` capability). A
//! structural twin of `crate::bitbucket` — its own recipe, snapshot, handle and
//! poll loop — sharing only the row types in `crate::pull_requests`, as
//! `crate::chatgpt_quota` twins `crate::quota` (`github-pull-requests-panel`
//! design D1).
//!
//! One refresh is one request: a POST of [`QUERY`], a GraphQL query fixed at
//! build time, to `https://api.github.com/graphql` (design D2). Nothing supplied
//! at runtime is interpolated into it, and it is a `query`, never a mutation.
//!
//! Everything is gated behind the `github.enabled` setting: with the feature
//! off, no token is read and no request is made. The token travels only to
//! [`API_URL`], only in the `Authorization` header that `usage_http::Auth`
//! builds, never through an ambient proxy, never across a redirect
//! (`usage_http::post` pins both), and is never formatted into any other string
//! — no outcome or state in this module carries text at all.
//!
//! The rate-limit deadlines are the provider's, not the loop's: the poller
//! shares [`GithubLimits`] with the pull-request viewer's detail reads, so a
//! rate limit either side meets holds the other back too
//! (`crate::pull_request_limits`).
//!
//! The pure parts — the request body, token resolution, the rate-limit reading,
//! the verdict, the parser and row mapping, the state transitions and the
//! refresh schedule — are separate functions with their own tests, so the
//! mutation gate has assertions to catch. The loop itself is thin, and runs on
//! a plain `std::thread` like the other pollers so the app layer stays
//! runtime-agnostic.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use openspec_core::{CacheEvent, WatcherManager};
use serde::Serialize;
use serde_json::Value;
use std::collections::{BTreeSet, HashMap};

use crate::credential_store::{CredentialSource, GithubCredential, ResolvedCredentialContext};
use crate::events::PullRequestProvider;
use crate::pull_request_detail::PullRequestKey;
use crate::pull_request_limits::{Deadlines, ProviderLimits};
use crate::pull_requests::{
    merge_newest_first, saturating_u32, ChecksState, PullRequestSummary, PullRequestsStatus,
    ReviewSummary,
};
use crate::quota::parse_rfc3339_to_unix;
use crate::review_actions;
use crate::settings::SettingsStore;
use crate::usage_http::{self, Auth, Verdict};

/// The GraphQL endpoint. The poller's only destination, and the detail
/// query's.
pub(crate) const API_URL: &str = "https://api.github.com/graphql";
/// GitHub rejects requests without a `User-Agent`; identify SpecForge as the
/// other pollers do.
pub(crate) const USER_AGENT: &str = concat!("SpecForge/", env!("CARGO_PKG_VERSION"));
/// Poller wake cadence — see `quota.rs`'s identical constant.
const TICK: Duration = Duration::from_secs(2);
/// Floor for the configurable refresh interval, as for BitBucket.
const MIN_REFRESH_SECS: u64 = 60;
/// Fallback backoff when a rate-limited reply carries neither `Retry-After`
/// nor `x-ratelimit-reset`. Above GitHub's "wait at least one minute" for a
/// secondary limit without hints.
const DEFAULT_BACKOFF_SECS: u64 = 300;
/// Ceiling on any rate-limit backoff, so no deadline lies more than an hour
/// ahead. GitHub's primary window is an hour, so no honest `Retry-After` or
/// reset lies further out; the cap is what keeps a hostile or corrupt header
/// (`Retry-After: 18446744073709551615`) from parking the provider forever.
const MAX_BACKOFF_SECS: u64 = 3_600;
/// The most pages of changed files one detail read requests: a thousand files
/// at fifty a page (`pull-request-viewer`: *GitHub Detail Reads*).
pub const DETAIL_MAX_FILES_PAGES: usize = 20;
/// The most requests one detail read sends: its query and its files pages.
pub const DETAIL_MAX_REQUESTS: usize = 1 + DETAIL_MAX_FILES_PAGES;
/// GitHub's hourly budget of detail requests (design D8 leaves the number
/// open). A tenth of the 5,000 an hour GitHub's REST API allows one token, so
/// the other tools sharing the token keep the rest, and still room for 23 of
/// the largest reads, at [`DETAIL_MAX_REQUESTS`] each, in any hour.
pub const DETAIL_BUDGET: usize = 500;
/// Where a row's web page may live. The desktop opener hands a row's URL to the
/// OS, so only a link on GitHub's own site survives into a row.
const WEB_URL_PREFIX: &str = "https://github.com/";
/// The environment variables that override the stored token, in the GitHub
/// CLI's own order of precedence, so one shell profile serves both tools.
const ENV_GH_TOKEN: &str = "GH_TOKEN";
const ENV_GITHUB_TOKEN: &str = "GITHUB_TOKEN";

/// The one request a refresh sends, fixed at build time (design D2).
///
/// Unless filtering destinations, authored rows come from
/// `viewer.pullRequests`, which has no search-index lag
/// and no archived qualifier (archived repositories are filtered in the
/// parser); review requests come from search, where `review-requested:@me`
/// includes requests to the viewer's teams and `archived:false` filters
/// server-side. It costs 4 of the 5,000 hourly GraphQL points. The update
/// signals add no connection: the head commit and the pull request's total
/// comment count (`totalCommentsCount`, conversation and review comments) are
/// scalars, and the commit count is the `totalCount` of the `commits`
/// connection the checks already read. Counting each review thread's comments
/// instead would add a connection per thread, 100 per row: 10,000 more
/// requests, about 100 more points, per refresh (`github-pull-requests`:
/// *GitHub Rows Carry Commit and Comment Signals*). The stable ids
/// the viewer and each row carry feed review-action authorisation only; none
/// is a credential-derived value.
pub(crate) const QUERY: &str = r#"fragment Row on PullRequest {
  id number title url isDraft updatedAt
  author { login ... on Node { id } }
  repository { nameWithOwner isArchived }
  headRepository { nameWithOwner }
  headRefName headRefOid baseRefName mergeable totalCommentsCount
  reviewRequests(first: 20) { totalCount }
  latestOpinionatedReviews(first: 20) { nodes { state author { login } } }
  reviewThreads(first: 100) { nodes { isResolved } }
  commits(last: 1) { totalCount nodes { commit { statusCheckRollup { state } } } }
}
query SpecForgePullRequests($filtered: Boolean!, $authored: String!, $reviews: String!) {
  viewer {
    id
    login
    pullRequests(states: OPEN, first: 50, orderBy: { field: UPDATED_AT, direction: DESC }) @skip(if: $filtered) { nodes { ...Row } }
  }
  authored: search(query: $authored, type: ISSUE, first: 50) @include(if: $filtered) { nodes { ...Row } }
  reviewRequested: search(query: $reviews, type: ISSUE, first: 50) {
    nodes { ...Row }
  }
}
"#;

/// The viewer connection has no repository filter. Only use search for
/// authored rows when necessary, and keep runtime names out of GraphQL.
fn request_body(hidden: &BTreeSet<String>) -> String {
    let exclusions: String = hidden.iter().map(|repo| format!(" -repo:{repo}")).collect();
    let search = |role: &str| {
        format!("is:pr is:open archived:false {role}:@me sort:updated-desc{exclusions}")
    };
    serde_json::json!({ "query": QUERY, "variables": {
        "filtered": !hidden.is_empty(),
        "authored": search("author"),
        "reviews": search("review-requested"),
    }})
    .to_string()
}

// ---- the snapshot ----

/// The snapshot every frontend renders (`github-pull-requests`: *GitHub
/// Pull Requests in the Workspace Tree*). `stale` marks rows kept from an earlier refresh after a
/// transient failure or a rate limit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GithubPullRequestsState {
    pub status: PullRequestsStatus,
    pub stale: bool,
    /// When the lists were fetched, as Unix epoch seconds — kept through a
    /// stale period. `None` when there are no lists at all.
    pub fetched_at_unix: Option<u64>,
    /// The account's own open pull requests, newest-updated first.
    pub authored: Vec<PullRequestSummary>,
    /// Open pull requests awaiting the account's review (directly or through a
    /// team), newest-updated first, never repeating an authored row.
    pub review_requested: Vec<PullRequestSummary>,
    /// Entries GitHub withheld (returned as `null`) — typically an organisation
    /// enforcing single sign-on the token is not authorised for. Informational,
    /// never an error.
    pub withheld: u32,
}

impl GithubPullRequestsState {
    /// The initial / disabled snapshot: nothing to show.
    pub fn disabled() -> Self {
        Self::status_only(PullRequestsStatus::Disabled)
    }

    /// A snapshot carrying only a status (no rows).
    fn status_only(status: PullRequestsStatus) -> Self {
        Self {
            status,
            stale: false,
            fetched_at_unix: None,
            authored: Vec::new(),
            review_requested: Vec::new(),
            withheld: 0,
        }
    }

    /// Every row in the snapshot, authored first.
    pub fn rows(&self) -> impl Iterator<Item = &PullRequestSummary> {
        self.authored.iter().chain(self.review_requested.iter())
    }
}

/// Cheaply-cloneable handle to the latest snapshot, shared between the poller
/// (writer) and the frontends (readers) — the `BitbucketPullRequestsHandle`
/// model.
struct GithubSnapshot {
    hidden: BTreeSet<String>,
    state: GithubPullRequestsState,
    /// Credential context under which `state`'s current rows were fetched.
    /// Kept outside the serialisable state so no fingerprint can cross IPC.
    credential: Option<ResolvedCredentialContext>,
    /// The stable identities that refresh read: viewer, and each listed
    /// pull request's node id, author ids and provenance. Cleared with the
    /// credential when rows lose their fetching credential.
    identity: Option<GithubSnapshotIdentity>,
}

impl GithubSnapshot {
    fn prune(&mut self) {
        if self.hidden.is_empty() {
            return;
        }
        let visible = |row: &PullRequestSummary| {
            !self
                .hidden
                .contains(&row.repo_full_name.to_ascii_lowercase())
        };
        self.state.authored.retain(visible);
        self.state.review_requested.retain(visible);
        if let Some(identity) = &mut self.identity {
            identity
                .prs
                .retain(|key, _| !self.hidden.contains(&format!("{}/{}", key.owner, key.repo)));
        }
    }
}

#[derive(Clone)]
pub struct GithubPullRequestsHandle(Arc<Mutex<GithubSnapshot>>);

impl GithubPullRequestsHandle {
    pub fn new() -> Self {
        Self(Arc::new(Mutex::new(GithubSnapshot {
            hidden: BTreeSet::new(),
            state: GithubPullRequestsState::disabled(),
            credential: None,
            identity: None,
        })))
    }

    /// The current snapshot.
    pub fn get(&self) -> GithubPullRequestsState {
        self.0.lock().unwrap().state.clone()
    }

    /// Test/service replacement without authenticated private context.
    pub(crate) fn set(&self, state: GithubPullRequestsState) {
        self.set_with_context(state, None, None);
    }

    pub(crate) fn sync_hidden(&self, settings: &SettingsStore) {
        let mut snapshot = self.0.lock().unwrap();
        snapshot.hidden = settings.hidden_for("github/");
        snapshot.prune();
    }

    /// Replaces the snapshot together with its private authorisation
    /// context: the poller adopts each refresh this way, and the tests of
    /// this crate — the service's gate assembly among them — seed the
    /// provider side with the same shape.
    pub(crate) fn set_with_context(
        &self,
        state: GithubPullRequestsState,
        credential: Option<ResolvedCredentialContext>,
        identity: Option<GithubSnapshotIdentity>,
    ) {
        let mut snapshot = self.0.lock().unwrap();
        snapshot.state = state;
        snapshot.credential = credential;
        snapshot.identity = identity;
        snapshot.prune();
    }

    /// The trusted remote node id of `key`'s row in the current snapshot:
    /// exactly the value the gate grants a trusted row with, answers `None`
    /// when the snapshot is stale, was read under no credential, or carries
    /// no stable node id for the row. The review operation runner names its
    /// pending review by this and nothing else.
    pub(crate) fn trusted_pr_node_id(&self, key: &PullRequestKey) -> Option<String> {
        let snapshot = self.0.lock().unwrap();
        if snapshot.state.stale {
            return None;
        }
        snapshot.credential.as_ref()?;
        snapshot.identity.as_ref()?.prs.get(key)?.pr_node_id.clone()
    }

    /// Private context for current-state action checks. It never enters the
    /// public snapshot returned by [`Self::get`].
    pub(crate) fn credential_context(&self) -> Option<ResolvedCredentialContext> {
        self.0.lock().unwrap().credential.clone()
    }

    /// The stable identities the refresh that read the current rows parsed:
    /// the viewer's ids, and each listed pull request's ids and provenance.
    /// `None` when the rows carry no identity context — every action
    /// capability then fails closed.
    pub(crate) fn identity(&self) -> Option<GithubSnapshotIdentity> {
        self.0.lock().unwrap().identity.clone()
    }

    /// The snapshot's authorisation context, from the same private state the
    /// poller wrote (`pull-request-actions`: *Current State Authorises Every
    /// Draft and Submission Boundary*). `None` when the current snapshot is
    /// stale, or it carries no credential- or identity context: no fresh
    /// current state lists anything. The row the canonical key names is
    /// trusted only with a stable viewer AND the row's own node id — a row
    /// without both stays listed but trusts nothing; its author's node id
    /// rides along when the reply parsed one.
    pub(crate) fn authorisation_context(
        &self,
        key: &PullRequestKey,
    ) -> Option<review_actions::SnapshotContext> {
        let snapshot = self.0.lock().unwrap();
        if snapshot.state.stale {
            return None;
        }
        let credential = snapshot.credential.as_ref()?;
        let identity = snapshot.identity.as_ref()?;
        let actor = identity
            .viewer
            .as_ref()
            .map(|viewer| viewer.node_id.clone());
        let row = identity
            .prs
            .get(key)
            .map(|pr| match (&pr.pr_node_id, &actor) {
                (Some(_), Some(_)) => review_actions::SnapshotRow::Trusted {
                    provenance: match pr.provenance {
                        GithubProvenance::Authored => review_actions::RowProvenance::Authored,
                        GithubProvenance::ReviewRequested => {
                            review_actions::RowProvenance::ReviewRequested
                        }
                    },
                    author: pr.author.as_ref().map(|author| author.node_id.clone()),
                },
                _ => review_actions::SnapshotRow::Untrusted,
            });
        Some(review_actions::SnapshotContext {
            fingerprint: credential.fingerprint().action_digest(),
            actor,
            row,
        })
    }
}

impl Default for GithubPullRequestsHandle {
    fn default() -> Self {
        Self::new()
    }
}

// ---- the private identity context ----

/// Stable identities one refresh read for review-action authorisation
/// (`github-pull-requests`: *One Constant Read-Only Query*; spec
/// *Stable identities accompany an actionable row*). They never enter the
/// public snapshot or a row: only the review-action gate reads them, under
/// the same credential fingerprint they were read with.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct GithubSnapshotIdentity {
    /// The viewer's stable node id and login; `None` when the response
    /// carried no stable viewer id, which leaves rows readable but gives
    /// them no review-action capability.
    viewer: Option<GithubViewerIdentity>,
    /// Each listed pull request, keyed by its canonical key. A row that
    /// carries no stable node id keeps its entry, whose decisions then fail
    /// closed, so the row stays readable but actionable by nothing.
    prs: HashMap<PullRequestKey, GithubPrIdentity>,
}

#[cfg(test)]
impl GithubSnapshotIdentity {
    /// Test seed for the service's gate assembly: a viewer plus ONE
    /// review-requested row's stable ids, exactly what the gate trusts a
    /// fresh snapshot of.
    pub(crate) fn for_service_tests(
        viewer_node: &str,
        key: &PullRequestKey,
        pr_node: &str,
        author_node: &str,
    ) -> Self {
        Self {
            viewer: Some(GithubViewerIdentity {
                node_id: viewer_node.to_string(),
                login: None,
            }),
            prs: std::iter::once((
                key.clone(),
                GithubPrIdentity {
                    pr_node_id: Some(pr_node.to_string()),
                    author: Some(GithubViewerIdentity {
                        node_id: author_node.to_string(),
                        login: None,
                    }),
                    provenance: GithubProvenance::ReviewRequested,
                },
            ))
            .collect(),
        }
    }
}

/// The viewer's stable node id and action-gap login. The node id is what
/// authorisation compares (spec: *Stable identities accompany an actionable
/// row*); the login never substitutes for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GithubViewerIdentity {
    node_id: String,
    login: Option<String>,
}

/// Whether a row's membership came from the authored list or the
/// review-requested list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum GithubProvenance {
    /// The token's account opened it: a self-review, which exposes Comment
    /// but never self-approval or self-request-changes.
    Authored,
    /// A review the account has not given yet is requested from it: every
    /// decision unless the actor turns out to be the author.
    ReviewRequested,
}

/// One pull request's stable ids for review-action authorisation, private
/// to the service.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GithubPrIdentity {
    /// The pull request's stable node id — the mutation reference. `None`
    /// leaves the row readable but unable to authorize any action.
    pr_node_id: Option<String>,
    /// The author's stable node id and login, when the actor union carried
    /// them.
    author: Option<GithubViewerIdentity>,
    provenance: GithubProvenance,
}

// ---- the token ----

/// The token a refresh authenticates with: `GH_TOKEN`, else `GITHUB_TOKEN`,
/// else the source-aware stored token, skipping a variable that is absent or empty
/// (`github-pull-requests`: *The GitHub Token Is Stored Write-Only*). `None`
/// means unauthenticated.
///
/// `stored` is called only when the environment supplies no token, so an
/// environment override never reads the operating-system credential store,
/// whose read can stop on a keychain dialog (*An Environment Token Leaves the
/// Credential Store Unread*).
///
/// `env` is the environment lookup, injected so the rule is testable without
/// mutating the process environment. The detail reads resolve their token by
/// the same rule.
pub(crate) fn resolve_credential(
    env: impl Fn(&str) -> Option<String>,
    stored: impl FnOnce() -> Option<GithubCredential>,
) -> Option<GithubCredential> {
    let var = |name: &str| env(name).filter(|value| !value.is_empty());
    var(ENV_GH_TOKEN)
        .or_else(|| var(ENV_GITHUB_TOKEN))
        .map(|token| GithubCredential::new(token, CredentialSource::Environment))
        .or_else(stored)
}

// ---- rate limits and the verdict ----

/// The rate-limit headers of one reply, read off every reply whatever its
/// status: GitHub reports a GraphQL primary-limit hit as a 200 with the
/// exhausted headers beside the error (design D4). Shared with the detail
/// reads, whose replies are read the same way.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RateHeaders {
    /// `Retry-After`, seconds.
    retry_after: Option<u64>,
    /// `x-ratelimit-remaining`.
    remaining: Option<u64>,
    /// `x-ratelimit-reset`, Unix epoch seconds.
    reset: Option<u64>,
}

impl RateHeaders {
    /// Parse the raw header values; a missing, non-numeric or negative one is
    /// `None`, as `usage_http::classify` treats `Retry-After`.
    pub(crate) fn from_raw(
        retry_after: Option<&str>,
        remaining: Option<&str>,
        reset: Option<&str>,
    ) -> Self {
        let number = |raw: Option<&str>| raw.and_then(|v| v.trim().parse::<u64>().ok());
        Self {
            retry_after: number(retry_after),
            remaining: number(remaining),
            reset: number(reset),
        }
    }
}

/// How long a rate-limited reply defers the next refresh: `Retry-After`, else —
/// only when `x-ratelimit-remaining` is `0` — the time until
/// `x-ratelimit-reset` (zero when it has passed), else `None` so the loop's
/// default applies (`github-pull-requests`: *GitHub Failure Classification*).
///
/// GitHub sends a reset on every reply, including a secondary-limit 403 whose
/// primary quota is nowhere near spent; that reset dates the primary window,
/// not the secondary limit, so honouring it would wait up to an hour for a
/// limit GitHub asks to be retried after a minute or so.
fn rate_limit_delay(headers: &RateHeaders, now_unix: u64) -> Option<u64> {
    headers.retry_after.or_else(|| {
        headers
            .reset
            .filter(|_| headers.remaining == Some(0))
            .map(|reset| reset.saturating_sub(now_unix))
    })
}

/// Whether a body says a rate limit was hit — GitHub's primary ("API rate
/// limit exceeded") and secondary ("exceeded a secondary rate limit") messages
/// both say so.
fn body_reports_rate_limit(body: &str) -> bool {
    body.to_ascii_lowercase().contains("rate limit")
}

/// Whether a body says the limit hit was a secondary one ("You have exceeded
/// a secondary rate limit"), which holds every GitHub request, not only those
/// of the API that met it (design D8).
fn body_reports_secondary_limit(body: &str) -> bool {
    body.to_ascii_lowercase().contains("secondary rate limit")
}

/// A rate-limited reply, as the deadlines read it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RateLimit {
    /// The delay the reply asks for, by [`rate_limit_delay`]; `None` leaves
    /// the default.
    pub(crate) delay: Option<u64>,
    /// The reply reports a secondary rate limit.
    pub(crate) secondary: bool,
}

impl RateLimit {
    /// Read off a reply known to be rate-limited.
    pub(crate) fn read(headers: &RateHeaders, body: Option<&str>, now_unix: u64) -> Self {
        Self {
            delay: rate_limit_delay(headers, now_unix),
            secondary: body.is_some_and(body_reports_secondary_limit),
        }
    }
}

/// The status half of the verdict's rate-limit reading, which the poller and
/// the detail reads share (`github-pull-requests`: *GitHub Failure
/// Classification*): a 429, or a 403 signalling a rate limit by `Retry-After`,
/// an exhausted `x-ratelimit-remaining` or its body, is rate-limited, and
/// nothing else is. A 2xx carrying GraphQL's `RATE_LIMITED` error is the
/// body's half, read with the rest of the body.
pub(crate) fn rate_limited_reply(
    status: u16,
    headers: &RateHeaders,
    body: Option<&str>,
    now_unix: u64,
) -> Option<RateLimit> {
    let signalled = match usage_http::classify(status, None) {
        Verdict::RateLimited { .. } => true,
        Verdict::Forbidden => {
            headers.retry_after.is_some()
                || headers.remaining == Some(0)
                || body.is_some_and(body_reports_rate_limit)
        }
        _ => false,
    };
    signalled.then(|| RateLimit::read(headers, body, now_unix))
}

/// Outcome of one refresh.
#[derive(Debug, PartialEq, Eq)]
enum FetchResult {
    /// The two lists, their stable identities and how many entries GitHub
    /// withheld.
    Ok {
        authored: Vec<PullRequestSummary>,
        review_requested: Vec<PullRequestSummary>,
        withheld: u32,
        identity: GithubSnapshotIdentity,
    },
    /// No token, a 401, a 403 that is not a rate limit, or a missing scope.
    Unauthenticated,
    /// A 2xx whose body carries no usable data.
    Unavailable,
    /// Any form of rate limit: the deadlines it sets defer the next refresh.
    RateLimited(RateLimit),
    /// A transport error, a redirect, or any other status — keep the last rows.
    Transient,
}

/// Classify one reply (design D4). `usage_http::classify` names the status; the
/// GitHub-specific part is telling a rate limit from a credential problem on a
/// 403, and reading a 2xx's body.
fn github_verdict(
    status: u16,
    headers: &RateHeaders,
    body: Option<&str>,
    now_unix: u64,
) -> FetchResult {
    match usage_http::classify(status, None) {
        Verdict::Read => match body {
            Some(body) => parse_response(body, headers, now_unix),
            None => FetchResult::Unavailable,
        },
        Verdict::Unauthenticated => FetchResult::Unauthenticated,
        Verdict::RateLimited { .. } | Verdict::Forbidden => {
            match rate_limited_reply(status, headers, body, now_unix) {
                Some(limit) => FetchResult::RateLimited(limit),
                // A 403 that signals no rate limit: the token may not read
                // this.
                None => FetchResult::Unauthenticated,
            }
        }
        Verdict::NotFound | Verdict::Transient => FetchResult::Transient,
    }
}

// ---- the parser ----

/// Read a 2xx body into a result (`github-pull-requests`: *One Constant
/// Read-Only Query*, *GitHub Failure Classification*).
fn parse_response(body: &str, headers: &RateHeaders, now_unix: u64) -> FetchResult {
    let Ok(json) = serde_json::from_str::<Value>(body) else {
        return FetchResult::Unavailable;
    };
    let has_error = |kind: &str| {
        json.get("errors")
            .and_then(Value::as_array)
            .is_some_and(|errors| {
                errors
                    .iter()
                    .any(|e| e.get("type").and_then(Value::as_str) == Some(kind))
            })
    };
    if has_error("RATE_LIMITED") {
        return FetchResult::RateLimited(RateLimit::read(headers, Some(body), now_unix));
    }
    let no_data = || {
        if has_error("INSUFFICIENT_SCOPES") {
            FetchResult::Unauthenticated
        } else {
            FetchResult::Unavailable
        }
    };
    let Some(data) = json.get("data").filter(|d| d.is_object()) else {
        return no_data();
    };
    let (Some(authored_nodes), Some(review_nodes)) = (
        data.pointer("/viewer/pullRequests/nodes")
            .or_else(|| data.pointer("/authored/nodes"))
            .and_then(Value::as_array),
        data.pointer("/reviewRequested/nodes")
            .and_then(Value::as_array),
    ) else {
        return no_data();
    };

    let mut withheld: u32 = 0;
    // The identities of one list, together with the rows read out of the
    // same nodes: a node readable without stable ids keeps the row but
    // contributes no identity, so capabilities fail closed against it.
    let mut parse = |nodes: &Vec<Value>,
                     provenance: GithubProvenance|
     -> (
        Vec<PullRequestSummary>,
        Vec<(PullRequestKey, GithubPrIdentity)>,
    ) {
        let mut rows = Vec::new();
        let mut identities = Vec::new();
        for node in nodes {
            if node.is_null() {
                withheld = withheld.saturating_add(1);
                continue;
            }
            if is_archived(node) {
                continue;
            }
            if let Some(row) = row_from_node(node) {
                rows.push(row);
            }
            if let Some(identity) = identity_from_node(node, provenance) {
                identities.push(identity);
            }
        }
        (rows, identities)
    };
    let (authored, authored_identities) = parse(authored_nodes, GithubProvenance::Authored);
    let (mut review_requested, review_identities) =
        parse(review_nodes, GithubProvenance::ReviewRequested);
    // A pull request in both sets — a team the account belongs to requested on
    // its own pull request — is listed once, as authored, so a web URL is
    // unique within the snapshot. The identities follow: the authored entry
    // wins the same slot.
    review_requested
        .retain(|row| row.url.is_empty() || !authored.iter().any(|mine| mine.url == row.url));

    let mut prs: HashMap<PullRequestKey, GithubPrIdentity> =
        review_identities.into_iter().collect();
    prs.extend(authored_identities);
    let identity = GithubSnapshotIdentity {
        viewer: viewer_identity(data),
        prs,
    };

    FetchResult::Ok {
        authored: merge_newest_first(vec![authored]),
        review_requested: merge_newest_first(vec![review_requested]),
        withheld,
        identity,
    }
}

/// The viewer's stable identities from one response's `data`. `None` when
/// there is no stable viewer node id: rows stay readable, capabilities fail
/// closed (`github-pull-requests`: *Missing viewer identity leaves reads
/// available*).
fn viewer_identity(data: &Value) -> Option<GithubViewerIdentity> {
    let string_at = |pointer: &str| {
        data.pointer(pointer)
            .and_then(Value::as_str)
            .filter(|value| !value.is_empty())
            .map(str::to_string)
    };
    Some(GithubViewerIdentity {
        node_id: string_at("/viewer/id")?,
        login: string_at("/viewer/login"),
    })
}

/// One node's canonical key and stable identities, or `None` when the node
/// has no number, or its canonical key cannot be built — such a node is
/// not an actionable pull request at all.
fn identity_from_node(
    node: &Value,
    provenance: GithubProvenance,
) -> Option<(PullRequestKey, GithubPrIdentity)> {
    let number = node.get("number")?.as_u64()?;
    let repo_full_name = node
        .pointer("/repository/nameWithOwner")
        .and_then(Value::as_str)?;
    let (owner, repo) = repo_full_name.split_once('/')?;
    let stable = |pointer: &str| {
        node.pointer(pointer)
            .and_then(Value::as_str)
            .filter(|value| !value.is_empty())
            .map(str::to_string)
    };
    let author = stable("/author/id").map(|node_id| GithubViewerIdentity {
        node_id,
        login: stable("/author/login"),
    });
    Some((
        crate::pull_request_detail::PullRequestKey {
            provider: PullRequestProvider::Github,
            owner: owner.to_ascii_lowercase(),
            repo: repo.to_ascii_lowercase(),
            number,
        },
        GithubPrIdentity {
            pr_node_id: stable("/id"),
            author,
            provenance,
        },
    ))
}

fn is_archived(node: &Value) -> bool {
    node.pointer("/repository/isArchived")
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

/// One node as a row, or `None` when it is not a pull request at all (a node
/// without a `number`). Every other field is tolerant of absence.
fn row_from_node(node: &Value) -> Option<PullRequestSummary> {
    let number = node.get("number")?.as_u64()?;
    let text = |pointer: &str| {
        node.pointer(pointer)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string()
    };
    let author = node
        .pointer("/author/login")
        .and_then(Value::as_str)
        .filter(|login| !login.is_empty())
        .map(str::to_string);
    Some(PullRequestSummary {
        id: number,
        title: text("/title"),
        repo_full_name: text("/repository/nameWithOwner"),
        // Null for a deleted fork: an empty head repository links nothing.
        source_repo_full_name: text("/headRepository/nameWithOwner"),
        source_branch: text("/headRefName"),
        destination_branch: text("/baseRefName"),
        url: web_url(node),
        draft: node
            .get("isDraft")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        updated_at_unix: node
            .get("updatedAt")
            .and_then(Value::as_str)
            .and_then(parse_rfc3339_to_unix)
            .unwrap_or(0),
        review: summarize_review(node, author.as_deref()),
        // GitHub has no tasks; its conversations are `unresolved_threads`.
        open_tasks: 0,
        checks: checks_state(node),
        conflicting: node.get("mergeable").and_then(Value::as_str) == Some("CONFLICTING"),
        unresolved_threads: unresolved_threads(node),
        author,
        head_commit: head_commit(node),
        commits: count(node, "/commits/totalCount"),
        comments: count(node, "/totalCommentsCount"),
    })
}

/// The head commit's id, or `None` when the node carries none (or an empty
/// one).
fn head_commit(node: &Value) -> Option<String> {
    node.get("headRefOid")
        .and_then(Value::as_str)
        .filter(|oid| !oid.is_empty())
        .map(str::to_string)
}

/// A count GitHub reports at `pointer`, clamped to `u32`; `None` when it
/// reports none, so an unknown count is never read as zero.
fn count(node: &Value, pointer: &str) -> Option<u32> {
    node.pointer(pointer)
        .and_then(Value::as_u64)
        .map(saturating_u32)
}

/// `url`, kept only when it is on `https://github.com/`; anything else leaves
/// the row unopenable rather than handing an arbitrary link to the OS.
fn web_url(node: &Value) -> String {
    node.get("url")
        .and_then(Value::as_str)
        .filter(|url| url.starts_with(WEB_URL_PREFIX))
        .unwrap_or_default()
        .to_string()
}

/// The review cell (design D5): each reviewer's latest opinionated review,
/// excluding the author's own, counted as approvals and change requests; the
/// outstanding review requests — users or teams — as pending. `None` when the
/// node lacks either input, so "unknown" stays distinct from "none".
fn summarize_review(node: &Value, author: Option<&str>) -> Option<ReviewSummary> {
    let reviews = node
        .pointer("/latestOpinionatedReviews/nodes")?
        .as_array()?;
    let pending = node.pointer("/reviewRequests/totalCount")?.as_u64()?;
    let by_author = |review: &Value| {
        matches!(
            (author, review.pointer("/author/login").and_then(Value::as_str)),
            (Some(a), Some(login)) if a == login
        )
    };
    let count = |state: &str| {
        let n = reviews
            .iter()
            .filter(|r| !by_author(r) && r.get("state").and_then(Value::as_str) == Some(state))
            .count();
        saturating_u32(n as u64)
    };
    Some(ReviewSummary {
        approvals: count("APPROVED"),
        changes_requested: count("CHANGES_REQUESTED"),
        pending: saturating_u32(pending),
        viewer_approved: None,
    })
}

/// The latest commit's check rollup in the row's three states; `None` when
/// no checks ran (a null rollup) or the state is unrecognised.
fn checks_state(node: &Value) -> Option<ChecksState> {
    match node
        .pointer("/commits/nodes/0/commit/statusCheckRollup/state")
        .and_then(Value::as_str)?
    {
        "SUCCESS" => Some(ChecksState::Passing),
        "FAILURE" | "ERROR" => Some(ChecksState::Failing),
        "PENDING" | "EXPECTED" => Some(ChecksState::Pending),
        _ => None,
    }
}

/// Review threads not marked resolved, among the first 100.
fn unresolved_threads(node: &Value) -> u32 {
    node.pointer("/reviewThreads/nodes")
        .and_then(Value::as_array)
        .map_or(0, |threads| {
            let open = threads
                .iter()
                .filter(|t| t.get("isResolved").and_then(Value::as_bool) == Some(false))
                .count();
            saturating_u32(open as u64)
        })
}

// ---- the fetch ----

impl RateHeaders {
    /// The rate-limit headers of `response`, whatever its status.
    pub(crate) fn of_response(response: &ureq::http::Response<ureq::Body>) -> Self {
        let raw = |name: &str| {
            response
                .headers()
                .get(name)
                .and_then(|v| v.to_str().ok())
                .map(str::to_owned)
        };
        RateHeaders::from_raw(
            raw("Retry-After").as_deref(),
            raw("x-ratelimit-remaining").as_deref(),
            raw("x-ratelimit-reset").as_deref(),
        )
    }
}

/// One reply, reduced to what the verdict reads: its status, its rate-limit
/// headers, and its body for a 2xx, 403 or 429. A transport error is no reply.
/// The detail reads' replies are read the same way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Reply {
    pub(crate) status: u16,
    pub(crate) headers: RateHeaders,
    pub(crate) body: Option<String>,
}

impl Reply {
    /// Reads a response into a reply. A body the verdict has no use for, a
    /// redirect's or a 404's, is never read.
    pub(crate) fn read(mut response: ureq::http::Response<ureq::Body>) -> Self {
        let headers = RateHeaders::of_response(&response);
        let status = response.status().as_u16();
        let body = matches!(status, 200..=299 | 403 | 429)
            .then(|| response.body_mut().read_to_string().ok())
            .flatten();
        Reply {
            status,
            headers,
            body,
        }
    }
}

/// The one authenticated POST: the poller's query, or a detail read's. Nothing
/// about it — the URL, the error, the reply — is logged, and the token is only
/// ever inside the header.
// coverage:off — the one real HTTPS POST, through the process's real agent and trust roots: a test that ran it would be testing a network. The reply it gets is read by `Reply::read`, tested on built responses, and every decision it feeds is made in `fetch_snapshot_with` and `github_verdict`, tested over an injected transport.
pub(crate) fn send(url: &str, body: String, token: &str) -> Option<Reply> {
    let response = usage_http::post(url, Auth::Bearer(token))
        .header("Content-Type", "application/json")
        .header("Accept", "application/json")
        .header("User-Agent", USER_AGENT)
        .send(body)
        .ok()?;
    Some(Reply::read(response))
}
// coverage:on

/// One refresh over an injected transport, so every branch is testable without
/// a network: exactly one request, to [`API_URL`], carrying [`request_body`].
fn fetch_snapshot_with(
    hidden: &BTreeSet<String>,
    post: impl FnOnce(&str, String) -> Option<Reply>,
    now_unix: u64,
) -> FetchResult {
    let Some(reply) = post(API_URL, request_body(hidden)) else {
        return FetchResult::Transient;
    };
    github_verdict(
        reply.status,
        &reply.headers,
        reply.body.as_deref(),
        now_unix,
    )
}

// ---- the provider's limits ----

/// GitHub's two rate-limit deadlines, each the Unix second it ends at, zero
/// when never set. GraphQL and REST draw on separate primary limits, so a REST
/// quota spent by other tools on the same token never freezes the list,
/// whose GraphQL quota is untouched (design D8).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct GithubDeadlines {
    /// Set by a rate limit on the poller's query or a detail read's query.
    /// The poller waits on this one alone.
    pub graphql: u64,
    /// Set by a rate limit on a detail read's files request.
    pub rest: u64,
}

impl Deadlines for GithubDeadlines {
    fn held_until(&self) -> u64 {
        self.graphql.max(self.rest)
    }
}

/// GitHub's limits: its two deadlines, its hourly detail budget and its detail
/// reads in flight, held on `AppService` and handed to the poller.
pub type GithubLimits = ProviderLimits<GithubDeadlines>;

impl GithubLimits {
    pub fn new() -> Self {
        Self::with_budget(DETAIL_BUDGET)
    }

    /// Sets the deadlines a rate-limited reply to `request` calls for, by
    /// [`deadlines_set`], each the reply's delay ahead: the *GitHub Failure
    /// Classification* formula, the default when it names none, never more
    /// than an hour. A deadline only ever moves later, so a short delay never
    /// cuts short a longer one still holding.
    pub(crate) fn rate_limited(&self, request: GithubRequest, limit: RateLimit, now_unix: u64) {
        let until = now_unix.saturating_add(backoff(limit.delay).as_secs());
        let (graphql, rest) = deadlines_set(request, limit.secondary);
        self.update_deadlines(|deadlines| {
            if graphql {
                deadlines.graphql = deadlines.graphql.max(until);
            }
            if rest {
                deadlines.rest = deadlines.rest.max(until);
            }
        });
    }

    /// Whether the poller must wait at `now_unix`: only the GraphQL deadline
    /// holds it, never the REST one, the budget or the reads in flight.
    pub(crate) fn holds_poller(&self, now_unix: u64) -> bool {
        now_unix < self.deadlines().graphql
    }
}

impl Default for GithubLimits {
    fn default() -> Self {
        Self::new()
    }
}

/// Which request a rate-limited GitHub reply answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum GithubRequest {
    /// The poller's query, or a detail read's: GraphQL.
    Query,
    /// A detail read's files request: REST.
    Files,
}

/// Which of the two deadlines a rate-limited reply sets, as `(graphql, rest)`
/// (design D8): a query's sets GraphQL's; a files request's sets REST's,
/// whatever its `x-ratelimit-remaining` and whether or not it names
/// `x-ratelimit-resource: core`; and a secondary limit, met by any request,
/// sets both.
fn deadlines_set(request: GithubRequest, secondary: bool) -> (bool, bool) {
    (
        secondary || request == GithubRequest::Query,
        secondary || request == GithubRequest::Files,
    )
}

/// The tick rule for a provider enabled inside its deadline
/// (`github-pull-requests`: *GitHub Polling With Caching and Backoff*): while
/// the GraphQL deadline holds, a snapshot still reading `disabled` is
/// published as `unavailable` and announced at once, as a rate-limited
/// refresh with no previous rows reads, so the tree and any pull-request
/// address say GitHub is unavailable rather than loading until the deadline
/// passes. The caller has checked that GitHub is enabled. Returns whether it
/// published.
pub(crate) fn publish_held_unavailable(
    handle: &GithubPullRequestsHandle,
    watcher: &WatcherManager,
    limits: &GithubLimits,
    now_unix: u64,
) -> bool {
    if !limits.holds_poller(now_unix) || handle.get().status != PullRequestsStatus::Disabled {
        return false;
    }
    handle.set(GithubPullRequestsState::status_only(
        PullRequestsStatus::Unavailable,
    ));
    watcher.emit(CacheEvent::GithubPullRequestsUpdated);
    true
}

// ---- the poll loop ----

/// The snapshot a refresh leaves behind, given the one before it.
fn next_state(
    prev: &GithubPullRequestsState,
    result: FetchResult,
    now_unix: u64,
) -> GithubPullRequestsState {
    match result {
        FetchResult::Ok {
            authored,
            review_requested,
            withheld,
            ..
        } => GithubPullRequestsState {
            status: PullRequestsStatus::Ok,
            stale: false,
            fetched_at_unix: Some(now_unix),
            authored,
            review_requested,
            withheld,
        },
        FetchResult::Unauthenticated => {
            GithubPullRequestsState::status_only(PullRequestsStatus::Unauthenticated)
        }
        FetchResult::Unavailable => {
            GithubPullRequestsState::status_only(PullRequestsStatus::Unavailable)
        }
        FetchResult::RateLimited { .. } | FetchResult::Transient => degrade_to_stale(prev),
    }
}

/// After a transient failure or a rate limit: keep the previous lists and the
/// withheld count, marked stale. With no previous rows, the snapshot is
/// unavailable.
fn degrade_to_stale(prev: &GithubPullRequestsState) -> GithubPullRequestsState {
    if prev.status == PullRequestsStatus::Ok && prev.rows().next().is_some() {
        GithubPullRequestsState {
            stale: true,
            ..prev.clone()
        }
    } else {
        GithubPullRequestsState::status_only(PullRequestsStatus::Unavailable)
    }
}

/// Whether a new snapshot is worth announcing. The fetch time alone is not:
/// every successful refresh stamps a new one.
fn is_news(prev: &GithubPullRequestsState, next: &GithubPullRequestsState) -> bool {
    let without_time = |state: &GithubPullRequestsState| GithubPullRequestsState {
        fetched_at_unix: None,
        ..state.clone()
    };
    without_time(prev) != without_time(next)
}

/// The wait between refreshes: the setting, floored.
fn refresh_interval(setting_secs: u64) -> Duration {
    Duration::from_secs(setting_secs.max(MIN_REFRESH_SECS))
}

/// How far ahead a rate limit sets its deadline: the delay, else the default,
/// never more than an hour.
fn backoff(retry_after: Option<u64>) -> Duration {
    Duration::from_secs(
        retry_after
            .unwrap_or(DEFAULT_BACKOFF_SECS)
            .min(MAX_BACKOFF_SECS),
    )
}

/// Whether a refresh is due at `now`: the interval has elapsed since the last
/// one (or there was none), and the GraphQL deadline does not hold.
fn refresh_due(last_poll: Option<Instant>, held: bool, interval: Duration, now: Instant) -> bool {
    let due = last_poll.is_none_or(|t| now.duration_since(t) >= interval);
    due && !held
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Run the poll loop on the calling thread. Honours the enabled flag, the
/// refresh interval and the GraphQL deadline, caches the latest snapshot, and
/// emits `CacheEvent::GithubPullRequestsUpdated` whenever the snapshot
/// changes. Never reads a token or issues a request while disabled.
// coverage:off — the poll loop never returns, and it reads the wall clock, the process environment and the real `send`; the app's pollers run its idle arm by chance of timing, asserting nothing. Its steps (`refresh_due`, `refresh_interval`, `publish_held_unavailable`, `resolve_credential`, `fetch_snapshot_with`, `adopt_refresh`) are each tested over injected values.
fn run_poller(
    settings: Arc<SettingsStore>,
    watcher: WatcherManager,
    handle: GithubPullRequestsHandle,
    limits: GithubLimits,
) {
    let mut last_poll: Option<Instant> = None;

    loop {
        if !settings.github_enabled() {
            // Idle: collapse to Disabled once (announcing, so the rows go),
            // then keep sleeping without touching a token or the network. The
            // deadlines stay: they are the provider's, and switching it off
            // and on must not reset them (design D8).
            if handle.get().status != PullRequestsStatus::Disabled {
                handle.set(GithubPullRequestsState::disabled());
                watcher.emit(CacheEvent::GithubPullRequestsUpdated);
            }
            last_poll = None;
            std::thread::sleep(TICK);
            continue;
        }

        publish_held_unavailable(&handle, &watcher, &limits, now_unix());
        let now = Instant::now();
        let interval = refresh_interval(settings.github_refresh_secs());
        if refresh_due(last_poll, limits.holds_poller(now_unix()), interval, now) {
            let credential = resolve_credential(
                |name| std::env::var(name).ok(),
                || settings.github_stored_credential(),
            );
            let result = match &credential {
                None => FetchResult::Unauthenticated,
                Some(credential) => fetch_snapshot_with(
                    &settings.hidden_for("github/"),
                    |url, body| send(url, body, credential.token()),
                    now_unix(),
                ),
            };
            let identity = match &result {
                FetchResult::Ok { identity, .. } => Some(identity.clone()),
                _ => None,
            };
            last_poll = Some(now);
            if let FetchResult::RateLimited(limit) = &result {
                limits.rate_limited(GithubRequest::Query, *limit, now_unix());
            }
            // Switched off while the request ran: drop the result, and let the
            // next pass collapse the snapshot to Disabled.
            if settings.github_enabled() {
                adopt_refresh(
                    &handle,
                    &watcher,
                    result,
                    credential
                        .as_ref()
                        .map(|credential| credential.context().clone()),
                    identity,
                    now_unix(),
                );
            }
        }

        std::thread::sleep(TICK);
    }
}
// coverage:on

/// Adopt one refresh's result: replace rows and the private identity context
/// with what the refresh read when it fetched, keep rows and the contexts
/// they were fetched under when it degraded them to stale, and clear the
/// contexts in any other status change. A refresh under a new credential
/// whose request failed stamps nothing. Returns whether anything changed,
/// and publishes when rows are actual news.
fn adopt_refresh(
    handle: &GithubPullRequestsHandle,
    watcher: &WatcherManager,
    result: FetchResult,
    credential: Option<ResolvedCredentialContext>,
    identity: Option<GithubSnapshotIdentity>,
    now_unix: u64,
) -> bool {
    let prev = handle.get();
    let previous_credential = handle.credential_context();
    let previous_identity = handle.identity();
    let fetched = matches!(&result, FetchResult::Ok { .. });
    let next = next_state(&prev, result, now_unix);
    let next_credential = if fetched {
        credential
    } else if next.stale {
        previous_credential.clone()
    } else {
        None
    };
    let next_identity = if fetched {
        identity
    } else if next.stale {
        previous_identity.clone()
    } else {
        None
    };
    if next != prev || next_credential != previous_credential || next_identity != previous_identity
    {
        let news = is_news(&prev, &next);
        handle.set_with_context(next, next_credential, next_identity);
        if news {
            watcher.emit(CacheEvent::GithubPullRequestsUpdated);
        }
        true
    } else {
        false
    }
}

/// Spawn the poll loop on a background thread (mirroring
/// `bitbucket::spawn_poller`). The thread lives for the process; while the
/// feature is disabled it only re-checks the flag and never reaches the
/// network. `limits` are the provider's, shared with the detail reads.
pub fn spawn_poller(
    settings: Arc<SettingsStore>,
    watcher: WatcherManager,
    handle: GithubPullRequestsHandle,
    limits: GithubLimits,
) {
    std::thread::spawn(move || run_poller(settings, watcher, handle, limits));
}

#[cfg(test)]
mod tests {
    use super::GithubRequest::{Files, Query};
    use super::*;
    use crate::pull_request_limits::{admit_or_fail, Admission, DetailPermit};
    use serde_json::json;
    use std::cell::RefCell;
    use std::collections::HashMap;

    const NOW: u64 = 1_800_000_000;

    // ------------------------------------------------------------ fixtures

    /// A fully populated node, as the query returns it.
    fn full_node() -> Value {
        json!({
            "id": "PR_pr-42",
            "number": 42,
            "title": "Add the GitHub panel",
            "url": "https://github.com/acme/specforge/pull/42",
            "isDraft": true,
            "updatedAt": "2026-09-01T00:00:00Z",
            "author": { "id": "U_ada", "login": "ada" },
            "repository": { "nameWithOwner": "acme/specforge", "isArchived": false },
            "headRepository": { "nameWithOwner": "ada/specforge" },
            "headRefName": "feature/github",
            "headRefOid": "4b825dc642cb6eb9a060e54bf8d69288fbee4904",
            "baseRefName": "main",
            "mergeable": "CONFLICTING",
            "totalCommentsCount": 11,
            "reviewRequests": { "totalCount": 2 },
            "latestOpinionatedReviews": { "nodes": [
                { "state": "APPROVED", "author": { "login": "grace" } },
                { "state": "CHANGES_REQUESTED", "author": { "login": "linus" } },
                { "state": "COMMENTED", "author": { "login": "ken" } }
            ] },
            "reviewThreads": { "nodes": [
                { "isResolved": false },
                { "isResolved": true },
                { "isResolved": false }
            ] },
            "commits": {
                "totalCount": 6,
                "nodes": [ { "commit": { "statusCheckRollup": { "state": "FAILURE" } } } ]
            }
        })
    }

    fn node(number: u64, updated_at: &str) -> Value {
        json!({
            "id": format!("PR_pr-{number}"),
            "number": number,
            "title": format!("PR {number}"),
            "url": format!("https://github.com/acme/api/pull/{number}"),
            "updatedAt": updated_at,
            "repository": { "nameWithOwner": "acme/api", "isArchived": false },
            "reviewRequests": { "totalCount": 0 },
            "latestOpinionatedReviews": { "nodes": [] }
        })
    }

    fn response_body(authored: Vec<Value>, review_requested: Vec<Value>) -> String {
        response_body_with_viewer(authored, review_requested, viewer_body())
    }

    /// The viewer as the query reads it: a stable node id and a login.
    fn viewer_body() -> Value {
        json!({ "id": "V_viewer", "login": "aki" })
    }

    fn response_body_with_viewer(
        authored: Vec<Value>,
        review_requested: Vec<Value>,
        viewer: Value,
    ) -> String {
        let mut viewer = viewer.as_object().cloned().unwrap_or_default();
        viewer.insert("pullRequests".to_string(), json!({ "nodes": authored }));
        json!({ "data": {
            "viewer": viewer,
            "reviewRequested": { "nodes": review_requested }
        } })
        .to_string()
    }

    /// The refresh result's identities, or a panic when it is not `Ok`.
    fn ok_identity(result: FetchResult) -> GithubSnapshotIdentity {
        match result {
            FetchResult::Ok { identity, .. } => identity,
            other => panic!("expected Ok, got {other:?}"),
        }
    }

    /// A row's key in the identity map, as rows spell the repository.
    fn pr_key(number: u64) -> PullRequestKey {
        PullRequestKey {
            provider: PullRequestProvider::Github,
            owner: "acme".to_ascii_lowercase(),
            repo: "api".to_ascii_lowercase(),
            number,
        }
    }

    /// The decisions one parsed row would expose, derived as the
    /// requirements spell them: nothing without a stable viewer, node id and
    /// author id where they are compared; Approve and Request-changes only
    /// for another author's review-requested row. The authorisation gate
    /// (task 2.3) moves this into the service once it exists.
    fn decisions_of(identity: &GithubSnapshotIdentity, number: u64) -> Option<RowCapability> {
        let viewer = identity.viewer.as_ref()?;
        let row = identity.prs.get(&pr_key(number))?;
        row.pr_node_id.as_ref()?;
        match row.provenance {
            GithubProvenance::Authored => Some(RowCapability::CommentOnly),
            GithubProvenance::ReviewRequested => {
                let author = row.author.as_ref()?;
                Some(if author.node_id == viewer.node_id {
                    RowCapability::CommentOnly
                } else {
                    RowCapability::All
                })
            }
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum RowCapability {
        CommentOnly,
        All,
    }

    fn row(id: u64) -> PullRequestSummary {
        row_from_node(&node(id, "2026-09-01T00:00:00Z")).unwrap()
    }

    fn ok_state(authored: Vec<PullRequestSummary>) -> GithubPullRequestsState {
        GithubPullRequestsState {
            status: PullRequestsStatus::Ok,
            stale: false,
            fetched_at_unix: Some(1_000),
            authored,
            review_requested: vec![row(9)],
            withheld: 2,
        }
    }

    fn no_headers() -> RateHeaders {
        RateHeaders::default()
    }

    fn limited(delay: Option<u64>, secondary: bool) -> FetchResult {
        FetchResult::RateLimited(RateLimit { delay, secondary })
    }

    fn ok_rows(result: &FetchResult) -> (Vec<u64>, Vec<u64>, u32) {
        match result {
            FetchResult::Ok {
                authored,
                review_requested,
                withheld,
                ..
            } => (
                authored.iter().map(|r| r.id).collect(),
                review_requested.iter().map(|r| r.id).collect(),
                *withheld,
            ),
            other => panic!("expected Ok, got {other:?}"),
        }
    }

    // ------------------------------------------------------------ the query

    #[test]
    fn the_query_is_a_read_only_constant() {
        let lowered = QUERY.to_ascii_lowercase();
        assert!(!lowered.contains("mutation"), "no mutation");
        assert!(!lowered.contains("subscription"), "no subscription");
        assert!(QUERY.contains("query SpecForgePullRequests"));
        assert!(QUERY.contains("reviewRequested: search(query: $reviews"));
        assert!(QUERY.contains("pullRequests(states: OPEN, first: 50"));
        assert!(QUERY.contains("orderBy: { field: UPDATED_AT, direction: DESC }"));
        assert!(QUERY.contains("authored: search(query: $authored"));
        assert!(QUERY.contains("type: ISSUE, first: 50"));
        // The stable identities the parser reads are requested. `author` is
        // the `Actor` interface, which has no `id` of its own — GitHub
        // refuses the whole query for `author { id }` — so the id is asked
        // of the `Node` every actor type also implements.
        assert!(
            QUERY.contains("author { login ... on Node { id } }"),
            "row author"
        );
        assert!(!QUERY.contains("author { id"), "Actor has no id field");
        assert!(QUERY.contains("id number"), "row node id");
        let operation = QUERY
            .split("query SpecForgePullRequests")
            .nth(1)
            .expect("the query operation")
            .to_string();
        assert!(operation.contains("viewer {"), "the viewer is read");
        assert!(operation.contains("\n    id\n"), "viewer node id");
        assert!(operation.contains("\n    login\n"), "viewer login");
        // Every row field the parser reads is requested.
        for field in [
            "number",
            "title",
            "url",
            "isDraft",
            "updatedAt",
            "nameWithOwner",
            "isArchived",
            "headRepository { nameWithOwner }",
            "headRefName",
            "baseRefName",
            "mergeable",
            "reviewRequests(first: 20) { totalCount }",
            "latestOpinionatedReviews(first: 20)",
            "reviewThreads(first: 100)",
            "statusCheckRollup { state }",
            "headRefOid",
            "totalCommentsCount",
            "commits(last: 1) { totalCount nodes {",
        ] {
            assert!(QUERY.contains(field), "{field}");
        }
    }

    /// The update signals cost no connection of their own
    /// (`github-pull-requests`: *GitHub Rows Carry Commit and Comment
    /// Signals*): the threads are read for their resolution alone, with no
    /// nested `comments` connection per thread, and the commit count shares
    /// the one `commits` connection the checks read.
    #[test]
    fn the_update_signals_add_no_connection() {
        assert!(QUERY.contains("reviewThreads(first: 100) { nodes { isResolved } }"));
        assert_eq!(
            QUERY.matches("comments").count(),
            0,
            "no comments connection"
        );
        assert_eq!(
            QUERY.matches("commits(").count(),
            1,
            "one commits connection"
        );
        // Only one of the two authored connections executes.
        assert!(QUERY.contains("DESC }) @skip(if: $filtered)"));
        assert!(QUERY.contains("first: 50) @include(if: $filtered)"));
        assert_eq!(
            QUERY.matches("first: ").count() + QUERY.matches("last: ").count(),
            7
        );
    }

    #[test]
    fn hidden_repositories_scope_both_searches_without_changing_graphql() {
        let default: Value = serde_json::from_str(&request_body(&BTreeSet::new())).unwrap();
        assert_eq!(default["query"], QUERY);
        assert_eq!(default["variables"]["filtered"], false);
        assert_eq!(
            default["variables"]["reviews"],
            "is:pr is:open archived:false review-requested:@me sort:updated-desc"
        );
        let result = fetch_snapshot_with(
            &["acme/app".into(), "org/lib".into()].into(),
            |_, body| {
                let request: Value = serde_json::from_str(&body).unwrap();
                assert_eq!(request["query"], QUERY);
                assert_eq!(
                    request["variables"],
                    json!({
                        "filtered": true,
                        "authored": "is:pr is:open archived:false author:@me sort:updated-desc -repo:acme/app -repo:org/lib",
                        "reviews": "is:pr is:open archived:false review-requested:@me sort:updated-desc -repo:acme/app -repo:org/lib"
                    })
                );
                Some(Reply {
                    status: 200,
                    headers: no_headers(),
                    body: Some(
                        json!({"data":{
                            "viewer": viewer_body(),
                            "authored": {"nodes":[node(7, "2026-09-01T00:00:00Z")]},
                            "reviewRequested": {"nodes":[]}
                        }})
                        .to_string(),
                    ),
                })
            },
            NOW,
        );
        assert_eq!(ok_rows(&result), (vec![7], vec![], 0));
    }

    // ------------------------------------------------------------ the token

    fn env_of(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let map: HashMap<String, String> = pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        move |name| map.get(name).cloned()
    }

    #[test]
    fn gh_token_wins_over_everything() {
        let env = env_of(&[("GH_TOKEN", "gh"), ("GITHUB_TOKEN", "github")]);
        let credential = resolve_credential(env, || {
            Some(GithubCredential::new(
                "stored".into(),
                CredentialSource::Legacy,
            ))
        })
        .unwrap();
        assert_eq!(credential.token(), "gh");
        assert_eq!(credential.context().source(), CredentialSource::Environment);
    }

    #[test]
    fn an_environment_token_never_reads_the_store() {
        for pairs in [[("GH_TOKEN", "gh")], [("GITHUB_TOKEN", "github")]] {
            let credential = resolve_credential(env_of(&pairs), || -> Option<GithubCredential> {
                panic!("an environment token must not read the credential store")
            });
            assert!(credential.is_some());
        }
    }

    #[test]
    fn an_empty_environment_reads_the_store_once() {
        let reads = std::cell::Cell::new(0);
        let credential =
            resolve_credential(env_of(&[("GH_TOKEN", ""), ("GITHUB_TOKEN", "")]), || {
                reads.set(reads.get() + 1);
                Some(GithubCredential::new(
                    "stored".into(),
                    CredentialSource::Secure,
                ))
            })
            .unwrap();
        assert_eq!(credential.token(), "stored");
        assert_eq!(reads.get(), 1);
    }

    #[test]
    fn an_empty_gh_token_falls_to_github_token() {
        let env = env_of(&[("GH_TOKEN", ""), ("GITHUB_TOKEN", "github")]);
        let credential = resolve_credential(env, || {
            Some(GithubCredential::new(
                "stored".into(),
                CredentialSource::Legacy,
            ))
        })
        .unwrap();
        assert_eq!(credential.token(), "github");
        assert_eq!(credential.context().source(), CredentialSource::Environment);
        let env = env_of(&[("GITHUB_TOKEN", "github")]);
        let credential = resolve_credential(env, || None).unwrap();
        assert_eq!(credential.token(), "github");
        assert_eq!(credential.context().source(), CredentialSource::Environment);
    }

    #[test]
    fn without_the_environment_the_stored_token_is_used() {
        let env = env_of(&[("GITHUB_TOKEN", "")]);
        let credential = resolve_credential(env, || {
            Some(GithubCredential::new(
                "stored".into(),
                CredentialSource::Legacy,
            ))
        })
        .unwrap();
        assert_eq!(credential.token(), "stored");
        assert_eq!(credential.context().source(), CredentialSource::Legacy);
    }

    #[test]
    fn with_no_source_there_is_no_token() {
        assert_eq!(resolve_credential(env_of(&[]), || None), None);
    }

    // ------------------------------------------------------------ rate limits

    #[test]
    fn rate_headers_parse_numbers_and_ignore_garbage() {
        assert_eq!(
            RateHeaders::from_raw(Some(" 30 "), Some("0"), Some("1800000600")),
            RateHeaders {
                retry_after: Some(30),
                remaining: Some(0),
                reset: Some(1_800_000_600),
            }
        );
        assert_eq!(
            RateHeaders::from_raw(Some("soon"), Some("-1"), None),
            RateHeaders::default()
        );
    }

    #[test]
    fn the_delay_prefers_retry_after_then_the_reset() {
        let both = RateHeaders {
            retry_after: Some(30),
            remaining: Some(0),
            reset: Some(NOW + 600),
        };
        assert_eq!(rate_limit_delay(&both, NOW), Some(30));
        let reset_only = RateHeaders {
            remaining: Some(0),
            reset: Some(NOW + 600),
            ..RateHeaders::default()
        };
        assert_eq!(rate_limit_delay(&reset_only, NOW), Some(600));
        let past = RateHeaders {
            remaining: Some(0),
            reset: Some(NOW - 5),
            ..RateHeaders::default()
        };
        assert_eq!(
            rate_limit_delay(&past, NOW),
            Some(0),
            "a passed reset is zero"
        );
        assert_eq!(rate_limit_delay(&RateHeaders::default(), NOW), None);
    }

    /// The reset dates the primary window: it only counts when that quota is
    /// spent. A secondary limit arrives with a reset too — often most of an
    /// hour away — and must fall back to the default instead.
    #[test]
    fn the_reset_counts_only_when_the_primary_quota_is_spent() {
        for remaining in [None, Some(1), Some(4_000)] {
            let headers = RateHeaders {
                remaining,
                reset: Some(NOW + 3_300),
                ..RateHeaders::default()
            };
            assert_eq!(
                rate_limit_delay(&headers, NOW),
                None,
                "remaining {remaining:?}"
            );
        }
        let secondary = RateHeaders {
            remaining: Some(4_000),
            reset: Some(NOW + 3_300),
            ..RateHeaders::default()
        };
        let body = r#"{"message":"You have exceeded a secondary rate limit."}"#;
        let result = github_verdict(403, &secondary, Some(body), NOW);
        assert_eq!(result, limited(None, true));
        let FetchResult::RateLimited(limit) = result else {
            unreachable!()
        };
        assert_eq!(
            backoff(limit.delay),
            Duration::from_secs(300),
            "the default, not 55 minutes"
        );
    }

    // ------------------------------------------------------------ the verdict

    #[test]
    fn a_401_is_unauthenticated() {
        assert_eq!(
            github_verdict(401, &no_headers(), None, NOW),
            FetchResult::Unauthenticated
        );
    }

    #[test]
    fn a_plain_403_is_a_credential_problem() {
        let headers = RateHeaders {
            remaining: Some(4_000),
            ..RateHeaders::default()
        };
        assert_eq!(
            github_verdict(
                403,
                &headers,
                Some(r#"{"message":"Must have admin rights"}"#),
                NOW
            ),
            FetchResult::Unauthenticated
        );
        assert_eq!(
            github_verdict(403, &no_headers(), None, NOW),
            FetchResult::Unauthenticated
        );
    }

    #[test]
    fn an_exhausted_quota_on_a_403_backs_off_until_the_reset() {
        let headers = RateHeaders {
            remaining: Some(0),
            reset: Some(NOW + 600),
            ..RateHeaders::default()
        };
        assert_eq!(
            github_verdict(403, &headers, Some("{}"), NOW),
            limited(Some(600), false)
        );
    }

    #[test]
    fn a_retry_after_on_a_403_or_429_is_a_rate_limit() {
        let headers = RateHeaders {
            retry_after: Some(45),
            remaining: Some(10),
            ..RateHeaders::default()
        };
        for status in [403, 429] {
            assert_eq!(
                github_verdict(status, &headers, None, NOW),
                limited(Some(45), false),
                "status {status}"
            );
        }
    }

    #[test]
    fn a_secondary_limit_named_only_in_the_body_is_a_rate_limit() {
        let headers = RateHeaders {
            remaining: Some(4_000),
            ..RateHeaders::default()
        };
        let body = r#"{"message":"You have exceeded a secondary rate limit. Please wait."}"#;
        assert_eq!(
            github_verdict(403, &headers, Some(body), NOW),
            limited(None, true)
        );
    }

    #[test]
    fn a_bare_429_is_rate_limited_without_a_hint() {
        assert_eq!(
            github_verdict(429, &no_headers(), None, NOW),
            limited(None, false)
        );
    }

    #[test]
    fn redirects_not_found_and_server_errors_are_transient() {
        for status in [301, 302, 304, 404, 500, 502, 503] {
            assert_eq!(
                github_verdict(status, &no_headers(), None, NOW),
                FetchResult::Transient,
                "status {status}"
            );
        }
    }

    #[test]
    fn a_2xx_without_a_body_is_unavailable() {
        assert_eq!(
            github_verdict(200, &no_headers(), None, NOW),
            FetchResult::Unavailable
        );
    }

    // ------------------------------------------------------------ the parser

    #[test]
    fn a_full_node_maps_every_field() {
        assert_eq!(
            row_from_node(&full_node()),
            Some(PullRequestSummary {
                id: 42,
                title: "Add the GitHub panel".to_string(),
                repo_full_name: "acme/specforge".to_string(),
                source_branch: "feature/github".to_string(),
                destination_branch: "main".to_string(),
                url: "https://github.com/acme/specforge/pull/42".to_string(),
                draft: true,
                updated_at_unix: 1_788_220_800,
                review: Some(ReviewSummary {
                    approvals: 1,
                    changes_requested: 1,
                    pending: 2,
                    viewer_approved: None,
                }),
                open_tasks: 0,
                author: Some("ada".to_string()),
                checks: Some(ChecksState::Failing),
                conflicting: true,
                unresolved_threads: 2,
                source_repo_full_name: "ada/specforge".to_string(),
                head_commit: Some("4b825dc642cb6eb9a060e54bf8d69288fbee4904".to_string()),
                commits: Some(6),
                comments: Some(11),
            })
        );
    }

    /// `github-pull-requests`: *A push moves the head*. Two commits move the
    /// head and raise the count by two; a reply raises the comment count.
    #[test]
    fn a_push_moves_the_head_and_raises_the_counts() {
        let before = row_from_node(&full_node()).unwrap();
        let mut n = full_node();
        n["headRefOid"] = json!("8d2ae6c0f2b9b8d1f2fb5c0f3e4a5b6c7d8e9f00");
        n["commits"]["totalCount"] = json!(8);
        n["totalCommentsCount"] = json!(12);
        let after = row_from_node(&n).unwrap();
        assert_ne!(after.head_commit, before.head_commit);
        assert_eq!(
            after.head_commit.as_deref(),
            Some("8d2ae6c0f2b9b8d1f2fb5c0f3e4a5b6c7d8e9f00")
        );
        assert_eq!((after.commits, after.comments), (Some(8), Some(12)));
    }

    /// A count GitHub does not report is absent, never zero; an empty or
    /// non-string head is no head.
    #[test]
    fn unreported_signals_stay_absent() {
        let bare = row(7);
        assert_eq!(
            (bare.head_commit, bare.commits, bare.comments),
            (None, None, None)
        );
        let mut n = full_node();
        n["headRefOid"] = json!("");
        n["totalCommentsCount"] = Value::Null;
        n["commits"] = json!({ "nodes": [] });
        let empty = row_from_node(&n).unwrap();
        assert_eq!(
            (empty.head_commit, empty.commits, empty.comments),
            (None, None, None)
        );
        n["headRefOid"] = json!(42);
        n["totalCommentsCount"] = json!("11");
        n["commits"]["totalCount"] = json!(-1);
        let odd = row_from_node(&n).unwrap();
        assert_eq!(
            (odd.head_commit, odd.commits, odd.comments),
            (None, None, None)
        );
        // Zero is a value GitHub reports, so it is kept.
        n["totalCommentsCount"] = json!(0);
        n["commits"]["totalCount"] = json!(0);
        let zero = row_from_node(&n).unwrap();
        assert_eq!((zero.commits, zero.comments), (Some(0), Some(0)));
    }

    #[test]
    fn signal_counts_beyond_u32_saturate() {
        let mut n = full_node();
        n["totalCommentsCount"] = json!(u64::from(u32::MAX) + 3);
        n["commits"]["totalCount"] = json!(u64::from(u32::MAX) + 9);
        let row = row_from_node(&n).unwrap();
        assert_eq!(
            (row.commits, row.comments),
            (Some(u32::MAX), Some(u32::MAX))
        );
    }

    #[test]
    fn the_authors_own_reviews_are_excluded() {
        let mut n = full_node();
        n["latestOpinionatedReviews"]["nodes"] = json!([
            { "state": "APPROVED", "author": { "login": "ada" } },
            { "state": "CHANGES_REQUESTED", "author": { "login": "ada" } },
            { "state": "APPROVED", "author": { "login": "grace" } }
        ]);
        let review = row_from_node(&n).unwrap().review.unwrap();
        assert_eq!(review.approvals, 1);
        assert_eq!(review.changes_requested, 0);
    }

    #[test]
    fn a_missing_review_input_gives_no_summary() {
        let mut without_requests = full_node();
        without_requests
            .as_object_mut()
            .unwrap()
            .remove("reviewRequests");
        assert_eq!(row_from_node(&without_requests).unwrap().review, None);
        let mut without_reviews = full_node();
        without_reviews
            .as_object_mut()
            .unwrap()
            .remove("latestOpinionatedReviews");
        assert_eq!(row_from_node(&without_reviews).unwrap().review, None);
    }

    #[test]
    fn every_rollup_maps_to_its_checks_state() {
        let with_rollup = |state: Value| {
            let mut n = full_node();
            n["commits"]["nodes"][0]["commit"]["statusCheckRollup"] = state;
            row_from_node(&n).unwrap().checks
        };
        assert_eq!(
            with_rollup(json!({ "state": "SUCCESS" })),
            Some(ChecksState::Passing)
        );
        assert_eq!(
            with_rollup(json!({ "state": "FAILURE" })),
            Some(ChecksState::Failing)
        );
        assert_eq!(
            with_rollup(json!({ "state": "ERROR" })),
            Some(ChecksState::Failing)
        );
        assert_eq!(
            with_rollup(json!({ "state": "PENDING" })),
            Some(ChecksState::Pending)
        );
        assert_eq!(
            with_rollup(json!({ "state": "EXPECTED" })),
            Some(ChecksState::Pending)
        );
        assert_eq!(with_rollup(Value::Null), None, "no checks ran");
        assert_eq!(with_rollup(json!({ "state": "SOMETHING_NEW" })), None);
    }

    /// A deleted fork reports `headRepository: null`: the row keeps its
    /// other fields and carries an empty head repository, which links
    /// nothing (`pull-request-worktree-links`: *A deleted fork links
    /// nothing*).
    #[test]
    fn a_null_head_repository_reads_as_empty() {
        let mut n = full_node();
        n["headRepository"] = Value::Null;
        let row = row_from_node(&n).unwrap();
        assert_eq!(row.source_repo_full_name, "");
        assert_eq!(row.repo_full_name, "acme/specforge");
        n.as_object_mut().unwrap().remove("headRepository");
        assert_eq!(row_from_node(&n).unwrap().source_repo_full_name, "");
        assert_eq!(
            row_from_node(&full_node()).unwrap().source_repo_full_name,
            "ada/specforge"
        );
    }

    #[test]
    fn only_a_known_conflict_is_conflicting() {
        let with_mergeable = |m: &str| {
            let mut n = full_node();
            n["mergeable"] = json!(m);
            row_from_node(&n).unwrap().conflicting
        };
        assert!(with_mergeable("CONFLICTING"));
        assert!(!with_mergeable("MERGEABLE"));
        assert!(
            !with_mergeable("UNKNOWN"),
            "an uncomputed mergeability is not a conflict"
        );
    }

    #[test]
    fn missing_optional_fields_default_rather_than_fail() {
        let bare = json!({ "number": 7 });
        let row = row_from_node(&bare).expect("a number is enough");
        assert_eq!(row.id, 7);
        assert_eq!(row.url, "");
        assert!(!row.draft);
        assert_eq!(row.updated_at_unix, 0);
        assert_eq!(row.review, None);
        assert_eq!(row.author, None);
        assert_eq!(row.checks, None);
        assert!(!row.conflicting);
        assert_eq!(row.unresolved_threads, 0);
        assert_eq!(row_from_node(&json!({ "title": "not a PR" })), None);
    }

    #[test]
    fn only_a_github_link_becomes_the_row_url() {
        for foreign in [
            "http://github.com/acme/api/pull/1",
            "https://evil.example/acme/api/pull/1",
            "file:///etc/passwd",
        ] {
            let mut n = full_node();
            n["url"] = json!(foreign);
            assert_eq!(row_from_node(&n).unwrap().url, "", "{foreign}");
        }
    }

    #[test]
    fn a_huge_count_saturates_instead_of_wrapping() {
        let mut n = full_node();
        n["reviewRequests"]["totalCount"] = json!(u64::from(u32::MAX) + 7);
        assert_eq!(row_from_node(&n).unwrap().review.unwrap().pending, u32::MAX);
    }

    #[test]
    fn both_lists_are_read_newest_first() {
        let result = parse_response(
            &response_body(
                vec![
                    node(1, "2026-09-01T00:00:00Z"),
                    node(2, "2026-09-03T00:00:00Z"),
                ],
                vec![node(3, "2026-09-02T00:00:00Z")],
            ),
            &no_headers(),
            NOW,
        );
        assert_eq!(ok_rows(&result), (vec![2, 1], vec![3], 0));
    }

    #[test]
    fn archived_repositories_are_excluded_from_both_lists() {
        let mut archived = node(1, "2026-09-01T00:00:00Z");
        archived["repository"]["isArchived"] = json!(true);
        let mut archived_review = node(3, "2026-09-01T00:00:00Z");
        archived_review["repository"]["isArchived"] = json!(true);
        let result = parse_response(
            &response_body(
                vec![archived, node(2, "2026-09-01T00:00:00Z")],
                vec![archived_review],
            ),
            &no_headers(),
            NOW,
        );
        assert_eq!(ok_rows(&result), (vec![2], vec![], 0));
    }

    #[test]
    fn a_review_request_on_an_authored_pull_request_is_listed_once() {
        let result = parse_response(
            &response_body(
                vec![node(1, "2026-09-01T00:00:00Z")],
                vec![
                    node(1, "2026-09-01T00:00:00Z"),
                    node(2, "2026-09-01T00:00:00Z"),
                ],
            ),
            &no_headers(),
            NOW,
        );
        assert_eq!(ok_rows(&result), (vec![1], vec![2], 0));
    }

    #[test]
    fn null_entries_are_withheld_and_counted() {
        let result = parse_response(
            &response_body(
                vec![Value::Null, node(1, "2026-09-01T00:00:00Z")],
                vec![Value::Null, Value::Null, node(2, "2026-09-01T00:00:00Z")],
            ),
            &no_headers(),
            NOW,
        );
        assert_eq!(ok_rows(&result), (vec![1], vec![2], 3));
        // Data alongside errors is still read.
        let with_errors = json!({
            "data": {
                "viewer": { "pullRequests": { "nodes": [null] } },
                "reviewRequested": { "nodes": [node(2, "2026-09-01T00:00:00Z")] }
            },
            "errors": [{ "type": "FORBIDDEN", "message": "Resource protected by organization SAML enforcement." }]
        })
        .to_string();
        assert_eq!(
            ok_rows(&parse_response(&with_errors, &no_headers(), NOW)),
            (vec![], vec![2], 1)
        );
    }

    // ---------------------------------------------- the identity context

    #[test]
    fn stable_identities_accompany_each_listed_row() {
        let identity = ok_identity(parse_response(
            &response_body(vec![full_node()], vec![node(7, "2026-09-01T00:00:00Z")]),
            &no_headers(),
            NOW,
        ));
        let viewer = identity.viewer.as_ref().unwrap();
        assert_eq!(viewer.node_id, "V_viewer");
        assert_eq!(viewer.login.as_deref(), Some("aki"));

        // The authored row: its own node id, and its author's stable ids.
        let authored = identity
            .prs
            .get(&PullRequestKey {
                provider: PullRequestProvider::Github,
                owner: "acme".to_ascii_lowercase(),
                repo: "specforge".to_ascii_lowercase(),
                number: 42,
            })
            .unwrap();
        assert_eq!(authored.pr_node_id.as_deref(), Some("PR_pr-42"));
        assert_eq!(authored.provenance, GithubProvenance::Authored);
        assert_eq!(authored.author.as_ref().unwrap().node_id, "U_ada");
        assert_eq!(
            authored.author.as_ref().unwrap().login.as_deref(),
            Some("ada")
        );

        // The review-requested row, keyed by its canonical repository.
        let requested = identity.prs.get(&pr_key(7)).unwrap();
        assert_eq!(requested.pr_node_id.as_deref(), Some("PR_pr-7"));
        assert_eq!(requested.provenance, GithubProvenance::ReviewRequested);

        // An absent row is no row.
        assert!(!identity.prs.contains_key(&pr_key(8)));
    }

    #[test]
    fn the_identity_of_a_row_in_both_lists_is_authored() {
        // A team the account belongs to requested on its own pull request:
        // the same row reaches both lists, is listed once, as authored, and
        // the identity map records the authored provenance, not the review
        // request's.
        let own = || {
            let mut row = node(1, "2026-09-01T00:00:00Z");
            row["author"] = json!({ "id": "V_viewer", "login": "aki" });
            row
        };
        let other = {
            let mut row = node(2, "2026-09-01T00:00:00Z");
            row["author"] = json!({ "id": "U_grace", "login": "grace" });
            row
        };
        let identity = ok_identity(parse_response(
            &response_body(vec![own()], vec![own(), other]),
            &no_headers(),
            NOW,
        ));
        assert_eq!(
            identity.prs.get(&pr_key(1)).unwrap().provenance,
            GithubProvenance::Authored
        );
        assert_eq!(decisions_of(&identity, 1), Some(RowCapability::CommentOnly));
        // A review-requested row by another author leaves every decision open.
        assert_eq!(decisions_of(&identity, 2), Some(RowCapability::All));
    }

    #[test]
    fn a_row_without_stable_ids_stays_readable_and_authorizes_nothing() {
        let mut bare = node(1, "2026-09-01T00:00:00Z");
        bare["id"] = json!("");
        let result = parse_response(&response_body(vec![bare], vec![]), &no_headers(), NOW);
        assert_eq!(ok_rows(&result), (vec![1], vec![], 0), "the row is there");
        assert_eq!(decisions_of(&ok_identity(result), 1), None, "no capability");
    }

    #[test]
    fn a_response_without_a_viewer_keeps_reads_and_sheds_capabilities() {
        let result = parse_response(
            &response_body_with_viewer(
                vec![node(1, "2026-09-01T00:00:00Z")],
                vec![node(2, "2026-09-01T00:00:00Z")],
                viewer_without_id(),
            ),
            &no_headers(),
            NOW,
        );
        assert_eq!(ok_rows(&result), (vec![1], vec![2], 0), "rows are readable");
        let identity = ok_identity(result);
        assert!(!identity.viewer.is_some());
        assert_eq!(decisions_of(&identity, 1), None);
        assert_eq!(decisions_of(&identity, 2), None);
    }

    fn viewer_without_id() -> Value {
        json!({ "login": "aki" })
    }

    #[test]
    fn the_viewer_never_reviews_their_own_review_requested_row() {
        // The author is the viewer, through the display-invisible node ids.
        let mut own = node(1, "2026-09-01T00:00:00Z");
        own["author"] = json!({ "id": "V_viewer", "login": "aki" });
        let identity = ok_identity(parse_response(
            &response_body(vec![], vec![own]),
            &no_headers(),
            NOW,
        ));
        assert_eq!(decisions_of(&identity, 1), Some(RowCapability::CommentOnly));
    }

    #[test]
    fn a_review_requested_row_without_an_author_node_id_authorizes_nothing() {
        let mut anonymous = node(1, "2026-09-01T00:00:00Z");
        anonymous["author"] = json!({ "login": "ada" });
        let identity = ok_identity(parse_response(
            &response_body(vec![], vec![anonymous]),
            &no_headers(),
            NOW,
        ));
        assert_eq!(decisions_of(&identity, 1), None);
    }

    #[test]
    fn a_rate_limit_in_the_body_backs_off_by_the_headers() {
        let headers = RateHeaders {
            remaining: Some(0),
            reset: Some(NOW + 900),
            ..RateHeaders::default()
        };
        let body =
            json!({ "errors": [{ "type": "RATE_LIMITED", "message": "API rate limit exceeded" }] })
                .to_string();
        assert_eq!(
            parse_response(&body, &headers, NOW),
            limited(Some(900), false)
        );
        // And through the verdict, as a 200.
        assert_eq!(
            github_verdict(200, &headers, Some(&body), NOW),
            limited(Some(900), false)
        );
        // A secondary limit reported the same way is read as one.
        let secondary = json!({ "errors": [{
            "type": "RATE_LIMITED",
            "message": "You have exceeded a secondary rate limit."
        }] })
        .to_string();
        assert_eq!(
            parse_response(&secondary, &headers, NOW),
            limited(Some(900), true)
        );
    }

    #[test]
    fn no_data_with_a_missing_scope_is_a_credential_problem() {
        let body =
            json!({ "data": null, "errors": [{ "type": "INSUFFICIENT_SCOPES" }] }).to_string();
        assert_eq!(
            parse_response(&body, &no_headers(), NOW),
            FetchResult::Unauthenticated
        );
    }

    #[test]
    fn no_usable_data_otherwise_is_unavailable() {
        for body in [
            "not json".to_string(),
            json!({ "data": null }).to_string(),
            json!({ "data": null, "errors": [{ "type": "SOMETHING" }] }).to_string(),
            json!({ "data": { "viewer": null, "reviewRequested": { "nodes": [] } } }).to_string(),
            json!({ "data": { "viewer": { "pullRequests": { "nodes": [] } } } }).to_string(),
        ] {
            assert_eq!(
                parse_response(&body, &no_headers(), NOW),
                FetchResult::Unavailable,
                "{body}"
            );
        }
    }

    // ------------------------------------------------------------ the fetch

    #[test]
    fn one_refresh_is_one_request_to_the_graphql_endpoint() {
        let calls = RefCell::new(Vec::new());
        let result = fetch_snapshot_with(
            &BTreeSet::new(),
            |url, body| {
                calls.borrow_mut().push((url.to_string(), body));
                Some(Reply {
                    status: 200,
                    headers: RateHeaders::default(),
                    body: Some(response_body(vec![], vec![])),
                })
            },
            NOW,
        );
        assert_eq!(ok_rows(&result), (vec![], vec![], 0));
        let calls = calls.into_inner();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].0, "https://api.github.com/graphql");
        assert_eq!(calls[0].1, request_body(&BTreeSet::new()));
    }

    #[test]
    fn a_transport_error_is_transient() {
        assert_eq!(
            fetch_snapshot_with(&BTreeSet::new(), |_, _| None, NOW),
            FetchResult::Transient
        );
    }

    /// The rate-limit headers are read off every reply, and a body only off
    /// the replies the verdict reads one from: a 2xx, a 403 and a 429.
    #[test]
    fn a_reply_reads_its_rate_headers_and_only_the_bodies_the_verdict_reads() {
        use crate::usage_http::test_response as response;

        let headers = [
            ("Retry-After", "30"),
            ("x-ratelimit-remaining", "0"),
            ("x-ratelimit-reset", "1800000600"),
        ];
        for status in [200, 299, 403, 429] {
            assert_eq!(
                Reply::read(response(status, &headers, "body")),
                Reply {
                    status,
                    headers: RateHeaders::from_raw(Some("30"), Some("0"), Some("1800000600")),
                    body: Some("body".to_string()),
                },
                "status {status}"
            );
        }
        for status in [302, 401, 404, 500] {
            let reply = Reply::read(response(status, &[], "body"));
            assert_eq!(
                (reply.status, reply.body),
                (status, None),
                "status {status}"
            );
            assert_eq!(reply.headers, RateHeaders::default());
        }
    }

    /// Every reply here echoes the token back — in an error message, a
    /// rate-limit body, a `RATE_LIMITED` error, alongside good data — the
    /// places a careless parser could copy text from into the state. None of
    /// it may surface in the snapshot, its `Debug` form, or its wire form
    /// (`github-pull-requests`: *GitHub Privacy and Safety*).
    #[test]
    fn no_outcome_carries_the_token() {
        let token = "ghp_super_secret_value";
        let with_errors = |data: Value| {
            json!({
                "data": data,
                "errors": [{ "type": "FORBIDDEN", "message": format!("token {token} is not authorised") }]
            })
            .to_string()
        };
        let replies: Vec<(u16, RateHeaders, Option<String>)> = vec![
            (
                200,
                RateHeaders::default(),
                Some(with_errors(json!({
                    "viewer": { "pullRequests": { "nodes": [full_node(), null] } },
                    "reviewRequested": { "nodes": [] }
                }))),
            ),
            (200, RateHeaders::default(), Some(with_errors(Value::Null))),
            (
                200,
                RateHeaders {
                    remaining: Some(0),
                    reset: Some(NOW + 60),
                    ..RateHeaders::default()
                },
                Some(
                    json!({ "errors": [{ "type": "RATE_LIMITED", "message": format!("limit for {token}") }] })
                        .to_string(),
                ),
            ),
            (
                401,
                RateHeaders::default(),
                Some(format!(r#"{{"message":"Bad credentials: {token}"}}"#)),
            ),
            (
                403,
                RateHeaders::default(),
                Some(format!(r#"{{"message":"{token} lacks access"}}"#)),
            ),
            (
                403,
                RateHeaders::default(),
                Some(format!(r#"{{"message":"secondary rate limit for {token}"}}"#)),
            ),
            (
                429,
                RateHeaders::default(),
                Some(format!("slow down, {token}")),
            ),
            (500, RateHeaders::default(), Some(format!("oops {token}"))),
        ];
        let mut prev = GithubPullRequestsState::disabled();
        for (status, headers, reply_body) in replies {
            let result = fetch_snapshot_with(
                &BTreeSet::new(),
                |_, _| {
                    Some(Reply {
                        status,
                        headers,
                        body: reply_body.clone(),
                    })
                },
                NOW,
            );
            let debug_result = format!("{result:?}");
            let state = next_state(&prev, result, NOW);
            let debug = format!("{state:?}");
            let wire = serde_json::to_string(&state).unwrap();
            for text in [&debug_result, &debug, &wire] {
                assert!(!text.contains(token), "status {status}: {text}");
            }
            prev = state;
        }
    }

    // ------------------------------------------------------------ the loop

    #[test]
    fn next_state_maps_each_outcome() {
        let prev = ok_state(vec![row(1)]);

        let ok = next_state(
            &prev,
            FetchResult::Ok {
                authored: vec![row(2)],
                review_requested: vec![],
                withheld: 1,
                identity: GithubSnapshotIdentity::default(),
            },
            5_000,
        );
        assert_eq!(ok.status, PullRequestsStatus::Ok);
        assert!(!ok.stale);
        assert_eq!(ok.fetched_at_unix, Some(5_000));
        assert_eq!(ok.authored, vec![row(2)]);
        assert!(ok.review_requested.is_empty());
        assert_eq!(ok.withheld, 1);

        let unauth = next_state(&prev, FetchResult::Unauthenticated, 5_000);
        assert_eq!(
            unauth,
            GithubPullRequestsState::status_only(PullRequestsStatus::Unauthenticated)
        );
        let unavailable = next_state(&prev, FetchResult::Unavailable, 5_000);
        assert_eq!(
            unavailable,
            GithubPullRequestsState::status_only(PullRequestsStatus::Unavailable)
        );

        for failure in [FetchResult::Transient, limited(Some(60), false)] {
            let stale = next_state(&prev, failure, 5_000);
            assert!(stale.stale);
            assert_eq!(stale.authored, prev.authored);
            assert_eq!(stale.fetched_at_unix, prev.fetched_at_unix);
        }
    }

    #[test]
    fn degrade_to_stale_keeps_both_lists_and_the_withheld_count() {
        let prev = ok_state(vec![row(1)]);
        let stale = degrade_to_stale(&prev);
        assert_eq!(
            stale,
            GithubPullRequestsState {
                stale: true,
                ..prev
            }
        );
    }

    #[test]
    fn degrade_to_stale_keeps_a_review_only_list() {
        // No authored rows, but a review request: still rows to keep.
        let prev = ok_state(vec![]);
        assert!(degrade_to_stale(&prev).stale);
    }

    #[test]
    fn degrade_to_stale_without_previous_rows_is_unavailable() {
        let empty = GithubPullRequestsState {
            review_requested: vec![],
            ..ok_state(vec![])
        };
        assert_eq!(
            degrade_to_stale(&empty),
            GithubPullRequestsState::status_only(PullRequestsStatus::Unavailable)
        );
        let unauth = GithubPullRequestsState::status_only(PullRequestsStatus::Unauthenticated);
        assert_eq!(
            degrade_to_stale(&unauth),
            GithubPullRequestsState::status_only(PullRequestsStatus::Unavailable)
        );
    }

    #[test]
    fn a_new_fetch_time_alone_is_not_news() {
        let prev = ok_state(vec![row(1)]);
        let refetched = GithubPullRequestsState {
            fetched_at_unix: Some(9_999),
            ..prev.clone()
        };
        assert!(!is_news(&prev, &refetched));
        let changed = GithubPullRequestsState {
            withheld: 3,
            ..prev.clone()
        };
        assert!(is_news(&prev, &changed));
        let restaled = GithubPullRequestsState {
            stale: true,
            ..prev.clone()
        };
        assert!(is_news(&prev, &restaled));
    }

    // ------------------------------------------- the credential and identity context

    /// A resolved secure credential's private context, by token.
    fn secure_context(token: &str) -> ResolvedCredentialContext {
        GithubCredential::new(token.to_string(), CredentialSource::Secure)
            .context()
            .clone()
    }

    /// An identity context carrying only one viewer, so equality can tell
    /// contexts apart.
    fn identity_with_viewer(node_id: &str) -> GithubSnapshotIdentity {
        GithubSnapshotIdentity {
            viewer: Some(GithubViewerIdentity {
                node_id: node_id.to_string(),
                login: None,
            }),
            prs: HashMap::new(),
        }
    }

    /// A fetch result whose rows are `authored` under no identity.
    fn fetch_ok(authored: Vec<PullRequestSummary>) -> FetchResult {
        FetchResult::Ok {
            authored,
            review_requested: vec![],
            withheld: 0,
            identity: GithubSnapshotIdentity::default(),
        }
    }

    fn watcher() -> WatcherManager {
        WatcherManager::new(Duration::from_millis(50))
    }

    #[test]
    fn a_fetch_stamps_the_credential_and_identity_it_read_with() {
        let handle = GithubPullRequestsHandle::new();
        let watcher = watcher();
        let identity = identity_with_viewer("V_1");
        adopt_refresh(
            &handle,
            &watcher,
            fetch_ok(vec![row(1)]),
            Some(secure_context("tok-a")),
            Some(identity.clone()),
            NOW,
        );
        let state = handle.get();
        assert_eq!(state.status, PullRequestsStatus::Ok);
        assert_eq!(
            handle.credential_context().unwrap(),
            secure_context("tok-a")
        );
        assert_eq!(handle.identity(), Some(identity.clone()));
        // An identical refresh under the same credential changes no private
        // context; its rows stay what credential A read.
        adopt_refresh(
            &handle,
            &watcher,
            fetch_ok(vec![row(1)]),
            Some(secure_context("tok-a")),
            Some(identity_with_viewer("V_1")),
            NOW + 120,
        );
        assert_eq!(handle.credential_context(), Some(secure_context("tok-a")));
        assert_eq!(handle.identity(), Some(identity));
    }

    #[test]
    fn a_failed_refresh_under_a_new_credential_stamps_nothing_new() {
        let handle = GithubPullRequestsHandle::new();
        let watcher = watcher();
        adopt_refresh(
            &handle,
            &watcher,
            fetch_ok(vec![row(1)]),
            Some(secure_context("tok-a")),
            Some(identity_with_viewer("V_1")),
            NOW,
        );
        // Transient under credential B: the rows are stale, and stay exactly
        // what credential A read. Nothing of B's is stamped.
        adopt_refresh(
            &handle,
            &watcher,
            FetchResult::Transient,
            Some(secure_context("tok-b")),
            Some(identity_with_viewer("V_2")),
            NOW + 1,
        );
        assert!(handle.get().stale);
        assert_eq!(handle.credential_context(), Some(secure_context("tok-a")));
        assert_eq!(handle.identity(), Some(identity_with_viewer("V_1")));
        // An unauthenticated outcome clears both: stale rows keep their
        // fetching credential, any other transition sheds it.
        adopt_refresh(
            &handle,
            &watcher,
            FetchResult::Unauthenticated,
            None,
            None,
            NOW + 2,
        );
        assert!(handle.credential_context().is_none());
        assert!(handle.identity().is_none());
    }

    /// A refresh whose rows read the same as the current ones still stamps
    /// the credential and the identities it read with: the gate trusts the
    /// context the current rows were fetched under, so a rotated credential
    /// or a newly-read identity is adopted even when no row changed. A
    /// refresh that changes nothing at all reports no change.
    #[test]
    fn an_unchanged_rows_refresh_still_stamps_a_new_credential_or_identity() {
        let handle = GithubPullRequestsHandle::new();
        let watcher = watcher();
        assert!(adopt_refresh(
            &handle,
            &watcher,
            fetch_ok(vec![row(1)]),
            Some(secure_context("tok-a")),
            Some(identity_with_viewer("V_1")),
            NOW,
        ));
        // The very same refresh again: nothing to adopt.
        assert!(!adopt_refresh(
            &handle,
            &watcher,
            fetch_ok(vec![row(1)]),
            Some(secure_context("tok-a")),
            Some(identity_with_viewer("V_1")),
            NOW,
        ));
        // The same rows under a rotated credential: stamped.
        assert!(adopt_refresh(
            &handle,
            &watcher,
            fetch_ok(vec![row(1)]),
            Some(secure_context("tok-b")),
            Some(identity_with_viewer("V_1")),
            NOW,
        ));
        assert_eq!(handle.credential_context(), Some(secure_context("tok-b")));
        assert_eq!(handle.identity(), Some(identity_with_viewer("V_1")));
        // The same rows under the same credential, read with a new viewer
        // identity: stamped.
        assert!(adopt_refresh(
            &handle,
            &watcher,
            fetch_ok(vec![row(1)]),
            Some(secure_context("tok-b")),
            Some(identity_with_viewer("V_2")),
            NOW,
        ));
        assert_eq!(handle.credential_context(), Some(secure_context("tok-b")));
        assert_eq!(handle.identity(), Some(identity_with_viewer("V_2")));
    }

    /// The review runner names its pending review by the node id a fresh
    /// snapshot read for the row under its credential, and by nothing
    /// else: a stale snapshot, one read under no credential or with no
    /// identities, an unlisted row and a row without a node id each name
    /// none.
    #[test]
    fn the_trusted_node_id_is_the_fresh_rows_own() {
        let handle = GithubPullRequestsHandle::new();
        let key = pr_key(7);
        let identity =
            GithubSnapshotIdentity::for_service_tests("V_viewer", &key, "PR_node7", "U_ada");
        let fresh = ok_state(vec![row(7)]);
        handle.set_with_context(
            fresh.clone(),
            Some(secure_context("tok-a")),
            Some(identity.clone()),
        );
        assert_eq!(
            handle.trusted_pr_node_id(&key),
            Some("PR_node7".to_string())
        );
        assert_eq!(handle.trusted_pr_node_id(&pr_key(8)), None, "unlisted");

        let dir = tempfile::tempdir().unwrap();
        let settings = SettingsStore::load(dir.path().join("settings.json"));
        settings
            .set_repository_visibility("github/acme/api", false)
            .unwrap();
        handle.sync_hidden(&settings);
        assert_eq!(handle.trusted_pr_node_id(&key), None, "hidden");
        settings
            .set_repository_visibility("github/acme/api", true)
            .unwrap();
        handle.sync_hidden(&settings);
        assert_eq!(handle.trusted_pr_node_id(&key), None, "awaiting refresh");

        handle.set_with_context(
            GithubPullRequestsState {
                stale: true,
                ..fresh.clone()
            },
            Some(secure_context("tok-a")),
            Some(identity.clone()),
        );
        assert_eq!(handle.trusted_pr_node_id(&key), None, "stale");

        handle.set_with_context(fresh.clone(), None, Some(identity.clone()));
        assert_eq!(handle.trusted_pr_node_id(&key), None, "no credential");

        handle.set_with_context(fresh.clone(), Some(secure_context("tok-a")), None);
        assert_eq!(handle.trusted_pr_node_id(&key), None, "no identities");

        let mut nodeless = identity;
        nodeless.prs.get_mut(&key).unwrap().pr_node_id = None;
        handle.set_with_context(fresh, Some(secure_context("tok-a")), Some(nodeless));
        assert_eq!(handle.trusted_pr_node_id(&key), None, "no node id");
    }

    #[test]
    fn a_tiny_interval_is_floored_at_sixty_seconds() {
        assert_eq!(refresh_interval(5), Duration::from_secs(60));
        assert_eq!(refresh_interval(60), Duration::from_secs(60));
        assert_eq!(refresh_interval(600), Duration::from_secs(600));
    }

    #[test]
    fn a_rate_limit_backs_off_by_its_delay_or_five_minutes() {
        assert_eq!(backoff(Some(600)), Duration::from_secs(600));
        assert_eq!(backoff(None), Duration::from_secs(300));
    }

    /// A hostile or corrupt header cannot push the backoff past an hour — so
    /// `now + backoff(..)` in the loop can never overflow and panic the thread.
    #[test]
    fn a_backoff_is_capped_at_an_hour() {
        assert_eq!(backoff(Some(3_600)), Duration::from_secs(3_600));
        assert_eq!(backoff(Some(3_601)), Duration::from_secs(3_600));
        assert_eq!(backoff(Some(u64::MAX)), Duration::from_secs(3_600));
        let hostile = RateHeaders::from_raw(Some("18446744073709551615"), None, None);
        let delay = rate_limit_delay(&hostile, NOW);
        assert!(Instant::now().checked_add(backoff(delay)).is_some());
    }

    #[test]
    fn a_refresh_is_due_after_the_interval_and_outside_a_deadline() {
        let t0 = Instant::now();
        let interval = Duration::from_secs(120);
        assert!(refresh_due(None, false, interval, t0), "the first refresh");
        assert!(!refresh_due(
            Some(t0),
            false,
            interval,
            t0 + Duration::from_secs(119)
        ));
        assert!(refresh_due(Some(t0), false, interval, t0 + interval));
        assert!(!refresh_due(Some(t0), true, interval, t0 + interval));
        assert!(!refresh_due(None, true, interval, t0));
    }

    // ------------------------------------------------------------ the limits

    const SECONDARY_BODY: &str = r#"{"message":"You have exceeded a secondary rate limit. Please wait a few minutes before you try again."}"#;
    const PRIMARY_BODY: &str = r#"{"message":"API rate limit exceeded for user ID 1."}"#;

    /// `Retry-After`, `x-ratelimit-remaining` and `x-ratelimit-reset`.
    fn headers(retry: Option<u64>, remaining: Option<u64>, reset: Option<u64>) -> RateHeaders {
        RateHeaders {
            retry_after: retry,
            remaining,
            reset,
        }
    }

    /// A `Retry-After` alone.
    fn retry_after(secs: u64) -> RateHeaders {
        headers(Some(secs), None, None)
    }

    /// What a rate-limited reply to `request` leaves on the provider, as the
    /// poller and the detail reads record it.
    fn record(
        limits: &GithubLimits,
        request: GithubRequest,
        status: u16,
        headers: RateHeaders,
        body: Option<&str>,
    ) {
        let limit = rate_limited_reply(status, &headers, body, NOW).expect("a rate-limited reply");
        limits.rate_limited(request, limit, NOW);
    }

    fn deadlines(graphql: u64, rest: u64) -> GithubDeadlines {
        GithubDeadlines { graphql, rest }
    }

    /// Whether the poller refreshes `elapsed` seconds after a reply at `NOW`,
    /// its last refresh having run then, at the 120-second default interval.
    fn poller_due(limits: &GithubLimits, elapsed: u64) -> bool {
        let then = Instant::now();
        refresh_due(
            Some(then),
            limits.holds_poller(NOW + elapsed),
            refresh_interval(120),
            then + Duration::from_secs(elapsed),
        )
    }

    fn deferred_until(admission: Admission<GithubDeadlines>) -> Option<u64> {
        match admission {
            Admission::Deferred { until } => Some(until),
            _ => None,
        }
    }

    fn permit(admission: Admission<GithubDeadlines>) -> DetailPermit<GithubDeadlines> {
        match admission {
            Admission::Admitted(permit) => permit,
            other => panic!("expected the read to be admitted, got {other:?}"),
        }
    }

    #[test]
    fn a_query_sets_graphql_a_files_request_rest_and_a_secondary_limit_both() {
        assert_eq!(deadlines_set(Query, false), (true, false));
        assert_eq!(deadlines_set(Files, false), (false, true));
        assert_eq!(deadlines_set(Query, true), (true, true));
        assert_eq!(deadlines_set(Files, true), (true, true));
    }

    #[test]
    fn only_a_429_or_a_signalled_403_is_a_rate_limit() {
        assert_eq!(
            rate_limited_reply(429, &no_headers(), None, NOW),
            Some(RateLimit {
                delay: None,
                secondary: false
            })
        );
        assert_eq!(
            rate_limited_reply(403, &no_headers(), Some(SECONDARY_BODY), NOW),
            Some(RateLimit {
                delay: None,
                secondary: true
            })
        );
        assert_eq!(
            rate_limited_reply(403, &headers(None, Some(0), Some(NOW + 60)), None, NOW),
            Some(RateLimit {
                delay: Some(60),
                secondary: false
            })
        );
        assert_eq!(
            rate_limited_reply(403, &retry_after(30), None, NOW),
            Some(RateLimit {
                delay: Some(30),
                secondary: false
            })
        );
        for status in [200, 302, 401, 404, 500] {
            assert_eq!(
                rate_limited_reply(
                    status,
                    &headers(Some(30), Some(0), None),
                    Some(SECONDARY_BODY),
                    NOW
                ),
                None,
                "status {status}"
            );
        }
        assert_eq!(
            rate_limited_reply(403, &headers(None, Some(10), None), Some("{}"), NOW),
            None,
            "a 403 without a signal is a credential problem"
        );
    }

    /// `github-pull-requests`: *A detail query's rate limit holds the poller*.
    #[test]
    fn a_detail_querys_rate_limit_holds_the_poller() {
        let limits = GithubLimits::new();
        record(&limits, Query, 429, retry_after(600), None);
        assert_eq!(limits.deadlines(), deadlines(NOW + 600, 0));
        for elapsed in [120, 240, 599] {
            assert!(!poller_due(&limits, elapsed), "{elapsed} s after the reply");
        }
        assert!(poller_due(&limits, 600));
    }

    /// `github-pull-requests`: *A secondary limit on a files request holds the
    /// poller*.
    #[test]
    fn a_secondary_limit_on_a_files_request_sets_both_deadlines() {
        let limits = GithubLimits::new();
        record(
            &limits,
            Files,
            403,
            headers(None, Some(4_000), None),
            Some(SECONDARY_BODY),
        );
        assert_eq!(limits.deadlines(), deadlines(NOW + 300, NOW + 300));
        assert!(!poller_due(&limits, 299));
        assert!(poller_due(&limits, 300));
    }

    /// `github-pull-requests`: *A spent REST quota does not hold the poller*.
    /// The `x-ratelimit-resource: core` header the reply carries is not read:
    /// the deadline it sets does not depend on it.
    #[test]
    fn a_spent_rest_quota_sets_only_the_rest_deadline() {
        let limits = GithubLimits::new();
        record(
            &limits,
            Files,
            403,
            headers(None, Some(0), Some(NOW + 900)),
            Some(PRIMARY_BODY),
        );
        assert_eq!(limits.deadlines(), deadlines(0, NOW + 900));
        assert!(poller_due(&limits, 120), "the poller keeps its interval");
        // Detail reads wait it out, to the second.
        assert_eq!(
            deferred_until(admit_or_fail(&limits, true, NOW + 899)),
            Some(NOW + 900)
        );
        drop(permit(admit_or_fail(&limits, true, NOW + 900)));
    }

    /// `pull-request-viewer`: *A files 429 without a resource header sets the
    /// REST deadline*, with or without the primary limit's headers beside it.
    #[test]
    fn a_files_429_without_a_secondary_limit_sets_only_the_rest_deadline() {
        for (headers, body) in [
            (headers(Some(120), Some(4_000), None), Some(PRIMARY_BODY)),
            (retry_after(120), None),
        ] {
            let limits = GithubLimits::new();
            record(&limits, Files, 429, headers, body);
            assert_eq!(limits.deadlines(), deadlines(0, NOW + 120), "{headers:?}");
            assert!(poller_due(&limits, 120), "{headers:?}");
            assert!(!limits.holds_poller(NOW));
        }
    }

    #[test]
    fn a_deadline_is_never_more_than_an_hour_ahead() {
        for request in [Query, Files] {
            for (secs, ahead) in [(3_600, 3_600), (3_601, 3_600), (7_200, 3_600)] {
                let limits = GithubLimits::new();
                record(&limits, request, 429, retry_after(secs), None);
                assert_eq!(
                    limits.deadlines().held_until(),
                    NOW + ahead,
                    "{request:?}, Retry-After: {secs}"
                );
            }
        }
    }

    /// A shorter delay never cuts short a longer deadline still holding.
    #[test]
    fn a_deadline_only_ever_moves_later() {
        let limits = GithubLimits::new();
        record(&limits, Query, 429, retry_after(900), None);
        record(&limits, Files, 403, retry_after(60), Some(SECONDARY_BODY));
        assert_eq!(limits.deadlines(), deadlines(NOW + 900, NOW + 60));
        record(&limits, Query, 429, retry_after(1_200), None);
        assert_eq!(limits.deadlines(), deadlines(NOW + 1_200, NOW + 60));
    }

    #[test]
    fn the_poller_waits_until_exactly_the_graphql_deadline() {
        let limits = GithubLimits::new();
        assert!(!limits.holds_poller(NOW), "no deadline set");
        record(&limits, Query, 429, retry_after(300), None);
        assert!(limits.holds_poller(NOW + 299));
        assert!(!limits.holds_poller(NOW + 300));
    }

    /// `github-pull-requests`: *The poller's rate limit holds the detail
    /// reads* — a new read, and the next request of one already admitted.
    #[test]
    fn the_pollers_rate_limit_holds_detail_reads() {
        let limits = GithubLimits::new();
        let in_flight = permit(admit_or_fail(&limits, true, NOW - 5));
        let FetchResult::RateLimited(limit) = github_verdict(429, &retry_after(300), None, NOW)
        else {
            panic!("the poller's 429 is a rate limit");
        };
        limits.rate_limited(Query, limit, NOW);

        assert_eq!(in_flight.request(NOW + 299), Err(NOW + 300));
        drop(in_flight);
        assert_eq!(
            deferred_until(admit_or_fail(&limits, true, NOW + 299)),
            Some(NOW + 300)
        );
        let read = permit(admit_or_fail(&limits, true, NOW + 300));
        assert_eq!(read.request(NOW + 300), Ok(()));
    }

    /// `pull-request-viewer`: *A spent budget never stalls the panel*.
    #[test]
    fn a_spent_budget_defers_detail_reads_and_leaves_the_poller_due() {
        let limits = GithubLimits::new();
        assert_eq!(limits.budget(), DETAIL_BUDGET);
        let read = permit(admit_or_fail(&limits, true, NOW));
        for second in 0..DETAIL_BUDGET as u64 {
            assert_eq!(read.request(NOW + second), Ok(()));
        }
        drop(read);
        let later = NOW + DETAIL_BUDGET as u64;
        assert_eq!(
            deferred_until(admit_or_fail(&limits, true, later)),
            Some(NOW + 3_600),
            "a read becomes possible when the first request leaves the hour"
        );
        assert_eq!(
            limits.deadlines(),
            GithubDeadlines::default(),
            "no deadline"
        );
        assert!(!limits.holds_poller(later));
        assert!(poller_due(&limits, 120));
    }

    #[test]
    fn the_budget_is_a_tenth_of_the_rest_quota_and_fits_the_largest_reads() {
        assert_eq!(DETAIL_BUDGET * 10, 5_000);
        assert_eq!(DETAIL_MAX_REQUESTS, 21);
        assert_eq!(
            DETAIL_BUDGET / DETAIL_MAX_REQUESTS,
            23,
            "the largest reads an hour"
        );
    }

    /// `github-pull-requests`: *GitHub Polling With Caching and Backoff*, the
    /// tick rule for a provider enabled inside its GraphQL deadline.
    #[test]
    fn an_enabled_tick_inside_the_graphql_deadline_publishes_unavailable() {
        let watcher = WatcherManager::new(Duration::from_millis(50));
        let mut events = watcher.subscribe();
        let handle = GithubPullRequestsHandle::new();
        let limits = GithubLimits::new();
        let announced = |events: &mut tokio::sync::broadcast::Receiver<CacheEvent>| {
            matches!(events.try_recv(), Ok(CacheEvent::GithubPullRequestsUpdated))
        };

        assert!(!publish_held_unavailable(&handle, &watcher, &limits, NOW));
        // A REST deadline never holds the poller, so it publishes nothing.
        record(&limits, Files, 429, retry_after(600), None);
        assert!(!publish_held_unavailable(&handle, &watcher, &limits, NOW));
        assert_eq!(handle.get(), GithubPullRequestsState::disabled());
        assert!(!announced(&mut events));

        record(&limits, Query, 429, retry_after(1_200), None);
        assert!(publish_held_unavailable(
            &handle,
            &watcher,
            &limits,
            NOW + 1
        ));
        assert_eq!(
            handle.get(),
            GithubPullRequestsState::status_only(PullRequestsStatus::Unavailable)
        );
        assert!(announced(&mut events));
        // Published once: the next tick inside the deadline changes nothing.
        assert!(!publish_held_unavailable(
            &handle,
            &watcher,
            &limits,
            NOW + 2
        ));
        assert!(!announced(&mut events));
        // Rows already shown are never replaced by it.
        handle.set(ok_state(vec![row(1)]));
        assert!(!publish_held_unavailable(
            &handle,
            &watcher,
            &limits,
            NOW + 3
        ));
        assert_eq!(handle.get(), ok_state(vec![row(1)]));
        // At the deadline it lets go, and the first refresh reads.
        handle.set(GithubPullRequestsState::disabled());
        assert!(!publish_held_unavailable(
            &handle,
            &watcher,
            &limits,
            NOW + 1_200
        ));
        assert!(!announced(&mut events));
    }

    /// `github-pull-requests`: *A detail read's failure leaves the snapshot
    /// unchanged*. Only a rate limit is the provider's to share; a detail
    /// query's 401 or a files 404 is the read's own outcome, so it reaches
    /// neither the deadlines nor the snapshot the poller keeps.
    #[test]
    fn a_detail_reads_401_or_404_leaves_the_snapshot_and_the_deadlines_alone() {
        let handle = GithubPullRequestsHandle::new();
        let fresh = ok_state(vec![row(1)]);
        handle.set(fresh.clone());
        let limits = GithubLimits::new();
        for status in [401, 404] {
            assert_eq!(
                rate_limited_reply(
                    status,
                    &no_headers(),
                    Some(r#"{"message":"Bad credentials"}"#),
                    NOW
                ),
                None,
                "status {status}"
            );
        }
        assert_eq!(handle.get(), fresh);
        assert!(!handle.get().stale);
        assert_eq!(limits.deadlines(), GithubDeadlines::default());
        assert!(poller_due(&limits, 120));
    }

    #[test]
    fn the_handle_starts_disabled_and_serves_what_was_set() {
        let handle = GithubPullRequestsHandle::new();
        assert_eq!(handle.get(), GithubPullRequestsState::disabled());
        let state = ok_state(vec![row(1)]);
        handle.clone().set(state.clone());
        assert_eq!(handle.get(), state);
    }

    #[test]
    fn rows_iterates_authored_then_review_requested() {
        let state = ok_state(vec![row(1), row(2)]);
        assert_eq!(
            state.rows().map(|r| r.id).collect::<Vec<_>>(),
            vec![1, 2, 9]
        );
    }

    /// The snapshot's authorisation context (`pull-request-actions`: *Current
    /// State Authorises Every Draft and Submission Boundary*): only a fresh,
    /// non-stale snapshot read under a credential answers; the row the
    /// canonical key lists is trusted only with a stable viewer and its own
    /// node id, and a key nothing lists names no row.
    #[test]
    fn the_snapshot_context_trusts_a_row_only_with_every_stable_id() {
        use crate::review_actions::{RowProvenance, SnapshotRow};

        let credential = GithubCredential::new("tok-ctx".to_string(), CredentialSource::Secure)
            .context()
            .clone();
        let handle = GithubPullRequestsHandle::new();
        handle.set_with_context(
            ok_state(vec![row(7)]),
            Some(credential.clone()),
            Some(GithubSnapshotIdentity::for_service_tests(
                "U_viewer",
                &pr_key(7),
                "PR_node7",
                "U_author",
            )),
        );

        let context = handle.authorisation_context(&pr_key(7)).unwrap();
        assert_eq!(
            context.fingerprint,
            credential.fingerprint().action_digest()
        );
        assert_eq!(context.actor.as_deref(), Some("U_viewer"));
        assert_eq!(
            context.row,
            Some(SnapshotRow::Trusted {
                provenance: RowProvenance::ReviewRequested,
                author: Some("U_author".to_string()),
            })
        );

        // A listed row without a stable pull-request node id trusts nothing,
        // and a key the snapshot does not list names no row at all.
        let anonymous = GithubSnapshotIdentity {
            viewer: Some(GithubViewerIdentity {
                node_id: "U_viewer".to_string(),
                login: None,
            }),
            prs: HashMap::from([(
                pr_key(8),
                GithubPrIdentity {
                    pr_node_id: None,
                    author: None,
                    provenance: GithubProvenance::Authored,
                },
            )]),
        };
        handle.set_with_context(
            ok_state(vec![row(8)]),
            Some(credential.clone()),
            Some(anonymous),
        );
        assert_eq!(
            handle.authorisation_context(&pr_key(8)).unwrap().row,
            Some(SnapshotRow::Untrusted)
        );
        assert_eq!(handle.authorisation_context(&pr_key(9)).unwrap().row, None);

        // A stale snapshot answers nothing; then so does one read under no
        // credential at all.
        handle.set_with_context(
            degrade_to_stale(&handle.get()),
            Some(credential.clone()),
            Some(GithubSnapshotIdentity::for_service_tests(
                "U_viewer",
                &pr_key(7),
                "PR_node7",
                "U_author",
            )),
        );
        assert_eq!(handle.authorisation_context(&pr_key(7)), None);
        handle.set_with_context(ok_state(vec![row(7)]), None, handle.identity());
        assert_eq!(handle.authorisation_context(&pr_key(7)), None);
    }

    /// An authored row with every stable id is trusted as authored, its
    /// author named only when the reply named one.
    #[test]
    fn the_snapshot_context_names_an_authored_rows_provenance() {
        use crate::review_actions::{RowProvenance, SnapshotRow};

        let credential = GithubCredential::new("tok-ctx".to_string(), CredentialSource::Secure)
            .context()
            .clone();
        let handle = GithubPullRequestsHandle::new();
        handle.set_with_context(
            ok_state(vec![row(7)]),
            Some(credential),
            Some(GithubSnapshotIdentity {
                viewer: Some(GithubViewerIdentity {
                    node_id: "U_viewer".to_string(),
                    login: None,
                }),
                prs: HashMap::from([(
                    pr_key(7),
                    GithubPrIdentity {
                        pr_node_id: Some("PR_node7".to_string()),
                        author: None,
                        provenance: GithubProvenance::Authored,
                    },
                )]),
            }),
        );
        assert_eq!(
            handle.authorisation_context(&pr_key(7)).unwrap().row,
            Some(SnapshotRow::Trusted {
                provenance: RowProvenance::Authored,
                author: None,
            })
        );
    }

    /// A default handle and default limits are the fresh ones: a disabled
    /// snapshot under no credential, and no deadline holding anything.
    #[test]
    fn the_defaults_are_a_disabled_snapshot_and_unheld_limits() {
        let handle = GithubPullRequestsHandle::default();
        assert_eq!(handle.get(), GithubPullRequestsState::disabled());
        assert_eq!(handle.identity(), None);
        assert_eq!(handle.authorisation_context(&pr_key(7)), None);

        let limits = GithubLimits::default();
        assert_eq!(limits.deadlines(), deadlines(0, 0));
        assert!(!limits.holds_poller(0));
        assert!(matches!(
            admit_or_fail(&limits, true, NOW),
            Admission::Admitted(_)
        ));
    }

    /// A node that is no pull request — it names no number — is neither a
    /// row nor an identity nor a withheld entry, and one that names its
    /// number but no repository is a row no identity can key.
    #[test]
    fn a_node_without_a_number_or_a_repository_is_skipped_where_it_cannot_be_read() {
        let mut unkeyed = node(2, "2026-09-02T00:00:00Z");
        unkeyed.as_object_mut().unwrap().remove("repository");
        let body = response_body(
            vec![
                json!({ "title": "not a pull request" }),
                node(1, "2026-09-01T00:00:00Z"),
                unkeyed,
            ],
            vec![],
        );
        let result = fetch_snapshot_with(
            &BTreeSet::new(),
            |_, _| {
                Some(Reply {
                    status: 200,
                    headers: no_headers(),
                    body: Some(body.clone()),
                })
            },
            NOW,
        );
        let (mut authored, review_requested, withheld) = ok_rows(&result);
        authored.sort_unstable();
        assert_eq!(
            (authored, review_requested, withheld),
            (vec![1, 2], vec![], 0)
        );
        let identity = ok_identity(result);
        assert_eq!(
            identity.prs.keys().collect::<Vec<_>>(),
            vec![&pr_key(1)],
            "only the row that names its repository is keyed"
        );
    }

    /// A reviews connection whose nodes are no array gives no summary,
    /// like a missing one.
    #[test]
    fn a_reviews_connection_typed_otherwise_gives_no_summary() {
        let mut n = full_node();
        n["latestOpinionatedReviews"]["nodes"] = json!({});
        assert_eq!(row_from_node(&n).unwrap().review, None);
        n["latestOpinionatedReviews"]["nodes"] = json!([]);
        assert!(row_from_node(&n).unwrap().review.is_some());
    }
}
