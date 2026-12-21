//! Opt-in BitBucket pull-request tracking.
//!
//! Lists the open pull requests the configured account authored across every
//! workspace it belongs to, for the desktop app and the browser skin to render
//! as a side-pane panel (the `bitbucket-pull-requests` capability). The read
//! recipe is a port of the artifex CLI's `af bb pr mine` (design D3); the poll
//! loop is a twin of `crate::quota`'s (design D1).
//!
//! Everything is gated behind the `bitbucket.enabled` setting: with the feature
//! off, no credential is read and no request is made. The credential travels
//! only to `https://api.bitbucket.org`, only in the `Authorization` header that
//! `usage_http::Auth` builds, never through an ambient proxy (`usage_http::get`
//! pins `proxy(None)`), and is never formatted into any other string.
//!
//! A failed refresh says why, in two places and no more
//! (`bitbucket-pull-requests`: *Unavailable and Stale Snapshots Carry a
//! Reason*, *Failures Are Reported on Standard Error*). The snapshot carries
//! the reason from a closed set, [`UnavailableReason`], and never any text. The
//! poll loop writes one line to standard error when the reason changes, naming
//! the failed request by its path template ([`Request::template`]), never by
//! its URL, and adding only the TLS or I/O error's own message. A 401, or a
//! 403 on an account request, is reported the same way although its snapshot
//! is unauthenticated and carries no reason, and a successful refresh writes
//! one line per status for the workspaces it skipped.
//!
//! The pure parts — URL building, credential resolution, the account
//! identifier, the parsers, the review summary, the merge, the state
//! transitions and the refresh schedule — are separate functions with their
//! own tests, so the mutation gate has assertions to catch. The loop itself is
//! thin, and runs on a plain `std::thread` like the quota pollers so the app
//! layer stays runtime-agnostic.
//!
//! The rate-limit deadline is the provider's, not the loop's: the poller
//! shares [`BitbucketLimits`] with the pull-request viewer's detail reads, so
//! a 429 either side meets holds the other back too
//! (`crate::pull_request_limits`).

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use openspec_core::{parse_remote_url, CacheEvent, Remote, WatcherManager, WorkspaceRegistry};
use percent_encoding::{utf8_percent_encode, AsciiSet, NON_ALPHANUMERIC};
use serde::Serialize;
use serde_json::Value;

use crate::credential_store::{BitbucketCredential, CredentialSource, ResolvedCredentialContext};
use crate::events::PullRequestProvider;
use crate::pull_request_detail::PullRequestReference;
use crate::pull_request_limits::{Deadlines, ProviderLimits};
use crate::pull_request_links::agrees;
use crate::pull_requests::{
    merge_newest_first, saturating_u32, PullRequestSummary, PullRequestsStatus, ReviewSummary,
};
use crate::quota::parse_rfc3339_to_unix;
use crate::review_actions;
use crate::settings::SettingsStore;
use crate::usage_http::{self, Auth, RequestFailure, TransportFailure, UnavailableReason, Verdict};

/// The API root. The only destination the credential is ever sent to.
pub(crate) const API_BASE: &str = "https://api.bitbucket.org/2.0";
/// Identifies SpecForge to the API, as the ChatGPT poller does to its endpoint.
pub(crate) const USER_AGENT: &str = concat!("SpecForge/", env!("CARGO_PKG_VERSION"));
/// Poller wake cadence: how often the loop re-checks the enabled flag and
/// whether a refresh is due — see `quota.rs`'s identical constant.
const TICK: Duration = Duration::from_secs(2);
/// Floor for the configurable refresh interval. Higher than the quota pollers'
/// because one refresh here is `2 + W` requests, not one.
const MIN_REFRESH_SECS: u64 = 60;
/// Fallback backoff when a 429 carries no `Retry-After`.
const DEFAULT_BACKOFF_SECS: u64 = 300;
/// Ceiling on a 429 backoff, so the deadline never lies more than an hour
/// ahead and a hostile or corrupt `Retry-After` (`18446744073709551615`)
/// cannot park the provider forever — the fix `crate::github` needed, applied
/// to its twin.
const MAX_BACKOFF_SECS: u64 = 3_600;
/// The most pages of a diffstat, or of comments, one detail read follows
/// (`pull-request-viewer`: *BitBucket Detail Reads*).
pub const DETAIL_MAX_PAGES: usize = 10;
/// The most requests one detail read sends: the pull request, its diffstat
/// pages, the diff, its comment pages and the statuses.
pub const DETAIL_MAX_REQUESTS: usize = 1 + DETAIL_MAX_PAGES + 1 + DETAIL_MAX_PAGES + 1;
/// The workspace count [`DETAIL_BUDGET`] leaves the poller room for.
pub const BUDGET_WORKSPACES: usize = 7;
/// BitBucket's hourly budget of detail requests (design D8 leaves the number
/// open). BitBucket allows 1,000 requests an hour to `/2.0/repositories/*`,
/// which the shared deadline assumes the poller draws on too, so the budget
/// leaves room within it for two reads admitted just under it, which send at
/// most `2 × 23 − 1` past it, for the poller's `2 + W` requests a refresh at
/// its 60-second floor, and for the reviewer scan's `W + 40 + 8` at most
/// three times an hour, for an account in up to [`BUDGET_WORKSPACES`]
/// workspaces: `250 + 45 + 60 × 9 + 3 × 55 = 1,000`
/// (`wider-bitbucket-reviewer-scan` design).
pub const DETAIL_BUDGET: usize = 250;
/// Page length of each workspace's list, and the most rows a workspace lists:
/// 50 open authored pull requests per workspace is already past what the tree
/// is for (design D3). BitBucket may answer with its default of ten a page
/// instead, so further pages are followed up to this many rows.
const PAGE_LEN: u32 = 50;
/// The most pages of one workspace's pull-request list a refresh requests:
/// five of BitBucket's default ten reach [`PAGE_LEN`] rows.
const MAX_PULL_REQUEST_PAGES: usize = 5;
/// The most requests a refresh sends before it stops following pull-request
/// pages: the `2 + W` that [`DETAIL_BUDGET`] assumes for the documented
/// [`BUDGET_WORKSPACES`]. First pages are never held back by it, so an account
/// in more workspaces still sends its `2 + W`.
const PAGING_REQUEST_BOUND: usize = 2 + BUDGET_WORKSPACES;
/// Page length for `GET /2.0/user/workspaces`, whose default page holds only
/// ten workspaces. The listing is followed through `next` up to
/// [`MAX_WORKSPACE_PAGES`] pages, so an account in many workspaces is not
/// silently truncated to its first ten.
const WORKSPACES_PAGE_LEN: u32 = 100;
/// Upper bound on workspace-listing pages followed in one refresh, so a
/// malformed `next` chain can never loop a refresh forever.
const MAX_WORKSPACE_PAGES: usize = 5;
/// The partial-response `fields` value that adds `participants` and
/// `reviewers` back to pull-request list values — the list endpoints omit both
/// by default. Ported verbatim from artifex's `REVIEW_FIELDS`. Every `+` must
/// reach the wire as `%2B`: an unencoded one decodes as a space, matches
/// nothing, and every review cell would silently read "unknown".
const REVIEW_FIELDS: &str = "+values.participants,+values.reviewers";
/// The most repositories one reviewer scan queries, across every workspace,
/// and the page length of each workspace's repository listing
/// (`bitbucket-pull-requests`: *Review-Requested Pull-Request Discovery*).
const REVIEW_REPOS: usize = 40;
/// The most pages one reviewer scan requests past the first page of each
/// repository listing and of each reviewer query, in all: BitBucket may answer
/// with fewer rows a page than asked for, and the hourly budget
/// ([`DETAIL_BUDGET`]) has to know the most a scan sends.
const REVIEW_EXTRA_PAGES: usize = 8;
/// How recently a repository must have been updated for the reviewer scan to
/// query it: thirty days, in seconds.
const REVIEW_WINDOW_SECS: u64 = 30 * 24 * 60 * 60;
/// The shortest wait between two reviewer scans; a refresh interval longer
/// than this is the wait instead (*Reviewer Scan Cadence*).
const REVIEW_SCAN_SECS: u64 = 1_200;
/// The partial-response `fields` value of a repository listing: only what
/// the scan reads, the link to the next page included.
const REPOSITORY_FIELDS: &str = "values.slug,values.updated_on,next";
/// The environment pair that overrides the stored credentials — the artifex
/// names, so one shell profile configures both tools.
const ENV_USERNAME: &str = "BITBUCKET_USERNAME";
const ENV_API_TOKEN: &str = "BITBUCKET_API_TOKEN";

/// What `encodeURIComponent` leaves unescaped. artifex builds its path segments
/// with it, and its `fields` value through `URLSearchParams`, which agrees with
/// it on every character `REVIEW_FIELDS` holds — so this reproduces its URLs
/// byte for byte.
const URI_COMPONENT: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'_')
    .remove(b'.')
    .remove(b'!')
    .remove(b'~')
    .remove(b'*')
    .remove(b'\'')
    .remove(b'(')
    .remove(b')');

// ---- the snapshot ----

/// The snapshot every frontend renders. `stale` marks rows kept from an earlier
/// refresh after a transient failure, so the tree can de-emphasise them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BitbucketPullRequestsState {
    pub status: PullRequestsStatus,
    pub stale: bool,
    /// When the list was fetched, as Unix epoch seconds — kept through a stale
    /// period, since it dates the rows still shown. `None` when there is no
    /// list at all (disabled, unauthenticated, unavailable).
    pub fetched_at_unix: Option<u64>,
    /// The account's own open pull requests: newest-updated first, across
    /// every workspace.
    pub pull_requests: Vec<PullRequestSummary>,
    /// Open pull requests on which the account is a reviewer, newest-updated
    /// first, never repeating an authored row (`bitbucket-pull-requests`:
    /// *Review-Requested Pull-Request Discovery*).
    pub review_requested: Vec<PullRequestSummary>,
    /// Slugs of the workspaces that answered 403 or 404 and were skipped —
    /// informational, never an error.
    pub skipped_workspaces: Vec<String>,
    /// Why the last refresh failed: `Some` exactly while the snapshot is
    /// unavailable or stale, `None` while it is ok, unauthenticated or
    /// disabled. Part of the snapshot, so a changed reason is announced
    /// (`bitbucket-pull-requests`: *Unavailable and Stale Snapshots Carry a
    /// Reason*).
    pub reason: Option<UnavailableReason>,
}

impl BitbucketPullRequestsState {
    /// The initial / disabled snapshot: nothing to show.
    pub fn disabled() -> Self {
        Self::status_only(PullRequestsStatus::Disabled)
    }

    /// A snapshot carrying only a status (no rows, no reason).
    fn status_only(status: PullRequestsStatus) -> Self {
        Self {
            status,
            stale: false,
            fetched_at_unix: None,
            pull_requests: Vec::new(),
            review_requested: Vec::new(),
            skipped_workspaces: Vec::new(),
            reason: None,
        }
    }

    /// Every row in the snapshot, authored first.
    pub fn rows(&self) -> impl Iterator<Item = &PullRequestSummary> {
        self.pull_requests
            .iter()
            .chain(self.review_requested.iter())
    }

    /// The unavailable snapshot, and why.
    fn unavailable(reason: UnavailableReason) -> Self {
        Self {
            reason: Some(reason),
            ..Self::status_only(PullRequestsStatus::Unavailable)
        }
    }
}

/// Cheaply-cloneable handle to the latest snapshot, shared between the poller
/// (writer) and the frontends (readers) — the `QuotaHandle` model.
struct BitbucketSnapshot {
    hidden: BTreeSet<String>,
    state: BitbucketPullRequestsState,
    /// Credential context under which the current rows were fetched. Kept out
    /// of the serialisable state so no fingerprint can cross IPC.
    credential: Option<ResolvedCredentialContext>,
    /// The stable actor identity the refresh that read the current rows
    /// parsed from `/2.0/user`, kept alongside [`Self::credential`] and
    /// cleared with it: rows stale-kept from another credential authorise
    /// nothing under a new one.
    identity: Option<BitbucketActorIdentity>,
    /// The stable ids of each review-requested row's author, as the scan that
    /// listed the row read them. Kept out of the serialisable state like the
    /// identity, and only for the review-action gate.
    review_authors: Vec<ReviewAuthor>,
}

impl BitbucketSnapshot {
    fn prune(&mut self) {
        if self.hidden.is_empty() {
            return;
        }
        let visible = |row: &PullRequestSummary| {
            !self
                .hidden
                .contains(&row.repo_full_name.to_ascii_lowercase())
        };
        self.state.pull_requests.retain(visible);
        self.state.review_requested.retain(visible);
        self.review_authors.retain(|author| {
            !self
                .hidden
                .contains(&author.repo_full_name.to_ascii_lowercase())
        });
    }
}

#[derive(Clone)]
pub struct BitbucketPullRequestsHandle(Arc<Mutex<BitbucketSnapshot>>);

impl BitbucketPullRequestsHandle {
    pub fn new() -> Self {
        Self(Arc::new(Mutex::new(BitbucketSnapshot {
            hidden: Default::default(),
            state: BitbucketPullRequestsState::disabled(),
            credential: None,
            identity: None,
            review_authors: Vec::new(),
        })))
    }

    /// The current snapshot.
    pub fn get(&self) -> BitbucketPullRequestsState {
        self.0.lock().unwrap().state.clone()
    }

    /// Test/service replacement without authenticated private context.
    pub(crate) fn set(&self, state: BitbucketPullRequestsState) {
        self.adopt(state, None, None, Vec::new());
    }

    pub(crate) fn sync_hidden(&self, settings: &SettingsStore) {
        let mut snapshot = self.0.lock().unwrap();
        snapshot.hidden = settings.hidden_for("bitbucket/");
        snapshot.prune();
    }

    /// Replaces the snapshot together with its private authorisation
    /// context: the poller adopts each refresh this way, and the tests of
    /// this crate — the service's gate assembly among them — seed the
    /// provider side with the same shape.
    #[cfg(test)]
    pub(crate) fn set_with_context(
        &self,
        state: BitbucketPullRequestsState,
        credential: Option<ResolvedCredentialContext>,
        identity: Option<BitbucketActorIdentity>,
    ) {
        self.adopt(state, credential, identity, Vec::new());
    }

    /// Replaces the snapshot with its whole private context, the authors of
    /// its review-requested rows included: what the poller adopts.
    pub(crate) fn adopt(
        &self,
        state: BitbucketPullRequestsState,
        credential: Option<ResolvedCredentialContext>,
        identity: Option<BitbucketActorIdentity>,
        review_authors: Vec<ReviewAuthor>,
    ) {
        let mut snapshot = self.0.lock().unwrap();
        snapshot.state = state;
        snapshot.credential = credential;
        snapshot.identity = identity;
        snapshot.review_authors = review_authors;
        snapshot.prune();
    }

    /// The private author ids of the current review-requested rows.
    fn review_authors(&self) -> Vec<ReviewAuthor> {
        self.0.lock().unwrap().review_authors.clone()
    }

    /// Private context for current-state action checks. It never enters the
    /// public snapshot returned by [`Self::get`].
    pub(crate) fn credential_context(&self) -> Option<ResolvedCredentialContext> {
        self.0.lock().unwrap().credential.clone()
    }

    /// Every stable id the authenticated account goes by, its `uuid` and
    /// its `account_id`, as the refresh that read the current rows parsed
    /// them: empty when it read no identity. A conversation comment whose
    /// author names one of them is the reader's own (`pull-request-actions`:
    /// *Conversation Comment Actions*).
    pub(crate) fn actor_ids(&self) -> Vec<String> {
        self.identity()
            .map(|identity| {
                [identity.uuid, identity.account_id]
                    .into_iter()
                    .flatten()
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The stable actor identity the refresh that read the current rows
    /// parsed: `None` when the rows carry no identity context — every action
    /// capability then fails closed.
    fn identity(&self) -> Option<BitbucketActorIdentity> {
        self.0.lock().unwrap().identity.clone()
    }

    /// The snapshot's authorisation context, from the same private state the
    /// poller wrote (`pull-request-actions`: *Current State Authorises Every
    /// Draft and Submission Boundary*). `None` when the current snapshot is
    /// stale, or nothing was read under a credential: no fresh current state
    /// lists anything. The row the canonical reference names is trusted only
    /// while the snapshot carries the account's stable request identifier;
    /// otherwise it stays listed but trusts nothing. An authored row is the
    /// actor's own authorship. A review-requested row is open for review, its
    /// author the id of the kind the actor goes by, so the gate compares like
    /// with like; an author without that id leaves the row comment-only.
    pub(crate) fn authorisation_context(
        &self,
        reference: &PullRequestReference,
    ) -> Option<review_actions::SnapshotContext> {
        let snapshot = self.0.lock().unwrap();
        if snapshot.state.stale {
            return None;
        }
        let credential = snapshot.credential.as_ref()?;
        let actor = snapshot
            .identity
            .as_ref()
            .and_then(BitbucketActorIdentity::request_identifier)
            .map(str::to_string);
        let authored = snapshot
            .state
            .pull_requests
            .iter()
            .find(|row| reference.names(row))
            .map(|_| (review_actions::RowProvenance::Authored, None));
        let requested = || {
            let row = snapshot
                .state
                .review_requested
                .iter()
                .find(|row| reference.names(row))?;
            let by_uuid = snapshot
                .identity
                .as_ref()
                .is_some_and(|identity| identity.uuid.is_some());
            let author = snapshot
                .review_authors
                .iter()
                .find(|author| author.lists(row))
                .and_then(|author| author.id(by_uuid));
            Some((review_actions::RowProvenance::ReviewRequested, author))
        };
        let row = authored
            .or_else(requested)
            .map(|(provenance, author)| match actor.as_ref() {
                Some(_) => review_actions::SnapshotRow::Trusted { provenance, author },
                None => review_actions::SnapshotRow::Untrusted,
            });
        Some(review_actions::SnapshotContext {
            fingerprint: credential.fingerprint().action_digest(),
            actor,
            row,
        })
    }
}

impl Default for BitbucketPullRequestsHandle {
    fn default() -> Self {
        Self::new()
    }
}

// ---- the private identity context ----

/// The stable actor identity one `/2.0/user` reply supplies, kept for
/// review-action authorisation (`bitbucket-pull-requests`: *Authored
/// Pull-Request Discovery*). It never enters the snapshot, a row, or a wire
/// shape: only the review-action gate reads it, under the same credential
/// fingerprint the refresh ran with. Every field comes from the account
/// reply alone — none is inferred from the configured username, which only
/// authenticates. The rows' pull-request identifiers stay where they are
/// read: in the snapshot itself, which is the trusted source.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct BitbucketActorIdentity {
    /// The account's `uuid`, when the reply supplied one.
    uuid: Option<String>,
    /// The account's `account_id`, when the reply supplied one. The request
    /// identifier prefers `uuid`; both are retained so the action gate can
    /// compare whichever the remote accounts data reports later.
    account_id: Option<String>,
    /// The reply's display name, for receipts only — never an identity
    /// comparison value.
    display_name: Option<String>,
}

impl BitbucketActorIdentity {
    /// The account identifier requests are built for, the reply's `uuid`
    /// when present and its `account_id` otherwise. `None` — a reply with
    /// neither stable value — cannot base a refresh at all.
    pub(crate) fn request_identifier(&self) -> Option<&str> {
        self.uuid.as_deref().or(self.account_id.as_deref())
    }
}

#[cfg(test)]
impl BitbucketActorIdentity {
    /// Test seed for the service's gate assembly: the account a `/2.0/user`
    /// reply carrying its uuid alone parses into.
    pub(crate) fn of_uuid(uuid: &str) -> Self {
        Self {
            uuid: Some(uuid.to_string()),
            account_id: None,
            display_name: None,
        }
    }
}

/// The stable ids of one review-requested row's author, as its reviewer
/// query reported them (`bitbucket-pull-requests`: *Review-Requested Rows
/// Carry Their Author's Identity*). Private like the actor's identity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ReviewAuthor {
    /// The row's destination repository, `workspace/repo`.
    repo_full_name: String,
    /// The row's pull-request id.
    id: u64,
    uuid: Option<String>,
    account_id: Option<String>,
}

impl ReviewAuthor {
    /// Whether these are the ids of `row`'s author: the same id in the same
    /// repository, compared case-insensitively.
    fn lists(&self, row: &PullRequestSummary) -> bool {
        self.id == row.id
            && self
                .repo_full_name
                .eq_ignore_ascii_case(&row.repo_full_name)
    }

    /// The author's id of the kind the actor goes by: its `uuid` when the
    /// actor has one, else its `account_id`.
    fn id(&self, by_uuid: bool) -> Option<String> {
        if by_uuid {
            self.uuid.clone()
        } else {
            self.account_id.clone()
        }
    }
}

#[cfg(test)]
impl ReviewAuthor {
    /// Test seed: the author of `repo_full_name#id`, going by `uuid` alone.
    pub(crate) fn of_uuid(repo_full_name: &str, id: u64, uuid: &str) -> Self {
        Self {
            repo_full_name: repo_full_name.to_string(),
            id,
            uuid: Some(uuid.to_string()),
            account_id: None,
        }
    }
}

// ---- credentials ----

/// The credential pair a refresh authenticates with: `BITBUCKET_USERNAME` and
/// `BITBUCKET_API_TOKEN` from the environment when **both** are set, else the
/// stored pair, else none (→ unauthenticated). A partial environment never
/// overrides — half a pair from each source would authenticate as nobody.
///
/// `stored` is called only when the environment supplies no complete pair, so
/// an environment override never reads the operating-system credential store,
/// whose read can stop on a keychain dialog (*An Environment Pair Leaves the
/// Credential Store Unread*).
///
/// `env` is the environment lookup, injected so the rule is testable without
/// mutating the process environment. The detail reads resolve their
/// credential by the same rule.
pub(crate) fn resolve_credential(
    env: impl Fn(&str) -> Option<String>,
    stored: impl FnOnce() -> Option<BitbucketCredential>,
) -> Option<BitbucketCredential> {
    let var = |name: &str| env(name).filter(|value| !value.is_empty());
    match (var(ENV_USERNAME), var(ENV_API_TOKEN)) {
        (Some(username), Some(token)) => Some(BitbucketCredential::new(
            username,
            token,
            CredentialSource::Environment,
        )),
        _ => stored(),
    }
}

// ---- the recipe: URLs and parsers ----

/// `component` as one path segment, encoded as `encodeURIComponent` encodes
/// it. The detail reads, GitHub's included, encode their segments with it.
pub(crate) fn encode(component: &str) -> String {
    utf8_percent_encode(component, URI_COMPONENT).to_string()
}

/// The first page of `workspace`'s open pull requests authored by `account`,
/// newest-updated first, with the review fields added back
/// (`GET /2.0/workspaces/{workspace}/pullrequests/{account}`). The removed
/// cross-workspace `GET /2.0/pullrequests/{user}` is never built.
fn build_pull_requests_url(workspace: &str, account: &str) -> String {
    format!(
        "{API_BASE}/workspaces/{}/pullrequests/{}?state=OPEN&sort=-updated_on&pagelen={PAGE_LEN}&fields={}",
        encode(workspace),
        encode(account),
        encode(REVIEW_FIELDS),
    )
}

/// The account a workspace's list is requested for: its `uuid` when present,
/// else its `account_id` — artifex's resolution. Re-read on every refresh, so
/// a changed credential takes effect at the next one without a restart.
fn parse_identity(user: &Value) -> BitbucketActorIdentity {
    let field = |key: &str| {
        user.get(key)
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    };
    BitbucketActorIdentity {
        uuid: field("uuid"),
        account_id: field("account_id"),
        display_name: field("display_name"),
    }
}

/// One page of `GET /2.0/user/workspaces`: its workspace slugs in response
/// order, and the page's `next` link when there is one. `None` when the body
/// is not a page at all (→ unavailable).
///
/// A `next` link is kept only when it points back at [`API_BASE`]: it is
/// followed with the credential attached, so a link anywhere else — however
/// it got into the body — must never be requested.
fn parse_workspace_slugs(body: &str) -> Option<(Vec<String>, Option<String>)> {
    let json: Value = serde_json::from_str(body).ok()?;
    let values = json.get("values")?.as_array()?;
    let slugs = values
        .iter()
        .filter_map(|access| access.pointer("/workspace/slug")?.as_str())
        .filter(|slug| !slug.is_empty())
        .map(str::to_string)
        .collect();
    Some((slugs, official_next(&json)))
}

/// A page's `next` link, kept only when it points back at [`API_BASE`]: it is
/// followed with the credential attached, so a link anywhere else — however
/// it got into the body — must never be requested. The root is matched with
/// its trailing `/`, so `https://api.bitbucket.org/2.0.example` is refused.
fn official_next(page: &Value) -> Option<String> {
    page.get("next")
        .and_then(Value::as_str)
        .filter(|next| {
            next.strip_prefix(API_BASE)
                .is_some_and(|rest| rest.starts_with('/'))
        })
        .map(str::to_string)
}

/// A pull-request page's `next` link with `fields` set to the encoded
/// [`REVIEW_FIELDS`], replacing any `fields` it carries, and any fragment
/// dropped. artifex does the same to every `next` link, because BitBucket may
/// drop, echo or mis-encode the parameter there; the rest of the query is
/// kept as the server wrote it.
fn with_review_fields(next: &str) -> String {
    let next = next.split('#').next().unwrap_or_default();
    let (path, query) = next.split_once('?').unwrap_or((next, ""));
    let mut params: Vec<&str> = query
        .split('&')
        .filter(|param| !param.is_empty() && !param.starts_with("fields="))
        .collect();
    let fields = format!("fields={}", encode(REVIEW_FIELDS));
    params.push(&fields);
    format!("{path}?{}", params.join("&"))
}

/// Scope a workspace listing before Bitbucket applies its page limit.
/// Reapply our q on every authored page: a next link may drop or echo it.
///
/// `open_only` is for a pull-request listing: BitBucket ignores the URL's
/// `state=OPEN` once a `q` is present and answers with merged and declined
/// pull requests too, so the filter has to say it again.
fn excluding(
    url: String,
    hidden: &BTreeSet<String>,
    workspace: &str,
    field: &str,
    open_only: bool,
) -> String {
    let prefix = format!("{}/", workspace.to_ascii_lowercase());
    let mut clauses: Vec<_> = hidden
        .iter()
        .filter(|repo| repo.starts_with(&prefix))
        .map(|repo| format!("{field}!=\"{repo}\""))
        .collect();
    if clauses.is_empty() {
        return url;
    }
    if open_only {
        clauses.insert(0, "state=\"OPEN\"".to_string());
    }
    let (path, query) = url.split_once('?').unwrap_or((&url, ""));
    let mut params: Vec<_> = query
        .split('&')
        .filter(|p| !p.is_empty() && !p.starts_with("q="))
        .collect();
    let filter = format!("q={}", encode(&clauses.join(" AND ")));
    params.push(&filter);
    format!("{path}?{}", params.join("&"))
}

/// The first page of the workspace listing.
fn build_workspaces_url() -> String {
    format!("{API_BASE}/user/workspaces?pagelen={WORKSPACES_PAGE_LEN}")
}

/// The first page of `workspace`'s repositories, most recently updated
/// first, with only the fields the reviewer scan reads. The scan wants the
/// [`REVIEW_REPOS`] most recently active at most.
fn build_repositories_url(workspace: &str) -> String {
    format!(
        "{API_BASE}/repositories/{}?sort=-updated_on&pagelen={REVIEW_REPOS}&fields={}",
        encode(workspace),
        encode(REPOSITORY_FIELDS),
    )
}

/// The `q` filter of a reviewer query: the open pull requests that list the
/// account among their reviewers, by the field of the id it goes by.
fn reviewer_filter(identity: &BitbucketActorIdentity) -> Option<String> {
    let (field, id) = match (&identity.uuid, &identity.account_id) {
        (Some(uuid), _) => ("uuid", uuid),
        (None, Some(account_id)) => ("account_id", account_id),
        (None, None) => return None,
    };
    Some(format!("state=\"OPEN\" AND reviewers.{field}=\"{id}\""))
}

/// Page `page`, from 1, of `workspace/repo`'s pull requests matching
/// `filter`, newest-updated first, with the review fields added back. Every
/// page is built here, never taken from a `next` link: a link that dropped
/// the filter would list pull requests the account does not review.
fn build_review_requests_url(workspace: &str, repo: &str, filter: &str, page: usize) -> String {
    format!(
        "{API_BASE}/repositories/{}/{}/pullrequests?page={page}&q={}&sort=-updated_on&pagelen={PAGE_LEN}&fields={}",
        encode(workspace),
        encode(repo),
        encode(filter),
        encode(REVIEW_FIELDS),
    )
}

/// One page of a workspace's repositories: the slugs of those updated at or
/// after `since` (Unix seconds), in response order, and the page's official
/// `next` link while a later page can still hold one. A repository with no
/// readable update time is left out. The listing is newest first, so a page
/// with any repository outside the window ends it: no `next` is returned.
/// `None` when the body is not a page.
fn parse_recent_repositories(body: &str, since: u64) -> Option<(Vec<String>, Option<String>)> {
    let json: Value = serde_json::from_str(body).ok()?;
    let values = json.get("values")?.as_array()?;
    let recent: Vec<&Value> = values
        .iter()
        .filter(|repo| {
            repo.get("updated_on")
                .and_then(Value::as_str)
                .and_then(parse_rfc3339_to_unix)
                .is_some_and(|updated| updated >= since)
        })
        .collect();
    let next = official_next(&json).filter(|_| recent.len() == values.len());
    let slugs = recent
        .into_iter()
        .filter_map(|repo| repo.get("slug")?.as_str())
        .filter(|slug| !slug.is_empty())
        .map(str::to_string)
        .collect();
    Some((slugs, next))
}

/// One page of a reviewer query: its rows, each carrying its author's
/// display name, beside that author's stable ids, and whether the page names
/// an official `next` one. `None` when the body is not a page at all.
fn parse_review_requests(body: &str) -> Option<(Vec<(PullRequestSummary, ReviewAuthor)>, bool)> {
    let json: Value = serde_json::from_str(body).ok()?;
    let values = json.get("values")?.as_array()?;
    let mut rows = Vec::new();
    for pr in values {
        let Some(mut row) = parse_pull_request(pr) else {
            continue;
        };
        let author = parse_identity(pr.get("author").unwrap_or(&Value::Null));
        row.author = author.display_name;
        let author = ReviewAuthor {
            repo_full_name: row.repo_full_name.clone(),
            id: row.id,
            uuid: author.uuid,
            account_id: author.account_id,
        };
        rows.push((row, author));
    }
    Some((rows, official_next(&json).is_some()))
}

/// One page of a workspace's pull-request list, as rows, and the page's
/// official `next` link when there is one. `None` when the body is not a page
/// at all (→ unavailable). Tolerant of a missing `participants`,
/// `task_count`, `draft` or `links.html` on any entry; an entry without an `id`
/// is skipped rather than failing the page.
fn parse_pull_requests(body: &str) -> Option<(Vec<PullRequestSummary>, Option<String>)> {
    let json: Value = serde_json::from_str(body).ok()?;
    let values = json.get("values")?.as_array()?;
    let rows = values.iter().filter_map(parse_pull_request).collect();
    Some((rows, official_next(&json)))
}

fn parse_pull_request(pr: &Value) -> Option<PullRequestSummary> {
    let text = |pointer: &str| {
        pr.pointer(pointer)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string()
    };
    Some(PullRequestSummary {
        id: pr.get("id")?.as_u64()?,
        title: text("/title"),
        repo_full_name: text("/destination/repository/full_name"),
        source_repo_full_name: text("/source/repository/full_name"),
        source_branch: text("/source/branch/name"),
        destination_branch: text("/destination/branch/name"),
        url: web_url(pr),
        draft: pr.get("draft").and_then(Value::as_bool).unwrap_or(false),
        updated_at_unix: pr
            .get("updated_on")
            .and_then(Value::as_str)
            .and_then(parse_rfc3339_to_unix)
            .unwrap_or(0),
        review: summarize_review(pr),
        open_tasks: pr
            .get("task_count")
            .and_then(Value::as_u64)
            .map_or(0, saturating_u32),
        // GitHub-only signals: BitBucket's build statuses and conflicts cost
        // extra requests per pull request and are not fetched. The author is
        // shown on review-requested rows only, which set it.
        author: None,
        checks: None,
        conflicting: false,
        unresolved_threads: 0,
        // The update signals, from what the listing returns by default; it
        // carries no commit count (`bitbucket-pull-requests`: *BitBucket Rows
        // Carry Commit and Comment Signals*).
        head_commit: pr
            .pointer("/source/commit/hash")
            .and_then(Value::as_str)
            .filter(|hash| !hash.is_empty())
            .map(str::to_string),
        commits: None,
        comments: pr
            .get("comment_count")
            .and_then(Value::as_u64)
            .map(saturating_u32),
    })
}

/// Where a row's web page may live. The desktop opener hands a row's URL to
/// the OS, so only a link on BitBucket's own site survives into a row.
const WEB_URL_PREFIX: &str = "https://bitbucket.org/";

/// The pull request's web page — `links.html.href`, kept only when it is an
/// `https://bitbucket.org/` URL. A response that smuggled in a `file:`,
/// custom-scheme or off-site link (a redirect's body, say) must not survive
/// into a row; such a row simply cannot be opened.
fn web_url(pr: &Value) -> String {
    pr.pointer("/links/html/href")
        .and_then(Value::as_str)
        .filter(|href| href.starts_with(WEB_URL_PREFIX))
        .unwrap_or_default()
        .to_string()
}

// ---- the review summary (a port of artifex's `summarizeReview`) ----

/// Whether two users are the same account: by `account_id` when both carry
/// one, else by `uuid`.
pub(crate) fn same_account(a: Option<&Value>, b: Option<&Value>) -> bool {
    let (Some(a), Some(b)) = (a, b) else {
        return false;
    };
    let field = |user: &Value, key: &str| {
        user.get(key)
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    };
    if let (Some(x), Some(y)) = (field(a, "account_id"), field(b, "account_id")) {
        return x == y;
    }
    matches!((field(a, "uuid"), field(b, "uuid")), (Some(x), Some(y)) if x == y)
}

pub(crate) fn has_approved(participant: &Value) -> bool {
    participant.get("approved").and_then(Value::as_bool) == Some(true)
}

pub(crate) fn has_requested_changes(participant: &Value) -> bool {
    participant.get("state").and_then(Value::as_str) == Some("changes_requested")
}

/// Summarise a pull request's review state, or `None` when the response carried
/// no `participants`, so "unknown" stays distinct from "none".
///
/// The author's own approval does not count toward BitBucket's
/// minimum-approvals check, so the author is excluded from approvals and change
/// requests. Pending is counted from `reviewers`, so participants who only
/// commented never count.
fn summarize_review(pr: &Value) -> Option<ReviewSummary> {
    let participants = pr.get("participants")?.as_array()?;
    let author = pr.get("author");
    let others: Vec<&Value> = participants
        .iter()
        .filter(|p| !same_account(p.get("user"), author))
        .collect();
    let responded: Vec<&Value> = participants
        .iter()
        .filter(|p| has_approved(p) || has_requested_changes(p))
        .collect();
    let pending = pr
        .get("reviewers")
        .and_then(Value::as_array)
        .map_or(0, |reviewers| {
            reviewers
                .iter()
                .filter(|reviewer| {
                    !responded
                        .iter()
                        .any(|p| same_account(p.get("user"), Some(reviewer)))
                })
                .count()
        });
    Some(ReviewSummary {
        approvals: others.iter().filter(|p| has_approved(p)).count() as u32,
        changes_requested: others.iter().filter(|p| has_requested_changes(p)).count() as u32,
        pending: pending as u32,
    })
}

// ---- the fetch ----

/// Outcome of one refresh — the whole request chain.
#[derive(Debug, PartialEq, Eq)]
enum FetchResult {
    /// Every workspace answered or was skipped: the merged rows, and the
    /// actor identity the account reply supplied.
    Ok {
        pull_requests: Vec<PullRequestSummary>,
        skipped_workspaces: Vec<String>,
        /// The statuses the skipped workspaces' listings answered: what the
        /// standard-error line reports in place of the workspaces themselves.
        skipped_statuses: SkippedStatuses,
        identity: BitbucketActorIdentity,
        /// What the reviewer scan came to, when the refresh ran one.
        review: ReviewScan,
    },
    /// No credential, a request answered 401, or the account resources
    /// (`/user`, `/user/workspaces`) answered 403 — the token exists but lacks
    /// the account or workspace-membership read scope, which is the common
    /// misconfiguration and is fixed in Settings, not by waiting. It carries
    /// the request and status that said so, for the standard-error line, and
    /// nothing when there was no credential to send.
    Unauthenticated(Option<RequestFailure>),
    /// A 2xx body could not be read whole, or parsed into the expected shape.
    Unavailable(RequestFailure),
    /// Rate-limited (429); back off for the hinted (or default) delay.
    RateLimited {
        retry_after: Option<u64>,
        failure: RequestFailure,
    },
    /// A transport error or any other non-success status — keep the last rows.
    Transient(RequestFailure),
}

impl FetchResult {
    /// The failed request the refresh stopped on. An ok refresh has none, nor
    /// has one that found no credential.
    fn failure(&self) -> Option<&RequestFailure> {
        match self {
            FetchResult::Unavailable(failure)
            | FetchResult::RateLimited { failure, .. }
            | FetchResult::Transient(failure) => Some(failure),
            FetchResult::Unauthenticated(failure) => failure.as_ref(),
            FetchResult::Ok { .. } => None,
        }
    }

    /// What an ok refresh's reviewer scan came to; `None` for any other
    /// result.
    fn scan(&self) -> Option<&ReviewScan> {
        match self {
            FetchResult::Ok { review, .. } => Some(review),
            _ => None,
        }
    }
}

/// What one ok refresh's reviewer scan came to (`bitbucket-pull-requests`:
/// *Review-Requested Pull-Request Discovery*, *Reviewer Scan Failures*).
#[derive(Debug, PartialEq, Eq)]
enum ReviewScan {
    /// No scan was due: the previous scan's rows carry forward.
    NotRun,
    /// The scan ran to its end: the rows, newest-updated first, and their
    /// authors' ids.
    Done {
        rows: Vec<PullRequestSummary>,
        authors: Vec<ReviewAuthor>,
    },
    /// The scan stopped on this request. The previous scan's rows carry
    /// forward and the next refresh scans again; a 429's hint rides along so
    /// the poller can set the deadline.
    Failed {
        failure: RequestFailure,
        retry_after: Option<u64>,
    },
}

/// Which of the two statuses that skip a workspace a refresh's skipped
/// workspaces answered. Two flags rather than a list: a refresh's result is
/// also the error a request's helper returns early with, so it stays small.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct SkippedStatuses {
    /// A listing answered 403.
    forbidden: bool,
    /// A listing answered 404.
    not_found: bool,
}

impl SkippedStatuses {
    /// Notes a skipped workspace whose listing answered `status`.
    fn note(&mut self, status: u16) {
        match status {
            403 => self.forbidden = true,
            _ => self.not_found = true,
        }
    }

    /// The statuses noted, ascending.
    fn statuses(self) -> impl Iterator<Item = u16> {
        [(self.forbidden, 403), (self.not_found, 404)]
            .into_iter()
            .filter_map(|(noted, status)| noted.then_some(status))
    }
}

/// One request of a refresh, by kind. Its standard-error line names it by
/// [`Request::template`], never by its URL, so no workspace, account or query
/// string can reach the line (`bitbucket-pull-requests`: *Failures Are
/// Reported on Standard Error*).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Request {
    /// The account, `GET /2.0/user`.
    User,
    /// A page of the account's workspaces.
    Workspaces,
    /// One workspace's open pull requests authored by the account.
    PullRequests,
    /// One page of a workspace's repositories, for the reviewer scan.
    Repositories,
    /// One repository's open pull requests the account reviews.
    ReviewRequests,
}

impl Request {
    /// The request's path, with `{workspace}` and `{user}` in place of the
    /// values.
    fn template(self) -> &'static str {
        match self {
            Request::User => "/2.0/user",
            Request::Workspaces => "/2.0/user/workspaces",
            Request::PullRequests => "/2.0/workspaces/{workspace}/pullrequests/{user}",
            Request::Repositories => "/2.0/repositories/{workspace}",
            Request::ReviewRequests => "/2.0/repositories/{workspace}/{repo}/pullrequests",
        }
    }

    /// This request's failure for `reason`, with no error message of its own.
    fn failed(self, reason: UnavailableReason) -> RequestFailure {
        RequestFailure::because(self.template(), reason)
    }
}

/// One reply, reduced to what the recipe reads off it. A transport error
/// (offline, timeout, TLS) is no reply at all, but the [`TransportFailure`]
/// that says why.
#[derive(Debug, PartialEq, Eq)]
enum Reply {
    /// A 2xx, and its body.
    Read(String),
    /// A 2xx whose body could not be read whole: the transport failed under
    /// it.
    Unread(TransportFailure),
    /// Any other status, and the verdict `usage_http::classify` gave it.
    Status { status: u16, verdict: Verdict },
}

/// One refresh's request chain over `get`, asking `may_send` before every
/// request, so switching the feature off, or a deadline a detail read sets
/// meanwhile, stops the chain at its next request instead of letting it run
/// to the end. `None` when it was stopped short: its result is then dropped,
/// so a detail read's 429 never marks the snapshot stale
/// (`bitbucket-pull-requests`: *A detail read's failure leaves the snapshot
/// unchanged*).
fn refresh(
    hidden: &BTreeSet<String>,
    mut get: impl FnMut(&str) -> Result<Reply, TransportFailure>,
    may_send: impl Fn() -> bool,
    scan: Option<ScanInput<'_>>,
) -> Option<FetchResult> {
    let mut stopped = false;
    let result = fetch_snapshot_with(scan, hidden, |url| {
        if may_send() {
            get(url)
        } else {
            stopped = true;
            // Never read: a stopped chain's result is dropped below.
            Err(TransportFailure {
                reason: UnavailableReason::Connect,
                message: None,
            })
        }
    });
    (!stopped).then_some(result)
}

/// One authenticated GET. The credential is only ever inside the header, and
/// a failure carries only its classified reason and the TLS or I/O error's own
/// message, never the URL or the reply.
// coverage:off — the one real HTTPS GET, reached only from the poll loop that never returns. What it gets is read by `read_reply`, tested on built responses and over loopback TLS, and every decision it feeds is made in `refresh`, tested over an injected `get`.
fn send(url: &str, username: &str, token: &str) -> Result<Reply, TransportFailure> {
    read_reply(
        usage_http::get(url, Auth::Basic { username, token })
            .header("Accept", "application/json")
            .header("User-Agent", USER_AGENT)
            .call(),
    )
}
// coverage:on

/// What one request came to, as the recipe reads it: the transport failure
/// that left it without a reply, or its status's verdict and, for a 2xx, its
/// body or the failure that cut the body short.
fn read_reply(
    called: Result<ureq::http::Response<ureq::Body>, ureq::Error>,
) -> Result<Reply, TransportFailure> {
    let mut response = called.map_err(|error| TransportFailure::of(&error))?;
    let status = response.status().as_u16();
    let retry_after = response
        .headers()
        .get("Retry-After")
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    Ok(match usage_http::classify(status, retry_after.as_deref()) {
        Verdict::Read => match response.body_mut().read_to_string() {
            Ok(body) => Reply::Read(body),
            Err(error) => Reply::Unread(TransportFailure::of(&error)),
        },
        verdict => Reply::Status { status, verdict },
    })
}

/// The chain itself, over an injected `get`, so every branch is testable
/// without a network: the account, its workspaces (one page for up to a
/// hundred of them), then the first page of each workspace's authored pull
/// requests, then further pages within [`PAGING_REQUEST_BOUND`] — sequentially,
/// `2 + W` requests when every first page held its whole list — and then, when
/// `scan` is given, the reviewer scan ([`scan_review_requests`]).
fn fetch_snapshot_with(
    scan: Option<ScanInput<'_>>,
    hidden: &BTreeSet<String>,
    mut send: impl FnMut(&str) -> Result<Reply, TransportFailure>,
) -> FetchResult {
    let sent = std::cell::Cell::new(0_usize);
    let mut get = |url: &str| {
        sent.set(sent.get() + 1);
        send(url)
    };
    let unexpected = |request: Request| {
        FetchResult::Unavailable(request.failed(UnavailableReason::UnexpectedResponse))
    };
    let user = match body_of(get(&format!("{API_BASE}/user")), Request::User) {
        Ok(body) => body,
        Err(stop) => return *stop,
    };
    let Ok(user) = serde_json::from_str::<Value>(&user) else {
        return unexpected(Request::User);
    };
    let identity = parse_identity(&user);
    let Some(account) = identity.request_identifier().map(str::to_string) else {
        return unexpected(Request::User);
    };

    let mut slugs = Vec::new();
    let mut page_url = Some(build_workspaces_url());
    // A counted `for`, not a `while` with a counter: the bound is then a
    // property of the loop itself, and no arithmetic on it can be mutated
    // into an endless chain.
    for _ in 0..MAX_WORKSPACE_PAGES {
        let Some(url) = page_url.take() else {
            break;
        };
        let workspaces = match body_of(get(&url), Request::Workspaces) {
            Ok(body) => body,
            Err(stop) => return *stop,
        };
        let Some((page_slugs, next)) = parse_workspace_slugs(&workspaces) else {
            return unexpected(Request::Workspaces);
        };
        slugs.extend(page_slugs);
        page_url = next;
    }

    let mut per_workspace = Vec::with_capacity(slugs.len());
    let mut skipped_workspaces = Vec::new();
    let mut skipped_statuses = SkippedStatuses::default();
    let mut listed_workspaces = Vec::with_capacity(slugs.len());
    for slug in slugs {
        let reply = get(&excluding(
            build_pull_requests_url(&slug, &account),
            hidden,
            &slug,
            "destination.repository.full_name",
            true,
        ));
        // A workspace the token cannot read is skipped and named; the others
        // still list.
        if let Ok(Reply::Status {
            status,
            verdict: Verdict::Forbidden | Verdict::NotFound,
        }) = reply
        {
            skipped_workspaces.push(slug);
            skipped_statuses.note(status);
            continue;
        }
        let page = match body_of(reply, Request::PullRequests) {
            Ok(body) => body,
            Err(stop) => return *stop,
        };
        let Some(first) = parse_pull_requests(&page) else {
            return unexpected(Request::PullRequests);
        };
        per_workspace.push(first);
        listed_workspaces.push(slug);
    }

    follow_pull_request_pages(
        &mut per_workspace,
        &listed_workspaces,
        hidden,
        &mut get,
        || sent.get(),
    );
    let per_workspace = per_workspace.into_iter().map(|(rows, _)| rows).collect();
    let review = match scan {
        Some(scan) => scan_review_requests(&listed_workspaces, hidden, &identity, scan, &mut get),
        None => ReviewScan::NotRun,
    };

    FetchResult::Ok {
        pull_requests: merge_newest_first(per_workspace),
        skipped_workspaces,
        skipped_statuses,
        identity,
        review,
    }
}

/// What a due reviewer scan runs with.
#[derive(Debug, Clone, Copy)]
struct ScanInput<'a> {
    /// The refresh's Unix time.
    now_unix: u64,
    /// The registered workspaces' BitBucket repositories, as
    /// `workspace/repo` ([`registered_repositories`]).
    registered: &'a [String],
}

/// The BitBucket repositories `remotes` name, as `workspace/repo`, in order
/// and once each ignoring case: the remotes a BitBucket pull request could
/// belong to by the rule that places its row in the tree
/// ([`agrees`]). The reviewer scan queries them whatever their activity.
fn registered_repositories(remotes: &[Remote]) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for remote in remotes {
        let Some(identity) = parse_remote_url(&remote.url) else {
            continue;
        };
        if agrees(&identity, PullRequestProvider::Bitbucket, &identity.path)
            && !names
                .iter()
                .any(|name| name.eq_ignore_ascii_case(&identity.path))
        {
            names.push(identity.path);
        }
    }
    names
}

/// Whether the scan already keeps `workspace`'s repository `repo`.
fn keeps(repos: &[(&str, String)], workspace: &str, repo: &str) -> bool {
    repos
        .iter()
        .any(|(theirs, slug)| *theirs == workspace && slug.eq_ignore_ascii_case(repo))
}

/// The reviewer scan (`bitbucket-pull-requests`: *Review-Requested
/// Pull-Request Discovery*): first the registered repositories of the listed
/// workspaces, whatever their activity, then each listed workspace's
/// repository pages, in order, keeping the repositories updated in the thirty
/// days before the scan's time, up to [`REVIEW_REPOS`] in all, then the
/// reviewer query of each kept repository, page by page. Pages past a first one are followed up to
/// [`REVIEW_EXTRA_PAGES`] a scan. A 403 or 404 skips its workspace or
/// repository unnamed; any other failure ends the scan
/// ([`ReviewScan::Failed`]).
fn scan_review_requests(
    workspaces: &[String],
    hidden: &BTreeSet<String>,
    identity: &BitbucketActorIdentity,
    scan: ScanInput<'_>,
    mut get: impl FnMut(&str) -> Result<Reply, TransportFailure>,
) -> ReviewScan {
    // The identity always has one: the chain stops before here without it.
    let Some(filter) = reviewer_filter(identity) else {
        return ReviewScan::NotRun;
    };
    let since = scan.now_unix.saturating_sub(REVIEW_WINDOW_SECS);
    let mut extra_pages = 0_usize;
    let mut repos: Vec<(&str, String)> = Vec::new();
    // A registered repository is one the user works in: it is queried
    // however far down its workspace's activity order it sits.
    for full_name in scan.registered {
        if repos.len() == REVIEW_REPOS {
            break;
        }
        let Some((owner, repo)) = full_name.split_once('/') else {
            continue;
        };
        let Some(workspace) = workspaces
            .iter()
            .find(|workspace| workspace.eq_ignore_ascii_case(owner))
        else {
            continue;
        };
        if !keeps(&repos, workspace, repo) && !hidden.contains(&full_name.to_ascii_lowercase()) {
            repos.push((workspace.as_str(), repo.to_string()));
        }
    }
    for workspace in workspaces {
        if repos.len() >= REVIEW_REPOS {
            break;
        }
        let mut next = Some(build_repositories_url(workspace));
        // Counted, as the workspace listing is: the bound is the loop's own.
        for page in 0..=REVIEW_EXTRA_PAGES {
            let Some(url) = next.take() else {
                break;
            };
            if page > 0 && !another_page(&mut extra_pages) {
                break;
            }
            let body = match scan_body(
                get(&excluding(url, hidden, workspace, "full_name", false)),
                Request::Repositories,
            ) {
                Ok(Some(body)) => body,
                Ok(None) => break,
                Err(failed) => return failed,
            };
            let Some((recent, following)) = parse_recent_repositories(&body, since) else {
                return scan_failed(Request::Repositories);
            };
            for repo in recent {
                if repos.len() == REVIEW_REPOS {
                    break;
                }
                // A listing that moves between two pages can repeat one, and
                // it names the registered repositories again.
                let kept = keeps(&repos, workspace, &repo);
                if !kept && !hidden.contains(&format!("{workspace}/{repo}").to_ascii_lowercase()) {
                    repos.push((workspace.as_str(), repo));
                }
            }
            if repos.len() == REVIEW_REPOS {
                break;
            }
            next = following;
        }
    }

    let mut rows = Vec::new();
    let mut authors = Vec::new();
    for (workspace, repo) in repos {
        // A list that moves between two pages can repeat a pull request.
        let mut listed = BTreeSet::new();
        let mut theirs = Vec::new();
        for page in 1..=MAX_PULL_REQUEST_PAGES {
            if page > 1 && !another_page(&mut extra_pages) {
                break;
            }
            let url = build_review_requests_url(workspace, &repo, &filter, page);
            let body = match scan_body(get(&url), Request::ReviewRequests) {
                Ok(Some(body)) => body,
                Ok(None) => break,
                Err(failed) => return failed,
            };
            let Some((more, more_pages)) = parse_review_requests(&body) else {
                return scan_failed(Request::ReviewRequests);
            };
            for (row, author) in more {
                if listed.insert(row.id) {
                    theirs.push(row);
                    authors.push(author);
                }
            }
            if !more_pages {
                break;
            }
        }
        rows.push(theirs);
    }
    ReviewScan::Done {
        rows: merge_newest_first(rows),
        authors,
    }
}

/// Whether the scan may request one more page past a first one, counting it
/// against [`REVIEW_EXTRA_PAGES`] when it may.
fn another_page(extra_pages: &mut usize) -> bool {
    if *extra_pages >= REVIEW_EXTRA_PAGES {
        return false;
    }
    *extra_pages += 1;
    true
}

/// A scan reply's body; `None` for a 403 or 404, which skips what it named;
/// or the failed scan any other reply ends with, its failure naming
/// `request`.
fn scan_body(
    reply: Result<Reply, TransportFailure>,
    request: Request,
) -> Result<Option<String>, ReviewScan> {
    if let Ok(Reply::Status {
        verdict: Verdict::Forbidden | Verdict::NotFound,
        ..
    }) = reply
    {
        return Ok(None);
    }
    body_of(reply, request).map(Some).map_err(|stop| {
        let retry_after = match stop.as_ref() {
            FetchResult::RateLimited { retry_after, .. } => *retry_after,
            _ => None,
        };
        let failure = stop.failure().cloned().unwrap_or_else(
            // coverage:off — `body_of` names the request in every result it stops with; only a refresh with no credential has none, and it never reaches a request.
            || request.failed(UnavailableReason::UnexpectedResponse),
            // coverage:on
        );
        ReviewScan::Failed {
            failure,
            retry_after,
        }
    })
}

/// The failed scan a body that does not parse ends with.
fn scan_failed(request: Request) -> ReviewScan {
    ReviewScan::Failed {
        failure: request.failed(UnavailableReason::UnexpectedResponse),
        retry_after: None,
    }
}

/// Follow each workspace's `next` links, in workspace order, once every first
/// page is in (`bitbucket-pull-requests`: *Pull-Request List Paging*). A
/// workspace stops at [`PAGE_LEN`] rows, [`MAX_PULL_REQUEST_PAGES`] pages or
/// the end of its list; all paging stops once `sent()` reaches
/// [`PAGING_REQUEST_BOUND`] or a page answers 429. A page that fails or does
/// not parse ends its workspace's paging and keeps the rows already listed.
fn follow_pull_request_pages(
    lists: &mut [(Vec<PullRequestSummary>, Option<String>)],
    workspaces: &[String],
    hidden: &BTreeSet<String>,
    mut get: impl FnMut(&str) -> Result<Reply, TransportFailure>,
    sent: impl Fn() -> usize,
) {
    let rows_wanted = PAGE_LEN as usize;
    'paging: for ((rows, next), workspace) in lists.iter_mut().zip(workspaces) {
        // A counted `for` from the first page, which is already in: the bound
        // is a property of the loop, as in the workspace listing.
        for _ in 1..MAX_PULL_REQUEST_PAGES {
            if rows.len() >= rows_wanted {
                break;
            }
            let Some(url) = next.take() else {
                break;
            };
            if sent() >= PAGING_REQUEST_BOUND {
                break 'paging;
            }
            let body = match get(&excluding(
                with_review_fields(&url),
                hidden,
                workspace,
                "destination.repository.full_name",
                true,
            )) {
                Ok(Reply::Read(body)) => body,
                Ok(Reply::Status {
                    verdict: Verdict::RateLimited { .. },
                    ..
                }) => break 'paging,
                _ => break,
            };
            let Some((more, following)) = parse_pull_requests(&body) else {
                break;
            };
            rows.extend(more);
            *next = following;
        }
        rows.truncate(rows_wanted);
    }
}

/// A reply's body, or the result the whole refresh stops with, its failure
/// naming `request`. Boxed, since a refresh's result is large and the body is
/// the common case.
fn body_of(
    reply: Result<Reply, TransportFailure>,
    request: Request,
) -> Result<String, Box<FetchResult>> {
    let transport = |failure| RequestFailure::transport(request.template(), failure);
    match reply {
        Ok(Reply::Read(body)) => Ok(body),
        // A body that could not be read whole is as unavailable as one that
        // does not parse.
        Ok(Reply::Unread(failure)) => Err(Box::new(FetchResult::Unavailable(transport(failure)))),
        Err(failure) => Err(Box::new(FetchResult::Transient(transport(failure)))),
        Ok(Reply::Status { status, verdict }) => Err(Box::new(match verdict {
            // A read verdict with no body: nothing to parse.
            Verdict::Read => {
                FetchResult::Unavailable(request.failed(UnavailableReason::UnexpectedResponse))
            }
            Verdict::RateLimited { retry_after } => FetchResult::RateLimited {
                retry_after,
                failure: request.failed(UnavailableReason::RateLimited),
            },
            // Outside the per-workspace step there is nothing to skip. A 403
            // on `/user` or `/user/workspaces` means the token lacks a read
            // scope the recipe needs — a credential problem the user fixes in
            // Settings, so it reports as unauthenticated rather than as an
            // outage. A 404 there is as transient as any other status.
            Verdict::Unauthenticated | Verdict::Forbidden => FetchResult::Unauthenticated(Some(
                request.failed(UnavailableReason::HttpStatus { status }),
            )),
            Verdict::NotFound | Verdict::Transient => {
                FetchResult::Transient(request.failed(UnavailableReason::HttpStatus { status }))
            }
        })),
    }
}

// ---- the provider's limits ----

/// BitBucket's one rate-limit deadline, the Unix second it ends at, zero when
/// never set. Its poller and its detail reads share it, since BitBucket's
/// hourly limit is assumed to cover both (design D8).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct BitbucketDeadline {
    pub until: u64,
}

impl Deadlines for BitbucketDeadline {
    fn held_until(&self) -> u64 {
        self.until
    }
}

/// BitBucket's limits: its deadline, its hourly detail budget and its detail
/// reads in flight, held on `AppService` and handed to the poller.
pub type BitbucketLimits = ProviderLimits<BitbucketDeadline>;

impl BitbucketLimits {
    pub fn new() -> Self {
        Self::with_budget(DETAIL_BUDGET)
    }

    /// Sets the deadline a 429 calls for, whether the poller or a detail read
    /// met it: its `Retry-After`, else 300 seconds, never more than an hour
    /// ahead. It only ever moves later, so a short delay never cuts short a
    /// longer one still holding.
    pub(crate) fn rate_limited(&self, retry_after: Option<u64>, now_unix: u64) {
        let until = now_unix.saturating_add(backoff(retry_after).as_secs());
        self.update_deadlines(|deadline| deadline.until = deadline.until.max(until));
    }

    /// Whether the poller must wait at `now_unix`, whichever request set the
    /// deadline. Never the budget or the reads in flight.
    pub(crate) fn holds_poller(&self, now_unix: u64) -> bool {
        now_unix < self.deadlines().until
    }
}

impl Default for BitbucketLimits {
    fn default() -> Self {
        Self::new()
    }
}

/// The tick rule for a provider enabled inside its deadline
/// (`bitbucket-pull-requests`: *Polling With Caching and Backoff*): while the
/// deadline holds, a snapshot still reading `disabled` is published as
/// `unavailable`, rate limited, and announced at once, as a 429 with no
/// previous rows reads, so the tree and any pull-request address say
/// BitBucket is unavailable rather than loading until the deadline passes. The
/// caller has checked that BitBucket is enabled. Returns whether it published.
pub(crate) fn publish_held_unavailable(
    handle: &BitbucketPullRequestsHandle,
    watcher: &WatcherManager,
    limits: &BitbucketLimits,
    now_unix: u64,
) -> bool {
    if !limits.holds_poller(now_unix) || handle.get().status != PullRequestsStatus::Disabled {
        return false;
    }
    handle.set(BitbucketPullRequestsState::unavailable(
        UnavailableReason::RateLimited,
    ));
    watcher.emit(CacheEvent::BitbucketPullRequestsUpdated);
    true
}

// ---- the poll loop ----

/// The snapshot a refresh leaves behind, given the one before it.
fn next_state(
    prev: &BitbucketPullRequestsState,
    result: FetchResult,
    now_unix: u64,
) -> BitbucketPullRequestsState {
    match result {
        FetchResult::Ok {
            pull_requests,
            skipped_workspaces,
            review,
            ..
        } => {
            // A scan that did not run, or failed, keeps the previous scan's
            // rows; `adopt_refresh` drops them when the credential changed.
            let review_requested = match review {
                ReviewScan::Done { rows, .. } => rows,
                ReviewScan::NotRun | ReviewScan::Failed { .. } => {
                    if prev.status == PullRequestsStatus::Ok {
                        prev.review_requested.clone()
                    } else {
                        Vec::new()
                    }
                }
            };
            BitbucketPullRequestsState {
                status: PullRequestsStatus::Ok,
                stale: false,
                fetched_at_unix: Some(now_unix),
                review_requested: without_authored(review_requested, &pull_requests),
                pull_requests,
                skipped_workspaces,
                reason: None,
            }
        }
        FetchResult::Unauthenticated(_) => {
            BitbucketPullRequestsState::status_only(PullRequestsStatus::Unauthenticated)
        }
        FetchResult::Unavailable(failure) => {
            BitbucketPullRequestsState::unavailable(failure.reason)
        }
        FetchResult::RateLimited { failure, .. } | FetchResult::Transient(failure) => {
            degrade_to_stale(prev, failure.reason)
        }
    }
}

/// `review_requested` without the rows `authored` also lists, compared as a
/// reference compares them: same id, same repository case-insensitively.
fn without_authored(
    review_requested: Vec<PullRequestSummary>,
    authored: &[PullRequestSummary],
) -> Vec<PullRequestSummary> {
    review_requested
        .into_iter()
        .filter(|row| {
            !authored.iter().any(|mine| {
                mine.id == row.id
                    && mine
                        .repo_full_name
                        .eq_ignore_ascii_case(&row.repo_full_name)
            })
        })
        .collect()
}

/// After a transient failure or a 429: keep the previous rows, marked stale,
/// and say why. With no previous rows to keep, the snapshot is unavailable,
/// for the same reason.
fn degrade_to_stale(
    prev: &BitbucketPullRequestsState,
    reason: UnavailableReason,
) -> BitbucketPullRequestsState {
    if prev.status == PullRequestsStatus::Ok && prev.rows().next().is_some() {
        BitbucketPullRequestsState {
            stale: true,
            reason: Some(reason),
            ..prev.clone()
        }
    } else {
        BitbucketPullRequestsState::unavailable(reason)
    }
}

/// Whether a new snapshot is worth announcing. The fetch time alone is not:
/// every successful refresh stamps a new one, so counting it would make every
/// refresh an event — and a refresh that changes nothing must be silent.
fn is_news(prev: &BitbucketPullRequestsState, next: &BitbucketPullRequestsState) -> bool {
    let without_time = |state: &BitbucketPullRequestsState| BitbucketPullRequestsState {
        fetched_at_unix: None,
        ..state.clone()
    };
    without_time(prev) != without_time(next)
}

/// The wait between refreshes: the setting, floored.
fn refresh_interval(setting_secs: u64) -> Duration {
    Duration::from_secs(setting_secs.max(MIN_REFRESH_SECS))
}

/// How far ahead a 429 sets the deadline: the hint, else the default, never
/// more than an hour.
fn backoff(retry_after: Option<u64>) -> Duration {
    Duration::from_secs(
        retry_after
            .unwrap_or(DEFAULT_BACKOFF_SECS)
            .min(MAX_BACKOFF_SECS),
    )
}

/// Whether a refresh is due at `now`: the interval has elapsed since the last
/// one (or there was none), and the deadline does not hold.
fn refresh_due(last_poll: Option<Instant>, held: bool, interval: Duration, now: Instant) -> bool {
    let due = last_poll.is_none_or(|t| now.duration_since(t) >= interval);
    due && !held
}

/// Whether a refresh at `now` should run the reviewer scan
/// (`bitbucket-pull-requests`: *Reviewer Scan Cadence*): when the rows it
/// would carry forward cannot be carried (`carried` is false: the snapshot is
/// not ok and fresh, or was read under another credential), when no scan has
/// succeeded yet, or once the larger of twenty minutes and `interval` has passed
/// since the last that did.
fn scan_due(last_scan: Option<Instant>, carried: bool, interval: Duration, now: Instant) -> bool {
    let wait = interval.max(Duration::from_secs(REVIEW_SCAN_SECS));
    !carried || last_scan.is_none_or(|t| now.duration_since(t) >= wait)
}

/// Whether the current snapshot's review rows may carry forward under
/// `credential`: it is ok and fresh, and was read under that credential.
fn carries(handle: &BitbucketPullRequestsHandle, credential: &ResolvedCredentialContext) -> bool {
    let state = handle.get();
    state.status == PullRequestsStatus::Ok
        && !state.stale
        && handle.credential_context().as_ref() == Some(credential)
}

/// When the last scan succeeded, after a refresh at `now` whose result is
/// `result`: now when it scanned to the end, never when it failed (so the
/// next refresh scans again), and unchanged otherwise.
fn last_scan_after(
    last_scan: Option<Instant>,
    result: Option<&FetchResult>,
    now: Instant,
) -> Option<Instant> {
    match result.and_then(FetchResult::scan) {
        Some(ReviewScan::Done { .. }) => Some(now),
        Some(ReviewScan::Failed { .. }) => None,
        _ => last_scan,
    }
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// The line a recovery writes.
const RECOVERED: &str = "specforge: bitbucket: recovered";

/// What the poll loop says on standard error (`bitbucket-pull-requests`:
/// *Failures Are Reported on Standard Error*), and the reason of the refresh
/// before, while it failed. A refresh that fails for a new reason, the first
/// failure included, writes its request's line; one that fails as the refresh
/// before it did writes nothing, so a lasting outage is one line, not one per
/// poll; and the first refresh that succeeds after a failure writes that
/// BitBucket has recovered. A refresh a reply left unauthenticated fails for
/// that reply's status, although its snapshot carries no reason; one with no
/// credential has no failure, writes nothing, and the next failure is new.
///
/// A refresh that succeeds may still have skipped workspaces whose listings
/// answered 403 or 404. It writes one line per distinct status when those
/// statuses differ from the last successful refresh's, and nothing while they
/// stay the same or there are none.
#[derive(Debug, Default)]
struct FailureLog {
    failing: Option<UnavailableReason>,
    /// The skipped statuses of the last refresh that succeeded.
    skipped: SkippedStatuses,
    /// Why the last reviewer scan failed, while it did
    /// (`bitbucket-pull-requests`: *Reviewer Scan Failures*).
    scan_failing: Option<UnavailableReason>,
}

/// The line a skipped workspace's `status` writes. Like a failure's, it names
/// the request by its template, never the workspace.
fn skipped_line(status: u16) -> String {
    format!(
        "specforge: bitbucket: GET {} answered HTTP {status}: workspace skipped",
        Request::PullRequests.template()
    )
}

impl FailureLog {
    /// Notes one adopted refresh's result, writing its line, if it calls for
    /// one, through `write`.
    fn observe(&mut self, result: &FetchResult, mut write: impl FnMut(&str)) {
        let previous = self.failing.take();
        match result.failure() {
            Some(failure) => {
                self.failing = Some(failure.reason);
                if previous != self.failing {
                    write(&failure.line("bitbucket"));
                }
            }
            None => {
                if previous.is_some() && matches!(result, FetchResult::Ok { .. }) {
                    write(RECOVERED);
                }
            }
        }
        if let FetchResult::Ok {
            skipped_statuses,
            review,
            ..
        } = result
        {
            if *skipped_statuses != self.skipped {
                for status in skipped_statuses.statuses() {
                    write(&skipped_line(status));
                }
                self.skipped = *skipped_statuses;
            }
            match review {
                ReviewScan::Failed { failure, .. } => {
                    let previous = self.scan_failing.replace(failure.reason);
                    if previous != self.scan_failing {
                        write(&failure.line("bitbucket"));
                    }
                }
                ReviewScan::Done { .. } => self.scan_failing = None,
                ReviewScan::NotRun => {}
            }
        }
    }
}

/// Run the poll loop on the calling thread. Honours the enabled flag, the
/// refresh interval and the deadline, caches the latest snapshot, and emits
/// `CacheEvent::BitbucketPullRequestsUpdated` whenever the snapshot changes. Never reads
/// a credential or issues a request while disabled. Reports a changed failure
/// reason, and a recovery, on standard error ([`FailureLog`]).
// coverage:off — the poll loop never returns, and it reads the wall clock, the process environment, standard error and the real `send`; the app's pollers run its idle arm by chance of timing, asserting nothing. Its steps (`refresh_due`, `refresh_interval`, `publish_held_unavailable`, `resolve_credential`, `refresh`, `FailureLog::observe`, `adopt_refresh`) are each tested over injected values.
fn run_poller(
    settings: Arc<SettingsStore>,
    registry: Arc<Mutex<WorkspaceRegistry>>,
    watcher: WatcherManager,
    handle: BitbucketPullRequestsHandle,
    limits: BitbucketLimits,
) {
    let mut last_poll: Option<Instant> = None;
    let mut last_scan: Option<Instant> = None;
    let mut failures = FailureLog::default();

    loop {
        if !settings.bitbucket_enabled() {
            // Idle: collapse to Disabled once (announcing, so the rows go),
            // then keep sleeping without touching a credential or the network.
            // The deadline stays: it is the provider's, and switching it off
            // and on must not reset it (design D8). The failure log does
            // reset, so a failure after switching back on is reported anew.
            if handle.get().status != PullRequestsStatus::Disabled {
                handle.set(BitbucketPullRequestsState::disabled());
                watcher.emit(CacheEvent::BitbucketPullRequestsUpdated);
            }
            last_poll = None;
            last_scan = None;
            failures = FailureLog::default();
            std::thread::sleep(TICK);
            continue;
        }

        publish_held_unavailable(&handle, &watcher, &limits, now_unix());
        let now = Instant::now();
        let interval = refresh_interval(settings.bitbucket_refresh_secs());
        if refresh_due(last_poll, limits.holds_poller(now_unix()), interval, now) {
            let credential = resolve_credential(
                |name| std::env::var(name).ok(),
                || settings.bitbucket_stored_credential(),
            );
            let hidden = settings.hidden_for("bitbucket/");
            let scan_at = credential.as_ref().and_then(|credential| {
                scan_due(
                    last_scan,
                    carries(&handle, credential.context()),
                    interval,
                    now,
                )
                .then(now_unix)
            });
            // Read only for a due scan: one memoized `git remote -v` a
            // registered repository, no lock held across it.
            let registered = match scan_at {
                Some(_) => {
                    let repos = registry
                        .lock()
                        .map(|registry| registry.repos())
                        .unwrap_or_default();
                    let remotes: Vec<Remote> = repos
                        .iter()
                        .flat_map(|repo_id| watcher.remotes(repo_id))
                        .collect();
                    registered_repositories(&remotes)
                }
                None => Vec::new(),
            };
            let result = match &credential {
                None => Some(FetchResult::Unauthenticated(None)),
                Some(credential) => refresh(
                    &hidden,
                    |url| send(url, credential.username(), credential.api_token()),
                    || {
                        settings.bitbucket_enabled()
                            && !limits.holds_poller(now_unix())
                            && settings.hidden_for("bitbucket/") == hidden
                    },
                    scan_at.map(|now_unix| ScanInput {
                        now_unix,
                        registered: &registered,
                    }),
                ),
            };
            last_scan = last_scan_after(last_scan, result.as_ref(), now);
            let identity = match &result {
                Some(FetchResult::Ok { identity, .. }) => Some(identity.clone()),
                _ => None,
            };
            last_poll = Some(now);
            if let Some(retry_after) = rate_limit_hint(result.as_ref()) {
                limits.rate_limited(retry_after, now_unix());
            }
            // Stopped short, or switched off once the chain ran: drop the
            // result, and let the next pass collapse the snapshot to Disabled
            // or wait the deadline out.
            if settings.bitbucket_enabled() {
                if let Some(result) = &result {
                    failures.observe(result, |line| eprintln!("{line}"));
                }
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

/// The 429 hint a refresh's result carries, when the refresh or its reviewer
/// scan was rate limited: the deadline is the provider's either way.
fn rate_limit_hint(result: Option<&FetchResult>) -> Option<Option<u64>> {
    let result = result?;
    if let FetchResult::RateLimited { retry_after, .. } = result {
        return Some(*retry_after);
    }
    match result.scan()? {
        ReviewScan::Failed {
            failure,
            retry_after,
        } => (failure.reason == UnavailableReason::RateLimited).then_some(*retry_after),
        _ => None,
    }
}

/// Adopt one refresh's result: replace rows and the private contexts with
/// what it read when it fetched, keep the contexts the current rows were
/// fetched under when it degraded them to stale, and clear them in any other
/// status change. A stopped chain stamps nothing. Returns whether anything
/// changed, and publishes when rows are actual news.
fn adopt_refresh(
    handle: &BitbucketPullRequestsHandle,
    watcher: &WatcherManager,
    result: Option<FetchResult>,
    credential: Option<ResolvedCredentialContext>,
    identity: Option<BitbucketActorIdentity>,
    now_unix: u64,
) -> bool {
    let Some(result) = result else {
        return false;
    };
    let prev = handle.get();
    let previous_credential = handle.credential_context();
    let previous_identity = handle.identity();
    let previous_authors = handle.review_authors();
    let fetched = matches!(&result, FetchResult::Ok { .. });
    let scanned = match result.scan() {
        Some(ReviewScan::Done { authors, .. }) => Some(authors.clone()),
        _ => None,
    };
    let mut next = next_state(&prev, result, now_unix);
    // Rows carried forward from another credential authorise nothing, and are
    // not shown under the new one either (*Reviewer Scan Cadence*).
    let carried_over = fetched && scanned.is_none() && credential != previous_credential;
    if carried_over {
        next.review_requested.clear();
    }
    let next_authors = match scanned {
        Some(authors) => authors,
        None if next.review_requested.is_empty() => Vec::new(),
        None => previous_authors.clone(),
    };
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
    if next != prev
        || next_credential != previous_credential
        || next_identity != previous_identity
        || next_authors != previous_authors
    {
        let news = is_news(&prev, &next);
        handle.adopt(next, next_credential, next_identity, next_authors);
        if news {
            watcher.emit(CacheEvent::BitbucketPullRequestsUpdated);
        }
        true
    } else {
        false
    }
}

/// Spawn the poll loop on a background thread (mirroring
/// `quota::spawn_poller`). The thread lives for the process; while the feature
/// is disabled it only re-checks the flag and never reaches the network.
/// `limits` are the provider's, shared with the detail reads.
pub fn spawn_poller(
    settings: Arc<SettingsStore>,
    registry: Arc<Mutex<WorkspaceRegistry>>,
    watcher: WatcherManager,
    handle: BitbucketPullRequestsHandle,
    limits: BitbucketLimits,
) {
    std::thread::spawn(move || run_poller(settings, registry, watcher, handle, limits));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::events::PullRequestProvider;
    use crate::pull_request_limits::{admit_or_fail, wait_until, Admission, DetailPermit};
    use crate::usage_http::classify;
    use serde_json::json;
    use std::collections::HashMap;

    // ------------------------------------------------------------ fixtures

    fn row(id: u64, updated_at_unix: u64) -> PullRequestSummary {
        PullRequestSummary {
            id,
            title: format!("PR {id}"),
            repo_full_name: "ws/repo".to_string(),
            source_branch: "feature".to_string(),
            destination_branch: "main".to_string(),
            url: format!("https://bitbucket.org/ws/repo/pull-requests/{id}"),
            draft: false,
            updated_at_unix,
            review: None,
            open_tasks: 0,
            author: None,
            checks: None,
            conflicting: false,
            unresolved_threads: 0,
            source_repo_full_name: "ws/repo".to_string(),
            head_commit: None,
            commits: None,
            comments: None,
        }
    }

    fn ok_state(rows: Vec<PullRequestSummary>) -> BitbucketPullRequestsState {
        BitbucketPullRequestsState {
            review_requested: Vec::new(),
            status: PullRequestsStatus::Ok,
            stale: false,
            fetched_at_unix: Some(1_000),
            pull_requests: rows,
            skipped_workspaces: vec!["locked-ws".to_string()],
            reason: None,
        }
    }

    /// A request that produced no reply, for `reason`, with the TLS or I/O
    /// error's own message.
    fn transport(reason: UnavailableReason, message: &str) -> TransportFailure {
        TransportFailure {
            reason,
            message: Some(message.to_string()),
        }
    }

    /// What an offline route answers: a refused connection.
    fn offline_failure() -> TransportFailure {
        transport(UnavailableReason::Connect, "connection refused")
    }

    /// The rejected certificate a TLS-inspecting network's re-signed chain
    /// meets.
    fn untrusted_certificate() -> TransportFailure {
        transport(
            UnavailableReason::CertificateUntrusted,
            "invalid peer certificate: UnknownIssuer",
        )
    }

    /// A refresh that timed out on `/2.0/user`.
    fn timed_out() -> FetchResult {
        FetchResult::Transient(RequestFailure::transport(
            "/2.0/user",
            transport(UnavailableReason::Timeout, "timeout: global"),
        ))
    }

    /// The reply a scripted route gives: its status and body, read as `send`
    /// reads a reply, or `failure` when the route is offline.
    fn scripted(
        reply: Option<(u16, String)>,
        failure: &TransportFailure,
    ) -> Result<Reply, TransportFailure> {
        let (status, body) = reply.ok_or_else(|| failure.clone())?;
        Ok(match classify(status, None) {
            Verdict::Read => Reply::Read(body),
            verdict => Reply::Status { status, verdict },
        })
    }

    fn user(account_id: &str, uuid: &str) -> Value {
        json!({ "account_id": account_id, "uuid": uuid, "display_name": account_id })
    }

    /// A pull-request page's rows alone.
    fn rows_of(body: &str) -> Option<Vec<PullRequestSummary>> {
        parse_pull_requests(body).map(|(rows, _)| rows)
    }

    /// The identity a `{ "uuid": ... }` account reply parses into, when only
    /// the uuid and no display name are supplied.
    fn identity_of_uuid(uuid: &str) -> BitbucketActorIdentity {
        BitbucketActorIdentity::of_uuid(uuid)
    }

    fn participant(who: Value, approved: bool, state: Option<&str>) -> Value {
        json!({ "user": who, "role": "REVIEWER", "approved": approved, "state": state })
    }

    // ------------------------------------------------------------ the URL

    #[test]
    fn the_pull_requests_url_is_the_recipe_with_the_review_fields_encoded() {
        let url = build_pull_requests_url("ws", "{me-uuid}");
        assert_eq!(
            url,
            "https://api.bitbucket.org/2.0/workspaces/ws/pullrequests/%7Bme-uuid%7D\
             ?state=OPEN&sort=-updated_on&pagelen=50\
             &fields=%2Bvalues.participants%2C%2Bvalues.reviewers"
        );
        assert!(url.contains("state=OPEN"));
        assert!(url.contains("sort=-updated_on"));
        assert!(url.contains("pagelen=50"));
        assert!(url.contains("%2Bvalues.participants"));
        assert!(url.contains("%2Bvalues.reviewers"));
        assert!(!url.contains('+'), "a raw + decodes as a space: {url}");
    }

    #[test]
    fn the_pull_requests_url_escapes_its_path_segments() {
        let url = build_pull_requests_url("my ws", "557058:abc/def");
        assert!(
            url.starts_with(
                "https://api.bitbucket.org/2.0/workspaces/my%20ws/pullrequests/557058%3Aabc%2Fdef?"
            ),
            "{url}"
        );
    }

    // ------------------------------------------------------------ credentials

    fn env_of(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let map: HashMap<String, String> = pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        move |name| map.get(name).cloned()
    }

    fn stored() -> Option<BitbucketCredential> {
        Some(BitbucketCredential::new(
            "stored-user".into(),
            "stored-token".into(),
            CredentialSource::Legacy,
        ))
    }

    #[test]
    fn a_complete_environment_pair_overrides_the_stored_one() {
        let env = env_of(&[
            ("BITBUCKET_USERNAME", "env-user"),
            ("BITBUCKET_API_TOKEN", "env-token"),
        ]);
        let credential = resolve_credential(env, stored).unwrap();
        assert_eq!(credential.username(), "env-user");
        assert_eq!(credential.api_token(), "env-token");
        assert_eq!(credential.context().source(), CredentialSource::Environment);
    }

    #[test]
    fn a_complete_environment_pair_never_reads_the_store() {
        let env = env_of(&[
            ("BITBUCKET_USERNAME", "env-user"),
            ("BITBUCKET_API_TOKEN", "env-token"),
        ]);
        let credential = resolve_credential(env, || -> Option<BitbucketCredential> {
            panic!("an environment pair must not read the credential store")
        });
        assert!(credential.is_some());
    }

    #[test]
    fn a_partial_environment_reads_the_store_once() {
        let reads = std::cell::Cell::new(0);
        let credential =
            resolve_credential(env_of(&[("BITBUCKET_API_TOKEN", "env-token")]), || {
                reads.set(reads.get() + 1);
                stored()
            });
        assert_eq!(credential, stored());
        assert_eq!(reads.get(), 1);
    }

    #[test]
    fn a_partial_environment_does_not_override() {
        for pairs in [
            [("BITBUCKET_USERNAME", "env-user")],
            [("BITBUCKET_API_TOKEN", "env-token")],
        ] {
            assert_eq!(resolve_credential(env_of(&pairs), stored), stored());
        }
        // An empty value is as good as unset.
        let env = env_of(&[
            ("BITBUCKET_USERNAME", "env-user"),
            ("BITBUCKET_API_TOKEN", ""),
        ]);
        assert_eq!(resolve_credential(env, stored), stored());
    }

    #[test]
    fn with_neither_source_there_is_no_credential() {
        assert_eq!(resolve_credential(env_of(&[]), stored), stored());
        assert_eq!(resolve_credential(env_of(&[]), || None), None);
    }

    // ------------------------------------------------------------ the account

    #[test]
    fn the_account_is_its_uuid_when_present_else_its_account_id() {
        assert_eq!(
            parse_identity(&json!({ "uuid": "{u-1}", "account_id": "a-1" }))
                .request_identifier()
                .unwrap(),
            "{u-1}"
        );
        assert_eq!(
            parse_identity(&json!({ "account_id": "a-1" }))
                .request_identifier()
                .unwrap(),
            "a-1"
        );
        assert_eq!(
            parse_identity(&json!({ "uuid": "", "account_id": "a-1" }))
                .request_identifier()
                .unwrap(),
            "a-1",
            "an empty uuid is no uuid"
        );
        let nothing = parse_identity(&json!({ "display_name": "Ada" }));
        assert_eq!(nothing.request_identifier(), None);
        assert!(
            nothing.uuid.is_none() && nothing.account_id.is_none(),
            "a display name alone is no stable identity"
        );
    }

    #[test]
    fn the_identity_retains_both_stable_ids_and_the_display_name() {
        // Both stable values are retained even though requests use the uuid:
        // the action gate compares whichever the remote reports later.
        let identity = parse_identity(&user("a-1", "{u-1}"));
        assert_eq!(identity.uuid.as_deref(), Some("{u-1}"));
        assert_eq!(identity.account_id.as_deref(), Some("a-1"));
        assert_eq!(identity.display_name.as_deref(), Some("a-1"));
    }

    #[test]
    fn workspace_slugs_are_read_in_order_and_a_non_page_is_none() {
        let body = json!({
            "values": [
                { "workspace": { "slug": "w1", "uuid": "{1}" } },
                { "workspace": { "uuid": "{no-slug}" } },
                { "workspace": { "slug": "w2" } }
            ],
            "pagelen": 10
        })
        .to_string();
        assert_eq!(
            parse_workspace_slugs(&body),
            Some((vec!["w1".to_string(), "w2".to_string()], None))
        );
        assert_eq!(parse_workspace_slugs("not json"), None);
        assert_eq!(parse_workspace_slugs(r#"{"type": "error"}"#), None);
    }

    #[test]
    fn a_workspace_page_keeps_only_a_next_link_back_to_the_api() {
        let on_api = json!({
            "values": [{ "workspace": { "slug": "w1" } }],
            "next": format!("{API_BASE}/user/workspaces?page=2&pagelen=100")
        })
        .to_string();
        assert_eq!(
            parse_workspace_slugs(&on_api).and_then(|(_, next)| next),
            Some(format!("{API_BASE}/user/workspaces?page=2&pagelen=100"))
        );
        // The credential travels with every followed link, so a `next`
        // pointing anywhere else is dropped rather than requested.
        let elsewhere = json!({
            "values": [],
            "next": "https://evil.example/user/workspaces?page=2"
        })
        .to_string();
        assert_eq!(parse_workspace_slugs(&elsewhere), Some((vec![], None)));
        let not_a_string = json!({ "values": [], "next": 2 }).to_string();
        assert_eq!(parse_workspace_slugs(&not_a_string), Some((vec![], None)));
    }

    // ------------------------------------------------------------ the parser

    fn full_pull_request() -> Value {
        let author = user("me", "{me}");
        json!({
            "id": 42,
            "title": "Add the panel",
            "state": "OPEN",
            "draft": true,
            "author": author,
            "source": {
                "branch": { "name": "feature/panel" },
                "commit": { "hash": "e3b0c44298fc" },
                "repository": { "full_name": "ada/specforge" }
            },
            "destination": {
                "branch": { "name": "main" },
                "repository": { "full_name": "acme/specforge" }
            },
            "participants": [
                participant(user("rev-1", "{r1}"), true, Some("approved")),
            ],
            "reviewers": [user("rev-1", "{r1}"), user("rev-2", "{r2}")],
            "task_count": 3,
            "comment_count": 5,
            "updated_on": "2026-09-01T12:00:00.123456+00:00",
            "links": { "html": { "href": "https://bitbucket.org/acme/specforge/pull-requests/42" } }
        })
    }

    #[test]
    fn a_full_entry_parses_into_every_field() {
        let body = json!({ "values": [full_pull_request()] }).to_string();
        let rows = rows_of(&body).expect("a page");
        assert_eq!(
            rows,
            vec![PullRequestSummary {
                id: 42,
                title: "Add the panel".to_string(),
                repo_full_name: "acme/specforge".to_string(),
                source_branch: "feature/panel".to_string(),
                destination_branch: "main".to_string(),
                url: "https://bitbucket.org/acme/specforge/pull-requests/42".to_string(),
                draft: true,
                updated_at_unix: 1_788_264_000,
                review: Some(ReviewSummary {
                    approvals: 1,
                    changes_requested: 0,
                    pending: 1,
                }),
                open_tasks: 3,
                // The GitHub-only signals are never filled from BitBucket.
                author: None,
                checks: None,
                conflicting: false,
                unresolved_threads: 0,
                source_repo_full_name: "ada/specforge".to_string(),
                head_commit: Some("e3b0c44298fc".to_string()),
                commits: None,
                comments: Some(5),
            }]
        );
    }

    /// `bitbucket-pull-requests`: *A reply raises the count*. The same entry
    /// with one more comment and a new head reads as such.
    #[test]
    fn a_reply_raises_the_comment_count_and_a_push_moves_the_head() {
        let mut pr = full_pull_request();
        pr["comment_count"] = json!(6);
        pr["source"]["commit"]["hash"] = json!("9f86d081884c");
        let rows = rows_of(&json!({ "values": [pr] }).to_string()).expect("a page");
        assert_eq!(rows[0].comments, Some(6));
        assert_eq!(rows[0].head_commit.as_deref(), Some("9f86d081884c"));
        assert_eq!(rows[0].commits, None, "BitBucket carries no commit count");
    }

    /// A value the listing does not carry is absent, never zero; a zero
    /// count it does carry is kept.
    #[test]
    fn absent_signals_stay_absent() {
        let body = json!({ "values": [
            { "id": 1 },
            { "id": 2, "source": { "commit": { "hash": "" } }, "comment_count": null },
            { "id": 3, "source": { "commit": { "hash": 7 } }, "comment_count": "4" },
            { "id": 4, "comment_count": 0 },
            { "id": 5, "comment_count": 5_000_000_000u64 },
        ] })
        .to_string();
        let rows = rows_of(&body).expect("a page");
        let signals: Vec<_> = rows
            .iter()
            .map(|r| (r.head_commit.clone(), r.commits, r.comments))
            .collect();
        assert_eq!(
            signals,
            vec![
                (None, None, None),
                (None, None, None),
                (None, None, None),
                (None, None, Some(0)),
                (None, None, Some(u32::MAX)),
            ]
        );
    }

    #[test]
    fn missing_optional_fields_default_rather_than_fail() {
        // No participants, task_count, draft or links — the list shape without
        // the review fields, or a trimmed-down future response.
        let body = json!({
            "values": [{
                "id": 7,
                "title": "Bare",
                "source": { "branch": { "name": "b" } },
                "destination": { "branch": { "name": "main" } },
                "updated_on": "2026-09-01T12:00:00+00:00"
            }]
        })
        .to_string();
        let rows = rows_of(&body).expect("a page");
        assert_eq!(rows.len(), 1);
        let pr = &rows[0];
        assert_eq!(pr.id, 7);
        assert_eq!(pr.review, None, "no participants means unknown, not zero");
        assert_eq!(pr.open_tasks, 0);
        assert!(!pr.draft);
        assert_eq!(pr.url, "");
        assert_eq!(pr.repo_full_name, "");
        assert_eq!(pr.updated_at_unix, 1_788_264_000);
    }

    #[test]
    fn only_an_https_web_link_becomes_the_row_url() {
        for href in [
            "file:///etc/passwd",
            "javascript:alert(1)",
            "http://bitbucket.org/x",
            "https://evil.example/bitbucket.org/x",
            "https://bitbucket.org.evil.example/x",
        ] {
            let body = json!({ "values": [{ "id": 1, "links": { "html": { "href": href } } }] })
                .to_string();
            assert_eq!(rows_of(&body).unwrap()[0].url, "", "{href}");
        }
    }

    #[test]
    fn an_entry_without_an_id_is_skipped_and_a_non_page_is_none() {
        let body = json!({ "values": [{ "title": "no id" }, { "id": 9 }] }).to_string();
        let rows = rows_of(&body).expect("a page");
        assert_eq!(rows.iter().map(|r| r.id).collect::<Vec<_>>(), vec![9]);

        assert_eq!(rows_of("<html>"), None);
        assert_eq!(rows_of(r#"{"values": {}}"#), None);
        assert_eq!(
            rows_of(r#"{"values": []}"#),
            Some(Vec::new()),
            "an empty page is a page"
        );
    }

    #[test]
    fn a_huge_task_count_saturates_instead_of_wrapping() {
        let body = json!({ "values": [{ "id": 1, "task_count": 5_000_000_000u64 }] }).to_string();
        assert_eq!(rows_of(&body).unwrap()[0].open_tasks, u32::MAX);
    }

    // ------------------------------------------------------------ the review

    #[test]
    fn the_authors_own_approval_is_excluded() {
        let me = user("me", "{me}");
        let pr = json!({
            "author": me,
            "participants": [
                participant(user("me", "{me}"), true, Some("approved")),
                participant(user("other", "{o}"), true, Some("approved")),
            ],
        });
        let review = summarize_review(&pr).expect("participants present");
        assert_eq!(review.approvals, 1);
        assert_eq!(review.changes_requested, 0);
    }

    #[test]
    fn the_authors_own_change_request_is_excluded() {
        let pr = json!({
            "author": user("me", "{me}"),
            "participants": [participant(user("me", "{me}"), false, Some("changes_requested"))],
        });
        assert_eq!(summarize_review(&pr).unwrap().changes_requested, 0);
    }

    #[test]
    fn pending_reviewers_are_counted_from_the_reviewers_list() {
        let (a, b, c) = (user("a", "{a}"), user("b", "{b}"), user("c", "{c}"));
        let pr = json!({
            "author": user("me", "{me}"),
            "participants": [
                participant(a.clone(), true, Some("approved")),
                participant(b.clone(), false, Some("changes_requested")),
                // Commented only: a participant, but no response.
                participant(c.clone(), false, None),
            ],
            "reviewers": [a, b, c],
        });
        assert_eq!(
            summarize_review(&pr),
            Some(ReviewSummary {
                approvals: 1,
                changes_requested: 1,
                pending: 1,
            })
        );
    }

    #[test]
    fn a_response_without_participants_has_no_summary() {
        let pr = json!({ "author": user("me", "{me}"), "reviewers": [user("a", "{a}")] });
        assert_eq!(summarize_review(&pr), None);
        let pr = json!({ "participants": null });
        assert_eq!(summarize_review(&pr), None);
    }

    #[test]
    fn participants_without_reviewers_have_nothing_pending() {
        let pr = json!({
            "author": user("me", "{me}"),
            "participants": [participant(user("a", "{a}"), true, Some("approved"))],
        });
        assert_eq!(
            summarize_review(&pr),
            Some(ReviewSummary {
                approvals: 1,
                changes_requested: 0,
                pending: 0,
            })
        );
    }

    #[test]
    fn accounts_match_by_account_id_first_then_by_uuid() {
        // Both carry an account_id: it decides, even when the uuids agree.
        assert!(same_account(
            Some(&json!({ "account_id": "x", "uuid": "{1}" })),
            Some(&json!({ "account_id": "x", "uuid": "{2}" }))
        ));
        assert!(!same_account(
            Some(&json!({ "account_id": "x", "uuid": "{1}" })),
            Some(&json!({ "account_id": "y", "uuid": "{1}" }))
        ));
        // Either lacks one: the uuid decides.
        assert!(same_account(
            Some(&json!({ "uuid": "{1}" })),
            Some(&json!({ "account_id": "y", "uuid": "{1}" }))
        ));
        assert!(!same_account(
            Some(&json!({ "uuid": "{1}" })),
            Some(&json!({ "uuid": "{2}" }))
        ));
        // Nothing to match on is never a match.
        assert!(!same_account(Some(&json!({})), Some(&json!({}))));
        assert!(!same_account(None, Some(&json!({ "uuid": "{1}" }))));
    }

    #[test]
    fn a_reviewer_matched_by_uuid_alone_counts_as_responded() {
        // The participant entry carries only a uuid, the reviewer entry both —
        // the fallback is what keeps this reviewer from reading as pending.
        let pr = json!({
            "author": user("me", "{me}"),
            "participants": [participant(json!({ "uuid": "{a}" }), true, Some("approved"))],
            "reviewers": [user("a", "{a}")],
        });
        assert_eq!(summarize_review(&pr).unwrap().pending, 0);
    }

    // ------------------------------------------------------------ the chain

    /// A scripted BitBucket: each URL prefix maps to a `(status, body)` reply,
    /// or to a transport error (`failure`, a refused connection unless the
    /// test says otherwise); every URL requested is recorded.
    struct FakeApi {
        routes: Vec<(String, Option<(u16, String)>)>,
        failure: TransportFailure,
        requested: Vec<String>,
        /// The refresh's Unix time when it runs the reviewer scan.
        scan_at: Option<u64>,
        /// The registered repositories the scan is given.
        registered: Vec<String>,
    }

    impl FakeApi {
        fn new() -> Self {
            Self {
                routes: Vec::new(),
                failure: offline_failure(),
                requested: Vec::new(),
                scan_at: None,
                registered: Vec::new(),
            }
        }

        /// Runs the reviewer scan, as a refresh at `now_unix`.
        fn scanning(mut self, now_unix: u64) -> Self {
            self.scan_at = Some(now_unix);
            self
        }

        /// The scan is given these registered repositories.
        fn registering(mut self, registered: &[&str]) -> Self {
            self.registered = registered.iter().map(|name| name.to_string()).collect();
            self
        }

        /// Offline routes fail with `failure`.
        fn failing_with(mut self, failure: TransportFailure) -> Self {
            self.failure = failure;
            self
        }

        fn route(mut self, prefix: &str, status: u16, body: Value) -> Self {
            self.routes.push((
                format!("{API_BASE}{prefix}"),
                Some((status, body.to_string())),
            ));
            self
        }

        fn route_raw(mut self, prefix: &str, status: u16, body: &str) -> Self {
            self.routes.push((
                format!("{API_BASE}{prefix}"),
                Some((status, body.to_string())),
            ));
            self
        }

        fn offline(mut self, prefix: &str) -> Self {
            self.routes.push((format!("{API_BASE}{prefix}"), None));
            self
        }

        fn fetch(&mut self) -> FetchResult {
            self.fetch_excluding(&BTreeSet::new())
        }

        fn fetch_excluding(&mut self, hidden: &BTreeSet<String>) -> FetchResult {
            let routes = &self.routes;
            let failure = &self.failure;
            let requested = &mut self.requested;
            let scan = self.scan_at.map(|now_unix| ScanInput {
                now_unix,
                registered: &self.registered,
            });
            fetch_snapshot_with(scan, hidden, |url| {
                requested.push(url.to_string());
                let (_, reply) = routes
                    .iter()
                    .find(|(prefix, _)| url.starts_with(prefix.as_str()))
                    .unwrap_or_else(|| panic!("unscripted request: {url}"));
                scripted(reply.clone(), failure)
            })
        }
    }

    fn a_page(prs: Vec<Value>) -> Value {
        json!({ "values": prs, "pagelen": 50 })
    }

    fn a_pr(id: u64, updated_on: &str) -> Value {
        json!({
            "id": id,
            "title": format!("PR {id}"),
            "author": user("me", "{me}"),
            "participants": [],
            "reviewers": [],
            "updated_on": updated_on,
            "links": { "html": { "href": format!("https://bitbucket.org/x/y/pull-requests/{id}") } }
        })
    }

    fn two_workspace_api() -> FakeApi {
        FakeApi::new()
            .route(
                "/user/workspaces",
                200,
                json!({
                    "values": [
                        { "workspace": { "slug": "w1" } },
                        { "workspace": { "slug": "w2" } }
                    ]
                }),
            )
            .route("/user", 200, json!({ "uuid": "{me}", "account_id": "me" }))
            .route(
                "/workspaces/w1/pullrequests/",
                200,
                a_page(vec![a_pr(1, "2026-09-01T10:00:00+00:00")]),
            )
            .route(
                "/workspaces/w2/pullrequests/",
                200,
                a_page(vec![a_pr(2, "2026-09-02T10:00:00+00:00")]),
            )
    }

    #[test]
    fn pull_requests_are_listed_from_every_workspace_in_two_plus_w_requests() {
        let mut api = two_workspace_api();

        let (pull_requests, skipped_workspaces, identity) = match api.fetch() {
            FetchResult::Ok {
                pull_requests,
                skipped_workspaces,
                identity,
                ..
            } => (pull_requests, skipped_workspaces, identity),
            other => panic!("expected rows, got {other:?}"),
        };
        // Newest first, regardless of workspace.
        assert_eq!(
            pull_requests.iter().map(|r| r.id).collect::<Vec<_>>(),
            vec![2, 1]
        );
        assert!(skipped_workspaces.is_empty());
        // The actor identity is exactly what the account reply supplied.
        assert_eq!(identity.uuid.as_deref(), Some("{me}"));
        assert_eq!(identity.account_id.as_deref(), Some("me"));
        assert_eq!(identity.display_name.as_deref(), None);
        assert_eq!(api.requested.len(), 2 + 2, "2 + W requests");
        assert_eq!(api.requested[0], format!("{API_BASE}/user"));
        assert_eq!(api.requested[1], build_workspaces_url());
        assert!(api.requested[1].ends_with("?pagelen=100"));
        assert_eq!(api.requested[2], build_pull_requests_url("w1", "{me}"));
        assert_eq!(api.requested[3], build_pull_requests_url("w2", "{me}"));
    }

    #[test]
    fn every_request_goes_to_the_official_api_and_never_to_the_removed_endpoint() {
        let mut api = two_workspace_api();
        api.fetch();
        for url in &api.requested {
            assert!(url.starts_with("https://api.bitbucket.org/2.0/"), "{url}");
            assert!(
                !url.starts_with("https://api.bitbucket.org/2.0/pullrequests/"),
                "the removed cross-workspace endpoint: {url}"
            );
        }
    }

    // ------------------------------------------------- pull-request paging

    /// A scripted reply: `(status, body)`, or `None` for a transport error.
    type ScriptedReply = Option<(u16, String)>;

    /// A scripted BitBucket whose pull-request lists answer `per_page` rows a
    /// page, with a `next` link under `next_base` while rows remain. The link
    /// carries a stale `fields` the chain must replace. `broken` answers one
    /// workspace's one page with its own reply instead.
    struct PagedScript {
        workspaces: Vec<(String, usize)>,
        per_page: usize,
        next_base: String,
        broken: Option<(String, usize, ScriptedReply)>,
    }

    impl PagedScript {
        fn new(workspaces: &[(&str, usize)], per_page: usize) -> Self {
            Self {
                workspaces: workspaces
                    .iter()
                    .map(|(slug, open)| (slug.to_string(), *open))
                    .collect(),
                per_page,
                next_base: API_BASE.to_string(),
                broken: None,
            }
        }

        fn breaking(mut self, slug: &str, page: usize, reply: Option<(u16, String)>) -> Self {
            self.broken = Some((slug.to_string(), page, reply));
            self
        }

        fn linking_to(mut self, base: &str) -> Self {
            self.next_base = base.to_string();
            self
        }

        fn answer(&self, url: &str) -> Option<(u16, String)> {
            if url == format!("{API_BASE}/user") {
                return Some((200, json!({ "uuid": "{me}" }).to_string()));
            }
            if url.starts_with(&format!("{API_BASE}/user/workspaces")) {
                let values: Vec<Value> = self
                    .workspaces
                    .iter()
                    .map(|(slug, _)| json!({ "workspace": { "slug": slug } }))
                    .collect();
                return Some((200, json!({ "values": values }).to_string()));
            }
            let (index, (slug, open)) = self
                .workspaces
                .iter()
                .enumerate()
                .find(|(_, (slug, _))| {
                    url.starts_with(&format!("{API_BASE}/workspaces/{slug}/pullrequests/"))
                })
                .unwrap_or_else(|| panic!("unscripted request: {url}"));
            let page = page_of(url);
            if let Some((broken_slug, broken_page, reply)) = &self.broken {
                if broken_slug == slug && *broken_page == page {
                    return reply.clone();
                }
            }
            let first = (page - 1) * self.per_page;
            let last = (first + self.per_page).min(*open);
            let prs: Vec<Value> = (first..last)
                .map(|row| a_pr((index * 1000 + row) as u64, "2026-09-01T10:00:00+00:00"))
                .collect();
            let mut body = json!({ "values": prs, "pagelen": self.per_page });
            if last < *open {
                body["next"] = json!(format!(
                    "{}/workspaces/{slug}/pullrequests/%7Bme%7D?state=OPEN&sort=-updated_on\
                     &fields=%2Bvalues.participants&page={}&pagelen={}",
                    self.next_base,
                    page + 1,
                    self.per_page
                ));
            }
            Some((200, body.to_string()))
        }

        /// The refresh's result and every URL it requested, in order.
        fn fetch(&self) -> (FetchResult, Vec<String>) {
            let mut requested = Vec::new();
            let result = fetch_snapshot_with(None, &BTreeSet::new(), |url| {
                requested.push(url.to_string());
                scripted(self.answer(url), &offline_failure())
            });
            (result, requested)
        }
    }

    /// A request's `page`, 1 when it names none.
    fn page_of(url: &str) -> usize {
        url.split(['?', '&'])
            .find_map(|param| param.strip_prefix("page="))
            .map_or(1, |page| page.parse().expect("a page number"))
    }

    fn listed(result: &FetchResult) -> Vec<u64> {
        match result {
            FetchResult::Ok { pull_requests, .. } => {
                let mut ids: Vec<u64> = pull_requests.iter().map(|row| row.id).collect();
                ids.sort_unstable();
                ids
            }
            other => panic!("expected rows, got {other:?}"),
        }
    }

    /// The `(workspace, page)` of every pull-request request, in order.
    fn pages(requested: &[String]) -> Vec<(String, usize)> {
        requested
            .iter()
            .filter_map(|url| {
                let rest = url.strip_prefix(&format!("{API_BASE}/workspaces/"))?;
                let slug = rest.split('/').next()?.to_string();
                Some((slug, page_of(url)))
            })
            .collect()
    }

    fn ws_pages(slug: &str, numbers: &[usize]) -> Vec<(String, usize)> {
        numbers
            .iter()
            .map(|page| (slug.to_string(), *page))
            .collect()
    }

    #[test]
    fn a_list_paged_at_bitbuckets_default_is_followed_to_its_end() {
        let (result, requested) = PagedScript::new(&[("w1", 23)], 10).fetch();

        assert_eq!(listed(&result), (0..23).collect::<Vec<u64>>());
        assert_eq!(pages(&requested), ws_pages("w1", &[1, 2, 3]));
        assert_eq!(requested.len(), 5);
        for url in &requested[3..] {
            assert!(
                url.ends_with("&fields=%2Bvalues.participants%2C%2Bvalues.reviewers"),
                "the review fields are set again: {url}"
            );
            assert_eq!(url.matches("fields=").count(), 1, "{url}");
            assert!(url.contains("?state=OPEN&sort=-updated_on&page="), "{url}");
        }
    }

    #[test]
    fn a_workspace_stops_paging_at_fifty_rows() {
        let (result, requested) = PagedScript::new(&[("w1", 80)], 25).fetch();
        assert_eq!(listed(&result), (0..50).collect::<Vec<u64>>());
        assert_eq!(pages(&requested), ws_pages("w1", &[1, 2]));
    }

    #[test]
    fn a_workspace_lists_at_most_fifty_rows_whatever_its_pages_hold() {
        let (result, requested) = PagedScript::new(&[("w1", 80)], 30).fetch();
        assert_eq!(listed(&result), (0..50).collect::<Vec<u64>>());
        assert_eq!(pages(&requested), ws_pages("w1", &[1, 2]));
    }

    #[test]
    fn a_workspace_stops_paging_at_five_pages() {
        let (result, requested) = PagedScript::new(&[("w1", 100)], 5).fetch();
        assert_eq!(listed(&result), (0..25).collect::<Vec<u64>>());
        assert_eq!(pages(&requested), ws_pages("w1", &[1, 2, 3, 4, 5]));
    }

    #[test]
    fn a_first_page_holding_fifty_rows_is_the_only_page() {
        let (result, requested) = PagedScript::new(&[("w1", 80)], 50).fetch();
        assert_eq!(listed(&result).len(), 50);
        assert_eq!(pages(&requested), ws_pages("w1", &[1]));
    }

    #[test]
    fn every_first_page_comes_before_any_further_page() {
        let (result, requested) = PagedScript::new(&[("w1", 23), ("w2", 4)], 10).fetch();
        assert_eq!(listed(&result).len(), 23 + 4);
        assert_eq!(
            pages(&requested),
            [
                ws_pages("w1", &[1]),
                ws_pages("w2", &[1]),
                ws_pages("w1", &[2, 3])
            ]
            .concat()
        );
    }

    #[test]
    fn further_pages_stay_within_the_documented_request_count() {
        let six = ["w1", "w2", "w3", "w4", "w5", "w6"].map(|slug| (slug, 20));
        let (result, requested) = PagedScript::new(&six, 10).fetch();
        assert_eq!(requested.len(), PAGING_REQUEST_BOUND);
        assert_eq!(PAGING_REQUEST_BOUND, 9);
        assert_eq!(pages(&requested).last(), Some(&("w1".to_string(), 2)));
        assert_eq!(listed(&result).len(), 6 * 10 + 10);
    }

    #[test]
    fn first_pages_are_never_held_back_by_the_paging_bound() {
        let eight = ["w1", "w2", "w3", "w4", "w5", "w6", "w7", "w8"].map(|slug| (slug, 20));
        let (result, requested) = PagedScript::new(&eight, 10).fetch();
        assert_eq!(requested.len(), 2 + 8, "2 + W, and no further page");
        assert_eq!(listed(&result).len(), 8 * 10);
    }

    #[test]
    fn a_next_link_off_the_official_api_is_not_followed() {
        for base in [
            "https://evil.example/2.0",
            "https://api.bitbucket.org/2.0.example",
        ] {
            let (result, requested) = PagedScript::new(&[("w1", 23)], 10).linking_to(base).fetch();
            assert_eq!(listed(&result), (0..10).collect::<Vec<u64>>(), "{base}");
            assert_eq!(requested.len(), 3, "{base}");
        }
    }

    #[test]
    fn a_failed_further_page_keeps_the_rows_and_ends_only_its_workspace() {
        let failures = [
            None,
            Some((500, json!({ "type": "error" }).to_string())),
            Some((403, json!({ "type": "error" }).to_string())),
            Some((200, "<html>".to_string())),
        ];
        for reply in failures {
            let (result, requested) = PagedScript::new(&[("w1", 23), ("w2", 23)], 10)
                .breaking("w1", 2, reply.clone())
                .fetch();
            let rows = listed(&result);
            assert_eq!(rows.len(), 10 + 23, "{reply:?}");
            assert!(rows.contains(&1022), "w2 still pages: {reply:?}");
            assert_eq!(
                pages(&requested),
                [
                    ws_pages("w1", &[1]),
                    ws_pages("w2", &[1]),
                    ws_pages("w1", &[2]),
                    ws_pages("w2", &[2, 3])
                ]
                .concat(),
                "{reply:?}"
            );
        }
    }

    #[test]
    fn a_rate_limited_further_page_ends_all_paging() {
        let limited = Some((429, json!({ "type": "error" }).to_string()));
        let (result, requested) = PagedScript::new(&[("w1", 23), ("w2", 23)], 10)
            .breaking("w1", 2, limited)
            .fetch();
        assert_eq!(listed(&result).len(), 10 + 10);
        assert_eq!(
            pages(&requested),
            [
                ws_pages("w1", &[1]),
                ws_pages("w2", &[1]),
                ws_pages("w1", &[2])
            ]
            .concat()
        );
    }

    #[test]
    fn the_review_fields_replace_any_on_a_next_link() {
        let fields = "fields=%2Bvalues.participants%2C%2Bvalues.reviewers";
        assert_eq!(
            with_review_fields(&format!(
                "{API_BASE}/x?page=2&fields=values.id&pagelen=10#top"
            )),
            format!("{API_BASE}/x?page=2&pagelen=10&{fields}")
        );
        assert_eq!(
            with_review_fields(&format!("{API_BASE}/x")),
            format!("{API_BASE}/x?{fields}")
        );
        assert_eq!(
            with_review_fields(&format!("{API_BASE}/x?&page=3")),
            format!("{API_BASE}/x?page=3&{fields}")
        );
    }

    #[test]
    fn only_a_next_link_under_the_api_root_is_kept() {
        let next = |link: Value| official_next(&json!({ "values": [], "next": link }));
        assert_eq!(
            next(json!(format!("{API_BASE}/x?page=2"))),
            Some(format!("{API_BASE}/x?page=2"))
        );
        assert_eq!(next(json!("https://api.bitbucket.org/2.0.example/x")), None);
        assert_eq!(next(json!("https://api.bitbucket.org/2.0")), None);
        assert_eq!(next(json!(2)), None);
        assert_eq!(official_next(&json!({ "values": [] })), None);
    }

    #[test]
    fn an_inaccessible_workspace_is_skipped_and_named() {
        for status in [403, 404] {
            let mut api = FakeApi::new()
                .route(
                    "/user/workspaces",
                    200,
                    json!({
                        "values": [
                            { "workspace": { "slug": "w1" } },
                            { "workspace": { "slug": "w2" } }
                        ]
                    }),
                )
                .route("/user", 200, json!({ "uuid": "{me}" }))
                .route(
                    "/workspaces/w1/pullrequests/",
                    200,
                    a_page(vec![a_pr(1, "2026-09-01T10:00:00+00:00")]),
                )
                .route(
                    "/workspaces/w2/pullrequests/",
                    status,
                    json!({ "type": "error" }),
                );

            assert_eq!(
                api.fetch(),
                FetchResult::Ok {
                    review: ReviewScan::NotRun,
                    pull_requests: rows_of(
                        &a_page(vec![a_pr(1, "2026-09-01T10:00:00+00:00")]).to_string()
                    )
                    .unwrap(),
                    skipped_workspaces: vec!["w2".to_string()],
                    skipped_statuses: skipping(&[status]),
                    identity: identity_of_uuid("{me}"),
                },
                "status {status}"
            );
        }
    }

    /// The unauthenticated result a `status` reply to `template` leaves.
    fn unauthenticated(template: &'static str, status: u16) -> FetchResult {
        FetchResult::Unauthenticated(Some(RequestFailure::because(
            template,
            UnavailableReason::HttpStatus { status },
        )))
    }

    #[test]
    fn a_401_anywhere_is_unauthenticated() {
        let mut api = FakeApi::new().route("/user", 401, json!({}));
        assert_eq!(api.fetch(), unauthenticated("/2.0/user", 401));
        assert_eq!(api.requested.len(), 1, "the chain stops at the rejection");

        let mut api = two_workspace_api();
        api.routes.insert(
            0,
            (
                format!("{API_BASE}/workspaces/w2/pullrequests/"),
                Some((401, "{}".to_string())),
            ),
        );
        assert_eq!(
            api.fetch(),
            unauthenticated("/2.0/workspaces/{workspace}/pullrequests/{user}", 401)
        );
    }

    #[test]
    fn a_429_carries_its_hint_back() {
        let fetched = fetch_snapshot_with(None, &BTreeSet::new(), |url| {
            if url.ends_with("/user") {
                Ok(Reply::Read(json!({ "uuid": "{me}" }).to_string()))
            } else {
                Ok(Reply::Status {
                    status: 429,
                    verdict: classify(429, Some("30")),
                })
            }
        });
        assert_eq!(
            fetched,
            FetchResult::RateLimited {
                retry_after: Some(30),
                failure: RequestFailure::because(
                    "/2.0/user/workspaces",
                    UnavailableReason::RateLimited
                ),
            }
        );
    }

    /// Each failure names the request it stopped on, by template, and why:
    /// a transport failure with the error's own message, any other status
    /// with its code (`bitbucket-pull-requests`: *A server error carries its
    /// status*).
    #[test]
    fn transport_errors_and_other_statuses_are_transient() {
        let mut api = FakeApi::new().offline("/user");
        assert_eq!(
            api.fetch(),
            FetchResult::Transient(RequestFailure::transport("/2.0/user", offline_failure()))
        );

        let mut api = FakeApi::new().route("/user", 500, json!({}));
        assert_eq!(
            api.fetch(),
            FetchResult::Transient(RequestFailure::because(
                "/2.0/user",
                UnavailableReason::HttpStatus { status: 500 }
            ))
        );

        // A 404 on the account itself skips nothing — it fails the refresh.
        let mut api = FakeApi::new().route("/user", 404, json!({}));
        assert_eq!(
            api.fetch(),
            FetchResult::Transient(RequestFailure::because(
                "/2.0/user",
                UnavailableReason::HttpStatus { status: 404 }
            ))
        );

        let mut api = two_workspace_api();
        api.routes
            .insert(0, (format!("{API_BASE}/workspaces/w1/pullrequests/"), None));
        assert_eq!(
            api.fetch(),
            FetchResult::Transient(RequestFailure::transport(
                "/2.0/workspaces/{workspace}/pullrequests/{user}",
                offline_failure()
            ))
        );

        let mut api = FakeApi::new()
            .route("/user/workspaces", 502, json!({}))
            .route("/user", 200, json!({ "uuid": "{me}" }));
        assert_eq!(
            api.fetch(),
            FetchResult::Transient(RequestFailure::because(
                "/2.0/user/workspaces",
                UnavailableReason::HttpStatus { status: 502 }
            ))
        );
    }

    /// Each request kind is named by its own template, with no value of the
    /// request in it (`bitbucket-pull-requests`: *Failures Are Reported on
    /// Standard Error*).
    #[test]
    fn each_request_is_named_by_its_template() {
        assert_eq!(Request::User.template(), "/2.0/user");
        assert_eq!(Request::Workspaces.template(), "/2.0/user/workspaces");
        assert_eq!(
            Request::PullRequests.template(),
            "/2.0/workspaces/{workspace}/pullrequests/{user}"
        );
    }

    #[test]
    fn a_forbidden_account_resource_is_a_credential_problem() {
        // The token exists but lacks the account read scope: Settings, not
        // patience, fixes this, so it must not read as an outage.
        let mut api = FakeApi::new().route("/user", 403, json!({}));
        assert_eq!(api.fetch(), unauthenticated("/2.0/user", 403));

        let mut api = FakeApi::new()
            .route("/user/workspaces", 403, json!({}))
            .route("/user", 200, json!({ "uuid": "{me}" }));
        assert_eq!(api.fetch(), unauthenticated("/2.0/user/workspaces", 403));
    }

    #[test]
    fn the_workspace_listing_follows_next_until_it_ends() {
        let page2 = format!("{API_BASE}/user/workspaces?page=2&pagelen=100");
        let mut api = FakeApi::new()
            .route(
                "/user/workspaces?page=2",
                200,
                json!({ "values": [{ "workspace": { "slug": "w2" } }] }),
            )
            .route(
                "/user/workspaces?pagelen",
                200,
                json!({ "values": [{ "workspace": { "slug": "w1" } }], "next": page2 }),
            )
            .route("/user", 200, json!({ "uuid": "{me}" }))
            .route(
                "/workspaces/w1/pullrequests/",
                200,
                a_page(vec![a_pr(1, "2026-09-01T10:00:00+00:00")]),
            )
            .route(
                "/workspaces/w2/pullrequests/",
                200,
                a_page(vec![a_pr(2, "2026-09-02T10:00:00+00:00")]),
            );

        let rows = match api.fetch() {
            FetchResult::Ok { pull_requests, .. } => pull_requests,
            other => panic!("expected rows, got {other:?}"),
        };
        assert_eq!(rows.iter().map(|r| r.id).collect::<Vec<_>>(), vec![2, 1]);
        // 1 (account) + 2 (workspace pages) + 2 (workspaces).
        assert_eq!(api.requested.len(), 5);
        assert_eq!(api.requested[1], build_workspaces_url());
        assert_eq!(api.requested[2], page2);
    }

    #[test]
    fn the_workspace_listing_stops_at_the_page_bound() {
        // Every page points at itself: without the bound this would never end.
        let looping = build_workspaces_url();
        let mut api = FakeApi::new()
            .route(
                "/user/workspaces?pagelen",
                200,
                json!({ "values": [{ "workspace": { "slug": "w1" } }], "next": looping }),
            )
            .route("/user", 200, json!({ "uuid": "{me}" }))
            .route("/workspaces/w1/pullrequests/", 200, a_page(vec![]));
        assert!(matches!(api.fetch(), FetchResult::Ok { .. }));
        let pages = api
            .requested
            .iter()
            .filter(|u| u.contains("/user/workspaces"))
            .count();
        assert_eq!(pages, MAX_WORKSPACE_PAGES);
    }

    #[test]
    fn an_unparseable_body_is_unavailable() {
        let unexpected = |template| {
            FetchResult::Unavailable(RequestFailure::because(
                template,
                UnavailableReason::UnexpectedResponse,
            ))
        };
        let mut api = FakeApi::new().route_raw("/user", 200, "<html>maintenance</html>");
        assert_eq!(api.fetch(), unexpected("/2.0/user"));

        // A well-formed account with nothing to identify it by.
        let mut api = FakeApi::new().route("/user", 200, json!({ "display_name": "Ada" }));
        assert_eq!(api.fetch(), unexpected("/2.0/user"));

        let mut api = FakeApi::new()
            .route("/user/workspaces", 200, json!({ "unexpected": true }))
            .route("/user", 200, json!({ "uuid": "{me}" }));
        assert_eq!(api.fetch(), unexpected("/2.0/user/workspaces"));

        let mut api = two_workspace_api();
        api.routes.insert(
            0,
            (
                format!("{API_BASE}/workspaces/w2/pullrequests/"),
                Some((200, "not json".to_string())),
            ),
        );
        assert_eq!(
            api.fetch(),
            unexpected("/2.0/workspaces/{workspace}/pullrequests/{user}")
        );
    }

    #[test]
    fn a_read_verdict_without_a_body_is_unavailable() {
        assert_eq!(
            body_of(
                Ok(Reply::Status {
                    status: 200,
                    verdict: Verdict::Read,
                }),
                Request::User
            ),
            Err(Box::new(FetchResult::Unavailable(RequestFailure::because(
                "/2.0/user",
                UnavailableReason::UnexpectedResponse
            ))))
        );
    }

    /// A 2xx whose body the transport cut short is unavailable, as it always
    /// was, and says how the transport failed.
    #[test]
    fn a_body_that_could_not_be_read_is_unavailable_with_its_transport_failure() {
        let failure = transport(UnavailableReason::Timeout, "timeout: global");
        assert_eq!(
            body_of(Ok(Reply::Unread(failure.clone())), Request::Workspaces),
            Err(Box::new(FetchResult::Unavailable(
                RequestFailure::transport("/2.0/user/workspaces", failure)
            )))
        );
        assert_eq!(
            body_of(Ok(Reply::Read("{}".to_string())), Request::Workspaces),
            Ok("{}".to_string())
        );
    }

    #[test]
    fn an_account_in_no_workspace_lists_nothing() {
        let mut api = FakeApi::new()
            .route("/user/workspaces", 200, json!({ "values": [] }))
            .route("/user", 200, json!({ "uuid": "{me}" }));
        assert_eq!(
            api.fetch(),
            FetchResult::Ok {
                review: ReviewScan::NotRun,
                pull_requests: Vec::new(),
                skipped_workspaces: Vec::new(),
                skipped_statuses: SkippedStatuses::default(),
                identity: identity_of_uuid("{me}"),
            }
        );
        assert_eq!(api.requested.len(), 2);
    }

    // ------------------------------------------------------------ the loop's pure parts

    #[test]
    fn degrade_to_stale_keeps_the_rows_and_flags_them() {
        let ok = ok_state(vec![row(1, 100), row(2, 50)]);
        let staled = degrade_to_stale(&ok, UnavailableReason::Timeout);
        assert_eq!(staled.status, PullRequestsStatus::Ok);
        assert!(staled.stale);
        assert_eq!(staled.pull_requests, ok.pull_requests);
        assert_eq!(
            staled.fetched_at_unix, ok.fetched_at_unix,
            "rows keep their fetch time"
        );
        assert_eq!(staled.skipped_workspaces, ok.skipped_workspaces);
        assert_eq!(staled.reason, Some(UnavailableReason::Timeout));
    }

    #[test]
    fn degrade_to_stale_without_previous_rows_is_unavailable() {
        for prev in [
            ok_state(Vec::new()),
            BitbucketPullRequestsState::disabled(),
            BitbucketPullRequestsState::status_only(PullRequestsStatus::Unauthenticated),
        ] {
            let next = degrade_to_stale(&prev, UnavailableReason::Dns);
            assert_eq!(next.status, PullRequestsStatus::Unavailable, "{prev:?}");
            assert!(!next.stale);
            assert!(next.pull_requests.is_empty());
            assert_eq!(next.reason, Some(UnavailableReason::Dns));
        }
    }

    #[test]
    fn next_state_maps_each_outcome() {
        let prev = ok_state(vec![row(1, 100)]);

        let ok = next_state(
            &prev,
            FetchResult::Ok {
                review: ReviewScan::NotRun,
                pull_requests: vec![row(2, 200)],
                skipped_workspaces: vec!["w9".to_string()],
                skipped_statuses: SkippedStatuses::default(),
                identity: BitbucketActorIdentity::default(),
            },
            5_000,
        );
        assert_eq!(
            ok,
            BitbucketPullRequestsState {
                review_requested: Vec::new(),
                status: PullRequestsStatus::Ok,
                stale: false,
                fetched_at_unix: Some(5_000),
                pull_requests: vec![row(2, 200)],
                skipped_workspaces: vec!["w9".to_string()],
                reason: None,
            }
        );

        // A rejected credential drops the rows: they belonged to it.
        assert_eq!(
            next_state(&prev, unauthenticated("/2.0/user", 401), 5_000),
            BitbucketPullRequestsState::status_only(PullRequestsStatus::Unauthenticated)
        );
        assert_eq!(
            next_state(
                &prev,
                FetchResult::Unavailable(
                    Request::User.failed(UnavailableReason::UnexpectedResponse)
                ),
                5_000
            ),
            BitbucketPullRequestsState::unavailable(UnavailableReason::UnexpectedResponse)
        );
        for (failure, reason) in [
            (timed_out(), UnavailableReason::Timeout),
            (
                FetchResult::RateLimited {
                    retry_after: None,
                    failure: Request::Workspaces.failed(UnavailableReason::RateLimited),
                },
                UnavailableReason::RateLimited,
            ),
        ] {
            let next = next_state(&prev, failure, 5_000);
            assert!(next.stale);
            assert_eq!(next.pull_requests, prev.pull_requests);
            assert_eq!(next.reason, Some(reason));
        }
    }

    // ------------------------------- `bitbucket-pull-requests`: *Unavailable
    // and Stale Snapshots Carry a Reason*

    /// *An untrusted certificate is named*.
    #[test]
    fn an_untrusted_certificate_is_named() {
        let mut api = FakeApi::new()
            .offline("/user")
            .failing_with(untrusted_certificate());
        let next = next_state(&BitbucketPullRequestsState::disabled(), api.fetch(), NOW);
        assert_eq!(
            next,
            BitbucketPullRequestsState::unavailable(UnavailableReason::CertificateUntrusted)
        );
    }

    /// *A server error carries its status*.
    #[test]
    fn a_server_error_carries_its_status() {
        let mut api = FakeApi::new().route("/user", 503, json!({}));
        let next = next_state(&BitbucketPullRequestsState::disabled(), api.fetch(), NOW);
        assert_eq!(next.status, PullRequestsStatus::Unavailable);
        assert_eq!(
            next.reason,
            Some(UnavailableReason::HttpStatus { status: 503 })
        );
    }

    /// *A stale snapshot keeps its rows and gains a reason*.
    #[test]
    fn a_stale_snapshot_keeps_its_rows_and_gains_a_reason() {
        let prev = ok_state(vec![row(1, 100), row(2, 50)]);
        let next = next_state(&prev, timed_out(), NOW);
        assert_eq!(
            next,
            BitbucketPullRequestsState {
                stale: true,
                reason: Some(UnavailableReason::Timeout),
                ..prev
            }
        );
    }

    /// *A changed reason is announced*.
    #[test]
    fn a_changed_reason_is_announced() {
        let watcher = watcher();
        let mut events = watcher.subscribe();
        let handle = BitbucketPullRequestsHandle::new();
        handle.set(BitbucketPullRequestsState::unavailable(
            UnavailableReason::Dns,
        ));
        let result = FakeApi::new()
            .offline("/user")
            .failing_with(untrusted_certificate())
            .fetch();
        assert!(adopt_refresh(
            &handle,
            &watcher,
            Some(result),
            None,
            None,
            NOW
        ));
        assert_eq!(
            handle.get().reason,
            Some(UnavailableReason::CertificateUntrusted)
        );
        assert!(matches!(
            events.try_recv(),
            Ok(CacheEvent::BitbucketPullRequestsUpdated)
        ));
        // The same reason again changes nothing and announces nothing.
        let again = FakeApi::new()
            .offline("/user")
            .failing_with(untrusted_certificate())
            .fetch();
        assert!(!adopt_refresh(
            &handle,
            &watcher,
            Some(again),
            None,
            None,
            NOW + 120
        ));
        assert!(events.try_recv().is_err());
    }

    /// *Recovery clears the reason*.
    #[test]
    fn recovery_clears_the_reason() {
        let prev = BitbucketPullRequestsState::unavailable(UnavailableReason::Connect);
        let next = next_state(
            &prev,
            FetchResult::Ok {
                review: ReviewScan::NotRun,
                pull_requests: vec![row(1, 100)],
                skipped_workspaces: Vec::new(),
                skipped_statuses: SkippedStatuses::default(),
                identity: BitbucketActorIdentity::default(),
            },
            NOW,
        );
        assert_eq!(next.status, PullRequestsStatus::Ok);
        assert_eq!(next.reason, None);
        assert_eq!(
            next_state(&prev, unauthenticated("/2.0/user", 401), NOW).reason,
            None,
            "nor does an unauthenticated snapshot carry one"
        );
    }

    // ---------------------------------- `bitbucket-pull-requests`: *Failures
    // Are Reported on Standard Error*

    /// Every line `results`, adopted in order, write.
    fn lines_of(results: &[FetchResult]) -> Vec<String> {
        let mut log = FailureLog::default();
        let mut lines = Vec::new();
        for result in results {
            log.observe(result, |line| lines.push(line.to_string()));
        }
        lines
    }

    fn untrusted_user() -> FetchResult {
        FetchResult::Transient(RequestFailure::transport(
            "/2.0/user",
            untrusted_certificate(),
        ))
    }

    fn fetched() -> FetchResult {
        FetchResult::Ok {
            review: ReviewScan::NotRun,
            pull_requests: vec![row(1, 100)],
            skipped_workspaces: Vec::new(),
            skipped_statuses: SkippedStatuses::default(),
            identity: BitbucketActorIdentity::default(),
        }
    }

    /// *The first failure is reported once*.
    #[test]
    fn the_first_failure_is_reported_once() {
        assert_eq!(
            lines_of(&[untrusted_user(), untrusted_user(), untrusted_user()]),
            [
                "specforge: bitbucket: GET /2.0/user failed: certificate not trusted \
              (invalid peer certificate: UnknownIssuer)"
            ]
        );
    }

    /// *Recovery is reported* — once, and only after a failure.
    #[test]
    fn recovery_is_reported() {
        assert_eq!(
            lines_of(&[untrusted_user(), fetched(), fetched()]),
            [
                "specforge: bitbucket: GET /2.0/user failed: certificate not trusted \
                 (invalid peer certificate: UnknownIssuer)",
                "specforge: bitbucket: recovered",
            ]
        );
        assert!(lines_of(&[fetched(), fetched()]).is_empty());
        assert!(lines_of(&[FetchResult::Unauthenticated(None), fetched()]).is_empty());
    }

    /// A new reason is a new line, whatever request it failed on; the same
    /// reason on another request is not.
    #[test]
    fn a_changed_reason_writes_a_new_line() {
        let dns = FetchResult::Transient(RequestFailure::transport(
            "/2.0/user",
            transport(
                UnavailableReason::Dns,
                "failed to lookup address information: Temporary failure in name resolution",
            ),
        ));
        let lines = lines_of(&[dns, untrusted_user(), timed_out()]);
        assert_eq!(lines.len(), 3, "{lines:?}");
        assert!(lines[0].ends_with("failed: host name did not resolve (failed to lookup address information: Temporary failure in name resolution)"));
        assert!(lines[1].contains("certificate not trusted"));
        assert!(lines[2].ends_with("failed: timeout (timeout: global)"));

        let elsewhere = FetchResult::Transient(RequestFailure::transport(
            "/2.0/user/workspaces",
            untrusted_certificate(),
        ));
        assert_eq!(lines_of(&[untrusted_user(), elsewhere]).len(), 1);
    }

    /// *A missing credential is silent*: a refresh with no credential writes
    /// nothing and has no reason, so the failure after it is reported anew.
    #[test]
    fn a_missing_credential_ends_a_failure_silently() {
        assert!(lines_of(&[FetchResult::Unauthenticated(None)]).is_empty());
        let lines = lines_of(&[
            untrusted_user(),
            FetchResult::Unauthenticated(None),
            untrusted_user(),
        ]);
        assert_eq!(lines.len(), 2, "{lines:?}");
        assert_eq!(lines[0], lines[1]);
    }

    /// *A rejected credential is reported*, *A blocked account request is
    /// reported*: the reply that left a refresh unauthenticated writes its
    /// line once, a different status writes another, and a success after it
    /// is a recovery. The snapshot still carries no reason.
    #[test]
    fn an_unauthenticated_reply_is_reported_like_a_failure() {
        let rejected = || unauthenticated("/2.0/user", 401);
        assert_eq!(
            lines_of(&[
                rejected(),
                rejected(),
                rejected(),
                unauthenticated("/2.0/user/workspaces", 403),
                fetched(),
            ]),
            [
                "specforge: bitbucket: GET /2.0/user failed: HTTP 401",
                "specforge: bitbucket: GET /2.0/user/workspaces failed: HTTP 403",
                "specforge: bitbucket: recovered",
            ]
        );
        let state = next_state(&BitbucketPullRequestsState::disabled(), rejected(), NOW);
        assert_eq!(state.status, PullRequestsStatus::Unauthenticated);
        assert_eq!(state.reason, None);
    }

    /// The statuses noted for workspaces whose listings answered `statuses`.
    fn skipping(statuses: &[u16]) -> SkippedStatuses {
        let mut noted = SkippedStatuses::default();
        for status in statuses {
            noted.note(*status);
        }
        noted
    }

    /// A successful refresh that skipped workspaces answering `statuses`.
    fn fetched_skipping(statuses: &[u16]) -> FetchResult {
        FetchResult::Ok {
            review: ReviewScan::NotRun,
            pull_requests: vec![row(1, 100)],
            skipped_workspaces: statuses.iter().map(|_| "acme".to_string()).collect(),
            skipped_statuses: skipping(statuses),
            identity: BitbucketActorIdentity::default(),
        }
    }

    /// *A skipped workspace is reported once*: one line per status when the
    /// statuses change, none while they stay or go, and an outage in between
    /// repeats nothing. No line names the workspace.
    #[test]
    fn a_skipped_workspace_is_reported_once() {
        const SKIPPED_403: &str = "specforge: bitbucket: GET \
            /2.0/workspaces/{workspace}/pullrequests/{user} answered HTTP 403: workspace skipped";
        const SKIPPED_404: &str = "specforge: bitbucket: GET \
            /2.0/workspaces/{workspace}/pullrequests/{user} answered HTTP 404: workspace skipped";
        let lines = lines_of(&[
            fetched_skipping(&[403]),
            fetched_skipping(&[403]),
            fetched_skipping(&[403]),
        ]);
        assert_eq!(lines, [SKIPPED_403]);
        assert!(!lines[0].contains("acme"));

        assert_eq!(
            lines_of(&[
                fetched_skipping(&[403]),
                fetched_skipping(&[403, 404]),
                fetched(),
                fetched(),
                fetched_skipping(&[404]),
            ]),
            [SKIPPED_403, SKIPPED_403, SKIPPED_404, SKIPPED_404]
        );
        assert_eq!(
            lines_of(&[
                fetched_skipping(&[403]),
                timed_out(),
                fetched_skipping(&[403])
            ]),
            [
                SKIPPED_403,
                "specforge: bitbucket: GET /2.0/user failed: timeout (timeout: global)",
                "specforge: bitbucket: recovered",
            ]
        );
    }

    /// The statuses a refresh's skips answered are each noted once and read
    /// back ascending, whatever order the workspaces answered in.
    #[test]
    fn skipped_statuses_are_distinct_and_ascending() {
        assert_eq!(skipping(&[]).statuses().count(), 0);
        assert_eq!(skipping(&[403]).statuses().collect::<Vec<_>>(), [403]);
        assert_eq!(skipping(&[404]).statuses().collect::<Vec<_>>(), [404]);

        let slugs = ["w1", "w2", "w3"];
        let mut api = FakeApi::new()
            .route(
                "/user/workspaces",
                200,
                json!({ "values": slugs.map(|slug| json!({ "workspace": { "slug": slug } })) }),
            )
            .route("/user", 200, json!({ "uuid": "{me}" }))
            .route("/workspaces/w1/pullrequests/", 404, json!({}))
            .route("/workspaces/w2/pullrequests/", 403, json!({}))
            .route("/workspaces/w3/pullrequests/", 404, json!({}));
        let FetchResult::Ok {
            skipped_workspaces,
            skipped_statuses,
            ..
        } = api.fetch()
        else {
            panic!("the refresh succeeds");
        };
        assert_eq!(skipped_workspaces, slugs);
        assert_eq!(skipped_statuses.statuses().collect::<Vec<_>>(), [403, 404]);
    }

    /// *A line carries no identifiers or secrets* — the listing of workspace
    /// `acme` answers 500 with a body, under a credential: the line names the
    /// template and the status, and nothing of the workspace, the account,
    /// the credential or the reply.
    #[test]
    fn a_line_carries_no_identifiers_or_secrets() {
        let (username, token) = ("ada-lovelace", "ATBB-secret-token");
        let mut api = FakeApi::new()
            .route(
                "/user/workspaces",
                200,
                json!({ "values": [{ "workspace": { "slug": "acme" } }] }),
            )
            .route(
                "/user",
                200,
                json!({ "uuid": "{me-uuid}", "account_id": "me-account" }),
            )
            .route_raw(
                "/workspaces/acme/pullrequests/",
                500,
                "Internal error for ada-lovelace in acme",
            );
        let result = api.fetch();
        assert_eq!(
            result,
            FetchResult::Transient(RequestFailure::because(
                "/2.0/workspaces/{workspace}/pullrequests/{user}",
                UnavailableReason::HttpStatus { status: 500 }
            ))
        );
        let lines = lines_of(&[result]);
        assert_eq!(
            lines,
            [
                "specforge: bitbucket: GET /2.0/workspaces/{workspace}/pullrequests/{user} \
              failed: HTTP 500"
            ]
        );
        for secret in [
            "acme",
            "me-uuid",
            "me-account",
            username,
            token,
            "Internal error",
            "?",
        ] {
            assert!(!lines[0].contains(secret), "{secret} in {}", lines[0]);
        }
    }

    /// `send`'s reading of what came back: a 2xx's body, any other status
    /// and its verdict, a body the transport cut short, or no reply at all.
    #[test]
    fn a_reply_is_read_into_what_the_recipe_needs() {
        use crate::usage_http::test_response;

        assert_eq!(
            read_reply(Ok(test_response(200, &[], "{\"uuid\":\"{me}\"}"))),
            Ok(Reply::Read("{\"uuid\":\"{me}\"}".to_string()))
        );
        assert_eq!(
            read_reply(Ok(test_response(429, &[("Retry-After", "30")], "slow"))),
            Ok(Reply::Status {
                status: 429,
                verdict: Verdict::RateLimited {
                    retry_after: Some(30)
                },
            })
        );
        assert_eq!(
            read_reply(Ok(test_response(503, &[], "down"))),
            Ok(Reply::Status {
                status: 503,
                verdict: Verdict::Transient,
            })
        );
        assert_eq!(
            read_reply(Err(ureq::Error::HostNotFound)),
            Err(transport(UnavailableReason::Dns, "host not found"))
        );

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
        assert_eq!(
            read_reply(Ok(cut_short)),
            Ok(Reply::Unread(transport(
                UnavailableReason::Timeout,
                "timed out"
            )))
        );
    }

    /// Waits for one connection on `listener`, which is non-blocking, so a
    /// client that never connects fails the test instead of hanging it.
    fn accept_within(listener: &std::net::TcpListener) -> std::net::TcpStream {
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            match listener.accept() {
                Ok((stream, _)) => {
                    stream.set_nonblocking(false).unwrap();
                    return stream;
                }
                Err(error)
                    if error.kind() == std::io::ErrorKind::WouldBlock
                        && Instant::now() < deadline =>
                {
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(error) => panic!("no connection arrived: {error}"),
            }
        }
    }

    /// A loopback stand-in for api.bitbucket.org over TLS, presenting
    /// `identity` to `connections` connections in turn, one request each, and
    /// answering as BitBucket does for an account in the one workspace `acme`
    /// with one open pull request, #7. Hands back each connection's request
    /// line, or `None` where the client refused the handshake.
    fn serve_bitbucket(
        identity: crate::trust_roots::fixtures::Identity,
        connections: usize,
    ) -> (u16, std::thread::JoinHandle<Vec<Option<String>>>) {
        use std::io::{Read, Write};

        let config = Arc::new(
            rustls::ServerConfig::builder_with_provider(Arc::new(
                rustls::crypto::ring::default_provider(),
            ))
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(identity.chain, identity.key)
            .unwrap(),
        );
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            (0..connections)
                .map(|_| {
                    let stream = accept_within(&listener);
                    stream
                        .set_read_timeout(Some(Duration::from_secs(20)))
                        .unwrap();
                    let connection = rustls::ServerConnection::new(config.clone()).unwrap();
                    let mut tls = rustls::StreamOwned::new(connection, stream);
                    let mut head = Vec::new();
                    let mut buf = [0u8; 4096];
                    while !head.windows(4).any(|end| end == b"\r\n\r\n") {
                        match tls.read(&mut buf) {
                            Ok(0) | Err(_) => return None,
                            Ok(read) => head.extend_from_slice(&buf[..read]),
                        }
                    }
                    let line = String::from_utf8(head)
                        .unwrap()
                        .lines()
                        .next()
                        .unwrap()
                        .to_string();
                    let path = line.split(' ').nth(1).unwrap_or_default();
                    let body = if path == "/2.0/user" {
                        json!({ "uuid": "{me}" })
                    } else if path.starts_with("/2.0/user/workspaces") {
                        json!({ "values": [{ "workspace": { "slug": "acme" } }] })
                    } else {
                        a_page(vec![a_pr(7, "2026-09-01T10:00:00+00:00")])
                    }
                    .to_string();
                    let reply = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\
                         Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    tls.write_all(reply.as_bytes()).unwrap();
                    tls.conn.send_close_notify();
                    let _ = tls.flush();
                    Some(line)
                })
                .collect()
        });
        (port, server)
    }

    /// Task 5.3's smoke, automated, since this session cannot route
    /// api.bitbucket.org to a local server without root or a hosts-file edit:
    /// the poller's request chain, read by `read_reply` over the poller's own
    /// transport, against a loopback stand-in. Behind a chain to a root this
    /// process does not trust, three refreshes leave the snapshot unavailable
    /// with `certificateUntrusted` and write one line, and no request is sent
    /// over the chain. Once the stand-in presents a chain to the root the
    /// trust store holds, as `SSL_CERT_FILE` would add it, the next refresh
    /// lists the row, clears the reason and writes that BitBucket recovered.
    #[test]
    fn a_poller_behind_an_untrusted_root_says_so_once_and_recovers() {
        use crate::trust_roots::fixtures::{certificate, localhost, roots_with, self_signed, CA};

        let agent = usage_http::following_agent_trusting(roots_with(vec![certificate(CA)]));
        let refresh_on = |port: u16| {
            fetch_snapshot_with(None, &BTreeSet::new(), |url| {
                let local = url.replacen(API_BASE, &format!("https://127.0.0.1:{port}/2.0"), 1);
                read_reply(
                    agent
                        .get(&local)
                        .header("Accept", "application/json")
                        .call(),
                )
            })
        };
        let mut log = FailureLog::default();
        let mut lines = Vec::new();
        let mut state = BitbucketPullRequestsState::disabled();

        let (port, server) = serve_bitbucket(self_signed(), 3);
        for _ in 0..3 {
            let result = refresh_on(port);
            log.observe(&result, |line| lines.push(line.to_string()));
            state = next_state(&state, result, NOW);
        }
        assert_eq!(
            server.join().unwrap(),
            [None, None, None],
            "no request is sent over an untrusted chain"
        );
        assert_eq!(
            state,
            BitbucketPullRequestsState::unavailable(UnavailableReason::CertificateUntrusted)
        );
        assert_eq!(
            lines,
            [
                "specforge: bitbucket: GET /2.0/user failed: certificate not trusted \
              (invalid peer certificate: UnknownIssuer)"
            ]
        );

        let (port, server) = serve_bitbucket(localhost(), 3);
        let result = refresh_on(port);
        log.observe(&result, |line| lines.push(line.to_string()));
        state = next_state(&state, result, NOW);
        let requests = server.join().unwrap();
        assert_eq!(requests[0].as_deref(), Some("GET /2.0/user HTTP/1.1"));
        assert!(requests[1]
            .as_deref()
            .is_some_and(|line| line.starts_with("GET /2.0/user/workspaces?")));
        assert!(requests[2]
            .as_deref()
            .is_some_and(|line| line.starts_with("GET /2.0/workspaces/acme/pullrequests/")));
        assert_eq!(state.status, PullRequestsStatus::Ok);
        assert_eq!(state.reason, None);
        assert_eq!(
            state
                .pull_requests
                .iter()
                .map(|row| row.id)
                .collect::<Vec<_>>(),
            [7]
        );
        assert_eq!(lines.len(), 2, "{lines:?}");
        assert_eq!(lines[1], "specforge: bitbucket: recovered");
    }

    #[test]
    fn a_new_fetch_time_alone_is_not_news() {
        let prev = ok_state(vec![row(1, 100)]);
        let refetched = BitbucketPullRequestsState {
            fetched_at_unix: Some(9_999),
            ..prev.clone()
        };
        assert!(
            !is_news(&prev, &refetched),
            "a refresh that changes nothing is silent"
        );

        // Each field that is news, on its own.
        let changed_rows = BitbucketPullRequestsState {
            pull_requests: vec![row(1, 101)],
            ..prev.clone()
        };
        let changed_stale = BitbucketPullRequestsState {
            stale: true,
            ..prev.clone()
        };
        let changed_status = BitbucketPullRequestsState {
            status: PullRequestsStatus::Unavailable,
            ..prev.clone()
        };
        let changed_skips = BitbucketPullRequestsState {
            skipped_workspaces: Vec::new(),
            ..prev.clone()
        };
        let changed_reason = BitbucketPullRequestsState {
            reason: Some(UnavailableReason::Timeout),
            ..prev.clone()
        };
        for next in [
            changed_rows,
            changed_stale,
            changed_status,
            changed_skips,
            changed_reason,
        ] {
            assert!(is_news(&prev, &next), "{next:?}");
        }
        // One reason for another is news too.
        let dns = BitbucketPullRequestsState::unavailable(UnavailableReason::Dns);
        let untrusted =
            BitbucketPullRequestsState::unavailable(UnavailableReason::CertificateUntrusted);
        assert!(is_news(&dns, &untrusted));
        assert!(!is_news(&dns, &dns.clone()));
    }

    // ------------------------------------------- the credential and identity context

    /// A resolved legacy credential's private context, by username and token.
    fn legacy_context(username: &str, token: &str) -> ResolvedCredentialContext {
        BitbucketCredential::new(
            username.to_string(),
            token.to_string(),
            CredentialSource::Legacy,
        )
        .context()
        .clone()
    }

    /// One actor identity, by its `uuid` and display name.
    fn identity_of(uuid: &str, display: &str) -> BitbucketActorIdentity {
        BitbucketActorIdentity {
            uuid: Some(uuid.to_string()),
            account_id: Some(format!("{uuid}-account")),
            display_name: Some(display.to_string()),
        }
    }

    /// The snapshot rows of an `Ok` result as `row(1, ..)` etc., with that
    /// result's identity.
    fn fetch_ok(
        rows: Vec<PullRequestSummary>,
        identity: BitbucketActorIdentity,
    ) -> Option<FetchResult> {
        Some(FetchResult::Ok {
            review: ReviewScan::NotRun,
            pull_requests: rows,
            skipped_workspaces: Vec::new(),
            skipped_statuses: SkippedStatuses::default(),
            identity,
        })
    }

    fn watcher() -> WatcherManager {
        WatcherManager::new(Duration::from_millis(50))
    }

    #[test]
    fn a_fetch_stamps_the_credential_and_identity_it_read_with() {
        let handle = BitbucketPullRequestsHandle::new();
        let watcher = watcher();
        let identity = identity_of("{u-1}", "Ada");
        adopt_refresh(
            &handle,
            &watcher,
            fetch_ok(vec![row(1, 100)], identity.clone()),
            Some(legacy_context("ada", "tok-a")),
            Some(identity.clone()),
            NOW,
        );
        let state = handle.get();
        assert_eq!(state.status, PullRequestsStatus::Ok);
        assert_eq!(
            handle.credential_context(),
            Some(legacy_context("ada", "tok-a"))
        );
        assert_eq!(handle.identity(), Some(identity.clone()));
        // An identical refresh changes no private context.
        adopt_refresh(
            &handle,
            &watcher,
            fetch_ok(vec![row(1, 100)], identity.clone()),
            Some(legacy_context("ada", "tok-a")),
            Some(identity.clone()),
            NOW + 120,
        );
        assert_eq!(handle.identity(), Some(identity));
    }

    #[test]
    fn a_stale_snapshot_never_takes_a_new_credential_s_context() {
        // An old-fingerprint snapshot cannot be stamped by a later refresh
        // that failed: its rows keep what they were actually read with.
        let handle = BitbucketPullRequestsHandle::new();
        let watcher = watcher();
        adopt_refresh(
            &handle,
            &watcher,
            fetch_ok(vec![row(1, 100)], identity_of("{u-1}", "Ada")),
            Some(legacy_context("ada", "tok-a")),
            Some(identity_of("{u-1}", "Ada")),
            NOW,
        );
        adopt_refresh(
            &handle,
            &watcher,
            Some(timed_out()),
            Some(legacy_context("beatrice", "tok-b")),
            Some(identity_of("{u-2}", "Beatrice")),
            NOW + 1,
        );
        assert!(handle.get().stale);
        assert_eq!(
            handle.credential_context(),
            Some(legacy_context("ada", "tok-a"))
        );
        assert_eq!(handle.identity(), Some(identity_of("{u-1}", "Ada")));
    }

    #[test]
    fn other_transitions_clear_the_private_context() {
        let handle = BitbucketPullRequestsHandle::new();
        let watcher = watcher();
        adopt_refresh(
            &handle,
            &watcher,
            fetch_ok(vec![row(1, 100)], identity_of("{u-1}", "Ada")),
            Some(legacy_context("ada", "tok-a")),
            Some(identity_of("{u-1}", "Ada")),
            NOW,
        );
        // A rejected credential drops the rows and the identity they carried:
        // stale rows keep their fetching credential, any other transition
        // sheds it.
        adopt_refresh(
            &handle,
            &watcher,
            Some(FetchResult::Unauthenticated(None)),
            None,
            None,
            NOW + 1,
        );
        assert_eq!(handle.get().status, PullRequestsStatus::Unauthenticated);
        assert!(handle.credential_context().is_none());
        assert!(handle.identity().is_none());
    }

    #[test]
    fn a_configured_username_change_never_substitutes_the_actor_identity() {
        // The configured username only authenticates; the actor identity is
        // the account reply's, and a change in settings never copies it into
        // the identity context.
        let handle = BitbucketPullRequestsHandle::new();
        let watcher = watcher();
        adopt_refresh(
            &handle,
            &watcher,
            fetch_ok(vec![row(1, 100)], identity_of("{u-1}", "Ada from /user")),
            Some(legacy_context("configured-ada", "tok-a")),
            Some(identity_of("{u-1}", "Ada from /user")),
            NOW,
        );
        // The username flips to "configured-beatrice": a fresh fetch replaces
        // the identity with the new reply's, verbatim.
        adopt_refresh(
            &handle,
            &watcher,
            fetch_ok(
                vec![row(1, 200)],
                identity_of("{u-2}", "Beatrice from /user"),
            ),
            Some(legacy_context("configured-beatrice", "tok-b")),
            Some(identity_of("{u-2}", "Beatrice from /user")),
            NOW + 120,
        );
        assert_eq!(
            handle.credential_context(),
            Some(legacy_context("configured-beatrice", "tok-b"))
        );
        let identity = handle.identity().unwrap();
        assert_eq!(identity.uuid.as_deref(), Some("{u-2}"));
        assert_eq!(
            identity.display_name.as_deref(),
            Some("Beatrice from /user")
        );
        assert!(
            !identity
                .display_name
                .as_deref()
                .unwrap()
                .contains("configured"),
            "the configured username never substitutes the actor"
        );
    }

    #[test]
    fn a_missing_identity_results_in_unavailable_and_no_context() {
        // An account reply with neither stable id cannot base a refresh: the
        // result is Unavailable and the adoption stamps no private context.
        let handle = BitbucketPullRequestsHandle::new();
        let watcher = watcher();
        adopt_refresh(
            &handle,
            &watcher,
            Some(FetchResult::Unavailable(
                Request::User.failed(UnavailableReason::UnexpectedResponse),
            )),
            Some(legacy_context("ada", "tok-a")),
            None,
            NOW,
        );
        assert_eq!(handle.get().status, PullRequestsStatus::Unavailable);
        assert!(handle.credential_context().is_none());
        assert!(handle.identity().is_none());
    }

    #[test]
    fn a_rotated_credential_restamps_unchanged_rows() {
        // The token is replaced and the next fetch reads the very same rows
        // in the same second: the snapshot is identical, but the rows were
        // read under the new credential, so the action gates must see its
        // fingerprint, not the retired one's.
        let handle = BitbucketPullRequestsHandle::new();
        let watcher = watcher();
        let identity = identity_of("{u-1}", "Ada");
        adopt_refresh(
            &handle,
            &watcher,
            fetch_ok(vec![row(1, 100)], identity.clone()),
            Some(legacy_context("ada", "tok-a")),
            Some(identity.clone()),
            NOW,
        );
        let before = handle.get();
        assert!(adopt_refresh(
            &handle,
            &watcher,
            fetch_ok(vec![row(1, 100)], identity.clone()),
            Some(legacy_context("ada", "tok-rotated")),
            Some(identity.clone()),
            NOW,
        ));
        assert_eq!(handle.get(), before);
        assert_eq!(
            handle.credential_context(),
            Some(legacy_context("ada", "tok-rotated"))
        );
        assert_eq!(handle.identity(), Some(identity));
    }

    #[test]
    fn a_new_actor_identity_restamps_unchanged_rows() {
        // Same credential, same rows, but the account reply now names
        // another stable identity: the snapshot carries the identity the
        // latest fetch actually parsed.
        let handle = BitbucketPullRequestsHandle::new();
        let watcher = watcher();
        adopt_refresh(
            &handle,
            &watcher,
            fetch_ok(vec![row(1, 100)], identity_of("{u-1}", "Ada")),
            Some(legacy_context("ada", "tok-a")),
            Some(identity_of("{u-1}", "Ada")),
            NOW,
        );
        let before = handle.get();
        assert!(adopt_refresh(
            &handle,
            &watcher,
            fetch_ok(vec![row(1, 100)], identity_of("{u-2}", "Ada")),
            Some(legacy_context("ada", "tok-a")),
            Some(identity_of("{u-2}", "Ada")),
            NOW,
        ));
        assert_eq!(handle.get(), before);
        assert_eq!(
            handle.credential_context(),
            Some(legacy_context("ada", "tok-a"))
        );
        assert_eq!(handle.identity(), Some(identity_of("{u-2}", "Ada")));
    }

    #[test]
    fn an_identical_refresh_reports_no_change() {
        let handle = BitbucketPullRequestsHandle::new();
        let watcher = watcher();
        let identity = identity_of("{u-1}", "Ada");
        let adopt = || {
            adopt_refresh(
                &handle,
                &watcher,
                fetch_ok(vec![row(1, 100)], identity.clone()),
                Some(legacy_context("ada", "tok-a")),
                Some(identity.clone()),
                NOW,
            )
        };
        assert!(adopt());
        assert!(!adopt());
    }

    // ------------------------------------------------ Comment-only decisions

    /// The decisions the current snapshot would expose, derived as the
    /// requirements spell them: Comment — the only decision BitBucket's
    /// authored discovery lists — for every row of a fresh `Ok` snapshot read
    /// under a stable actor identity, whatever the rows' participants or
    /// reviewers carry; nothing for a stale or identity-less snapshot. The
    /// authorisation gate (task 2.3) moves this into the service.
    fn decisions_of(
        state: &BitbucketPullRequestsState,
        identity: Option<&BitbucketActorIdentity>,
    ) -> Vec<Option<RowCapability>> {
        let authorized = state.status == PullRequestsStatus::Ok
            && !state.stale
            && identity.is_some_and(|actor| actor.uuid.is_some() || actor.account_id.is_some());
        state
            .pull_requests
            .iter()
            .map(|_| authorized.then_some(RowCapability::CommentOnly))
            .collect()
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum RowCapability {
        /// Comment, for the actor's own pull request.
        CommentOnly,
    }

    #[test]
    fn every_current_authored_row_is_comment_only_regardless_of_participants() {
        // A row whose participants include an approval and a reviewer: those
        // carry no decision power here, where only the actor's own rows are
        // listed at all.
        let approved_pr = row(1, 100);
        let mut state = ok_state(vec![approved_pr]);
        state.stale = false;
        let identity = identity_of("{u-1}", "Ada");
        assert_eq!(
            decisions_of(&state, Some(&identity)),
            vec![Some(RowCapability::CommentOnly)]
        );

        // Stale rows authorise nothing: the gate authorises the current
        // snapshot only.
        state.stale = true;
        assert_eq!(decisions_of(&state, Some(&identity)), vec![None]);

        // The identity-less snapshot neither.
        state.stale = false;
        assert_eq!(
            decisions_of(&state, None),
            vec![None],
            "no actor, no capability"
        );
    }

    #[test]
    fn a_snapshot_row_never_carries_fingerprints_or_identity() {
        // The serialisable wire state stays clean of the private context,
        // whatever the rows carry.
        let state = ok_state(vec![row(1, 100)]);
        let wire = serde_json::to_value(&state).unwrap().to_string();
        for secret in [
            "uuid",
            "account_id",
            "display_name",
            "fingerprint",
            "tok",
            "ada",
        ] {
            assert!(!wire.contains(secret), "{secret} in {wire}");
        }
    }

    #[test]
    fn a_tiny_interval_is_floored_at_sixty_seconds() {
        assert_eq!(refresh_interval(0), Duration::from_secs(60));
        assert_eq!(refresh_interval(5), Duration::from_secs(60));
        assert_eq!(refresh_interval(60), Duration::from_secs(60));
        assert_eq!(refresh_interval(120), Duration::from_secs(120));
    }

    #[test]
    fn a_429_backs_off_by_its_hint_or_five_minutes() {
        assert_eq!(backoff(Some(42)), Duration::from_secs(42));
        assert_eq!(backoff(None), Duration::from_secs(300));
    }

    /// A hostile `Retry-After` is capped at an hour, so the loop's
    /// `now + backoff(..)` can never overflow and panic the thread.
    #[test]
    fn a_backoff_is_capped_at_an_hour() {
        assert_eq!(backoff(Some(3_600)), Duration::from_secs(3_600));
        assert_eq!(backoff(Some(3_601)), Duration::from_secs(3_600));
        assert_eq!(backoff(Some(u64::MAX)), Duration::from_secs(3_600));
        assert!(Instant::now()
            .checked_add(backoff(Some(u64::MAX)))
            .is_some());
    }

    #[test]
    fn a_refresh_is_due_after_the_interval_and_outside_a_deadline() {
        let t0 = Instant::now();
        let interval = Duration::from_secs(60);
        let at = |secs| t0 + Duration::from_secs(secs);

        assert!(refresh_due(None, false, interval, t0), "never polled");
        assert!(!refresh_due(Some(t0), false, interval, at(59)));
        assert!(refresh_due(Some(t0), false, interval, at(60)));
        // Held by the deadline: not even once the interval has long passed.
        assert!(!refresh_due(Some(t0), true, interval, at(120)));
        assert!(!refresh_due(None, true, interval, at(1)));
    }

    // ------------------------------------------------------------ the limits

    const NOW: u64 = 1_800_000_000;

    /// Whether the poller refreshes `elapsed` seconds after a reply at `NOW`,
    /// its last refresh having run then, at the 120-second default interval.
    fn poller_due(limits: &BitbucketLimits, elapsed: u64) -> bool {
        let then = Instant::now();
        refresh_due(
            Some(then),
            limits.holds_poller(NOW + elapsed),
            refresh_interval(120),
            then + Duration::from_secs(elapsed),
        )
    }

    /// What a detail GET's reply leaves on the provider: a 429's deadline,
    /// and nothing else.
    fn detail_reply(limits: &BitbucketLimits, status: u16, retry_after: Option<&str>) {
        if let Verdict::RateLimited { retry_after } = classify(status, retry_after) {
            limits.rate_limited(retry_after, NOW);
        }
    }

    fn deadline(until: u64) -> BitbucketDeadline {
        BitbucketDeadline { until }
    }

    fn deferred_until(admission: Admission<BitbucketDeadline>) -> Option<u64> {
        match admission {
            Admission::Deferred { until } => Some(until),
            _ => None,
        }
    }

    fn permit(admission: Admission<BitbucketDeadline>) -> DetailPermit<BitbucketDeadline> {
        match admission {
            Admission::Admitted(permit) => permit,
            other => panic!("expected the read to be admitted, got {other:?}"),
        }
    }

    /// `bitbucket-pull-requests`: *A detail read's rate limit holds the
    /// poller*.
    #[test]
    fn a_detail_reads_429_holds_the_poller() {
        let limits = BitbucketLimits::new();
        detail_reply(&limits, 429, Some("900"));
        assert_eq!(limits.deadlines(), deadline(NOW + 900));
        for elapsed in [120, 240, 899] {
            assert!(!poller_due(&limits, elapsed), "{elapsed} s after the reply");
        }
        assert!(poller_due(&limits, 900));
    }

    /// `bitbucket-pull-requests`: *The poller's rate limit holds the detail
    /// reads*.
    #[test]
    fn the_pollers_bare_429_holds_detail_reads_for_five_minutes() {
        let limits = BitbucketLimits::new();
        let mut api = FakeApi::new()
            .route("/user/workspaces", 429, json!({}))
            .route("/user", 200, json!({ "uuid": "{me}" }));
        let FetchResult::RateLimited { retry_after, .. } = api.fetch() else {
            panic!("the poller's 429 is a rate limit");
        };
        limits.rate_limited(retry_after, NOW);

        assert_eq!(limits.deadlines(), deadline(NOW + 300));
        assert_eq!(
            deferred_until(admit_or_fail(&limits, true, NOW + 299)),
            Some(NOW + 300)
        );
        drop(permit(admit_or_fail(&limits, true, NOW + 300)));
    }

    #[test]
    fn the_deadline_is_never_more_than_an_hour_ahead() {
        for (retry_after, ahead) in [("3600", 3_600), ("3601", 3_600), ("7200", 3_600)] {
            let limits = BitbucketLimits::new();
            detail_reply(&limits, 429, Some(retry_after));
            assert_eq!(
                limits.deadlines(),
                deadline(NOW + ahead),
                "Retry-After: {retry_after}"
            );
        }
    }

    /// A shorter delay never cuts short a longer deadline still holding.
    #[test]
    fn the_deadline_only_ever_moves_later() {
        let limits = BitbucketLimits::new();
        detail_reply(&limits, 429, Some("900"));
        detail_reply(&limits, 429, Some("60"));
        assert_eq!(limits.deadlines(), deadline(NOW + 900));
        detail_reply(&limits, 429, Some("1200"));
        assert_eq!(limits.deadlines(), deadline(NOW + 1_200));
    }

    #[test]
    fn the_poller_waits_until_exactly_the_deadline() {
        let limits = BitbucketLimits::new();
        assert!(!limits.holds_poller(NOW), "no deadline set");
        detail_reply(&limits, 429, Some("300"));
        assert!(limits.holds_poller(NOW + 299));
        assert!(!limits.holds_poller(NOW + 300));
    }

    /// `bitbucket-pull-requests`: *Polling With Caching and Backoff*, the
    /// tick rule for a provider enabled inside its deadline.
    #[test]
    fn an_enabled_tick_inside_the_deadline_publishes_unavailable() {
        let watcher = WatcherManager::new(Duration::from_millis(50));
        let mut events = watcher.subscribe();
        let handle = BitbucketPullRequestsHandle::new();
        let limits = BitbucketLimits::new();
        let announced = |events: &mut tokio::sync::broadcast::Receiver<CacheEvent>| {
            matches!(
                events.try_recv(),
                Ok(CacheEvent::BitbucketPullRequestsUpdated)
            )
        };

        assert!(!publish_held_unavailable(&handle, &watcher, &limits, NOW));
        assert_eq!(handle.get(), BitbucketPullRequestsState::disabled());
        assert!(!announced(&mut events));

        detail_reply(&limits, 429, Some("1200"));
        assert!(publish_held_unavailable(
            &handle,
            &watcher,
            &limits,
            NOW + 1
        ));
        assert_eq!(
            handle.get(),
            BitbucketPullRequestsState::unavailable(UnavailableReason::RateLimited)
        );
        assert_eq!(handle.get().reason, Some(UnavailableReason::RateLimited));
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
        handle.set(ok_state(vec![row(1, 100)]));
        assert!(!publish_held_unavailable(
            &handle,
            &watcher,
            &limits,
            NOW + 3
        ));
        assert_eq!(handle.get(), ok_state(vec![row(1, 100)]));
        // At the deadline it lets go, and the first refresh reads.
        handle.set(BitbucketPullRequestsState::disabled());
        assert!(!publish_held_unavailable(
            &handle,
            &watcher,
            &limits,
            NOW + 1_200
        ));
        assert!(!announced(&mut events));
    }

    /// `bitbucket-pull-requests`: *A detail read's failure leaves the
    /// snapshot unchanged*. A detail read's 401 is its own outcome and its
    /// 429 only sets the deadline; and when that 429 lands while the
    /// poller's chain is running, the chain stops at its next request and
    /// its result is dropped, so the snapshot is not marked stale either.
    #[test]
    fn a_detail_reads_401_or_429_leaves_the_snapshot_unchanged() {
        let handle = BitbucketPullRequestsHandle::new();
        let fresh = ok_state(vec![row(1, 100)]);
        handle.set(fresh.clone());
        let limits = BitbucketLimits::new();

        detail_reply(&limits, 401, None);
        assert_eq!(limits.deadlines(), BitbucketDeadline::default());
        // The poller's chain: a detail read's 429 lands after its first
        // request.
        let mut requested = Vec::new();
        let refreshed = refresh(
            &BTreeSet::new(),
            |url| {
                requested.push(url.to_string());
                detail_reply(&limits, 429, None);
                Ok(Reply::Read(json!({ "uuid": "{me}" }).to_string()))
            },
            || !limits.holds_poller(NOW),
            None,
        );
        assert_eq!(refreshed, None, "stopped short, the result is dropped");
        assert_eq!(requested, [format!("{API_BASE}/user")]);
        assert_eq!(limits.deadlines(), deadline(NOW + 300));
        assert_eq!(handle.get(), fresh);
    }

    /// A chain that runs to its end keeps its result, whatever it is.
    #[test]
    fn a_refresh_that_is_never_stopped_keeps_its_result() {
        let mut api = two_workspace_api();
        let expected = api.fetch();
        let routes = &api.routes;
        let refreshed = refresh(
            &BTreeSet::new(),
            |url| {
                let (_, reply) = routes
                    .iter()
                    .find(|(prefix, _)| url.starts_with(prefix.as_str()))
                    .unwrap();
                scripted(reply.clone(), &offline_failure())
            },
            || true,
            None,
        );
        assert_eq!(refreshed, Some(expected));
        // Switched off before its first request: nothing is sent.
        assert_eq!(
            refresh(
                &BTreeSet::new(),
                |_| panic!("nothing is sent"),
                || false,
                None
            ),
            None
        );
    }

    /// `pull-request-viewer`: *At most two detail reads per provider* — the
    /// third waits while two are in flight, and is sent when one ends.
    #[test]
    fn a_third_bitbucket_read_waits_while_two_are_in_flight() {
        let limits = BitbucketLimits::new();
        let first = permit(admit_or_fail(&limits, true, NOW));
        let _second = permit(admit_or_fail(&limits, true, NOW));
        let (answered, answer) = std::sync::mpsc::channel();
        let waiting = limits.clone();
        std::thread::spawn(move || {
            let _ = answered.send(waiting.admit(|| true, || NOW));
        });
        wait_until(|| limits.waiting() == 1);
        assert_eq!(limits.in_flight(), 2, "not sent while both are in flight");
        drop(first);
        let third = answer
            .recv_timeout(Duration::from_secs(10))
            .expect("sent when one ends, with no further ask");
        assert!(matches!(third, Admission::Admitted(_)));
    }

    /// `pull-request-viewer`: *Shared Backoff and Detail Budget*: the
    /// budget, two reads admitted just under it at their largest, and the
    /// poller at its 60-second floor for the documented workspace count fit
    /// BitBucket's 1,000 requests an hour.
    #[test]
    fn the_budget_leaves_room_for_two_reads_past_it_and_the_poller() {
        assert_eq!(DETAIL_MAX_REQUESTS, 23);
        let overshoot = 2 * DETAIL_MAX_REQUESTS - 1;
        let refreshes_an_hour = (3_600 / MIN_REFRESH_SECS) as usize;
        let poller = refreshes_an_hour * (2 + BUDGET_WORKSPACES);
        let scans_an_hour = (3_600 / REVIEW_SCAN_SECS) as usize;
        let scan = scans_an_hour * (BUDGET_WORKSPACES + REVIEW_REPOS + REVIEW_EXTRA_PAGES);
        assert_eq!((overshoot, poller, scan), (45, 540, 165));
        assert!(DETAIL_BUDGET + overshoot + poller + scan <= 1_000);
        assert_eq!(DETAIL_BUDGET, 250);
    }

    /// The overshoot the budget leaves room for: two reads admitted just
    /// under it, each sending the most requests a read sends, pass it by
    /// `2 × 23 − 1` at most.
    #[test]
    fn two_reads_admitted_just_under_the_budget_pass_it_by_at_most_45() {
        let limits = BitbucketLimits::new();
        let filler = permit(admit_or_fail(&limits, true, NOW));
        for _ in 0..DETAIL_BUDGET - 1 {
            filler.request(NOW).unwrap();
        }
        drop(filler);
        let first = permit(admit_or_fail(&limits, true, NOW));
        let second = permit(admit_or_fail(&limits, true, NOW));
        for read in [&first, &second] {
            for _ in 0..DETAIL_MAX_REQUESTS {
                assert_eq!(read.request(NOW), Ok(()));
            }
        }
        assert_eq!(
            limits.spent(NOW) - DETAIL_BUDGET,
            2 * DETAIL_MAX_REQUESTS - 1
        );
        drop((first, second));
        assert_eq!(
            deferred_until(admit_or_fail(&limits, true, NOW)),
            Some(NOW + 3_600)
        );
    }

    #[test]
    fn the_handle_starts_disabled_and_serves_what_was_set() {
        let handle = BitbucketPullRequestsHandle::default();
        assert_eq!(handle.get(), BitbucketPullRequestsState::disabled());
        let state = ok_state(vec![row(1, 100)]);
        handle.set(state.clone());
        assert_eq!(handle.clone().get(), state, "clones share the snapshot");
    }

    /// The snapshot's authorisation context (`pull-request-actions`: *Current
    /// State Authorises Every Draft and Submission Boundary*): only a fresh,
    /// non-stale snapshot read under a credential answers; the listed row the
    /// canonical reference names is trusted while the snapshot carries the
    /// account's stable request identifier, and stays listed but untrusted
    /// without it.
    #[test]
    fn the_snapshot_context_trusts_author_rows_only_with_a_stable_actor() {
        use crate::review_actions::{RowProvenance, SnapshotRow};

        let credential = BitbucketCredential::new(
            "ada".to_string(),
            "tok-bb-ctx".to_string(),
            CredentialSource::Secure,
        )
        .context()
        .clone();
        let names = |number: u64| PullRequestReference {
            provider: PullRequestProvider::Bitbucket,
            owner: "ws".to_string(),
            repo: "repo".to_string(),
            number,
        };
        let handle = BitbucketPullRequestsHandle::new();
        handle.set_with_context(
            ok_state(vec![row(7, 1_000)]),
            Some(credential.clone()),
            Some(BitbucketActorIdentity::of_uuid("bb-uuid-1")),
        );

        let context = handle.authorisation_context(&names(7)).unwrap();
        assert_eq!(
            context.fingerprint,
            credential.fingerprint().action_digest()
        );
        assert_eq!(context.actor.as_deref(), Some("bb-uuid-1"));
        assert_eq!(
            context.row,
            Some(SnapshotRow::Trusted {
                provenance: RowProvenance::Authored,
                author: None,
            })
        );

        // A reference the rows do not name stays unlisted.
        assert_eq!(handle.authorisation_context(&names(9)).unwrap().row, None);

        // No stable actor: rows stay listed but trust nothing.
        handle.set_with_context(
            ok_state(vec![row(7, 1_000)]),
            Some(credential.clone()),
            None,
        );
        let anonymous = handle.authorisation_context(&names(7)).unwrap();
        assert_eq!(anonymous.actor, None);
        assert_eq!(anonymous.row, Some(SnapshotRow::Untrusted));

        // A stale snapshot answers nothing; then so does one read under no
        // credential at all.
        handle.set_with_context(
            degrade_to_stale(&handle.get(), UnavailableReason::Timeout),
            Some(credential.clone()),
            Some(identity_of_uuid("bb-uuid-1")),
        );
        assert_eq!(handle.authorisation_context(&names(7)), None);
        handle.set_with_context(
            ok_state(vec![row(7, 1_000)]),
            None,
            Some(identity_of_uuid("bb-uuid-1")),
        );
        assert_eq!(handle.authorisation_context(&names(7)), None);
    }

    /// Default limits are the fresh ones: no deadline, and a read admitted.
    #[test]
    fn default_limits_hold_nothing() {
        let limits = BitbucketLimits::default();
        assert_eq!(limits.deadlines(), deadline(0));
        assert!(!limits.holds_poller(0));
        assert!(matches!(
            admit_or_fail(&limits, true, NOW),
            Admission::Admitted(_)
        ));
    }

    /// A chain stopped short has no result to adopt: the snapshot, its
    /// private contexts and its fetch time stay exactly as they were, and
    /// nothing is announced.
    #[test]
    fn a_stopped_chain_adopts_nothing() {
        let handle = BitbucketPullRequestsHandle::new();
        let watcher = watcher();
        let mut events = watcher.subscribe();
        let identity = identity_of("{u-1}", "Ada");
        assert!(adopt_refresh(
            &handle,
            &watcher,
            fetch_ok(vec![row(1, 100)], identity.clone()),
            Some(legacy_context("ada", "tok-a")),
            Some(identity.clone()),
            NOW,
        ));
        while events.try_recv().is_ok() {}
        let before = handle.get();

        assert!(!adopt_refresh(
            &handle,
            &watcher,
            None,
            Some(legacy_context("grace", "tok-b")),
            None,
            NOW + 120,
        ));
        assert_eq!(handle.get(), before);
        assert_eq!(
            handle.credential_context(),
            Some(legacy_context("ada", "tok-a"))
        );
        assert_eq!(handle.identity(), Some(identity));
        assert!(events.try_recv().is_err());
    }

    /// `bitbucket-pull-requests`: *Review-Requested Pull-Request Discovery*,
    /// *Reviewer Scan Cadence*, *Reviewer Scan Failures*, *Review-Requested
    /// Rows Carry Their Author's Identity*.
    mod review_requests {
        use super::*;
        use crate::review_actions::{RowProvenance, SnapshotRow};

        // Around `NOW` (2027-01-15T08:00:00Z): the window's first second, the
        // one before it, two and ninety days ago.
        const SINCE: &str = "2026-12-16T08:00:00+00:00";
        const BEFORE_SINCE: &str = "2026-12-16T07:59:59+00:00";
        const TWO_DAYS_AGO: &str = "2027-01-13T08:00:00+00:00";
        const NINETY_DAYS_AGO: &str = "2026-10-17T08:00:00+00:00";

        fn repo(slug: &str, updated_on: &str) -> Value {
            json!({ "slug": slug, "updated_on": updated_on })
        }

        fn repos(values: Vec<Value>) -> Value {
            json!({ "values": values })
        }

        /// `page` naming a next page at `next_path`.
        fn paged(mut page: Value, next_path: &str) -> Value {
            page["next"] = json!(format!("{API_BASE}{next_path}"));
            page
        }

        fn recent_repos(count: usize) -> Value {
            repos(
                (0..count)
                    .map(|i| repo(&format!("r{i}"), TWO_DAYS_AGO))
                    .collect(),
            )
        }

        /// An open pull request of `repo_full_name` awaiting the account's
        /// review, by Dana.
        fn review_pr(id: u64, repo_full_name: &str, updated_on: &str) -> Value {
            json!({
                "id": id,
                "title": format!("Review {id}"),
                "destination": { "repository": { "full_name": repo_full_name } },
                "author": { "uuid": "{dana}", "account_id": "dana-acct", "display_name": "Dana Reyes" },
                "participants": [],
                "reviewers": [ { "uuid": "{me}", "account_id": "me" } ],
                "updated_on": updated_on,
                "links": { "html": { "href": format!("https://bitbucket.org/{repo_full_name}/pull-requests/{id}") } }
            })
        }

        /// One account in the given workspaces, each listing no authored
        /// pull request, scanning at `NOW`.
        fn api(workspaces: &[&str]) -> FakeApi {
            let mut api = FakeApi::new().scanning(NOW).route(
                "/user/workspaces",
                200,
                json!({
                    "values": workspaces
                        .iter()
                        .map(|slug| json!({ "workspace": { "slug": slug } }))
                        .collect::<Vec<_>>()
                }),
            );
            api = api.route("/user", 200, json!({ "uuid": "{me}", "account_id": "me" }));
            for slug in workspaces {
                api = api.route(
                    &format!("/workspaces/{slug}/pullrequests/"),
                    200,
                    a_page(vec![]),
                );
            }
            api
        }

        fn scan_of(result: FetchResult) -> ReviewScan {
            match result {
                FetchResult::Ok { review, .. } => review,
                other => panic!("expected an ok refresh, got {other:?}"),
            }
        }

        fn done(scan: ReviewScan) -> (Vec<PullRequestSummary>, Vec<ReviewAuthor>) {
            match scan {
                ReviewScan::Done { rows, authors } => (rows, authors),
                other => panic!("expected a finished scan, got {other:?}"),
            }
        }

        fn reviewer_queries(requested: &[String]) -> Vec<String> {
            requested
                .iter()
                .filter(|url| url.contains("/pullrequests?page="))
                .map(|url| {
                    url.trim_start_matches(API_BASE)
                        .split('?')
                        .next()
                        .unwrap()
                        .to_string()
                })
                .collect()
        }

        fn listings(requested: &[String]) -> Vec<String> {
            requested
                .iter()
                .filter_map(|url| url.strip_prefix(&format!("{API_BASE}/repositories/")))
                .filter_map(|rest| rest.split_once('?'))
                .filter(|(path, _)| !path.contains('/'))
                .map(|(path, _)| path.to_string())
                .collect()
        }

        // ------------------------------------------------------------ URLs

        #[test]
        fn the_repository_listing_starts_with_the_most_recently_updated() {
            assert_eq!(
                build_repositories_url("my ws"),
                "https://api.bitbucket.org/2.0/repositories/my%20ws\
                 ?sort=-updated_on&pagelen=40&fields=values.slug%2Cvalues.updated_on%2Cnext"
            );
        }

        #[test]
        fn the_reviewer_filter_names_the_id_the_account_goes_by() {
            assert_eq!(
                reviewer_filter(&identity_of_uuid("{me}")).as_deref(),
                Some(r#"state="OPEN" AND reviewers.uuid="{me}""#)
            );
            let by_account = BitbucketActorIdentity {
                account_id: Some("me-acct".to_string()),
                ..BitbucketActorIdentity::default()
            };
            assert_eq!(
                reviewer_filter(&by_account).as_deref(),
                Some(r#"state="OPEN" AND reviewers.account_id="me-acct""#)
            );
            assert_eq!(reviewer_filter(&BitbucketActorIdentity::default()), None);
        }

        #[test]
        fn the_reviewer_query_encodes_its_filter_and_the_review_fields() {
            let filter = reviewer_filter(&identity_of_uuid("{me}")).unwrap();
            assert_eq!(
                build_review_requests_url("a ws", "a/b", &filter, 3),
                "https://api.bitbucket.org/2.0/repositories/a%20ws/a%2Fb/pullrequests\
                 ?page=3&q=state%3D%22OPEN%22%20AND%20reviewers.uuid%3D%22%7Bme%7D%22\
                 &sort=-updated_on&pagelen=50\
                 &fields=%2Bvalues.participants%2C%2Bvalues.reviewers"
            );
        }

        // ------------------------------------------------------------ parsers

        #[test]
        fn only_repositories_updated_within_the_window_are_kept_in_order() {
            let since = NOW - REVIEW_WINDOW_SECS;
            let body = repos(vec![
                repo("edge", SINCE),
                repo("old", BEFORE_SINCE),
                json!({ "slug": "undated" }),
                repo("", TWO_DAYS_AGO),
                json!({ "updated_on": TWO_DAYS_AGO }),
                repo("new", TWO_DAYS_AGO),
            ]);
            assert_eq!(
                parse_recent_repositories(&body.to_string(), since),
                Some((vec!["edge".to_string(), "new".to_string()], None))
            );
            assert_eq!(parse_recent_repositories("{}", since), None);
        }

        #[test]
        fn a_repository_page_names_the_next_one_only_while_every_repository_is_recent() {
            let since = NOW - REVIEW_WINDOW_SECS;
            let next = format!("{API_BASE}/repositories/w1?page=2");
            let page = |values: Vec<Value>, next: &str| {
                let body = json!({ "values": values, "next": next });
                parse_recent_repositories(&body.to_string(), since).map(|(_, next)| next)
            };
            let recent = || repo("new", TWO_DAYS_AGO);
            assert_eq!(
                page(vec![recent(), recent()], &next),
                Some(Some(next.clone()))
            );
            assert_eq!(
                page(vec![recent(), repo("old", BEFORE_SINCE)], &next),
                Some(None)
            );
            assert_eq!(
                page(vec![recent(), json!({ "slug": "undated" })], &next),
                Some(None)
            );
            assert_eq!(
                page(
                    vec![recent()],
                    "https://elsewhere.example/2.0/repositories/w1"
                ),
                Some(None),
                "a link off the API is never followed"
            );
            assert_eq!(parse_recent_repositories("nope", since), None);
        }

        #[test]
        fn a_review_page_names_each_author_and_keeps_their_ids() {
            let mut anonymous = review_pr(13, "acme/web", TWO_DAYS_AGO);
            anonymous.as_object_mut().unwrap().remove("author");
            let body = a_page(vec![
                review_pr(12, "acme/api", TWO_DAYS_AGO),
                json!({ "title": "no id" }),
                anonymous,
            ]);
            let (listed, more_pages) = parse_review_requests(&body.to_string()).unwrap();
            assert!(!more_pages);
            let mut paged = body.clone();
            paged["next"] = json!(format!(
                "{API_BASE}/repositories/acme/api/pullrequests?page=2"
            ));
            assert!(parse_review_requests(&paged.to_string()).unwrap().1);
            paged["next"] = json!("https://elsewhere.example/2.0/next");
            assert!(!parse_review_requests(&paged.to_string()).unwrap().1);
            let (rows, authors): (Vec<_>, Vec<_>) = listed.into_iter().unzip();
            assert_eq!(
                rows.iter().map(|row| row.id).collect::<Vec<_>>(),
                vec![12, 13]
            );
            assert_eq!(rows[0].author.as_deref(), Some("Dana Reyes"));
            assert_eq!(rows[0].repo_full_name, "acme/api");
            assert_eq!(rows[1].author, None);
            assert_eq!(
                authors,
                vec![
                    ReviewAuthor {
                        repo_full_name: "acme/api".to_string(),
                        id: 12,
                        uuid: Some("{dana}".to_string()),
                        account_id: Some("dana-acct".to_string()),
                    },
                    ReviewAuthor {
                        repo_full_name: "acme/web".to_string(),
                        id: 13,
                        uuid: None,
                        account_id: None,
                    },
                ]
            );
            assert_eq!(parse_review_requests("{}"), None);
            assert_eq!(parse_review_requests("nope"), None);
        }

        // ------------------------------------------------------------ the scan

        #[test]
        fn a_repository_filter_can_start_or_replace_the_query() {
            let path = format!("{API_BASE}/repositories/w1");
            let hidden = ["w1/app".into()].into();
            for suffix in ["", "?q=old"] {
                assert_eq!(
                    excluding(format!("{path}{suffix}"), &hidden, "w1", "full_name", false),
                    format!("{path}?q={}", encode("full_name!=\"w1/app\""))
                );
            }
        }

        /// BitBucket ignores `state=OPEN` beside a `q`, so a pull-request
        /// listing's filter names the state itself; with nothing hidden there
        /// is no `q` and the URL's own `state=OPEN` stands.
        #[test]
        fn a_pull_request_filter_asks_for_open_pull_requests_only() {
            let url = format!("{API_BASE}/workspaces/w1/pullrequests/me?state=OPEN");
            assert_eq!(
                excluding(url.clone(), &["w1/app".into()].into(), "w1", "f", true),
                format!("{url}&q={}", encode("state=\"OPEN\" AND f!=\"w1/app\""))
            );
            assert_eq!(
                excluding(url.clone(), &["w2/app".into()].into(), "w1", "f", true),
                url
            );
        }

        #[test]
        fn hidden_repositories_are_excluded_on_each_page_and_never_scanned() {
            let mut api = FakeApi::new()
                .scanning(NOW)
                .route(
                    "/user/workspaces",
                    200,
                    json!({"values":[
                        {"workspace":{"slug":"w1"}}, {"workspace":{"slug":"w2"}}
                    ]}),
                )
                .route("/user", 200, json!({"uuid":"{me}"}))
                .route(
                    "/workspaces/w1/pullrequests/",
                    200,
                    json!({"values":[], "next":format!("{API_BASE}/next?page=2")}),
                )
                .route("/workspaces/w2/pullrequests/", 200, a_page(vec![]))
                .route(
                    "/next?page=2",
                    200,
                    json!({"values":[], "next":format!("{API_BASE}/next?page=3&q=old")}),
                )
                .route("/next?page=3", 200, a_page(vec![]))
                .route(
                    "/repositories/w1?",
                    200,
                    repos(vec![repo("APP", TWO_DAYS_AGO), repo("api", TWO_DAYS_AGO)]),
                )
                .route("/repositories/w2?", 200, repos(vec![]))
                .route("/repositories/w1/api/pullrequests?", 200, a_page(vec![]));
            done(scan_of(
                api.fetch_excluding(&["w1/app".into(), "w1/lib".into()].into()),
            ));
            let urls = &api.requested;
            let filter = encode("state=\"OPEN\" AND destination.repository.full_name!=\"w1/app\" AND destination.repository.full_name!=\"w1/lib\"");
            for index in [2, 4, 5] {
                assert!(urls[index].ends_with(&format!("&q={filter}")));
                assert_eq!(urls[index].matches("&q=").count(), 1);
            }
            assert!(urls[6].ends_with(&encode("full_name!=\"w1/app\" AND full_name!=\"w1/lib\"")));
            for index in [3, 7] {
                assert!(!urls[index].contains("&q="));
            }
            assert_eq!(
                reviewer_queries(urls),
                ["/repositories/w1/api/pullrequests"]
            );
        }

        #[test]
        fn recently_active_repositories_are_scanned_for_review_requests() {
            let mut api = api(&["w1"])
                .route(
                    "/repositories/w1/api/pullrequests?",
                    200,
                    a_page(vec![review_pr(12, "w1/api", TWO_DAYS_AGO)]),
                )
                .route(
                    "/repositories/w1?",
                    200,
                    repos(vec![
                        repo("api", TWO_DAYS_AGO),
                        repo("legacy", NINETY_DAYS_AGO),
                    ]),
                );
            let (rows, authors) = done(scan_of(api.fetch()));
            assert_eq!(rows.iter().map(|row| row.id).collect::<Vec<_>>(), vec![12]);
            assert_eq!(rows[0].author.as_deref(), Some("Dana Reyes"));
            assert_eq!(authors.len(), 1);
            assert_eq!(
                reviewer_queries(&api.requested),
                vec!["/repositories/w1/api/pullrequests".to_string()]
            );
            let query = api
                .requested
                .iter()
                .find(|url| url.contains("/api/pullrequests?"))
                .unwrap();
            assert!(query.contains("reviewers.uuid%3D%22%7Bme%7D%22"), "{query}");
            // The scan comes after every authored request.
            let first_scan = api
                .requested
                .iter()
                .position(|url| url.contains("/repositories/"))
                .unwrap();
            assert!(api.requested[..first_scan]
                .iter()
                .any(|url| url.contains("/workspaces/w1/pullrequests/")));
        }

        #[test]
        fn a_refresh_without_a_due_scan_sends_no_scan_request() {
            let mut api = api(&["w1"]);
            api.scan_at = None;
            assert_eq!(scan_of(api.fetch()), ReviewScan::NotRun);
            assert!(api
                .requested
                .iter()
                .all(|url| !url.contains("/repositories/")));
        }

        #[test]
        fn an_account_without_a_uuid_is_matched_by_account_id() {
            let mut api = FakeApi::new()
                .scanning(NOW)
                .route(
                    "/user/workspaces",
                    200,
                    json!({ "values": [ { "workspace": { "slug": "w1" } } ] }),
                )
                .route("/user", 200, json!({ "account_id": "me-acct" }))
                .route("/workspaces/w1/pullrequests/", 200, a_page(vec![]))
                .route("/repositories/w1/api/pullrequests?", 200, a_page(vec![]))
                .route(
                    "/repositories/w1?",
                    200,
                    repos(vec![repo("api", TWO_DAYS_AGO)]),
                );
            done(scan_of(api.fetch()));
            assert!(api
                .requested
                .iter()
                .any(|url| url.contains("reviewers.account_id%3D%22me-acct%22")));
        }

        #[test]
        fn the_scan_queries_at_most_forty_repositories_across_workspaces() {
            assert_eq!(REVIEW_REPOS, 40);
            let mut api = api(&["w1", "w2", "w3"])
                .route("/repositories/w1/", 200, a_page(vec![]))
                .route("/repositories/w2/", 200, a_page(vec![]))
                .route("/repositories/w1?", 200, recent_repos(35))
                .route("/repositories/w2?", 200, recent_repos(10));
            done(scan_of(api.fetch()));
            let queries = reviewer_queries(&api.requested);
            assert_eq!(queries.len(), REVIEW_REPOS);
            assert_eq!(
                queries
                    .iter()
                    .filter(|q| q.starts_with("/repositories/w2/"))
                    .count(),
                5
            );
            assert!(queries.contains(&"/repositories/w2/r4/pullrequests".to_string()));
            assert_eq!(
                listings(&api.requested),
                vec!["w1", "w2"],
                "w3 is never listed"
            );
        }

        #[test]
        fn a_full_first_workspace_takes_every_query() {
            let mut api = api(&["w1", "w2"])
                .route("/repositories/w1/", 200, a_page(vec![]))
                .route(
                    "/repositories/w1?",
                    200,
                    paged(recent_repos(REVIEW_REPOS + 1), "/repositories/w1?page=2"),
                );
            done(scan_of(api.fetch()));
            assert_eq!(reviewer_queries(&api.requested).len(), REVIEW_REPOS);
            assert_eq!(
                listings(&api.requested),
                vec!["w1"],
                "a full scan follows no further page and lists no further workspace"
            );
        }

        #[test]
        fn a_registered_repository_is_queried_whatever_its_activity() {
            let mut api = api(&["w1"])
                .registering(&["w1/teller"])
                .route(
                    "/repositories/w1/teller/pullrequests?",
                    200,
                    a_page(vec![review_pr(748, "w1/teller", TWO_DAYS_AGO)]),
                )
                .route("/repositories/w1/api/pullrequests?", 200, a_page(vec![]))
                .route(
                    "/repositories/w1?",
                    200,
                    repos(vec![
                        repo("api", TWO_DAYS_AGO),
                        repo("teller", NINETY_DAYS_AGO),
                    ]),
                );
            let (rows, _) = done(scan_of(api.fetch()));
            assert_eq!(rows.iter().map(|row| row.id).collect::<Vec<_>>(), vec![748]);
            assert_eq!(
                reviewer_queries(&api.requested),
                [
                    "/repositories/w1/teller/pullrequests",
                    "/repositories/w1/api/pullrequests"
                ],
                "the registered repository first, then the listing's"
            );
        }

        #[test]
        fn a_registered_repository_the_listing_names_is_queried_once() {
            let mut api = api(&["w1", "w2"])
                .registering(&["W1/Teller", "w2/teller"])
                .route("/repositories/w1/", 200, a_page(vec![]))
                .route("/repositories/w2/", 200, a_page(vec![]))
                .route(
                    "/repositories/w1?",
                    200,
                    repos(vec![
                        repo("teller", TWO_DAYS_AGO),
                        repo("api", TWO_DAYS_AGO),
                    ]),
                )
                .route("/repositories/w2?", 200, repos(vec![]));
            done(scan_of(api.fetch()));
            assert_eq!(
                reviewer_queries(&api.requested),
                [
                    "/repositories/w1/Teller/pullrequests",
                    "/repositories/w2/teller/pullrequests",
                    "/repositories/w1/api/pullrequests"
                ],
                "each workspace's own, under the listed workspace's slug"
            );
        }

        #[test]
        fn only_a_listed_workspace_s_visible_registered_repositories_are_queried() {
            let mut api = api(&["w1"])
                .registering(&["other/app", "w1/secret", "norepo", "w1/api", "w1/API"])
                .route("/repositories/w1/", 200, a_page(vec![]))
                .route("/repositories/w1?", 200, repos(vec![]));
            done(scan_of(api.fetch_excluding(&["w1/secret".into()].into())));
            assert_eq!(
                reviewer_queries(&api.requested),
                ["/repositories/w1/api/pullrequests"]
            );
        }

        #[test]
        fn registered_repositories_count_toward_the_forty() {
            let mut api = api(&["w1"])
                .registering(&["w1/mine", "w1/ours"])
                .route("/repositories/w1/", 200, a_page(vec![]))
                .route("/repositories/w1?", 200, recent_repos(REVIEW_REPOS));
            done(scan_of(api.fetch()));
            let queries = reviewer_queries(&api.requested);
            assert_eq!(queries.len(), REVIEW_REPOS);
            assert_eq!(queries[0], "/repositories/w1/mine/pullrequests");
            assert_eq!(queries[1], "/repositories/w1/ours/pullrequests");
            assert!(queries.contains(&"/repositories/w1/r37/pullrequests".to_string()));
            assert!(!queries.contains(&"/repositories/w1/r38/pullrequests".to_string()));
        }

        #[test]
        fn forty_registered_repositories_take_every_query() {
            let names: Vec<String> = (0..REVIEW_REPOS + 5).map(|i| format!("w1/p{i}")).collect();
            let names: Vec<&str> = names.iter().map(String::as_str).collect();
            let mut api =
                api(&["w1"])
                    .registering(&names)
                    .route("/repositories/w1/", 200, a_page(vec![]));
            done(scan_of(api.fetch()));
            let queries = reviewer_queries(&api.requested);
            assert_eq!(queries.len(), REVIEW_REPOS);
            assert_eq!(queries[39], "/repositories/w1/p39/pullrequests");
            assert!(
                listings(&api.requested).is_empty(),
                "no workspace is listed"
            );
        }

        #[test]
        fn registered_repositories_are_the_bitbucket_remotes_once_each() {
            let remote = |url: &str| Remote {
                name: "origin".to_string(),
                url: url.to_string(),
            };
            assert_eq!(
                registered_repositories(&[
                    remote("https://bitbucket.org/Acme/Api.git"),
                    remote("git@bitbucket.org:acme/api.git"),
                    remote("git@github.com:acme/web.git"),
                    remote("git@bb-work:acme/tools.git"),
                    remote("https://gitlab.example/acme/x.git"),
                    remote("/srv/git/local.git"),
                ]),
                ["acme/api", "acme/tools"]
            );
        }

        #[test]
        fn repository_pages_are_followed_while_every_repository_is_recent() {
            let mut api = api(&["w1"])
                .route("/repositories/w1/", 200, a_page(vec![]))
                .route(
                    "/repositories/w1?page=2",
                    200,
                    paged(
                        repos(vec![repo("c", TWO_DAYS_AGO), repo("old", NINETY_DAYS_AGO)]),
                        "/repositories/w1?page=3",
                    ),
                )
                .route(
                    "/repositories/w1?",
                    200,
                    paged(
                        repos(vec![repo("a", TWO_DAYS_AGO), repo("b", TWO_DAYS_AGO)]),
                        "/repositories/w1?page=2",
                    ),
                );
            done(scan_of(api.fetch()));
            assert_eq!(listings(&api.requested), vec!["w1", "w1"]);
            assert_eq!(
                reviewer_queries(&api.requested),
                ["a", "b", "c"].map(|repo| format!("/repositories/w1/{repo}/pullrequests"))
            );
        }

        #[test]
        fn reviewer_query_pages_are_followed_by_page_number() {
            let mut api = api(&["w1"])
                .route(
                    "/repositories/w1/api/pullrequests?page=2&q=",
                    200,
                    a_page(vec![review_pr(13, "w1/api", SINCE)]),
                )
                .route(
                    "/repositories/w1/api/pullrequests?page=1&q=",
                    200,
                    paged(
                        a_page(vec![review_pr(12, "w1/api", TWO_DAYS_AGO)]),
                        "/anything",
                    ),
                )
                .route(
                    "/repositories/w1?",
                    200,
                    repos(vec![repo("api", TWO_DAYS_AGO)]),
                );
            let (rows, authors) = done(scan_of(api.fetch()));
            assert_eq!(rows.iter().map(|row| row.id).collect::<Vec<_>>(), [12, 13]);
            assert_eq!(authors.len(), 2);
            assert_eq!(reviewer_queries(&api.requested).len(), 2);
        }

        /// Every page names a next one, so only the bound ends the paging:
        /// each first page is sent, and [`REVIEW_EXTRA_PAGES`] more in all.
        #[test]
        fn repository_pages_past_the_first_are_bounded_across_the_scan() {
            assert_eq!(REVIEW_EXTRA_PAGES, 8);
            let endless = |slug: &str| {
                paged(
                    repos(vec![repo("a", TWO_DAYS_AGO)]),
                    &format!("/repositories/{slug}?again"),
                )
            };
            let mut api = api(&["w1", "w2"])
                .route("/repositories/w1/", 200, a_page(vec![]))
                .route("/repositories/w2/", 200, a_page(vec![]))
                .route("/repositories/w1?", 200, endless("w1"))
                .route("/repositories/w2?", 200, endless("w2"));
            done(scan_of(api.fetch()));
            let listed = listings(&api.requested);
            assert_eq!(listed.iter().filter(|slug| *slug == "w1").count(), 9);
            assert_eq!(listed.iter().filter(|slug| *slug == "w2").count(), 1);
            assert_eq!(
                reviewer_queries(&api.requested),
                ["w1", "w2"].map(|slug| format!("/repositories/{slug}/a/pullrequests")),
                "a repository a later page repeats is queried once"
            );
        }

        #[test]
        fn reviewer_query_pages_past_the_first_are_bounded_across_the_scan() {
            let mut api = api(&["w1"])
                .route(
                    "/repositories/w1/",
                    200,
                    paged(
                        a_page(vec![review_pr(12, "w1/a", TWO_DAYS_AGO)]),
                        "/anything",
                    ),
                )
                .route(
                    "/repositories/w1?",
                    200,
                    repos(vec![
                        repo("a", TWO_DAYS_AGO),
                        repo("b", TWO_DAYS_AGO),
                        repo("c", TWO_DAYS_AGO),
                    ]),
                );
            let (rows, authors) = done(scan_of(api.fetch()));
            let pages = |repo: &str| -> Vec<String> {
                api.requested
                    .iter()
                    .filter_map(|url| {
                        url.strip_prefix(&format!(
                            "{API_BASE}/repositories/w1/{repo}/pullrequests?page="
                        ))
                    })
                    .map(|rest| rest.split('&').next().unwrap().to_string())
                    .collect()
            };
            assert_eq!(pages("a"), ["1", "2", "3", "4", "5"]);
            assert_eq!(pages("b"), ["1", "2", "3", "4", "5"]);
            assert_eq!(pages("c"), ["1"], "a first page is never held back");
            assert_eq!(
                rows.len(),
                3,
                "a pull request a later page repeats is listed once"
            );
            assert_eq!(authors.len(), 3);
        }

        #[test]
        fn a_skipped_workspace_is_not_scanned() {
            let mut api = FakeApi::new()
                .scanning(NOW)
                .route(
                    "/user/workspaces",
                    200,
                    json!({ "values": [
                        { "workspace": { "slug": "w1" } },
                        { "workspace": { "slug": "w2" } }
                    ] }),
                )
                .route("/user", 200, json!({ "uuid": "{me}" }))
                .route("/workspaces/w1/pullrequests/", 200, a_page(vec![]))
                .route("/workspaces/w2/pullrequests/", 404, json!({}))
                .route("/repositories/w1?", 200, repos(vec![]));
            done(scan_of(api.fetch()));
            assert_eq!(listings(&api.requested), vec!["w1"]);
        }

        #[test]
        fn an_unreadable_workspace_or_repository_is_skipped_silently() {
            let mut api = api(&["w1", "w2"])
                .route("/repositories/w2/locked/pullrequests?", 403, json!({}))
                .route("/repositories/w2/gone/pullrequests?", 404, json!({}))
                .route(
                    "/repositories/w2/open/pullrequests?",
                    200,
                    a_page(vec![review_pr(5, "w2/open", TWO_DAYS_AGO)]),
                )
                .route("/repositories/w1?", 403, json!({}))
                .route(
                    "/repositories/w2?",
                    200,
                    repos(vec![
                        repo("locked", TWO_DAYS_AGO),
                        repo("gone", TWO_DAYS_AGO),
                        repo("open", TWO_DAYS_AGO),
                    ]),
                );
            let result = api.fetch();
            let FetchResult::Ok {
                skipped_workspaces,
                review,
                ..
            } = result
            else {
                panic!("expected an ok refresh");
            };
            assert!(skipped_workspaces.is_empty(), "nothing is named");
            let (rows, _) = done(review);
            assert_eq!(rows.iter().map(|row| row.id).collect::<Vec<_>>(), vec![5]);
        }

        #[test]
        fn rows_from_several_repositories_are_merged_newest_first() {
            let mut api = api(&["w1"])
                .route(
                    "/repositories/w1/a/pullrequests?",
                    200,
                    a_page(vec![review_pr(1, "w1/a", NINETY_DAYS_AGO)]),
                )
                .route(
                    "/repositories/w1/b/pullrequests?",
                    200,
                    a_page(vec![review_pr(2, "w1/b", TWO_DAYS_AGO)]),
                )
                .route(
                    "/repositories/w1?",
                    200,
                    repos(vec![repo("a", TWO_DAYS_AGO), repo("b", TWO_DAYS_AGO)]),
                );
            let (rows, _) = done(scan_of(api.fetch()));
            assert_eq!(
                rows.iter().map(|row| row.id).collect::<Vec<_>>(),
                vec![2, 1]
            );
        }

        #[test]
        fn a_failing_reviewer_query_ends_the_scan_but_not_the_refresh() {
            let mut api = api(&["w1"])
                .route("/repositories/w1/a/pullrequests?", 500, json!({}))
                .route(
                    "/repositories/w1?",
                    200,
                    repos(vec![repo("a", TWO_DAYS_AGO), repo("b", TWO_DAYS_AGO)]),
                );
            let scan = scan_of(api.fetch());
            assert_eq!(
                scan,
                ReviewScan::Failed {
                    failure: Request::ReviewRequests
                        .failed(UnavailableReason::HttpStatus { status: 500 }),
                    retry_after: None,
                }
            );
            assert_eq!(
                reviewer_queries(&api.requested).len(),
                1,
                "b is never queried"
            );
        }

        #[test]
        fn an_offline_repository_listing_fails_the_scan_with_its_transport_reason() {
            let mut api = api(&["w1"]).offline("/repositories/w1?");
            let ReviewScan::Failed {
                failure,
                retry_after,
            } = scan_of(api.fetch())
            else {
                panic!("expected a failed scan");
            };
            assert_eq!(failure.template, "/2.0/repositories/{workspace}");
            assert_eq!(failure.reason, UnavailableReason::Connect);
            assert_eq!(retry_after, None);
        }

        #[test]
        fn a_rate_limited_scan_carries_its_hint() {
            let reply = Ok(Reply::Status {
                status: 429,
                verdict: Verdict::RateLimited {
                    retry_after: Some(30),
                },
            });
            assert_eq!(
                scan_body(reply, Request::Repositories),
                Err(ReviewScan::Failed {
                    failure: Request::Repositories.failed(UnavailableReason::RateLimited),
                    retry_after: Some(30),
                })
            );
            assert_eq!(
                scan_body(Ok(Reply::Read("x".to_string())), Request::Repositories),
                Ok(Some("x".to_string()))
            );
        }

        #[test]
        fn an_unparseable_scan_page_fails_the_scan() {
            let mut listing = api(&["w1"]).route_raw("/repositories/w1?", 200, "nope");
            assert_eq!(scan_of(listing.fetch()), scan_failed(Request::Repositories));

            let mut query = api(&["w1"])
                .route_raw("/repositories/w1/a/pullrequests?", 200, "nope")
                .route(
                    "/repositories/w1?",
                    200,
                    repos(vec![repo("a", TWO_DAYS_AGO)]),
                );
            assert_eq!(scan_of(query.fetch()), scan_failed(Request::ReviewRequests));
            assert_eq!(
                scan_failed(Request::ReviewRequests),
                ReviewScan::Failed {
                    failure: RequestFailure::because(
                        "/2.0/repositories/{workspace}/{repo}/pullrequests",
                        UnavailableReason::UnexpectedResponse,
                    ),
                    retry_after: None,
                }
            );
        }

        #[test]
        fn an_identity_without_ids_scans_nothing() {
            let scan = scan_review_requests(
                &["w1".to_string()],
                &BTreeSet::new(),
                &BitbucketActorIdentity::default(),
                ScanInput {
                    now_unix: NOW,
                    registered: &[],
                },
                |url: &str| -> Result<Reply, TransportFailure> { panic!("sent {url}") },
            );
            assert_eq!(scan, ReviewScan::NotRun);
        }

        // ------------------------------------------------------------ the snapshot

        fn in_repo(id: u64, repo_full_name: &str) -> PullRequestSummary {
            PullRequestSummary {
                repo_full_name: repo_full_name.to_string(),
                ..row(id, 100)
            }
        }

        fn with_review(rows: Vec<PullRequestSummary>) -> BitbucketPullRequestsState {
            BitbucketPullRequestsState {
                review_requested: rows,
                ..ok_state(vec![])
            }
        }

        fn ok_with(authored: Vec<PullRequestSummary>, review: ReviewScan) -> FetchResult {
            FetchResult::Ok {
                pull_requests: authored,
                skipped_workspaces: Vec::new(),
                skipped_statuses: SkippedStatuses::default(),
                identity: identity_of("{me}", "Me"),
                review,
            }
        }

        fn scanned(rows: Vec<PullRequestSummary>) -> ReviewScan {
            ReviewScan::Done {
                rows,
                authors: Vec::new(),
            }
        }

        fn failed_scan() -> ReviewScan {
            ReviewScan::Failed {
                failure: Request::ReviewRequests.failed(UnavailableReason::Timeout),
                retry_after: None,
            }
        }

        fn ids(rows: &[PullRequestSummary]) -> Vec<u64> {
            rows.iter().map(|row| row.id).collect()
        }

        #[test]
        fn rows_lists_authored_rows_first() {
            let state = BitbucketPullRequestsState {
                review_requested: vec![row(2, 900)],
                ..ok_state(vec![row(1, 100)])
            };
            assert_eq!(
                state.rows().map(|row| row.id).collect::<Vec<_>>(),
                vec![1, 2]
            );
        }

        #[test]
        fn a_scan_replaces_the_review_rows_without_repeating_an_authored_one() {
            let prev = with_review(vec![in_repo(9, "ws/old")]);
            let next = next_state(
                &prev,
                ok_with(
                    vec![in_repo(1, "ws/repo")],
                    scanned(vec![
                        in_repo(1, "WS/Repo"),
                        in_repo(2, "ws/repo"),
                        in_repo(1, "ws/other"),
                    ]),
                ),
                NOW,
            );
            assert_eq!(ids(&next.pull_requests), vec![1]);
            assert_eq!(ids(&next.review_requested), vec![2, 1]);
            assert_eq!(next.review_requested[1].repo_full_name, "ws/other");
        }

        #[test]
        fn a_refresh_that_does_not_scan_carries_the_previous_review_rows() {
            let prev = with_review(vec![in_repo(2, "ws/repo"), in_repo(3, "ws/repo")]);
            for review in [ReviewScan::NotRun, failed_scan()] {
                let next = next_state(&prev, ok_with(vec![in_repo(3, "ws/repo")], review), NOW);
                assert_eq!(ids(&next.review_requested), vec![2]);
                assert!(!next.stale);
                assert_eq!(next.reason, None);
            }
        }

        #[test]
        fn nothing_carries_from_a_snapshot_that_was_not_ok() {
            let prev = BitbucketPullRequestsState {
                review_requested: vec![row(2, 100)],
                ..BitbucketPullRequestsState::unavailable(UnavailableReason::Timeout)
            };
            let next = next_state(&prev, ok_with(vec![], ReviewScan::NotRun), NOW);
            assert!(next.review_requested.is_empty());
        }

        #[test]
        fn review_rows_alone_are_kept_stale_after_a_failure() {
            let prev = with_review(vec![row(2, 100)]);
            let next = degrade_to_stale(&prev, UnavailableReason::Timeout);
            assert!(next.stale);
            assert_eq!(ids(&next.review_requested), vec![2]);
        }

        // ------------------------------------------------------------ adoption

        fn author(id: u64, uuid: &str) -> ReviewAuthor {
            ReviewAuthor::of_uuid("ws/repo", id, uuid)
        }

        fn adopt(handle: &BitbucketPullRequestsHandle, review: ReviewScan, token: &str) -> bool {
            adopt_refresh(
                handle,
                &watcher(),
                Some(ok_with(vec![row(1, 100)], review)),
                Some(legacy_context("ada", token)),
                Some(identity_of("{me}", "Me")),
                NOW,
            )
        }

        #[test]
        fn hidden_repositories_drop_carried_review_authors() {
            let handle = BitbucketPullRequestsHandle::new();
            let dir = tempfile::tempdir().unwrap();
            let settings = SettingsStore::load(dir.path().join("settings.json"));
            settings
                .set_repository_visibility("bitbucket/ws/repo", false)
                .unwrap();
            handle.sync_hidden(&settings);
            let other = ReviewAuthor::of_uuid("ws/other", 2, "{ana}");
            adopt(
                &handle,
                ReviewScan::Done {
                    rows: vec![in_repo(2, "ws/repo"), in_repo(2, "ws/other")],
                    authors: vec![author(2, "{dana}"), other.clone()],
                },
                "tok-a",
            );
            assert_eq!(handle.review_authors(), vec![other]);
        }

        #[test]
        fn a_scan_s_authors_are_kept_and_carried_with_its_rows() {
            let handle = BitbucketPullRequestsHandle::new();
            adopt(
                &handle,
                ReviewScan::Done {
                    rows: vec![row(2, 100)],
                    authors: vec![author(2, "{dana}")],
                },
                "tok-a",
            );
            assert_eq!(handle.review_authors(), vec![author(2, "{dana}")]);
            // The next refresh under the same credential does not scan.
            assert!(!adopt(&handle, ReviewScan::NotRun, "tok-a"));
            assert_eq!(ids(&handle.get().review_requested), vec![2]);
            assert_eq!(handle.review_authors(), vec![author(2, "{dana}")]);
            // A scan that changes only an author is adopted.
            assert!(adopt(
                &handle,
                ReviewScan::Done {
                    rows: vec![row(2, 100)],
                    authors: vec![author(2, "{erin}")],
                },
                "tok-a",
            ));
            assert_eq!(handle.review_authors(), vec![author(2, "{erin}")]);
        }

        #[test]
        fn nothing_carries_to_another_credential() {
            let handle = BitbucketPullRequestsHandle::new();
            adopt(
                &handle,
                ReviewScan::Done {
                    rows: vec![row(2, 100)],
                    authors: vec![author(2, "{dana}")],
                },
                "tok-a",
            );
            adopt(&handle, failed_scan(), "tok-b");
            assert!(handle.get().review_requested.is_empty());
            assert!(handle.review_authors().is_empty());
            assert_eq!(ids(&handle.get().pull_requests), vec![1]);
        }

        #[test]
        fn a_stale_snapshot_keeps_its_review_authors() {
            let handle = BitbucketPullRequestsHandle::new();
            adopt(
                &handle,
                ReviewScan::Done {
                    rows: vec![row(2, 100)],
                    authors: vec![author(2, "{dana}")],
                },
                "tok-a",
            );
            adopt_refresh(
                &handle,
                &watcher(),
                Some(timed_out()),
                Some(legacy_context("ada", "tok-a")),
                None,
                NOW + 1,
            );
            assert!(handle.get().stale);
            assert_eq!(handle.review_authors(), vec![author(2, "{dana}")]);
        }

        // ------------------------------------------------------------ authorisation

        fn names(id: u64) -> PullRequestReference {
            PullRequestReference {
                provider: PullRequestProvider::Bitbucket,
                owner: "WS".to_string(),
                repo: "repo".to_string(),
                number: id,
            }
        }

        fn context_row(
            identity: Option<BitbucketActorIdentity>,
            authors: Vec<ReviewAuthor>,
            id: u64,
        ) -> Option<SnapshotRow> {
            let handle = BitbucketPullRequestsHandle::new();
            handle.adopt(
                BitbucketPullRequestsState {
                    review_requested: vec![row(2, 100), row(3, 100), row(1, 100)],
                    ..ok_state(vec![row(1, 100)])
                },
                Some(legacy_context("ada", "tok-a")),
                identity,
                authors,
            );
            handle.authorisation_context(&names(id)).unwrap().row
        }

        #[test]
        fn a_review_requested_row_is_trusted_with_its_author_s_uuid() {
            let authors = vec![ReviewAuthor {
                repo_full_name: "ws/REPO".to_string(),
                id: 2,
                uuid: Some("{dana}".to_string()),
                account_id: Some("dana-acct".to_string()),
            }];
            assert_eq!(
                context_row(Some(identity_of("{me}", "Me")), authors.clone(), 2),
                Some(SnapshotRow::Trusted {
                    provenance: RowProvenance::ReviewRequested,
                    author: Some("{dana}".to_string()),
                })
            );
            // An actor going by account id is compared by account id.
            let by_account = BitbucketActorIdentity {
                account_id: Some("me-acct".to_string()),
                ..BitbucketActorIdentity::default()
            };
            assert_eq!(
                context_row(Some(by_account), authors.clone(), 2),
                Some(SnapshotRow::Trusted {
                    provenance: RowProvenance::ReviewRequested,
                    author: Some("dana-acct".to_string()),
                })
            );
            // No stable actor: listed, trusted by nothing.
            assert_eq!(context_row(None, authors, 2), Some(SnapshotRow::Untrusted));
        }

        #[test]
        fn a_review_row_without_its_author_s_id_has_no_author() {
            let other_row = vec![ReviewAuthor::of_uuid("ws/repo", 2, "{dana}")];
            assert_eq!(
                context_row(Some(identity_of("{me}", "Me")), other_row, 3),
                Some(SnapshotRow::Trusted {
                    provenance: RowProvenance::ReviewRequested,
                    author: None,
                })
            );
        }

        #[test]
        fn an_authored_row_stays_authored_whatever_else_lists_it() {
            let authors = vec![ReviewAuthor::of_uuid("ws/repo", 1, "{dana}")];
            assert_eq!(
                context_row(Some(identity_of("{me}", "Me")), authors, 1),
                Some(SnapshotRow::Trusted {
                    provenance: RowProvenance::Authored,
                    author: None,
                })
            );
        }

        // ------------------------------------------------------------ the loop's steps

        #[test]
        fn a_scan_failure_is_written_once_per_reason() {
            let mut log = FailureLog::default();
            let mut lines = Vec::new();
            let failing = |status: u16| {
                ok_with(
                    vec![],
                    ReviewScan::Failed {
                        failure: Request::ReviewRequests
                            .failed(UnavailableReason::HttpStatus { status }),
                        retry_after: None,
                    },
                )
            };
            for result in [
                failing(500),
                failing(500),
                ok_with(vec![], ReviewScan::NotRun),
                failing(500),
                failing(502),
                ok_with(vec![], scanned(vec![])),
                failing(502),
            ] {
                log.observe(&result, |line| lines.push(line.to_string()));
            }
            assert_eq!(lines.len(), 3, "{lines:?}");
            assert!(lines[0].contains("GET /2.0/repositories/{workspace}/{repo}/pullrequests"));
            assert!(lines[0].contains("500"));
            assert!(lines[1].contains("502"));
            assert!(lines[2].contains("502"));
        }

        #[test]
        fn a_scan_is_due_every_twenty_minutes_or_interval() {
            // Ahead of the clock, so subtracting never passes its origin.
            let now = Instant::now() + Duration::from_secs(7_200);
            let ago = |secs: u64| now.checked_sub(Duration::from_secs(secs));
            let two_minutes = Duration::from_secs(120);
            assert!(scan_due(None, true, two_minutes, now));
            assert!(!scan_due(ago(1_199), true, two_minutes, now));
            assert!(scan_due(ago(1_200), true, two_minutes, now));
            assert!(scan_due(ago(1), false, two_minutes, now));
            let half_an_hour = Duration::from_secs(1_800);
            assert!(!scan_due(ago(1_799), true, half_an_hour, now));
            assert!(scan_due(ago(1_800), true, half_an_hour, now));
        }

        #[test]
        fn rows_carry_only_from_a_fresh_snapshot_under_the_same_credential() {
            let handle = BitbucketPullRequestsHandle::new();
            let a = legacy_context("ada", "tok-a");
            assert!(!carries(&handle, &a), "a disabled snapshot carries nothing");
            handle.set_with_context(ok_state(vec![]), Some(a.clone()), None);
            assert!(carries(&handle, &a));
            assert!(!carries(&handle, &legacy_context("ada", "tok-b")));
            handle.set_with_context(
                degrade_to_stale(&ok_state(vec![row(1, 1)]), UnavailableReason::Timeout),
                Some(a.clone()),
                None,
            );
            assert!(!carries(&handle, &a));
        }

        #[test]
        fn only_a_finished_scan_resets_its_timer_and_a_failed_one_clears_it() {
            let now = Instant::now();
            let earlier = now.checked_sub(Duration::from_secs(60));
            let after =
                |result: Option<FetchResult>| last_scan_after(earlier, result.as_ref(), now);
            assert_eq!(after(Some(ok_with(vec![], scanned(vec![])))), Some(now));
            assert_eq!(after(Some(ok_with(vec![], failed_scan()))), None);
            assert_eq!(after(Some(ok_with(vec![], ReviewScan::NotRun))), earlier);
            assert_eq!(after(Some(timed_out())), earlier);
            assert_eq!(after(None), earlier);
        }

        #[test]
        fn a_rate_limited_scan_sets_the_deadline_as_a_refresh_does() {
            let limited = |retry_after| FetchResult::RateLimited {
                retry_after,
                failure: Request::User.failed(UnavailableReason::RateLimited),
            };
            assert_eq!(rate_limit_hint(Some(&limited(Some(30)))), Some(Some(30)));
            assert_eq!(rate_limit_hint(Some(&limited(None))), Some(None));
            let scan_limited = ok_with(
                vec![],
                ReviewScan::Failed {
                    failure: Request::Repositories.failed(UnavailableReason::RateLimited),
                    retry_after: Some(5),
                },
            );
            assert_eq!(rate_limit_hint(Some(&scan_limited)), Some(Some(5)));
            assert_eq!(rate_limit_hint(Some(&ok_with(vec![], failed_scan()))), None);
            assert_eq!(
                rate_limit_hint(Some(&ok_with(vec![], ReviewScan::NotRun))),
                None
            );
            assert_eq!(rate_limit_hint(Some(&timed_out())), None);
            assert_eq!(rate_limit_hint(None), None);
        }
    }
}
