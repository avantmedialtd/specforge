//! The headless application service shared by both frontends.
//!
//! `AppService` owns the stateful handles (registry, settings, presentation,
//! activity log, watcher) and exposes the read surface both the Tauri shell and
//! the terminal frontend render. The orchestration that previously lived behind
//! `#[tauri::command]` in the shell — most importantly the ~270-line dashboard
//! assembly — lives here as plain methods, so it is callable in-process by
//! either frontend and reachable from `cargo test`.

use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex};

use openspec_core::{
    build_backfill, change_lifecycle_checked, commit_activity_with_authors, commit_base,
    commit_file_blobs, commit_file_diff, commit_file_list, commit_log, commit_log_authored_checked,
    commit_patch, compute_dashboard, compute_garden, compute_progress, day_axis,
    detect_candidate_identities, eager_by_lines, event_is_me, first_identity, git_common_dir,
    group_archived_rows, group_workspace_file_rows, identity_probe_paths, is_me, is_object_id,
    layout_commit_graph, list_archived_summaries, local_today, mark_divergent_rows, markdown_files,
    parse_artifact_status, parse_proposal_title, register_unlocked, sort_plots,
    task_completion_history, today_str, walk_markdown_files, worktree_list, ActivityLog,
    ArchiveScope, ArchivedChangeRow, ArchivedChangeSummary, ArtifactStatus, Author, CacheEvent,
    ChangeData, ChangeLifecycle, CommitActivityCache, CommitGraph, CommitReadError, DashboardData,
    DiffContent, DiffFile, DocumentKey, DocumentWatcher, FileScope, FileStatus, GardenCache,
    IdentityConfig, LifecycleCache, PaletteColor, PresentationKey, RegisteredWorkspace, RepoId,
    WatcherManager, WorkspaceFileRow, WorkspaceGarden, WorkspaceOrigin, WorkspacePresentationStore,
    WorkspaceRegistry, WorkspaceView,
};
use serde::Serialize;
use tokio::sync::broadcast;

use crate::bitbucket::{BitbucketLimits, BitbucketPullRequestsHandle, BitbucketPullRequestsState};
use crate::chatgpt_quota::{ChatGptQuotaHandle, ChatGptQuotaState};
use crate::credential_store::ResolvedCredentialContext;
use crate::events::{
    PullRequestProvider, PullRequestProviderChangedPayload, ReviewFileGroupsChangedPayload,
    ReviewSkipPatternsChangedPayload, ServiceNotice,
};
use crate::github::{GithubLimits, GithubPullRequestsHandle, GithubPullRequestsState};
use crate::proxy::ProxyConfigView;
use crate::pull_request_cache::{FileAnswer, FileChanged, PullRequestDetails};
use crate::pull_request_content_images::{
    read_content_image, ContentImageFailure, ContentImageIo, ContentImageLimits,
    LiveContentImageIo, PullRequestContentImageOutcome,
};
use crate::pull_request_detail::{
    listed_row, openable_link, CachedFile, ImageSide, ImageVersions, PullRequestDetail,
    PullRequestDetailOutcome, PullRequestFileOutcome, PullRequestImageOutcome,
    PullRequestReference, ReadEnd,
};
use crate::pull_request_read::{
    file_failure, image_failure, now_unix, provider_enabled, read_pull_request,
    read_pull_request_file, read_pull_request_image, DetailIo, LiveIo, ReadContext,
};
use crate::quota::{ClaudeQuotaState, QuotaHandle};
use crate::review_action_store::{new_record_id, reference_key, ReviewActionStore};
use crate::review_actions;
use crate::review_groups::{self, FileGroupsOutcome, ReviewFileGroup};
use crate::review_progress::{self, Lists, ReviewProgress, ReviewProgressStore, ReviewWrite};
use crate::review_skip::{ReviewSkipPatterns, SkipPatternsOutcome, SkipRule};
use crate::settings::{
    Appearance, FileFilter, PrContentLoading, PrContentPreference, SettingsLoad, SettingsStore,
};
use openspec_core::config_file::preserve_corrupt_config;

/// The GitHub submit event one frozen decision is sent as, and the event a
/// state read must name for that submission to be this operation's.
fn github_submit_event(
    decision: review_actions::ReviewDecision,
) -> crate::github_review::SubmitEvent {
    use crate::github_review::SubmitEvent;
    match decision {
        review_actions::ReviewDecision::Comment => SubmitEvent::Comment,
        review_actions::ReviewDecision::Approve => SubmitEvent::Approve,
        review_actions::ReviewDecision::RequestChanges => SubmitEvent::RequestChanges,
    }
}

/// Why a review GitHub reports submitted as another event than the frozen
/// decision is not recorded as this operation's submission: it was
/// submitted some other way, as on github.com, and the receipt must not
/// claim the confirmed decision was applied.
const SUBMITTED_OTHERWISE: &str =
    "the review was submitted with another decision than the confirmed one, outside SpecForge";

/// Whether `detail` is the read of exactly `basis`'s commits — the check the
/// gate made through the cache a moment earlier, repeated under the cache
/// lock that hands the detail to a validation.
fn detail_is_on(
    detail: &crate::pull_request_detail::PullRequestDetail,
    basis: &review_actions::CommitBasis,
) -> bool {
    detail.head_commit == basis.head && detail.base_commit == basis.base
}

/// The frozen items of an acting boundary — a freeze, an operation's run
/// gate — as the capability grammar reads them: one carried input per item,
/// a placed one asserting its kind's capability, an unplaced one nothing
/// (and a non-frozen draft never carries one, submission being otherwise
/// ineligible).
fn carried_inputs(items: &[review_actions::DraftItem]) -> Vec<review_actions::DraftItemInput> {
    items
        .iter()
        .map(|item| review_actions::DraftItemInput::Carried { item: item.clone() })
        .collect()
}

/// The capabilities one edit directly asserts: its decision, and one entry
/// for each kind of content it carries — a new inline item or a carried
/// placed one, a new reply or a carried placed one; a carried unplaced item
/// asserts no placement and so no capability (`pull-request-actions`: *Draft
/// Items and Decisions Are Explicit and Valid*): the service validates the
/// selected operation against current capabilities, not trusting hidden or
/// disabled controls.
fn wanted_capabilities(
    decision: review_actions::ReviewDecision,
    items: &[review_actions::DraftItemInput],
) -> Vec<review_actions::ReviewCapabilityName> {
    use review_actions::{DraftItem, DraftItemInput};
    let mut wanted = vec![match decision {
        review_actions::ReviewDecision::Comment => review_actions::ReviewCapabilityName::Comment,
        review_actions::ReviewDecision::Approve => review_actions::ReviewCapabilityName::Approve,
        review_actions::ReviewDecision::RequestChanges => {
            review_actions::ReviewCapabilityName::RequestChanges
        }
    }];
    // A new item asserts its kind's placement; a carried item asserts it
    // only while it is still placed — an unplaced one asserts nothing.
    let inline = |input: &DraftItemInput| match input {
        DraftItemInput::NewInline { .. } => true,
        DraftItemInput::NewReply { .. } => false,
        DraftItemInput::Carried { item } => matches!(item, DraftItem::PlacedInline { .. }),
    };
    let reply = |input: &DraftItemInput| match input {
        DraftItemInput::NewReply { .. } => true,
        DraftItemInput::NewInline { .. } => false,
        DraftItemInput::Carried { item } => matches!(item, DraftItem::PlacedReply { .. }),
    };
    if items.iter().any(inline) {
        wanted.push(review_actions::ReviewCapabilityName::InlineComment);
    }
    if items.iter().any(reply) {
        wanted.push(review_actions::ReviewCapabilityName::Reply);
    }
    wanted
}

/// A store failure as a draft-mutation refusal: the corruption boundary
/// stays its own kind, and every local failure — a lock, a read, a write,
/// a flush or an invariant — rides with the store's own worded failure.
fn draft_refusal(
    failure: crate::review_action_store::ActionStoreFailure,
) -> review_actions::DraftMutationRefusal {
    match failure {
        crate::review_action_store::ActionStoreFailure::Corrupt(reason) => {
            review_actions::DraftMutationRefusal::StoreCorrupt { reason }
        }
        crate::review_action_store::ActionStoreFailure::Local(reason) => {
            review_actions::DraftMutationRefusal::StoreFailure { reason }
        }
    }
}

/// The progress layer's heatmap / streak window — 53 weeks of local calendar
/// days, so
/// the contribution grid reads as a full-year GitHub-style band. Bounded.
pub const DASHBOARD_HEATMAP_WINDOW_DAYS: u64 = 371;
/// How many commits per repo the garden reads before filtering to today.
const GARDEN_COMMIT_LIMIT: usize = 500;
/// Bounded window for the one-time git backfill of historical achievements.
/// Matches the heatmap window so a year of contribution cells has data to show.
const BACKFILL_SINCE: &str = "54 weeks ago";
/// Debounce for the filesystem watcher.
const WATCH_DEBOUNCE_MS: u64 = 200;
/// Size cap for a workspace file browser read — defensive; markdown this
/// large would drown the renderer anyway.
const MAX_WORKSPACE_FILE_BYTES: u64 = 5 * 1024 * 1024;
/// How many service notices a lagging subscriber may fall behind by before it
/// skips some. A notice only asks a view to re-read, so a skipped one costs a
/// stale view until the next.
const NOTICE_CHANNEL_CAPACITY: usize = 64;
/// How many review-action invalidations a lagging native subscriber may
/// fall behind by before the channel drops events for it. An invalidation
/// tells a window its state is stale — a receiver that misses events still
/// re-reads on mount — so the budget is small, like the notices'.
const ACTION_NOTICE_CHANNEL_CAPACITY: usize = 64;

/// The path guard shared by the workspace-file read and the document watch —
/// the *where within a root* half of the browsing contract, applied on top of
/// (never instead of) the registry authorisation that decides *which* roots
/// may be reached at all.
///
/// Rejects absolute paths and `..` components lexically, resolves the path
/// under `root`, requires the result to stay under the canonical root — which
/// is what catches a symlink escape — and requires a case-insensitive `.md`
/// extension.
///
/// The resolved path is **not** required to exist. A read adds that check
/// itself; a document watch must not, because a reader keeps watching a
/// document that has been deleted and may reappear, which is the whole reason
/// the guard is shared rather than duplicated: the two callers differ in
/// exactly one rule, and every other rule now has one definition.
fn guard_workspace_document(root: &Path, rel_path: &str) -> Result<PathBuf, String> {
    let rel = Path::new(rel_path);
    if rel.is_absolute() {
        return Err("path must be relative".to_string());
    }
    if rel.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err("path must not contain `..`".to_string());
    }

    let root_canonical =
        openspec_core::canonicalize(root).map_err(|e| format!("workspace root not found: {e}"))?;
    let resolved = openspec_core::canonicalize_existing_prefix(&root.join(rel));
    if !resolved.starts_with(&root_canonical) {
        return Err("path escapes workspace".to_string());
    }
    let has_md_extension = resolved
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("md"));
    if !has_md_extension {
        return Err("only .md files can be read".to_string());
    }
    Ok(resolved)
}

/// The developer-identity payload for the Settings → Identity section: the saved
/// configuration and the distinct git identities detected across registered
/// workspaces, offered as alias suggestions. Lives here (rather than behind a
/// `#[tauri::command]`) so every frontend — the shell, the terminal UI, and the
/// web server — returns the identical shape.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IdentityInfo {
    pub config: IdentityConfig,
    pub candidates: Vec<Author>,
}

/// One artifact read: its markdown together with when the file it came from was
/// last written.
///
/// The two travel together because they must describe the *same* read. Resolved
/// by two separate calls, a body and a modification time could be taken at
/// different instants and nothing in either signature would say they had to
/// match — so the frontend could pair fresh bytes with a stale time, or the
/// reverse, and never know.
///
/// `modified_at` is unix seconds, the encoding `ChangeInstance::modified_at`
/// already uses, so the frontend holds one time representation rather than two.
///
/// It is `None` — never a fabricated epoch — when the filesystem reports no
/// usable modification time. The read as a whole still succeeds, because the
/// artifact is perfectly displayable without one; the caller renders no label
/// rather than rendering 1970, which would state a falsehood in exactly the
/// confident tone it states facts.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtifactRead {
    pub body: String,
    pub modified_at: Option<u64>,
}

/// One provider's resolved review credential, kept whole through the gate
/// so the request that follows it carries exactly the token the gate
/// authorised. It never enters a wire type, a notice or the journal.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum ReviewCredential {
    Github(crate::credential_store::GithubCredential),
    Bitbucket(crate::credential_store::BitbucketCredential),
}

impl ReviewCredential {
    fn context(&self) -> &ResolvedCredentialContext {
        match self {
            Self::Github(credential) => credential.context(),
            Self::Bitbucket(credential) => credential.context(),
        }
    }
}

/// What one whole pending-state pass proved about the operation's own
/// GitHub review. `Stopped` means the run already paused with its reason.
enum PendingLook {
    /// The operation's exactly owned, currently pending review.
    Found(crate::github_review::PendingReview),
    /// No pending review is this operation's.
    Absent,
    /// The read could not prove either way; the operation is paused.
    Stopped,
}

/// What one bounded marker hunt proved. `Found` is one comment carrying the
/// marker exactly once; `Absent` only follows a connection read whole;
/// everything else is no proof and no retry.
enum MarkerLook {
    Found(String),
    Absent,
    Ambiguous,
    Uncertain,
    RateLimited,
    Permission(crate::review_action_io::CredentialRefused),
    Refused(review_actions::BlockedReason),
}

/// What the read before Resume repeats a step decided: write it, it had
/// already landed and is now confirmed, or the run stopped paused.
enum Recheck {
    Write,
    Confirmed,
    Stopped,
}

/// How one abandonment's provider cleanup ended: the pending review is gone,
/// or it may remain and the receipt says so.
enum CleanupEnd {
    Clean,
    Remains {
        reason: String,
    },
    /// The review is not pending because it was submitted, not deleted:
    /// published on GitHub, perhaps by a submit whose answer was lost or on
    /// github.com. The receipt names it rather than calling it cleaned up.
    Submitted {
        review_id: String,
        decision: Option<review_actions::ReviewDecision>,
    },
}

// --------------------------------------------------- request authorities
//
// Every request the runner sends is cleared here, immediately before its
// one header is written: fresh durable credential resolution and the
// identity-only request gate (enabled provider, current snapshot read
// under that fingerprint, listed trusted row, stamped fingerprint and
// actor). Commits and capabilities are not re-asserted per request — the
// operation's own guards hold those — but a replaced credential or actor
// stops the request before it is sent.

/// One GitHub request's clearance, answering the token of the exact
/// resolution it authorised.
struct GithubRequestAuthority<'a> {
    service: &'a AppService,
    reference: PullRequestReference,
    stamp: crate::review_action_store::ActionAuthorisationStamp,
}

impl crate::review_action_io::GithubAuthority for GithubRequestAuthority<'_> {
    fn clear_to_send(&self) -> Result<String, review_actions::BlockedReason> {
        let (resolved, state) = self.service.review_resolution(&self.reference);
        review_actions::authorise_request(&state, &self.stamp)?;
        match resolved {
            Some(ReviewCredential::Github(credential)) => Ok(credential.token().to_string()),
            _ => Err(review_actions::BlockedReason::LegacyCredential),
        }
    }
}

/// One BitBucket request's clearance, answering the username and API
/// token of the exact resolution it authorised.
struct BitbucketRequestAuthority<'a> {
    service: &'a AppService,
    reference: PullRequestReference,
    stamp: crate::review_action_store::ActionAuthorisationStamp,
}

impl crate::review_action_io::BitbucketAuthority for BitbucketRequestAuthority<'_> {
    fn clear_to_send(&self) -> Result<(String, String), review_actions::BlockedReason> {
        let (resolved, state) = self.service.review_resolution(&self.reference);
        review_actions::authorise_request(&state, &self.stamp)?;
        match resolved {
            Some(ReviewCredential::Bitbucket(credential)) => Ok((
                credential.username().to_string(),
                credential.api_token().to_string(),
            )),
            _ => Err(review_actions::BlockedReason::LegacyCredential),
        }
    }
}

// --------------------------------------------------- the runner's vocabulary
//
// The small provider-neutral readings the runner below shares: what one
// whole pending-state pass proved about the operation's own review, what
// one bounded marker hunt proved, and how a cleanup ended. None of them
// is persisted; each is rebuilt from a fresh read.

/// The canonical position of the first step a run may attempt: the
/// resumed step's own index, or the beginning for an initial run.
fn step_position(
    steps: &[review_actions::LedgerStep],
    start: Option<&review_actions::LedgerStep>,
) -> usize {
    start
        .and_then(|start| steps.iter().position(|step| step == start))
        .unwrap_or(0)
}

/// One step's settled or unsettled outcome, as the journal holds it now.
fn ledger_outcome(
    operation: &crate::review_action_store::ActionOperation,
    step: &review_actions::LedgerStep,
) -> Option<review_actions::LedgerOutcome> {
    operation
        .ledger
        .iter()
        .find(|entry| &entry.step == step)
        .map(|entry| entry.outcome.clone())
}

/// The frozen draft's item by its backend UUID.
fn frozen_item<'a>(
    draft: &'a review_actions::ReviewDraft,
    item_id: &str,
) -> Option<&'a review_actions::DraftItem> {
    draft.items.iter().find(|item| match item {
        review_actions::DraftItem::PlacedInline { id, .. }
        | review_actions::DraftItem::UnplacedInline { id, .. }
        | review_actions::DraftItem::PlacedReply { id, .. }
        | review_actions::DraftItem::UnplacedReply { id, .. } => id == item_id,
    })
}

/// One item's frozen prose, exactly as the reviewer entered it.
fn item_body(item: &review_actions::DraftItem) -> &str {
    match item {
        review_actions::DraftItem::PlacedInline { body, .. }
        | review_actions::DraftItem::UnplacedInline { body, .. }
        | review_actions::DraftItem::PlacedReply { body, .. }
        | review_actions::DraftItem::UnplacedReply { body, .. } => body,
    }
}

/// The marker one step's write carries: an item marker for content, the
/// summary's own item marker for a BitBucket summary, and none for the
/// decision, which carries no body.
fn step_marker(operation_id: &str, step: &review_actions::LedgerStep) -> Option<String> {
    match step {
        review_actions::LedgerStep::InlineComment { item }
        | review_actions::LedgerStep::Reply { item } => {
            Some(crate::github_review::item_marker(operation_id, item))
        }
        review_actions::LedgerStep::Summary => {
            Some(crate::github_review::item_marker(operation_id, "summary"))
        }
        review_actions::LedgerStep::Decision => None,
    }
}

/// What one marked pending review's contents must be for this
/// operation's ledger: the operation marker, the stamped actor, and one
/// expectation per content step, carrying the provider id the ledger
/// already recorded for it.
fn github_expectations(
    operation: &crate::review_action_store::ActionOperation,
) -> crate::github_review::LedgerExpectations {
    use crate::github_review as gh;
    use review_actions::{LedgerOutcome, LedgerStep};

    let items = review_actions::operation_steps(&operation.frozen_draft, true)
        .into_iter()
        .filter_map(|step| match &step {
            LedgerStep::InlineComment { item } | LedgerStep::Reply { item } => {
                let provider_id = operation
                    .ledger
                    .iter()
                    .find(|entry| entry.step == step)
                    .and_then(|entry| match &entry.outcome {
                        LedgerOutcome::Confirmed { provider_id } => provider_id.clone(),
                        _ => None,
                    });
                Some(gh::LedgerExpectation {
                    marker: gh::item_marker(&operation.id, item),
                    provider_id,
                })
            }
            LedgerStep::Summary | LedgerStep::Decision => None,
        })
        .collect();
    gh::LedgerExpectations {
        operation_marker: gh::operation_marker(&operation.id),
        actor: operation.stamp.actor.clone(),
        items,
    }
}

/// Whether one pending review's comments are exactly the expectations'
/// content, whole or nothing to own.
fn github_comments_within(
    review: &crate::github_review::PendingReview,
    expectations: &[crate::github_review::LedgerExpectation],
) -> bool {
    crate::github_review::comments_within(review, expectations)
}

/// What one bounded hunt for one item marker proved inside one pending
/// review: exactly one comment carrying it, none in a complete
/// connection, or nothing a run may trust.
fn review_marker(review: &crate::github_review::PendingReview, marker: &str) -> MarkerLook {
    use crate::github_review::{occurrences, Occurrences};

    let mut found: Option<String> = None;
    for comment in &review.comments.nodes {
        match occurrences(&comment.body, marker) {
            Occurrences::None => {}
            Occurrences::One => {
                if found.replace(comment.id.clone()).is_some() {
                    return MarkerLook::Ambiguous;
                }
            }
            Occurrences::Ambiguous => return MarkerLook::Ambiguous,
        }
    }
    match found {
        // A duplicate may sit on a page this read did not reach.
        Some(id) if review.comments.next.is_none() => MarkerLook::Found(id),
        Some(_) => MarkerLook::Uncertain,
        None if review.comments.next.is_none() => MarkerLook::Absent,
        None => MarkerLook::Uncertain,
    }
}

/// The stateful "brain" shared by the frontends. Cheaply cloneable — every
/// field is an `Arc`/handle that shares its state, so clones observe the same
/// registry, settings, cache, and watcher.
#[derive(Clone)]
pub struct AppService {
    pub registry: Arc<Mutex<WorkspaceRegistry>>,
    pub settings: Arc<SettingsStore>,
    pub presentation: Arc<Mutex<WorkspacePresentationStore>>,
    pub activity: Arc<ActivityLog>,
    pub watcher: WatcherManager,
    /// Per-document filesystem watches, one per document some surface is
    /// currently displaying. Deliberately separate from `watcher`, which is
    /// scoped to `openspec/changes/` and keeps the change cache fresh; this
    /// one keeps an *open document* fresh wherever in the workspace it lives.
    /// See [`openspec_core::document_watch`].
    pub documents: DocumentWatcher,
    /// Latest opt-in Claude usage-quota snapshot, written by the quota poller
    /// and read by both frontends. `Disabled` until the poller runs with the
    /// feature enabled.
    pub quota: QuotaHandle,
    /// Latest opt-in ChatGPT usage-quota snapshot, written by the ChatGPT
    /// quota poller and read by both frontends. `Disabled` until the poller
    /// runs with the feature enabled. A twin of `quota` — see
    /// `chatgpt_quota.rs`.
    pub chatgpt_quota: ChatGptQuotaHandle,
    /// Latest opt-in BitBucket pull-request snapshot, written by the
    /// pull-request poller and read by the desktop app and the browser skin.
    /// `Disabled` until the poller runs with the feature enabled. See
    /// `bitbucket.rs`.
    pub bitbucket: BitbucketPullRequestsHandle,
    /// Latest opt-in GitHub pull-request snapshot, written by the GitHub poller
    /// and read by the desktop app and the browser skin. `Disabled` until the
    /// poller runs with the feature enabled. A twin of `bitbucket` — see
    /// `github.rs`.
    pub github: GithubPullRequestsHandle,
    /// BitBucket's limits — its rate-limit deadline, its hourly detail budget
    /// and its detail reads in flight — shared by its poller and the
    /// pull-request viewer's detail reads. They are the provider's: nothing
    /// resets them, not even disabling it or saving its credential. See
    /// `pull_request_limits.rs`.
    pub bitbucket_limits: BitbucketLimits,
    /// GitHub's limits, the twin of `bitbucket_limits`, with a GraphQL and a
    /// REST deadline.
    pub github_limits: GithubLimits,
    /// The pull-request viewer's detail cache, its reads in flight, and each
    /// provider's credential generation. See `pull_request_cache.rs`.
    pub(crate) pull_request_details: PullRequestDetails,
    /// Independent public-image limits. Never replaced by preference/provider
    /// toggles or credential changes, and shared by all clones/transports.
    content_image_limits: ContentImageLimits,
    /// Keep successful saves and their notices in the same order.
    pr_content_updates: Arc<Mutex<()>>,
    /// `review-progress.json`, the files the reader marked viewed. See
    /// `review_progress.rs`.
    pub(crate) review_store: Arc<ReviewProgressStore>,
    /// `pull-request-actions.json`, the review drafts' and review-operation
    /// journals' durable store, of which this service is the sole owner: no
    /// reader, eviction or other store ever touches that file. See
    /// `review_action_store.rs`.
    pub action_store: Arc<ReviewActionStore>,
    /// The service's own broadcast of [`ServiceNotice`]s: state no
    /// `CacheEvent` describes, which every window and every served tab of this
    /// service must hear whichever transport changed it. See
    /// [`Self::subscribe_notices`].
    notices: broadcast::Sender<ServiceNotice>,
    /// The review-action invalidation broadcast: a separate channel, not a
    /// [`ServiceNotice`], that the desktop's review windows and every served
    /// tab hear. Each invalidation carries the canonical reference plus a
    /// revision or phase — nothing else. See
    /// [`Self::subscribe_action_notices`].
    action_notices: broadcast::Sender<review_actions::ActionInvalidation>,
    /// Per-repository cache of mined [`openspec_core::ChangeLifecycle`] data
    /// (see `openspec_core::LifecycleCache`), so `dashboard()` and the
    /// first-launch backfill mine a repository's history at most once per
    /// change to it rather than once per fetch. Kept correct by
    /// [`Self::spawn_lifecycle_cache_invalidator`], installed by
    /// [`Self::bootstrap`], which invalidates a repository's entry on
    /// `CacheEvent::GraphChanged`.
    pub lifecycle_cache: LifecycleCache,
    /// Per-repository cache of the year-long commit walk backing the heatmap and
    /// streak. Invalidated by the same `GraphChanged` signal as
    /// `lifecycle_cache`, in the same subscriber.
    pub commit_activity_cache: CommitActivityCache,
    /// Per-repository cache of the raw commit list behind the commit garden,
    /// so a garden fetch with no history move runs no git (`commit-garden`:
    /// *Commit Mining At Most Once Per History Change*). Invalidated and
    /// evicted alongside the two caches above; see [`garden_plots`] for what
    /// is still computed on every fetch.
    pub garden_cache: GardenCache,
    /// The review operation runner's transport, the real one unless a test
    /// injects a scripted one. Never a provider capability: the runner's
    /// authorities still clear every request under current state.
    #[cfg(test)]
    pub(crate) action_io: Arc<Mutex<Option<Arc<dyn crate::review_action_io::ActionIo>>>>,
    /// The pull requests whose completed submission asked for an ordinary
    /// detail refresh. Production schedules that read itself; tests take the
    /// references and perform the read deterministically.
    #[cfg(test)]
    pub(crate) scheduled_refreshes: Arc<Mutex<Vec<PullRequestReference>>>,
}

/// Loads `presentation.json` for [`AppService::bootstrap`] without ever
/// letting a damaged file be overwritten by an empty store
/// (`workspace-registry`: *Presentation Store Saves Atomically and Survives
/// Damage*). A file that does not parse is moved aside to a `.corrupt-<n>`
/// backup and the store starts empty. A file that cannot be read — or could
/// not be moved aside — is left in place and the store refuses every save.
fn load_presentation(path: PathBuf) -> WorkspacePresentationStore {
    let err = match WorkspacePresentationStore::load(path.clone()) {
        Ok(store) => return store,
        Err(err) => err,
    };
    let problem = if err.kind() == std::io::ErrorKind::InvalidData {
        if let Some(backup) = preserve_corrupt_config(&path) {
            eprintln!(
                "specforge: could not parse {} ({err}); preserved it as {} and starting with no workspace display names, colours or disabled rows",
                path.display(),
                backup.display()
            );
            return WorkspacePresentationStore::new(path);
        }
        format!("it does not parse ({err}) and could not be moved aside")
    } else {
        err.to_string()
    };
    eprintln!(
        "specforge: could not read {} ({problem}); starting with no workspace display names, colours or disabled rows and leaving the file untouched",
        path.display()
    );
    let reason = format!(
        "{} could not be read at startup ({problem}); SpecForge will not save over it",
        path.display()
    );
    WorkspacePresentationStore::refusing_saves(path, reason)
}

impl AppService {
    /// The runner's transport: the real one, unless this process is a test
    /// that scripted another. Cloned per run, never held across one.
    fn review_action_io(&self) -> Arc<dyn crate::review_action_io::ActionIo> {
        #[cfg(test)]
        if let Some(io) = self.action_io.lock().unwrap().as_ref() {
            return Arc::clone(io);
        }
        Arc::new(crate::review_action_io::LiveActionIo)
    }

    /// Injects the scripted transport for this service's operation runs.
    #[cfg(test)]
    pub(crate) fn set_action_io_for_tests(&self, io: Arc<dyn crate::review_action_io::ActionIo>) {
        *self.action_io.lock().unwrap() = Some(io);
    }

    /// The completed submissions whose ordinary detail read this test chose
    /// to perform itself, drained once.
    #[cfg(test)]
    pub(crate) fn take_scheduled_refreshes(&self) -> Vec<PullRequestReference> {
        std::mem::take(&mut *self.scheduled_refreshes.lock().unwrap())
    }

    /// Build the service against an application config directory: load the
    /// persisted stores, construct the watcher, and seed first-run defaults
    /// (the developer identity). Does **not** start
    /// watching any workspace yet — call [`AppService::populate`] for that, so a
    /// caller can subscribe to the event stream before the populate burst.
    pub fn bootstrap(config_dir: PathBuf) -> Self {
        std::fs::create_dir_all(&config_dir).ok();

        let workspaces_path = config_dir.join("workspaces.json");
        let settings_path = config_dir.join("settings.json");
        let presentation_path = config_dir.join("presentation.json");
        // So does the pull-request viewer's review progress, for the same
        // reason: it is the reader's own state, never a workspace's or a
        // provider's.
        let review_progress_path = config_dir.join("review-progress.json");
        // The review actions' journal, whose sole owner this service is and
        // whose reads and writes are all in `review_action_store.rs`.
        let action_store_path = config_dir.join("pull-request-actions.json");

        let registry = match WorkspaceRegistry::load(workspaces_path.clone()) {
            Ok(reg) => reg,
            Err(err) => {
                // A corrupt registry must never be silently erased. Move the
                // unreadable file aside to a backup so the user's workspaces stay
                // recoverable, then start empty. Without this, the next
                // register/unregister would overwrite the corrupt file with `{}`
                // and lose every registered workspace.
                //
                // If the move fails, the file stays in place and the next
                // registry save still overwrites it: the registry has no
                // refusing mode yet (a recorded follow-up in this change's
                // design.md), so the log at least says so.
                match preserve_corrupt_config(&workspaces_path) {
                    Some(backup) => eprintln!(
                        "specforge: could not read {} ({err}); preserved it as {} and starting with an empty registry",
                        workspaces_path.display(),
                        backup.display()
                    ),
                    None => eprintln!(
                        "specforge: could not read {} ({err}) and could not move it aside; starting with an empty registry, and the next registration will overwrite it",
                        workspaces_path.display()
                    ),
                }
                WorkspaceRegistry::new(workspaces_path)
            }
        };
        let settings = Arc::new(SettingsStore::load(settings_path.clone()));
        // Before anything can send a request: the stored proxy setting
        // becomes the process's posture, and its line is written.
        crate::proxy::apply(settings.use_env_proxy());
        // The store has already acted on what it found (moved a file that did
        // not parse aside, or refuses to save over one it could not read); all
        // that is left is to say so.
        match settings.load_outcome() {
            SettingsLoad::MovedAside { backup, reason } => eprintln!(
                "specforge: could not parse {} ({reason}); preserved it as {} and starting with default settings",
                settings_path.display(),
                backup.display()
            ),
            SettingsLoad::Unreadable(reason) => eprintln!(
                "specforge: could not read {} ({reason}); starting with default settings and leaving the file untouched",
                settings_path.display()
            ),
            SettingsLoad::Missing | SettingsLoad::Loaded => {}
        }
        let presentation = load_presentation(presentation_path);
        let shared_presentation = Arc::new(Mutex::new(presentation));
        let shared_registry = Arc::new(Mutex::new(registry));

        // Seed the developer identity on first run from the git identities
        // detected across registered workspaces, so the profile and the
        // Dashboard's Me scope have a sensible default with no interaction.
        // It stops at the first identity it finds, in registration order,
        // reading each repository once (`developer-identity`: *Bounded
        // Candidate Identity Detection*): the one git read allowed on the
        // start-up path, so the profile shows the seed on first paint.
        if settings.snapshot().identity.aliases.is_empty() {
            let entries = shared_registry
                .lock()
                .map(|r| identity_probe_entries(&r))
                .unwrap_or_default();
            if let Some(primary) = first_identity(&identity_probe_paths(&existing_folders(entries)))
            {
                let _ = settings.set_identity(IdentityConfig {
                    display_name: primary.name.clone(),
                    aliases: vec![primary],
                });
            }
        }

        let watcher = WatcherManager::with_registry(
            std::time::Duration::from_millis(WATCH_DEBOUNCE_MS),
            Some(shared_registry.clone()),
        );
        #[cfg(target_os = "windows")]
        watcher.set_poll_interval(std::time::Duration::from_secs(
            settings.wsl_poll_interval_secs(),
        ));
        let documents = DocumentWatcher::default();
        // Same cadence for open documents as for the tree — a reader on a WSL
        // workspace refreshing at a different rate from the row beside it would
        // be one setting with two meanings.
        #[cfg(target_os = "windows")]
        documents.set_poll_interval(std::time::Duration::from_secs(
            settings.wsl_poll_interval_secs(),
        ));

        // The activity log lives alongside the other app-data stores — never
        // inside any workspace's `openspec/` tree — preserving the Dashboard's
        // read-only relationship to workspaces. Opening it takes the
        // persistence lease when no other instance holds it, and migrates a
        // legacy `activity.json` (`activity-log`: *Single Persisting
        // Instance*).
        let activity = Arc::new(ActivityLog::open(&config_dir));
        watcher.set_activity_log(activity.clone());
        // The aggregator reads the per-row disabled flag from here, so a parked
        // row is gathered cold from the very first recompute rather than being
        // warmed once and only filtered afterwards.
        watcher.set_presentation(shared_presentation.clone());

        let svc = Self {
            registry: shared_registry,
            settings,
            presentation: shared_presentation,
            activity,
            watcher,
            documents,
            quota: QuotaHandle::new(),
            chatgpt_quota: ChatGptQuotaHandle::new(),
            bitbucket: BitbucketPullRequestsHandle::new(),
            github: GithubPullRequestsHandle::new(),
            bitbucket_limits: BitbucketLimits::new(),
            github_limits: GithubLimits::new(),
            pull_request_details: PullRequestDetails::default(),
            content_image_limits: ContentImageLimits::default(),
            pr_content_updates: Arc::new(Mutex::new(())),
            review_store: Arc::new(ReviewProgressStore::open(review_progress_path)),
            action_store: Arc::new(ReviewActionStore::open(action_store_path)),
            notices: broadcast::channel(NOTICE_CHANNEL_CAPACITY).0,
            action_notices: broadcast::channel(ACTION_NOTICE_CHANNEL_CAPACITY).0,
            lifecycle_cache: LifecycleCache::new(),
            commit_activity_cache: CommitActivityCache::new(),
            garden_cache: GardenCache::new(),
            #[cfg(test)]
            action_io: Arc::new(Mutex::new(None)),
            #[cfg(test)]
            scheduled_refreshes: Arc::new(Mutex::new(Vec::new())),
        };

        // Keep `lifecycle_cache` correct as git history moves. Installed here
        // — before any frontend calls `populate`/`spawn_backfill` — so no
        // early `GraphChanged` (e.g. from `spawn_backfill` on first launch)
        // can land before the subscriber is listening.
        svc.spawn_lifecycle_cache_invalidator();
        // And prune review progress as the pull-request lists arrive, for the
        // same reason: listening before either poller can announce one.
        svc.spawn_review_progress_pruner();

        svc
    }

    /// Keep `lifecycle_cache` correct as git history moves: invalidate a
    /// repository's entry on `CacheEvent::GraphChanged { repo_id }`. Because
    /// the broadcast channel drops events for a lagging subscriber, a
    /// `RecvError::Lagged` here is treated as `invalidate_all()` rather than
    /// a no-op — unlike every other `CacheEvent` subscriber in this codebase
    /// (which simply resumes listening on `Lagged`) — because a dropped
    /// event is the only realistic way this specific subscriber can go
    /// stale (see design.md, "Missed-event risk"); a conservative full flush
    /// closes it. Runs on a plain thread (like `spawn_backfill` /
    /// `quota::spawn_poller`) rather than `tokio::spawn`, so the app layer
    /// stays agnostic of whether/how the caller of `bootstrap` manages an
    /// async runtime — `broadcast::Receiver::blocking_recv` needs no entered
    /// runtime. Lives for the process; there is deliberately no unsubscribe.
    fn spawn_lifecycle_cache_invalidator(&self) {
        let mut rx = self.watcher.subscribe();
        let lifecycle = self.lifecycle_cache.clone();
        let commits = self.commit_activity_cache.clone();
        let garden = self.garden_cache.clone();
        std::thread::spawn(move || loop {
            match rx.blocking_recv() {
                // All three caches derive from the same append-only git
                // history and are therefore invalidated by the same signal, in
                // one place — a second subscriber could observe a different
                // prefix of the stream and leave them disagreeing about a
                // repository.
                Ok(CacheEvent::GraphChanged { repo_id }) => {
                    let repo = RepoId(repo_id);
                    lifecycle.invalidate(&repo);
                    commits.invalidate(&repo);
                    garden.invalidate(&repo);
                }
                Ok(_) => {}
                Err(broadcast::error::RecvError::Lagged(_)) => {
                    lifecycle.invalidate_all();
                    commits.invalidate_all();
                    garden.invalidate_all();
                }
                Err(broadcast::error::RecvError::Closed) => return,
            }
        });
    }

    /// Prune review progress as the pull-request lists change: an entry
    /// untouched for 90 days whose enabled provider's complete list (nothing
    /// withheld, no workspace skipped) no longer holds its pull request, once
    /// every enabled provider's list has arrived in this run
    /// (`pull-request-viewer`: *Review Progress*). The rule is
    /// `review_progress::Lists`', applied on each `*PullRequestsUpdated`, so
    /// nothing is pruned at load, before any list exists. A lagging subscriber
    /// applies it too, since it reads the lists as they are now. Each pruned
    /// pull request raises `review-progress-changed`, so a view still showing
    /// its cached detail re-reads. A plain thread, as the lifecycle-cache
    /// invalidator's, holding none of the watcher, so it ends with the cache
    /// stream.
    fn spawn_review_progress_pruner(&self) {
        let mut rx = self.watcher.subscribe();
        let store = self.review_store.clone();
        let settings = self.settings.clone();
        let (github, bitbucket) = (self.github.clone(), self.bitbucket.clone());
        let notices = self.notices.clone();
        std::thread::spawn(move || loop {
            match rx.blocking_recv() {
                Ok(
                    CacheEvent::GithubPullRequestsUpdated
                    | CacheEvent::BitbucketPullRequestsUpdated,
                )
                | Err(broadcast::error::RecvError::Lagged(_)) => {
                    let (github, bitbucket) = (github.get(), bitbucket.get());
                    let lists = Lists {
                        github_enabled: settings.github_enabled(),
                        bitbucket_enabled: settings.bitbucket_enabled(),
                        github: &github,
                        bitbucket: &bitbucket,
                    };
                    // A store that cannot be read or written now is pruned
                    // at a later list.
                    for reference in lists.prune(&store, now_unix()).unwrap_or_default() {
                        let _ = notices.send(ServiceNotice::ReviewProgressChanged(reference));
                    }
                }
                Ok(_) => {}
                Err(broadcast::error::RecvError::Closed) => return,
            }
        });
    }

    /// Subscribe to the watcher's `CacheEvent` stream. Callers re-read the
    /// aggregated view on each event rather than caching it themselves.
    pub fn subscribe(&self) -> broadcast::Receiver<CacheEvent> {
        self.watcher.subscribe()
    }

    /// Subscribe to the service's notices (`review-progress-changed`,
    /// `pull-request-provider-changed`). Each transport drains this through
    /// `notice_envelope`: the desktop shell to every window, the web server to
    /// every tab's event stream.
    pub fn subscribe_notices(&self) -> broadcast::Receiver<ServiceNotice> {
        self.notices.subscribe()
    }

    /// Subscribe to the review-action invalidation broadcast: the channel
    /// the desktop's review-action windows and the web server's event
    /// stream hear, each mapping it through
    /// [`crate::events::action_envelope`] (`pull-request-actions`: *Review
    /// Action State Synchronises Every Review Surface*). Deliberately not a
    /// [`ServiceNotice`], so the desktop can forward it only to the windows
    /// that show review state; the terminal starts neither an action client
    /// nor an action UI and never subscribes. Each invalidation carries only
    /// the canonical reference plus a revision or phase, enough for a
    /// re-read and nothing more.
    pub fn subscribe_action_notices(
        &self,
    ) -> broadcast::Receiver<review_actions::ActionInvalidation> {
        self.action_notices.subscribe()
    }

    /// Raise a notice on the service's broadcast, so every window and every
    /// served tab of this service hears it, whichever transport caused it. The
    /// service's own setters raise them; a command never emits one directly
    /// on its own transport (design D9). With nobody subscribed it goes
    /// nowhere, which is not an error.
    pub fn notify(&self, notice: ServiceNotice) {
        let _ = self.notices.send(notice);
    }

    /// Raise one review-action invalidation on the action broadcast, after
    /// the store transaction it answers has committed: every subscribed
    /// window or served tab re-reads that pull request's action state, and
    /// nothing else sees it. With nobody subscribed it goes nowhere, which is not
    /// an error. Never called for a refused mutation — a refusal changed
    /// no state, so no reader is stale.
    fn notify_action(&self, invalidation: review_actions::ActionInvalidation) {
        let _ = self.action_notices.send(invalidation);
    }

    /// Start watching every registered workspace and seed the aggregated view.
    /// Must run inside a tokio runtime (`add_workspace`/`sync_repos` spawn
    /// tasks). Idempotent enough to call once at startup.
    pub async fn populate(&self) {
        let folders = self
            .registry
            .lock()
            .map(|r| r.folders())
            .unwrap_or_default();
        for folder in folders {
            if folder.uri.is_dir() {
                if let Err(e) = self.watcher.add_workspace(folder).await {
                    eprintln!("failed to start watcher: {e}");
                }
            }
        }
        self.watcher.sync_repos();
        // Off the async runtime — `aggregate_and_emit` shells out to `git
        // status`/`git branch` per worktree via the full recompute, and a
        // tokio worker must not block on that subprocess I/O. `populate` is
        // itself invoked via `block_on` at startup (see `crates/specforge/
        // src/lib.rs`), which still provides a blocking pool to spawn onto.
        let watcher_for_blocking = self.watcher.clone();
        tokio::task::spawn_blocking(move || watcher_for_blocking.aggregate_and_emit())
            .await
            .unwrap();

        // Warm the lifecycle cache in the background, off the critical path:
        // otherwise the first Dashboard open pays the full uncached mining
        // pass. Strictly best-effort and NOT awaited — the aggregated view is
        // already fresh (just recomputed above), so this reads it once and
        // mines whatever isn't already cached. On the blocking pool, matching
        // every other git-touching call in this file, since mining shells out
        // to `git log` per repository. If the warm hasn't finished by the
        // time a real fetch needs a given repo, `LifecycleCache::get_or_compute`'s
        // single-flight makes the concurrent cold fetch safe rather than
        // duplicative (design.md, Decision 5).
        let watcher_for_warm = self.watcher.clone();
        let cache_for_warm = self.lifecycle_cache.clone();
        tokio::task::spawn_blocking(move || {
            for view in watcher_for_warm.workspace_views() {
                if let WorkspaceView::Repo(r) = view {
                    let repo_id = RepoId(r.repo_id.clone());
                    cache_for_warm.get_or_compute(&repo_id, change_lifecycle_checked);
                }
            }
        });
    }

    /// Seed the activity log from git history on first launch (when the log is
    /// empty), once per distinct repository. Bounded git scans, so it runs on a
    /// background thread; when done it nudges each repo's graph so an open
    /// Dashboard refetches the now-seeded log.
    ///
    /// The `GraphChanged` nudge only fires when the backfill actually
    /// *recorded* at least one achievement — not merely when it attempted to.
    /// The log being empty is necessary but not sufficient: a registry with
    /// no repos, or repos with no recoverable lifecycle/task-history data,
    /// still "runs" a backfill pass that records nothing. On any launch with
    /// nothing new to announce — including every launch after the first —
    /// unconditionally emitting `GraphChanged` for every repo would
    /// invalidate the lifecycle-cache warm that `populate` just started
    /// (design.md, Decision 5) for no reason, defeating it every time.
    pub fn spawn_backfill(&self) {
        let registry = self.registry.clone();
        let activity = self.activity.clone();
        let watcher = self.watcher.clone();
        let cache = self.lifecycle_cache.clone();
        std::thread::spawn(move || {
            if !backfill_activity(&registry, &activity, &cache) {
                return;
            }
            let repos = registry.lock().map(|r| r.repos()).unwrap_or_default();
            for repo_id in repos {
                watcher.emit(CacheEvent::GraphChanged {
                    repo_id: repo_id.into_path_buf(),
                });
            }
        });
    }

    /// The latest Claude usage-quota snapshot. `Disabled` until the poller has
    /// run with the opt-in feature enabled. A cheap mutex read — safe to call
    /// from a render path.
    pub fn claude_quota(&self) -> ClaudeQuotaState {
        self.quota.get()
    }

    /// Start the opt-in Claude usage-quota poll loop on a background thread
    /// (like [`AppService::spawn_backfill`]). While the feature is disabled the
    /// loop only re-checks the flag and never touches the network; when enabled
    /// it polls on the configured interval and emits `CacheEvent::QuotaUpdated`
    /// on each change. Call once at startup.
    pub fn spawn_quota_poller(&self) {
        crate::quota::spawn_poller(
            self.settings.clone(),
            self.watcher.clone(),
            self.quota.clone(),
        );
    }

    /// The latest ChatGPT usage-quota snapshot. `Disabled` until the poller
    /// has run with the opt-in feature enabled. A cheap mutex read — safe to
    /// call from a render path.
    pub fn chatgpt_quota(&self) -> ChatGptQuotaState {
        self.chatgpt_quota.get()
    }

    /// Start the opt-in ChatGPT usage-quota poll loop on a background thread
    /// (like [`AppService::spawn_quota_poller`]). While the feature is
    /// disabled the loop only re-checks the flag and never touches the
    /// network; when enabled it polls on the configured interval and emits
    /// `CacheEvent::QuotaUpdated` on each change. Call once at startup.
    pub fn spawn_chatgpt_quota_poller(&self) {
        crate::chatgpt_quota::spawn_poller(
            self.settings.clone(),
            self.watcher.clone(),
            self.chatgpt_quota.clone(),
        );
    }

    /// The latest BitBucket pull-request snapshot. `Disabled` until the poller
    /// has run with the opt-in feature enabled. A cheap mutex read — safe to
    /// call from a render path.
    pub fn bitbucket_pull_requests(&self) -> BitbucketPullRequestsState {
        let mut snapshot = self.bitbucket.get();
        snapshot
            .pull_requests
            .retain(self.visible_pull_request("bitbucket"));
        snapshot
    }

    /// The latest GitHub pull-request snapshot. `Disabled` until the poller has
    /// run with the opt-in feature enabled. A cheap mutex read.
    pub fn github_pull_requests(&self) -> GithubPullRequestsState {
        let mut snapshot = self.github.get();
        let visible = self.visible_pull_request("github");
        snapshot.authored.retain(&visible);
        snapshot.review_requested.retain(visible);
        snapshot
    }

    fn visible_pull_request(
        &self,
        provider: &'static str,
    ) -> impl Fn(&crate::pull_requests::PullRequestSummary) -> bool {
        let hidden = self.settings.hidden_draft_repositories();
        move |row| {
            !row.draft
                || !hidden.contains(&format!(
                    "{provider}/{}",
                    row.repo_full_name.to_ascii_lowercase()
                ))
        }
    }

    pub fn draft_visibility(&self) -> std::collections::BTreeMap<String, bool> {
        let mut visibility: std::collections::BTreeMap<_, _> = self
            .settings
            .hidden_draft_repositories()
            .into_iter()
            .map(|repository| (repository, false))
            .collect();
        let github = self.github.get();
        let bitbucket = self.bitbucket.get();
        for (provider, row) in github
            .rows()
            .map(|row| ("github", row))
            .chain(bitbucket.pull_requests.iter().map(|row| ("bitbucket", row)))
        {
            visibility
                .entry(format!(
                    "{provider}/{}",
                    row.repo_full_name.to_ascii_lowercase()
                ))
                .or_insert(true);
        }
        visibility
    }

    pub fn set_draft_visibility(&self, repository: &str, visible: bool) -> Result<(), String> {
        let repository = review_groups::parse_repository(repository)?;
        self.settings
            .set_draft_visibility(&repository, visible)
            .map_err(|error| error.to_string())?;
        self.watcher.emit(if repository.starts_with("github/") {
            CacheEvent::GithubPullRequestsUpdated
        } else {
            CacheEvent::BitbucketPullRequestsUpdated
        });
        Ok(())
    }

    /// Assembles the authorisation gate's current state for `reference`
    /// (`pull-request-actions`: *Current State Authorises Every Draft and
    /// Submission Boundary*). Another desktop process's interrupted
    /// credential work is recovered first — under the settings lock, which
    /// that recovery releases before this returns, and before any action
    /// store is reached — re-reading the file and republishing this
    /// service's view of it, so a saved, replaced or cleared credential and
    /// a disable are seen here durably, not from a process-local snapshot.
    /// Every fact a gate compares is then assembled: the resolution's
    /// source and fingerprint digest, the provider's enabled flag, its
    /// current non-stale snapshot's identity context with the canonical
    /// reference's row, and the cached detail's commits while they were
    /// read under that same fingerprint. Callers pass this straight to
    /// `review_actions`' `authorise_*` boundaries, reading nothing else in
    /// between.
    pub fn review_authorisation_state(
        &self,
        reference: &PullRequestReference,
    ) -> review_actions::CurrentState {
        self.review_resolution_and_state(reference).1
    }

    /// [`Self::review_authorisation_state`]'s body, which also carries the
    /// crate-internal resolution beside the neutral state it assembled: the
    /// gateway used it under grant, and the item validation that follows a
    /// granted gate asks the cached detail under the very same fingerprint.
    fn review_resolution_and_state(
        &self,
        reference: &PullRequestReference,
    ) -> (
        Option<ResolvedCredentialContext>,
        review_actions::CurrentState,
    ) {
        let (resolved, state) = self.review_resolution(reference);
        (
            resolved.map(|credential| credential.context().clone()),
            state,
        )
    }

    /// [`Self::review_resolution_and_state`]'s resolution kept whole: the
    /// provider credential the state was assembled under, whose token the
    /// request authorities hand to the transport's one header, and the
    /// neutral current state. One resolution produces both, so the gate's
    /// fingerprint and the request's credential can never disagree.
    fn review_resolution(
        &self,
        reference: &PullRequestReference,
    ) -> (Option<ReviewCredential>, review_actions::CurrentState) {
        let _ = self.settings.recover_credential_transactions();
        let resolved = match reference.provider {
            PullRequestProvider::Github => crate::github::resolve_credential(
                |name| std::env::var(name).ok(),
                || self.settings.github_stored_credential(),
            )
            .map(ReviewCredential::Github),
            PullRequestProvider::Bitbucket => crate::bitbucket::resolve_credential(
                |name| std::env::var(name).ok(),
                || self.settings.bitbucket_stored_credential(),
            )
            .map(ReviewCredential::Bitbucket),
        };
        let resolved_credential = resolved.as_ref().map(|credential| {
            review_actions::ResolvedCredential::from_context(credential.context())
        });
        // The enablement is read after that recovery, so another process's
        // disable is published here before this boundary answers anything.
        let enabled = provider_enabled(&self.settings, reference.provider);
        let snapshot = match reference.provider {
            PullRequestProvider::Github => self.github.authorisation_context(&reference.key()),
            PullRequestProvider::Bitbucket => self.bitbucket.authorisation_context(reference),
        };
        let commits = resolved.as_ref().and_then(|credential| {
            self.pull_request_details
                .authorised_commits(&reference.key(), credential.context().fingerprint())
        });
        (
            resolved,
            review_actions::CurrentState {
                resolved: resolved_credential,
                enabled,
                snapshot,
                commits,
            },
        )
    }

    /// The current draft of one canonical pull request, created when none
    /// exists (`pull-request-actions`: *Durable Review Drafts Use Optimistic
    /// Revisions*). Creation runs the fresh authorisation gate and records
    /// its stamp and the current commits as the draft's basis; the draft
    /// itself starts empty — decision as-is, no summary, no items — and the
    /// composer's writes land as revision-checked edits. A current draft
    /// that already exists is returned as-is: concurrent creation returns
    /// that current draft rather than create competing drafts.
    ///
    /// No provider request is sent and no provider is asked for anything.
    pub fn create_review_draft(
        &self,
        reference: &PullRequestReference,
    ) -> Result<review_actions::ReviewDraft, review_actions::DraftMutationRefusal> {
        let review_actions::AuthorisationGranted { stamp, basis } = {
            let (_, state) = self.review_resolution_and_state(reference);
            review_actions::authorise_creation(
                &state,
                &[review_actions::ReviewCapabilityName::Comment],
            )
            .map_err(|reason| review_actions::DraftMutationRefusal::Blocked { reason })?
        };
        // The gate recorded the current basis on every creation grant, so
        // this is present by construction.
        let Some(basis) = basis else {
            return Err(review_actions::DraftMutationRefusal::Blocked {
                reason: review_actions::BlockedReason::DetailRequired,
            });
        };
        let key = reference_key(reference);
        // Whether the transaction wrote: an idempotent re-create that
        // returned the existing draft changed nothing and raises nothing.
        let mut written = false;
        self.action_store
            .transact(|documents| match documents.drafts.get(&key) {
                Some(existing) => (Ok(existing.draft.clone()), false),
                None => {
                    let stored = crate::review_action_store::ActionDraft {
                        draft: review_actions::fresh_draft(reference.clone(), basis.clone()),
                        stamp,
                    };
                    let draft = stored.draft.clone();
                    documents.drafts.insert(key.clone(), stored);
                    written = true;
                    (Ok(draft), true)
                }
            })
            .map_err(draft_refusal)
            .and_then(|draft| draft)
            .inspect(|draft| {
                if written {
                    self.notify_action(review_actions::ActionInvalidation::Draft {
                        reference: draft.reference.clone(),
                        revision: draft.revision,
                    });
                }
            })
    }

    /// Applies one revision-checked edit to the current draft of one
    /// canonical pull request: decision, optional summary and the complete
    /// new list of placed items, every one anchoring something the cached
    /// detail under the draft's basis shows. The caller's `expected_revision`
    /// is the revision it read; a stale expectation changes nothing and
    /// returns the current draft, enough non-secret state to re-read
    /// (`pull-request-actions`: *Durable Review Drafts Use Optimistic
    /// Revisions*). The gate re-checks the draft's complete stamp —
    /// fingerprint, actor and commits — so a fenced draft refuses (`blocked`)
    /// and only 2.5's explicit recovery moves it on.
    ///
    /// Accepted item bodies land with fresh backend UUIDs, in the caller's
    /// order; bounds (30 KiB per body, 100 items) hold before persistence.
    /// No provider request is sent and no provider is asked for anything.
    pub fn edit_review_draft(
        &self,
        reference: &PullRequestReference,
        expected_revision: u64,
        decision: review_actions::ReviewDecision,
        summary: Option<String>,
        items: Vec<review_actions::DraftItemInput>,
    ) -> Result<review_actions::ReviewDraft, review_actions::DraftMutationRefusal> {
        // The draft first: its stamp and basis are what the gate compares,
        // and no store transaction is open while the gate resolves and
        // reads under the settings lock.
        let current = self
            .action_store
            .draft(reference)
            .map_err(draft_refusal)?
            .ok_or(review_actions::DraftMutationRefusal::NoDraft)?;
        let (resolved, state) = self.review_resolution_and_state(reference);
        review_actions::authorise_bound(
            &state,
            &current.stamp,
            &current.draft.basis,
            &wanted_capabilities(decision, &items),
        )
        .map_err(|reason| review_actions::DraftMutationRefusal::Blocked { reason })?;
        // The gate granted under this resolution: validate the prose and
        // anchors against the cached detail it freshened the commits from.
        // A grant means a source-respecting resolution, so this is present;
        // anything else would have refused before it.
        let Some(context) = resolved else {
            return Err(review_actions::DraftMutationRefusal::Blocked {
                reason: review_actions::BlockedReason::LegacyCredential,
            });
        };
        match self.pull_request_details.with_fingerprinted_entry(
            &reference.key(),
            context.fingerprint(),
            |detail, files| {
                // The gate compared the draft's basis with the commits cached
                // a moment ago; a detail read that stored newer commits since
                // must not lend its anchors to a draft still on the old ones.
                if !detail_is_on(detail, &current.draft.basis) {
                    return Err(review_actions::DraftMutationRefusal::Blocked {
                        reason: review_actions::BlockedReason::StaleCommits,
                    });
                }
                review_actions::validate_draft_content(&summary, &items, detail, files)
            },
        ) {
            Some(Ok(())) => {}
            Some(Err(refusal)) => return Err(refusal),
            // The gate granted under this resolution's fingerprint, so the
            // entry it granted on is cached; nothing there is a fault of
            // the edit's own content.
            None => {
                return Err(review_actions::DraftMutationRefusal::Blocked {
                    reason: review_actions::BlockedReason::DetailRequired,
                })
            }
        }
        let key = reference_key(reference);
        let mut written = false;
        self.action_store
            .transact(|documents| match documents.drafts.get_mut(&key) {
                None => (Err(review_actions::DraftMutationRefusal::NoDraft), false),
                Some(stored)
                    if stored.draft.revision != expected_revision
                        || stored.draft.id != current.draft.id =>
                {
                    (
                        Err(review_actions::DraftMutationRefusal::StaleRevision {
                            current: Box::new(stored.draft.clone()),
                        }),
                        false,
                    )
                }
                Some(stored) => {
                    // A carried item names an id of this very draft: it was
                    // read from a revision of it. An id the current draft
                    // never minted means the caller's view is not the
                    // current one, whoever let the request through the
                    // gate.
                    // Each id is carried at most once, too: one UUID per
                    // item is what the operation ledger keys its steps on,
                    // so a second copy would be counted but never posted.
                    let known: std::collections::HashSet<&str> =
                        stored.draft.items.iter().map(|item| item.id()).collect();
                    let mut seen = std::collections::HashSet::new();
                    let carried = items.iter().any(|input| match input {
                        review_actions::DraftItemInput::Carried { item } => {
                            !known.contains(item.id()) || !seen.insert(item.id())
                        }
                        _ => false,
                    });
                    if carried {
                        return (
                            Err(review_actions::DraftMutationRefusal::StaleRevision {
                                current: Box::new(stored.draft.clone()),
                            }),
                            false,
                        );
                    }
                    let next = review_actions::ReviewDraft {
                        id: stored.draft.id.clone(),
                        reference: stored.draft.reference.clone(),
                        revision: stored.draft.revision + 1,
                        basis: stored.draft.basis.clone(),
                        decision,
                        summary: summary.clone().unwrap_or_default(),
                        items: items
                            .iter()
                            .map(|input| {
                                review_actions::stored_item(input.clone(), new_record_id())
                            })
                            .collect(),
                    };
                    let stamp = stored.stamp.clone();
                    *stored = crate::review_action_store::ActionDraft {
                        draft: next.clone(),
                        stamp,
                    };
                    written = true;
                    (Ok(next), true)
                }
            })
            .map_err(draft_refusal)
            .and_then(|draft| draft)
            .inspect(|draft| {
                if written {
                    self.notify_action(review_actions::ActionInvalidation::Draft {
                        reference: draft.reference.clone(),
                        revision: draft.revision,
                    });
                }
            })
    }

    /// The explicit, local Start over of one canonical pull request's
    /// current draft (`pull-request-actions`: *Durable Review Drafts Use
    /// Optimistic Revisions*): the draft is discarded, never copied, and a
    /// fresh empty draft — a new UUID, revision 1, the current basis, no
    /// summary, no items — replaces it. Two things stand before it: no
    /// unfinished operation may exist for the pull request (the frozen
    /// revision and the operation's journal belong to this draft until it
    /// is out of the way, so Start over waits), and the fresh authorisation
    /// gate must currently grant — Start over runs a creation gate and
    /// records a new stamp, copying neither the fenced draft's stamp nor
    /// its content. No provider request is sent.
    pub fn start_review_draft_over(
        &self,
        reference: &PullRequestReference,
    ) -> Result<review_actions::ReviewDraft, review_actions::DraftMutationRefusal> {
        let _ = self
            .action_store
            .draft(reference)
            .map_err(draft_refusal)?
            .ok_or(review_actions::DraftMutationRefusal::NoDraft)?;
        if self
            .action_store
            .unfinished_operation(reference)
            .map_err(draft_refusal)?
            .is_some()
        {
            return Err(review_actions::DraftMutationRefusal::OperationUnfinished);
        }
        let review_actions::AuthorisationGranted { stamp, basis } = {
            let (_, state) = self.review_resolution_and_state(reference);
            review_actions::authorise_creation(
                &state,
                &[review_actions::ReviewCapabilityName::Comment],
            )
            .map_err(|reason| review_actions::DraftMutationRefusal::Blocked { reason })?
        };
        // As at creation, the gate recorded the current basis on grant.
        let Some(basis) = basis else {
            return Err(review_actions::DraftMutationRefusal::Blocked {
                reason: review_actions::BlockedReason::DetailRequired,
            });
        };
        let key = reference_key(reference);
        let mut written = false;
        let replacement = crate::review_action_store::ActionDraft {
            draft: review_actions::fresh_draft(reference.clone(), basis),
            stamp,
        };
        let new_draft = replacement.draft.clone();
        self.action_store
            .transact(|documents| {
                // The unfinished-operation fence is re-checked inside the
                // transaction, so a Start over that raced another process's
                // freeze still yields.
                let fenced = documents
                    .unfinished_operation(reference)
                    .is_ok_and(|found| found.is_some());
                if fenced {
                    return (
                        Err(review_actions::DraftMutationRefusal::OperationUnfinished),
                        false,
                    );
                }
                let discarded = documents.drafts.remove(&key);
                let _ = discarded;
                documents.drafts.insert(key.clone(), replacement.clone());
                written = true;
                (Ok(new_draft.clone()), true)
            })
            .map_err(draft_refusal)
            .and_then(|draft| draft)
            .inspect(|draft| {
                if written {
                    self.notify_action(review_actions::ActionInvalidation::Draft {
                        reference: draft.reference.clone(),
                        revision: draft.revision,
                    });
                }
            })
    }

    /// The explicit local recovery of one canonical pull request's stale
    /// draft onto the current cached commits (`pull-request-actions`: *Stale
    /// Commit Recovery Never Remaps an Inline Comment*). Recovery is the
    /// one boundary allowed to move the basis: it runs the stale-recovery
    /// gate — the draft's recorded fingerprint and actor must still be
    /// current, while only the commits may have moved on — then creates one
    /// new revision on the current basis which keeps the summary, keeps the
    /// selected decision only while it remains available (Comment
    /// otherwise) and keeps every reply whose exact stable target is still
    /// one thread the current detail reports replyable, turning every
    /// inline item into an unplaced item that retains its body, former
    /// anchor and the commits it was placed under. Nothing is remapped by
    /// text, path or line number, and no provider request is sent.
    pub fn recover_review_draft_stale_basis(
        &self,
        reference: &PullRequestReference,
        expected_revision: u64,
    ) -> Result<review_actions::ReviewDraft, review_actions::DraftMutationRefusal> {
        let current = self
            .action_store
            .draft(reference)
            .map_err(draft_refusal)?
            .ok_or(review_actions::DraftMutationRefusal::NoDraft)?;
        let (resolved, state) = self.review_resolution_and_state(reference);
        // The decision stays only while its capability stays: the gate is
        // asked first with the draft's own decision, and a structured
        // `DecisionUnavailable` — and nothing else, which rides along —
        // downgrades the recovery to Comment and asks again.
        let wanted = |decision: review_actions::ReviewDecision| {
            vec![match decision {
                review_actions::ReviewDecision::Comment => {
                    review_actions::ReviewCapabilityName::Comment
                }
                review_actions::ReviewDecision::Approve => {
                    review_actions::ReviewCapabilityName::Approve
                }
                review_actions::ReviewDecision::RequestChanges => {
                    review_actions::ReviewCapabilityName::RequestChanges
                }
            }]
        };
        let (granted, decision) = match review_actions::authorise_stale_recovery(
            &state,
            &current.stamp,
            &wanted(current.draft.decision),
        ) {
            Ok(granted) => (granted, current.draft.decision),
            Err(review_actions::BlockedReason::DecisionUnavailable) => {
                let granted = review_actions::authorise_stale_recovery(
                    &state,
                    &current.stamp,
                    &wanted(review_actions::ReviewDecision::Comment),
                )
                .map_err(|reason| review_actions::DraftMutationRefusal::Blocked { reason })?;
                (granted, review_actions::ReviewDecision::Comment)
            }
            Err(reason) => {
                return Err(review_actions::DraftMutationRefusal::Blocked { reason });
            }
        };
        // The gate granted under this resolution, and recovery's commit
        // requirement records the current basis on every grant.
        let Some(basis) = granted.basis else {
            return Err(review_actions::DraftMutationRefusal::Blocked {
                reason: review_actions::BlockedReason::DetailRequired,
            });
        };
        let Some(context) = resolved else {
            return Err(review_actions::DraftMutationRefusal::Blocked {
                reason: review_actions::BlockedReason::LegacyCredential,
            });
        };
        // A recovery is the reviewer's answer to staleness: asked onto a
        // draft whose basis already is the current one, the caller's view
        // is behind and the current draft is the answer — recovering onto
        // those commits would waste every placed anchor for nothing.
        if basis == current.draft.basis {
            return Err(review_actions::DraftMutationRefusal::StaleRevision {
                current: Box::new(current.draft.clone()),
            });
        }
        let former_basis = current.draft.basis.clone();
        let recovered = self
            .pull_request_details
            .with_fingerprinted_entry(&reference.key(), context.fingerprint(), |detail, _| {
                // The detail the recovered basis was granted from, not one a
                // read stored since.
                detail_is_on(detail, &basis).then(|| {
                    review_actions::recovered_items(&current.draft.items, &former_basis, detail)
                })
            })
            .ok_or(review_actions::DraftMutationRefusal::Blocked {
                reason: review_actions::BlockedReason::DetailRequired,
            })?
            .ok_or(review_actions::DraftMutationRefusal::Blocked {
                reason: review_actions::BlockedReason::StaleCommits,
            })?;
        let key = reference_key(reference);
        let mut written = false;
        self.action_store
            .transact(|documents| match documents.drafts.get_mut(&key) {
                None => (Err(review_actions::DraftMutationRefusal::NoDraft), false),
                Some(stored)
                    if stored.draft.revision != expected_revision
                        || stored.draft.id != current.draft.id =>
                {
                    (
                        Err(review_actions::DraftMutationRefusal::StaleRevision {
                            current: Box::new(stored.draft.clone()),
                        }),
                        false,
                    )
                }
                Some(stored) => {
                    let next = review_actions::ReviewDraft {
                        id: stored.draft.id.clone(),
                        reference: stored.draft.reference.clone(),
                        revision: stored.draft.revision + 1,
                        basis: basis.clone(),
                        decision,
                        summary: stored.draft.summary.clone(),
                        items: recovered.clone(),
                    };
                    // The stamp is unchanged: recovery's gate has verified
                    // its fingerprint and actor are still the current ones.
                    let stamp = stored.stamp.clone();
                    *stored = crate::review_action_store::ActionDraft {
                        draft: next.clone(),
                        stamp,
                    };
                    written = true;
                    (Ok(next), true)
                }
            })
            .map_err(draft_refusal)
            .and_then(|draft| draft)
            .inspect(|draft| {
                if written {
                    self.notify_action(review_actions::ActionInvalidation::Draft {
                        reference: draft.reference.clone(),
                        revision: draft.revision,
                    });
                }
            })
    }

    /// A submission's freeze of one canonical pull request's current draft
    /// (`pull-request-actions`: *A Submission Freezes One Exact Draft
    /// Revision*): only the caller's current
    /// `expected_revision` freezes, and only after the full re-authorisation
    /// — the gate repeats the stamp's fingerprint, actor and commits against
    /// current state, exactly as every ordinary edit does. The frozen value
    /// is private to Rust; what crosses to the confirmation is only the
    /// summary: provider, repository, pull-request number, exact decision,
    /// whether a summary is present, the number of inline comments and
    /// replies, and the frozen revision. Freezing writes nothing to the
    /// journal and asks nothing of the provider; cancelling or dropping the
    /// frozen value is exactly its end.
    ///
    /// The draft's own submission eligibility holds here too: every item
    /// must be placed, and the decision's content rule — a Comment or a
    /// Request-changes freeze needs at least one non-empty summary or item;
    /// an empty approval is valid.
    pub fn freeze_review_draft(
        &self,
        reference: &PullRequestReference,
        expected_revision: u64,
    ) -> Result<
        (
            review_actions::NativeConfirmation,
            review_actions::ReviewFreeze,
        ),
        review_actions::DraftMutationRefusal,
    > {
        let stored = self
            .action_store
            .draft(reference)
            .map_err(draft_refusal)?
            .ok_or(review_actions::DraftMutationRefusal::NoDraft)?;
        if stored.draft.revision != expected_revision {
            return Err(review_actions::DraftMutationRefusal::StaleRevision {
                current: Box::new(stored.draft.clone()),
            });
        }
        // Freeze is an acting boundary: the stamp's complete identity must
        // still be current, and the decision and item kinds must still be
        // the capabilities the provider offers.
        {
            let (_, state) = self.review_resolution_and_state(reference);
            review_actions::authorise_bound(
                &state,
                &stored.stamp,
                &stored.draft.basis,
                &wanted_capabilities(stored.draft.decision, &carried_inputs(&stored.draft.items)),
            )
            .map_err(|reason| review_actions::DraftMutationRefusal::Blocked { reason })?;
        }
        review_actions::validate_freeze_content(&stored.draft)?;
        let (value, confirmation) = review_actions::freeze(stored.draft.clone(), stored.stamp);
        Ok((confirmation, value))
    }

    /// Accepts one frozen confirmation and, exactly once, starts its
    /// operation (`pull-request-actions`: *Native Confirmation Freezes One
    /// Exact Draft Revision*): the operation id is allocated and its
    /// execution lock acquired first; while holding it the gate repeats the
    /// frozen stamp against current state — the settings lock that
    /// resolution uses is internal to the helper and released before the
    /// action-store lock is taken — and the store transaction then verifies
    /// atomically that the current draft still has the frozen draft's UUID
    /// (Start over replaced it otherwise), that the frozen revision belongs
    /// to no operation yet, and that the canonical pull request has no other
    /// unfinished operation, before durably persisting the complete
    /// immutable operation in its `running` phase. A later revision of the
    /// same draft UUID does not invalidate the freeze; a Start-over
    /// replacement does.
    ///
    /// After that journal transition the action gate repeats once more — the
    /// mandatory pre-request check that catches a credential or
    /// provider-state change in the acceptance-to-request interval — and a
    /// caught change leaves the operation persisted but paused, fenced
    /// until an explicit Resume or Abandon, with no provider request sent.
    /// Only then does the runner receive the frozen operation, still under
    /// the execution lock; whichever revision the draft has gained since
    /// cannot alter what it submits.
    pub fn accept_review_confirmation<R, T>(
        &self,
        freeze: review_actions::ReviewFreeze,
        run: R,
    ) -> Result<T, review_actions::DraftMutationRefusal>
    where
        R: FnOnce(&AppService, &crate::review_action_store::ActionOperation) -> T,
    {
        let reference = freeze.draft.reference.clone();
        // The operation id exists before its lock: the lock is keyed by it.
        let operation_id = new_record_id();
        let lock = self.action_store.execution_lock(&operation_id);
        let _guard = lock.lock().map_err(|error| draft_refusal(error.into()))?;

        // Re-authorisation with however long the dialog was open behind it.
        // The helper resolves credentials under the settings lock and has
        // released it again by the time it returns; nothing else in this
        // method touches settings.
        let _context = self.review_operation_run_gate(&reference, &freeze.stamp, &freeze.draft)?;

        let mut operation = crate::review_action_store::ActionOperation {
            id: operation_id.clone(),
            draft_id: freeze.draft.id.clone(),
            frozen_revision: freeze.draft.revision,
            frozen_draft: freeze.draft.clone(),
            stamp: freeze.stamp.clone(),
            phase: review_actions::OperationPhase::Running,
            ledger: Vec::new(),
            last_error: None,
            pending_review_id: None,
            receipt: None,
            sequence: 0,
        };
        let key = reference_key(&reference);
        let mut written = false;
        let mut sequence = 0;
        self.action_store
            .transact(|documents| match documents.drafts.get(&key) {
                None => (Err(review_actions::DraftMutationRefusal::NoDraft), false),
                Some(current) if current.draft.id != freeze.draft.id => (
                    Err(review_actions::DraftMutationRefusal::StaleRevision {
                        current: Box::new(current.draft.clone()),
                    }),
                    false,
                ),
                Some(current) => {
                    // One draft revision confirms into at most one
                    // operation; one canonical pull request has at most one
                    // unfinished one. Both re-checked inside the store's
                    // transaction, with this accept's execution lock held.
                    // A revision belongs to its draft UUID: Start over
                    // restarts revisions at 1, so the replaced draft's
                    // operations claim nothing of the new one's.
                    let claimed = documents.operations.values().any(|operation| {
                        reference_key(&operation.frozen_draft.reference) == key
                            && operation.draft_id == freeze.draft.id
                            && operation.frozen_revision == freeze.draft.revision
                    });
                    if claimed {
                        return (
                            Err(review_actions::DraftMutationRefusal::RevisionClaimed {
                                current: Box::new(current.draft.clone()),
                            }),
                            false,
                        );
                    }
                    match documents.unfinished_operation(&reference) {
                        Err(failure) => (Err(draft_refusal(failure)), false),
                        Ok(Some(_fenced)) => (
                            Err(review_actions::DraftMutationRefusal::OperationUnfinished),
                            false,
                        ),
                        Ok(None) => {
                            sequence = documents.next_sequence();
                            documents.operations.insert(
                                operation.id.clone(),
                                crate::review_action_store::ActionOperation {
                                    sequence,
                                    ..operation.clone()
                                },
                            );
                            written = true;
                            (Ok(()), true)
                        }
                    }
                }
            })
            .map_err(draft_refusal)
            .and_then(|result| result)
            .inspect(|()| {
                if written {
                    self.notify_action(review_actions::ActionInvalidation::Operation {
                        reference: reference.clone(),
                        phase: review_actions::OperationPhase::Running,
                    });
                }
            })?;
        operation.sequence = sequence;

        // The mandatory pre-request gate: a change since acceptance's own
        // read — another process stored a credential, the snapshot went
        // stale, the commits moved — fences the operation without a write.
        if let Err(refusal) =
            self.review_operation_run_gate(&reference, &freeze.stamp, &freeze.draft)
        {
            let reason = match refusal {
                review_actions::DraftMutationRefusal::Blocked { reason } => reason,
                // A run gate answers only `blocked`; nothing else is in its
                // vocabulary.
                other => return Err(other),
            };
            let last_error = review_actions::worded(reason);
            self.action_store
                .transact(
                    |documents| match documents.operations.get_mut(&operation_id) {
                        None => (
                            Err(draft_refusal(
                                crate::review_action_store::ActionStoreFailure::Local(format!(
                                    "operation {operation_id} vanished while pausing it"
                                )),
                            )),
                            false,
                        ),
                        Some(operation) if !operation.phase.is_terminal() => {
                            operation.phase = review_actions::OperationPhase::Paused;
                            operation.last_error = Some(last_error);
                            (Ok(()), true)
                        }
                        Some(_operation) => (
                            Err(draft_refusal(
                                crate::review_action_store::ActionStoreFailure::Local(format!(
                                    "operation {operation_id} is already terminal"
                                )),
                            )),
                            false,
                        ),
                    },
                )
                .map_err(draft_refusal)
                .and_then(|result| result)
                .inspect(|()| {
                    self.notify_action(review_actions::ActionInvalidation::Operation {
                        reference: reference.clone(),
                        phase: review_actions::OperationPhase::Paused,
                    });
                })?;
            return Err(review_actions::DraftMutationRefusal::Blocked { reason });
        }

        // The first provider mutation can only follow now: the operation's
        // journal is durable, the stamp re-checked under it, and the
        // execution lock holds until the runner is done with it.
        Ok(run(self, &operation))
    }

    /// The mandatory gate before one operation's first provider request,
    /// and before every Resume or eligible cleanup's first request (design
    /// D3 at every acting boundary): fresh durable credential resolution,
    /// the frozen stamp's fingerprint and actor against current state, the
    /// frozen commits against the current cached detail, and the frozen
    /// decision and item kinds against the provider's current capabilities.
    /// The resolved credential returns for the request to carry, and the
    /// settings lock the resolution used is released by this return — never
    /// held into an action-store transaction or a provider call.
    pub(crate) fn review_operation_run_gate(
        &self,
        reference: &PullRequestReference,
        stamp: &crate::review_action_store::ActionAuthorisationStamp,
        draft: &review_actions::ReviewDraft,
    ) -> Result<ReviewCredential, review_actions::DraftMutationRefusal> {
        let (resolved, state) = self.review_resolution(reference);
        review_actions::authorise_bound(
            &state,
            stamp,
            &draft.basis,
            &wanted_capabilities(draft.decision, &carried_inputs(&draft.items)),
        )
        .map_err(|reason| review_actions::DraftMutationRefusal::Blocked { reason })?;
        resolved.ok_or(review_actions::DraftMutationRefusal::Blocked {
            reason: review_actions::BlockedReason::LegacyCredential,
        })
    }

    /// One pull request's review-action state as a review composer reads it,
    /// in a desktop window or a served tab (`pull-request-actions`: *Review
    /// Action State Synchronises Every Review Surface*): the current draft,
    /// the five capabilities current state offers, the one structured reason
    /// boundaries block for, and the unfinished or last operation.
    ///
    /// A damaged `pull-request-actions.json` is not an error here: it is
    /// reported as `actionStoreCorrupt` so a window can word it, and nothing
    /// starts empty or sends. Crash residue is normalised to `paused` only
    /// under the operation's released execution lock; a paused operation's
    /// uncertain writes are reconciled by bounded reads under that same
    /// lock, never by a mutation and never back to `running`.
    ///
    /// This read is also where a draft that holds nothing follows a push
    /// (`pull-request-actions`: *An Empty Draft Follows the Commits*): a
    /// local write of one new draft revision, announced like any other, and
    /// never a provider request.
    pub fn review_action_state(
        &self,
        reference: &PullRequestReference,
    ) -> Result<review_actions::ReviewActionState, review_actions::DraftMutationRefusal> {
        match self.action_store.normalise_unfinished() {
            Ok(normalised) => {
                for id in normalised {
                    if let Ok(Some(operation)) = self.action_store.operation(&id) {
                        self.notify_operation(&operation);
                    }
                }
            }
            Err(crate::review_action_store::ActionStoreFailure::Corrupt(_)) => {
                return Ok(review_actions::ReviewActionState {
                    reference: reference.clone(),
                    draft: None,
                    capabilities: Vec::new(),
                    blocked_reason: Some(review_actions::BlockedReason::ActionStoreCorrupt),
                    operation: None,
                    stale_basis: false,
                });
            }
            Err(failure) => return Err(draft_refusal(failure)),
        }
        let stored = self.action_store.draft(reference).map_err(draft_refusal)?;
        let mut operation = self
            .action_store
            .last_operation(reference)
            .map_err(draft_refusal)?;
        if let Some(current) = operation.as_ref() {
            // A paused operation may hold uncertain writes; reconcile them
            // under its execution lock, non-blocking. A live one is not this
            // read's to touch.
            if !current.phase.is_live() && !current.phase.is_terminal() {
                let lock = self.action_store.execution_lock(&current.id);
                match lock.try_lock() {
                    Ok(Some(_guard)) => {
                        self.reconcile_paused_operation(current)?;
                        operation = self
                            .action_store
                            .last_operation(reference)
                            .map_err(draft_refusal)?;
                    }
                    Ok(None) => {}
                    Err(error) => return Err(draft_refusal(error.into())),
                };
            }
        }

        let (_, state) = self.review_resolution(reference);
        // A draft that holds nothing follows the commits here, by the same
        // recovery an explicit click runs: under the recovery gate, as a new
        // revision of the same draft (`pull-request-actions`: *An Empty Draft
        // Follows the Commits*). A recovery that is refused leaves the draft
        // as stored, stale, for the reason the gate below then reports.
        let stored = match stored {
            Some(current)
                if review_actions::empty_and_stale(&current.draft, state.commits.as_ref()) =>
            {
                match self.recover_review_draft_stale_basis(reference, current.draft.revision) {
                    Ok(_) => self.action_store.draft(reference).map_err(draft_refusal)?,
                    Err(_) => Some(current),
                }
            }
            other => other,
        };
        let capabilities = review_actions::current_capabilities(&state);
        let blocked_reason = match &stored {
            Some(stored) => review_actions::authorise_bound(
                &state,
                &stored.stamp,
                &stored.draft.basis,
                &wanted_capabilities(stored.draft.decision, &carried_inputs(&stored.draft.items)),
            )
            .err(),
            None => review_actions::authorise_creation(
                &state,
                &wanted_capabilities(review_actions::ReviewDecision::Comment, &[]),
            )
            .err(),
        };
        let stale_basis = stored.as_ref().is_some_and(|stored| {
            state
                .commits
                .as_ref()
                .is_some_and(|commits| *commits != stored.draft.basis)
        });
        let operation = operation.map(|operation| {
            let partial = (!operation.phase.is_terminal())
                .then(|| review_actions::partial_result(&operation.ledger));
            review_actions::ReviewOperationState {
                id: operation.id,
                phase: operation.phase,
                ledger: operation.ledger,
                partial,
                receipt: operation.receipt,
            }
        });
        Ok(review_actions::ReviewActionState {
            reference: reference.clone(),
            draft: stored.map(|stored| stored.draft),
            capabilities,
            blocked_reason,
            operation,
            stale_basis,
        })
    }

    /// The native submission path: accept one frozen confirmation exactly
    /// once and run its operation until the provider confirms every write,
    /// or stop it paused at the first answer the run cannot prove. Nothing is
    /// retried or reconciled into a mutation by this call; only an explicit
    /// Resume or Abandon may cross that boundary afterwards.
    pub fn submit_review_confirmation(
        &self,
        freeze: review_actions::ReviewFreeze,
    ) -> Result<(), review_actions::DraftMutationRefusal> {
        self.accept_review_confirmation(freeze, |service, operation| {
            service.run_operation(operation, None)
        })?
    }

    /// Explicit Resume of one paused operation, under its execution lock:
    /// re-read, normalise crash residue the lock proves dead, repeat current
    /// authorisation, durably persist `running`, then skip every confirmed
    /// step and stop at the first unresolved eligible one. An uncertain or
    /// failed first step refuses as not eligible, and no provider request is
    /// sent.
    pub fn resume_review_operation(
        &self,
        reference: &PullRequestReference,
    ) -> Result<(), review_actions::DraftMutationRefusal> {
        let operation = self
            .action_store
            .unfinished_operation(reference)
            .map_err(draft_refusal)?
            .ok_or(review_actions::DraftMutationRefusal::NoOperation)?;
        let lock = self.action_store.execution_lock(&operation.id);
        let _guard = match lock.try_lock() {
            Ok(Some(guard)) => guard,
            Ok(None) => return Err(review_actions::DraftMutationRefusal::OperationLive),
            Err(error) => return Err(draft_refusal(error.into())),
        };
        let current = self
            .action_store
            .operation(&operation.id)
            .map_err(draft_refusal)?
            .ok_or(review_actions::DraftMutationRefusal::NoOperation)?;
        let current = self.normalise_under_lock(current)?;
        self.resume_operation(&current)
    }

    /// One immediate pull-request action — resolving or reopening a review
    /// thread, merging, closing or reopening the pull request
    /// (`pull-request-actions`: *Immediate Pull-Request Actions*). The
    /// creation gate runs first, exactly as a new draft's would, and its
    /// stamp clears the one request through the cleared transport. A thread
    /// action names a thread of the cached detail read under the same
    /// credential; a merge carries that detail's head commit, so GitHub
    /// refuses it once the branch has moved. On success the cached detail
    /// is dropped, so the view's next read shows what the provider holds.
    /// Nothing is journalled and nothing is retried.
    pub fn act_on_pull_request(
        &self,
        reference: &PullRequestReference,
        action: &crate::pull_request_actions::PullRequestAction,
    ) -> Result<(), crate::pull_request_actions::PullRequestActionRefusal> {
        use crate::pull_request_actions as pra;
        use pra::PullRequestActionRefusal as Refusal;

        // A comment body that cannot be sent, an action the provider does
        // not offer, or a thread or comment id that is no comment number, is
        // refused before anything is authorised.
        pra::check_body(action)?;
        match reference.provider {
            PullRequestProvider::Bitbucket => {
                pra::bitbucket_request(action, reference)?;
            }
            PullRequestProvider::Github => pra::github_precheck(action)?,
        }
        let (resolved, state) = self.review_resolution(reference);
        let granted = review_actions::authorise_creation(
            &state,
            &[review_actions::ReviewCapabilityName::Comment],
        )
        .map_err(|reason| Refusal::Blocked { reason })?;
        let Some(credential) = resolved else {
            return Err(Refusal::Blocked {
                reason: review_actions::BlockedReason::LegacyCredential,
            });
        };
        let key = reference.key();
        let head = granted
            .basis
            .as_ref()
            .map(|basis| basis.head.clone())
            .unwrap_or_default();
        if let Some(thread_id) = action.thread_id() {
            let known = self
                .pull_request_details
                .with_fingerprinted_entry(&key, credential.context().fingerprint(), |detail, _| {
                    detail.threads.iter().any(|thread| thread.id == thread_id)
                        || detail
                            .conversation
                            .iter()
                            .any(|entry| entry.resolved.is_some() && entry.comment.id == thread_id)
                })
                .unwrap_or(false);
            if !known {
                return Err(Refusal::UnknownThread);
            }
        }
        // A comment action names a comment of the cached conversation read
        // under the same credential, and an edit or delete one the reader
        // may change: GitHub's own flags, or on BitBucket a comment whose
        // author is the actor the gate stamped.
        let mut target = pra::ConversationTarget::Comment;
        if let Some(comment_id) = action.comment_id() {
            let entry = self
                .pull_request_details
                .with_fingerprinted_entry(&key, credential.context().fingerprint(), |detail, _| {
                    detail
                        .conversation
                        .iter()
                        .find(|entry| entry.comment.id == comment_id)
                        .cloned()
                })
                .flatten()
                .ok_or(Refusal::UnknownComment)?;
            if entry.review.is_some() {
                target = pra::ConversationTarget::ReviewSummary;
            }
            if !pra::may_change(action, &entry, reference.provider, &granted.stamp.actor) {
                return Err(Refusal::NotPermitted);
            }
        }
        let io = self.review_action_io();
        match reference.provider {
            PullRequestProvider::Github => {
                let node = self.github.trusted_pr_node_id(&key);
                let (body, field) = pra::github_request(action, node.as_deref(), &head, target)?;
                let enabled = || provider_enabled(&self.settings, PullRequestProvider::Github);
                let authority = GithubRequestAuthority {
                    service: self,
                    reference: reference.clone(),
                    stamp: granted.stamp,
                };
                let transport = crate::review_action_io::GithubTransport::new(
                    &self.github_limits,
                    &*io,
                    &enabled,
                    &authority,
                );
                pra::read_github(transport.graphql(body), field)?;
            }
            PullRequestProvider::Bitbucket => {
                let (method, url, json) = pra::bitbucket_request(action, reference)?;
                let enabled = || provider_enabled(&self.settings, PullRequestProvider::Bitbucket);
                let authority = BitbucketRequestAuthority {
                    service: self,
                    reference: reference.clone(),
                    stamp: granted.stamp,
                };
                let transport = crate::review_action_io::BitbucketTransport::new(
                    &self.bitbucket_limits,
                    &*io,
                    &enabled,
                    &authority,
                );
                if matches!(action, pra::PullRequestAction::Merge { .. }) {
                    // BitBucket's merge takes no expected head, so the live
                    // commits are read first and must still be the ones the
                    // view last read.
                    let sender = crate::bitbucket_review::BitbucketReviewSender::new(
                        &self.bitbucket_limits,
                        &*io,
                        &enabled,
                        &authority,
                    );
                    pra::bitbucket_merge_guard(&sender.commits(reference), granted.basis.as_ref())?;
                }
                let flow = match method {
                    pra::BitbucketMethod::Post => transport.post(&url, json),
                    pra::BitbucketMethod::Put => transport.put(&url, json),
                    pra::BitbucketMethod::Delete => transport.delete(&url),
                };
                pra::read_bitbucket(flow)?;
            }
        }
        self.pull_request_details.invalidate(&key);
        Ok(())
    }

    /// Explicit Abandon of one unfinished operation, under its execution
    /// lock: preserve every confirmed or uncertain ledger effect, attempt
    /// GitHub cleanup only when current authorisation permits it and the
    /// pending review carries no foreign content, and always make the local
    /// terminal transition. A cleanup that is unauthorised, failed or
    /// uncertain is recorded as a pending review that may remain; it is
    /// never blindly repeated.
    pub fn abandon_review_operation(
        &self,
        reference: &PullRequestReference,
    ) -> Result<(), review_actions::DraftMutationRefusal> {
        let operation = self
            .action_store
            .unfinished_operation(reference)
            .map_err(draft_refusal)?
            .ok_or(review_actions::DraftMutationRefusal::NoOperation)?;
        let lock = self.action_store.execution_lock(&operation.id);
        let _guard = match lock.try_lock() {
            Ok(Some(guard)) => guard,
            Ok(None) => return Err(review_actions::DraftMutationRefusal::OperationLive),
            Err(error) => return Err(draft_refusal(error.into())),
        };
        let current = self
            .action_store
            .operation(&operation.id)
            .map_err(draft_refusal)?
            .ok_or(review_actions::DraftMutationRefusal::NoOperation)?;
        if current.phase.is_terminal() {
            return Err(review_actions::DraftMutationRefusal::OperationFinished);
        }
        self.abandon_operation(&current)
    }

    /// One operation read under its execution lock: a live phase can only be
    /// crash residue once the lock is held, and becomes `paused` before the
    /// explicit action proceeds.
    fn normalise_under_lock(
        &self,
        operation: crate::review_action_store::ActionOperation,
    ) -> Result<crate::review_action_store::ActionOperation, review_actions::DraftMutationRefusal>
    {
        if !operation.phase.is_live() {
            return Ok(operation);
        }
        let paused = self
            .action_store
            .journal_phase(
                &operation.id,
                review_actions::OperationPhase::Paused,
                Some(
                    "the previous run stopped before its next transition; resume or abandon it explicitly"
                        .to_string(),
                ),
            )
            .map_err(draft_refusal)?;
        self.notify_operation(&paused);
        Ok(paused)
    }

    // ------------------------------------------------------- the operation runner
    //
    // Every run holds its operation's execution lock for its whole length,
    // nests every store transaction inside it, journals each transition
    // before the write it precedes, and stops at the first answer it cannot
    // prove. Nothing here continues automatically after an interruption:
    // only `resume_review_operation` and `abandon_review_operation` cross
    // from paused to a provider mutation.

    /// The runner's transport: whatever this process injected, or the real
    /// one. No request below reaches a provider except through the sender's
    /// authority, which repeats current authorisation before every one.
    fn run_operation(
        &self,
        operation: &crate::review_action_store::ActionOperation,
        start: Option<&review_actions::LedgerStep>,
    ) -> Result<(), review_actions::DraftMutationRefusal> {
        match operation.frozen_draft.reference.provider {
            PullRequestProvider::Github => self.run_github_operation(operation, start),
            PullRequestProvider::Bitbucket => self.run_bitbucket_operation(operation, start),
        }
    }

    /// Notifies the operation's new state only when the journal actually
    /// changed. Every native window answers an operation notice by reading
    /// action state, and that read reconciles a paused operation; a
    /// reconciliation that proved nothing new and notified anyway would
    /// loop for as long as the window stays open.
    fn notify_operation_if_changed(
        &self,
        before: Option<&crate::review_action_store::ActionOperation>,
        after: &crate::review_action_store::ActionOperation,
    ) {
        if before != Some(after) {
            self.notify_operation(after);
        }
    }

    fn notify_operation(&self, operation: &crate::review_action_store::ActionOperation) {
        self.notify_action(review_actions::ActionInvalidation::Operation {
            reference: operation.frozen_draft.reference.clone(),
            phase: operation.phase,
        });
    }

    /// Durably pauses the operation with the reviewer's sentence, and stops.
    fn pause_operation(
        &self,
        operation: &crate::review_action_store::ActionOperation,
        reason: impl Into<String>,
    ) -> Result<(), review_actions::DraftMutationRefusal> {
        let reason = reason.into();
        let before = self
            .action_store
            .operation(&operation.id)
            .map_err(draft_refusal)?;
        let paused = self
            .action_store
            .journal_phase(
                &operation.id,
                review_actions::OperationPhase::Paused,
                Some(reason),
            )
            .map_err(draft_refusal)?;
        self.notify_operation_if_changed(before.as_ref(), &paused);
        Ok(())
    }

    /// Records one step's confirmed effect, whole or with no provider id it
    /// could trust, and the phase the journal is left in: a write still in
    /// its run stays `running`, while a confirmation a reconciliation read
    /// proves leaves the operation paused for the reviewer's explicit
    /// Resume.
    fn confirm_step_in(
        &self,
        operation: &crate::review_action_store::ActionOperation,
        step: &review_actions::LedgerStep,
        provider_id: Option<String>,
        phase: review_actions::OperationPhase,
        last_error: Option<String>,
    ) -> Result<crate::review_action_store::ActionOperation, review_actions::DraftMutationRefusal>
    {
        let confirmed = self
            .action_store
            .journal_outcome(
                &operation.id,
                step,
                review_actions::LedgerOutcome::Confirmed { provider_id },
                phase,
                last_error,
            )
            .map_err(draft_refusal)?;
        self.notify_operation(&confirmed);
        Ok(confirmed)
    }

    /// One confirmed write of a run still in progress.
    fn confirm_step(
        &self,
        operation: &crate::review_action_store::ActionOperation,
        step: &review_actions::LedgerStep,
        provider_id: Option<String>,
    ) -> Result<crate::review_action_store::ActionOperation, review_actions::DraftMutationRefusal>
    {
        self.confirm_step_in(
            operation,
            step,
            provider_id,
            review_actions::OperationPhase::Running,
            None,
        )
    }

    /// One step a reconciliation read proved landed: confirmed, and the
    /// operation left paused so the next mutation waits for Resume.
    fn confirm_step_paused(
        &self,
        operation: &crate::review_action_store::ActionOperation,
        step: &review_actions::LedgerStep,
        provider_id: Option<String>,
        reason: &str,
    ) -> Result<crate::review_action_store::ActionOperation, review_actions::DraftMutationRefusal>
    {
        self.confirm_step_in(
            operation,
            step,
            provider_id,
            review_actions::OperationPhase::Paused,
            Some(reason.to_string()),
        )
    }

    /// Records one step as failed, which no run under the same credential
    /// retries, and leaves the operation paused.
    fn fail_step(
        &self,
        operation: &crate::review_action_store::ActionOperation,
        step: &review_actions::LedgerStep,
        reason: impl Into<String>,
    ) -> Result<(), review_actions::DraftMutationRefusal> {
        let reason = reason.into();
        let failed = self
            .action_store
            .journal_outcome(
                &operation.id,
                step,
                review_actions::LedgerOutcome::Failed {
                    reason: reason.clone(),
                },
                review_actions::OperationPhase::Paused,
                Some(reason),
            )
            .map_err(draft_refusal)?;
        self.notify_operation(&failed);
        Ok(())
    }

    /// Removes a step's durable attempting marker after a complete read
    /// proved its write absent, leaving the step eligible for an explicit
    /// Resume.
    fn step_absent(
        &self,
        operation: &crate::review_action_store::ActionOperation,
        step: &review_actions::LedgerStep,
        reason: impl Into<String>,
    ) -> Result<(), review_actions::DraftMutationRefusal> {
        let absent = self
            .action_store
            .journal_absent(&operation.id, step, Some(reason.into()))
            .map_err(draft_refusal)?;
        self.notify_operation(&absent);
        Ok(())
    }

    /// Keeps a step uncertain and the operation paused: no read proved
    /// whether the write landed, and no run may guess.
    fn leave_step_uncertain(
        &self,
        operation: &crate::review_action_store::ActionOperation,
        step: &review_actions::LedgerStep,
        reason: impl Into<String>,
    ) -> Result<(), review_actions::DraftMutationRefusal> {
        let before = self
            .action_store
            .operation(&operation.id)
            .map_err(draft_refusal)?;
        let uncertain = self
            .action_store
            .journal_outcome(
                &operation.id,
                step,
                review_actions::LedgerOutcome::Uncertain,
                review_actions::OperationPhase::Paused,
                Some(reason.into()),
            )
            .map_err(draft_refusal)?;
        self.notify_operation_if_changed(before.as_ref(), &uncertain);
        Ok(())
    }

    /// The completed submission's one durable transition, its receipt and
    /// then the ordinary detail read that returns submitted threads through
    /// the same model as content created elsewhere. Never an optimistic
    /// injection into the detail.
    fn finish_submission(
        &self,
        operation: &crate::review_action_store::ActionOperation,
        review_id: Option<String>,
    ) -> Result<(), review_actions::DraftMutationRefusal> {
        let summary_present = !operation.frozen_draft.summary.trim().is_empty();
        // GitHub always applies a decision as its submit event; BitBucket's
        // Comment has no endpoint of its own, so its content writes are the
        // whole operation and no decision was applied.
        let decision = match operation.frozen_draft.reference.provider {
            PullRequestProvider::Github => Some(operation.frozen_draft.decision),
            PullRequestProvider::Bitbucket => (operation.frozen_draft.decision
                != review_actions::ReviewDecision::Comment)
                .then_some(operation.frozen_draft.decision),
        };
        let (finished, cleared) = self
            .action_store
            .journal_submitted(&operation.id, review_id, decision, summary_present)
            .map_err(draft_refusal)?;
        let reference = finished.frozen_draft.reference.clone();
        // Dropped before the windows hear of the submission: a window reads
        // the detail again when it does, and must not be answered from the
        // entry that predates the submitted threads.
        self.pull_request_details.invalidate(&reference.key());
        if let Some(draft) = cleared {
            self.notify_action(review_actions::ActionInvalidation::Draft {
                reference: draft.reference,
                revision: draft.revision,
            });
        }
        self.notify_operation(&finished);
        #[cfg(not(test))]
        {
            if let Ok(handle) = tokio::runtime::Handle::try_current() {
                let service = self.clone();
                let refresh = reference.clone();
                handle.spawn(async move {
                    let _ = service.pull_request_detail(refresh, false, false).await;
                });
            }
        }
        #[cfg(test)]
        {
            self.scheduled_refreshes.lock().unwrap().push(reference);
        }
        Ok(())
    }

    // ---------------------------------------------------------- GitHub

    fn run_github_operation(
        &self,
        operation: &crate::review_action_store::ActionOperation,
        start: Option<&review_actions::LedgerStep>,
    ) -> Result<(), review_actions::DraftMutationRefusal> {
        use crate::github_review as gh;

        let reference = operation.frozen_draft.reference.clone();
        let io = self.review_action_io();
        let enabled = || provider_enabled(&self.settings, PullRequestProvider::Github);
        let authority = GithubRequestAuthority {
            service: self,
            reference: reference.clone(),
            stamp: operation.stamp.clone(),
        };
        let sender = gh::GithubReviewSender::new(&self.github_limits, &*io, &enabled, &authority);

        let Some(node_id) = self.github.trusted_pr_node_id(&reference.key()) else {
            return self.pause_operation(
                operation,
                "the pull request's trusted provider identity is not in the current snapshot",
            );
        };
        let steps = review_actions::operation_steps(&operation.frozen_draft, true);
        let from = step_position(&steps, start);

        let Some(review_id) = self.ensure_github_review(operation, &sender, &node_id)? else {
            return Ok(());
        };

        for (at, step) in steps.iter().enumerate() {
            if at < from {
                continue;
            }
            let Some(current) = self
                .action_store
                .operation(&operation.id)
                .map_err(draft_refusal)?
            else {
                return Err(review_actions::DraftMutationRefusal::NoOperation);
            };
            match ledger_outcome(&current, step) {
                Some(review_actions::LedgerOutcome::Confirmed { .. }) => continue,
                Some(review_actions::LedgerOutcome::Uncertain) => {
                    return self.pause_operation(
                        &current,
                        "the step has an attempt no reconciliation read has decided",
                    )
                }
                Some(review_actions::LedgerOutcome::Failed { reason }) => {
                    return self.pause_operation(
                        &current,
                        format!(
                            "the step failed and is not retried under this credential: {reason}"
                        ),
                    )
                }
                None => {}
            }
            match step {
                review_actions::LedgerStep::InlineComment { .. }
                | review_actions::LedgerStep::Reply { .. } => {
                    if !self.write_github_item(&current, &sender, &review_id, &node_id, step)? {
                        return Ok(());
                    }
                }
                review_actions::LedgerStep::Summary => {
                    // The summary has no write of its own on GitHub: the
                    // submit's body carries it, and that submit confirms it
                    // beside the decision.
                }
                review_actions::LedgerStep::Decision => {
                    return self.submit_github_operation(&current, &sender, &review_id, &node_id);
                }
            }
        }

        // Every step was already confirmed, yet the operation is not
        // terminal: a crash between the submit's answer and its one durable
        // transition. The state read decides it; nothing is written.
        self.reconcile_github_final(operation, &sender, &review_id)
            .map(|_| ())
    }

    /// The recorded or adopted pending review, creating the owned one only
    /// when a whole pass proves none exists and no unrelated review would be
    /// touched. `None` means the run stopped and the operation is paused.
    fn ensure_github_review(
        &self,
        operation: &crate::review_action_store::ActionOperation,
        sender: &crate::github_review::GithubReviewSender<'_>,
        node_id: &str,
    ) -> Result<Option<String>, review_actions::DraftMutationRefusal> {
        if let Some(recorded) = operation.pending_review_id.clone() {
            return match self.github_look(&operation.id, sender, node_id)? {
                PendingLook::Found(review) if review.id == recorded => Ok(Some(recorded)),
                PendingLook::Found(_) => {
                    self.pause_operation(
                        operation,
                        "the operation's marked review is not the one it recorded",
                    )?;
                    Ok(None)
                }
                PendingLook::Absent => {
                    // The review is not pending. If the submit was attempted,
                    // its stable state decides; otherwise it vanished and
                    // nothing here re-creates it.
                    let attempted = operation
                        .ledger
                        .iter()
                        .any(|entry| entry.step == review_actions::LedgerStep::Decision);
                    if attempted {
                        self.reconcile_github_final(operation, sender, &recorded)?;
                    } else {
                        self.pause_operation(
                            operation,
                            "the operation's owned pending review is no longer pending on GitHub",
                        )?;
                    }
                    Ok(None)
                }
                PendingLook::Stopped => Ok(None),
            };
        }

        match self.github_look(&operation.id, sender, node_id)? {
            PendingLook::Found(review) => {
                let recorded = self
                    .action_store
                    .journal_review_id(&operation.id, &review.id)
                    .map_err(draft_refusal)?;
                self.notify_operation(&recorded);
                Ok(Some(review.id))
            }
            PendingLook::Stopped => Ok(None),
            PendingLook::Absent => self.create_github_review(operation, sender, node_id),
        }
    }

    fn create_github_review(
        &self,
        operation: &crate::review_action_store::ActionOperation,
        sender: &crate::github_review::GithubReviewSender<'_>,
        node_id: &str,
    ) -> Result<Option<String>, review_actions::DraftMutationRefusal> {
        use crate::github_review as gh;

        let marker = gh::operation_marker(&operation.id);
        let mut retried = false;
        loop {
            let creation = sender.create_review(&gh::CreateVariables::new(
                node_id.to_string(),
                operation.frozen_draft.basis.head.clone(),
                marker.clone(),
                new_record_id(),
            ));
            match creation {
                gh::Creation::Created { review_id } => {
                    let recorded = self
                        .action_store
                        .journal_review_id(&operation.id, &review_id)
                        .map_err(draft_refusal)?;
                    self.notify_operation(&recorded);
                    return Ok(Some(review_id));
                }
                gh::Creation::RateLimited { .. } => {
                    self.pause_operation(
                        operation,
                        "the provider rate-limited the pending review's creation; the deadline holds until it passes",
                    )?;
                    return Ok(None);
                }
                gh::Creation::Permission(refused) => {
                    let reason = crate::review_action_io::permission_reason(refused);
                    self.pause_operation(operation, reason)?;
                    return Ok(None);
                }
                gh::Creation::Stale => {
                    self.pause_operation(
                        operation,
                        "GitHub does not accept the frozen head commit for a new pending review",
                    )?;
                    return Ok(None);
                }
                gh::Creation::Refused(reason) => {
                    self.pause_operation(operation, review_actions::worded(reason))?;
                    return Ok(None);
                }
                gh::Creation::Unresolved => {
                    if retried {
                        self.pause_operation(
                            operation,
                            "the pending review's creation could not be proven either way",
                        )?;
                        return Ok(None);
                    }
                    retried = true;
                    // A whole pass decides it: the marked review confirms the
                    // create, and its proved absence permits the one retry.
                    match self.github_look(&operation.id, sender, node_id)? {
                        PendingLook::Found(review) => {
                            let recorded = self
                                .action_store
                                .journal_review_id(&operation.id, &review.id)
                                .map_err(draft_refusal)?;
                            self.notify_operation(&recorded);
                            return Ok(Some(review.id));
                        }
                        PendingLook::Stopped => return Ok(None),
                        PendingLook::Absent => continue,
                    }
                }
            }
        }
    }

    /// One whole pending-state pass and what it proves about this
    /// operation's ownership, without any provider mutation.
    fn github_look(
        &self,
        operation_id: &str,
        sender: &crate::github_review::GithubReviewSender<'_>,
        node_id: &str,
    ) -> Result<PendingLook, review_actions::DraftMutationRefusal> {
        use crate::github_review as gh;

        let Some(operation) = self
            .action_store
            .operation(operation_id)
            .map_err(draft_refusal)?
        else {
            return Err(review_actions::DraftMutationRefusal::NoOperation);
        };
        let (reviews, complete) = match sender.pending_pass(node_id) {
            gh::PendingPass::Read { reviews, complete } => (reviews, complete),
            other => {
                self.stop_github_read(&operation, other)?;
                return Ok(PendingLook::Stopped);
            }
        };
        if !complete {
            self.pause_operation(
                &operation,
                "the pending-review read reached its ten-page bound and proved nothing",
            )?;
            return Ok(PendingLook::Stopped);
        }
        let expectations = github_expectations(&operation);
        match gh::adopt(&reviews, &expectations) {
            gh::Adoption::Adopt { review_id } => {
                match reviews.into_iter().find(|r| r.id == review_id) {
                    Some(review) => Ok(PendingLook::Found(review)),
                    None => {
                        // coverage:off — `gh::adopt` only ever names the id of a review in
                        // the list it was handed, so this lookup cannot miss; `adopt`'s own
                        // choice is tested in `github_review`.
                        self.pause_operation(
                            &operation,
                            "the pending-review read named a review it did not list",
                        )?;
                        Ok(PendingLook::Stopped)
                        // coverage:on
                    }
                }
            }
            gh::Adoption::None => Ok(PendingLook::Absent),
            gh::Adoption::Pause(pause) => {
                let reason = match pause {
                    gh::Pause::Foreign { review_id: _ } => {
                        "the pending review carries content this operation did not write; handle it on GitHub"
                    }
                    gh::Pause::Unrelated { .. } => {
                        "another pending review exists on the pull request; handle it on GitHub before this operation continues"
                    }
                    gh::Pause::Both { .. } => {
                        "the pending review carries foreign content beside unrelated pending reviews; handle it on GitHub"
                    }
                };
                self.pause_operation(&operation, reason)?;
                Ok(PendingLook::Stopped)
            }
        }
    }

    fn stop_github_read(
        &self,
        operation: &crate::review_action_store::ActionOperation,
        pass: crate::github_review::PendingPass,
    ) -> Result<(), review_actions::DraftMutationRefusal> {
        use crate::github_review as gh;
        let reason = match pass {
            gh::PendingPass::RateLimited { .. } => {
                "the provider rate-limited the pending-review read; the deadline holds until it passes"
                    .to_string()
            }
            gh::PendingPass::Permission(refused) => {
                crate::review_action_io::permission_reason(refused).to_string()
            }
            gh::PendingPass::Stale => {
                "the pull request's provider state is no longer current".to_string()
            }
            gh::PendingPass::Refused(reason) => review_actions::worded(reason),
            gh::PendingPass::Unresolved => "the pending-review read proved nothing".to_string(),
            gh::PendingPass::Read { .. } => {
                "the pending-review read answered no reviews it could trust".to_string()
            }
        };
        self.pause_operation(operation, reason)
    }

    /// One frozen inline comment or reply, written onto the owned pending
    /// review after a fresh whole pass, journalled attempting first. `false`
    /// means the run stopped with the operation paused.
    fn write_github_item(
        &self,
        operation: &crate::review_action_store::ActionOperation,
        sender: &crate::github_review::GithubReviewSender<'_>,
        review_id: &str,
        node_id: &str,
        step: &review_actions::LedgerStep,
    ) -> Result<bool, review_actions::DraftMutationRefusal> {
        use crate::github_review as gh;

        let item_id = match step {
            review_actions::LedgerStep::InlineComment { item }
            | review_actions::LedgerStep::Reply { item } => item.clone(),
            _ => return Ok(true),
        };
        let Some(item) = frozen_item(&operation.frozen_draft, &item_id) else {
            self.fail_step(
                operation,
                step,
                "the frozen step names no item of the frozen draft",
            )?;
            return Ok(false);
        };
        let body = item_body(item).to_string();
        let marker = gh::item_marker(&operation.id, &item_id);
        let provisional = gh::provisional_body(&marker, &body);

        // Before changing the review: a whole pass proving it is still ours
        // and still solely its ledger's. The same pass shows whether this
        // item's write already landed — a write whose answer timed out and
        // that a read proved absent can still arrive later — and a landed
        // write is confirmed, never written twice.
        match self.github_look(&operation.id, sender, node_id)? {
            PendingLook::Found(review) if review.id == review_id => {
                match review_marker(&review, &marker) {
                    MarkerLook::Absent => {}
                    MarkerLook::Found(comment_id) => {
                        self.confirm_step(operation, step, Some(comment_id))?;
                        return Ok(true);
                    }
                    MarkerLook::Ambiguous
                    | MarkerLook::Uncertain
                    | MarkerLook::RateLimited
                    | MarkerLook::Permission(_)
                    | MarkerLook::Refused(_) => {
                        self.pause_operation(
                            operation,
                            "the item's marker is already in the review in a form nothing may repeat",
                        )?;
                        return Ok(false);
                    }
                }
            }
            PendingLook::Found(_) => {
                self.pause_operation(
                    operation,
                    "the operation's marked review is not the one it recorded",
                )?;
                return Ok(false);
            }
            PendingLook::Absent => {
                self.pause_operation(
                    operation,
                    "the owned pending review is no longer pending on GitHub",
                )?;
                return Ok(false);
            }
            PendingLook::Stopped => return Ok(false),
        }

        let attempted = self
            .action_store
            .journal_attempt(&operation.id, step)
            .map_err(draft_refusal)?;
        self.notify_operation(&attempted);

        let outcome = match item {
            review_actions::DraftItem::PlacedInline {
                path,
                side,
                line,
                start_line,
                ..
            } => sender.add_thread(&gh::AddThreadVariables {
                pull_request_review_id: review_id.to_string(),
                path: path.clone(),
                line: *line,
                side: *side,
                start_line: *start_line,
                body: provisional,
            }),
            review_actions::DraftItem::PlacedReply { target, .. } => {
                sender.add_reply(&gh::AddReplyVariables {
                    pull_request_review_id: review_id.to_string(),
                    thread_id: target.clone(),
                    body: provisional,
                })
            }
            review_actions::DraftItem::UnplacedInline { .. }
            | review_actions::DraftItem::UnplacedReply { .. } => {
                self.fail_step(
                    operation,
                    step,
                    "a frozen step names an unplaced item, which no write may invent",
                )?;
                return Ok(false);
            }
        };

        match outcome {
            gh::Addition::Added { comment_id, .. } => {
                self.confirm_step(operation, step, Some(comment_id))?;
                // After every mutation, one whole pass: the review must
                // still be ours, whole and free of foreign content.
                match self.github_look(&operation.id, sender, node_id)? {
                    PendingLook::Found(_) => Ok(true),
                    PendingLook::Absent => {
                        self.pause_operation(
                            operation,
                            "the owned pending review is no longer pending on GitHub",
                        )?;
                        Ok(false)
                    }
                    PendingLook::Stopped => Ok(false),
                }
            }
            gh::Addition::RateLimited { .. } => {
                self.leave_step_uncertain(
                    operation,
                    step,
                    "the provider rate-limited the item write; a read must decide it before any resume",
                )?;
                Ok(false)
            }
            gh::Addition::Permission(refused) => {
                let reason = crate::review_action_io::permission_reason(refused);
                self.fail_step(operation, step, reason)?;
                Ok(false)
            }
            gh::Addition::Stale => {
                self.fail_step(
                    operation,
                    step,
                    "GitHub refused the item's anchor as unprocessable; a stale anchor is never retried against another line",
                )?;
                Ok(false)
            }
            gh::Addition::Refused(reason) => {
                self.step_absent(operation, step, review_actions::worded(reason))?;
                Ok(false)
            }
            gh::Addition::Unresolved => {
                self.reconcile_github_item(operation, step, &marker, sender, node_id)?;
                Ok(false)
            }
        }
    }

    /// Decides one unresolved item write from a whole pending pass: exactly
    /// one marker confirms it, absence in a complete pass removes its
    /// attempting entry for an explicit Resume, and anything less leaves it
    /// uncertain and paused.
    fn reconcile_github_item(
        &self,
        operation: &crate::review_action_store::ActionOperation,
        step: &review_actions::LedgerStep,
        marker: &str,
        sender: &crate::github_review::GithubReviewSender<'_>,
        node_id: &str,
    ) -> Result<(), review_actions::DraftMutationRefusal> {
        use crate::github_review as gh;

        let Some(review_id) = operation.pending_review_id.as_deref() else {
            return self.leave_step_uncertain(
                operation,
                step,
                "the item write's answer was lost and no pending review is recorded",
            );
        };
        let (reviews, complete) =
            match sender.pending_pass(node_id) {
                gh::PendingPass::Read { reviews, complete } => (reviews, complete),
                _ => return self.leave_step_uncertain(
                    operation,
                    step,
                    "the item write's answer was lost and the reconciliation read proved nothing",
                ),
            };
        let Some(review) = reviews.iter().find(|review| review.id == review_id) else {
            return self.leave_step_uncertain(
                operation,
                step,
                "the item write's answer was lost and the owned pending review was not in the read",
            );
        };
        match review_marker(review, marker) {
            MarkerLook::Found(comment_id) => {
                self.confirm_step_paused(
                    operation,
                    step,
                    Some(comment_id),
                    "the item write was confirmed by a reconciliation read; Resume continues",
                )?;
                Ok(())
            }
            MarkerLook::Absent if complete => self.step_absent(
                operation,
                step,
                "the item write was proven absent; Resume may attempt it again",
            ),
            MarkerLook::Absent => self.leave_step_uncertain(
                operation,
                step,
                "the item write's reconciliation read reached its bound",
            ),
            MarkerLook::Ambiguous => self.leave_step_uncertain(
                operation,
                step,
                "the item write's marker was duplicated or unreadable; nothing may be repeated",
            ),
            MarkerLook::Uncertain
            | MarkerLook::RateLimited
            | MarkerLook::Permission(_)
            | MarkerLook::Refused(_) => self.leave_step_uncertain(
                operation,
                step,
                "the item write's reconciliation read proved nothing",
            ),
        }
    }

    /// Cleans every item marker off the owned review, then submits it with
    /// the clean summary and the frozen decision's event. `false` means the
    /// run stopped with the operation paused.
    /// The owned review is no longer pending before this run submitted it.
    /// Only a submit this operation journalled — its answer perhaps lost —
    /// is decided by the review's state read; with none attempted, nothing
    /// of this operation's can have submitted it, so the decision is left
    /// untouched and the run pauses (Abandon's own state read then names
    /// what became of the review).
    fn github_review_left_pending(
        &self,
        operation: &crate::review_action_store::ActionOperation,
        sender: &crate::github_review::GithubReviewSender<'_>,
        review_id: &str,
    ) -> Result<(), review_actions::DraftMutationRefusal> {
        let current = self
            .action_store
            .operation(&operation.id)
            .map_err(draft_refusal)?
            .ok_or(review_actions::DraftMutationRefusal::NoOperation)?;
        let attempted = current
            .ledger
            .iter()
            .any(|entry| entry.step == review_actions::LedgerStep::Decision);
        if attempted {
            self.reconcile_github_final(&current, sender, review_id)
        } else {
            self.pause_operation(
                &current,
                "the owned pending review is no longer pending on GitHub",
            )
        }
    }

    fn submit_github_operation(
        &self,
        operation: &crate::review_action_store::ActionOperation,
        sender: &crate::github_review::GithubReviewSender<'_>,
        review_id: &str,
        node_id: &str,
    ) -> Result<(), review_actions::DraftMutationRefusal> {
        use crate::github_review as gh;

        match self.github_look(&operation.id, sender, node_id)? {
            PendingLook::Found(review) if review.id == review_id => {
                if !self.clean_github_markers(operation, sender, &review, node_id)? {
                    return Ok(());
                }
            }
            PendingLook::Found(_) => {
                return self.pause_operation(
                    operation,
                    "the operation's marked review is not the one it recorded",
                )
            }
            PendingLook::Absent => {
                return self.github_review_left_pending(operation, sender, review_id);
            }
            PendingLook::Stopped => return Ok(()),
        }

        // The cleanup changed the review, so one whole pass proves it is
        // still exactly ours — every comment clean and named — immediately
        // before the submit.
        match self.github_look(&operation.id, sender, node_id)? {
            PendingLook::Found(review) if review.id == review_id => {}
            PendingLook::Found(_) => {
                return self.pause_operation(
                    operation,
                    "the operation's marked review is not the one it recorded",
                )
            }
            PendingLook::Absent => {
                return self.github_review_left_pending(operation, sender, review_id);
            }
            PendingLook::Stopped => return Ok(()),
        }

        let Some(current) = self
            .action_store
            .operation(&operation.id)
            .map_err(draft_refusal)?
        else {
            return Err(review_actions::DraftMutationRefusal::NoOperation);
        };
        if let Some(entry) = current
            .ledger
            .iter()
            .find(|entry| entry.step == review_actions::LedgerStep::Decision)
        {
            match entry.outcome {
                review_actions::LedgerOutcome::Confirmed { .. } => {
                    return self.finish_submission(&current, Some(review_id.to_string()))
                }
                review_actions::LedgerOutcome::Uncertain => {
                    return self.reconcile_github_final(&current, sender, review_id)
                }
                review_actions::LedgerOutcome::Failed { ref reason } => {
                    return self.pause_operation(
                        &current,
                        format!("the decision failed and is not retried: {reason}"),
                    )
                }
            }
        }

        let attempted = self
            .action_store
            .journal_attempt(&current.id, &review_actions::LedgerStep::Decision)
            .map_err(draft_refusal)?;
        self.notify_operation(&attempted);

        let event = github_submit_event(current.frozen_draft.decision);
        let final_answer = sender.submit_review(&gh::SubmitReviewVariables {
            review_id: review_id.to_string(),
            event,
            body: current.frozen_draft.summary.clone(),
        });
        match final_answer {
            gh::Final::Completed {
                review_id: submitted,
                status: gh::ReviewStatus::Submitted(submitted_as),
                ..
            } if submitted_as == event => self.finish_submission(&current, Some(submitted)),
            gh::Final::Completed { status, .. } => match status {
                gh::ReviewStatus::Pending => self.step_absent(
                    &current,
                    &review_actions::LedgerStep::Decision,
                    "the submission did not land; Resume may submit it again",
                ),
                gh::ReviewStatus::Dismissed => self.fail_step(
                    &current,
                    &review_actions::LedgerStep::Decision,
                    "the pending review was dismissed by another client",
                ),
                gh::ReviewStatus::Submitted(_) => self.leave_step_uncertain(
                    &current,
                    &review_actions::LedgerStep::Decision,
                    SUBMITTED_OTHERWISE,
                ),
                gh::ReviewStatus::Unknown => self.leave_step_uncertain(
                    &current,
                    &review_actions::LedgerStep::Decision,
                    "the submission's answer named no state this build trusts",
                ),
            },
            gh::Final::RateLimited { .. } => self.leave_step_uncertain(
                &current,
                &review_actions::LedgerStep::Decision,
                "the provider rate-limited the submission; a read must decide it before any resume",
            ),
            gh::Final::Permission(refused) => {
                let reason = crate::review_action_io::permission_reason(refused);
                self.fail_step(&current, &review_actions::LedgerStep::Decision, reason)
            }
            gh::Final::Stale => self.fail_step(
                &current,
                &review_actions::LedgerStep::Decision,
                "GitHub refused the submission as stale",
            ),
            gh::Final::Refused(reason) => self.step_absent(
                &current,
                &review_actions::LedgerStep::Decision,
                review_actions::worded(reason),
            ),
            // The submit's own reply never names a missing node; read as
            // any other answer that proves nothing.
            gh::Final::Missing | gh::Final::Unresolved => {
                self.reconcile_github_final(&current, sender, review_id)
            }
        }
    }

    /// Removes each confirmed item's marker from the owned review before
    /// submission, retaining the review-level operation marker. A body that
    /// is neither its clean prose nor its exact provisional form proves
    /// foreign content and stops the run.
    fn clean_github_markers(
        &self,
        operation: &crate::review_action_store::ActionOperation,
        sender: &crate::github_review::GithubReviewSender<'_>,
        review: &crate::github_review::PendingReview,
        node_id: &str,
    ) -> Result<bool, review_actions::DraftMutationRefusal> {
        use crate::github_review as gh;

        let steps = review_actions::operation_steps(&operation.frozen_draft, true);
        for step in &steps {
            let item_id = match step {
                review_actions::LedgerStep::InlineComment { item }
                | review_actions::LedgerStep::Reply { item } => item,
                _ => continue,
            };
            let Some(item) = frozen_item(&operation.frozen_draft, item_id) else {
                // coverage:off — the steps walked here were derived, just above, from this
                // same frozen draft's items, so each names an item the lookup finds.
                self.fail_step(operation, step, "the frozen step names no frozen item")?;
                return Ok(false);
                // coverage:on
            };
            let clean = item_body(item).to_string();
            let marker = gh::item_marker(&operation.id, item_id);
            let provisional = gh::provisional_body(&marker, &clean);
            let Some(entry) = operation.ledger.iter().find(|entry| entry.step == *step) else {
                self.pause_operation(
                    operation,
                    "a content step has no ledger entry before submission",
                )?;
                return Ok(false);
            };
            let review_actions::LedgerOutcome::Confirmed {
                provider_id: Some(comment_id),
            } = &entry.outcome
            else {
                self.pause_operation(
                    operation,
                    "a content step has no confirmed provider id before submission",
                )?;
                return Ok(false);
            };
            let Some(comment) = review
                .comments
                .nodes
                .iter()
                .find(|comment| comment.id == *comment_id)
            else {
                self.pause_operation(
                    operation,
                    "a confirmed comment is missing from the owned pending review",
                )?;
                return Ok(false);
            };
            if comment.body == clean {
                continue;
            }
            // Neither its clean prose nor its exact provisional form: any
            // other body was written by another hand, and no edit may
            // overwrite it.
            if comment.body != provisional {
                self.pause_operation(
                    operation,
                    "an owned pending comment carries content this operation did not write",
                )?;
                return Ok(false);
            }
            let attempting = self
                .action_store
                .journal_phase(
                    &operation.id,
                    review_actions::OperationPhase::Attempting,
                    None,
                )
                .map_err(draft_refusal)?;
            self.notify_operation(&attempting);
            match sender.clean_comment(&gh::CommentCleanupVariables {
                comment_id: comment_id.clone(),
                body: clean.clone(),
            }) {
                gh::Cleanup::Cleaned { body, .. } if body == clean => {}
                gh::Cleanup::Cleaned { .. } => {
                    self.pause_operation(
                        operation,
                        "the cleanup edit left a body other than the frozen prose",
                    )?;
                    return Ok(false);
                }
                gh::Cleanup::RateLimited { .. } => {
                    self.pause_operation(
                        operation,
                        "the provider rate-limited a cleanup edit; the deadline holds until it passes",
                    )?;
                    return Ok(false);
                }
                gh::Cleanup::Permission(refused) => {
                    let reason = crate::review_action_io::permission_reason(refused);
                    self.pause_operation(operation, reason)?;
                    return Ok(false);
                }
                gh::Cleanup::Stale => {
                    self.pause_operation(operation, "GitHub refused the cleanup edit as stale")?;
                    return Ok(false);
                }
                gh::Cleanup::Refused(reason) => {
                    self.pause_operation(operation, review_actions::worded(reason))?;
                    return Ok(false);
                }
                gh::Cleanup::Unresolved => {
                    // A whole pass decides whether the edit landed: the
                    // clean body confirms it, its exact provisional body
                    // proves it did not (and Resume may clean again), and
                    // anything else pauses.
                    match self.github_look(&operation.id, sender, node_id)? {
                        PendingLook::Found(after) => {
                            match after.comments.nodes.iter().find(|c| c.id == *comment_id) {
                                Some(c) if c.body == clean => {}
                                Some(c) if c.body == comment.body => {
                                    self.pause_operation(
                                        operation,
                                        "the cleanup edit did not land; Resume may clean it again",
                                    )?;
                                    return Ok(false);
                                }
                                _ => {
                                    self.pause_operation(
                                        operation,
                                        "the cleanup edit's result could not be reconciled",
                                    )?;
                                    return Ok(false);
                                }
                            }
                        }
                        _ => {
                            self.pause_operation(
                                operation,
                                "the cleanup edit's result could not be reconciled",
                            )?;
                            return Ok(false);
                        }
                    }
                }
            }
        }
        let running = self
            .action_store
            .journal_phase(&operation.id, review_actions::OperationPhase::Running, None)
            .map_err(draft_refusal)?;
        self.notify_operation(&running);
        Ok(true)
    }

    /// Reads the stable review state over the recorded review id and
    /// finishes when it proves the submission landed; otherwise leaves the
    /// operation paused and its decision unsettled.
    fn reconcile_github_final(
        &self,
        operation: &crate::review_action_store::ActionOperation,
        sender: &crate::github_review::GithubReviewSender<'_>,
        review_id: &str,
    ) -> Result<(), review_actions::DraftMutationRefusal> {
        use crate::github_review as gh;

        let Some(current) = self
            .action_store
            .operation(&operation.id)
            .map_err(draft_refusal)?
        else {
            return Err(review_actions::DraftMutationRefusal::NoOperation);
        };
        // A previously confirmed decision is the submit's own durable
        // outcome; nothing more needs reading.
        if let Some(review_actions::LedgerEntry {
            outcome: review_actions::LedgerOutcome::Confirmed { .. },
            ..
        }) = current
            .ledger
            .iter()
            .find(|entry| entry.step == review_actions::LedgerStep::Decision)
        {
            return self.finish_submission(&current, Some(review_id.to_string()));
        }
        match sender.review_state(&gh::ReviewStateVariables {
            review_id: review_id.to_string(),
        }) {
            gh::Final::Completed {
                status: gh::ReviewStatus::Submitted(submitted_as),
                ..
            } if submitted_as == github_submit_event(current.frozen_draft.decision) => {
                self.finish_submission(&current, Some(review_id.to_string()))
            }
            gh::Final::Completed {
                status: gh::ReviewStatus::Submitted(_),
                ..
            } => self.leave_step_uncertain(
                &current,
                &review_actions::LedgerStep::Decision,
                SUBMITTED_OTHERWISE,
            ),
            gh::Final::Completed {
                status: gh::ReviewStatus::Pending,
                ..
            } => self.step_absent(
                &current,
                &review_actions::LedgerStep::Decision,
                "the submission was proven absent; Resume may submit it again",
            ),
            gh::Final::Completed { .. } => self.leave_step_uncertain(
                &current,
                &review_actions::LedgerStep::Decision,
                "the review's state is not one this build trusts",
            ),
            gh::Final::RateLimited { .. } => self.leave_step_uncertain(
                &current,
                &review_actions::LedgerStep::Decision,
                "the provider rate-limited the review's state read",
            ),
            // A refused read proves nothing about whether the submit landed:
            // the decision stays uncertain, never failed, so the receipt and
            // partial result keep it as a possible effect.
            gh::Final::Permission(refused) => {
                let reason = crate::review_action_io::permission_reason(refused);
                self.leave_step_uncertain(&current, &review_actions::LedgerStep::Decision, reason)
            }
            gh::Final::Stale => self.leave_step_uncertain(
                &current,
                &review_actions::LedgerStep::Decision,
                "the review's state read was refused as stale",
            ),
            gh::Final::Refused(reason) => self.leave_step_uncertain(
                &current,
                &review_actions::LedgerStep::Decision,
                review_actions::worded(reason),
            ),
            // The review was deleted (on github.com, or by another client):
            // this submission never landed and never can, but the step is
            // not retried onto a review that no longer exists.
            gh::Final::Missing => self.leave_step_uncertain(
                &current,
                &review_actions::LedgerStep::Decision,
                "the operation's review no longer exists on GitHub; nothing was submitted",
            ),
            gh::Final::Unresolved => self.leave_step_uncertain(
                &current,
                &review_actions::LedgerStep::Decision,
                "the review's state could not be read",
            ),
        }
    }

    // ------------------------------------------------------- BitBucket

    fn run_bitbucket_operation(
        &self,
        operation: &crate::review_action_store::ActionOperation,
        start: Option<&review_actions::LedgerStep>,
    ) -> Result<(), review_actions::DraftMutationRefusal> {
        use crate::bitbucket_review as bb;

        let reference = operation.frozen_draft.reference.clone();
        let io = self.review_action_io();
        let enabled = || provider_enabled(&self.settings, PullRequestProvider::Bitbucket);
        let authority = BitbucketRequestAuthority {
            service: self,
            reference: reference.clone(),
            stamp: operation.stamp.clone(),
        };
        let sender =
            bb::BitbucketReviewSender::new(&self.bitbucket_limits, &*io, &enabled, &authority);

        let steps = review_actions::operation_steps(&operation.frozen_draft, false);
        let from = step_position(&steps, start);

        for (at, step) in steps.iter().enumerate() {
            if at < from {
                continue;
            }
            let Some(current) = self
                .action_store
                .operation(&operation.id)
                .map_err(draft_refusal)?
            else {
                return Err(review_actions::DraftMutationRefusal::NoOperation);
            };
            match ledger_outcome(&current, step) {
                Some(review_actions::LedgerOutcome::Confirmed { .. }) => continue,
                Some(review_actions::LedgerOutcome::Uncertain) => {
                    return self.pause_operation(
                        &current,
                        "the step has an attempt no reconciliation read has decided",
                    )
                }
                Some(review_actions::LedgerOutcome::Failed { reason }) => {
                    return self.pause_operation(
                        &current,
                        format!(
                            "the step failed and is not retried under this credential: {reason}"
                        ),
                    )
                }
                None => {}
            }
            match step {
                review_actions::LedgerStep::InlineComment { .. }
                | review_actions::LedgerStep::Reply { .. }
                | review_actions::LedgerStep::Summary => {
                    // The step Resume starts from may be one a read proved
                    // absent earlier — perhaps moments after a timed-out POST
                    // that BitBucket then committed. That proof is not
                    // refreshed by time, so the marker is read again before
                    // any repeat: a write found once is confirmed, never
                    // posted twice, and anything inconclusive posts nothing.
                    if start == Some(step) {
                        match self.recheck_bitbucket_step(&current, &sender, &reference, step)? {
                            Recheck::Write => {}
                            Recheck::Confirmed => continue,
                            Recheck::Stopped => return Ok(()),
                        }
                    }
                    if !self.write_bitbucket_item(&current, &sender, step)? {
                        return Ok(());
                    }
                }
                review_actions::LedgerStep::Decision => {
                    return self.decide_bitbucket_operation(&current, &sender);
                }
            }
        }

        // Every step was confirmed but the operation is not terminal: one
        // durable transition finishes it.
        self.finish_bitbucket_submission(operation)
    }

    /// The read before Resume repeats a BitBucket content step: its marker
    /// read fresh, so a write that landed after an earlier absence proof is
    /// confirmed instead of posted again.
    fn recheck_bitbucket_step(
        &self,
        operation: &crate::review_action_store::ActionOperation,
        sender: &crate::bitbucket_review::BitbucketReviewSender<'_>,
        reference: &PullRequestReference,
        step: &review_actions::LedgerStep,
    ) -> Result<Recheck, review_actions::DraftMutationRefusal> {
        let Some(marker) = step_marker(&operation.id, step) else {
            return Ok(Recheck::Write);
        };
        match self.bitbucket_marker(sender, reference, &marker) {
            MarkerLook::Absent => Ok(Recheck::Write),
            MarkerLook::Found(comment_id) => {
                self.confirm_step(operation, step, Some(comment_id))?;
                Ok(Recheck::Confirmed)
            }
            MarkerLook::Ambiguous => {
                self.pause_operation(
                    operation,
                    "the step's marker is already on the pull request more than once; nothing may be repeated",
                )?;
                Ok(Recheck::Stopped)
            }
            MarkerLook::Uncertain
            | MarkerLook::RateLimited
            | MarkerLook::Permission(_)
            | MarkerLook::Refused(_) => {
                self.pause_operation(
                    operation,
                    "the read before repeating the step proved nothing; nothing was posted",
                )?;
                Ok(Recheck::Stopped)
            }
        }
    }

    fn finish_bitbucket_submission(
        &self,
        operation: &crate::review_action_store::ActionOperation,
    ) -> Result<(), review_actions::DraftMutationRefusal> {
        match self
            .action_store
            .operation(&operation.id)
            .map_err(draft_refusal)?
        {
            None => Err(review_actions::DraftMutationRefusal::NoOperation),
            Some(current) if current.phase.is_terminal() => Ok(()),
            Some(current) => self.finish_submission(&current, None),
        }
    }

    fn write_bitbucket_item(
        &self,
        operation: &crate::review_action_store::ActionOperation,
        sender: &crate::bitbucket_review::BitbucketReviewSender<'_>,
        step: &review_actions::LedgerStep,
    ) -> Result<bool, review_actions::DraftMutationRefusal> {
        use crate::bitbucket_review as bb;
        use crate::github_review as gh;

        let provisional = match step {
            review_actions::LedgerStep::Summary => {
                let body = operation.frozen_draft.summary.clone();
                let marker = gh::item_marker(&operation.id, "summary");
                gh::provisional_body(&marker, &body)
            }
            review_actions::LedgerStep::InlineComment { item }
            | review_actions::LedgerStep::Reply { item } => {
                let item_id = item.clone();
                let Some(frozen) = frozen_item(&operation.frozen_draft, &item_id) else {
                    self.fail_step(
                        operation,
                        step,
                        "the frozen step names no item of the frozen draft",
                    )?;
                    return Ok(false);
                };
                let marker = gh::item_marker(&operation.id, &item_id);
                gh::provisional_body(&marker, item_body(frozen))
            }
            review_actions::LedgerStep::Decision => return Ok(true),
        };

        let attempted = self
            .action_store
            .journal_attempt(&operation.id, step)
            .map_err(draft_refusal)?;
        self.notify_operation(&attempted);

        let reference = &operation.frozen_draft.reference;
        let basis = &operation.frozen_draft.basis;
        let run = match step {
            review_actions::LedgerStep::Summary => sender.write_summary(
                reference,
                basis,
                &bb::SummaryVariables { body: provisional },
            ),
            review_actions::LedgerStep::InlineComment { item }
            | review_actions::LedgerStep::Reply { item } => {
                let Some(item) = frozen_item(&operation.frozen_draft, item) else {
                    return Ok(false);
                };
                match item {
                    review_actions::DraftItem::PlacedInline {
                        path,
                        side,
                        line,
                        start_line,
                        ..
                    } => sender.write_inline(
                        reference,
                        basis,
                        &bb::InlineVariables {
                            path: path.clone(),
                            line: *line,
                            side: *side,
                            start_line: *start_line,
                            body: provisional,
                        },
                    ),
                    review_actions::DraftItem::PlacedReply { target, .. } => {
                        let Ok(target) = target.parse::<u64>() else {
                            self.fail_step(
                                operation,
                                step,
                                "the frozen reply target is not a BitBucket comment id",
                            )?;
                            return Ok(false);
                        };
                        sender.write_reply(
                            reference,
                            basis,
                            &bb::ReplyVariables {
                                in_reply_to: target,
                                body: provisional,
                            },
                        )
                    }
                    review_actions::DraftItem::UnplacedInline { .. }
                    | review_actions::DraftItem::UnplacedReply { .. } => {
                        self.fail_step(
                            operation,
                            step,
                            "a frozen step names an unplaced item, which no write may invent",
                        )?;
                        return Ok(false);
                    }
                }
            }
            review_actions::LedgerStep::Decision => return Ok(true),
        };

        self.settle_bitbucket_write(operation, step, run)
    }

    fn settle_bitbucket_write(
        &self,
        operation: &crate::review_action_store::ActionOperation,
        step: &review_actions::LedgerStep,
        run: crate::bitbucket_review::WriteRun,
    ) -> Result<bool, review_actions::DraftMutationRefusal> {
        use crate::bitbucket_review as bb;

        match run {
            bb::WriteRun::Sent(outcome) => match outcome {
                bb::WriteOutcome::Written { comment_id } => {
                    self.confirm_step(operation, step, Some(comment_id))?;
                    Ok(true)
                }
                bb::WriteOutcome::RateLimited { .. } => {
                    self.leave_step_uncertain(
                        operation,
                        step,
                        "the provider rate-limited the write; a read must decide it before any resume",
                    )?;
                    Ok(false)
                }
                bb::WriteOutcome::Permission(refused) => {
                    let reason = crate::review_action_io::permission_reason(refused);
                    self.fail_step(operation, step, reason)?;
                    Ok(false)
                }
                bb::WriteOutcome::Stale => {
                    self.fail_step(
                        operation,
                        step,
                        "BitBucket refused the write's anchor as unprocessable",
                    )?;
                    Ok(false)
                }
                bb::WriteOutcome::Refused(reason) => {
                    self.step_absent(operation, step, review_actions::worded(reason))?;
                    Ok(false)
                }
                bb::WriteOutcome::Unresolved => {
                    self.reconcile_bitbucket_item(operation, step)?;
                    Ok(false)
                }
            },
            bb::WriteRun::NotSent(commit) => {
                self.settle_bitbucket_unattempted(operation, step, commit)?;
                Ok(false)
            }
            bb::WriteRun::BasisMoved { outcome, .. } => {
                match outcome {
                    bb::WriteOutcome::Written { comment_id } => {
                        let confirmed = self.confirm_step(operation, step, Some(comment_id))?;
                        self.pause_operation(
                            &confirmed,
                            "the pull request's commits moved while the write was in flight; the confirmed effect remains",
                        )?;
                    }
                    bb::WriteOutcome::Unresolved => {
                        self.leave_step_uncertain(
                            operation,
                            step,
                            "the write raced a commit change and its marker cannot be trusted",
                        )?;
                    }
                    _ => {
                        self.pause_operation(
                            operation,
                            "the write's basis changed and its answer proved nothing",
                        )?;
                    }
                }
                Ok(false)
            }
            bb::WriteRun::Unverified { outcome, .. } => {
                match outcome {
                    bb::WriteOutcome::Written { comment_id } => {
                        let confirmed = self.confirm_step(operation, step, Some(comment_id))?;
                        self.pause_operation(
                            &confirmed,
                            "the write landed but the commits after it could not be proven",
                        )?;
                    }
                    _ => {
                        self.leave_step_uncertain(
                            operation,
                            step,
                            "the write's commits after it could not be proven",
                        )?;
                    }
                }
                Ok(false)
            }
        }
    }

    /// Nothing was sent because the guard stopped first: a moved commit is
    /// a stale basis no resume retries, while a rate-limited or unreadable
    /// before-read removes the attempting marker for an explicit Resume.
    fn settle_bitbucket_unattempted(
        &self,
        operation: &crate::review_action_store::ActionOperation,
        step: &review_actions::LedgerStep,
        commit: crate::bitbucket_review::CommitRead,
    ) -> Result<(), review_actions::DraftMutationRefusal> {
        use crate::bitbucket_review as bb;

        match commit {
            bb::CommitRead::Read { .. } => self.fail_step(
                operation,
                step,
                "the pull request's commits moved before the write, which is now stale",
            ),
            bb::CommitRead::RateLimited { .. } => self.step_absent(
                operation,
                step,
                "the provider rate-limited the commit read; Resume may retry it after the deadline",
            ),
            bb::CommitRead::Permission(refused) => {
                let reason = crate::review_action_io::permission_reason(refused);
                self.fail_step(operation, step, reason)
            }
            bb::CommitRead::Refused(reason) => {
                self.step_absent(operation, step, review_actions::worded(reason))
            }
            bb::CommitRead::Unresolved => self.step_absent(
                operation,
                step,
                "the pull request's commits could not be read before the write",
            ),
        }
    }

    fn reconcile_bitbucket_item(
        &self,
        operation: &crate::review_action_store::ActionOperation,
        step: &review_actions::LedgerStep,
    ) -> Result<(), review_actions::DraftMutationRefusal> {
        let Some(marker) = step_marker(&operation.id, step) else {
            return self.leave_step_uncertain(
                operation,
                step,
                "the lost write carries no marker to reconcile",
            );
        };
        let reference = operation.frozen_draft.reference.clone();
        let io = self.review_action_io();
        let enabled = || provider_enabled(&self.settings, PullRequestProvider::Bitbucket);
        let authority = BitbucketRequestAuthority {
            service: self,
            reference: reference.clone(),
            stamp: operation.stamp.clone(),
        };
        let sender = crate::bitbucket_review::BitbucketReviewSender::new(
            &self.bitbucket_limits,
            &*io,
            &enabled,
            &authority,
        );
        match self.bitbucket_marker(&sender, &reference, &marker) {
            MarkerLook::Found(comment_id) => {
                self.confirm_step_paused(
                    operation,
                    step,
                    Some(comment_id),
                    "the write was confirmed by a reconciliation read; Resume continues",
                )?;
                Ok(())
            }
            MarkerLook::Absent => self.step_absent(
                operation,
                step,
                "the write was proven absent; Resume may attempt it again",
            ),
            MarkerLook::Ambiguous => self.leave_step_uncertain(
                operation,
                step,
                "the write's marker was duplicated; nothing may be repeated",
            ),
            MarkerLook::Uncertain => self.leave_step_uncertain(
                operation,
                step,
                "the write's reconciliation read reached its bound",
            ),
            MarkerLook::RateLimited => self.leave_step_uncertain(
                operation,
                step,
                "the provider rate-limited the reconciliation read",
            ),
            // A refused read proves nothing about whether the write landed:
            // the step stays uncertain, never failed.
            MarkerLook::Permission(refused) => {
                let reason = crate::review_action_io::permission_reason(refused);
                self.leave_step_uncertain(operation, step, reason)
            }
            MarkerLook::Refused(reason) => {
                self.leave_step_uncertain(operation, step, review_actions::worded(reason))
            }
        }
    }

    fn bitbucket_marker(
        &self,
        sender: &crate::bitbucket_review::BitbucketReviewSender<'_>,
        reference: &PullRequestReference,
        marker: &str,
    ) -> MarkerLook {
        use crate::bitbucket_review as bb;
        use crate::github_review as gh;

        let mut budget = crate::review_action_io::PageBudget::full();
        let mut search = gh::MarkerSearch::new();
        let mut after: Option<String> = None;
        loop {
            if !budget.spend() {
                return MarkerLook::Uncertain;
            }
            match sender.comment_page(reference, after.as_deref()) {
                bb::CommentsRead::Page(page) => {
                    let next = page.next.clone();
                    search.seek(&page, marker);
                    match next {
                        Some(link) => after = Some(link),
                        None => {
                            return match search.outcome(true) {
                                gh::Search::Found { comment_id } => MarkerLook::Found(comment_id),
                                gh::Search::Absent => MarkerLook::Absent,
                                gh::Search::Ambiguous => MarkerLook::Ambiguous,
                                gh::Search::Uncertain => MarkerLook::Uncertain,
                            }
                        }
                    }
                }
                bb::CommentsRead::RateLimited { .. } => return MarkerLook::RateLimited,
                bb::CommentsRead::Permission(refused) => return MarkerLook::Permission(refused),
                bb::CommentsRead::Refused(reason) => return MarkerLook::Refused(reason),
                bb::CommentsRead::Unresolved => return MarkerLook::Uncertain,
            }
        }
    }

    fn decide_bitbucket_operation(
        &self,
        operation: &crate::review_action_store::ActionOperation,
        sender: &crate::bitbucket_review::BitbucketReviewSender<'_>,
    ) -> Result<(), review_actions::DraftMutationRefusal> {
        use crate::bitbucket_review as bb;

        let step = review_actions::LedgerStep::Decision;
        let decision = operation.frozen_draft.decision;
        let (_, state) = self.review_resolution(&operation.frozen_draft.reference);
        let provenance =
            match state
                .snapshot
                .as_ref()
                .and_then(|snapshot| snapshot.row.as_ref())
            {
                Some(review_actions::SnapshotRow::Trusted { provenance, .. }) => *provenance,
                _ => return self.pause_operation(
                    operation,
                    "the pull request's trusted provider identity is not in the current snapshot",
                ),
            };

        let attempted = self
            .action_store
            .journal_attempt(&operation.id, &step)
            .map_err(draft_refusal)?;
        self.notify_operation(&attempted);

        let run = sender.decide(
            &operation.frozen_draft.reference,
            &operation.frozen_draft.basis,
            &operation.stamp.actor,
            decision,
            provenance,
        );
        match run {
            bb::DecisionRun::AlreadyApplied
            | bb::DecisionRun::Sent
            | bb::DecisionRun::Reconciled => {
                self.confirm_step(operation, &step, None)?;
                self.finish_bitbucket_submission(operation)
            }
            bb::DecisionRun::NotSent(commit) => {
                self.settle_bitbucket_unattempted(operation, &step, commit)
            }
            bb::DecisionRun::NotAttempted(read) => match read {
                bb::ParticipantRead::State(_) => self.fail_step(
                    operation,
                    &step,
                    "another decision already stands on the actor's participant entry",
                ),
                bb::ParticipantRead::RateLimited { .. } => self.step_absent(
                    operation,
                    &step,
                    "the provider rate-limited the participant read; Resume may retry after the deadline",
                ),
                bb::ParticipantRead::Permission(refused) => {
                    let reason = crate::review_action_io::permission_reason(refused);
                    self.fail_step(operation, &step, reason)
                }
                bb::ParticipantRead::Refused(reason) => {
                    self.step_absent(operation, &step, review_actions::worded(reason))
                }
                bb::ParticipantRead::Unresolved => self.step_absent(
                    operation,
                    &step,
                    "the participant read proved nothing; nothing was sent",
                ),
            },
            bb::DecisionRun::Unavailable => self.step_absent(
                operation,
                &step,
                "the provider does not currently offer this decision for the pull request's row; nothing was sent",
            ),
            bb::DecisionRun::Refused(answer) => match answer {
                bb::DecisionAnswer::Applied => {
                    self.confirm_step(operation, &step, None)?;
                    self.finish_bitbucket_submission(operation)
                }
                bb::DecisionAnswer::RateLimited { .. } => self.leave_step_uncertain(
                    operation,
                    &step,
                    "the provider rate-limited the decision; a read must decide it before any resume",
                ),
                bb::DecisionAnswer::Permission(refused) => {
                    let reason = crate::review_action_io::permission_reason(refused);
                    self.fail_step(operation, &step, reason)
                }
                bb::DecisionAnswer::Stale => self.fail_step(
                    operation,
                    &step,
                    "BitBucket refused the decision as stale",
                ),
                bb::DecisionAnswer::Refused(reason) => {
                    self.step_absent(operation, &step, review_actions::worded(reason))
                }
                bb::DecisionAnswer::Unresolved => self.leave_step_uncertain(
                    operation,
                    &step,
                    "the decision's answer proved nothing",
                ),
            },
            bb::DecisionRun::Absent { .. } => self.step_absent(
                operation,
                &step,
                "the decision's write was proven absent; Resume may attempt it again",
            ),
            bb::DecisionRun::BasisMoved { answer, .. } => {
                match answer {
                    bb::DecisionAnswer::Applied => {
                        let confirmed = self.confirm_step(operation, &step, None)?;
                        self.pause_operation(
                            &confirmed,
                            "the pull request's commits moved while the decision was in flight; the confirmed effect remains",
                        )?;
                    }
                    _ => {
                        self.leave_step_uncertain(
                            operation,
                            &step,
                            "the decision raced a commit change and its effect cannot be trusted",
                        )?;
                    }
                }
                Ok(())
            }
            bb::DecisionRun::Unverified { answer, .. } => {
                match answer {
                    bb::DecisionAnswer::Applied => {
                        let confirmed = self.confirm_step(operation, &step, None)?;
                        self.pause_operation(
                            &confirmed,
                            "the decision landed but the commits after it could not be proven",
                        )?;
                    }
                    _ => {
                        self.leave_step_uncertain(
                            operation,
                            &step,
                            "the decision's commits after it could not be proven",
                        )?;
                    }
                }
                Ok(())
            }
        }
    }

    // --------------------------------------------------- resumes and reads

    /// One paused operation's read-only reconciliation, under its execution
    /// lock: uncertain ledger entries become confirmed when a whole read
    /// proves the marked object, absent when it proves none, and stay
    /// uncertain otherwise. No provider mutation, no phase `running`.
    fn reconcile_paused_operation(
        &self,
        operation: &crate::review_action_store::ActionOperation,
    ) -> Result<(), review_actions::DraftMutationRefusal> {
        let (_, state) = self.review_resolution(&operation.frozen_draft.reference);
        if review_actions::authorise_reconciliation(&state, &operation.stamp).is_err() {
            // Nothing may be read under a credential or actor that no longer
            // matches; the operation stays exactly as it was.
            return Ok(());
        }
        let provider = operation.frozen_draft.reference.provider;
        let unsettled = operation
            .ledger
            .iter()
            .any(|entry| entry.outcome == review_actions::LedgerOutcome::Uncertain);
        if unsettled {
            match provider {
                PullRequestProvider::Github => self.reconcile_github_operation(operation)?,
                PullRequestProvider::Bitbucket => self.reconcile_bitbucket_operation(operation)?,
            }
        }
        // Every step confirmed but the one terminal transition missing:
        // a crash after a submit's answer. Finish through the provider's
        // own state read, never by guessing.
        let Some(current) = self
            .action_store
            .operation(&operation.id)
            .map_err(draft_refusal)?
        else {
            return Ok(());
        };
        if current.phase.is_terminal() {
            return Ok(());
        }
        let steps = review_actions::operation_steps(
            &current.frozen_draft,
            provider == PullRequestProvider::Github,
        );
        if steps.iter().all(|step| {
            matches!(
                ledger_outcome(&current, step),
                Some(review_actions::LedgerOutcome::Confirmed { .. })
            )
        }) {
            match provider {
                PullRequestProvider::Github => {
                    if let Some(review_id) = current.pending_review_id.clone() {
                        let reference = current.frozen_draft.reference.clone();
                        let io = self.review_action_io();
                        let enabled =
                            || provider_enabled(&self.settings, PullRequestProvider::Github);
                        let authority = GithubRequestAuthority {
                            service: self,
                            reference: reference.clone(),
                            stamp: current.stamp.clone(),
                        };
                        let sender = crate::github_review::GithubReviewSender::new(
                            &self.github_limits,
                            &*io,
                            &enabled,
                            &authority,
                        );
                        self.reconcile_github_final(&current, &sender, &review_id)?;
                    }
                }
                PullRequestProvider::Bitbucket => {
                    self.finish_submission(&current, None)?;
                }
            }
        }
        Ok(())
    }

    fn reconcile_github_operation(
        &self,
        operation: &crate::review_action_store::ActionOperation,
    ) -> Result<(), review_actions::DraftMutationRefusal> {
        use crate::github_review as gh;

        let reference = operation.frozen_draft.reference.clone();
        let io = self.review_action_io();
        let enabled = || provider_enabled(&self.settings, PullRequestProvider::Github);
        let authority = GithubRequestAuthority {
            service: self,
            reference: reference.clone(),
            stamp: operation.stamp.clone(),
        };
        let sender = gh::GithubReviewSender::new(&self.github_limits, &*io, &enabled, &authority);
        let Some(node_id) = self.github.trusted_pr_node_id(&reference.key()) else {
            return Ok(());
        };

        for step in operation.ledger.iter().map(|entry| entry.step.clone()) {
            let Some(current) = self
                .action_store
                .operation(&operation.id)
                .map_err(draft_refusal)?
            else {
                return Ok(());
            };
            let Some(entry) = current.ledger.iter().find(|entry| entry.step == step) else {
                continue;
            };
            if entry.outcome != review_actions::LedgerOutcome::Uncertain {
                continue;
            }
            match &step {
                review_actions::LedgerStep::InlineComment { item }
                | review_actions::LedgerStep::Reply { item } => {
                    let marker = gh::item_marker(&current.id, item);
                    self.reconcile_github_item(&current, &step, &marker, &sender, &node_id)?;
                }
                review_actions::LedgerStep::Decision => {
                    if let Some(review_id) = current.pending_review_id.clone() {
                        self.reconcile_github_final(&current, &sender, &review_id)?;
                    }
                }
                review_actions::LedgerStep::Summary => {
                    // The submit's own transaction settles the summary; no
                    // separate read exists for it.
                }
            }
        }
        Ok(())
    }

    fn reconcile_bitbucket_operation(
        &self,
        operation: &crate::review_action_store::ActionOperation,
    ) -> Result<(), review_actions::DraftMutationRefusal> {
        use crate::bitbucket_review as bb;

        let reference = operation.frozen_draft.reference.clone();
        let io = self.review_action_io();
        let enabled = || provider_enabled(&self.settings, PullRequestProvider::Bitbucket);
        let authority = BitbucketRequestAuthority {
            service: self,
            reference: reference.clone(),
            stamp: operation.stamp.clone(),
        };
        let sender =
            bb::BitbucketReviewSender::new(&self.bitbucket_limits, &*io, &enabled, &authority);

        for step in operation.ledger.iter().map(|entry| entry.step.clone()) {
            let Some(current) = self
                .action_store
                .operation(&operation.id)
                .map_err(draft_refusal)?
            else {
                return Ok(());
            };
            let Some(entry) = current.ledger.iter().find(|entry| entry.step == step) else {
                continue;
            };
            if entry.outcome != review_actions::LedgerOutcome::Uncertain {
                continue;
            }
            match &step {
                review_actions::LedgerStep::InlineComment { .. }
                | review_actions::LedgerStep::Reply { .. }
                | review_actions::LedgerStep::Summary => {
                    let Some(marker) = step_marker(&current.id, &step) else {
                        continue;
                    };
                    match self.bitbucket_marker(&sender, &reference, &marker) {
                        MarkerLook::Found(comment_id) => {
                            self.confirm_step_paused(
                                &current,
                                &step,
                                Some(comment_id),
                                "the write was confirmed by a reconciliation read; Resume continues",
                            )?;
                        }
                        MarkerLook::Absent => {
                            self.step_absent(
                                &current,
                                &step,
                                "the write was proven absent; Resume may attempt it again",
                            )?;
                        }
                        MarkerLook::Ambiguous => {
                            self.pause_operation(
                                &current,
                                "the write's marker was duplicated; nothing may be repeated",
                            )?;
                        }
                        MarkerLook::Uncertain
                        | MarkerLook::RateLimited
                        | MarkerLook::Permission(_)
                        | MarkerLook::Refused(_) => {}
                    }
                }
                review_actions::LedgerStep::Decision => {
                    match sender.participant_state(&reference, &current.stamp.actor) {
                        bb::ParticipantRead::State(state)
                            if state.matches(current.frozen_draft.decision) =>
                        {
                            self.confirm_step_paused(
                                &current,
                                &step,
                                None,
                                "the decision was confirmed by a reconciliation read",
                            )?;
                            self.finish_bitbucket_submission(&current)?;
                        }
                        bb::ParticipantRead::State(bb::ParticipantState::Absent) => {
                            self.step_absent(
                                &current,
                                &step,
                                "the decision was proven absent; Resume may attempt it again",
                            )?;
                        }
                        _ => {}
                    }
                }
            }
        }
        // A content-only operation whose writes all reconciled confirms the
        // completion here.
        let Some(current) = self
            .action_store
            .operation(&operation.id)
            .map_err(draft_refusal)?
        else {
            return Ok(());
        };
        if !current.phase.is_terminal() {
            let steps = review_actions::operation_steps(&current.frozen_draft, false);
            if steps.iter().all(|step| {
                matches!(
                    ledger_outcome(&current, step),
                    Some(review_actions::LedgerOutcome::Confirmed { .. })
                )
            }) {
                self.finish_submission(&current, None)?;
            }
        }
        Ok(())
    }

    /// An explicit Resume's whole body, under the operation's execution
    /// lock: re-read, re-authorise, persist `running`, then skip every
    /// confirmed step and stop at the first unresolved one.
    fn resume_operation(
        &self,
        operation: &crate::review_action_store::ActionOperation,
    ) -> Result<(), review_actions::DraftMutationRefusal> {
        let Some(current) = self
            .action_store
            .operation(&operation.id)
            .map_err(draft_refusal)?
        else {
            return Err(review_actions::DraftMutationRefusal::NoOperation);
        };
        if current.phase.is_terminal() {
            return Err(review_actions::DraftMutationRefusal::OperationFinished);
        }
        if current.phase.is_live() {
            return Err(review_actions::DraftMutationRefusal::OperationLive);
        }
        let provider = current.frozen_draft.reference.provider;
        let steps = review_actions::operation_steps(
            &current.frozen_draft,
            provider == PullRequestProvider::Github,
        );
        let start = review_actions::resume_step(&steps, &current.ledger).map_err(|reason| {
            review_actions::DraftMutationRefusal::OperationNotEligible { reason }
        })?;
        let Some(start) = start else {
            return self.finish_confirmed_operation(&current);
        };
        match self.review_operation_run_gate(
            &current.frozen_draft.reference,
            &current.stamp,
            &current.frozen_draft,
        ) {
            Ok(_) => {}
            Err(review_actions::DraftMutationRefusal::Blocked { reason }) => {
                self.pause_operation(&current, review_actions::worded(reason))?;
                return Err(review_actions::DraftMutationRefusal::Blocked { reason });
            }
            Err(other) => return Err(other),
        }
        let running = self
            .action_store
            .journal_phase(&current.id, review_actions::OperationPhase::Running, None)
            .map_err(draft_refusal)?;
        self.notify_operation(&running);
        self.run_operation(&running, Some(&start))
    }

    /// Every step confirmed and no operation phase terminal: finish from the
    /// ledger's own confirmed effects, without another provider mutation.
    fn finish_confirmed_operation(
        &self,
        operation: &crate::review_action_store::ActionOperation,
    ) -> Result<(), review_actions::DraftMutationRefusal> {
        let review_id = operation
            .ledger
            .iter()
            .find(|entry| entry.step == review_actions::LedgerStep::Decision)
            .and_then(|entry| match &entry.outcome {
                review_actions::LedgerOutcome::Confirmed { provider_id } => provider_id.clone(),
                _ => None,
            });
        self.finish_submission(operation, review_id)
    }

    /// An explicit Abandon's whole body, under the operation's execution
    /// lock: preserve the ledger, attempt GitHub cleanup only when it is
    /// currently authorised and the content is not foreign, and always make
    /// the local terminal transition.
    fn abandon_operation(
        &self,
        operation: &crate::review_action_store::ActionOperation,
    ) -> Result<(), review_actions::DraftMutationRefusal> {
        let Some(current) = self
            .action_store
            .operation(&operation.id)
            .map_err(draft_refusal)?
        else {
            return Err(review_actions::DraftMutationRefusal::NoOperation);
        };
        if current.phase.is_terminal() {
            return Err(review_actions::DraftMutationRefusal::OperationFinished);
        }
        let mut remaining_pending_review = None;
        let mut submitted_review = None;
        let mut submitted_decision = None;
        let mut last_error = None;
        if current.frozen_draft.reference.provider == PullRequestProvider::Github {
            if let Some(review_id) = current.pending_review_id.clone() {
                match self.cleanup_github_review(&current, &review_id)? {
                    CleanupEnd::Clean => {}
                    CleanupEnd::Remains { reason } => {
                        remaining_pending_review = Some(review_id);
                        last_error = Some(reason);
                    }
                    CleanupEnd::Submitted {
                        review_id,
                        decision,
                    } => {
                        submitted_review = Some(review_id);
                        submitted_decision = decision;
                        last_error = Some(
                            "the review had already been submitted on GitHub; it is published, not deleted"
                                .to_string(),
                        );
                    }
                }
            }
        }
        let receipt = review_actions::ReviewReceipt {
            review_id: submitted_review,
            decision: submitted_decision,
            remaining_pending_review,
        };
        let finished = self
            .action_store
            .journal_finish(
                &current.id,
                review_actions::OperationPhase::Abandoned,
                receipt,
                last_error,
            )
            .map_err(draft_refusal)?;
        self.notify_operation(&finished);
        Ok(())
    }

    /// Deletes the exactly owned pending review when current authorisation
    /// and a whole read permit it, and reconciles the deletion without ever
    /// repeating it blindly.
    fn cleanup_github_review(
        &self,
        operation: &crate::review_action_store::ActionOperation,
        review_id: &str,
    ) -> Result<CleanupEnd, review_actions::DraftMutationRefusal> {
        use crate::github_review as gh;

        let reference = operation.frozen_draft.reference.clone();
        let io = self.review_action_io();
        let enabled = || provider_enabled(&self.settings, PullRequestProvider::Github);
        let authority = GithubRequestAuthority {
            service: self,
            reference: reference.clone(),
            stamp: operation.stamp.clone(),
        };
        let sender = gh::GithubReviewSender::new(&self.github_limits, &*io, &enabled, &authority);
        let Some(node_id) = self.github.trusted_pr_node_id(&reference.key()) else {
            return Ok(CleanupEnd::Remains {
                reason: "the pull request's trusted identity is no longer current; the pending review may remain on GitHub".to_string(),
            });
        };

        // Reads first: identity-only is enough to classify what is there.
        let (reviews, complete) = match sender.pending_pass(&node_id) {
            gh::PendingPass::Read { reviews, complete } => (reviews, complete),
            gh::PendingPass::RateLimited { .. } => {
                return Ok(CleanupEnd::Remains {
                    reason: "GitHub rate-limited the cleanup read; the pending review may remain"
                        .to_string(),
                })
            }
            gh::PendingPass::Permission(refused) => {
                return Ok(CleanupEnd::Remains {
                    reason: format!(
                        "{}; the pending review may remain on GitHub",
                        crate::review_action_io::permission_reason(refused)
                    ),
                })
            }
            gh::PendingPass::Stale | gh::PendingPass::Refused(_) | gh::PendingPass::Unresolved => {
                return Ok(CleanupEnd::Remains {
                    reason: "the pending review could not be read; it may remain on GitHub"
                        .to_string(),
                })
            }
        };
        if !complete {
            return Ok(CleanupEnd::Remains {
                reason: "the pending-review read reached its bound; it may remain on GitHub"
                    .to_string(),
            });
        }
        let Some(review) = reviews.iter().find(|review| review.id == review_id) else {
            // Not pending is not deleted: a submitted review is absent from
            // this list too. Only the review's own state read decides.
            return Ok(self.github_review_gone(&sender, review_id));
        };
        let expectations = github_expectations(operation);
        let owned = review.author.as_deref() == Some(operation.stamp.actor.as_str())
            && review.body == gh::operation_marker(&operation.id)
            && github_comments_within(review, &expectations.items);
        if !owned {
            return Ok(CleanupEnd::Remains {
                reason: "the pending review carries content this operation did not write; handle it on GitHub".to_string(),
            });
        }
        // A deletion is a provider mutation: the full acting gate must
        // still hold, commits and capability included.
        if self
            .review_operation_run_gate(&reference, &operation.stamp, &operation.frozen_draft)
            .is_err()
        {
            return Ok(CleanupEnd::Remains {
                reason: "current authorisation no longer permits cleanup; the pending review may remain on GitHub".to_string(),
            });
        }
        let attempting = self
            .action_store
            .journal_phase(
                &operation.id,
                review_actions::OperationPhase::Attempting,
                None,
            )
            .map_err(draft_refusal)?;
        self.notify_operation(&attempting);
        let removal = sender.delete_review(&gh::DeleteVariables {
            review_id: review_id.to_string(),
        });
        match removal {
            // The reply itself conclusively reports the stable id gone:
            // cleanup is confirmed without another deletion or read.
            gh::Removal::Removed => Ok(CleanupEnd::Clean),
            gh::Removal::RateLimited { .. } => Ok(CleanupEnd::Remains {
                reason: "GitHub rate-limited the cleanup; the pending review may remain"
                    .to_string(),
            }),
            gh::Removal::Permission(refused) => Ok(CleanupEnd::Remains {
                reason: format!(
                    "{}; the pending review may remain on GitHub",
                    crate::review_action_io::permission_reason(refused)
                ),
            }),
            gh::Removal::Stale | gh::Removal::Refused(_) => Ok(CleanupEnd::Remains {
                reason: "the cleanup was refused; the pending review may remain on GitHub"
                    .to_string(),
            }),
            gh::Removal::Unresolved => Ok(self.github_review_gone(&sender, review_id)),
        }
    }

    /// What became of a review the pending list no longer shows, from its
    /// own by-id state read: deleted only when GitHub answers that no node
    /// exists at the id; submitted when it names a submitted state; and
    /// otherwise unknown, so the receipt says it may remain.
    fn github_review_gone(
        &self,
        sender: &crate::github_review::GithubReviewSender<'_>,
        review_id: &str,
    ) -> CleanupEnd {
        use crate::github_review as gh;

        match sender.review_state(&gh::ReviewStateVariables {
            review_id: review_id.to_string(),
        }) {
            gh::Final::Missing => CleanupEnd::Clean,
            gh::Final::Completed {
                status: gh::ReviewStatus::Submitted(event),
                ..
            } => CleanupEnd::Submitted {
                review_id: review_id.to_string(),
                decision: Some(match event {
                    gh::SubmitEvent::Comment => review_actions::ReviewDecision::Comment,
                    gh::SubmitEvent::Approve => review_actions::ReviewDecision::Approve,
                    gh::SubmitEvent::RequestChanges => {
                        review_actions::ReviewDecision::RequestChanges
                    }
                }),
            },
            gh::Final::Completed {
                status: gh::ReviewStatus::Dismissed,
                ..
            } => CleanupEnd::Submitted {
                review_id: review_id.to_string(),
                decision: None,
            },
            _ => CleanupEnd::Remains {
                reason: "the review's state could not be proven; it may remain on GitHub"
                    .to_string(),
            },
        }
    }

    /// Which tracked worktrees each open pull request comes from, and the
    /// reverse — the `get_pull_request_links` snapshot
    /// (`pull-request-worktree-links`: *The Pull-Request Links Snapshot*).
    ///
    /// A local join, computed on read: both providers' current rows against
    /// the warm repositories of [`Self::workspace_views`] — disabled rows are
    /// already filtered out, so a disabled repository never reaches the
    /// remotes reader — and their remembered remotes. No network request and
    /// no credential. With no rows at all (both features off, or nothing open)
    /// it returns at once, so the remotes are never read on that path.
    ///
    /// Async because a remotes memo miss spawns `git remote -v` (one per warm
    /// repository, a `wsl.exe` launch for a WSL-hosted one): that runs on the
    /// blocking pool, as every other git-spawning read does, never on the
    /// desktop's main thread or inline on a tokio worker.
    pub async fn pull_request_links(&self) -> crate::pull_request_links::PullRequestLinks {
        let bitbucket = self.bitbucket_pull_requests();
        let github = self.github_pull_requests();
        if bitbucket.pull_requests.is_empty()
            && github.authored.is_empty()
            && github.review_requested.is_empty()
        {
            return crate::pull_request_links::PullRequestLinks::default();
        }
        let views = self.workspace_views();
        let watcher = self.watcher.clone();
        tokio::task::spawn_blocking(move || {
            join_pull_request_links(&watcher, &bitbucket, &github, &views)
        })
        .await
        .unwrap_or_default()
    }

    /// Start the opt-in BitBucket pull-request poll loop on a background thread
    /// (like [`AppService::spawn_quota_poller`]). While the feature is disabled
    /// the loop only re-checks the flag and never reads a credential or touches
    /// the network; when enabled it refreshes on the configured interval and
    /// emits `CacheEvent::BitbucketPullRequestsUpdated` when the snapshot changes. Call
    /// once at startup — from the desktop shell and the standalone web server,
    /// never from the terminal frontend, which renders no pull-request list.
    pub fn spawn_bitbucket_poller(&self) {
        crate::bitbucket::spawn_poller(
            self.settings.clone(),
            self.watcher.clone(),
            self.bitbucket.clone(),
            self.bitbucket_limits.clone(),
        );
    }

    /// Start the opt-in GitHub pull-request poll loop on a background thread,
    /// the twin of [`AppService::spawn_bitbucket_poller`], emitting
    /// `CacheEvent::GithubPullRequestsUpdated` when the snapshot changes. Call
    /// once at startup — from the desktop shell and the standalone web server,
    /// never from the terminal frontend.
    pub fn spawn_github_poller(&self) {
        crate::github::spawn_poller(
            self.settings.clone(),
            self.watcher.clone(),
            self.github.clone(),
            self.github_limits.clone(),
        );
    }

    /// Authorize a pull-request URL for opening — the service half of the
    /// desktop's `open_pull_request` command. Returns the URL only when it is
    /// exactly the web URL of a row in the *current* BitBucket snapshot or in
    /// either list of the *current* GitHub snapshot
    /// (`github-pull-requests-panel` design D10); any other value is refused, so the frontend gains no general open-URL
    /// capability through it. The caller does the opening. The web transport
    /// exposes no such command at all (`web-ui`: *Link Handling in the Browser
    /// Skin*): opening a URL there would act on the serving host.
    pub fn open_pull_request(&self, url: &str) -> Result<String, String> {
        let listed = !url.is_empty()
            && (self
                .bitbucket
                .get()
                .pull_requests
                .iter()
                .any(|pr| pr.url == url)
                || self.github.get().rows().any(|pr| pr.url == url));
        if listed {
            Ok(url.to_string())
        } else {
            Err("not a pull request in the current list".to_string())
        }
    }

    /// The detail of one pull request — the service half of
    /// `get_pull_request_detail` on both transports (`pull-request-viewer`:
    /// *Detail Reads Are Scoped to the Snapshot*). `manual` says only whether
    /// the ask is a manual refresh, and `cached_only` asks only for what the
    /// cache holds; neither reaches a request.
    ///
    /// A disabled provider refuses without content, a cache-only call
    /// included. The reference is looked up in its provider's current
    /// snapshot, and a read goes only through the matched row's own values,
    /// so nothing the caller supplies beyond the reference reaches a request.
    /// A cache-only call answers the cached detail and its read time, marked
    /// no longer listed when the reference is not listed, or not cached. A
    /// reference not listed answers its cached detail, marked no longer
    /// listed, or not listed, and sends nothing. Otherwise the cache's
    /// freshness rule and the provider's gate apply, and the read runs on the
    /// blocking pool, never on the desktop's main thread: at most one per
    /// pull request, every ask meanwhile receiving its outcome.
    pub async fn pull_request_detail(
        &self,
        reference: PullRequestReference,
        manual: bool,
        cached_only: bool,
    ) -> PullRequestDetailOutcome {
        self.pull_request_detail_with(reference, manual, cached_only, Arc::new(LiveIo))
            .await
    }

    /// [`Self::pull_request_detail`] over `io`: the clock, the credential's
    /// sources and the transport, which tests script.
    pub(crate) async fn pull_request_detail_with(
        &self,
        reference: PullRequestReference,
        manual: bool,
        cached_only: bool,
        io: Arc<dyn DetailIo>,
    ) -> PullRequestDetailOutcome {
        let provider = reference.provider;
        let mut outcome = self
            .unstamped_detail(reference, manual, cached_only, io)
            .await;
        // BitBucket states no permission on a comment: which conversation
        // comments are the reader's own is decided here, against the account
        // the current refresh read (`pull-request-actions`: *Conversation
        // Comment Actions*). GitHub's come with the detail.
        if provider == PullRequestProvider::Bitbucket {
            if let PullRequestDetailOutcome::Detail { detail } = &mut outcome {
                crate::bitbucket_detail::stamp_ownership(
                    &mut detail.conversation,
                    &self.bitbucket.actor_ids(),
                );
            }
        }
        outcome
    }

    /// [`Self::pull_request_detail_with`] before BitBucket's ownership stamp.
    async fn unstamped_detail(
        &self,
        reference: PullRequestReference,
        manual: bool,
        cached_only: bool,
        io: Arc<dyn DetailIo>,
    ) -> PullRequestDetailOutcome {
        let provider = reference.provider;
        if !provider_enabled(&self.settings, provider) {
            return PullRequestDetailOutcome::Refused;
        }
        let key = reference.key();
        let details = &self.pull_request_details;
        let row = match listed_row(&reference, &self.bitbucket.get(), &self.github.get()) {
            Some(row) if !cached_only => row,
            listed => {
                return match details.cached(&key, listed.is_none()) {
                    Some(detail) => PullRequestDetailOutcome::Detail {
                        detail: Box::new(detail),
                    },
                    None if cached_only => PullRequestDetailOutcome::NotCached,
                    None => PullRequestDetailOutcome::NotListed,
                };
            }
        };
        if let Some(detail) = details.fresh(&key, &row, manual, io.now()) {
            return PullRequestDetailOutcome::Detail {
                detail: Box::new(detail),
            };
        }
        let context = self.read_context();
        details
            .read_once(key, move || {
                read_pull_request(&context, provider, row, manual, &*io)
            })
            .await
    }

    /// One file of a pull request's cached detail, as a withheld file's "Load
    /// diff" asks for it — the service half of `get_pull_request_file`
    /// (`pull-request-viewer`: *Detail Reads Are Scoped to the Snapshot*).
    /// `head` and `base` are the commits the view rendered.
    ///
    /// Refused while the provider is disabled, and `Changed` with nothing
    /// cached, against another commit, or for a path not among the detail's
    /// files. A file the budgets withheld, and a file a file read has already
    /// read, come from the cache with no request. A file GitHub sent without
    /// its patch is read by a file read on the blocking pool, only while the
    /// pull request is in GitHub's current snapshot and spelt as its row
    /// spells it, as a detail read is.
    pub async fn pull_request_file(
        &self,
        reference: &PullRequestReference,
        path: &str,
        head: &str,
        base: &str,
    ) -> PullRequestFileOutcome {
        self.pull_request_file_with(reference, path, head, base, Arc::new(LiveIo))
            .await
    }

    /// [`Self::pull_request_file`] over `io`: the clock, the credential's
    /// sources and the transport, which tests script.
    pub(crate) async fn pull_request_file_with(
        &self,
        reference: &PullRequestReference,
        path: &str,
        head: &str,
        base: &str,
        io: Arc<dyn DetailIo>,
    ) -> PullRequestFileOutcome {
        let provider = reference.provider;
        if !provider_enabled(&self.settings, provider) {
            return file_failure(ReadEnd::Abandoned, false);
        }
        let fetch = match self
            .pull_request_details
            .file(&reference.key(), path, head, base)
        {
            Err(FileChanged) => return PullRequestFileOutcome::Changed,
            Ok(FileAnswer::Ready(file)) => return PullRequestFileOutcome::File { file },
            Ok(FileAnswer::Fetch(fetch)) => fetch,
        };
        // Only GitHub sends a file without its patch, and a file read goes
        // only to a pull request its snapshot lists now, as its row spells it.
        let listed = listed_row(reference, &self.bitbucket.get(), &self.github.get())
            .filter(|_| provider == PullRequestProvider::Github)
            .and_then(|row| PullRequestReference::of_row(provider, &row));
        let Some(listed) = listed else {
            return file_failure(ReadEnd::Unavailable, true);
        };
        let context = self.read_context();
        tokio::task::spawn_blocking(move || read_pull_request_file(&context, &listed, fetch, &*io))
            .await
            .unwrap_or_else(|_| file_failure(ReadEnd::Transient, true))
    }

    /// An image file's two versions — the service half of
    /// `get_pull_request_file_image` (`pull-request-viewer`: *Pull-Request
    /// Image Reads*). `head` and `base` are the commits the view rendered.
    ///
    /// Refused while the provider is disabled, and `Changed` with nothing
    /// cached, against another commit, or for a path not among the detail's
    /// files. Otherwise an image read on the blocking pool, only while the
    /// pull request is in its provider's current snapshot and spelt as its
    /// row spells it, as a detail read is. No version's bytes are kept: each
    /// ask reads its versions again.
    pub async fn pull_request_file_image(
        &self,
        reference: &PullRequestReference,
        path: &str,
        head: &str,
        base: &str,
    ) -> PullRequestImageOutcome {
        self.pull_request_file_image_with(reference, path, head, base, Arc::new(LiveIo))
            .await
    }

    /// [`Self::pull_request_file_image`] over `io`: the clock, the
    /// credential's sources and the transport, which tests script.
    pub(crate) async fn pull_request_file_image_with(
        &self,
        reference: &PullRequestReference,
        path: &str,
        head: &str,
        base: &str,
        io: Arc<dyn DetailIo>,
    ) -> PullRequestImageOutcome {
        let provider = reference.provider;
        if !provider_enabled(&self.settings, provider) {
            return image_failure(ReadEnd::Abandoned, false);
        }
        let Ok(fetch) = self
            .pull_request_details
            .image_fetch(&reference.key(), path, head, base)
        else {
            return PullRequestImageOutcome::Changed;
        };
        // An image read goes only to a pull request its snapshot lists now,
        // as its row spells it.
        let listed = listed_row(reference, &self.bitbucket.get(), &self.github.get())
            .and_then(|row| PullRequestReference::of_row(provider, &row));
        let Some(listed) = listed else {
            return image_failure(ReadEnd::Unavailable, true);
        };
        let context = self.read_context();
        tokio::task::spawn_blocking(move || read_pull_request_image(&context, &listed, fetch, &*io))
            .await
            .unwrap_or_else(|_| image_failure(ReadEnd::Transient, true))
    }

    /// A credentialless read authorised only by current published content.
    pub async fn pull_request_content_image(
        &self,
        reference: PullRequestReference,
        body_digest: String,
        source: String,
    ) -> PullRequestContentImageOutcome {
        self.pull_request_content_image_with(
            reference,
            body_digest,
            source,
            Arc::new(LiveContentImageIo),
        )
        .await
    }

    pub(crate) async fn pull_request_content_image_with(
        &self,
        reference: PullRequestReference,
        body_digest: String,
        source: String,
        io: Arc<dyn ContentImageIo>,
    ) -> PullRequestContentImageOutcome {
        let svc = self.clone();
        tokio::task::spawn_blocking(move || {
            let current = || {
                svc.settings
                    .pr_content_loading()
                    .is_ok_and(|p| p.auto_show_images)
                    && provider_enabled(&svc.settings, reference.provider)
                    && listed_row(&reference, &svc.bitbucket.get(), &svc.github.get()).is_some()
            };
            let Some(authority) = svc.pull_request_details.content_image(
                &reference.key(),
                &body_digest,
                &source,
                &current,
            ) else {
                return PullRequestContentImageOutcome::Stale;
            };
            read_content_image(
                &authority.source,
                &svc.content_image_limits,
                &|| {
                    svc.pull_request_details
                        .content_image_current(&authority, &current)
                },
                &*io,
            )
        })
        .await
        .unwrap_or(PullRequestContentImageOutcome::Failed {
            reason: ContentImageFailure::Transient,
            until_unix: None,
        })
    }

    /// Marks one file of a pull request viewed, or unmarks it — the service
    /// half of `set_file_viewed` on both transports (`pull-request-viewer`:
    /// *Review Progress*; design D9). `head` and `base` are the commits the
    /// view rendered.
    ///
    /// Refused, storing nothing, while the provider is disabled, with nothing
    /// cached, against another commit, as a push or a retarget read since
    /// makes it, and for a path not among the cached detail's files. The key
    /// is computed here from the cached detail, never taken from the caller.
    /// A mark creates the pull request's entry and advances its
    /// `lastMarkedHead`; an unmark never creates one. Either includes a file
    /// a skip pattern matches (`review-skip-patterns` design D3). Each
    /// stored mark or unmark raises `review-progress-changed`, carrying the
    /// reference as the detail spells it, on the notice broadcast, so every
    /// window and every served tab re-reads, whichever transport set it.
    pub fn set_file_viewed(
        &self,
        reference: &PullRequestReference,
        path: &str,
        viewed: bool,
        head: &str,
        base: &str,
    ) -> Result<(), String> {
        self.write_review_marks(reference, path, head, |detail, files, rule| {
            review_progress::file_write(detail, files, path, viewed, head, base, rule)
        })
    }

    /// Marks one hunk of a file of a pull request viewed, or unmarks it — the
    /// service half of `set_hunk_viewed` on both transports
    /// (`pull-request-viewer`: *Review Progress*; `review-hunks-viewed` design
    /// D5). `hunk` counts the file's hunks from zero, in the order the view
    /// renders them, and `head` and `base` are the commits the view rendered.
    ///
    /// Refused, storing nothing, in every case [`Self::set_file_viewed`] is,
    /// and while the file's hunks are not known (a file GitHub sent without
    /// its patch, before a file read of it has been kept) or when `hunk` is
    /// past its last one. The hunk's key and its file's are computed here
    /// from the cached detail. Every stored write raises
    /// `review-progress-changed`, as a file's does, and includes a file a
    /// skip pattern matches, as a file's does.
    pub fn set_hunk_viewed(
        &self,
        reference: &PullRequestReference,
        path: &str,
        hunk: usize,
        viewed: bool,
        head: &str,
        base: &str,
    ) -> Result<(), String> {
        self.write_review_marks(reference, path, head, |detail, files, rule| {
            review_progress::hunk_write(detail, files, path, hunk, viewed, head, base, rule)
        })
    }

    /// Includes one file of a pull request in the review, or excludes it —
    /// the service half of `set_file_included` on both transports
    /// (`pull-request-viewer`: *Review Progress*; `review-skip-patterns`
    /// design D2). `head` and `base` are the commits the view rendered.
    ///
    /// Refused, storing nothing, in every case [`Self::set_file_viewed`] is.
    /// Kept by path, never by key, so no push or retarget undoes it. An
    /// inclusion creates the entry, an exclusion never does, and neither
    /// changes a key or advances `lastMarkedHead`. Each stored inclusion or
    /// exclusion raises `review-progress-changed`, as a mark does.
    pub fn set_file_included(
        &self,
        reference: &PullRequestReference,
        path: &str,
        included: bool,
        head: &str,
        base: &str,
    ) -> Result<(), String> {
        self.write_review_marks(reference, path, head, |detail, files, _| {
            review_progress::include_write(detail, files, path, included, head, base)
        })
    }

    /// What every write to review progress shares: refused while the provider
    /// is disabled or with nothing cached; `write_of` checks the request
    /// against the cached detail and computes the write's keys, under the
    /// skip patterns in effect now; a stored write raises
    /// `review-progress-changed`, carrying the reference as the detail spells
    /// it, on the notice broadcast.
    fn write_review_marks(
        &self,
        reference: &PullRequestReference,
        path: &str,
        head: &str,
        write_of: impl FnOnce(
            &PullRequestDetail,
            &[CachedFile],
            &SkipRule,
        ) -> Result<ReviewWrite, String>,
    ) -> Result<(), String> {
        if !provider_enabled(&self.settings, reference.provider) {
            return Err("the pull request's provider is disabled".to_string());
        }
        let key = reference.key();
        let rule = self.settings.skip_rule();
        let (spelt, write) = self
            .pull_request_details
            .with_entry(&key, |detail, files| {
                write_of(detail, files, &rule).map(|write| (detail.reference.clone(), write))
            })
            .ok_or_else(|| "no detail of this pull request is cached".to_string())??;
        let stored = self
            .review_store
            .write_marks(&key, path, &write, head, now_unix())
            .map_err(|error| format!("the review progress could not be saved: {error}"))?;
        if stored {
            self.notify(ServiceNotice::ReviewProgressChanged(spelt));
        }
        Ok(())
    }

    /// The review progress of one pull request — the service half of
    /// `get_review_progress` on both transports (`pull-request-viewer`:
    /// *Review Progress*): each file of its cached detail with its state, and
    /// the counts, against the store as it reads now and the skip patterns
    /// in effect now, so a change to either shows on the next read. Never
    /// the whole store. Refused while the provider is disabled, as
    /// `get_pull_request_detail` is, and with nothing cached, since the
    /// states are the cached files'.
    pub fn review_progress(
        &self,
        reference: &PullRequestReference,
    ) -> Result<ReviewProgress, String> {
        if !provider_enabled(&self.settings, reference.provider) {
            return Err("the pull request's provider is disabled".to_string());
        }
        let key = reference.key();
        let entry = self
            .review_store
            .entry(&key)
            .map_err(|error| format!("the review progress could not be read: {error}"))?;
        let rule = self.settings.skip_rule();
        let groups = self
            .settings
            .group_rule(&review_groups::repository_key(reference));
        self.pull_request_details
            .with_entry(&key, |detail, files| {
                review_progress::progress_grouped(detail, files, entry.as_ref(), &rule, &groups)
            })
            .ok_or_else(|| "no detail of this pull request is cached".to_string())
    }

    /// Stores the review skip patterns, the empty list included — the service
    /// half of `set_review_skip_patterns` on both transports
    /// (`pull-request-viewer`: *Review Skip Patterns*).
    ///
    /// A list the setting does not accept is refused, naming every refused
    /// pattern and why, and nothing is stored. A stored list answers the list
    /// now stored, which the command then emits as
    /// `review-skip-patterns-changed` on its own transport, as
    /// `set_commit_history_enabled` emits its own (`review-skip-patterns`
    /// design D9); every pull-request view hearing it reads its progress
    /// again, under the new rule. A list that cannot be saved is an error.
    pub fn set_review_skip_patterns(
        &self,
        patterns: Vec<String>,
    ) -> Result<SkipPatternsOutcome, String> {
        let refused = self
            .settings
            .set_review_skip_patterns(patterns)
            .map_err(|error| format!("the skip patterns could not be saved: {error}"))?;
        if !refused.is_empty() {
            return Ok(SkipPatternsOutcome::Refused { refused });
        }
        let ReviewSkipPatterns { patterns, .. } = self.settings.review_skip_patterns();
        Ok(SkipPatternsOutcome::Stored(
            ReviewSkipPatternsChangedPayload { patterns },
        ))
    }

    /// Stores the file groups of one repository, named
    /// `provider/owner/repo`, the empty list included, which leaves it with
    /// none — the service half of `set_review_file_groups` on both
    /// transports (`pull-request-viewer`: *Review File Groups*), on the terms
    /// of [`Self::set_review_skip_patterns`]: a list the setting does not
    /// accept is refused, naming everything refused, and nothing is stored;
    /// a stored list answers the repository and the list now stored, which
    /// the command then emits as `review-file-groups-changed`. A name that
    /// is no repository's, or a list that cannot be saved, is an error.
    pub fn set_review_file_groups(
        &self,
        repository: &str,
        groups: Vec<ReviewFileGroup>,
    ) -> Result<FileGroupsOutcome, String> {
        let repository = review_groups::parse_repository(repository)?;
        let refused = self
            .settings
            .set_review_file_groups(&repository, groups)
            .map_err(|error| format!("the file groups could not be saved: {error}"))?;
        if !refused.is_empty() {
            return Ok(FileGroupsOutcome::Refused { refused });
        }
        let groups = self.settings.repository_file_groups(&repository);
        Ok(FileGroupsOutcome::Stored(ReviewFileGroupsChangedPayload {
            repository,
            groups,
        }))
    }

    /// Authorizes a link from a pull request for the platform opener — the
    /// service half of the desktop-only `open_pull_request_link`
    /// (`pull-request-viewer`: *Desktop Link Opener*; design D10). Returns
    /// the href only while the provider is enabled and the reference has a
    /// cached detail, and only when it is an absolute `http` or `https` URL
    /// with a host. It checks the href's form and the cache, not the pull
    /// request's content, and never fetches the href; the caller does the
    /// opening. The web transport exposes no such command, so it opens
    /// nothing on a serving host.
    pub fn open_pull_request_link(
        &self,
        reference: &PullRequestReference,
        href: &str,
    ) -> Result<String, String> {
        if !provider_enabled(&self.settings, reference.provider) {
            return Err("the pull request's provider is disabled".to_string());
        }
        if self
            .pull_request_details
            .with_entry(&reference.key(), |_, _| ())
            .is_none()
        {
            return Err("no detail of this pull request is cached".to_string());
        }
        if !openable_link(href) {
            return Err("only an absolute http or https link with a host opens".to_string());
        }
        Ok(href.to_string())
    }

    /// What a detail read needs of the service.
    fn read_context(&self) -> ReadContext {
        ReadContext {
            settings: self.settings.clone(),
            github_limits: self.github_limits.clone(),
            bitbucket_limits: self.bitbucket_limits.clone(),
            details: self.pull_request_details.clone(),
        }
    }

    /// Sets GitHub's enabled flag — the one path every transport's toggle
    /// goes through (`pull-request-viewer`: *Provider Enabled Flags Stay
    /// Current*, *Shared Backoff and Detail Budget*; `github-pull-requests`:
    /// *GitHub Polling With Caching and Backoff*).
    ///
    /// Disabling drops GitHub's cached details at once and advances its
    /// credential generation, so a read in flight sends nothing more and is
    /// neither cached nor returned. Enabling while the GraphQL deadline holds
    /// publishes and announces an `unavailable` snapshot before returning, so
    /// the tree and any pull-request address say GitHub is unavailable rather
    /// than loading; the first refresh then waits the deadline out. Neither
    /// touches the deadlines or the spent budget. Every write raises
    /// `pull-request-provider-changed` on the notice broadcast.
    ///
    /// A flag that cannot be saved does not change, in memory either
    /// (`SettingsStore` keeps the stored value), so the save's error is
    /// returned at once and none of the above follows it: no window is told
    /// about a flag that did not change.
    pub fn set_github_enabled(&self, enabled: bool) -> std::io::Result<()> {
        self.settings.set_github_enabled(enabled)?;
        if enabled {
            crate::github::publish_held_unavailable(
                &self.github,
                &self.watcher,
                &self.github_limits,
                now_unix(),
            );
        } else {
            self.pull_request_details
                .forget(PullRequestProvider::Github);
        }
        self.provider_flag_set(PullRequestProvider::Github, enabled);
        Ok(())
    }

    /// Sets BitBucket's enabled flag, the twin of
    /// [`Self::set_github_enabled`] for BitBucket's one deadline
    /// (`bitbucket-pull-requests`: *Polling With Caching and Backoff*). As
    /// there, a flag that cannot be saved does not change and nothing follows.
    pub fn set_bitbucket_enabled(&self, enabled: bool) -> std::io::Result<()> {
        self.settings.set_bitbucket_enabled(enabled)?;
        if enabled {
            crate::bitbucket::publish_held_unavailable(
                &self.bitbucket,
                &self.watcher,
                &self.bitbucket_limits,
                now_unix(),
            );
        } else {
            self.pull_request_details
                .forget(PullRequestProvider::Bitbucket);
        }
        self.provider_flag_set(PullRequestProvider::Bitbucket, enabled);
        Ok(())
    }

    /// Saves GitHub's token, dropping GitHub's cached details at once and
    /// advancing its credential generation, so a read in flight under the
    /// old token sends nothing more and lands nowhere. The deadlines and the
    /// spent budget stay: they are the provider's (design D8). A token that
    /// cannot be saved does not change, so the cached details, read under the
    /// token still in use, are kept and the error is returned.
    pub fn set_github_token(&self, token: String) -> std::io::Result<()> {
        self.settings.set_github_token(token)?;
        self.pull_request_details
            .forget(PullRequestProvider::Github);
        Ok(())
    }

    /// Saves BitBucket's credential pair, the twin of
    /// [`Self::set_github_token`], down to keeping the cached details when the
    /// pair cannot be saved.
    pub fn set_bitbucket_credentials(
        &self,
        username: String,
        api_token: String,
    ) -> std::io::Result<()> {
        self.settings
            .set_bitbucket_credentials(username, api_token)?;
        self.pull_request_details
            .forget(PullRequestProvider::Bitbucket);
        Ok(())
    }

    /// Stores the appearance — theme and scheme together — and announces it,
    /// once stored, to every window and every served tab of this service,
    /// whichever transport asked (`theme-system`: *The Appearance Persists and
    /// Reaches Every Window*). An unchanged pair is announced all the same: a
    /// listener re-stamps idempotently. An appearance that cannot be saved does
    /// not change and nothing is announced, so the window that asked restores
    /// the stored one and every other window keeps it.
    pub fn set_appearance(&self, appearance: Appearance) -> std::io::Result<()> {
        self.settings.set_appearance(appearance)?;
        self.notify(ServiceNotice::AppearanceChanged(appearance));
        Ok(())
    }

    /// The proxy setting and what SpecForge's environment offers it, for the
    /// Settings view: the names of the proxy variables that are set, never a
    /// value (`outbound-https-trust`: *A Proxy Is Honoured Only on Request*).
    pub fn proxy_config(&self) -> ProxyConfigView {
        crate::proxy::view(self.settings.use_env_proxy())
    }

    /// Stores the proxy setting and, once stored, makes it the process's
    /// posture, so the next provider request follows it without a restart. A
    /// setting that cannot be saved changes nothing.
    pub fn set_use_env_proxy(&self, enabled: bool) -> std::io::Result<()> {
        self.settings.set_use_env_proxy(enabled)?;
        crate::proxy::apply(enabled);
        Ok(())
    }

    /// Stores the default file filter and announces it, once stored, to every
    /// window and every served tab, as [`Self::set_appearance`] does
    /// (`pr-review-workspace`: *A Default File Filter*). A filter that cannot
    /// be saved does not change and nothing is announced.
    pub fn set_default_file_filter(&self, filter: FileFilter) -> std::io::Result<()> {
        self.settings.set_default_file_filter(filter)?;
        self.notify(ServiceNotice::DefaultFileFilterChanged(filter));
        Ok(())
    }

    pub async fn pr_content_loading(&self) -> Result<PrContentLoading, String> {
        let settings = self.settings.clone();
        tokio::task::spawn_blocking(move || settings.pr_content_loading())
            .await
            .map_err(|_| "PR loading preferences could not be read".to_string())?
            .map_err(|_| "PR loading preferences could not be read".to_string())
    }

    pub async fn set_pr_content_loading(
        &self,
        preference: PrContentPreference,
        enabled: bool,
    ) -> Result<PrContentLoading, String> {
        let svc = self.clone();
        tokio::task::spawn_blocking(move || {
            let _ordered = svc.pr_content_updates.lock().unwrap();
            let pair = svc
                .settings
                .set_pr_content_loading(preference, enabled)
                .map_err(|_| "PR loading preferences could not be saved".to_string())?;
            svc.notify(ServiceNotice::PrContentLoadingChanged(pair));
            Ok(pair)
        })
        .await
        .map_err(|_| "PR loading preferences could not be saved".to_string())?
    }

    /// Announces a provider's enabled flag as just set, to every window and
    /// every served tab.
    fn provider_flag_set(&self, provider: PullRequestProvider, enabled: bool) {
        self.notify(ServiceNotice::PullRequestProviderChanged(
            PullRequestProviderChangedPayload { provider, enabled },
        ));
    }

    /// Active (non-archived) logical change count across every tracked entry.
    pub fn active_count(&self) -> usize {
        self.watcher.total_active_logical_count()
    }

    /// One workspace's active changes (from the cache).
    pub fn changes_for(&self, workspace: &Path) -> Vec<ChangeData> {
        self.watcher.changes_for(workspace)
    }

    /// The repo/instance-aware top-level view, with presentation overrides
    /// (display name + tint) joined in so labels match across surfaces.
    ///
    /// This is the *tree pane's* accessor and it excludes disabled rows. It is
    /// the single implementation of that exclusion and of the presentation
    /// join: the desktop shell, the web server, and the terminal UI all serve
    /// their aggregated view from here rather than each filtering and joining
    /// for itself.
    ///
    /// The Dashboard, commit garden, and author sweep deliberately read
    /// `self.watcher.workspace_views()` directly instead, so a parked workspace
    /// keeps contributing to every historical surface — see the *Dashboard
    /// Unaffected by Workspace Disable* requirement in the `dashboard`
    /// capability.
    pub fn workspace_views(&self) -> Vec<WorkspaceView> {
        let mut views = self.watcher.workspace_views();
        views.retain(|v| !v.is_disabled());
        if let Ok(store) = self.presentation.lock() {
            join_presentation(&mut views, &store);
        }
        views
    }

    /// The user-registered workspaces, with presentation overrides joined in.
    pub fn list_workspaces(&self) -> Result<Vec<RegisteredWorkspace>, String> {
        let reg = self.registry.lock().map_err(|e| e.to_string())?;
        let store = self.presentation.lock().map_err(|e| e.to_string())?;
        let mut items: Vec<RegisteredWorkspace> = reg
            .entries()
            .iter()
            .filter(|e| matches!(e.origin, openspec_core::WorkspaceOrigin::UserRegistered))
            .map(|e| {
                let mut ws = RegisteredWorkspace::from_folder(&e.folder);
                let repo_path = e.repo_id.as_ref().map(|r| r.as_path().to_path_buf());
                let key = match &repo_path {
                    Some(r) => PresentationKey::Repo(r.clone()),
                    None => PresentationKey::Flat(e.folder.uri.clone()),
                };
                let (dn, c, disabled) = store.lookup_row(&key);
                ws.display_name = dn;
                ws.color = c;
                ws.disabled = disabled;
                ws.repo_id = repo_path;
                ws
            })
            .collect();
        items.sort_by(|a, b| a.name.cmp(&b.name).then(a.uri.cmp(&b.uri)));
        Ok(items)
    }

    /// Register a workspace folder and wire it into the live watcher set, then
    /// return the user-registered entry (with its repo association and any
    /// presentation overrides joined in). `register` validates the folder
    /// (exists, is a directory, holds `openspec/` or lies inside a git working
    /// tree — whose root is then what gets registered), promotes it if it was
    /// already discovered, and discovers sibling worktrees of the same git
    /// repo; this method starts a watcher for
    /// each newly-tracked folder, installs per-repo monitors, and refreshes the
    /// aggregated view so a subsequent `workspace_views`/`list_workspaces` (and
    /// the watcher's `CacheEvent` subscribers) reflect the addition immediately.
    ///
    /// This is the single orchestration both frontends call — the Tauri command
    /// and the terminal UI — so watcher lifecycle stays owned by the service.
    pub async fn add_workspace(&self, path: PathBuf) -> Result<RegisteredWorkspace, String> {
        // `primary` is the folder that ended up user-registered — the selected
        // path, or the worktree root a subfolder resolved to — whether newly
        // added or promoted from an already-discovered worktree. `added` is
        // everything newly tracked, which excludes a promoted folder: it is
        // already watched.
        //
        // The git work runs on the blocking pool with no registry lock held;
        // only the short apply takes the registry (`workspace-registry`:
        // *Registry Lock Excludes Git Subprocesses*).
        let registry = self.registry.clone();
        let (primary, added) =
            tokio::task::spawn_blocking(move || register_unlocked(&registry, path))
                .await
                .map_err(|e| e.to_string())?
                .map_err(|e| e.to_string())?;

        // Start watchers for every newly-tracked workspace (the user-registered
        // one and any discovered siblings).
        for folder in &added {
            if folder.uri.is_dir() {
                if let Err(e) = self.watcher.add_workspace(folder.clone()).await {
                    eprintln!("failed to add watcher for {}: {e}", folder.uri.display());
                }
            }
        }
        // Install (or update) per-repo monitors so future runtime worktree
        // adds/removes for this repo are picked up automatically, then refresh
        // the cached aggregated view — `add_workspace` mutates the cache without
        // emitting a raw `CacheEvent`, so the aggregator would otherwise miss
        // this change until an unrelated filesystem event fired.
        self.watcher.sync_repos();
        // Off the async runtime — see the comment on `populate`'s equivalent
        // call.
        let watcher_for_blocking = self.watcher.clone();
        tokio::task::spawn_blocking(move || watcher_for_blocking.aggregate_and_emit())
            .await
            .unwrap();

        // Build the returned entry the same way `list_workspaces` does: carry
        // the repo_id and join any presentation overrides keyed to this row.
        let reg = self.registry.lock().map_err(|e| e.to_string())?;
        let store = self.presentation.lock().map_err(|e| e.to_string())?;
        let mut ws = RegisteredWorkspace::from_folder(&primary);
        if let Some(entry) = reg.entry(&primary.uri) {
            let repo_path = entry.repo_id.as_ref().map(|r| r.as_path().to_path_buf());
            let key = match &repo_path {
                Some(r) => PresentationKey::Repo(r.clone()),
                None => PresentationKey::Flat(primary.uri.clone()),
            };
            let (dn, c, disabled) = store.lookup_row(&key);
            ws.display_name = dn;
            ws.color = c;
            ws.disabled = disabled;
            ws.repo_id = repo_path;
        }
        Ok(ws)
    }

    /// Unregister a workspace and tear down the watchers it implied, cascading to
    /// the discovered worktrees the registry drops with it and cleaning up any
    /// now-orphaned presentation entries. Returns whether anything was removed.
    pub async fn remove_workspace(&self, path: PathBuf) -> Result<bool, String> {
        // Snapshot the entry's repo association before unregister so we can
        // decide which presentation keys to cascade-clean afterwards.
        //
        // Canonicalise through `openspec_core::canonicalize` (dunce) — the same
        // function the registry keys its entries with — and hand that same value
        // to `unregister` below, so the entry we inspect and the entry the
        // registry drops are provably the same one. std's `canonicalize` is not
        // interchangeable here: on Windows it yields verbatim forms (`\\?\C:\…`,
        // `\\?\UNC\…`) that never match a registry key, so the lookup missed, the
        // whole cascade below was skipped, and a `disabled: true` entry outlived
        // its registration to silently re-park the folder on re-registration.
        // Fall back to the input when canonicalisation fails (e.g. the directory
        // was deleted) — the same fallback the registry uses, so the two agree.
        let canonical = openspec_core::canonicalize(&path).unwrap_or_else(|_| path.clone());
        let (was_user_registered, target_repo_id) = {
            let reg = self.registry.lock().map_err(|e| e.to_string())?;
            match reg.entry(&canonical) {
                Some(e) => (
                    matches!(e.origin, WorkspaceOrigin::UserRegistered),
                    e.repo_id.as_ref().map(|r| r.as_path().to_path_buf()),
                ),
                None => (false, None),
            }
        };

        let removed = {
            let mut reg = self.registry.lock().map_err(|e| e.to_string())?;
            reg.unregister(&canonical).map_err(|e| e.to_string())?
        };
        let any_removed = !removed.is_empty();

        // Tear down watchers for every removed path (the user-registered one
        // plus any cascaded discovered worktrees), drop now-empty repo
        // monitors, and refresh the aggregated view once from the settled state.
        for p in &removed {
            self.watcher.remove_workspace(p);
        }
        self.watcher.sync_repos();

        // Evict this repository's lifecycle-cache entry unconditionally —
        // cheap even when another registered worktree of the same repo
        // keeps its `RepoMonitor` alive, and load-bearing when this was the
        // repo's last registered worktree: `sync_repos` just tore down that
        // monitor, so `GraphChanged` (the cache's only invalidation signal)
        // will never arrive for this repo again. Without this eviction, a
        // commit landing while the repo is unregistered would leave a stale
        // `Slot::Done` in place, and re-registering it would keep serving
        // that pre-removal snapshot until some *unrelated* future commit
        // happened to invalidate it.
        if let Some(repo_id) = &target_repo_id {
            let repo = RepoId(repo_id.clone());
            self.lifecycle_cache.invalidate(&repo);
            self.commit_activity_cache.invalidate(&repo);
            self.garden_cache.invalidate(&repo);
            // The remembered remotes, for the same reason: their only
            // invalidation signal is the monitor `sync_repos` just tore down,
            // so a `git remote set-url` while unregistered would otherwise be
            // missed after re-registering (`pull-request-worktree-links`).
            self.watcher.invalidate_remotes(&repo);
        }

        // Off the async runtime — see the comment on `populate`'s equivalent
        // call.
        let watcher_for_blocking = self.watcher.clone();
        tokio::task::spawn_blocking(move || watcher_for_blocking.aggregate_and_emit())
            .await
            .unwrap();

        // Cascade presentation cleanup, mirroring the registry's own cascade: a
        // flat workspace drops its own `Flat` entry; a repo-member workspace
        // drops the shared `Repo` entry only once the repository has no
        // remaining user-registered worktree.
        if was_user_registered {
            let still_has_user_for_repo = match target_repo_id.as_ref() {
                Some(repo_id) => {
                    let reg = self.registry.lock().map_err(|e| e.to_string())?;
                    repo_still_has_user_registered(&reg, repo_id)
                }
                None => false,
            };
            let keys = presentation_keys_to_drop(
                &canonical,
                target_repo_id.as_deref(),
                still_has_user_for_repo,
            );
            if !keys.is_empty() {
                let mut store = self.presentation.lock().map_err(|e| e.to_string())?;
                for key in keys {
                    let _ = store.remove(&key);
                }
            }
        }

        Ok(any_removed)
    }

    /// Persist the display-name and palette-colour overrides for a top-level
    /// row. `repo_id` is `Some` for a workspace inside a git repository (the
    /// override is keyed by the repo group) and `None` for a flat workspace.
    /// An empty display name is normalised to absent; an unrecognised colour is
    /// rejected by the store.
    pub fn set_workspace_presentation(
        &self,
        uri: PathBuf,
        repo_id: Option<PathBuf>,
        display_name: Option<String>,
        color: Option<PaletteColor>,
    ) -> Result<(), String> {
        let key = match repo_id {
            Some(r) => PresentationKey::Repo(r),
            None => PresentationKey::Flat(uri),
        };
        let mut store = self.presentation.lock().map_err(|e| e.to_string())?;
        store
            .set(key, display_name, color)
            .map_err(|e| e.to_string())
    }

    /// Park or un-park a top-level row. `repo_id` selects the key the same way
    /// [`Self::set_workspace_presentation`] does, so sibling worktrees of one
    /// repository share a single state.
    ///
    /// The aggregated snapshot is refreshed *before returning*, so the next
    /// `get_workspace_views` already reflects the new state without waiting for
    /// a filesystem event (the *Re-enable Freshness* requirement). Re-enabling
    /// therefore performs the git work the row skipped while parked, and the
    /// caller gets a fully warm row on its next request.
    pub async fn set_workspace_disabled(
        &self,
        uri: PathBuf,
        repo_id: Option<PathBuf>,
        disabled: bool,
    ) -> Result<(), String> {
        let key = match repo_id.clone() {
            Some(r) => PresentationKey::Repo(r),
            None => PresentationKey::Flat(uri),
        };
        {
            let mut store = self.presentation.lock().map_err(|e| e.to_string())?;
            store
                .set_disabled(key, disabled)
                .map_err(|e| e.to_string())?;
        }
        // Off the async runtime, like every other recompute site: re-enabling a
        // row performs the `git status` / `git branch` sweep it skipped while
        // parked, and a tokio worker must not block on that subprocess I/O.
        //
        // Scoped to the repository for a repo row; a flat row has none to scope
        // to and falls back to the full refresh, matching every other caller.
        let watcher = self.watcher.clone();
        tokio::task::spawn_blocking(move || match repo_id {
            Some(r) => watcher.refresh_status_for(&RepoId(r)),
            None => watcher.refresh_status_and_notify(),
        })
        .await
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    /// Authorize a caller-supplied repository identifier against the registry:
    /// accepted only when its canonical path matches the canonical git directory
    /// of a registered workspace. Returns the matching `RepoId` on success; on a
    /// miss (or an unresolvable path) returns an error and nothing is read. Keys
    /// on the same `openspec_core::canonicalize` (dunce) the registry uses, so an
    /// equivalently-spelled path is neither wrongly refused nor able to evade the
    /// guard.
    ///
    /// The registry stores every `RepoId` canonical, so the caller's path is
    /// canonicalized once and compared against them as stored. Only a miss
    /// re-resolves the stored ids (`workspace-registry`: *Workspace Commands
    /// Run Off the UI Thread*).
    fn ensure_registered_repo(&self, repo_id: &Path) -> Result<RepoId, String> {
        let canonical = openspec_core::canonicalize(repo_id)
            .map_err(|_| "unregistered repository".to_string())?;
        let repos = {
            let reg = self.registry.lock().map_err(|e| e.to_string())?;
            reg.repos()
        };
        if let Some(stored) = repos.iter().find(|r| r.as_path() == canonical) {
            return Ok(stored.clone());
        }
        repos
            .into_iter()
            .find(|r| {
                openspec_core::canonicalize(r.as_path())
                    .map(|c| c == canonical)
                    .unwrap_or(false)
            })
            .ok_or_else(|| "unregistered repository".to_string())
    }

    /// Authorize a caller-supplied workspace against the registry: accepted only
    /// when its canonical path matches a registered (or registry-discovered)
    /// workspace folder. Returns the registered folder path (already canonical)
    /// on success; on a miss (or an unresolvable path) returns an error and
    /// nothing is read. Keys on the same canonicalization the registry uses so an
    /// equivalently-spelled path resolves to the same membership decision.
    ///
    /// The registry keys its entries by their canonical path, so a registered
    /// folder is found by one lookup of the caller's canonical path. Only a
    /// miss re-resolves the stored entries, which keeps an entry saved under a
    /// non-canonical spelling (a folder missing when it was loaded)
    /// authorizable as before.
    fn ensure_registered_workspace(&self, workspace: &Path) -> Result<PathBuf, String> {
        let canonical = openspec_core::canonicalize(workspace)
            .map_err(|_| "unregistered workspace".to_string())?;
        let folders: Vec<PathBuf> = {
            let reg = self.registry.lock().map_err(|e| e.to_string())?;
            if let Some(entry) = reg.entry(&canonical) {
                return Ok(entry.folder.uri.clone());
            }
            reg.entries().iter().map(|e| e.folder.uri.clone()).collect()
        };
        folders
            .into_iter()
            .find(|f| {
                openspec_core::canonicalize(f)
                    .map(|c| c == canonical)
                    .unwrap_or(false)
            })
            .ok_or_else(|| "unregistered workspace".to_string())
    }

    /// Authorize a caller-supplied *browse root* for the file browser. Accepted
    /// when the root is itself a registered workspace, or when it lives inside a
    /// registered repository — a Repo group browses its main worktree, which
    /// need not itself be registered (the user may have registered only a
    /// worktree of that repository). Anything else is refused, so naming an
    /// arbitrary path on the host cannot enumerate or read it. Returns the
    /// canonical root, which callers use for resolution so the path that was
    /// authorized is the path that is read.
    /// Whether the root failed the workspace test or the repository one is an
    /// implementation detail of the check, so every refusal reports the same
    /// message: the caller asked to browse a root, and it is not one of theirs.
    fn ensure_browse_root(&self, root: &Path) -> Result<PathBuf, String> {
        const REFUSED: &str = "unregistered workspace";
        if let Ok(folder) = self.ensure_registered_workspace(root) {
            return Ok(folder);
        }
        let repo = git_common_dir(root).ok_or_else(|| REFUSED.to_string())?;
        self.ensure_registered_repo(repo.as_path())
            .map_err(|_| REFUSED.to_string())?;
        openspec_core::canonicalize(root).map_err(|_| REFUSED.to_string())
    }

    /// One workspace's archived changes (newest-first), for the Archive browser.
    pub fn list_archived(&self, workspace: &Path) -> Result<Vec<ArchivedChangeSummary>, String> {
        let workspace = self.ensure_registered_workspace(workspace)?;
        list_archived_summaries(&workspace).map_err(|e| e.to_string())
    }

    /// The Archive browser's listing for one top-level row: the **union** of
    /// the archived changes across every tracked worktree of a repository —
    /// user-registered *and* registry-discovered — de-duplicated on the bare
    /// logical id, one row per logical change carrying the copies it collapsed
    /// (`archive-browser`: *Union Archive Listing Across a Repository's
    /// Worktrees*). A flat workspace is the degenerate one-folder case.
    ///
    /// Discovered worktrees are included deliberately: a change archived inside
    /// a feature worktree lives in exactly that worktree until its branch
    /// merges, and such a worktree is auto-discovered rather than registered,
    /// so a union over user-registered folders alone would omit precisely the
    /// changes this exists to reach.
    ///
    /// Authorization is by top-level row, matching the addressing: a repository
    /// through `ensure_registered_repo` (so an unregistered repository is
    /// refused before any worktree is enumerated), a flat workspace through
    /// `ensure_registered_workspace`.
    ///
    /// Runs off the async runtime like the other filesystem-walking
    /// operations, and only when the caller asks — nothing here is reachable
    /// from the watcher's aggregation path (*On-Demand, Off-Hot-Path
    /// Loading*).
    pub async fn list_archived_rows(
        &self,
        scope: ArchiveScope,
    ) -> Result<Vec<ArchivedChangeRow>, String> {
        let mut worktrees: Vec<PathBuf> = match &scope {
            ArchiveScope::Repo { repo_id } => {
                let repo = self.ensure_registered_repo(repo_id)?;
                let reg = self.registry.lock().map_err(|e| e.to_string())?;
                reg.entries()
                    .iter()
                    .filter(|e| e.repo_id.as_ref() == Some(&repo))
                    .map(|e| e.folder.uri.clone())
                    .collect()
            }
            ArchiveScope::Flat { workspace } => {
                vec![self.ensure_registered_workspace(workspace)?]
            }
        };
        // Registry order is already deterministic (insertion-ordered), but the
        // fan-out is sorted so the set of reads does not depend on the order
        // the user happened to register worktrees in.
        worktrees.sort();

        tokio::task::spawn_blocking(move || -> Result<Vec<ArchivedChangeRow>, String> {
            let mut listings = Vec::with_capacity(worktrees.len());
            for worktree in worktrees {
                // One unreadable worktree degrades to contributing nothing —
                // it never takes the whole repository's union down with it.
                // `list_archived_changes` folds only `NotFound` to an empty
                // listing, so a worktree on an unmounted volume (`ENOENT`'s
                // siblings), an `openspec/changes/archive` the user cannot read
                // (`EACCES`), or a regular file where that directory should be
                // (`ENOTDIR`) would otherwise replace every OTHER worktree's
                // archive with an error banner. The aggregation path already
                // takes this stance for the same reason — `repo_view` calls
                // `list_archived_stubs(...).unwrap_or_default()` so one sick
                // worktree cannot blank the repository's row.
                let summaries = list_archived_summaries(&worktree).unwrap_or_else(|e| {
                    eprintln!("archive listing skipped for {}: {e}", worktree.display());
                    Vec::new()
                });
                listings.push((worktree, summaries));
            }
            Ok(group_archived_rows(listings))
        })
        .await
        .map_err(|e| e.to_string())?
    }

    /// Which artifacts an archived change has on disk. `dir_name` is one archive
    /// directory entry (`<YYYY-MM-DD>-<id>`), never a path. The authorization
    /// and the stats run on the blocking pool.
    pub async fn archived_artifact_status(
        &self,
        workspace: &Path,
        dir_name: &str,
    ) -> Result<ArtifactStatus, String> {
        // Directory-name sanitization stays in force independently of the
        // registration check (archive-browser spec), so a traversal-shaped name
        // is always rejected as invalid.
        if dir_name.contains('/') || dir_name.contains('\\') || dir_name.contains("..") {
            return Err("invalid archive directory name".into());
        }
        let svc = self.clone();
        let workspace = workspace.to_path_buf();
        let dir_name = dir_name.to_string();
        tokio::task::spawn_blocking(move || -> Result<ArtifactStatus, String> {
            let workspace = svc.ensure_registered_workspace(&workspace)?;
            let change_dir = workspace
                .join("openspec")
                .join("changes")
                .join("archive")
                .join(dir_name);
            Ok(parse_artifact_status(&change_dir))
        })
        .await
        .map_err(|e| e.to_string())?
    }

    /// Raw markdown for one artifact of a change. `artifact_kind` is one of
    /// `proposal`/`design`/`tasks`/`spec`; `capability` is required for `spec`.
    /// A path-traversal guard rejects anything outside `openspec/changes/`.
    pub async fn read_artifact(
        &self,
        workspace: &Path,
        change_id: &str,
        artifact_kind: &str,
        capability: Option<&str>,
    ) -> Result<ArtifactRead, String> {
        let workspace = self.ensure_registered_workspace(workspace)?;
        let resolved = resolve_artifact_path(&workspace, change_id, artifact_kind, capability)?;
        // Metadata BEFORE the body, deliberately — not after, and not from the
        // open handle once the bytes are in hand. A write landing between the
        // two reads then yields a modification time at or before the bytes we
        // actually return, so the header can report the artifact as *older*
        // than it is but never as fresher. Both orderings are corrected by the
        // next watcher batch; they differ in how they read while uncorrected,
        // and a false "just now" is the one a reader acts on.
        let modified_at = artifact_modified_at(&resolved).await;
        let body = tokio::fs::read_to_string(&resolved)
            .await
            .map_err(|e| e.to_string())?;
        Ok(ArtifactRead { body, modified_at })
    }

    /// The workspace's markdown files: `.gitignore`-aware for a git
    /// repository (reads the index via `markdown_files`, so ignored
    /// directories are never walked) or a bounded filesystem walk for a
    /// non-git root. `root` is a repository's main worktree or a flat
    /// workspace folder — the same value `read_workspace_file` resolves reads
    /// against — and is authorized against the registry first, so an
    /// unregistered path is refused rather than enumerated. Runs off the async
    /// runtime, matching the commit-graph pattern — the authorization too,
    /// since its repository fallback runs `git rev-parse`.
    pub async fn list_markdown_files(&self, root: PathBuf) -> Result<Vec<String>, String> {
        let svc = self.clone();
        tokio::task::spawn_blocking(move || -> Result<Vec<String>, String> {
            let root = svc.ensure_browse_root(&root)?;
            if git_common_dir(&root).is_some() {
                markdown_files(&root).ok_or_else(|| {
                    "failed to list files: git is unavailable or the repository could not be read"
                        .to_string()
                })
            } else {
                Ok(walk_markdown_files(&root))
            }
        })
        .await
        .map_err(|e| e.to_string())?
    }

    /// The file browser's listing for one top-level row: the **union** of the
    /// markdown enumerations of every tracked worktree of a repository —
    /// user-registered *and* registry-discovered — de-duplicated on the
    /// root-relative path, one row per path carrying the copies it collapsed
    /// (`workspace-file-browser`: *Union Markdown Listing Across a
    /// Repository's Worktrees*). A flat workspace is the degenerate
    /// one-folder case and lists exactly what it does today.
    ///
    /// Discovered worktrees are included deliberately: the document written in
    /// a feature worktree this morning lives in exactly that worktree until its
    /// branch merges, and such a worktree is auto-discovered rather than
    /// registered — so a union over user-registered folders alone would omit
    /// precisely the files this exists to reach.
    ///
    /// Authorization is by top-level row, matching the addressing: a repository
    /// through [`Self::ensure_registered_repo`] (so an unregistered repository
    /// is refused before any worktree is enumerated), a flat workspace through
    /// [`Self::ensure_registered_workspace`]. The per-worktree reads that
    /// follow are already permitted — `ensure_browse_root` accepts any path
    /// inside a registered repository — so this adds a scope check rather than
    /// widening what may be read.
    ///
    /// Runs off the async runtime like the other filesystem-walking
    /// operations, and only when the caller asks — nothing here is reachable
    /// from the watcher's aggregation path.
    pub async fn list_workspace_file_rows(
        &self,
        scope: FileScope,
    ) -> Result<Vec<WorkspaceFileRow>, String> {
        let mut worktrees: Vec<PathBuf> = match &scope {
            FileScope::Repo { repo_id } => {
                let repo = self.ensure_registered_repo(repo_id)?;
                let reg = self.registry.lock().map_err(|e| e.to_string())?;
                reg.entries()
                    .iter()
                    .filter(|e| e.repo_id.as_ref() == Some(&repo))
                    .map(|e| e.folder.uri.clone())
                    .collect()
            }
            FileScope::Flat { workspace } => {
                vec![self.ensure_registered_workspace(workspace)?]
            }
        };
        // Registry order is already deterministic (insertion-ordered), but the
        // fan-out is sorted so the set of reads does not depend on the order
        // the user happened to register worktrees in.
        worktrees.sort();

        tokio::task::spawn_blocking(move || -> Result<Vec<WorkspaceFileRow>, String> {
            let mut listings = Vec::with_capacity(worktrees.len());
            for worktree in worktrees {
                // One unreadable worktree degrades to contributing nothing — it
                // never takes the whole repository's union down with it. The
                // single-root `list_markdown_files` propagates a git failure as
                // an error because there is exactly one root and the caller
                // asked for it; here a worktree on an unmounted volume, or a
                // regular file where the directory should be (`ENOTDIR`), would
                // otherwise replace every OTHER worktree's files with an error
                // banner. `list_archived_rows` takes the same stance for the
                // same reason.
                let paths = if git_common_dir(&worktree).is_some() {
                    markdown_files(&worktree).unwrap_or_else(|| {
                        eprintln!("file listing skipped for {}", worktree.display());
                        Vec::new()
                    })
                } else {
                    walk_markdown_files(&worktree)
                };
                listings.push((worktree, paths));
            }
            let mut rows = group_workspace_file_rows(listings);
            // Divergence is determined AFTER the union is built, over the
            // pooled rows only — it never gates the enumeration, and the tree
            // is derived from the path list alone (*The tree renders before
            // divergence is known*).
            mark_divergent_rows(&mut rows);
            Ok(rows)
        })
        .await
        .map_err(|e| e.to_string())?
    }

    /// Read one markdown file from a workspace-wide browse root. Two
    /// independent guards apply, mirroring `read_artifact`: the root is first
    /// authorized against the registry (*which* roots may be read at all), then
    /// a path guard bounds *where within* the root a read may reach — reject
    /// absolute paths and `..` components up front, canonicalise the resolved
    /// file and require it to stay under the canonical root (this also rejects a
    /// symlink escaping the workspace), require a case-insensitive `.md`
    /// extension, and cap content at 5 MiB. Unlike `read_artifact` the path
    /// guard is not confined to `openspec/changes/`, which is exactly why the
    /// registry check matters here.
    pub async fn read_workspace_file(
        &self,
        root: PathBuf,
        rel_path: String,
    ) -> Result<String, String> {
        let svc = self.clone();
        tokio::task::spawn_blocking(move || -> Result<String, String> {
            // Authorized on the blocking pool: the repository fallback runs
            // `git rev-parse`.
            let root = svc.ensure_browse_root(&root)?;
            let resolved = guard_workspace_document(&root, &rel_path)?;
            // The guard deliberately does not require the file to exist — a
            // document watch outlives a deleted file. A *read* does, so the
            // existence check lands here, keeping this call's error surface
            // exactly what it was before the guard was shared.
            let metadata =
                std::fs::metadata(&resolved).map_err(|e| format!("file not found: {e}"))?;
            if metadata.len() > MAX_WORKSPACE_FILE_BYTES {
                return Err("file is too large to preview".to_string());
            }
            std::fs::read_to_string(&resolved).map_err(|e| e.to_string())
        })
        .await
        .map_err(|e| e.to_string())?
    }

    /// Register interest in one markdown document, so a surface displaying it
    /// is notified when it changes on disk. Authorises the browse root against
    /// the registry and applies the shared path guard *before* any watch is
    /// established, so a registration can never reach where a read would be
    /// refused.
    ///
    /// Reference-counted: several surfaces may hold the same document, and the
    /// watch is torn down only when the last one releases it.
    pub async fn watch_document(
        &self,
        owner: &str,
        root: PathBuf,
        rel_path: String,
    ) -> Result<(), String> {
        // One blocking closure, in this order: authorize (whose repository
        // fallback runs `git rev-parse`), guard, then establish the watch, so
        // no watch is ever armed for a refused root or path.
        let svc = self.clone();
        let owner = owner.to_string();
        tokio::task::spawn_blocking(move || -> Result<(), String> {
            let root = svc.ensure_browse_root(&root)?;
            guard_workspace_document(&root, &rel_path)?;
            svc.documents
                .acquire(&owner, DocumentKey::new(root, rel_path))
                .map_err(|e| e.to_string())
        })
        .await
        .map_err(|e| e.to_string())?
    }

    /// Release one registration taken by [`Self::watch_document`]. Releasing a
    /// document that is not registered is a no-op, so a surface unmounting
    /// twice cannot tear down a watch another surface still holds.
    ///
    /// The root is resolved the same way a registration resolved it so the two
    /// name the same key, but an *unregistered* root is not refused here: a
    /// workspace can be unregistered while a reader still holds a watch on it,
    /// and refusing the release would strand exactly the watch this call exists
    /// to drop. Falling back to a plain canonicalisation keeps that path
    /// working; nothing is read, so there is nothing to authorise.
    pub async fn unwatch_document(&self, owner: &str, root: PathBuf, rel_path: String) {
        let svc = self.clone();
        let owner = owner.to_string();
        // Off the async runtime, like `watch_document`: resolving the root may
        // run `git rev-parse`.
        let released = tokio::task::spawn_blocking(move || {
            if let Ok(canonical) = svc.ensure_browse_root(&root) {
                svc.documents
                    .release(&owner, &DocumentKey::new(canonical, rel_path));
                return;
            }
            // The root no longer resolves — unregistered, and its directory
            // moved or removed. There is now no way to reconstruct the
            // canonical root the key was stored under, so fall back to
            // matching this owner's registration by relative path. Without
            // this the release silently finds nothing and the watch survives
            // until the whole owner goes.
            svc.documents.release_by_rel_path(&owner, &rel_path);
        })
        .await;
        if let Err(e) = released {
            eprintln!("document release failed: {e}");
        }
    }

    /// Drop every document watch `owner` holds, because that frontend has gone
    /// away — a reader window destroyed, or a browser tab whose event stream
    /// dropped. This is what keeps the watch count a function of open
    /// documents even when a frontend never gets to clean up after itself.
    pub fn release_document_owner(&self, owner: &str) {
        self.documents.release_owner(owner);
    }

    /// Classify and resolve one anchor href from rendered artifact markdown —
    /// the validated chokepoint every frontend's "open this link" command
    /// funnels through (see the `open-artifact-links` design). `root` is
    /// authorized by the same browse-root rule `list_markdown_files`/
    /// `read_workspace_file` use (a registered workspace, or a repository
    /// main worktree accepted because a worktree of that repository is
    /// registered) — an unauthorized root is refused before any path is
    /// resolved. `base_path` is the root-relative path of the markdown file
    /// being viewed; a relative file href resolves against its parent
    /// directory. Performs no I/O beyond the canonicalising stat calls needed
    /// to resolve and contain a file target — the caller (the Tauri command)
    /// does the actual opening once it holds a classified result. The
    /// authorization and the resolution run on the blocking pool.
    pub async fn open_artifact_link(
        &self,
        root: &Path,
        base_path: &str,
        href: &str,
    ) -> Result<LinkResolution, String> {
        let svc = self.clone();
        let root = root.to_path_buf();
        let base_path = base_path.to_string();
        let href = href.to_string();
        tokio::task::spawn_blocking(move || -> Result<LinkResolution, String> {
            let root = svc.ensure_browse_root(&root)?;
            Ok(resolve_artifact_link(&root, &base_path, &href))
        })
        .await
        .map_err(|e| e.to_string())?
    }

    /// The developer-identity payload (saved config + detected candidate
    /// identities) for the Settings identity section. The registry is read
    /// under a short lock; the git reads, one per repository and one per flat
    /// folder, run afresh on the blocking pool (`developer-identity`:
    /// *Bounded Candidate Identity Detection*).
    pub async fn identity_info(&self) -> Result<IdentityInfo, String> {
        let config = self.settings.identity();
        let entries = {
            let reg = self.registry.lock().map_err(|e| e.to_string())?;
            identity_probe_entries(&reg)
        };
        let candidates = tokio::task::spawn_blocking(move || {
            detect_candidate_identities(&identity_probe_paths(&existing_folders(entries)))
        })
        .await
        .map_err(|e| e.to_string())?;
        Ok(IdentityInfo { config, candidates })
    }

    /// The saved identity configuration alone, for surfaces that show only it
    /// (the Dashboard's profile band): no candidates, so no git process.
    pub fn identity_config(&self) -> IdentityConfig {
        self.settings.identity()
    }

    /// The commit graph for a repository (identified by its git common dir),
    /// laid out into lanes/edges. Empty (not an error) when the repo can't be
    /// read, so the rail degrades to empty.
    pub async fn commit_graph(
        &self,
        repo_id: PathBuf,
        limit: usize,
    ) -> Result<CommitGraph, String> {
        let repo = self.ensure_registered_repo(&repo_id)?;
        tokio::task::spawn_blocking(move || {
            let mut commits = commit_log(&repo, limit.saturating_add(1));
            let truncated = commits.len() > limit;
            commits.truncate(limit);
            layout_commit_graph(commits, truncated)
        })
        .await
        .map_err(|e| e.to_string())
    }

    /// The files a commit changed, in the diff model and under its budgets
    /// (`commit-graph`: *Commit Detail View*): every file with its status,
    /// paths, modes and counts, the eager ones with their hunks, and every
    /// other file with a patch withheld. Read in a fixed number of `git`
    /// processes, whatever the number of files.
    pub async fn commit_detail(
        &self,
        repo_id: PathBuf,
        sha: String,
    ) -> Result<Vec<DiffFile>, String> {
        if !is_object_id(&sha) {
            return Err("invalid commit reference".to_string());
        }
        let repo = self.ensure_registered_repo(&repo_id)?;
        tokio::task::spawn_blocking(move || read_commit_detail(&repo, &sha))
            .await
            .map_err(|e| e.to_string())?
            .map_err(|e| e.to_string())
    }

    /// One file of a commit, read alone on request, as a withheld file's
    /// "Load diff" asks: its hunks, or too large to preview. `path` is the
    /// file's key path, and a renamed file passes its `old_path` too, so it
    /// loads as one renamed file.
    pub async fn commit_diff(
        &self,
        repo_id: PathBuf,
        sha: String,
        path: String,
        old_path: Option<String>,
    ) -> Result<DiffFile, String> {
        if !is_object_id(&sha) {
            return Err("invalid commit reference".to_string());
        }
        let repo = self.ensure_registered_repo(&repo_id)?;
        tokio::task::spawn_blocking(move || {
            read_commit_file(&repo, &sha, &path, old_path.as_deref())
        })
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
    }

    /// An image file's two versions in a commit (`commit-graph`: *Commit
    /// Detail View*), against the same base as its diff, each decided by its
    /// bytes (`diff-view`: *Image Comparison*). `path` and `old_path` are as
    /// [`Self::commit_diff`] takes them. Read in at most four `git`
    /// processes, whatever the file's size.
    pub async fn commit_file_image(
        &self,
        repo_id: PathBuf,
        sha: String,
        path: String,
        old_path: Option<String>,
    ) -> Result<ImageVersions, String> {
        if !is_object_id(&sha) {
            return Err("invalid commit reference".to_string());
        }
        let repo = self.ensure_registered_repo(&repo_id)?;
        tokio::task::spawn_blocking(move || {
            commit_file_blobs(&repo, &sha, &path, old_path.as_deref()).map(|blobs| ImageVersions {
                old: ImageSide::of_blob(blobs.old),
                new: ImageSide::of_blob(blobs.new),
            })
        })
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
    }

    /// The commit garden: one stylized plant per top-level entry, grown from
    /// today's commits. Unconditional — no setting gates it. Returned in the
    /// order the section renders, per [`sort_plots`].
    ///
    /// **The leading sort key inherits [`GARDEN_COMMIT_LIMIT`]'s truncation.**
    /// `commit_log_authored_checked` takes the newest `GARDEN_COMMIT_LIMIT` commits by
    /// *committer* date across every ref, and `compute_garden` then keeps the
    /// ones whose *author* date is today. A fetch or a force-push landing more
    /// than that many commits with newer committer timestamps can therefore
    /// push work authored today out of the window: the plot's count drops, the
    /// entry is demoted, and at zero it becomes dormant and is omitted. Before
    /// the count became an ordering key this only shortened one plot; it can
    /// now reorder the section. Raising the limit or selecting on author date
    /// would fix it properly — this comment exists so the ordering is not read
    /// as an unqualified promise.
    ///
    /// [`sort_plots`]: openspec_core::sort_plots
    pub async fn commit_garden(&self) -> Result<Vec<WorkspaceGarden>, String> {
        let identity = self.settings.identity();
        let mut views = self.watcher.workspace_views();
        {
            let store = self.presentation.lock().map_err(|e| e.to_string())?;
            for view in &mut views {
                match view {
                    WorkspaceView::Repo(r) => {
                        let (dn, _) = store.lookup(&PresentationKey::Repo(r.repo_id.clone()));
                        r.display_name = dn;
                    }
                    WorkspaceView::Flat {
                        workspace,
                        display_name,
                        ..
                    } => {
                        let (dn, _) = store.lookup(&PresentationKey::Flat(workspace.uri.clone()));
                        *display_name = dn;
                    }
                }
            }
        }

        let cache = self.garden_cache.clone();
        tokio::task::spawn_blocking(move || {
            garden_plots(&views, local_today(), &identity, &cache, |repo| {
                commit_log_authored_checked(repo, GARDEN_COMMIT_LIMIT)
            })
        })
        .await
        .map_err(|e| e.to_string())
    }

    /// Aggregate the global Dashboard payload: cross-workspace analytics plus
    /// the developer's progress layer. The git reads run off the async runtime.
    pub async fn dashboard(&self) -> Result<DashboardData, String> {
        let identity = self.settings.identity();
        let mut views = self.watcher.workspace_views();
        {
            let store = self.presentation.lock().map_err(|e| e.to_string())?;
            join_presentation(&mut views, &store);
        }

        let heatmap_since = format!("{DASHBOARD_HEATMAP_WINDOW_DAYS} days ago");
        let day_axis = day_axis(DASHBOARD_HEATMAP_WINDOW_DAYS as u32);
        let today = today_str();
        let log = self.activity.clone();
        let cache = self.lifecycle_cache.clone();
        let commit_cache = self.commit_activity_cache.clone();

        tokio::task::spawn_blocking(move || {
            let mut lifecycles: std::collections::HashMap<PathBuf, Vec<ChangeLifecycle>> =
                std::collections::HashMap::new();
            for view in &views {
                if let WorkspaceView::Repo(r) = view {
                    let repo_id = RepoId(r.repo_id.clone());
                    // Routed through the cache: a repository whose history
                    // hasn't moved since the last fetch is not re-mined.
                    // `reconcile_lifecycle` stays idempotent whether `lcs`
                    // came from the cache or a fresh mine, so replaying it
                    // against a cache hit records nothing new — the intended
                    // behaviour.
                    let lcs = cache.get_or_compute(&repo_id, change_lifecycle_checked);
                    log.reconcile_lifecycle(&r.main_worktree, &lcs);
                    lifecycles.insert(r.repo_id.clone(), lcs);
                }
            }

            // ONE `git log` per repository, at the widest window any Dashboard
            // section needs (the 371-day heatmap). Every commit-derived surface
            // — the heatmap, the streak — is a filter over these same rows, so
            // no section spawns a second walk of its own.
            let mut commit_pairs: Vec<(String, Author)> = Vec::new();
            for view in &views {
                if let WorkspaceView::Repo(r) = view {
                    let repo_id = RepoId(r.repo_id.clone());
                    // Routed through the cache: a repository whose history
                    // hasn't moved since the last fetch is not re-walked. The
                    // miner cannot fail (the git helper is empty-on-error), so
                    // the error arm is uninhabited in practice — it exists to
                    // satisfy the shared cache's fallible-miner contract.
                    let pairs = commit_cache.get_or_compute(&repo_id, |r| {
                        Ok::<_, std::convert::Infallible>(commit_activity_with_authors(
                            r,
                            &heatmap_since,
                        ))
                    });
                    commit_pairs.extend(pairs);
                }
            }

            let mut data = compute_dashboard(
                &views,
                &today,
                |repo| lifecycles.get(&repo.0).cloned().unwrap_or_default(),
                |worktree_path: &Path, dated_dir: &str| {
                    parse_proposal_title(
                        &worktree_path
                            .join("openspec")
                            .join("changes")
                            .join("archive")
                            .join(dated_dir)
                            .join("proposal.md"),
                    )
                },
            );

            let all_achievements = log.query_window(DASHBOARD_HEATMAP_WINDOW_DAYS as u32);

            let scoped_achievements: Vec<_> = all_achievements
                .iter()
                .filter(|e| event_is_me(e, &identity))
                .cloned()
                .collect();
            let commit_days: Vec<String> = commit_pairs
                .iter()
                .filter(|(_, a)| is_me(a, &identity))
                .filter(|(iso, _)| iso.len() >= 10)
                .map(|(iso, _)| iso[..10].to_string())
                .collect();

            data.progress = compute_progress(&scoped_achievements, &commit_days, &day_axis, &today);
            // The creator set is deliberately read from the WHOLE log, not the
            // windowed slice above: an active change older than the heatmap
            // window would otherwise vanish from this tile while still counting
            // in the Dashboard's own "N active" footnote.
            data.progress.in_flight =
                scoped_in_flight(&views, &log.me_created_change_ids(&identity));

            data
        })
        .await
        .map_err(|e| e.to_string())
    }
}

/// A file's modification time as unix seconds, or `None` when the filesystem
/// does not report one this code can use.
///
/// Every failure folds to `None` rather than to a substitute value: absent
/// metadata, a platform that does not track modification times, and a stamp
/// before the unix epoch all mean "no time to show". Falling back to `0` would
/// turn each of them into a confident claim that the artifact was last written
/// in 1970 — the caller cannot tell a real epoch timestamp from a stand-in, so
/// none is offered.
async fn artifact_modified_at(path: &Path) -> Option<u64> {
    tokio::fs::metadata(path)
        .await
        .ok()?
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .map(|since_epoch| since_epoch.as_secs())
}

/// Resolve the on-disk path of one artifact of a change, enforcing the
/// path-traversal guard: the canonicalised file must stay under the workspace's
/// `openspec/changes/` subtree. Synchronous and side-effect-free beyond the
/// canonicalize stat, so it is unit-testable without a runtime — and shared by
/// every frontend's `read_artifact` so the guard has one implementation.
///
/// `artifact_kind` is one of `proposal`/`design`/`tasks`/`spec`; `capability`
/// is required for `spec`.
pub fn resolve_artifact_path(
    workspace: &Path,
    change_id: &str,
    artifact_kind: &str,
    capability: Option<&str>,
) -> Result<PathBuf, String> {
    let changes_root = workspace.join("openspec").join("changes");
    let change_dir = changes_root.join(change_id);

    let file_path = match artifact_kind {
        "proposal" => change_dir.join("proposal.md"),
        "design" => change_dir.join("design.md"),
        "tasks" => change_dir.join("tasks.md"),
        "spec" => {
            let cap = capability
                .ok_or_else(|| "spec artifact requires a `capability` name".to_string())?;
            change_dir.join("specs").join(cap).join("spec.md")
        }
        other => return Err(format!("unknown artifact kind: {other}")),
    };

    let changes_root_canonical = openspec_core::canonicalize(&changes_root)
        .map_err(|e| format!("workspace changes directory missing: {e}"))?;
    let resolved =
        openspec_core::canonicalize(&file_path).map_err(|e| format!("artifact not found: {e}"))?;
    if !resolved.starts_with(&changes_root_canonical) {
        return Err("artifact path escapes workspace".to_string());
    }
    Ok(resolved)
}

/// Case-insensitive document-type allow-list the open operation honours —
/// deliberately narrow so a link can never execute a file (Decision 4 of the
/// `open-artifact-links` design): executables, scripts, and anything
/// unrecognised fall to `LinkResolution::Refused`.
const OPENABLE_LINK_EXTENSIONS: &[&str] = &[
    "html", "htm", "png", "jpg", "jpeg", "gif", "svg", "webp", "avif", "css", "pdf", "txt", "json",
    "csv",
];

/// The outcome of classifying and resolving one anchor href from rendered
/// artifact markdown, once its root has already been authorized (see
/// [`AppService::open_artifact_link`], the only caller). A pure classified
/// result — no I/O beyond the canonicalising stat calls needed to resolve and
/// contain a file target — so it's unit-testable without a GUI and reusable
/// by any frontend.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkResolution {
    /// `http(s)`/`mailto:`/`tel:` — open the raw URL via the OS handler.
    External(String),
    /// A validated, canonicalised, allow-listed file inside the authorized
    /// root — open via the OS default handler for its type.
    File(PathBuf),
    /// No defined behaviour in v1: a relative markdown link, a fragment-only
    /// href, or any scheme other than the external four. Not an error — the
    /// frontend renders these with a deliberately inert affordance.
    Inert,
    /// Resolved but refused: a `..`/symlink escape, a target outside the
    /// allow-list, a directory, or a target that doesn't exist. Carries a
    /// short human-readable reason; the user-facing treatment is uniformly
    /// "quiet failure" regardless of which.
    Refused(String),
}

/// The URI scheme prefix of `href` (e.g. `"http"` for `"http://example.com"`),
/// lowercased, or `None` for a scheme-less relative reference. Mirrors RFC
/// 3986's `scheme = ALPHA *( ALPHA / DIGIT / "+" / "-" / "." )` grammar so a
/// relative markdown link — which never starts with `ALPHA ":"` — is never
/// misread as a scheme.
fn href_scheme(href: &str) -> Option<String> {
    let colon = href.find(':')?;
    let prefix = &href[..colon];
    let mut chars = prefix.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() => {}
        _ => return None,
    }
    if chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.')) {
        Some(prefix.to_ascii_lowercase())
    } else {
        None
    }
}

/// Classify and resolve one anchor href from rendered artifact markdown, once
/// `root` is already authorized by the browse-root rule (see
/// [`AppService::open_artifact_link`]). `base_path` is the root-relative path
/// of the markdown file being viewed; a relative file href resolves against
/// its parent directory. Mirrors [`resolve_artifact_path`]'s shape: pure and
/// synchronous beyond the canonicalising stat calls, so it's unit-testable
/// without a runtime.
///
/// Pipeline (design.md, Decision 3): classify scheme → strip fragment/query →
/// classify relative-markdown/fragment-only as inert → percent-decode once →
/// reject an absolute href and guard `base_path` (no absolute paths, no `..`
/// components) → join against `parent(base_path)` and canonicalise → require
/// containment under the canonical root → require a document-type allow-list
/// match and refuse directories.
fn resolve_artifact_link(root: &Path, base_path: &str, href: &str) -> LinkResolution {
    if let Some(scheme) = href_scheme(href) {
        return match scheme.as_str() {
            "http" | "https" | "mailto" | "tel" => LinkResolution::External(href.to_string()),
            _ => LinkResolution::Inert, // javascript:, file:, data:, ...
        };
    }
    if href.is_empty() || href.starts_with('#') {
        return LinkResolution::Inert;
    }

    // Strip fragment and query before classifying-by-extension or decoding,
    // so `./login.html#hero` and `./notes.md?v=2` are judged by their real
    // target rather than the suffix.
    let without_fragment = href.split('#').next().unwrap_or_default();
    let path_part = without_fragment.split('?').next().unwrap_or_default();

    // Relative markdown is reserved for future in-app navigation — inert in
    // v1. Case-insensitive, mirroring `read_workspace_file`'s
    // `eq_ignore_ascii_case`, so `./NOTES.MD` can't slip through as a "file"
    // and open in a text editor.
    if let Some(ext) = Path::new(path_part).extension().and_then(|e| e.to_str()) {
        if ext.eq_ignore_ascii_case("md") || ext.eq_ignore_ascii_case("markdown") {
            return LinkResolution::Inert;
        }
    }

    // Percent-decode exactly once now that scheme/markdown/fragment
    // classification is settled, so `./my%20file.html` resolves to the real
    // file on disk.
    let decoded = percent_encoding::percent_decode_str(path_part).decode_utf8_lossy();

    if Path::new(decoded.as_ref()).is_absolute() {
        return LinkResolution::Refused("absolute links are not allowed".to_string());
    }
    let base = Path::new(base_path);
    if base.is_absolute() {
        return LinkResolution::Refused("the viewed file's path must be relative".to_string());
    }
    if base.components().any(|c| matches!(c, Component::ParentDir)) {
        return LinkResolution::Refused("the viewed file's path must not contain `..`".to_string());
    }
    let base_dir = base.parent().unwrap_or_else(|| Path::new(""));

    // Canonicalising *before* the containment check is what closes both the
    // symlink escape (a symlink inside root pointing outside resolves to its
    // real path) and encoded traversal (`..%2f` decodes and joins like any
    // other `..`, then fails `starts_with` like any other escape).
    let root_canonical = match openspec_core::canonicalize(root) {
        Ok(p) => p,
        Err(_) => return LinkResolution::Refused("workspace root not found".to_string()),
    };
    let candidate = root.join(base_dir).join(decoded.as_ref());
    let resolved = match openspec_core::canonicalize(&candidate) {
        Ok(p) => p,
        Err(_) => return LinkResolution::Refused("target not found".to_string()),
    };
    if !resolved.starts_with(&root_canonical) {
        return LinkResolution::Refused("target escapes the workspace".to_string());
    }
    if resolved.is_dir() {
        return LinkResolution::Refused("directories cannot be opened".to_string());
    }
    let allowed = resolved
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| {
            OPENABLE_LINK_EXTENSIONS
                .iter()
                .any(|allow| e.eq_ignore_ascii_case(allow))
        });
    if !allowed {
        return LinkResolution::Refused("not an openable document type".to_string());
    }
    LinkResolution::File(resolved)
}

/// Every tracked folder with its repository, in registry order: the input to
/// [`identity_probe_paths`].
fn identity_probe_entries(registry: &WorkspaceRegistry) -> Vec<(PathBuf, Option<RepoId>)> {
    registry
        .entries()
        .into_iter()
        .map(|e| (e.folder.uri, e.repo_id))
        .collect()
}

/// `entries` without the folders that are not directories, so a missing first
/// worktree cannot hide its repository's identity from a sibling that exists.
fn existing_folders(entries: Vec<(PathBuf, Option<RepoId>)>) -> Vec<(PathBuf, Option<RepoId>)> {
    entries
        .into_iter()
        .filter(|(folder, _)| folder.is_dir())
        .collect()
}

/// Join presentation overrides (display name + tint) into the top-level views.
fn join_presentation(views: &mut [WorkspaceView], store: &WorkspacePresentationStore) {
    for view in views.iter_mut() {
        match view {
            WorkspaceView::Repo(r) => {
                let (dn, c) = store.lookup(&PresentationKey::Repo(r.repo_id.clone()));
                r.display_name = dn;
                r.color = c;
            }
            WorkspaceView::Flat {
                workspace,
                display_name,
                color,
                ..
            } => {
                let (dn, c) = store.lookup(&PresentationKey::Flat(workspace.uri.clone()));
                *display_name = dn;
                *color = c;
            }
        }
    }
}

/// The presentation key of the top-level row a workspace belongs to: its
/// repository group when it is inside one, otherwise its own flat key. This is
/// the same selection `list_workspaces` and `set_workspace_presentation` make,
/// factored out so the notification dispatcher resolves rows identically —
/// a change in one worktree of a parked repository must be as silent as one in
/// any other.
///
/// Falls back to the flat key for a path the registry does not know, which is
/// the conservative answer: an unknown row is not parked.
pub fn row_key_for_workspace(
    registry: &Mutex<WorkspaceRegistry>,
    workspace: &Path,
) -> PresentationKey {
    let repo_id = registry
        .lock()
        .ok()
        .and_then(|reg| reg.entry(workspace).and_then(|e| e.repo_id.clone()));
    match repo_id {
        Some(r) => PresentationKey::Repo(r.as_path().to_path_buf()),
        None => PresentationKey::Flat(workspace.to_path_buf()),
    }
}

/// Pure decision function: given the unregistered workspace's canonical path
/// and its repo association (if any), plus whether the repository still has any
/// other user-registered workspace, return the presentation keys to drop.
///
/// Flat workspaces always drop their own `Flat` key. Repo-member workspaces drop
/// the shared `Repo` key only when their cascade fired — i.e. the repository no
/// longer has any user-registered worktree.
fn presentation_keys_to_drop(
    canonical: &Path,
    target_repo_id: Option<&Path>,
    repo_still_has_user_registered: bool,
) -> Vec<PresentationKey> {
    match target_repo_id {
        None => vec![PresentationKey::Flat(canonical.to_path_buf())],
        Some(repo_id) if !repo_still_has_user_registered => {
            vec![PresentationKey::Repo(repo_id.to_path_buf())]
        }
        Some(_) => Vec::new(),
    }
}

fn repo_still_has_user_registered(registry: &WorkspaceRegistry, repo_id: &Path) -> bool {
    registry.entries().iter().any(|e| {
        matches!(e.origin, WorkspaceOrigin::UserRegistered)
            && e.repo_id.as_ref().map(|r| r.as_path()) == Some(repo_id)
    })
}

/// Count active (non-archived) changes the developer created, for the *Me*
/// scope's in-flight tile.
fn scoped_in_flight(
    views: &[WorkspaceView],
    me_created: &std::collections::HashSet<String>,
) -> u32 {
    use std::collections::HashSet;
    let mut active: HashSet<&str> = HashSet::new();
    for view in views {
        match view {
            WorkspaceView::Repo(r) => {
                for lc in &r.active {
                    active.insert(lc.name.as_str());
                }
            }
            WorkspaceView::Flat { changes, .. } => {
                for c in changes {
                    active.insert(c.change_id.as_str());
                }
            }
        }
    }
    active.iter().filter(|id| me_created.contains(**id)).count() as u32
}

/// One plot per top-level entry of `views`, in the order the garden renders
/// ([`sort_plots`]). Each repository's commits come through `cache`, mined by
/// `miner` only on a miss, so a fetch with no history move runs no git and a
/// failed mine is retried on the next fetch. A repository in the WSL
/// filesystem bypasses the cache, since no history-moved signal reaches it.
/// Everything that changes without
/// a history move is applied after the cache, on every call: `today`, the
/// `identity` behind each node's accent, and the entry's label, key and
/// active-change count, read from `views` (`commit-garden`: *Commit Mining At
/// Most Once Per History Change*).
///
/// A named function rather than a closure inside `commit_garden`'s `async fn`,
/// which `cargo mutants` would not see, and so a test can count the mines.
///
/// [`sort_plots`]: openspec_core::sort_plots
fn garden_plots<E: std::fmt::Display>(
    views: &[WorkspaceView],
    today: chrono::NaiveDate,
    identity: &IdentityConfig,
    cache: &GardenCache,
    miner: impl Fn(&RepoId) -> Result<Vec<openspec_core::AuthoredCommit>, E>,
) -> Vec<WorkspaceGarden> {
    let mut plants: Vec<WorkspaceGarden> = views
        .iter()
        .map(|view| match view {
            WorkspaceView::Repo(r) => {
                let repo = RepoId(r.repo_id.clone());
                let mine = |repo: &RepoId| miner(repo).map(Arc::new);
                // A repository in the WSL filesystem gets no history-moved
                // signal: its `RepoMonitor` watches with the native watcher,
                // which the 9P share never notifies, so a cached list would
                // never refresh. It is mined on every fetch, as before the
                // cache.
                let commits = if openspec_core::is_wsl_path(&r.repo_id) {
                    mine(&repo).unwrap_or_else(|err| {
                        eprintln!("garden: mining failed for {}: {err}", r.repo_id.display());
                        Arc::default()
                    })
                } else {
                    cache.get_or_compute(&repo, mine)
                };
                let mut plant = compute_garden(&commits, today, identity);
                plant.label = r.display_name.clone().unwrap_or_else(|| r.name.clone());
                plant.entry_key = r.repo_id.to_string_lossy().into_owned();
                // Registry-wide, exactly as the removed breakdown's count was —
                // not the hero's developer-scoped in-flight tile
                // (`commit-garden`: *Plot Caption*).
                plant.active_count = r.active.len();
                plant
            }
            WorkspaceView::Flat {
                workspace,
                changes,
                display_name,
                ..
            } => WorkspaceGarden {
                label: display_name
                    .clone()
                    .unwrap_or_else(|| workspace.name.clone()),
                entry_key: workspace.uri.to_string_lossy().into_owned(),
                // A flat workspace is always dormant and so never rendered,
                // but the count is honest rather than left at a zero that
                // would later read as data.
                active_count: changes.len(),
                dormant: true,
                commits: Vec::new(),
                edges: Vec::new(),
                lane_count: 0,
            },
        })
        .collect();
    // The garden is the Dashboard's only per-repository list now that the
    // analytics band is gone, so it carries its own order rather than
    // inheriting the registry's. The comparator lives in `openspec-core`
    // (`commit-garden`: *Deterministic Plot Order*).
    sort_plots(&mut plants);
    plants
}

/// Seed the activity log from git history on first launch (when the log is
/// empty). Once per distinct repository in the registry. Routes lifecycle
/// mining through `cache` so first launch does not mine every repository
/// twice — once here, once for the first Dashboard fetch. Returns whether
/// anything was actually recorded (not merely whether a backfill pass was
/// attempted — `log.record_all` is itself a no-op for an empty batch, e.g. an
/// empty registry or repos with no recoverable lifecycle/task-history data),
/// so [`AppService::spawn_backfill`] knows whether its post-backfill
/// `GraphChanged` nudge has anything to announce.
fn backfill_activity(
    registry: &Arc<Mutex<WorkspaceRegistry>>,
    log: &Arc<ActivityLog>,
    cache: &LifecycleCache,
) -> bool {
    if !log.is_empty() {
        return false;
    }
    let repo_ids = match registry.lock() {
        Ok(reg) => reg.repos(),
        Err(_) => return false,
    };
    let mut recorded = false;
    for repo_id in repo_ids {
        let main_wt = worktree_list(&repo_id)
            .into_iter()
            .find(|wt| wt.is_main)
            .map(|wt| wt.path)
            .or_else(|| repo_id.as_path().parent().map(Path::to_path_buf))
            .unwrap_or_else(|| repo_id.as_path().to_path_buf());
        let lifecycles = cache.get_or_compute(&repo_id, change_lifecycle_checked);
        let task_history = task_completion_history(&repo_id, BACKFILL_SINCE);
        let events = build_backfill(&main_wt, &lifecycles, &task_history);
        recorded |= !events.is_empty();
        log.record_all(events);
    }
    recorded
}

/// The join behind [`AppService::pull_request_links`], on owned inputs so it
/// can run on the blocking pool. Rows are passed in the order a worktree
/// lists them — BitBucket, then GitHub authored, then GitHub review-requested
/// — each tagged with its provider and role.
fn join_pull_request_links(
    watcher: &WatcherManager,
    bitbucket: &BitbucketPullRequestsState,
    github: &GithubPullRequestsState,
    views: &[WorkspaceView],
) -> crate::pull_request_links::PullRequestLinks {
    use crate::events::PullRequestProvider;
    use crate::pull_request_links::{
        link_pull_requests, PullRequestInput, PullRequestRole, RepoInput,
    };

    fn listed(
        provider: PullRequestProvider,
        role: PullRequestRole,
        rows: &[crate::pull_requests::PullRequestSummary],
    ) -> Vec<PullRequestInput<'_>> {
        rows.iter()
            .map(|row| PullRequestInput {
                provider,
                role,
                row,
            })
            .collect()
    }
    let mut inputs = listed(
        PullRequestProvider::Bitbucket,
        PullRequestRole::Authored,
        &bitbucket.pull_requests,
    );
    inputs.extend(listed(
        PullRequestProvider::Github,
        PullRequestRole::Authored,
        &github.authored,
    ));
    inputs.extend(listed(
        PullRequestProvider::Github,
        PullRequestRole::ReviewRequested,
        &github.review_requested,
    ));

    let repos: Vec<(
        &openspec_core::repo_view::RepoView,
        Vec<openspec_core::Remote>,
    )> = views
        .iter()
        .filter_map(|view| match view {
            WorkspaceView::Repo(repo) => Some(repo),
            WorkspaceView::Flat { .. } => None,
        })
        .map(|repo| (repo, watcher.remotes(&RepoId(repo.repo_id.clone()))))
        .collect();
    let repo_inputs: Vec<RepoInput<'_>> = repos
        .iter()
        .map(|(repo, remotes)| RepoInput {
            repo_id: &repo.repo_id,
            main_worktree: &repo.main_worktree,
            worktrees: &repo.worktree_refs,
            remotes,
        })
        .collect();
    link_pull_requests(&inputs, &repo_inputs)
}

/// The blocking read behind [`AppService::commit_detail`]: the commit's
/// parents, then its file list, the line rule over it, and one streamed patch
/// read for the eager files it has to reach. Each file is assembled from its
/// list record — status, paths, modes and counts — and the content the patch
/// read returned.
fn read_commit_detail(repo: &RepoId, sha: &str) -> Result<Vec<DiffFile>, CommitReadError> {
    let base = commit_base(repo, sha)?;
    let mut files = commit_file_list(repo, &base)?;
    // A binary file has no counts, and no patch to show.
    let mut to_read = eager_by_lines(files.iter().map(|file| {
        file.additions
            .zip(file.deletions)
            .map(|(added, removed)| added.saturating_add(removed))
    }));
    // The line rule counts a file with no hunks to show as nothing, so it is
    // eager and never withheld; its content is known from the list alone, and
    // the patch read stops after the last eager file that has lines.
    for (file, read) in files.iter_mut().zip(&mut to_read) {
        if has_no_hunks(file) {
            file.content = DiffContent::Hunks { hunks: Vec::new() };
            *read = false;
        }
    }
    let contents = commit_patch(repo, &base, &files, &to_read)?;
    Ok(files
        .into_iter()
        .zip(contents)
        .map(|(file, content)| DiffFile { content, ..file })
        .collect())
}

/// Whether the file list alone shows that `file` has no hunks to show: it
/// changed no lines, as a mode-only change, a pure rename, or an empty file
/// added or deleted does. Never a type change, which git writes as a deletion
/// and a creation: a regular file replaced by a symlink to its own text
/// changes no lines by its counts, yet both of its sections have them.
fn has_no_hunks(file: &DiffFile) -> bool {
    file.additions == Some(0) && file.deletions == Some(0) && file.status != FileStatus::TypeChanged
}

/// The blocking read behind [`AppService::commit_diff`]: the commit's parents,
/// then the one-file read against the same base as the rest of its diff. An
/// empty path is refused before git is asked, since as a literal pathspec it
/// would match every file the commit changed.
fn read_commit_file(
    repo: &RepoId,
    sha: &str,
    path: &str,
    old_path: Option<&str>,
) -> Result<DiffFile, CommitReadError> {
    if path.is_empty() || old_path == Some("") {
        return Err(CommitReadError::NoSuchFile);
    }
    let base = commit_base(repo, sha)?;
    commit_file_diff(repo, &base, path, old_path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pull_requests::PullRequestsStatus;
    use std::time::Duration;

    // ---- garden_plots: the garden's per-repository commit cache ----

    const GARDEN_ISO: &str = "2026-06-08T12:00:00+00:00";

    fn garden_day(iso: &str) -> chrono::NaiveDate {
        chrono::DateTime::parse_from_rfc3339(iso)
            .unwrap()
            .with_timezone(&chrono::Local)
            .date_naive()
    }

    fn garden_repo(name: &str, active: usize) -> WorkspaceView {
        WorkspaceView::Repo(openspec_core::RepoView {
            repo_id: PathBuf::from(format!("/{name}/.git")),
            main_worktree: PathBuf::from(format!("/{name}")),
            name: name.to_string(),
            default_branch: None,
            active: (0..active)
                .map(|n| openspec_core::LogicalChange {
                    name: format!("change-{n}"),
                    instances: Vec::new(),
                })
                .collect(),
            archived: Vec::new(),
            display_name: None,
            color: None,
            dirty: false,
            dirty_worktrees: Vec::new(),
            worktrees: Vec::new(),
            has_uncommitted_specs: false,
            has_open_spec: true,
            disabled: false,
            worktree_refs: Vec::new(),
        })
    }

    fn garden_commit(id: &str, email: &str) -> openspec_core::AuthoredCommit {
        openspec_core::AuthoredCommit {
            id: id.to_string(),
            parents: Vec::new(),
            author: Author::new(Some("Someone".into()), Some(email.into())),
            date: GARDEN_ISO.to_string(),
            subject: format!("commit {id}"),
            refs: Vec::new(),
        }
    }

    fn garden_identity(emails: &[&str]) -> IdentityConfig {
        IdentityConfig {
            display_name: None,
            aliases: emails
                .iter()
                .map(|e| Author::new(None, Some(e.to_string())))
                .collect(),
        }
    }

    /// A miner that counts its calls per repository and answers one commit
    /// by `other@x.com` for each.
    struct CountingMiner(Mutex<std::collections::HashMap<PathBuf, usize>>);

    impl CountingMiner {
        fn new() -> Self {
            Self(Mutex::new(std::collections::HashMap::new()))
        }
        fn mine(
            &self,
            repo: &RepoId,
        ) -> Result<Vec<openspec_core::AuthoredCommit>, openspec_core::LifecycleError> {
            *self.0.lock().unwrap().entry(repo.0.clone()).or_default() += 1;
            Ok(vec![garden_commit(
                &repo.0.to_string_lossy(),
                "other@x.com",
            )])
        }
        fn calls(&self, name: &str) -> usize {
            let key = PathBuf::from(format!("/{name}/.git"));
            self.0.lock().unwrap().get(&key).copied().unwrap_or(0)
        }
    }

    #[test]
    fn a_second_garden_fetch_without_a_history_move_mines_nothing() {
        let cache = GardenCache::new();
        let miner = CountingMiner::new();
        let views = [garden_repo("a", 1), garden_repo("b", 0)];
        let (today, me) = (garden_day(GARDEN_ISO), garden_identity(&["me@x.com"]));

        let first = garden_plots(&views, today, &me, &cache, |r| miner.mine(r));
        let second = garden_plots(&views, today, &me, &cache, |r| miner.mine(r));

        assert_eq!((miner.calls("a"), miner.calls("b")), (1, 1));
        assert_eq!(first, second);
        let mut labels: Vec<&str> = first.iter().map(|p| p.label.as_str()).collect();
        labels.sort_unstable();
        assert_eq!(labels, ["a", "b"]);
        assert!(first.iter().all(|p| !p.dormant && p.commits.len() == 1));
    }

    #[test]
    fn invalidating_one_garden_repository_re_mines_only_it() {
        let cache = GardenCache::new();
        let miner = CountingMiner::new();
        let views = [garden_repo("a", 0), garden_repo("b", 0)];
        let (today, me) = (garden_day(GARDEN_ISO), garden_identity(&["me@x.com"]));

        garden_plots(&views, today, &me, &cache, |r| miner.mine(r));
        cache.invalidate(&RepoId(PathBuf::from("/a/.git")));
        garden_plots(&views, today, &me, &cache, |r| miner.mine(r));

        assert_eq!((miner.calls("a"), miner.calls("b")), (2, 1));
    }

    #[test]
    fn a_failed_garden_mine_is_retried_on_the_next_fetch() {
        let cache = GardenCache::new();
        let calls = std::sync::atomic::AtomicUsize::new(0);
        let failing = |_: &RepoId| {
            calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Err::<Vec<openspec_core::AuthoredCommit>, _>("git failed")
        };
        let views = [garden_repo("a", 0)];
        let (today, me) = (garden_day(GARDEN_ISO), garden_identity(&["me@x.com"]));

        let failed = garden_plots(&views, today, &me, &cache, failing);
        assert!(failed[0].dormant);
        garden_plots(&views, today, &me, &cache, failing);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 2);

        let miner = CountingMiner::new();
        let recovered = garden_plots(&views, today, &me, &cache, |r| miner.mine(r));
        assert!(!recovered[0].dormant);
        assert_eq!(miner.calls("a"), 1);
    }

    #[test]
    fn a_new_day_or_a_new_alias_changes_the_garden_without_a_re_mine() {
        let cache = GardenCache::new();
        let miner = CountingMiner::new();
        let views = [garden_repo("a", 0)];
        let today = garden_day(GARDEN_ISO);
        let me = garden_identity(&["me@x.com"]);

        let before = garden_plots(&views, today, &me, &cache, |r| miner.mine(r));
        assert!(!before[0].commits[0].is_me);

        let claimed = garden_identity(&["me@x.com", "other@x.com"]);
        let after = garden_plots(&views, today, &claimed, &cache, |r| miner.mine(r));
        assert!(after[0].commits[0].is_me, "the alias claims the node");

        let tomorrow = today.succ_opt().unwrap();
        let next_day = garden_plots(&views, tomorrow, &me, &cache, |r| miner.mine(r));
        assert!(
            next_day[0].dormant,
            "yesterday's commit is no longer today's"
        );

        assert_eq!(miner.calls("a"), 1);
    }

    /// The WSL share delivers no file events, so no `GraphChanged` would ever
    /// refresh a cached list: a WSL repository is mined on every fetch.
    #[test]
    fn a_wsl_repository_bypasses_the_garden_cache() {
        let cache = GardenCache::new();
        let miner = CountingMiner::new();
        let (today, me) = (garden_day(GARDEN_ISO), garden_identity(&["me@x.com"]));
        let mut wsl = garden_repo("a", 0);
        if let WorkspaceView::Repo(r) = &mut wsl {
            r.repo_id = PathBuf::from(r"\\wsl.localhost\Ubuntu\home\u\a\.git");
        }
        let views = [wsl, garden_repo("b", 0)];

        garden_plots(&views, today, &me, &cache, |r| miner.mine(r));
        let plots = garden_plots(&views, today, &me, &cache, |r| miner.mine(r));

        let wsl_calls = miner
            .0
            .lock()
            .unwrap()
            .iter()
            .filter(|(path, _)| openspec_core::is_wsl_path(path))
            .map(|(_, calls)| *calls)
            .sum::<usize>();
        assert_eq!((wsl_calls, miner.calls("b")), (2, 1));
        assert!(plots.iter().all(|p| !p.dormant), "{plots:?}");

        let failing = |_: &RepoId| Err::<Vec<openspec_core::AuthoredCommit>, _>("git failed");
        let failed = garden_plots(&views[..1], today, &me, &cache, failing);
        assert!(failed[0].dormant, "a failed WSL mine is a dormant plot");
    }

    #[test]
    fn the_garden_reads_labels_keys_and_active_counts_from_the_views() {
        let cache = GardenCache::new();
        let miner = CountingMiner::new();
        let (today, me) = (garden_day(GARDEN_ISO), garden_identity(&["me@x.com"]));

        garden_plots(&[garden_repo("a", 1)], today, &me, &cache, |r| {
            miner.mine(r)
        });
        let mut renamed = garden_repo("a", 3);
        if let WorkspaceView::Repo(r) = &mut renamed {
            r.display_name = Some("Alpha".into());
        }
        let flat = WorkspaceView::Flat {
            workspace: openspec_core::WorkspaceFolder {
                uri: PathBuf::from("/flat"),
                name: "flat".into(),
            },
            changes: vec![ChangeData {
                change_id: "loose".into(),
                title: None,
                sections: Vec::new(),
                total_tasks: 0,
                completed_tasks: 0,
                artifacts: ArtifactStatus::default(),
                workspace: openspec_core::WorkspaceFolder {
                    uri: PathBuf::from("/flat"),
                    name: "flat".into(),
                },
            }],
            display_name: None,
            color: None,
            has_open_spec: true,
            disabled: false,
        };
        let plots = garden_plots(&[flat, renamed], today, &me, &cache, |r| miner.mine(r));

        assert_eq!(miner.calls("a"), 1);
        let alpha = plots
            .iter()
            .find(|p| p.label == "Alpha")
            .expect("{plots:?}");
        assert_eq!(alpha.active_count, 3);
        assert_eq!(alpha.entry_key, "/a/.git");
        assert_eq!(plots[0].label, "Alpha", "sorted: the live plot leads");
        let flat = plots.iter().find(|p| p.label == "flat").unwrap();
        assert!(flat.dormant);
        assert_eq!(flat.entry_key, "/flat");
        assert_eq!(flat.active_count, 1);
    }

    /// The in-flight tile counts the developer's own active changes — not every
    /// active change, and not zero.
    #[test]
    fn scoped_in_flight_counts_only_active_changes_the_developer_created() {
        use openspec_core::{ArtifactStatus, ChangeData, WorkspaceFolder};
        use std::collections::HashSet;

        let folder = WorkspaceFolder {
            uri: PathBuf::from("/ws"),
            name: "ws".to_string(),
        };
        let change = |id: &str| ChangeData {
            change_id: id.to_string(),
            title: None,
            sections: Vec::new(),
            total_tasks: 0,
            completed_tasks: 0,
            artifacts: ArtifactStatus::default(),
            workspace: folder.clone(),
        };
        let views = vec![WorkspaceView::Flat {
            workspace: folder.clone(),
            changes: vec![change("mine-a"), change("mine-b"), change("theirs")],
            display_name: None,
            color: None,
            has_open_spec: true,
            disabled: false,
        }];

        // `archived-already` is mine but no longer active, so it must not count:
        // the tile is the intersection of "active now" and "created by me".
        let me: HashSet<String> = ["mine-a", "mine-b", "archived-already"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert_eq!(
            scoped_in_flight(&views, &me),
            2,
            "only the two of mine that are still active count"
        );
        assert_eq!(
            scoped_in_flight(&views, &HashSet::new()),
            0,
            "nothing of mine is active yet"
        );
    }

    #[tokio::test]
    async fn commit_detail_and_diff_refuse_non_object_id_ref() {
        // The AppService boundary rejects a non-hex ref before any git call, on
        // both transports — a regression guard for the `is_object_id` check that
        // task 3.2 exercised only at the predicate level.
        let dir = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(dir.path().to_path_buf());
        let repo = PathBuf::from("/nonexistent/repo/.git");

        for bad in ["HEAD", "--output=x", ":/msg", ""] {
            let e = svc
                .commit_detail(repo.clone(), bad.to_string())
                .await
                .unwrap_err();
            assert_eq!(e, "invalid commit reference", "commit_detail({bad:?})");
            let e = svc
                .commit_diff(repo.clone(), bad.to_string(), "f".to_string(), None)
                .await
                .unwrap_err();
            assert_eq!(e, "invalid commit reference", "commit_diff({bad:?})");
            let e = svc
                .commit_file_image(repo.clone(), bad.to_string(), "f.png".to_string(), None)
                .await
                .unwrap_err();
            assert_eq!(e, "invalid commit reference", "commit_file_image({bad:?})");
        }
    }

    #[test]
    fn flat_workspace_drops_its_flat_key() {
        let keys = presentation_keys_to_drop(Path::new("/ws/flat"), None, false);
        assert_eq!(keys, vec![PresentationKey::Flat("/ws/flat".into())]);
    }

    #[test]
    fn repo_member_unregister_with_other_user_registrations_drops_nothing() {
        let keys =
            presentation_keys_to_drop(Path::new("/r/main"), Some(Path::new("/r/.git")), true);
        assert!(
            keys.is_empty(),
            "repo presentation must survive when another user-registered workspace remains"
        );
    }

    #[test]
    fn last_repo_member_unregister_drops_the_repo_key() {
        let keys =
            presentation_keys_to_drop(Path::new("/r/main"), Some(Path::new("/r/.git")), false);
        assert_eq!(keys, vec![PresentationKey::Repo("/r/.git".into())]);
    }

    #[test]
    fn resolve_artifact_path_accepts_in_tree_proposal() {
        let dir = tempfile::tempdir().unwrap();
        let ws = dir.path();
        let change_dir = ws.join("openspec").join("changes").join("add-x");
        std::fs::create_dir_all(&change_dir).unwrap();
        std::fs::write(change_dir.join("proposal.md"), "# X").unwrap();

        let resolved = resolve_artifact_path(ws, "add-x", "proposal", None).unwrap();
        let changes_root =
            openspec_core::canonicalize(&ws.join("openspec").join("changes")).unwrap();
        assert!(resolved.starts_with(&changes_root));
        assert!(resolved.ends_with("proposal.md"));
    }

    #[test]
    fn resolve_artifact_path_rejects_escape_outside_changes() {
        let dir = tempfile::tempdir().unwrap();
        let ws = dir.path();
        let change_dir = ws.join("openspec").join("changes").join("add-x");
        std::fs::create_dir_all(change_dir.join("specs")).unwrap();
        // A real `spec.md` *outside* openspec/changes/ that a crafted capability
        // would reach if the guard were absent.
        std::fs::create_dir_all(ws.join("secret")).unwrap();
        std::fs::write(ws.join("secret").join("spec.md"), "top secret").unwrap();

        // capability climbs out of changes/add-x/specs/ back to ws/secret/.
        let err =
            resolve_artifact_path(ws, "add-x", "spec", Some("../../../../secret")).unwrap_err();
        assert!(
            err.contains("escapes"),
            "expected escape rejection, got: {err}"
        );
    }

    #[test]
    fn resolve_artifact_path_unknown_kind_errs() {
        let dir = tempfile::tempdir().unwrap();
        let err = resolve_artifact_path(dir.path(), "add-x", "bogus", None).unwrap_err();
        assert!(err.contains("unknown artifact kind"));
    }

    #[test]
    fn resolve_artifact_path_spec_requires_capability() {
        let dir = tempfile::tempdir().unwrap();
        let err = resolve_artifact_path(dir.path(), "add-x", "spec", None).unwrap_err();
        assert!(err.contains("capability"));
    }

    // --- Registry-membership authorization (authorize-command-paths) ---------

    fn git(args: &[&str], cwd: &Path) {
        let out = std::process::Command::new("git")
            .args(args)
            .current_dir(cwd)
            .output()
            .expect("git invocation");
        assert!(
            out.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    /// A git repo carrying an `openspec/changes/` tree and one commit; returns
    /// its canonical root.
    fn init_openspec_repo(root: &Path) -> PathBuf {
        std::fs::create_dir_all(root.join("openspec").join("changes")).unwrap();
        git(&["init", "-b", "main"], root);
        git(&["config", "user.email", "t@t"], root);
        git(&["config", "user.name", "t"], root);
        git(&["commit", "--allow-empty", "-m", "init"], root);
        openspec_core::canonicalize(root).unwrap()
    }

    fn register(svc: &AppService, path: &Path) {
        svc.registry
            .lock()
            .unwrap()
            .register(path.to_path_buf())
            .unwrap();
    }

    // --- Damaged config files at bootstrap (atomic-settings-persistence) -----

    /// `settings-view`: *A settings file that fails to parse is moved aside
    /// before startup saves*: the first-run identity seed writes a new file
    /// and never touches the backup.
    #[test]
    fn bootstrap_moves_a_truncated_settings_file_aside_before_the_identity_seed() {
        let cfg = tempfile::tempdir().unwrap();
        let roots = tempfile::tempdir().unwrap();
        let root = init_openspec_repo(&roots.path().join("repo"));
        {
            let svc = AppService::bootstrap(cfg.path().to_path_buf());
            register(&svc, &root);
        }
        let settings = cfg.path().join("settings.json");
        let truncated = r#"{"notificationsEnabled": false, "identity": {"displayName": "Ki"#;
        std::fs::write(&settings, truncated).unwrap();

        let svc = AppService::bootstrap(cfg.path().to_path_buf());

        let backup = cfg.path().join("settings.json.corrupt-0");
        assert!(
            matches!(
                svc.settings.load_outcome(),
                SettingsLoad::MovedAside { backup: b, .. } if *b == backup
            ),
            "{:?}",
            svc.settings.load_outcome()
        );
        assert_eq!(std::fs::read_to_string(&backup).unwrap(), truncated);
        let written: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&settings).unwrap()).unwrap();
        assert_eq!(written["identity"]["aliases"][0]["email"], "t@t");
    }

    /// `theme-system`: *The Appearance Persists and Reaches Every Window*. Each
    /// stored appearance raises exactly one notice carrying the whole pair as
    /// stored, an unchanged one included, on the broadcast every window and
    /// served tab drains; and it is what a fresh service reads back.
    #[test]
    fn each_stored_appearance_raises_one_notice_carrying_the_pair() {
        use crate::settings::{ColorScheme, Theme};
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let mut notices = svc.subscribe_notices();
        let blueprint_dark = Appearance {
            theme: Theme::Blueprint,
            scheme: ColorScheme::Dark,
        };
        let mycelium_system = Appearance {
            theme: Theme::Mycelium,
            scheme: ColorScheme::System,
        };

        svc.set_appearance(blueprint_dark).unwrap();
        svc.set_appearance(blueprint_dark).unwrap();
        svc.set_appearance(mycelium_system).unwrap();

        assert_eq!(
            heard(&mut notices),
            [
                ServiceNotice::AppearanceChanged(blueprint_dark),
                ServiceNotice::AppearanceChanged(blueprint_dark),
                ServiceNotice::AppearanceChanged(mycelium_system),
            ]
        );
        assert_eq!(svc.settings.appearance(), mycelium_system);
        drop(svc);
        let reloaded = AppService::bootstrap(cfg.path().to_path_buf());
        assert_eq!(reloaded.settings.appearance(), mycelium_system);
    }

    /// An appearance the settings store refuses to save does not change, so no
    /// window is told it did — the window that asked restores the stored one
    /// (`theme-system`: *A failed write restores the stored appearance*).
    #[test]
    fn an_appearance_that_cannot_be_saved_is_not_announced() {
        use crate::settings::{ColorScheme, Theme};
        let cfg = tempfile::tempdir().unwrap();
        std::fs::create_dir(cfg.path().join("settings.json")).unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let mut notices = svc.subscribe_notices();

        let err = svc
            .set_appearance(Appearance {
                theme: Theme::Folio,
                scheme: ColorScheme::Light,
            })
            .unwrap_err();
        assert!(err.to_string().contains("will not save over it"), "{err}");
        assert_eq!(svc.settings.appearance(), Appearance::default());
        assert!(matches!(
            notices.try_recv(),
            Err(broadcast::error::TryRecvError::Empty)
        ));
    }

    /// A provider flag the settings store refuses to save does not change, so
    /// no window is told it did: nothing is announced and the flag reads as
    /// before. `settings.json` is a directory at bootstrap, which holds the
    /// store for the session.
    #[test]
    fn a_provider_flag_that_cannot_be_saved_is_not_announced() {
        let cfg = tempfile::tempdir().unwrap();
        std::fs::create_dir(cfg.path().join("settings.json")).unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        assert!(matches!(
            svc.settings.load_outcome(),
            SettingsLoad::Unreadable(_)
        ));
        let mut notices = svc.subscribe_notices();

        let err = svc.set_github_enabled(true).unwrap_err();
        assert!(err.to_string().contains("will not save over it"), "{err}");
        assert!(!svc.settings.github_enabled());
        assert!(matches!(
            notices.try_recv(),
            Err(broadcast::error::TryRecvError::Empty)
        ));

        let err = svc.set_bitbucket_enabled(true).unwrap_err();
        assert!(err.to_string().contains("will not save over it"), "{err}");
        assert!(!svc.settings.bitbucket_enabled());
        assert!(matches!(
            notices.try_recv(),
            Err(broadcast::error::TryRecvError::Empty)
        ));

        assert!(svc.set_github_token("ghp_x".into()).is_err());
        assert!(svc
            .set_bitbucket_credentials("u".into(), "t".into())
            .is_err());
        assert_eq!(
            svc.settings.github_config_view().stored_source,
            crate::settings::StoredCredentialSource::None
        );
        assert_eq!(
            svc.settings.bitbucket_config_view().stored_source,
            crate::settings::StoredCredentialSource::None
        );
    }

    /// A git repository with one committed change, which the launch backfill
    /// has history to record from.
    fn repo_with_history(root: &Path) -> PathBuf {
        let change = root.join("openspec/changes/add-x");
        std::fs::create_dir_all(&change).unwrap();
        std::fs::write(change.join("proposal.md"), "# X").unwrap();
        std::fs::write(change.join("tasks.md"), "- [x] one\n").unwrap();
        for args in [
            &["init", "-q", "-b", "main"][..],
            &["config", "user.email", "t@t"],
            &["config", "user.name", "t"],
            &["add", "-A"],
            &["commit", "-q", "-m", "add x"],
        ] {
            let out = std::process::Command::new("git")
                .args(args)
                .current_dir(root)
                .output()
                .unwrap();
            assert!(out.status.success(), "git {args:?}");
        }
        root.canonicalize().unwrap()
    }

    fn backfill(svc: &AppService) -> bool {
        backfill_activity(&svc.registry, &svc.activity, &svc.lifecycle_cache)
    }

    /// A torn final entry keeps every good event, so the log is not empty and
    /// the launch backfill does not run again (`activity-log`: *A torn final
    /// entry does not empty the log*).
    #[test]
    fn a_torn_activity_log_does_not_re_run_the_backfill() {
        let cfg = tempfile::tempdir().unwrap();
        let ws = tempfile::tempdir().unwrap();
        let event = openspec_core::Achievement::new(
            openspec_core::AchievementKind::TaskCompleted,
            1,
            PathBuf::from("/ws"),
            None,
            1,
        );
        let good = format!("{}\n", serde_json::to_string(&event).unwrap());
        std::fs::write(
            cfg.path().join("activity.jsonl"),
            format!("{good}{{\"kind\":\"ta"),
        )
        .unwrap();

        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        svc.registry
            .lock()
            .unwrap()
            .register(repo_with_history(ws.path()))
            .unwrap();

        assert!(
            !backfill(&svc),
            "the log is not empty, so nothing is backfilled"
        );
        assert_eq!(svc.activity.snapshot(), [event]);
        assert_eq!(
            std::fs::read_to_string(cfg.path().join("activity.jsonl")).unwrap(),
            good
        );
    }

    /// An unparseable legacy `activity.json` is moved aside rather than
    /// overwritten, and the log starts empty, so the backfill repopulates it.
    #[test]
    fn an_unparseable_legacy_activity_log_is_moved_aside_before_the_backfill() {
        let cfg = tempfile::tempdir().unwrap();
        let ws = tempfile::tempdir().unwrap();
        std::fs::write(cfg.path().join("activity.json"), "[{\"kind\":").unwrap();

        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        svc.registry
            .lock()
            .unwrap()
            .register(repo_with_history(ws.path()))
            .unwrap();

        assert_eq!(
            std::fs::read_to_string(cfg.path().join("activity.json.corrupt-0")).unwrap(),
            "[{\"kind\":"
        );
        assert!(backfill(&svc), "an empty log is backfilled");
        assert!(!svc.activity.is_empty());
        assert!(
            cfg.path().join("activity.jsonl").exists(),
            "the backfill is persisted in the new format"
        );
    }

    #[test]
    fn bootstrap_preserves_an_invalid_presentation_file() {
        let cfg = tempfile::tempdir().unwrap();
        let presentation = cfg.path().join("presentation.json");
        let invalid = r#"{"entries": {"flat:/ws": {"displayName": "#;
        std::fs::write(&presentation, invalid).unwrap();

        let svc = AppService::bootstrap(cfg.path().to_path_buf());

        let backup = cfg.path().join("presentation.json.corrupt-0");
        assert_eq!(std::fs::read_to_string(&backup).unwrap(), invalid);
        assert!(svc.presentation.lock().unwrap().is_empty());
        svc.set_workspace_presentation(PathBuf::from("/ws"), None, Some("Renamed".into()), None)
            .unwrap();
        let reloaded = WorkspacePresentationStore::load(presentation).unwrap();
        assert_eq!(
            reloaded.lookup(&PresentationKey::flat("/ws")),
            (Some("Renamed".into()), None)
        );
        assert_eq!(std::fs::read_to_string(&backup).unwrap(), invalid);
    }

    #[test]
    fn bootstrap_refuses_to_save_over_an_unreadable_presentation_file() {
        let cfg = tempfile::tempdir().unwrap();
        let presentation = cfg.path().join("presentation.json");
        std::fs::create_dir(&presentation).unwrap();
        std::fs::write(presentation.join("inside"), "kept").unwrap();
        let read_error = std::fs::read(&presentation).unwrap_err().to_string();

        let svc = AppService::bootstrap(cfg.path().to_path_buf());

        assert!(!cfg.path().join("presentation.json.corrupt-0").exists());
        let err = svc
            .set_workspace_presentation(PathBuf::from("/ws"), None, Some("X".into()), None)
            .unwrap_err();
        // The message, not just `Err`: the old fallback failed here too, with
        // the rename's own error rather than the refusal.
        assert_eq!(
            err,
            format!(
                "{} could not be read at startup ({read_error}); SpecForge will not save over it",
                presentation.display()
            )
        );
        assert!(presentation.is_dir());
        assert_eq!(
            std::fs::read_to_string(presentation.join("inside")).unwrap(),
            "kept"
        );
        assert!(svc.presentation.lock().unwrap().is_empty());
    }

    /// A 40-hex object id that satisfies `is_object_id`, so commit_detail/diff
    /// reach the registration guard instead of short-circuiting on ref shape.
    const OBJ: &str = "0123456789abcdef0123456789abcdef01234567";

    #[tokio::test]
    async fn commit_reads_require_a_registered_repository() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());

        let roots = tempfile::tempdir().unwrap();
        let registered_root = init_openspec_repo(&roots.path().join("registered"));
        let outsider_root = init_openspec_repo(&roots.path().join("outsider"));
        register(&svc, &registered_root);

        let registered_repo = svc.registry.lock().unwrap().repos()[0]
            .as_path()
            .to_path_buf();
        // A real, readable `.git` that is simply not in the registry.
        let outsider_repo = outsider_root.join(".git");

        assert_eq!(
            svc.commit_graph(outsider_repo.clone(), 10)
                .await
                .unwrap_err(),
            "unregistered repository"
        );
        assert_eq!(
            svc.commit_detail(outsider_repo.clone(), OBJ.to_string())
                .await
                .unwrap_err(),
            "unregistered repository"
        );
        assert_eq!(
            svc.commit_diff(
                outsider_repo.clone(),
                OBJ.to_string(),
                "f".to_string(),
                None
            )
            .await
            .unwrap_err(),
            "unregistered repository"
        );
        // An image read is refused before any `git` process runs.
        {
            use openspec_core::git::invocation_log;
            invocation_log::enable();
            let mark = invocation_log::mark();
            assert_eq!(
                svc.commit_file_image(outsider_repo, OBJ.to_string(), "f.png".to_string(), None)
                    .await
                    .unwrap_err(),
                "unregistered repository"
            );
            assert!(invocation_log::recorded_since(mark)
                .iter()
                .all(|invocation| !invocation.anchor.starts_with(&outsider_root)));
        }

        // The registered repository passes the guard: the graph reads normally,
        // and detail/diff are never refused as unregistered.
        assert!(svc.commit_graph(registered_repo.clone(), 10).await.is_ok());
        assert_ne!(
            svc.commit_detail(registered_repo.clone(), OBJ.to_string())
                .await
                .err()
                .as_deref(),
            Some("unregistered repository")
        );
        assert_ne!(
            svc.commit_diff(registered_repo, OBJ.to_string(), "f".to_string(), None)
                .await
                .err()
                .as_deref(),
            Some("unregistered repository")
        );
    }

    /// `commit-graph`: *An image file reads its versions near the view*, and
    /// `diff-view`: *Bytes decide, not the name*.
    #[tokio::test]
    async fn a_commit_image_read_answers_each_side_by_its_bytes() {
        use base64::engine::general_purpose::STANDARD;
        use base64::Engine as _;

        const PNG: &[u8] =
            include_bytes!("../../openspec-core/tests/fixtures/images/three-by-two.png");
        const GIF: &[u8] =
            include_bytes!("../../openspec-core/tests/fixtures/images/three-by-two-87a.gif");
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let roots = tempfile::tempdir().unwrap();
        let root = init_openspec_repo(&roots.path().join("app"));
        register(&svc, &root);
        std::fs::write(root.join("app.png"), PNG).unwrap();
        std::fs::write(root.join("notes.png"), "<html>not found</html>\n").unwrap();
        git(&["add", "-A"], &root);
        git(&["commit", "-m", "add"], &root);
        // A GIF under a `.png` name renders as the GIF it is.
        std::fs::write(root.join("app.png"), GIF).unwrap();
        git(&["commit", "-am", "regenerate"], &root);
        let (repo, ids) = repo_and_commits(&svc, 2);

        let image = |mime: &str, bytes: &[u8]| ImageSide::Image {
            mime: mime.to_string(),
            width: 3,
            height: 2,
            data: STANDARD.encode(bytes),
        };
        assert_eq!(
            svc.commit_file_image(repo.clone(), ids[0].clone(), "app.png".to_string(), None)
                .await,
            Ok(ImageVersions {
                old: image("image/png", PNG),
                new: image("image/gif", GIF),
            })
        );
        assert_eq!(
            svc.commit_file_image(repo, ids[1].clone(), "notes.png".to_string(), None)
                .await,
            Ok(ImageVersions {
                old: ImageSide::Absent,
                new: ImageSide::Refused {
                    reason: openspec_core::ImageRefusal::NotImage
                },
            })
        );
    }

    /// The one registered repository, as the frontend names it, and its
    /// newest `count` commits' ids, newest first.
    fn repo_and_commits(svc: &AppService, count: usize) -> (PathBuf, Vec<String>) {
        let repo = svc.registry.lock().unwrap().repos()[0].clone();
        let ids = commit_log(&repo, count).into_iter().map(|c| c.id).collect();
        (repo.into_path_buf(), ids)
    }

    /// `commit-graph`: *A commit is read in a fixed number of git processes*.
    #[tokio::test]
    async fn a_commit_is_read_in_a_fixed_number_of_git_processes() {
        use openspec_core::git::invocation_log;

        invocation_log::enable();
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let roots = tempfile::tempdir().unwrap();
        let root = init_openspec_repo(&roots.path().join("app"));
        register(&svc, &root);
        std::fs::write(root.join("one.txt"), "one\n").unwrap();
        git(&["add", "-A"], &root);
        git(&["commit", "-m", "one file"], &root);
        for n in 0..200 {
            std::fs::write(root.join(format!("f{n:03}.txt")), format!("{n}\n")).unwrap();
        }
        git(&["add", "-A"], &root);
        git(&["commit", "-m", "two hundred files"], &root);
        let (repo, ids) = repo_and_commits(&svc, 2);

        let mut processes = Vec::new();
        for sha in [&ids[1], &ids[0]] {
            let mark = invocation_log::mark();
            let files = svc.commit_detail(repo.clone(), sha.clone()).await.unwrap();
            assert!(
                files
                    .iter()
                    .all(|file| matches!(file.content, DiffContent::Hunks { .. })),
                "every file arrives with its hunks: {files:?}"
            );
            processes.push((
                files.len(),
                invocation_log::recorded_since(mark)
                    .iter()
                    .filter(|invocation| invocation.anchor.starts_with(&root))
                    .count(),
            ));
        }
        // The parents, the file list and the streamed patch, and none per file.
        assert_eq!(processes, [(1, 3), (200, 3)]);
    }

    /// `commit-graph`: *A commit is read in a fixed number of git processes*,
    /// where the budgets withhold the files after the last eager one, and
    /// *A withheld file loads on request*.
    #[tokio::test]
    async fn a_commit_read_stops_after_its_last_eager_file_and_loads_the_rest_on_request() {
        use openspec_core::git::invocation_log;

        invocation_log::enable();
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let roots = tempfile::tempdir().unwrap();
        let root = init_openspec_repo(&roots.path().join("app"));
        register(&svc, &root);
        std::fs::write(root.join("a.txt"), "small\n").unwrap();
        // Past the line rule's 500, and more patch text than a pipe holds, so
        // `git` is still writing it when the read stops after `a.txt`.
        let long: String = (0..600).map(|n| format!("{n:0199}\n")).collect();
        std::fs::write(root.join("b.txt"), &long).unwrap();
        git(&["add", "-A"], &root);
        git(&["commit", "-m", "small and long"], &root);
        let (repo, ids) = repo_and_commits(&svc, 1);
        let sha = ids[0].clone();

        let files = svc.commit_detail(repo.clone(), sha.clone()).await.unwrap();
        let [small, long] = &files[..] else {
            panic!("two files: {files:?}");
        };
        assert_eq!(small.new_path.as_deref(), Some("a.txt"));
        assert!(
            matches!(small.content, DiffContent::Hunks { .. }),
            "{small:?}"
        );
        // Withheld, and carrying its counts.
        assert_eq!(
            (
                long.new_path.as_deref(),
                long.additions,
                long.deletions,
                &long.content
            ),
            (Some("b.txt"), Some(600), Some(0), &DiffContent::Withheld)
        );

        let loaded = svc
            .commit_diff(repo.clone(), sha.clone(), "b.txt".to_string(), None)
            .await
            .unwrap();
        let DiffContent::Hunks { hunks } = &loaded.content else {
            panic!("a loaded file has its hunks: {loaded:?}");
        };
        assert_eq!(hunks[0].lines.len(), 600);

        // An empty path would match every file as a literal pathspec, so it
        // is refused before any git process runs.
        let mark = invocation_log::mark();
        for (path, old_path) in [("", None), ("b.txt", Some(String::new()))] {
            assert_eq!(
                svc.commit_diff(repo.clone(), sha.clone(), path.to_string(), old_path)
                    .await
                    .unwrap_err(),
                "no such file in commit"
            );
        }
        assert!(invocation_log::recorded_since(mark)
            .iter()
            .all(|invocation| !invocation.anchor.starts_with(&root)));
    }

    /// A file with no changed lines has no hunks to show, so its content is
    /// known from the file list and the patch read never has to reach it: it
    /// stops after the last eager file that has lines, here before a withheld
    /// file with more patch text than a pipe holds and a mode-only change
    /// after it, last in git's order.
    #[tokio::test]
    async fn a_file_with_no_changed_lines_is_known_without_reading_its_patch() {
        use openspec_core::git::invocation_log;

        invocation_log::enable();
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let roots = tempfile::tempdir().unwrap();
        let root = init_openspec_repo(&roots.path().join("app"));
        register(&svc, &root);
        std::fs::write(root.join("z.sh"), "echo\n").unwrap();
        git(&["add", "-A"], &root);
        git(&["commit", "-m", "add z.sh"], &root);
        let long: String = (0..600).map(|n| format!("{n:0199}\n")).collect();
        std::fs::write(root.join("a.txt"), "small\n").unwrap();
        std::fs::write(root.join("b.txt"), &long).unwrap();
        git(&["add", "-A"], &root);
        git(&["update-index", "--chmod=+x", "z.sh"], &root);
        git(&["commit", "-m", "small, long and executable"], &root);
        // Then no eager file has lines: another long file, and z.sh's mode
        // changed back.
        std::fs::write(root.join("c.txt"), &long).unwrap();
        git(&["add", "-A"], &root);
        git(&["update-index", "--chmod=-x", "z.sh"], &root);
        git(&["commit", "-m", "long and no longer executable"], &root);
        let (repo, ids) = repo_and_commits(&svc, 2);
        let processes = |mark: usize| {
            invocation_log::recorded_since(mark)
                .iter()
                .filter(|invocation| invocation.anchor.starts_with(&root))
                .count()
        };
        let no_hunks = DiffContent::Hunks { hunks: Vec::new() };
        let mode = |file: &DiffFile| {
            (
                file.status,
                file.old_mode.clone(),
                file.new_mode.clone(),
                file.content.clone(),
            )
        };

        let mark = invocation_log::mark();
        let files = svc
            .commit_detail(repo.clone(), ids[1].clone())
            .await
            .unwrap();
        let [small, long, executable] = &files[..] else {
            panic!("three files: {files:?}");
        };
        assert!(
            matches!(&small.content, DiffContent::Hunks { hunks } if hunks.len() == 1),
            "{small:?}"
        );
        assert_eq!(
            (long.additions, &long.content),
            (Some(600), &DiffContent::Withheld)
        );
        assert_eq!(
            mode(executable),
            (
                FileStatus::ModeChanged,
                Some("100644".to_string()),
                Some("100755".to_string()),
                no_hunks.clone()
            )
        );
        // The parents, the file list, and the patch read stopped after
        // `a.txt`, its last eager file with lines.
        assert_eq!(processes(mark), 3);

        // With no eager file that has lines, no patch read runs at all.
        let mark = invocation_log::mark();
        let files = svc
            .commit_detail(repo.clone(), ids[0].clone())
            .await
            .unwrap();
        let [long, executable] = &files[..] else {
            panic!("two files: {files:?}");
        };
        assert_eq!(long.content, DiffContent::Withheld);
        assert_eq!(
            mode(executable),
            (
                FileStatus::ModeChanged,
                Some("100755".to_string()),
                Some("100644".to_string()),
                no_hunks
            )
        );
        assert_eq!(processes(mark), 2);
    }

    /// A type change whose counts show no changed lines is still read from
    /// the patch: git writes it as a deletion and a creation, and both have
    /// lines even when a regular file becomes a symlink to its own text.
    #[cfg(unix)]
    #[tokio::test]
    async fn a_type_change_without_changed_lines_is_read_from_the_patch() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let roots = tempfile::tempdir().unwrap();
        let root = init_openspec_repo(&roots.path().join("app"));
        register(&svc, &root);
        std::fs::write(root.join("config"), "target").unwrap();
        git(&["add", "-A"], &root);
        git(&["commit", "-m", "add config"], &root);
        std::fs::remove_file(root.join("config")).unwrap();
        std::os::unix::fs::symlink("target", root.join("config")).unwrap();
        git(&["add", "-A"], &root);
        git(&["commit", "-m", "link config to its own text"], &root);
        let (repo, ids) = repo_and_commits(&svc, 1);

        let files = svc.commit_detail(repo, ids[0].clone()).await.unwrap();
        let [config] = &files[..] else {
            panic!("one file: {files:?}");
        };
        assert_eq!(
            (config.status, config.additions, config.deletions),
            (FileStatus::TypeChanged, Some(0), Some(0))
        );
        let DiffContent::Hunks { hunks } = &config.content else {
            panic!("a type change has its hunks: {config:?}");
        };
        assert_eq!(hunks.len(), 2, "the deletion's and the creation's");
    }

    #[tokio::test]
    async fn artifact_and_archive_reads_require_a_registered_workspace() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());

        let roots = tempfile::tempdir().unwrap();
        let registered = roots.path().join("registered");
        let outsider = roots.path().join("outsider");
        // Both hold a real proposal + archive dir on disk, so only registration —
        // not file absence — decides the outcome.
        for ws in [&registered, &outsider] {
            let change_dir = ws.join("openspec").join("changes").join("add-x");
            std::fs::create_dir_all(ws.join("openspec").join("changes").join("archive")).unwrap();
            std::fs::create_dir_all(&change_dir).unwrap();
            std::fs::write(change_dir.join("proposal.md"), "# X").unwrap();
        }
        register(&svc, &registered);

        // Unregistered workspace: every reader refuses and nothing is read.
        assert_eq!(
            svc.read_artifact(&outsider, "add-x", "proposal", None)
                .await
                .unwrap_err(),
            "unregistered workspace"
        );
        assert_eq!(
            svc.list_archived(&outsider).unwrap_err(),
            "unregistered workspace"
        );
        assert_eq!(
            svc.archived_artifact_status(&outsider, "2025-01-01-x")
                .await
                .unwrap_err(),
            "unregistered workspace"
        );

        // Registered workspace: the readers behave as before.
        assert_eq!(
            svc.read_artifact(&registered, "add-x", "proposal", None)
                .await
                .unwrap()
                .body,
            "# X"
        );
        assert!(svc.list_archived(&registered).is_ok());
        assert!(svc
            .archived_artifact_status(&registered, "2025-01-01-x")
            .await
            .is_ok());

        // Directory-name sanitization holds independently of registration.
        assert_eq!(
            svc.archived_artifact_status(&registered, "../escape")
                .await
                .unwrap_err(),
            "invalid archive directory name"
        );

        // A registry-DISCOVERED worktree is authorized exactly as a
        // user-registered folder is. The union listing depends on this, so it
        // is pinned rather than left as an accident a future tightening of the
        // check could remove: narrowing to user-registered folders would
        // silently empty the union of the worktrees it exists to reach.
        let repo = init_openspec_repo(&roots.path().join("repo"));
        let sibling = roots.path().join("repo-feature");
        git(
            &[
                "worktree",
                "add",
                "-b",
                "feature",
                sibling.to_str().unwrap(),
            ],
            &repo,
        );
        let archive = sibling.join("openspec/changes/archive/2026-09-05-add-thing");
        std::fs::create_dir_all(&archive).unwrap();
        std::fs::write(archive.join("proposal.md"), "# Add thing").unwrap();
        let sibling = openspec_core::canonicalize(&sibling).unwrap();
        // Registering the MAIN worktree is what discovers the sibling.
        register(&svc, &repo);

        assert!(
            !svc.list_workspaces()
                .unwrap()
                .iter()
                .any(|w| w.uri == sibling),
            "precondition: the sibling is discovered, not user-registered, so \
             it is absent from the Settings listing"
        );
        assert_eq!(
            svc.list_archived(&sibling)
                .expect("a discovered worktree's archive is readable")
                .iter()
                .map(|s| s.dir_name.as_str())
                .collect::<Vec<_>>(),
            vec!["2026-09-05-add-thing"]
        );
        assert!(
            svc.archived_artifact_status(&sibling, "2026-09-05-add-thing")
                .await
                .expect("a discovered worktree's archived change is inspectable")
                .proposal
        );
    }

    /// `archive-browser`: *Union listing for an unregistered repository is
    /// refused*.
    #[tokio::test]
    async fn union_listing_for_an_unregistered_repository_is_refused() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());

        let roots = tempfile::tempdir().unwrap();
        let registered = init_openspec_repo(&roots.path().join("registered"));
        let outsider = init_openspec_repo(&roots.path().join("outsider"));
        // A real, readable archive in the outsider, so only registration —
        // not absence — can decide the outcome.
        let archive = outsider.join("openspec/changes/archive/2026-09-05-secret");
        std::fs::create_dir_all(&archive).unwrap();
        std::fs::write(archive.join("proposal.md"), "# Secret").unwrap();
        register(&svc, &registered);

        assert_eq!(
            svc.list_archived_rows(ArchiveScope::Repo {
                repo_id: outsider.join(".git"),
            })
            .await
            .unwrap_err(),
            "unregistered repository"
        );
        // A flat scope naming an unregistered folder is refused too.
        assert_eq!(
            svc.list_archived_rows(ArchiveScope::Flat {
                workspace: outsider.clone(),
            })
            .await
            .unwrap_err(),
            "unregistered workspace"
        );

        let repo_id = svc.registry.lock().unwrap().repos()[0]
            .as_path()
            .to_path_buf();
        assert!(svc
            .list_archived_rows(ArchiveScope::Repo { repo_id })
            .await
            .is_ok());
    }

    /// `archive-browser`: *Union Archive Listing Across a Repository's
    /// Worktrees* — the pooling itself, over a mix of a user-registered and a
    /// registry-discovered worktree.
    #[tokio::test]
    async fn union_pools_archived_changes_across_a_repositorys_worktrees() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());

        let roots = tempfile::tempdir().unwrap();
        let main = init_openspec_repo(&roots.path().join("main"));
        let feature = roots.path().join("feature");
        git(
            &[
                "worktree",
                "add",
                "-b",
                "feature",
                feature.to_str().unwrap(),
            ],
            &main,
        );
        let feature = openspec_core::canonicalize(&feature).unwrap();

        let write_archive = |root: &Path, dir: &str, title: &str| {
            let d = root.join("openspec/changes/archive").join(dir);
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join("proposal.md"), format!("# {title}")).unwrap();
        };
        // `shared` exists in both worktrees under DIFFERENT dates; `only-here`
        // exists solely in the discovered worktree — the case the whole change
        // is for.
        write_archive(&main, "2026-06-04-shared", "Shared");
        write_archive(&feature, "2026-06-05-shared", "Shared");
        write_archive(&feature, "2026-06-06-only-here", "Only here");
        register(&svc, &main);

        let repo_id = svc.registry.lock().unwrap().repos()[0]
            .as_path()
            .to_path_buf();
        let rows = svc
            .list_archived_rows(ArchiveScope::Repo { repo_id })
            .await
            .unwrap();

        assert_eq!(
            rows.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(),
            vec!["only-here", "shared"],
            "one row per logical change, newest first: {rows:?}"
        );
        // The change that lives only in the auto-discovered worktree is
        // reachable, addressed by that worktree and its own directory name.
        assert_eq!(rows[0].copies.len(), 1);
        assert_eq!(rows[0].copies[0].worktree_path, feature);
        assert_eq!(rows[0].copies[0].archive_dir, "2026-06-06-only-here");
        // The two dates collapse into one row dated by the newer.
        assert_eq!(rows[1].date.as_deref(), Some("2026-06-05"));
        assert_eq!(
            rows[1]
                .copies
                .iter()
                .map(|c| (c.worktree_path.clone(), c.archive_dir.as_str()))
                .collect::<Vec<_>>(),
            vec![
                (feature.clone(), "2026-06-05-shared"),
                (main.clone(), "2026-06-04-shared"),
            ]
        );
    }

    /// One unreadable worktree contributes nothing; it never takes the whole
    /// repository's union down with it. The aggregation path already takes this
    /// stance (`list_archived_stubs(...).unwrap_or_default()`), and the union
    /// pools MANY worktrees where the old per-workspace listing read exactly the
    /// one the user had selected — so propagating the first error would let a
    /// single sick worktree blank every other worktree's archive.
    #[tokio::test]
    async fn one_unreadable_worktree_does_not_blank_the_repositorys_union() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());

        let roots = tempfile::tempdir().unwrap();
        let main = init_openspec_repo(&roots.path().join("main"));
        let broken = roots.path().join("broken");
        git(
            &["worktree", "add", "-b", "broken", broken.to_str().unwrap()],
            &main,
        );
        let broken = openspec_core::canonicalize(&broken).unwrap();

        let d = main.join("openspec/changes/archive/2026-06-04-healthy");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("proposal.md"), "# Healthy").unwrap();

        // A regular FILE where the archive directory belongs: reading it yields
        // `ENOTDIR`, which `list_archived_changes` does not fold to an empty
        // listing the way it folds `NotFound`. Deterministic and portable —
        // unlike a permissions trick, which a privileged test runner ignores.
        let changes = broken.join("openspec/changes");
        std::fs::create_dir_all(&changes).unwrap();
        std::fs::write(changes.join("archive"), "not a directory").unwrap();

        register(&svc, &main);
        let repo_id = svc.registry.lock().unwrap().repos()[0]
            .as_path()
            .to_path_buf();
        let rows = svc
            .list_archived_rows(ArchiveScope::Repo { repo_id })
            .await
            .expect("a sick worktree must not fail the whole union");

        assert_eq!(
            rows.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(),
            vec!["healthy"],
            "the healthy worktree's archive still lists: {rows:?}"
        );
    }

    /// `archive-browser`: *On-Demand, Off-Hot-Path Loading*. The union's
    /// distinguishing work is reading each archived change's `proposal.md`
    /// heading. The watcher's aggregation must do none of it — so the same
    /// fixture yields titled rows through the on-demand union and untitled
    /// stubs through the aggregated snapshot.
    #[tokio::test]
    async fn watcher_aggregation_does_not_do_the_unions_work() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());

        let roots = tempfile::tempdir().unwrap();
        let main = init_openspec_repo(&roots.path().join("main"));
        let archived = main.join("openspec/changes/archive/2026-06-04-add-thing");
        std::fs::create_dir_all(archived.join("specs/payments")).unwrap();
        std::fs::write(archived.join("proposal.md"), "# Add thing").unwrap();
        std::fs::write(archived.join("tasks.md"), "- [x] 1.1 done\n").unwrap();
        std::fs::write(archived.join("specs/payments/spec.md"), "## ADDED\n").unwrap();

        svc.add_workspace(main.clone()).await.unwrap();
        svc.watcher.aggregate_and_emit();

        // Aggregation saw the directory (it must, to tell archived from
        // deleted) but parsed nothing inside it.
        let views = svc.watcher.workspace_views();
        let WorkspaceView::Repo(repo) = &views[0] else {
            panic!("expected a repo row")
        };
        let stub = &repo.archived[0].instances[0].change;
        assert_eq!(stub.change_id, "2026-06-04-add-thing");
        assert_eq!(stub.title, None, "no archived proposal.md was read");
        assert_eq!(stub.total_tasks, 0, "no archived tasks.md was read");
        assert!(
            stub.artifacts.specs.is_empty(),
            "no archived specs/ was walked"
        );

        // The on-demand union does read the heading — which is what makes the
        // assertions above evidence of an exclusion rather than of an empty
        // fixture.
        let repo_id = svc.registry.lock().unwrap().repos()[0]
            .as_path()
            .to_path_buf();
        let rows = svc
            .list_archived_rows(ArchiveScope::Repo { repo_id })
            .await
            .unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].title.as_deref(), Some("Add thing"));
    }

    /// Stamp a file's modification time at an exact unix second.
    ///
    /// The alternative — write, sleep, write again, assert the second is newer
    /// — makes the assertion depend on how fast the machine runs and on the
    /// filesystem's timestamp granularity, and the usual repair is to widen the
    /// sleep. That is the pattern `watcher.rs`'s `recompute_gate` exists to
    /// avoid. Setting the value outright removes the timing question rather
    /// than tuning it, and lets the tests below assert exact equality.
    fn stamp(path: &Path, unix_secs: u64) {
        let at = std::time::UNIX_EPOCH + std::time::Duration::from_secs(unix_secs);
        std::fs::File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(at)
            .unwrap();
    }

    /// A registered workspace holding one change with a stamped `proposal.md`
    /// and `tasks.md`, returning the service and the workspace root.
    fn workspace_with_stamped_artifacts(
        cfg: &Path,
        root: &Path,
        proposal_at: u64,
        tasks_at: u64,
    ) -> AppService {
        let svc = AppService::bootstrap(cfg.to_path_buf());
        let change_dir = root.join("openspec").join("changes").join("add-x");
        std::fs::create_dir_all(&change_dir).unwrap();
        std::fs::write(change_dir.join("proposal.md"), "# X").unwrap();
        std::fs::write(change_dir.join("tasks.md"), "- [ ] t").unwrap();
        stamp(&change_dir.join("proposal.md"), proposal_at);
        stamp(&change_dir.join("tasks.md"), tasks_at);
        register(&svc, root);
        svc
    }

    #[tokio::test]
    async fn read_artifact_reports_the_artifacts_own_modification_time() {
        // The two artifacts are stamped far apart on purpose. `tasks.md` is the
        // newer, so a read that reported the *directory's* newest mtime — which
        // is what `ChangeInstance::modified_at` carries, and what it would have
        // cost nothing to reuse — would answer TASKS_AT for the proposal and
        // fail here. That substitution is the defect this test exists to catch.
        const PROPOSAL_AT: u64 = 1_700_000_000;
        const TASKS_AT: u64 = 1_800_000_000;

        let cfg = tempfile::tempdir().unwrap();
        let roots = tempfile::tempdir().unwrap();
        let ws = roots.path().join("ws");
        let svc = workspace_with_stamped_artifacts(cfg.path(), &ws, PROPOSAL_AT, TASKS_AT);

        let read = svc
            .read_artifact(&ws, "add-x", "proposal", None)
            .await
            .unwrap();
        assert_eq!(read.body, "# X");
        assert_eq!(
            read.modified_at,
            Some(PROPOSAL_AT),
            "the proposal must report its own stamp, in whole seconds"
        );

        // The sibling carries its own. The pair together pins the value as
        // per-artifact rather than per-change directory.
        assert_eq!(
            svc.read_artifact(&ws, "add-x", "tasks", None)
                .await
                .unwrap()
                .modified_at,
            Some(TASKS_AT)
        );
    }

    #[tokio::test]
    async fn rewriting_an_artifact_reports_a_strictly_newer_modification_time() {
        const FIRST_AT: u64 = 1_700_000_000;
        const SECOND_AT: u64 = FIRST_AT + 60;

        let cfg = tempfile::tempdir().unwrap();
        let roots = tempfile::tempdir().unwrap();
        let ws = roots.path().join("ws");
        let svc = workspace_with_stamped_artifacts(cfg.path(), &ws, FIRST_AT, FIRST_AT);
        let proposal = ws
            .join("openspec")
            .join("changes")
            .join("add-x")
            .join("proposal.md");

        let before = svc
            .read_artifact(&ws, "add-x", "proposal", None)
            .await
            .unwrap();
        assert_eq!(before.modified_at, Some(FIRST_AT));

        // Rewritten with IDENTICAL bytes. The body compares equal across the
        // two reads while the time moves — the exact pairing the detail pane's
        // equality guard has to distinguish, so the service must report the two
        // independently rather than folding the time into "did the body change".
        std::fs::write(&proposal, "# X").unwrap();
        stamp(&proposal, SECOND_AT);

        let after = svc
            .read_artifact(&ws, "add-x", "proposal", None)
            .await
            .unwrap();
        assert_eq!(after.body, before.body, "bytes are deliberately unchanged");
        assert_eq!(after.modified_at, Some(SECOND_AT));
        assert!(
            after.modified_at > before.modified_at,
            "a rewrite must report a strictly newer time: {:?} then {:?}",
            before.modified_at,
            after.modified_at
        );
    }

    #[tokio::test]
    async fn artifact_reads_refuse_before_touching_metadata() {
        // The guards run first: an unregistered workspace and a traversal escape
        // are both refused, and neither refusal leaks a modification time for a
        // file the caller was never allowed to reach.
        const AT: u64 = 1_700_000_000;

        let cfg = tempfile::tempdir().unwrap();
        let roots = tempfile::tempdir().unwrap();
        let registered = roots.path().join("registered");
        let outsider = roots.path().join("outsider");
        let svc = workspace_with_stamped_artifacts(cfg.path(), &registered, AT, AT);
        // The outsider holds a real, stamped artifact too, so only registration
        // — not file absence — decides the outcome.
        let outsider_change = outsider.join("openspec").join("changes").join("add-x");
        std::fs::create_dir_all(&outsider_change).unwrap();
        std::fs::write(outsider_change.join("proposal.md"), "# X").unwrap();
        stamp(&outsider_change.join("proposal.md"), AT);

        assert_eq!(
            svc.read_artifact(&outsider, "add-x", "proposal", None)
                .await
                .unwrap_err(),
            "unregistered workspace"
        );

        // A real, stamped `spec.md` outside `openspec/changes/`, reached through
        // a `specs/` directory that also exists — so the guard is what refuses
        // the crafted capability, not a missing path component along the way.
        std::fs::create_dir_all(
            registered
                .join("openspec")
                .join("changes")
                .join("add-x")
                .join("specs"),
        )
        .unwrap();
        std::fs::create_dir_all(registered.join("secret")).unwrap();
        std::fs::write(registered.join("secret").join("spec.md"), "top secret").unwrap();
        stamp(&registered.join("secret").join("spec.md"), AT);

        let escape = svc
            .read_artifact(&registered, "add-x", "spec", Some("../../../../secret"))
            .await
            .unwrap_err();
        assert!(
            escape.contains("escapes"),
            "expected escape rejection, got: {escape}"
        );
    }

    #[tokio::test]
    async fn membership_is_not_spelling_sensitive() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());

        let roots = tempfile::tempdir().unwrap();
        let root = init_openspec_repo(&roots.path().join("repo"));
        let change_dir = root.join("openspec").join("changes").join("add-x");
        std::fs::create_dir_all(&change_dir).unwrap();
        std::fs::write(change_dir.join("proposal.md"), "# X").unwrap();
        register(&svc, &root);

        // Repo membership: a `..` round-trip spelling of the registered git dir
        // is recognized as the same repository and read normally.
        let repo = svc.registry.lock().unwrap().repos()[0]
            .as_path()
            .to_path_buf();
        let equivalent_repo = repo.join("objects").join("..");
        assert!(
            svc.commit_graph(equivalent_repo, 10).await.is_ok(),
            "an equivalent spelling of a registered repo must be accepted"
        );

        // Workspace membership: `openspec/..` round-trips back to the registered
        // folder and is accepted.
        let equivalent_ws = root.join("openspec").join("..");
        assert_eq!(
            svc.read_artifact(&equivalent_ws, "add-x", "proposal", None)
                .await
                .unwrap()
                .body,
            "# X"
        );
    }

    #[tokio::test]
    async fn file_browser_reads_require_a_registered_root() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());

        let roots = tempfile::tempdir().unwrap();
        let registered = roots.path().join("registered");
        // A plain (non-git) outsider and a git outsider, so neither backend of
        // the enumeration can be reached by naming an unregistered path.
        let outsider = roots.path().join("outsider");
        let outsider_repo_root = init_openspec_repo(&roots.path().join("outsider-repo"));
        for ws in [&registered, &outsider, &outsider_repo_root] {
            std::fs::create_dir_all(ws.join("openspec").join("changes")).unwrap();
            std::fs::write(ws.join("secret.md"), "# secret").unwrap();
        }
        register(&svc, &registered);

        // Unregistered roots: neither enumeration nor read is served, even
        // though a real `.md` file sits at each one.
        for bad in [&outsider, &outsider_repo_root] {
            assert_eq!(
                svc.list_markdown_files(bad.clone()).await.unwrap_err(),
                "unregistered workspace",
                "listing must refuse {bad:?}"
            );
            assert_eq!(
                svc.read_workspace_file(bad.clone(), "secret.md".to_string())
                    .await
                    .unwrap_err(),
                "unregistered workspace",
                "read must refuse {bad:?}"
            );
        }

        // The registered flat workspace is served normally.
        assert_eq!(
            svc.list_markdown_files(registered.clone()).await.unwrap(),
            vec!["secret.md".to_string()]
        );
        assert_eq!(
            svc.read_workspace_file(registered.clone(), "secret.md".to_string())
                .await
                .unwrap(),
            "# secret"
        );

        // The path guard still bounds reads *within* an authorized root.
        assert_eq!(
            svc.read_workspace_file(registered.clone(), "../outsider/secret.md".to_string())
                .await
                .unwrap_err(),
            "path must not contain `..`"
        );
    }

    #[tokio::test]
    async fn file_browser_accepts_a_repo_root_registered_only_by_worktree() {
        // A Repo group browses its main worktree, which need not itself be
        // registered — registering only a linked worktree must still authorize
        // the repository's main worktree as a browse root.
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());

        let roots = tempfile::tempdir().unwrap();
        let main = init_openspec_repo(&roots.path().join("main"));
        std::fs::write(main.join("notes.md"), "# notes").unwrap();
        let linked = roots.path().join("linked");
        git(
            &["worktree", "add", linked.to_str().unwrap(), "-b", "side"],
            &main,
        );
        std::fs::create_dir_all(linked.join("openspec").join("changes")).unwrap();
        register(&svc, &linked);

        assert_eq!(
            svc.list_markdown_files(main.clone()).await.unwrap(),
            vec!["notes.md".to_string()]
        );
        assert_eq!(
            svc.read_workspace_file(main, "notes.md".to_string())
                .await
                .unwrap(),
            "# notes"
        );
    }

    /// The monorepo case (`workspace-file-browser`: *Browsing Is Confined to
    /// Registered Workspaces*): a repository registered only below its roots
    /// leaves its main worktree untracked, so every file-browser command on
    /// that worktree authorizes through the repository fallback, which now
    /// runs on the blocking pool — list, read, watch and unwatch alike.
    #[tokio::test]
    async fn every_file_browser_command_authorizes_a_monorepo_root_through_its_repository() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());

        let roots = tempfile::tempdir().unwrap();
        let main = roots.path().join("mono");
        std::fs::create_dir_all(&main).unwrap();
        git(&["init", "-b", "main"], &main);
        git(&["config", "user.email", "t@t"], &main);
        git(&["config", "user.name", "t"], &main);
        git(&["commit", "--allow-empty", "-m", "init"], &main);
        let main = main.canonicalize().unwrap();
        let package = main.join("packages").join("specs");
        std::fs::create_dir_all(package.join("openspec").join("changes")).unwrap();
        std::fs::write(main.join("notes.md"), "# notes").unwrap();
        register(&svc, &package);
        assert!(
            svc.registry.lock().unwrap().entry(&main).is_none(),
            "the main worktree is not tracked"
        );

        assert_eq!(
            svc.list_markdown_files(main.clone()).await.unwrap(),
            vec!["notes.md".to_string()]
        );
        assert_eq!(
            svc.read_workspace_file(main.clone(), "notes.md".to_string())
                .await
                .unwrap(),
            "# notes"
        );
        svc.watch_document("w", main.clone(), "notes.md".to_string())
            .await
            .unwrap();
        assert_eq!(svc.documents.watched_dir_count(), 1);
        svc.unwatch_document("w", main.clone(), "notes.md".to_string())
            .await;
        assert_eq!(svc.documents.watched_dir_count(), 0);

        // An unregistered root is still refused, with the same message, and
        // nothing is watched.
        let outsider = roots.path().join("outsider");
        std::fs::create_dir_all(&outsider).unwrap();
        std::fs::write(outsider.join("a.md"), "# a").unwrap();
        assert_eq!(
            svc.list_markdown_files(outsider.clone()).await.unwrap_err(),
            "unregistered workspace"
        );
        assert_eq!(
            svc.read_workspace_file(outsider.clone(), "a.md".to_string())
                .await
                .unwrap_err(),
            "unregistered workspace"
        );
        assert_eq!(
            svc.watch_document("w", outsider, "a.md".to_string())
                .await
                .unwrap_err(),
            "unregistered workspace"
        );
        assert_eq!(svc.documents.watched_dir_count(), 0);
    }

    // --- authorization fast path (workspace-registry: *Workspace Commands
    // Run Off the UI Thread*) ---------------------------------------------

    #[tokio::test]
    async fn a_stored_canonical_entry_is_authorized_as_stored() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let roots = tempfile::tempdir().unwrap();
        let first = init_openspec_repo(&roots.path().join("first"));
        let second = init_openspec_repo(&roots.path().join("second"));
        register(&svc, &first);
        register(&svc, &second);

        // A spelling that canonicalizes to the second entry finds it, and
        // not merely some entry.
        let spelled = second.join("openspec").join("..");
        assert_eq!(
            svc.ensure_registered_workspace(&spelled),
            Ok(second.clone())
        );
        let repo = svc
            .registry
            .lock()
            .unwrap()
            .entry(&second)
            .unwrap()
            .repo_id
            .clone()
            .unwrap();
        assert_eq!(
            svc.ensure_registered_repo(&repo.as_path().join("objects").join("..")),
            Ok(repo)
        );
        assert_eq!(
            svc.ensure_registered_workspace(roots.path()),
            Err("unregistered workspace".to_string())
        );
        assert_eq!(
            svc.ensure_registered_repo(roots.path()),
            Err("unregistered repository".to_string())
        );
    }

    /// An entry loaded while its folder was missing is stored under the
    /// spelling the file gave it, which need not be canonical. Once the folder
    /// exists, the as-stored lookup misses and the re-resolving scan accepts
    /// it, as before.
    #[cfg(unix)]
    #[tokio::test]
    async fn an_entry_stored_under_a_non_canonical_spelling_is_still_authorized() {
        let cfg = tempfile::tempdir().unwrap();
        let roots = tempfile::tempdir().unwrap();
        let real = roots.path().join("real");
        std::fs::create_dir_all(&real).unwrap();
        let link = roots.path().join("link");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        let stored = link.join("ws");
        std::fs::write(
            cfg.path().join("workspaces.json"),
            serde_json::json!({ "workspaces": [{ "uri": stored, "name": "ws" }] }).to_string(),
        )
        .unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        assert!(svc.registry.lock().unwrap().entry(&stored).is_some());

        std::fs::create_dir_all(real.join("ws").join("openspec").join("changes")).unwrap();
        std::fs::write(real.join("ws").join("a.md"), "# a").unwrap();
        let canonical = real.join("ws").canonicalize().unwrap();
        assert_ne!(canonical, stored, "the stored spelling is not canonical");
        assert_eq!(
            svc.ensure_registered_workspace(&canonical),
            Ok(stored.clone())
        );
        assert_eq!(
            svc.read_workspace_file(canonical, "a.md".to_string())
                .await
                .unwrap(),
            "# a"
        );
    }

    // --- identity (developer-identity: *Bounded Candidate Identity
    // Detection*) ------------------------------------------------------------

    fn set_email(root: &Path, email: &str) {
        git(&["config", "user.email", email], root);
    }

    #[tokio::test]
    async fn identity_candidates_match_the_full_sweep_and_survive_a_missing_first_worktree() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let roots = tempfile::tempdir().unwrap();
        let main = init_openspec_repo(&roots.path().join("main"));
        set_email(&main, "repo@example.com");
        let linked = roots.path().join("linked");
        git(
            &["worktree", "add", linked.to_str().unwrap(), "-b", "side"],
            &main,
        );
        let flat = roots.path().join("flat");
        std::fs::create_dir_all(flat.join("openspec").join("changes")).unwrap();
        // Registered through the linked worktree, so it comes first and the
        // main worktree is discovered after it.
        register(&svc, &linked);
        register(&svc, &flat);
        let folders: Vec<PathBuf> = svc
            .registry
            .lock()
            .unwrap()
            .folders()
            .into_iter()
            .map(|f| f.uri)
            .collect();
        assert_eq!(folders.len(), 3);

        let swept = detect_candidate_identities(&folders);
        let info = svc.identity_info().await.unwrap();
        assert_eq!(
            info.candidates, swept,
            "the same candidates as the per-folder sweep"
        );
        assert_eq!(
            info.candidates[0].email.as_deref(),
            Some("repo@example.com")
        );

        // The first worktree vanishing does not hide its repository's
        // identity while a sibling still exists.
        std::fs::remove_dir_all(&linked).unwrap();
        let info = svc.identity_info().await.unwrap();
        assert_eq!(
            info.candidates.first().and_then(|a| a.email.as_deref()),
            Some("repo@example.com")
        );
    }

    #[test]
    fn identity_config_is_the_saved_configuration() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let saved = IdentityConfig {
            display_name: Some("Ada".to_string()),
            aliases: vec![Author::new(
                Some("Ada L".to_string()),
                Some("ada@example.com".to_string()),
            )],
        };
        svc.settings.set_identity(saved.clone()).unwrap();
        assert_eq!(svc.identity_config(), saved);
    }

    #[test]
    fn the_first_run_seed_is_the_first_registered_repositorys_identity() {
        let cfg = tempfile::tempdir().unwrap();
        let roots = tempfile::tempdir().unwrap();
        let first = init_openspec_repo(&roots.path().join("first"));
        set_email(&first, "first@example.com");
        let second = init_openspec_repo(&roots.path().join("second"));
        set_email(&second, "second@example.com");
        {
            let svc = AppService::bootstrap(cfg.path().to_path_buf());
            register(&svc, &first);
            register(&svc, &second);
        }
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let seeded = svc.identity_config();
        assert_eq!(seeded.aliases.len(), 1);
        assert_eq!(
            seeded.aliases[0].email.as_deref(),
            Some("first@example.com")
        );
        assert_eq!(seeded.display_name.as_deref(), Some("t"));
    }

    // --- the repository-scoped union (workspace-file-browser) ------------

    /// The repository's `repo_id` as the registry keys it, for a service with
    /// exactly one registered repository.
    fn sole_repo_id(svc: &AppService) -> PathBuf {
        svc.registry.lock().unwrap().repos()[0]
            .as_path()
            .to_path_buf()
    }

    /// `workspace-file-browser`: *Union Markdown Listing Across a Repository's
    /// Worktrees* — the pooling itself, over a user-registered worktree and a
    /// registry-discovered one, including the divergence marker.
    #[tokio::test]
    async fn union_pools_markdown_across_a_repositorys_worktrees() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());

        let roots = tempfile::tempdir().unwrap();
        let main = init_openspec_repo(&roots.path().join("main"));
        let feature = roots.path().join("feature");
        git(
            &[
                "worktree",
                "add",
                "-b",
                "feature",
                feature.to_str().unwrap(),
            ],
            &main,
        );
        let feature = openspec_core::canonicalize(&feature).unwrap();
        // `openspec/changes` is untracked in the fixture, so `git worktree add`
        // does not carry it across: the sibling holds no `openspec/` at all.
        // It is tracked anyway, because the repository is registered at a
        // worktree root, and its files join the union like any other's.

        // `shared.md` is in both worktrees with DIFFERENT bytes of the same
        // length — the divergence a size-only comparison would miss.
        // `agreed.md` is in both, identical. The `only-*` files are each in one
        // worktree, which is the case the union exists for.
        std::fs::write(main.join("shared.md"), "# cat").unwrap();
        std::fs::write(feature.join("shared.md"), "# bat").unwrap();
        std::fs::write(main.join("agreed.md"), "# same").unwrap();
        std::fs::write(feature.join("agreed.md"), "# same").unwrap();
        std::fs::write(main.join("only-main.md"), "# main").unwrap();
        std::fs::write(feature.join("only-feature.md"), "# feature").unwrap();
        // Registering the MAIN worktree is what discovers the sibling.
        register(&svc, &main);

        let rows = svc
            .list_workspace_file_rows(FileScope::Repo {
                repo_id: sole_repo_id(&svc),
            })
            .await
            .unwrap();

        assert_eq!(
            rows.iter().map(|r| r.path.as_str()).collect::<Vec<_>>(),
            vec!["agreed.md", "only-feature.md", "only-main.md", "shared.md"],
            "one row per root-relative path, path-ascending: {rows:?}"
        );
        // Copies are worktree-path ascending. Both worktrees share a parent
        // directory, so `feature` precedes `main` by construction.
        let both = vec![feature.clone(), main.clone()];
        let copies = |i: usize| {
            rows[i]
                .copies
                .iter()
                .map(|c| c.worktree_path.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(copies(0), both, "agreed.md records both copies");
        assert_eq!(copies(3), both, "shared.md records both copies");
        // The file that lives only in the auto-discovered worktree is
        // reachable, addressed by that worktree plus the row's path.
        assert_eq!(copies(1), vec![feature.clone()]);
        assert_eq!(copies(2), vec![main.clone()]);

        assert_eq!(
            rows.iter()
                .map(|r| (r.path.as_str(), r.differs))
                .collect::<Vec<_>>(),
            vec![
                ("agreed.md", false),
                ("only-feature.md", false),
                ("only-main.md", false),
                ("shared.md", true),
            ],
            "only the row whose copies actually differ is marked"
        );
    }

    /// `workspace-file-browser`: *An unregistered repository is refused* — the
    /// scope check happens before any worktree is touched, so a real, readable
    /// repository full of markdown is enumerated only when it is registered.
    #[tokio::test]
    async fn file_union_listing_for_an_unregistered_repository_is_refused() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());

        let roots = tempfile::tempdir().unwrap();
        let registered = init_openspec_repo(&roots.path().join("registered"));
        let outsider = init_openspec_repo(&roots.path().join("outsider"));
        std::fs::write(registered.join("mine.md"), "# mine").unwrap();
        std::fs::write(outsider.join("secret.md"), "# secret").unwrap();
        register(&svc, &registered);

        assert_eq!(
            svc.list_workspace_file_rows(FileScope::Repo {
                repo_id: outsider.join(".git"),
            })
            .await
            .unwrap_err(),
            "unregistered repository"
        );
        // A flat scope naming an unregistered folder is refused too.
        assert_eq!(
            svc.list_workspace_file_rows(FileScope::Flat {
                workspace: outsider.clone(),
            })
            .await
            .unwrap_err(),
            "unregistered workspace"
        );

        let rows = svc
            .list_workspace_file_rows(FileScope::Repo {
                repo_id: sole_repo_id(&svc),
            })
            .await
            .expect("the registered repository lists normally");
        assert_eq!(
            rows.iter().map(|r| r.path.as_str()).collect::<Vec<_>>(),
            vec!["mine.md"],
            "and the refusal enumerated nothing of the outsider's: {rows:?}"
        );
    }

    /// `workspace-file-browser`: *One unreadable worktree does not blank the
    /// listing*. The single-root listing propagates a git failure as an error
    /// because the caller asked for exactly that root; the union pools MANY
    /// worktrees, so propagating the first failure would let one sick worktree
    /// blank every other worktree's files.
    #[tokio::test]
    async fn one_unreadable_worktree_does_not_blank_the_repositorys_file_union() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());

        let roots = tempfile::tempdir().unwrap();
        let main = init_openspec_repo(&roots.path().join("main"));
        std::fs::write(main.join("healthy.md"), "# healthy").unwrap();
        let broken = roots.path().join("broken");
        git(
            &["worktree", "add", "-b", "broken", broken.to_str().unwrap()],
            &main,
        );
        let broken = openspec_core::canonicalize(&broken).unwrap();
        std::fs::create_dir_all(broken.join("openspec").join("changes")).unwrap();
        register(&svc, &main);

        // A regular FILE where the worktree directory belongs: every path under
        // it yields `ENOTDIR`. Deterministic and portable — unlike a
        // permissions trick, which a privileged test runner ignores.
        std::fs::remove_dir_all(&broken).unwrap();
        std::fs::write(&broken, "not a directory").unwrap();

        let rows = svc
            .list_workspace_file_rows(FileScope::Repo {
                repo_id: sole_repo_id(&svc),
            })
            .await
            .expect("a sick worktree must not fail the whole union");

        assert_eq!(
            rows.iter().map(|r| r.path.as_str()).collect::<Vec<_>>(),
            vec!["healthy.md"],
            "the healthy worktree's files still list: {rows:?}"
        );
        assert_eq!(
            rows[0]
                .copies
                .iter()
                .map(|c| c.worktree_path.clone())
                .collect::<Vec<_>>(),
            vec![main.clone()]
        );
    }

    /// `workspace-file-browser`: *A registry-discovered worktree is an
    /// acceptable browse root*. The union hands the frontend a worktree the
    /// user never registered and expects the per-copy read to be served from
    /// it, so this pins both halves — a future tightening of `ensure_browse_root`
    /// to user-registered folders would empty the union's whole point.
    #[tokio::test]
    async fn a_discovered_worktree_is_browsable_and_readable() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());

        let roots = tempfile::tempdir().unwrap();
        let main = init_openspec_repo(&roots.path().join("main"));
        let sibling = roots.path().join("sibling");
        git(
            &["worktree", "add", "-b", "side", sibling.to_str().unwrap()],
            &main,
        );
        let sibling = openspec_core::canonicalize(&sibling).unwrap();
        std::fs::create_dir_all(sibling.join("openspec").join("changes")).unwrap();
        std::fs::write(sibling.join("draft.md"), "# draft").unwrap();
        // Registering the MAIN worktree is what discovers the sibling.
        register(&svc, &main);

        assert!(
            !svc.list_workspaces()
                .unwrap()
                .iter()
                .any(|w| w.uri == sibling),
            "precondition: the sibling is discovered, not user-registered, so \
             it is absent from the Settings listing"
        );
        assert_eq!(
            svc.list_markdown_files(sibling.clone())
                .await
                .expect("a discovered worktree is an acceptable browse root"),
            vec!["draft.md".to_string()]
        );
        assert_eq!(
            svc.read_workspace_file(sibling, "draft.md".to_string())
                .await
                .expect("and its files are readable through the same guard"),
            "# draft"
        );
    }

    /// The union's work — enumerating a whole worktree's markdown and reading
    /// bytes to compare copies — must never happen on the watcher's
    /// aggregation path. The same fixture therefore yields the file through the
    /// on-demand union and nothing at all through the aggregated snapshot,
    /// which is what makes the absence evidence of an exclusion rather than of
    /// an empty fixture.
    #[tokio::test]
    async fn watcher_aggregation_does_not_do_the_file_unions_work() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());

        let roots = tempfile::tempdir().unwrap();
        let main = init_openspec_repo(&roots.path().join("main"));
        std::fs::create_dir_all(main.join("docs")).unwrap();
        std::fs::write(main.join("docs/uniquely-named-guide.md"), "# Guide").unwrap();

        svc.add_workspace(main.clone()).await.unwrap();
        svc.watcher.aggregate_and_emit();

        let views = serde_json::to_string(&svc.watcher.workspace_views()).unwrap();
        assert!(
            !views.contains("uniquely-named-guide.md"),
            "aggregation must not enumerate workspace markdown: {views}"
        );

        let rows = svc
            .list_workspace_file_rows(FileScope::Repo {
                repo_id: sole_repo_id(&svc),
            })
            .await
            .unwrap();
        assert_eq!(
            rows.iter().map(|r| r.path.as_str()).collect::<Vec<_>>(),
            vec!["docs/uniquely-named-guide.md"],
            "the on-demand union does list it: {rows:?}"
        );
    }

    // --- document watch (document-watch) ---------------------------------

    /// Every refusal must happen *before* a watch exists — asserting only that
    /// an error came back would pass even if the watch had already been armed.
    #[tokio::test]
    async fn document_watch_refusals_arm_no_watch() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());

        let roots = tempfile::tempdir().unwrap();
        let registered = roots.path().join("registered");
        let outsider = roots.path().join("outsider");
        for ws in [&registered, &outsider] {
            std::fs::create_dir_all(ws.join("openspec").join("changes")).unwrap();
            std::fs::write(ws.join("secret.md"), "# secret").unwrap();
            std::fs::write(ws.join("notes.txt"), "plain").unwrap();
        }
        register(&svc, &registered);

        let cases: Vec<(PathBuf, &str, &str)> = vec![
            (outsider.clone(), "secret.md", "unregistered workspace"),
            (
                registered.clone(),
                "../outsider/secret.md",
                "path must not contain `..`",
            ),
            (
                registered.clone(),
                "notes.txt",
                "only .md files can be read",
            ),
        ];
        for (root, rel, expected) in cases {
            let err = svc
                .watch_document("w", root.clone(), rel.to_string())
                .await
                .unwrap_err();
            assert_eq!(err, expected, "watching {rel:?} under {root:?}");
            assert_eq!(
                svc.documents.watched_dir_count(),
                0,
                "a refused registration must arm no filesystem watch"
            );
        }
    }

    /// A symlink that leaves the workspace is refused for a watch exactly as it
    /// is for a read — the containment check resolves what exists on disk.
    #[cfg(unix)]
    #[tokio::test]
    async fn document_watch_refuses_a_symlink_escape() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());

        let roots = tempfile::tempdir().unwrap();
        let registered = roots.path().join("registered");
        std::fs::create_dir_all(registered.join("openspec").join("changes")).unwrap();
        let outside = roots.path().join("outside.md");
        std::fs::write(&outside, "# outside").unwrap();
        std::os::unix::fs::symlink(&outside, registered.join("link.md")).unwrap();
        register(&svc, &registered);

        let err = svc
            .watch_document("w", registered.clone(), "link.md".to_string())
            .await
            .unwrap_err();
        assert_eq!(err, "path escapes workspace");
        assert_eq!(svc.documents.watched_dir_count(), 0);

        // The read agrees, because both go through the same guard.
        assert_eq!(
            svc.read_workspace_file(registered, "link.md".to_string())
                .await
                .unwrap_err(),
            "path escapes workspace"
        );
    }

    /// A reader keeps watching a document that has been deleted, so that it can
    /// resume when the file comes back. Registration must therefore not require
    /// the file to exist — while the *read* still does.
    #[tokio::test]
    async fn a_document_watch_outlives_the_file() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());

        let roots = tempfile::tempdir().unwrap();
        let registered = roots.path().join("registered");
        std::fs::create_dir_all(registered.join("openspec").join("changes")).unwrap();
        register(&svc, &registered);

        svc.watch_document("w", registered.clone(), "gone.md".to_string())
            .await
            .expect("a watch on a not-yet-existing document is allowed");
        assert_eq!(svc.documents.registration_count(), 1);

        let err = svc
            .read_workspace_file(registered, "gone.md".to_string())
            .await
            .unwrap_err();
        assert!(
            err.starts_with("file not found"),
            "the read still requires the file to exist, got {err:?}"
        );
    }

    #[tokio::test]
    async fn releasing_an_owner_drops_its_document_watches() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());

        let roots = tempfile::tempdir().unwrap();
        let registered = roots.path().join("registered");
        std::fs::create_dir_all(registered.join("openspec").join("changes")).unwrap();
        std::fs::write(registered.join("a.md"), "# a").unwrap();
        std::fs::write(registered.join("b.md"), "# b").unwrap();
        register(&svc, &registered);

        svc.watch_document("reader-1", registered.clone(), "a.md".to_string())
            .await
            .unwrap();
        svc.watch_document("reader-1", registered.clone(), "b.md".to_string())
            .await
            .unwrap();
        assert_eq!(svc.documents.registration_count(), 2);

        svc.release_document_owner("reader-1");

        assert_eq!(svc.documents.registration_count(), 0);
        assert_eq!(svc.documents.watched_dir_count(), 0);
    }

    /// Unregistering a workspace must not strand the watches a reader still
    /// holds on it — the release path deliberately does not re-authorise.
    #[tokio::test]
    async fn unwatching_still_works_after_the_workspace_is_unregistered() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());

        let roots = tempfile::tempdir().unwrap();
        let registered = roots.path().join("registered");
        std::fs::create_dir_all(registered.join("openspec").join("changes")).unwrap();
        std::fs::write(registered.join("a.md"), "# a").unwrap();
        register(&svc, &registered);

        svc.watch_document("w", registered.clone(), "a.md".to_string())
            .await
            .unwrap();
        assert_eq!(svc.documents.watched_dir_count(), 1);

        svc.registry.lock().unwrap().unregister(&registered).ok();
        svc.unwatch_document("w", registered.clone(), "a.md".to_string())
            .await;

        assert_eq!(
            svc.documents.watched_dir_count(),
            0,
            "a release must not be refused just because the root is no longer registered"
        );
    }

    /// The harder half: the workspace is unregistered AND its directory is
    /// gone, so the canonical root the key was stored under cannot be
    /// reconstructed at all. Without the relative-path fallback the release
    /// finds nothing and the watch survives.
    #[tokio::test]
    async fn unwatching_still_works_after_the_workspace_directory_is_removed() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());

        let roots = tempfile::tempdir().unwrap();
        let registered = roots.path().join("registered");
        std::fs::create_dir_all(registered.join("openspec").join("changes")).unwrap();
        std::fs::write(registered.join("a.md"), "# a").unwrap();
        register(&svc, &registered);

        svc.watch_document("w", registered.clone(), "a.md".to_string())
            .await
            .unwrap();
        assert_eq!(svc.documents.watched_dir_count(), 1);

        svc.registry.lock().unwrap().unregister(&registered).ok();
        std::fs::remove_dir_all(&registered).unwrap();
        svc.unwatch_document("w", registered.clone(), "a.md".to_string())
            .await;

        assert_eq!(
            svc.documents.registration_count(),
            0,
            "a release must still find its registration when the root cannot be resolved"
        );
        assert_eq!(svc.documents.watched_dir_count(), 0);
    }

    // --- open_artifact_link (open-artifact-links) -----------------------

    /// A flat registered workspace with an `openspec/changes/` tree — enough
    /// to authorize as a browse root, no git required. Returns the
    /// *canonical* path (mirroring `init_openspec_repo`) so a test's
    /// expected `File(...)` values — built by joining onto this return value
    /// — compare equal to `resolve_artifact_link`'s always-canonical result
    /// (on macOS a bare tempdir path is `/var/...`, which canonicalizes to
    /// `/private/var/...`).
    fn registered_flat_workspace(svc: &AppService, roots: &Path, name: &str) -> PathBuf {
        let ws = roots.join(name);
        std::fs::create_dir_all(ws.join("openspec").join("changes")).unwrap();
        register(svc, &ws);
        openspec_core::canonicalize(&ws).unwrap()
    }

    #[tokio::test]
    async fn open_artifact_link_refuses_unauthorized_root() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let roots = tempfile::tempdir().unwrap();
        let outsider = roots.path().join("outsider");
        std::fs::create_dir_all(outsider.join("openspec").join("changes")).unwrap();

        // Unauthorized, so refused before any path is resolved — even for an
        // href (external) that would otherwise need no resolution at all.
        let err = svc
            .open_artifact_link(&outsider, "proposal.md", "https://example.com")
            .await
            .unwrap_err();
        assert_eq!(err, "unregistered workspace");
    }

    /// `workspace-file-browser`: *Preview Link Handling* — the resolution base
    /// and the containment root are the worktree of the copy being previewed,
    /// not the repository and not its main worktree.
    ///
    /// Both halves matter and they fail differently. Where the target exists in
    /// BOTH worktrees, resolving against the wrong root silently opens the
    /// wrong file — no error, just different bytes. Where it exists only
    /// alongside its source, resolving against the wrong root refuses a link
    /// that is perfectly valid in the copy being read. This pins the root that
    /// decides both.
    #[tokio::test]
    async fn preview_links_resolve_within_the_previewed_copys_worktree() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());

        let roots = tempfile::tempdir().unwrap();
        let main = init_openspec_repo(&roots.path().join("main"));
        let feature = roots.path().join("feature");
        git(
            &[
                "worktree",
                "add",
                "-b",
                "feature",
                feature.to_str().unwrap(),
            ],
            &main,
        );
        let feature = openspec_core::canonicalize(&feature).unwrap();
        register(&svc, &main);

        for wt in [&main, &feature] {
            std::fs::create_dir_all(wt.join("docs")).unwrap();
            // In BOTH worktrees, so only the root decides which one opens.
            std::fs::write(wt.join("docs/mockup.html"), "<p>mockup</p>").unwrap();
        }
        // In the feature worktree ONLY — the draft written alongside the note
        // that links to it, which is the case the union exists for.
        std::fs::write(feature.join("docs/draft.html"), "<p>draft</p>").unwrap();

        // A link whose target exists in both resolves inside the copy being
        // read — a DIFFERENT file per copy, not one of them for both.
        assert_eq!(
            svc.open_artifact_link(&feature, "docs/note.md", "./mockup.html")
                .await
                .unwrap(),
            LinkResolution::File(feature.join("docs/mockup.html"))
        );
        assert_eq!(
            svc.open_artifact_link(&main, "docs/note.md", "./mockup.html")
                .await
                .unwrap(),
            LinkResolution::File(main.join("docs/mockup.html"))
        );

        // A link whose target exists only alongside its source opens from that
        // worktree...
        assert_eq!(
            svc.open_artifact_link(&feature, "docs/note.md", "./draft.html")
                .await
                .unwrap(),
            LinkResolution::File(feature.join("docs/draft.html"))
        );
        // ...and is refused after switching the preview to the main worktree's
        // copy, rather than reaching across into the feature worktree.
        assert_eq!(
            svc.open_artifact_link(&main, "docs/note.md", "./draft.html")
                .await
                .unwrap(),
            LinkResolution::Refused("target not found".to_string())
        );

        // And the containment root still refuses an escape out of the copy,
        // including one aimed at the sibling worktree by name.
        assert_eq!(
            svc.open_artifact_link(&main, "docs/note.md", "../../feature/docs/draft.html")
                .await
                .unwrap(),
            LinkResolution::Refused("target escapes the workspace".to_string())
        );
    }

    #[tokio::test]
    async fn open_artifact_link_accepts_main_worktree_registered_only_by_worktree() {
        // Mirrors `file_browser_accepts_a_repo_root_registered_only_by_worktree`:
        // a Repo group browses its main worktree, which need not itself be
        // registered.
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());

        let roots = tempfile::tempdir().unwrap();
        let main = init_openspec_repo(&roots.path().join("main"));
        std::fs::create_dir_all(main.join("mockups")).unwrap();
        std::fs::write(main.join("mockups").join("login.html"), "<html></html>").unwrap();
        let linked = roots.path().join("linked");
        git(
            &["worktree", "add", linked.to_str().unwrap(), "-b", "side"],
            &main,
        );
        std::fs::create_dir_all(linked.join("openspec").join("changes")).unwrap();
        register(&svc, &linked);

        let resolution = svc
            .open_artifact_link(&main, "notes.md", "./mockups/login.html")
            .await
            .unwrap();
        assert_eq!(
            resolution,
            LinkResolution::File(main.join("mockups").join("login.html"))
        );
    }

    #[tokio::test]
    async fn open_artifact_link_refuses_dotdot_traversal_plain_and_percent_encoded() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let roots = tempfile::tempdir().unwrap();
        let ws = registered_flat_workspace(&svc, roots.path(), "registered");
        std::fs::create_dir_all(roots.path().join("secret_outside")).unwrap();
        std::fs::write(
            roots.path().join("secret_outside").join("secret.html"),
            "<html></html>",
        )
        .unwrap();
        std::fs::create_dir_all(ws.join("openspec").join("changes").join("x")).unwrap();
        let base_path = "openspec/changes/x/proposal.md";

        for href in [
            "../../../../secret_outside/secret.html",
            "%2e%2e%2f%2e%2e%2f%2e%2e%2f%2e%2e%2fsecret_outside/secret.html",
        ] {
            let resolution = svc.open_artifact_link(&ws, base_path, href).await.unwrap();
            assert!(
                matches!(resolution, LinkResolution::Refused(_)),
                "{href} must be refused, got {resolution:?}"
            );
        }
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn open_artifact_link_refuses_symlink_escaping_root() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let roots = tempfile::tempdir().unwrap();
        let ws = registered_flat_workspace(&svc, roots.path(), "registered");
        std::fs::create_dir_all(roots.path().join("outside")).unwrap();
        std::fs::write(
            roots.path().join("outside").join("secret.html"),
            "<html></html>",
        )
        .unwrap();
        std::os::unix::fs::symlink(
            roots.path().join("outside").join("secret.html"),
            ws.join("escape.html"),
        )
        .unwrap();

        let resolution = svc
            .open_artifact_link(&ws, "notes.md", "./escape.html")
            .await
            .unwrap();
        assert!(
            matches!(resolution, LinkResolution::Refused(_)),
            "a symlink pointing outside the root must be refused, got {resolution:?}"
        );
    }

    #[tokio::test]
    async fn open_artifact_link_allows_target_inside_root_outside_change_dir() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let roots = tempfile::tempdir().unwrap();
        let ws = registered_flat_workspace(&svc, roots.path(), "registered");
        std::fs::create_dir_all(ws.join("openspec").join("changes").join("x")).unwrap();
        std::fs::create_dir_all(ws.join("mockups")).unwrap();
        std::fs::write(ws.join("mockups").join("login.html"), "<html></html>").unwrap();

        // Climbs from the change dir back to a root-level `mockups/`, outside
        // `openspec/changes/` entirely — wider than the artifact-read
        // boundary, exactly as design.md's Decision 3 intends.
        let resolution = svc
            .open_artifact_link(
                &ws,
                "openspec/changes/x/proposal.md",
                "../../../mockups/login.html",
            )
            .await
            .unwrap();
        assert_eq!(
            resolution,
            LinkResolution::File(ws.join("mockups").join("login.html"))
        );
    }

    #[tokio::test]
    async fn open_artifact_link_reports_nonexistent_target_as_refused() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let roots = tempfile::tempdir().unwrap();
        let ws = registered_flat_workspace(&svc, roots.path(), "registered");

        let resolution = svc
            .open_artifact_link(&ws, "notes.md", "./missing.html")
            .await
            .unwrap();
        assert!(
            matches!(resolution, LinkResolution::Refused(_)),
            "a dangling link must refuse quietly, not panic — got {resolution:?}"
        );
    }

    #[tokio::test]
    async fn open_artifact_link_resolves_percent_encoded_space_in_filename() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let roots = tempfile::tempdir().unwrap();
        let ws = registered_flat_workspace(&svc, roots.path(), "registered");
        std::fs::write(ws.join("my file.html"), "<html></html>").unwrap();

        let resolution = svc
            .open_artifact_link(&ws, "notes.md", "./my%20file.html")
            .await
            .unwrap();
        assert_eq!(resolution, LinkResolution::File(ws.join("my file.html")));
    }

    #[tokio::test]
    async fn open_artifact_link_strips_fragment_and_query() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let roots = tempfile::tempdir().unwrap();
        let ws = registered_flat_workspace(&svc, roots.path(), "registered");
        std::fs::write(ws.join("login.html"), "<html></html>").unwrap();

        for href in ["./login.html#hero", "./login.html?v=2"] {
            let resolution = svc.open_artifact_link(&ws, "notes.md", href).await.unwrap();
            assert_eq!(
                resolution,
                LinkResolution::File(ws.join("login.html")),
                "{href} must resolve to the underlying file"
            );
        }
    }

    #[tokio::test]
    async fn open_artifact_link_classifies_markdown_extension_case_insensitive_as_inert() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let roots = tempfile::tempdir().unwrap();
        let ws = registered_flat_workspace(&svc, roots.path(), "registered");

        // No file need exist on disk: markdown classification happens before
        // any resolution or existence check.
        for href in ["./notes.md", "./NOTES.MD", "./notes.markdown"] {
            assert_eq!(
                svc.open_artifact_link(&ws, "proposal.md", href)
                    .await
                    .unwrap(),
                LinkResolution::Inert,
                "{href} must be inert"
            );
        }
    }

    #[tokio::test]
    async fn open_artifact_link_classifies_script_and_fragment_schemes_as_inert() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let roots = tempfile::tempdir().unwrap();
        let ws = registered_flat_workspace(&svc, roots.path(), "registered");

        for href in [
            "javascript:alert(1)",
            "file:///etc/passwd",
            "#just-a-fragment",
        ] {
            assert_eq!(
                svc.open_artifact_link(&ws, "proposal.md", href)
                    .await
                    .unwrap(),
                LinkResolution::Inert,
                "{href} must be inert"
            );
        }
    }

    #[tokio::test]
    async fn open_artifact_link_classifies_external_schemes_without_touching_disk() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let roots = tempfile::tempdir().unwrap();
        // Note: no workspace directory is even created beyond the registry
        // requirement — an External classification does no path resolution.
        let ws = registered_flat_workspace(&svc, roots.path(), "registered");

        for href in [
            "http://example.com",
            "https://example.com/path",
            "mailto:a@example.com",
            "tel:+1-555-0100",
        ] {
            assert_eq!(
                svc.open_artifact_link(&ws, "proposal.md", href)
                    .await
                    .unwrap(),
                LinkResolution::External(href.to_string())
            );
        }
    }

    #[tokio::test]
    async fn open_artifact_link_refuses_non_allowlisted_extension_and_directory() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let roots = tempfile::tempdir().unwrap();
        let ws = registered_flat_workspace(&svc, roots.path(), "registered");
        std::fs::write(ws.join("run.sh"), "#!/bin/sh\necho hi\n").unwrap();
        std::fs::create_dir_all(ws.join("adir")).unwrap();

        for href in ["./run.sh", "./adir"] {
            let resolution = svc.open_artifact_link(&ws, "notes.md", href).await.unwrap();
            assert!(
                matches!(resolution, LinkResolution::Refused(_)),
                "{href} must be refused, got {resolution:?}"
            );
        }
    }

    /// Containment relies entirely on comparing *canonicalised* paths
    /// (`openspec_core::canonicalize`, dunce-backed) rather than a literal
    /// string prefix — the same mechanism that collapses a `\\wsl.localhost`
    /// workspace's verbatim and simplified UNC spellings into one identity on
    /// Windows. This proxies that with a `..`-round-trip spelling (real on
    /// every platform, exercising the identical canonicalize-then-`starts_with`
    /// code path); the actual UNC-form runtime behaviour still needs a real
    /// Windows+WSL2 box to verify (see CLAUDE.md's WSL notes).
    #[tokio::test]
    async fn open_artifact_link_containment_is_canonical_not_literal() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let roots = tempfile::tempdir().unwrap();
        let ws = registered_flat_workspace(&svc, roots.path(), "registered");
        std::fs::create_dir_all(ws.join("mockups")).unwrap();
        std::fs::write(ws.join("mockups").join("login.html"), "<html></html>").unwrap();

        // An equivalent-but-differently-spelled root (round-trips through a
        // child dir and back) must authorize and resolve identically to the
        // canonical spelling.
        let equivalent_root = ws.join("openspec").join("..");
        let resolution = svc
            .open_artifact_link(&equivalent_root, "notes.md", "./mockups/login.html")
            .await
            .unwrap();
        assert_eq!(
            resolution,
            LinkResolution::File(ws.join("mockups").join("login.html"))
        );
    }

    // --- Disabling a workspace (disable-workspaces) --------------------------

    /// Adds `name` as an active change directory in `root`.
    fn add_change(root: &Path, name: &str) {
        let dir = root.join("openspec").join("changes").join(name);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("proposal.md"), "# x\n").unwrap();
    }

    #[tokio::test]
    async fn a_disabled_row_leaves_the_tree_but_stays_in_the_listing_and_the_record() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());

        let roots = tempfile::tempdir().unwrap();
        let parked = init_openspec_repo(&roots.path().join("parked"));
        let kept = init_openspec_repo(&roots.path().join("kept"));
        add_change(&parked, "parked-change");
        add_change(&kept, "kept-change");

        let parked_ws = svc.add_workspace(parked.clone()).await.unwrap();
        svc.add_workspace(kept.clone()).await.unwrap();
        let parked_repo = parked_ws
            .repo_id
            .clone()
            .expect("parked repo is git-backed");

        assert_eq!(
            svc.workspace_views().len(),
            2,
            "both rows start in the tree"
        );
        assert_eq!(svc.active_count(), 2, "both changes start in the badge");

        svc.set_workspace_disabled(parked.clone(), Some(parked_repo.clone()), true)
            .await
            .unwrap();

        // The tree drops it — and the freshness contract means this holds on the
        // very next call, with no intervening filesystem event.
        let views = svc.workspace_views();
        assert_eq!(views.len(), 1, "the parked row leaves the tree");
        assert!(
            !views.iter().any(|v| matches!(
                v,
                WorkspaceView::Repo(r) if r.repo_id == parked_repo
            )),
            "and it is specifically the parked one that left"
        );
        assert_eq!(svc.active_count(), 1, "the badge drops its active change");

        // Settings keeps it, flagged — that is where the toggle back lives.
        let listed = svc.list_workspaces().unwrap();
        assert_eq!(listed.len(), 2, "the listing keeps every registration");
        assert!(
            listed.iter().find(|w| w.uri == parked).unwrap().disabled,
            "the parked row is flagged in the listing"
        );
        assert!(!listed.iter().find(|w| w.uri == kept).unwrap().disabled);

        // The record keeps it: the raw snapshot the Dashboard reads is unfiltered,
        // and the parked row still carries its change.
        let record = svc.watcher.workspace_views();
        assert_eq!(record.len(), 2, "the Dashboard's snapshot keeps both rows");
        let parked_row = record
            .iter()
            .find_map(|v| match v {
                WorkspaceView::Repo(r) if r.repo_id == parked_repo => Some(r),
                _ => None,
            })
            .expect("parked row present in the unfiltered snapshot");
        assert!(parked_row.disabled);
        assert_eq!(
            parked_row.active.len(),
            1,
            "a parked row keeps its change count, so Dashboard totals stay whole"
        );

        // Re-enabling restores it in one shot.
        svc.set_workspace_disabled(parked.clone(), Some(parked_repo), false)
            .await
            .unwrap();
        assert_eq!(
            svc.workspace_views().len(),
            2,
            "re-enabling restores the row"
        );
        assert_eq!(svc.active_count(), 2);
        assert!(!svc.list_workspaces().unwrap().iter().any(|w| w.disabled));
    }

    #[tokio::test]
    async fn sibling_worktrees_of_one_repository_share_a_single_disabled_state() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());

        let roots = tempfile::tempdir().unwrap();
        let main = init_openspec_repo(&roots.path().join("main"));
        let sibling = roots.path().join("sibling");
        git(
            &[
                "worktree",
                "add",
                "-b",
                "feature",
                sibling.to_str().unwrap(),
            ],
            &main,
        );
        std::fs::create_dir_all(sibling.join("openspec").join("changes")).unwrap();
        let sibling = openspec_core::canonicalize(&sibling).unwrap();

        // Both worktrees user-registered, so Settings lists two rows for one
        // repo. The sibling is auto-discovered by the first registration, so
        // the second `add_workspace` promotes it.
        let main_ws = svc.add_workspace(main.clone()).await.unwrap();
        let sibling_ws = svc.add_workspace(sibling.clone()).await.unwrap();
        assert_eq!(sibling_ws.uri, sibling, "the promoted folder is returned");
        let repo_id = main_ws.repo_id.clone().expect("git-backed");

        let listed = svc.list_workspaces().unwrap();
        assert_eq!(listed.len(), 2, "both worktrees are user-registered");
        assert!(listed.iter().all(|w| !w.disabled));

        // Disable from *one* of the rows.
        svc.set_workspace_disabled(main.clone(), Some(repo_id.clone()), true)
            .await
            .unwrap();

        let listed = svc.list_workspaces().unwrap();
        assert!(
            listed.iter().all(|w| w.disabled),
            "the repo group is one row, so both of its Settings entries report disabled: {:?}",
            listed
                .iter()
                .map(|w| (&w.name, w.disabled))
                .collect::<Vec<_>>()
        );
        assert!(
            svc.workspace_views().is_empty(),
            "the whole repository group leaves the tree, not just one worktree"
        );

        // Re-enabling from the *other* row brings the group back.
        svc.set_workspace_disabled(sibling, Some(repo_id), false)
            .await
            .unwrap();
        assert!(svc.list_workspaces().unwrap().iter().all(|w| !w.disabled));
        assert_eq!(svc.workspace_views().len(), 1, "one repo group row");
    }

    #[tokio::test]
    async fn disabling_a_flat_workspace_uses_its_own_key() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());

        let roots = tempfile::tempdir().unwrap();
        let flat = roots.path().join("flat");
        std::fs::create_dir_all(flat.join("openspec").join("changes")).unwrap();
        add_change(&flat, "c1");
        let flat = openspec_core::canonicalize(&flat).unwrap();

        let ws = svc.add_workspace(flat.clone()).await.unwrap();
        assert!(ws.repo_id.is_none(), "precondition: not a git workspace");
        assert_eq!(svc.workspace_views().len(), 1);

        svc.set_workspace_disabled(flat.clone(), None, true)
            .await
            .unwrap();
        assert!(
            svc.workspace_views().is_empty(),
            "the flat row leaves the tree"
        );
        assert_eq!(svc.active_count(), 0);
        assert!(svc.list_workspaces().unwrap()[0].disabled);

        svc.set_workspace_disabled(flat, None, false).await.unwrap();
        assert_eq!(svc.workspace_views().len(), 1);
    }

    /// A snapshot listing one pull request per URL.
    fn listing(urls: &[&str]) -> BitbucketPullRequestsState {
        BitbucketPullRequestsState {
            status: PullRequestsStatus::Ok,
            stale: false,
            fetched_at_unix: Some(1_700_000_000),
            pull_requests: rows(urls),
            skipped_workspaces: Vec::new(),
            reason: None,
        }
    }

    /// One row per URL, the shape both providers' snapshots hold.
    fn rows(urls: &[&str]) -> Vec<crate::pull_requests::PullRequestSummary> {
        urls.iter()
            .enumerate()
            .map(|(i, url)| crate::pull_requests::PullRequestSummary {
                id: i as u64 + 1,
                title: format!("PR {i}"),
                repo_full_name: "acme/app".to_string(),
                source_branch: "feature".to_string(),
                destination_branch: "main".to_string(),
                url: url.to_string(),
                draft: false,
                updated_at_unix: 1_700_000_000,
                review: None,
                open_tasks: 0,
                author: None,
                checks: None,
                conflicting: false,
                unresolved_threads: 0,
                source_repo_full_name: "acme/app".to_string(),
            })
            .collect()
    }

    /// A GitHub snapshot with the given authored and review-requested URLs.
    fn github_listing(authored: &[&str], review_requested: &[&str]) -> GithubPullRequestsState {
        GithubPullRequestsState {
            status: PullRequestsStatus::Ok,
            stale: false,
            fetched_at_unix: Some(1_700_000_000),
            authored: rows(authored),
            review_requested: rows(review_requested),
            withheld: 0,
        }
    }

    #[tokio::test]
    async fn draft_visibility_filters_only_drafts_of_the_selected_repository() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let mut github = github_listing(&["draft", "ready"], &["review", "other"]);
        github.authored[0].draft = true;
        github.review_requested[0].draft = true;
        github.review_requested[1].draft = true;
        github.review_requested[1].repo_full_name = "acme/other".into();
        let mut bitbucket = listing(&["bb"]);
        bitbucket.pull_requests[0].draft = true;
        svc.github.set(github.clone());
        svc.bitbucket.set(bitbucket.clone());
        assert_eq!(svc.github_pull_requests(), github);
        assert_eq!(svc.bitbucket_pull_requests(), bitbucket);
        let mut updates = svc.subscribe();
        svc.set_draft_visibility("GitHub/ACME/App", false).unwrap();
        assert!(matches!(
            updates.try_recv(),
            Ok(CacheEvent::GithubPullRequestsUpdated)
        ));
        let filtered = svc.github_pull_requests();
        assert_eq!(filtered.authored, github.authored[1..]);
        assert_eq!(filtered.review_requested, github.review_requested[1..]);
        assert_eq!(svc.bitbucket_pull_requests(), bitbucket);
        svc.set_draft_visibility("bitbucket/acme/app", false)
            .unwrap();
        assert!(matches!(
            updates.try_recv(),
            Ok(CacheEvent::BitbucketPullRequestsUpdated)
        ));
        assert!(svc.bitbucket_pull_requests().pull_requests.is_empty());
        let links = svc.pull_request_links().await;
        assert_eq!(
            links
                .repositories
                .iter()
                .map(|entry| entry.url.as_str())
                .collect::<Vec<_>>(),
            ["ready", "other"]
        );
        let reopened = AppService::bootstrap(cfg.path().to_path_buf());
        assert_eq!(
            reopened.draft_visibility().get("bitbucket/acme/app"),
            Some(&false)
        );
        svc.set_draft_visibility("github/acme/app", true).unwrap();
        assert_eq!(svc.github_pull_requests(), github);
        assert_eq!(svc.draft_visibility().get("github/acme/app"), Some(&true));
    }

    #[test]
    fn open_pull_request_accepts_a_url_listed_in_the_current_snapshot() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let url = "https://bitbucket.org/acme/app/pull-requests/7";

        // Nothing is listed while the feature is off — even a real pull
        // request's URL is refused.
        assert_eq!(
            svc.bitbucket_pull_requests(),
            BitbucketPullRequestsState::disabled(),
            "the snapshot starts disabled"
        );
        assert!(svc.open_pull_request(url).is_err());

        svc.bitbucket.set(listing(&[url]));

        assert_eq!(svc.bitbucket_pull_requests(), listing(&[url]));
        assert_eq!(svc.open_pull_request(url), Ok(url.to_string()));
    }

    #[test]
    fn open_pull_request_refuses_anything_not_listed() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        svc.bitbucket
            .set(listing(&["https://bitbucket.org/acme/app/pull-requests/7"]));

        for other in [
            "https://bitbucket.org/acme/app/pull-requests/8",
            "https://bitbucket.org/acme/app/pull-requests/7/diff",
            "https://bitbucket.org/acme/app/pull-requests/",
            "https://evil.example/",
            "file:///etc/passwd",
            "",
        ] {
            assert!(svc.open_pull_request(other).is_err(), "{other:?}");
        }
    }

    /// A row whose response carried no `https://` link has an empty URL; that
    /// must not make the empty string openable.
    #[test]
    fn open_pull_request_refuses_the_empty_url_of_a_linkless_row() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        svc.bitbucket.set(listing(&[""]));

        assert!(svc.open_pull_request("").is_err());
    }

    /// Rows from either GitHub list open; a URL in neither snapshot does not,
    /// and the BitBucket rows keep opening beside them
    /// (`github-pull-requests`: *Opening a GitHub Pull Request*).
    #[test]
    fn open_pull_request_accepts_rows_from_both_github_lists() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let mine = "https://github.com/acme/app/pull/1";
        let theirs = "https://github.com/acme/app/pull/2";
        let bitbucket = "https://bitbucket.org/acme/app/pull-requests/7";

        assert_eq!(
            svc.github_pull_requests(),
            GithubPullRequestsState::disabled(),
            "the GitHub snapshot starts disabled"
        );
        assert!(svc.open_pull_request(mine).is_err());

        svc.github.set(github_listing(&[mine], &[theirs]));
        svc.bitbucket.set(listing(&[bitbucket]));

        assert_eq!(
            svc.github_pull_requests(),
            github_listing(&[mine], &[theirs])
        );
        assert_eq!(svc.open_pull_request(mine), Ok(mine.to_string()));
        assert_eq!(svc.open_pull_request(theirs), Ok(theirs.to_string()));
        assert_eq!(svc.open_pull_request(bitbucket), Ok(bitbucket.to_string()));
        for other in [
            "https://github.com/acme/app/pull/3",
            "https://github.com/acme/app/pull/1/files",
            "",
        ] {
            assert!(svc.open_pull_request(other).is_err(), "{other:?}");
        }
    }

    /// End to end through the service (`pull-request-worktree-links`: *The
    /// Pull-Request Links Snapshot*): a registered repository whose `origin`
    /// is on GitHub, its main worktree on the pull request's head branch, and
    /// a GitHub snapshot listing that pull request — linked both ways. With no
    /// rows the join is empty, and a disabled GitHub snapshot contributes
    /// nothing.
    #[tokio::test]
    async fn pull_request_links_join_the_snapshots_with_the_registered_worktrees() {
        use crate::pull_request_links::{PullRequestLinks, PullRequestRole};

        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let roots = tempfile::tempdir().unwrap();
        let main = init_openspec_repo(&roots.path().join("api"));
        git(
            &["remote", "add", "origin", "git@github.com:acme/app.git"],
            &main,
        );
        git(&["checkout", "-b", "feature"], &main);
        svc.add_workspace(main.clone()).await.unwrap();
        svc.watcher.aggregate_and_emit();

        assert_eq!(
            svc.pull_request_links().await,
            PullRequestLinks::default(),
            "no rows, nothing to link"
        );

        let url = "https://github.com/acme/app/pull/1";
        svc.github.set(github_listing(&[url], &[]));
        let links = svc.pull_request_links().await;
        assert_eq!(links.pull_requests.len(), 1, "{links:?}");
        assert_eq!(links.pull_requests[0].url, url);
        assert_eq!(links.pull_requests[0].worktrees.len(), 1);
        let linked = &links.pull_requests[0].worktrees[0];
        assert_eq!(linked.worktree_path, main);
        assert_eq!(linked.branch.as_deref(), Some("feature"));
        assert_eq!(links.worktrees.len(), 1);
        assert_eq!(links.worktrees[0].worktree_path, main);
        assert_eq!(links.worktrees[0].pull_requests[0].url, url);
        assert_eq!(
            links.worktrees[0].pull_requests[0].role,
            PullRequestRole::Authored
        );
        // The pull request belongs to the registered repository, the one its
        // linked worktree is of.
        assert_eq!(links.repositories.len(), 1, "{links:?}");
        assert_eq!(links.repositories[0].url, url);
        assert_eq!(links.repositories[0].repo_ids, vec![linked.repo_id.clone()]);

        // Off its branch the link goes and the membership stays: the remote
        // still agrees with the pull request's repository.
        git(&["checkout", "-b", "elsewhere"], &main);
        svc.watcher.aggregate_and_emit();
        let unlinked = svc.pull_request_links().await;
        assert!(unlinked.pull_requests.is_empty(), "{unlinked:?}");
        assert!(unlinked.worktrees.is_empty(), "{unlinked:?}");
        assert_eq!(unlinked.repositories, links.repositories);

        // Disabling GitHub collapses its snapshot, and its links go with it.
        svc.github.set(GithubPullRequestsState::disabled());
        assert_eq!(svc.pull_request_links().await, PullRequestLinks::default());
    }

    /// The service tags and orders its join inputs: a worktree linked to a
    /// BitBucket row, a GitHub authored row and a GitHub review request lists
    /// them in that order, each with its provider and role.
    #[tokio::test]
    async fn pull_request_links_list_bitbucket_then_github_authored_then_review_requests() {
        use crate::events::PullRequestProvider;
        use crate::pull_request_links::PullRequestRole;

        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let roots = tempfile::tempdir().unwrap();
        let main = init_openspec_repo(&roots.path().join("app"));
        git(
            &["remote", "add", "origin", "git@github.com:acme/app.git"],
            &main,
        );
        git(
            &["remote", "add", "bb", "git@bitbucket.org:acme/app.git"],
            &main,
        );
        git(&["checkout", "-b", "feature"], &main);
        svc.add_workspace(main.clone()).await.unwrap();
        svc.watcher.aggregate_and_emit();

        let bb = "https://bitbucket.org/acme/app/pull-requests/1";
        let mine = "https://github.com/acme/app/pull/2";
        let theirs = "https://github.com/acme/app/pull/3";
        // Set out of order on purpose: the service must impose the order.
        svc.github.set(github_listing(&[mine], &[theirs]));
        svc.bitbucket.set(listing(&[bb]));

        let links = svc.pull_request_links().await;
        assert_eq!(links.worktrees.len(), 1, "{links:?}");
        let listed: Vec<(PullRequestProvider, PullRequestRole, &str)> = links.worktrees[0]
            .pull_requests
            .iter()
            .map(|p| (p.provider, p.role, p.url.as_str()))
            .collect();
        assert_eq!(
            listed,
            vec![
                (
                    PullRequestProvider::Bitbucket,
                    PullRequestRole::Authored,
                    bb
                ),
                (PullRequestProvider::Github, PullRequestRole::Authored, mine),
                (
                    PullRequestProvider::Github,
                    PullRequestRole::ReviewRequested,
                    theirs
                ),
            ]
        );
    }

    /// Where the guarantee is enforced: a disabled repository never reaches
    /// the remotes reader, so computing links spawns no `git remote -v` for it;
    /// re-enabling reads its remotes once and the link appears
    /// (`pull-request-worktree-links`: *Repository Remote Identities*).
    #[tokio::test]
    async fn a_disabled_repository_reads_no_remotes_for_the_links() {
        use openspec_core::git::invocation_log;

        invocation_log::enable();
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let roots = tempfile::tempdir().unwrap();
        let main = init_openspec_repo(&roots.path().join("parked"));
        git(
            &["remote", "add", "origin", "git@github.com:acme/app.git"],
            &main,
        );
        git(&["checkout", "-b", "feature"], &main);
        let ws = svc.add_workspace(main.clone()).await.unwrap();
        svc.watcher.aggregate_and_emit();
        let repo_id = ws.repo_id.clone().expect("git-backed");
        svc.github
            .set(github_listing(&["https://github.com/acme/app/pull/1"], &[]));
        let remote_reads = |mark: usize| {
            invocation_log::recorded_since(mark)
                .iter()
                .filter(|inv| {
                    inv.anchor.starts_with(&main) && inv.args.iter().any(|a| a == "remote")
                })
                .count()
        };

        svc.set_workspace_disabled(main.clone(), Some(repo_id.clone()), true)
            .await
            .unwrap();
        let mark = invocation_log::mark();
        let links = svc.pull_request_links().await;
        assert!(links.pull_requests.is_empty(), "{links:?}");
        assert_eq!(links.repositories.len(), 1, "{links:?}");
        assert!(
            links.repositories[0].repo_ids.is_empty(),
            "nor is a disabled repository one a pull request belongs to: {links:?}"
        );
        assert_eq!(
            remote_reads(mark),
            0,
            "a disabled repository reads no remotes"
        );

        svc.set_workspace_disabled(main.clone(), Some(repo_id), false)
            .await
            .unwrap();
        let mark = invocation_log::mark();
        let links = svc.pull_request_links().await;
        assert_eq!(links.pull_requests.len(), 1, "{links:?}");
        assert_eq!(links.repositories.len(), 1, "{links:?}");
        assert_eq!(remote_reads(mark), 1, "re-enabled: read once");
    }

    /// Removing a repository drops its remembered remotes: a `set-url` made
    /// while it was unregistered is seen after re-registering, because the
    /// monitor that would have reported it was torn down with the removal.
    #[tokio::test]
    async fn a_re_registered_repository_reads_its_remotes_afresh() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let roots = tempfile::tempdir().unwrap();
        let main = init_openspec_repo(&roots.path().join("app"));
        git(
            &["remote", "add", "origin", "git@github.com:acme/app.git"],
            &main,
        );
        git(&["checkout", "-b", "feature"], &main);
        svc.add_workspace(main.clone()).await.unwrap();
        svc.watcher.aggregate_and_emit();
        svc.github
            .set(github_listing(&["https://github.com/acme/app/pull/1"], &[]));
        assert_eq!(svc.pull_request_links().await.pull_requests.len(), 1);

        svc.remove_workspace(main.clone()).await.unwrap();
        git(
            &[
                "remote",
                "set-url",
                "origin",
                "git@github.com:acme/other.git",
            ],
            &main,
        );
        svc.add_workspace(main.clone()).await.unwrap();
        svc.watcher.aggregate_and_emit();

        let links = svc.pull_request_links().await;
        assert!(
            links.pull_requests.is_empty(),
            "the new origin no longer agrees with the pull request: {links:?}"
        );
    }

    /// The GitHub twin of the poller test below: with the feature on and no
    /// token it reports unauthenticated and announces it on its own variant.
    /// Steps aside rather than reach GitHub when a token is in the
    /// environment.
    #[tokio::test]
    async fn the_github_poller_announces_a_missing_token_once_spawned() {
        if std::env::var_os("GH_TOKEN").is_some() || std::env::var_os("GITHUB_TOKEN").is_some() {
            return;
        }
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        svc.settings.set_github_enabled(true).unwrap();
        let mut events = svc.subscribe();
        assert_eq!(
            svc.github_pull_requests().status,
            PullRequestsStatus::Disabled,
            "nothing runs before the poller is spawned"
        );

        svc.spawn_github_poller();

        let announced = tokio::time::timeout(Duration::from_secs(10), async {
            loop {
                match events.recv().await {
                    Ok(CacheEvent::GithubPullRequestsUpdated) => break,
                    Ok(_) => continue,
                    Err(e) => panic!("cache stream closed: {e}"),
                }
            }
        })
        .await;
        assert!(
            announced.is_ok(),
            "the poller must announce its first snapshot within a few ticks"
        );
        assert_eq!(
            svc.github_pull_requests().status,
            PullRequestsStatus::Unauthenticated
        );
        assert_eq!(
            svc.bitbucket_pull_requests().status,
            PullRequestsStatus::Disabled,
            "the BitBucket snapshot is untouched"
        );

        // Disabling stops tracking: the snapshot collapses to Disabled and the
        // collapse is announced, so the rows disappear (`github-pull-requests`:
        // *Opt-in GitHub Pull-Request Tracking*, "Disabling stops tracking").
        svc.settings.set_github_enabled(false).unwrap();
        let collapsed = tokio::time::timeout(Duration::from_secs(10), async {
            loop {
                match events.recv().await {
                    Ok(CacheEvent::GithubPullRequestsUpdated) => break,
                    Ok(_) => continue,
                    Err(e) => panic!("cache stream closed: {e}"),
                }
            }
        })
        .await;
        assert!(collapsed.is_ok(), "the collapse must be announced");
        assert_eq!(
            svc.github_pull_requests(),
            GithubPullRequestsState::disabled()
        );
    }

    /// The spawned poller is real: with the feature on and no credential it
    /// reports the unauthenticated state within a tick and announces it on
    /// the cache stream, which is what the tree's first paint relies on. No
    /// network is involved on this path — there is nothing to authenticate
    /// with — so the test is hermetic as long as the artifex environment
    /// variables are not set, and it steps aside rather than reach BitBucket
    /// when they are.
    #[tokio::test]
    async fn the_bitbucket_poller_announces_missing_credentials_once_spawned() {
        if std::env::var_os("BITBUCKET_USERNAME").is_some()
            || std::env::var_os("BITBUCKET_API_TOKEN").is_some()
        {
            return;
        }
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        svc.settings.set_bitbucket_enabled(true).unwrap();
        let mut events = svc.subscribe();
        assert_eq!(
            svc.bitbucket_pull_requests().status,
            PullRequestsStatus::Disabled,
            "nothing runs before the poller is spawned"
        );

        svc.spawn_bitbucket_poller();

        let announced = tokio::time::timeout(Duration::from_secs(10), async {
            loop {
                match events.recv().await {
                    Ok(CacheEvent::BitbucketPullRequestsUpdated) => break,
                    Ok(_) => continue,
                    Err(e) => panic!("cache stream closed: {e}"),
                }
            }
        })
        .await;
        assert!(
            announced.is_ok(),
            "the poller must announce its first snapshot within a few ticks"
        );
        assert_eq!(
            svc.bitbucket_pull_requests().status,
            PullRequestsStatus::Unauthenticated
        );
    }

    // ------------------------------------------------- notices and limits

    /// A notice raised through any clone of the service reaches every
    /// subscriber — the desktop forwarder and each served tab's stream hold
    /// one — and never rides the cache stream (`pull-request-viewer`:
    /// *Provider Enabled Flags Stay Current*).
    #[test]
    fn a_notice_reaches_every_subscriber_and_not_the_cache_stream() {
        use crate::events::{PullRequestProvider, PullRequestProviderChangedPayload};

        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        // Raising one with nobody listening is not an error.
        svc.notify(ServiceNotice::PullRequestProviderChanged(
            PullRequestProviderChangedPayload {
                provider: PullRequestProvider::Github,
                enabled: true,
            },
        ));

        let mut window = svc.subscribe_notices();
        let mut tab = svc.clone().subscribe_notices();
        let mut cache = svc.subscribe();
        let notice = ServiceNotice::PullRequestProviderChanged(PullRequestProviderChangedPayload {
            provider: PullRequestProvider::Bitbucket,
            enabled: false,
        });
        svc.clone().notify(notice.clone());

        assert_eq!(window.try_recv().unwrap(), notice);
        assert_eq!(tab.try_recv().unwrap(), notice);
        assert!(window.try_recv().is_err(), "raised once, heard once");
        assert!(cache.try_recv().is_err(), "never a cache event");
    }

    /// The current wall clock, as the pollers read it.
    fn wall_clock() -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs()
    }

    /// Waits for the next announcement of `wanted` on the cache stream.
    async fn announced(
        events: &mut broadcast::Receiver<CacheEvent>,
        wanted: fn(&CacheEvent) -> bool,
    ) {
        let heard = tokio::time::timeout(Duration::from_secs(10), async {
            loop {
                match events.recv().await {
                    Ok(event) if wanted(&event) => break,
                    Ok(_) => continue,
                    Err(e) => panic!("cache stream closed: {e}"),
                }
            }
        })
        .await;
        assert!(heard.is_ok(), "announced within a few ticks");
    }

    /// `pull-request-viewer`: *Toggling the provider resets nothing*. Each
    /// provider's deadlines and spent budget survive disabling it, enabling
    /// it again and saving its credential.
    #[test]
    fn provider_limits_survive_toggling_and_a_saved_credential() {
        use crate::github::{GithubRequest, RateLimit};
        use crate::pull_request_limits::{admit_or_fail, Admission};
        const NOW: u64 = 1_800_000_000;

        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let (bitbucket, github) = (&svc.bitbucket_limits, &svc.github_limits);
        let Admission::Admitted(read) = admit_or_fail(bitbucket, true, NOW) else {
            panic!("an idle provider admits a read");
        };
        for _ in 0..bitbucket.budget() {
            read.request(NOW).unwrap();
        }
        drop(read);
        bitbucket.rate_limited(Some(600), NOW);
        github.rate_limited(
            GithubRequest::Files,
            RateLimit {
                delay: Some(900),
                secondary: true,
            },
            NOW,
        );
        let before = (
            bitbucket.deadlines(),
            bitbucket.spent(NOW),
            github.deadlines(),
        );
        assert_eq!(before.1, crate::bitbucket::DETAIL_BUDGET);

        svc.settings.set_bitbucket_enabled(true).unwrap();
        svc.settings.set_bitbucket_enabled(false).unwrap();
        svc.settings.set_bitbucket_enabled(true).unwrap();
        svc.settings
            .set_bitbucket_credentials("ada".to_string(), "new-token".to_string())
            .unwrap();
        svc.settings.set_github_enabled(true).unwrap();
        svc.settings.set_github_enabled(false).unwrap();
        svc.settings.set_github_enabled(true).unwrap();
        svc.settings
            .set_github_token("ghp_new".to_string())
            .unwrap();

        assert_eq!(
            (
                bitbucket.deadlines(),
                bitbucket.spent(NOW),
                github.deadlines()
            ),
            before
        );
        assert!(matches!(
            admit_or_fail(bitbucket, true, NOW + 600),
            Admission::Deferred { .. }
        ));
    }

    /// `github-pull-requests`: *A deadline survives switching the feature off
    /// and on*, through the running poller. Enabled inside a GraphQL deadline
    /// it publishes and announces `unavailable` at once, sending nothing;
    /// switched off it collapses to `disabled` and keeps the deadline;
    /// switched on again it reads `unavailable` again at once. No token is
    /// stored, so a poller that did send would read unauthenticated, never
    /// reach GitHub — and the test steps aside when the environment supplies
    /// one.
    #[tokio::test]
    async fn the_github_poller_waits_out_a_deadline_through_a_toggle() {
        use crate::github::{GithubRequest, RateLimit};

        if std::env::var_os("GH_TOKEN").is_some() || std::env::var_os("GITHUB_TOKEN").is_some() {
            return;
        }
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        svc.github_limits.rate_limited(
            GithubRequest::Query,
            RateLimit {
                delay: Some(1_200),
                secondary: false,
            },
            wall_clock(),
        );
        let deadlines = svc.github_limits.deadlines();
        let github = |event: &CacheEvent| matches!(event, CacheEvent::GithubPullRequestsUpdated);
        let unavailable = |state: GithubPullRequestsState| {
            state.status == PullRequestsStatus::Unavailable
                && !state.stale
                && state.rows().next().is_none()
        };
        svc.settings.set_github_enabled(true).unwrap();
        let mut events = svc.subscribe();

        svc.spawn_github_poller();
        announced(&mut events, github).await;
        assert!(unavailable(svc.github_pull_requests()));

        svc.settings.set_github_enabled(false).unwrap();
        announced(&mut events, github).await;
        assert_eq!(
            svc.github_pull_requests(),
            GithubPullRequestsState::disabled()
        );
        assert_eq!(svc.github_limits.deadlines(), deadlines);

        svc.settings.set_github_enabled(true).unwrap();
        announced(&mut events, github).await;
        assert!(unavailable(svc.github_pull_requests()));
        assert_eq!(svc.github_limits.deadlines(), deadlines);
    }

    /// `bitbucket-pull-requests`: *A deadline survives switching the feature
    /// off and on*, the twin of the GitHub test above. No credential is
    /// stored, so a poller that did send would read unauthenticated.
    #[tokio::test]
    async fn the_bitbucket_poller_waits_out_a_deadline_through_a_toggle() {
        if std::env::var_os("BITBUCKET_USERNAME").is_some()
            || std::env::var_os("BITBUCKET_API_TOKEN").is_some()
        {
            return;
        }
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        svc.bitbucket_limits.rate_limited(Some(600), wall_clock());
        let deadline = svc.bitbucket_limits.deadlines();
        let bitbucket =
            |event: &CacheEvent| matches!(event, CacheEvent::BitbucketPullRequestsUpdated);
        let unavailable = |state: BitbucketPullRequestsState| {
            state.status == PullRequestsStatus::Unavailable
                && !state.stale
                && state.pull_requests.is_empty()
        };
        svc.settings.set_bitbucket_enabled(true).unwrap();
        let mut events = svc.subscribe();

        svc.spawn_bitbucket_poller();
        announced(&mut events, bitbucket).await;
        assert!(unavailable(svc.bitbucket_pull_requests()));

        svc.settings.set_bitbucket_enabled(false).unwrap();
        announced(&mut events, bitbucket).await;
        assert_eq!(
            svc.bitbucket_pull_requests(),
            BitbucketPullRequestsState::disabled()
        );
        assert_eq!(svc.bitbucket_limits.deadlines(), deadline);

        svc.settings.set_bitbucket_enabled(true).unwrap();
        announced(&mut events, bitbucket).await;
        assert!(unavailable(svc.bitbucket_pull_requests()));
        assert_eq!(svc.bitbucket_limits.deadlines(), deadline);
    }

    // ------------------------------------------------- pull-request detail reads

    use crate::pull_request_detail::FileReadFailure;
    use crate::pull_request_detail::PullRequestDetail;
    use crate::pull_request_limits::Deadlines as _;
    use crate::pull_request_read::fake::{self, FakeIo};
    use crate::pull_requests::{ChecksState, PullRequestSummary};
    use PullRequestProvider::{Bitbucket, Github};

    /// The scripted transport's clock when a test begins.
    const READ_AT: u64 = 1_800_000_000;

    /// Pull request `id` of `repo_full_name`, listed with a URL on its
    /// provider's own site.
    fn listed_pull_request(
        provider: PullRequestProvider,
        repo_full_name: &str,
        id: u64,
    ) -> PullRequestSummary {
        let url = match provider {
            Github => format!("https://github.com/{repo_full_name}/pull/{id}"),
            Bitbucket => format!("https://bitbucket.org/{repo_full_name}/pull-requests/{id}"),
        };
        PullRequestSummary {
            id,
            title: format!("PR {id}"),
            repo_full_name: repo_full_name.to_string(),
            source_branch: "feature".to_string(),
            destination_branch: "main".to_string(),
            url,
            draft: false,
            updated_at_unix: 1_700_000_000,
            review: None,
            open_tasks: 0,
            author: None,
            checks: None,
            conflicting: false,
            unresolved_threads: 0,
            source_repo_full_name: repo_full_name.to_string(),
        }
    }

    fn pull_request(
        provider: PullRequestProvider,
        owner: &str,
        repo: &str,
        number: u64,
    ) -> PullRequestReference {
        PullRequestReference {
            provider,
            owner: owner.to_string(),
            repo: repo.to_string(),
            number,
        }
    }

    /// Sets `provider`'s snapshot to list `rows`, fresh.
    fn list(svc: &AppService, provider: PullRequestProvider, rows: Vec<PullRequestSummary>) {
        match provider {
            Github => svc.github.set(GithubPullRequestsState {
                status: PullRequestsStatus::Ok,
                stale: false,
                fetched_at_unix: Some(READ_AT),
                authored: rows,
                review_requested: Vec::new(),
                withheld: 0,
            }),
            Bitbucket => svc.bitbucket.set(BitbucketPullRequestsState {
                status: PullRequestsStatus::Ok,
                stale: false,
                fetched_at_unix: Some(READ_AT),
                pull_requests: rows,
                skipped_workspaces: Vec::new(),
                reason: None,
            }),
        }
    }

    /// A service with `provider` enabled and listing `rows`, beside a
    /// scripted transport whose clock reads `READ_AT`.
    fn serving(
        provider: PullRequestProvider,
        rows: Vec<PullRequestSummary>,
    ) -> (tempfile::TempDir, AppService, Arc<FakeIo>) {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        match provider {
            Github => svc.settings.set_github_enabled(true),
            Bitbucket => svc.settings.set_bitbucket_enabled(true),
        }
        .unwrap();
        list(&svc, provider, rows);
        (cfg, svc, FakeIo::new(READ_AT))
    }

    /// A service listing GitHub's `acme/api#42`, and that reference.
    fn serving_acme() -> (
        tempfile::TempDir,
        AppService,
        Arc<FakeIo>,
        PullRequestReference,
    ) {
        let (cfg, svc, io) = serving(Github, vec![listed_pull_request(Github, "acme/api", 42)]);
        (cfg, svc, io, pull_request(Github, "acme", "api", 42))
    }

    async fn ask(
        svc: &AppService,
        reference: &PullRequestReference,
        manual: bool,
        cached_only: bool,
        io: &Arc<FakeIo>,
    ) -> PullRequestDetailOutcome {
        svc.pull_request_detail_with(reference.clone(), manual, cached_only, io.clone())
            .await
    }

    fn detail(outcome: PullRequestDetailOutcome) -> PullRequestDetail {
        match outcome {
            PullRequestDetailOutcome::Detail { detail } => *detail,
            other => panic!("expected a detail, got {other:?}"),
        }
    }

    mod content_images {
        use super::*;
        use crate::pull_request_cache::{ReadDetail, RowSignature};
        use crate::pull_request_content_images::{body_digest, ContentImageReply, PinnedTarget};
        use openspec_core::pr_content_image::ImageSource;
        use std::net::SocketAddr;
        use std::sync::atomic::{AtomicUsize, Ordering};

        const BODY: &str = "![screen](https://images.example/a.png?sig=secret)";
        const SOURCE: &str = "https://images.example/a.png?sig=secret";

        fn cache(svc: &AppService, reference: &PullRequestReference, body: &str) {
            let row = listed_pull_request(reference.provider, "acme/api", 42);
            let detail = PullRequestDetail {
                reference: reference.clone(),
                row: row.clone(),
                head_branch: "feature".into(),
                base_branch: "main".into(),
                head_commit: "head".into(),
                base_commit: "base".into(),
                author: None,
                description: body.into(),
                conversation: vec![],
                checks: vec![],
                threads: vec![],
                files: vec![],
                unlisted_files: 0,
                read_at_unix: READ_AT,
                no_longer_listed: false,
            };
            assert!(svc.pull_request_details.store(
                ReadDetail {
                    key: reference.key(),
                    detail,
                    files: vec![],
                    signature: RowSignature::of(&row),
                    generation: svc.pull_request_details.generation(reference.provider),
                    manual_at: None,
                    reused: false,
                    merge_base: None,
                    links: None,
                    credential_fingerprint: crate::credential_store::GithubCredential::new(
                        "fixture".into(),
                        crate::credential_store::CredentialSource::Environment,
                    )
                    .context()
                    .fingerprint(),
                },
                || true
            ));
        }

        struct ImageIo {
            _deadline: crate::pull_request_content_images::test_support::ReadDeadline,
            calls: AtomicUsize,
            after_dns: Box<dyn Fn() + Send + Sync>,
            after_get: Box<dyn Fn() + Send + Sync>,
            status: u16,
        }

        impl Default for ImageIo {
            fn default() -> Self {
                Self {
                    _deadline: crate::pull_request_content_images::test_support::ReadDeadline::new(
                    ),
                    calls: AtomicUsize::new(0),
                    after_dns: Box::new(|| {}),
                    after_get: Box::new(|| {}),
                    status: 200,
                }
            }
        }

        impl ContentImageIo for ImageIo {
            fn unix_time(&self) -> u64 {
                READ_AT
            }
            fn resolve(
                &self,
                _: &ImageSource,
                _: Duration,
            ) -> Result<Vec<SocketAddr>, ContentImageFailure> {
                (self.after_dns)();
                Ok(vec!["1.1.1.1:443".parse().unwrap()])
            }
            fn get(
                &self,
                _: &PinnedTarget,
                _: Duration,
            ) -> Result<ContentImageReply, ContentImageFailure> {
                self.calls.fetch_add(1, Ordering::AcqRel);
                (self.after_get)();
                Ok(ContentImageReply {
                    status: self.status,
                    location: None,
                    retry_after: None,
                    body: Box::new(std::io::Cursor::new(
                        include_bytes!(
                            "../../openspec-core/tests/fixtures/images/three-by-two.png"
                        )
                        .to_vec(),
                    )),
                })
            }
        }

        async fn image(
            svc: &AppService,
            reference: &PullRequestReference,
            io: Arc<ImageIo>,
        ) -> PullRequestContentImageOutcome {
            svc.pull_request_content_image_with(
                reference.clone(),
                body_digest(BODY),
                SOURCE.into(),
                io,
            )
            .await
        }

        /// The proxy setting is stored through the service, read back by the
        /// Settings view, and survives a restart; one that cannot be saved
        /// changes nothing (`outbound-https-trust`: *A Proxy Is Honoured Only
        /// on Request*).
        #[tokio::test]
        async fn the_proxy_setting_is_stored_and_shown() {
            let cfg = tempfile::tempdir().unwrap();
            let svc = AppService::bootstrap(cfg.path().into());
            assert!(!svc.proxy_config().enabled, "off by default");

            svc.set_use_env_proxy(true).unwrap();
            assert!(svc.settings.use_env_proxy());
            assert!(svc.proxy_config().enabled);
            assert!(
                AppService::bootstrap(cfg.path().into())
                    .proxy_config()
                    .enabled,
                "stored, not only held"
            );

            std::fs::write(cfg.path().join("settings.json"), b"damaged now").unwrap();
            assert!(svc.set_use_env_proxy(false).is_err());
            assert!(svc.proxy_config().enabled, "a failed store changes nothing");
        }

        #[tokio::test]
        async fn default_file_filter_notifies_only_after_it_is_stored() {
            let cfg = tempfile::tempdir().unwrap();
            let svc = AppService::bootstrap(cfg.path().into());
            let mut notices = svc.subscribe_notices();
            assert_eq!(svc.settings.default_file_filter(), FileFilter::All);

            svc.set_default_file_filter(FileFilter::Discussion).unwrap();
            assert_eq!(
                heard(&mut notices),
                [ServiceNotice::DefaultFileFilterChanged(
                    FileFilter::Discussion
                )]
            );
            assert_eq!(svc.settings.default_file_filter(), FileFilter::Discussion);
            assert_eq!(
                AppService::bootstrap(cfg.path().into())
                    .settings
                    .default_file_filter(),
                FileFilter::Discussion,
                "stored, not only held"
            );

            std::fs::write(cfg.path().join("settings.json"), b"damaged now").unwrap();
            assert!(svc.set_default_file_filter(FileFilter::Skipped).is_err());
            assert!(
                heard(&mut notices).is_empty(),
                "a failed store announces nothing"
            );
            assert_eq!(svc.settings.default_file_filter(), FileFilter::Discussion);
        }

        #[tokio::test]
        async fn content_image_preferences_notify_only_after_success_and_reconcile_disk() {
            let cfg = tempfile::tempdir().unwrap();
            let svc = AppService::bootstrap(cfg.path().into());
            let mut notices = svc.subscribe_notices();
            assert_eq!(
                svc.pr_content_loading().await.unwrap(),
                PrContentLoading::default()
            );
            let pair = svc
                .set_pr_content_loading(PrContentPreference::AutoShowImages, true)
                .await
                .unwrap();
            assert_eq!(
                heard(&mut notices),
                [ServiceNotice::PrContentLoadingChanged(pair)]
            );
            let stale = AppService::bootstrap(cfg.path().into());
            let both = stale
                .set_pr_content_loading(PrContentPreference::AutoLoadLargeDiffs, true)
                .await
                .unwrap();
            assert!(both.auto_show_images && both.auto_load_large_diffs);
            assert_eq!(svc.pr_content_loading().await.unwrap(), both);
            std::fs::write(cfg.path().join("settings.json"), b"damaged now").unwrap();
            assert!(svc
                .set_pr_content_loading(PrContentPreference::AutoShowImages, false)
                .await
                .is_err());
            assert!(heard(&mut notices).is_empty());
            assert_eq!(svc.settings.snapshot().pr_content_loading, both);
        }

        #[tokio::test]
        async fn content_image_service_requires_current_preferences_list_provider_and_body() {
            for provider in [Github, Bitbucket] {
                let (_cfg, svc, _) = serving(
                    provider,
                    vec![listed_pull_request(provider, "acme/api", 42)],
                );
                let reference = pull_request(provider, "acme", "api", 42);
                cache(&svc, &reference, BODY);
                let io = Arc::new(ImageIo::default());
                assert_eq!(
                    image(&svc, &reference, io.clone()).await,
                    PullRequestContentImageOutcome::Stale
                );
                svc.set_pr_content_loading(PrContentPreference::AutoShowImages, true)
                    .await
                    .unwrap();
                assert!(matches!(
                    image(&svc, &reference, io.clone()).await,
                    PullRequestContentImageOutcome::Image { .. }
                ));
                cache(&svc, &reference, "only an ordinary link");
                assert_eq!(
                    image(&svc, &reference, io.clone()).await,
                    PullRequestContentImageOutcome::Stale
                );
                cache(&svc, &reference, BODY);
                list(&svc, provider, vec![]);
                assert_eq!(
                    image(&svc, &reference, io.clone()).await,
                    PullRequestContentImageOutcome::Stale
                );
                list(
                    &svc,
                    provider,
                    vec![listed_pull_request(provider, "acme/api", 42)],
                );
                match provider {
                    Github => svc.set_github_enabled(false).unwrap(),
                    Bitbucket => svc.set_bitbucket_enabled(false).unwrap(),
                }
                assert_eq!(
                    image(&svc, &reference, io.clone()).await,
                    PullRequestContentImageOutcome::Stale
                );
                assert_eq!(io.calls.load(Ordering::Acquire), 1);
            }
        }

        #[tokio::test]
        async fn content_image_service_rechecks_revocation_after_dns_and_late_bytes() {
            for boundary in ["dns", "bytes"] {
                for revoke in ["setting", "provider", "generation", "body", "list"] {
                    let (_cfg, svc, _, reference) = serving_acme();
                    svc.set_pr_content_loading(PrContentPreference::AutoShowImages, true)
                        .await
                        .unwrap();
                    cache(&svc, &reference, BODY);
                    let service = svc.clone();
                    let pr = reference.clone();
                    let action = Box::new(move || match revoke {
                        "setting" => {
                            service
                                .settings
                                .set_pr_content_loading(PrContentPreference::AutoShowImages, false)
                                .unwrap();
                        }
                        "provider" => service.set_github_enabled(false).unwrap(),
                        "generation" => service.pull_request_details.forget(Github),
                        "body" => cache(&service, &pr, "edited comment"),
                        "list" => list(&service, Github, vec![]),
                        _ => unreachable!(),
                    });
                    let mut io = ImageIo::default();
                    if boundary == "dns" {
                        io.after_dns = action;
                    } else {
                        io.after_get = action;
                    }
                    let io = Arc::new(io);
                    assert_eq!(
                        image(&svc, &reference, io.clone()).await,
                        PullRequestContentImageOutcome::Stale,
                        "{boundary}/{revoke}"
                    );
                    assert_eq!(
                        io.calls.load(Ordering::Acquire),
                        usize::from(boundary == "bytes")
                    );
                }
            }
        }

        #[tokio::test]
        async fn content_image_service_toggles_do_not_reset_cooldowns_or_provider_limits() {
            let (_cfg, svc, _, reference) = serving_acme();
            svc.set_pr_content_loading(PrContentPreference::AutoShowImages, true)
                .await
                .unwrap();
            cache(&svc, &reference, BODY);
            let io = Arc::new(ImageIo {
                status: 429,
                ..ImageIo::default()
            });
            let outcome = image(&svc, &reference, io.clone()).await;
            assert_eq!(
                outcome,
                PullRequestContentImageOutcome::Failed {
                    reason: ContentImageFailure::Deferred,
                    until_unix: Some(READ_AT + 60),
                }
            );
            let limits = (
                svc.github_limits.deadlines(),
                svc.bitbucket_limits.deadlines(),
            );
            for enabled in [false, true] {
                svc.set_pr_content_loading(PrContentPreference::AutoShowImages, enabled)
                    .await
                    .unwrap();
                svc.set_github_enabled(enabled).unwrap();
            }
            svc.set_github_token(String::new()).unwrap();
            cache(&svc, &reference, BODY);
            assert_eq!(image(&svc, &reference, io.clone()).await, outcome);
            assert_eq!(io.calls.load(Ordering::Acquire), 1);
            assert_eq!(
                (
                    svc.github_limits.deadlines(),
                    svc.bitbucket_limits.deadlines()
                ),
                limits
            );
        }
    }

    /// How many reads `io` has seen begin: a GitHub read begins with its
    /// query, the only POST.
    fn reads(io: &FakeIo) -> usize {
        io.requests()
            .iter()
            .filter(|request| request.starts_with("POST "))
            .count()
    }

    /// `pull-request-viewer`: *A pull request outside the snapshot spends
    /// nothing*, on either provider, a manual refresh included.
    #[tokio::test]
    async fn a_reference_in_no_snapshot_sends_nothing_and_answers_not_listed() {
        for provider in [Github, Bitbucket] {
            let (_cfg, svc, io) = serving(
                provider,
                vec![listed_pull_request(provider, "acme/api", 42)],
            );
            for unlisted in [
                pull_request(provider, "acme", "api", 43),
                pull_request(provider, "acme", "web", 42),
            ] {
                for manual in [false, true] {
                    assert_eq!(
                        ask(&svc, &unlisted, manual, false, &io).await,
                        PullRequestDetailOutcome::NotListed,
                        "{unlisted:?}"
                    );
                }
            }
            assert!(io.requests().is_empty(), "{provider:?}");
        }
    }

    /// `pull-request-viewer`: *A pull request that left the list keeps its
    /// last detail*.
    #[tokio::test]
    async fn a_pull_request_that_left_its_list_keeps_its_detail_marked_no_longer_listed() {
        let (_cfg, svc, io, acme) = serving_acme();
        let read = detail(ask(&svc, &acme, false, false, &io).await);
        assert!(!read.no_longer_listed);
        let sent = io.requests().len();

        list(&svc, Github, Vec::new());
        io.set_now(READ_AT + 3_600);
        let kept = detail(ask(&svc, &acme, true, false, &io).await);
        assert!(kept.no_longer_listed);
        assert_eq!(
            PullRequestDetail {
                no_longer_listed: false,
                ..kept
            },
            read
        );
        assert_eq!(io.requests().len(), sent, "no request");
    }

    /// `pull-request-viewer`: *A cache-only call answers whatever the
    /// entry's age*, and with nothing cached answers not cached.
    #[tokio::test]
    async fn a_cache_only_call_answers_a_five_minute_old_detail_and_sends_nothing() {
        let (_cfg, svc, io, acme) = serving_acme();
        assert_eq!(
            ask(&svc, &acme, false, true, &io).await,
            PullRequestDetailOutcome::NotCached
        );
        assert!(io.requests().is_empty());

        detail(ask(&svc, &acme, false, false, &io).await);
        let sent = io.requests().len();
        io.set_now(READ_AT + 300);
        for manual in [false, true] {
            let cached = detail(ask(&svc, &acme, manual, true, &io).await);
            assert_eq!(cached.read_at_unix, READ_AT);
            assert!(!cached.no_longer_listed);
        }
        assert_eq!(io.requests().len(), sent, "nothing sent");

        list(&svc, Github, Vec::new());
        assert!(detail(ask(&svc, &acme, false, true, &io).await).no_longer_listed);
        let elsewhere = pull_request(Github, "acme", "api", 7);
        assert_eq!(
            ask(&svc, &elsewhere, false, true, &io).await,
            PullRequestDetailOutcome::NotCached
        );
    }

    /// `pull-request-viewer`: *A listed pull request is read through its
    /// row*: `ACME/Api` asked of a row spelt `acme/api` sends requests naming
    /// `acme/api`, on either provider, and the detail is spelt as the row.
    #[tokio::test]
    async fn a_reference_spelt_otherwise_is_read_through_the_rows_spelling() {
        let (_cfg, svc, io) = serving(Github, vec![listed_pull_request(Github, "acme/api", 42)]);
        let read = detail(
            ask(
                &svc,
                &pull_request(Github, "ACME", "Api", 42),
                false,
                false,
                &io,
            )
            .await,
        );
        let requests = io.requests();
        assert_eq!(requests.len(), 2, "{requests:?}");
        let body = requests[0]
            .strip_prefix("POST https://api.github.com/graphql ")
            .expect("the query first");
        let body: serde_json::Value = serde_json::from_str(body).unwrap();
        assert_eq!(
            body["variables"],
            serde_json::json!({ "owner": "acme", "name": "api", "number": 42 })
        );
        assert_eq!(
            requests[1],
            "GET https://api.github.com/repos/acme/api/pulls/42/files?per_page=50&page=1"
        );
        assert_eq!(
            (read.reference.owner.as_str(), read.reference.repo.as_str()),
            ("acme", "api")
        );

        let (_cfg, svc, io) = serving(
            Bitbucket,
            vec![listed_pull_request(Bitbucket, "acme/api", 7)],
        );
        let read = detail(
            ask(
                &svc,
                &pull_request(Bitbucket, "Acme", "API", 7),
                false,
                false,
                &io,
            )
            .await,
        );
        assert_eq!(
            io.requests()[0],
            "GET https://api.bitbucket.org/2.0/repositories/acme/api/pullrequests/7"
        );
        assert_eq!(io.requests().len(), 5);
        assert_eq!(
            (read.reference.owner.as_str(), read.reference.repo.as_str()),
            ("acme", "api")
        );
        assert_eq!(read.head_commit, fake::HEAD);
    }

    /// `bitbucket-pull-requests`: *A failed detail read is reported* — a read
    /// whose request times out writes one line to standard error, through the
    /// read's I/O, naming the pull request by its template; a read that
    /// succeeds writes none.
    #[tokio::test]
    async fn a_failed_bitbucket_detail_read_writes_one_line() {
        let web = pull_request(Bitbucket, "acme", "web", 7);
        let (_cfg, svc, io) = serving(
            Bitbucket,
            vec![listed_pull_request(Bitbucket, "acme/web", 7)],
        );
        detail(ask(&svc, &web, false, false, &io).await);
        assert!(io.reported().is_empty(), "{:?}", io.reported());

        let (_cfg, svc, io) = serving(
            Bitbucket,
            vec![listed_pull_request(Bitbucket, "acme/web", 7)],
        );
        io.fail_bitbucket(crate::usage_http::TransportFailure {
            reason: crate::usage_http::UnavailableReason::Timeout,
            message: Some("timeout: global".to_string()),
        });
        assert_eq!(
            ask(&svc, &web, false, false, &io).await,
            PullRequestDetailOutcome::Transient
        );
        assert_eq!(io.requests().len(), 1, "the read stops at its failure");
        assert_eq!(
            io.reported(),
            [
                "specforge: bitbucket: GET /2.0/repositories/{workspace}/{repo}/pullrequests/{id} \
              failed: timeout (timeout: global)"
            ]
        );
    }

    /// `pull-request-viewer`: *A disabled provider serves nothing*: its
    /// cached detail is dropped, and every reference is refused, cache-only
    /// calls and withheld files included, until it is enabled again with
    /// nothing cached.
    #[tokio::test]
    async fn a_disabled_provider_refuses_every_reference_cache_only_calls_included() {
        for provider in [Github, Bitbucket] {
            let (_cfg, svc, io) = serving(
                provider,
                vec![listed_pull_request(provider, "acme/api", 42)],
            );
            let acme = pull_request(provider, "acme", "api", 42);
            let read = detail(ask(&svc, &acme, false, false, &io).await);
            let path = read.files[0].new_path.clone().unwrap();
            let set_enabled = |enabled| match provider {
                Github => svc.set_github_enabled(enabled),
                Bitbucket => svc.set_bitbucket_enabled(enabled),
            };
            set_enabled(false).unwrap();
            let sent = io.requests().len();
            for reference in [acme.clone(), pull_request(provider, "acme", "api", 7)] {
                for (manual, cached_only) in
                    [(false, false), (true, false), (false, true), (true, true)]
                {
                    assert_eq!(
                        ask(&svc, &reference, manual, cached_only, &io).await,
                        PullRequestDetailOutcome::Refused,
                        "{reference:?}, manual {manual}, cached only {cached_only}"
                    );
                }
            }
            assert_eq!(
                svc.pull_request_file_with(&acme, &path, fake::HEAD, fake::BASE, io.clone())
                    .await,
                PullRequestFileOutcome::Failed {
                    reason: FileReadFailure::Refused,
                    until_unix: None,
                }
            );
            assert_eq!(io.requests().len(), sent, "nothing sent");

            set_enabled(true).unwrap();
            assert_eq!(
                ask(&svc, &acme, false, true, &io).await,
                PullRequestDetailOutcome::NotCached,
                "dropped when it was switched off"
            );
        }
    }

    /// `pull-request-viewer`: *A credential saved mid-read discards the
    /// read*: it sends no further request, caches and returns nothing, and
    /// BitBucket's cached details are dropped at once.
    #[tokio::test]
    async fn a_bitbucket_credential_saved_between_two_requests_ends_the_read() {
        let (_cfg, svc, io) = serving(
            Bitbucket,
            vec![
                listed_pull_request(Bitbucket, "acme/api", 7),
                listed_pull_request(Bitbucket, "acme/api", 8),
            ],
        );
        let (cached, reading) = (
            pull_request(Bitbucket, "acme", "api", 7),
            pull_request(Bitbucket, "acme", "api", 8),
        );
        detail(ask(&svc, &cached, false, false, &io).await);
        let sent = io.requests().len();
        let saver = svc.clone();
        io.before_request(move |number| {
            if number == sent + 1 {
                saver
                    .set_bitbucket_credentials("ada".to_string(), "new-token".to_string())
                    .unwrap();
            }
        });

        assert_eq!(
            ask(&svc, &reading, false, false, &io).await,
            PullRequestDetailOutcome::Transient
        );
        assert_eq!(io.requests().len(), sent + 1, "no further request");
        for reference in [&reading, &cached] {
            assert_eq!(
                ask(&svc, reference, false, true, &io).await,
                PullRequestDetailOutcome::NotCached,
                "{reference:?}"
            );
        }
    }

    /// `github-pull-requests`: *Disabling stops a detail read between
    /// requests*: it sends no further request, and is refused.
    #[tokio::test]
    async fn disabling_github_between_two_requests_refuses_the_read() {
        let (_cfg, svc, io, acme) = serving_acme();
        let disabler = svc.clone();
        io.before_request(move |number| {
            if number == 1 {
                disabler.set_github_enabled(false).unwrap();
            }
        });
        assert_eq!(
            ask(&svc, &acme, false, false, &io).await,
            PullRequestDetailOutcome::Refused
        );
        assert_eq!(io.requests().len(), 1);
    }

    /// A flag written straight to the settings, as the transports' commands
    /// still write it, stops a read between two requests too: the read
    /// checks the flag itself, not only the credential generation, which
    /// this write leaves where it was.
    #[tokio::test]
    async fn a_flag_switched_off_in_the_settings_mid_read_stops_it() {
        let (_cfg, svc, io, acme) = serving_acme();
        let settings = svc.settings.clone();
        io.before_request(move |number| {
            if number == 1 {
                settings.set_github_enabled(false).unwrap();
            }
        });
        assert_eq!(
            ask(&svc, &acme, false, false, &io).await,
            PullRequestDetailOutcome::Refused
        );
        assert_eq!(io.requests().len(), 1);
        assert_eq!(svc.pull_request_details.generation(Github), 0);
    }

    /// No credential is a credential problem, and nothing is sent.
    #[tokio::test]
    async fn without_a_credential_a_read_is_unauthenticated_and_sends_nothing() {
        for provider in [Github, Bitbucket] {
            let (_cfg, svc, io) = serving(
                provider,
                vec![listed_pull_request(provider, "acme/api", 42)],
            );
            io.withhold_credentials();
            let acme = pull_request(provider, "acme", "api", 42);
            assert_eq!(
                ask(&svc, &acme, false, false, &io).await,
                PullRequestDetailOutcome::Unauthenticated
            );
            assert!(io.requests().is_empty());
        }
    }

    /// `pull-request-viewer`: *A poller's rate limit holds back detail
    /// reads*: a deferred read sends nothing, names when a read becomes
    /// possible, and carries any cached detail; at the deadline it reads.
    #[tokio::test]
    async fn a_held_deadline_defers_a_read_and_carries_the_cached_detail() {
        let (_cfg, svc, io) = serving(
            Bitbucket,
            vec![listed_pull_request(Bitbucket, "acme/api", 7)],
        );
        let acme = pull_request(Bitbucket, "acme", "api", 7);
        svc.bitbucket_limits.rate_limited(Some(600), READ_AT);
        assert_eq!(
            ask(&svc, &acme, false, false, &io).await,
            PullRequestDetailOutcome::Deferred {
                until_unix: READ_AT + 600,
                detail: None,
            }
        );
        assert!(io.requests().is_empty());

        io.set_now(READ_AT + 600);
        let read = detail(ask(&svc, &acme, false, false, &io).await);
        svc.bitbucket_limits.rate_limited(Some(600), READ_AT + 600);
        io.set_now(READ_AT + 700);
        assert_eq!(
            ask(&svc, &acme, false, false, &io).await,
            PullRequestDetailOutcome::Deferred {
                until_unix: READ_AT + 1_200,
                detail: Some(Box::new(read)),
            }
        );
    }

    // ------------------------------------------------- the cache, through the service

    /// `pull-request-viewer`: *A quick reopen sends nothing*.
    #[tokio::test]
    async fn a_reopen_twenty_seconds_after_a_read_sends_nothing() {
        let (_cfg, svc, io, acme) = serving_acme();
        detail(ask(&svc, &acme, false, false, &io).await);
        io.set_now(READ_AT + 20);
        assert_eq!(
            detail(ask(&svc, &acme, false, false, &io).await).read_at_unix,
            READ_AT
        );
        assert_eq!(reads(&io), 1);
    }

    #[tokio::test]
    async fn an_entry_sixty_seconds_old_reads_again_and_one_fifty_nine_seconds_old_does_not() {
        let (_cfg, svc, io, acme) = serving_acme();
        detail(ask(&svc, &acme, false, false, &io).await);
        io.set_now(READ_AT + 59);
        detail(ask(&svc, &acme, false, false, &io).await);
        assert_eq!(reads(&io), 1);
        io.set_now(READ_AT + 60);
        assert_eq!(
            detail(ask(&svc, &acme, false, false, &io).await).read_at_unix,
            READ_AT + 60
        );
        assert_eq!(reads(&io), 2);
    }

    /// `pull-request-viewer`: *A changed row brings a read*.
    #[tokio::test]
    async fn a_changed_checks_signature_reads_again() {
        let (_cfg, svc, io, acme) = serving_acme();
        detail(ask(&svc, &acme, false, false, &io).await);
        let mut failing = listed_pull_request(Github, "acme/api", 42);
        failing.checks = Some(ChecksState::Failing);
        list(&svc, Github, vec![failing]);
        io.set_now(READ_AT + 1);
        detail(ask(&svc, &acme, false, false, &io).await);
        assert_eq!(reads(&io), 2);
    }

    /// `pull-request-viewer`: *Manual refreshes are bounded per pull
    /// request*.
    #[tokio::test]
    async fn manual_refreshes_ten_seconds_apart_send_one_read() {
        let (_cfg, svc, io, acme) = serving_acme();
        detail(ask(&svc, &acme, true, false, &io).await);
        io.set_now(READ_AT + 10);
        detail(ask(&svc, &acme, true, false, &io).await);
        assert_eq!(reads(&io), 1);
    }

    /// `pull-request-viewer`: *A manual read of a stale entry starts the
    /// bound*.
    #[tokio::test]
    async fn a_manual_refresh_of_a_seventy_second_old_entry_reads_and_one_ten_seconds_later_does_not(
    ) {
        let (_cfg, svc, io, acme) = serving_acme();
        detail(ask(&svc, &acme, false, false, &io).await);
        io.set_now(READ_AT + 70);
        detail(ask(&svc, &acme, true, false, &io).await);
        assert_eq!(reads(&io), 2);
        io.set_now(READ_AT + 80);
        detail(ask(&svc, &acme, true, false, &io).await);
        assert_eq!(reads(&io), 2);
    }

    #[tokio::test]
    async fn a_manual_refresh_thirty_seconds_after_the_last_manual_read_reads_and_twenty_nine_does_not(
    ) {
        let (_cfg, svc, io, acme) = serving_acme();
        detail(ask(&svc, &acme, true, false, &io).await);
        io.set_now(READ_AT + 29);
        detail(ask(&svc, &acme, true, false, &io).await);
        assert_eq!(reads(&io), 1);
        io.set_now(READ_AT + 30);
        detail(ask(&svc, &acme, true, false, &io).await);
        assert_eq!(reads(&io), 2);
    }

    /// `pull-request-viewer`: *The cache keeps the 32 most recently used*.
    #[tokio::test]
    async fn a_thirty_third_read_drops_the_least_recently_used_detail() {
        let rows = (1..=33)
            .map(|id| listed_pull_request(Github, "acme/api", id))
            .collect();
        let (_cfg, svc, io) = serving(Github, rows);
        let numbered = |number| pull_request(Github, "acme", "api", number);
        for number in 1..=32 {
            detail(ask(&svc, &numbered(number), false, false, &io).await);
        }
        for number in 1..=32 {
            detail(ask(&svc, &numbered(number), false, true, &io).await);
        }
        detail(ask(&svc, &numbered(33), false, false, &io).await);
        assert_eq!(
            ask(&svc, &numbered(1), false, true, &io).await,
            PullRequestDetailOutcome::NotCached
        );
        for number in 2..=33 {
            detail(ask(&svc, &numbered(number), false, true, &io).await);
        }
    }

    /// `pull-request-viewer`: *Two presentations share one read*.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn two_concurrent_asks_for_one_reference_send_one_read() {
        let (_cfg, svc, io, acme) = serving_acme();
        let (entered, entered_rx) = std::sync::mpsc::channel();
        let (release, released) = std::sync::mpsc::channel::<()>();
        io.before_request(move |number| {
            if number == 1 {
                entered.send(()).unwrap();
                released.recv().unwrap();
            }
        });
        let asking = || {
            let (svc, io, acme) = (svc.clone(), io.clone(), acme.clone());
            tokio::spawn(async move { ask(&svc, &acme, false, false, &io).await })
        };
        let first = asking();
        entered_rx
            .recv_timeout(Duration::from_secs(10))
            .expect("the first read sends");
        let second = asking();
        tokio::time::timeout(Duration::from_secs(10), async {
            while svc.pull_request_details.waiting(&acme.key()) < 2 {
                tokio::task::yield_now().await;
            }
        })
        .await
        .expect("both asks wait on the one read");
        release.send(()).unwrap();

        let joined = tokio::time::timeout(Duration::from_secs(10), async {
            (first.await.unwrap(), second.await.unwrap())
        })
        .await
        .expect("both asks are answered");
        assert_eq!(detail(joined.0), detail(joined.1));
        assert_eq!(reads(&io), 1);
    }

    // ------------------------------------------------- withheld files

    /// `pull-request-viewer`: *A withheld file is served from the cache*.
    #[tokio::test]
    async fn a_withheld_file_is_served_from_the_cache_with_no_request() {
        let (_cfg, svc, io, acme) = serving_acme();
        let read = detail(ask(&svc, &acme, false, false, &io).await);
        let big = read
            .files
            .iter()
            .find(|file| file.new_path.as_deref() == Some("big.rs"))
            .unwrap();
        assert_eq!(big.content, DiffContent::Withheld);
        let sent = io.requests().len();
        io.before_request(|_| panic!("a withheld file is served with no request"));

        let served = file_of(
            svc.pull_request_file(&acme, "big.rs", fake::HEAD, fake::BASE)
                .await,
        );
        let DiffContent::Hunks { hunks } = &served.content else {
            panic!("its hunks, got {:?}", served.content);
        };
        assert_eq!(hunks[0].lines.len(), 600);
        assert_eq!(served.additions, Some(600));
        assert_eq!(io.requests().len(), sent);
    }

    /// `pull-request-viewer`: *A withheld-file request after a push is
    /// refused*, as is one against another base or for an unknown path.
    #[tokio::test]
    async fn a_withheld_file_asked_at_another_commit_is_refused() {
        let (_cfg, svc, io, acme) = serving_acme();
        detail(ask(&svc, &acme, false, false, &io).await);
        let pushed = "3333333333333333333333333333333333333333";
        let uncached = pull_request(Github, "acme", "api", 7);
        for (reference, path, head, base) in [
            (&acme, "big.rs", pushed, fake::BASE),
            (&acme, "big.rs", fake::HEAD, pushed),
            (&acme, "missing.rs", fake::HEAD, fake::BASE),
            (&uncached, "big.rs", fake::HEAD, fake::BASE),
        ] {
            assert_eq!(
                svc.pull_request_file(reference, path, head, base).await,
                PullRequestFileOutcome::Changed,
                "{reference:?} {path} {head} {base}"
            );
        }
    }

    /// The file a load answers, which must be one.
    fn file_of(outcome: PullRequestFileOutcome) -> DiffFile {
        match outcome {
            PullRequestFileOutcome::File { file } => file,
            other => panic!("expected a file, got {other:?}"),
        }
    }

    /// The hunks of a file a load answers.
    fn hunks_of(outcome: PullRequestFileOutcome) -> Vec<openspec_core::Hunk> {
        match file_of(outcome).content {
            DiffContent::Hunks { hunks } => hunks,
            other => panic!("expected hunks, got {other:?}"),
        }
    }

    /// A service listing `acme/api#42`, whose GitHub files include `page.tsx`,
    /// modified and sent without its patch, read once so its detail is cached.
    async fn serving_a_patchless_page() -> (
        tempfile::TempDir,
        AppService,
        Arc<FakeIo>,
        PullRequestReference,
    ) {
        let (cfg, svc, io, acme) = serving_acme();
        io.push(|pushed| {
            fake::patchless(
                pushed,
                "page.tsx",
                "modified",
                Some(b"a\nb\nc\n"),
                Some(b"a\nB\nc\n"),
            )
        });
        let read = detail(ask(&svc, &acme, false, false, &io).await);
        let page = read
            .files
            .iter()
            .find(|file| file.new_path.as_deref() == Some("page.tsx"))
            .unwrap();
        assert_eq!(
            page.content,
            DiffContent::Withheld,
            "withheld, not too large"
        );
        (cfg, svc, io, acme)
    }

    async fn load(
        svc: &AppService,
        reference: &PullRequestReference,
        path: &str,
        io: &Arc<FakeIo>,
    ) -> PullRequestFileOutcome {
        svc.pull_request_file_with(reference, path, fake::HEAD, fake::BASE, io.clone())
            .await
    }

    /// `pull-request-viewer`: *A patchless file with lines is read on
    /// request*, *A file read is read once and kept*.
    #[tokio::test]
    async fn a_file_sent_without_its_patch_is_read_once_and_kept() {
        let (_cfg, svc, io, acme) = serving_a_patchless_page().await;
        let sent = io.requests().len();
        let hunks = hunks_of(load(&svc, &acme, "page.tsx", &io).await);
        let changed: Vec<_> = hunks[0]
            .lines
            .iter()
            .map(|line| (line.kind, line.text.as_str()))
            .collect();
        assert_eq!(
            changed,
            [
                (openspec_core::LineKind::Context, "a"),
                (openspec_core::LineKind::Removed, "b"),
                (openspec_core::LineKind::Added, "B"),
                (openspec_core::LineKind::Context, "c"),
            ]
        );
        let api = "https://api.github.com/repos/acme/api";
        assert_eq!(
            io.requests()[sent..],
            [
                format!(
                    "GET {api}/compare/{}...{}?per_page=1",
                    fake::BASE,
                    fake::HEAD
                ),
                format!("GET {api}/contents/page.tsx?ref={}", fake::MERGE_BASE),
                format!("GET {api}/contents/page.tsx?ref={}", fake::HEAD),
            ]
        );
        io.before_request(|_| panic!("a file read once is kept"));
        assert_eq!(hunks_of(load(&svc, &acme, "page.tsx", &io).await), hunks);
    }

    /// `pull-request-viewer`: *The merge base is read once per detail*, *An
    /// added file reads only its new version*.
    #[tokio::test]
    async fn a_second_file_sends_no_compare_and_an_added_one_reads_its_new_version_only() {
        let (_cfg, svc, io, acme) = serving_a_patchless_page().await;
        io.push(|pushed| fake::patchless(pushed, "new.tsx", "added", None, Some(b"x\n")));
        detail(ask(&svc, &acme, true, false, &io).await);
        hunks_of(load(&svc, &acme, "page.tsx", &io).await);
        let sent = io.requests().len();
        let hunks = hunks_of(load(&svc, &acme, "new.tsx", &io).await);
        assert_eq!(hunks[0].lines.len(), 1);
        assert_eq!(
            io.requests()[sent..],
            [format!(
                "GET https://api.github.com/repos/acme/api/contents/new.tsx?ref={}",
                fake::HEAD
            )]
        );
    }

    /// `pull-request-viewer`: *A rate-limited file read sets the REST
    /// deadline*; and while it holds, a load sends nothing.
    #[tokio::test]
    async fn a_rate_limited_version_defers_the_load_and_sets_the_rest_deadline() {
        let (_cfg, svc, io, acme) = serving_a_patchless_page().await;
        io.push(|pushed| pushed.contents_status = 429);
        let outcome = load(&svc, &acme, "page.tsx", &io).await;
        let PullRequestFileOutcome::Failed {
            reason: FileReadFailure::Deferred,
            until_unix: Some(until),
        } = outcome
        else {
            panic!("deferred, got {outcome:?}");
        };
        assert!(until > READ_AT);
        assert_eq!(svc.github_limits.deadlines().held_until(), until);
        let sent = io.requests().len();
        assert_eq!(load(&svc, &acme, "page.tsx", &io).await, outcome);
        assert_eq!(io.requests().len(), sent, "nothing sent while it holds");
    }

    /// `pull-request-viewer`: *A file read counts against the budget*.
    #[tokio::test]
    async fn a_spent_budget_defers_a_file_read_without_a_request() {
        use crate::pull_request_limits::{admit_or_fail, Admission};
        let (_cfg, svc, io, acme) = serving_a_patchless_page().await;
        let limits = &svc.github_limits;
        let Admission::Admitted(read) = admit_or_fail(limits, true, READ_AT) else {
            panic!("an idle provider admits a read");
        };
        while limits.spent(READ_AT) < limits.budget() {
            read.request(READ_AT).unwrap();
        }
        drop(read);
        let sent = io.requests().len();
        assert!(matches!(
            load(&svc, &acme, "page.tsx", &io).await,
            PullRequestFileOutcome::Failed {
                reason: FileReadFailure::Deferred,
                until_unix: Some(_),
            }
        ));
        assert_eq!(io.requests().len(), sent);
    }

    /// A version GitHub no longer has is unavailable, and nothing is kept, so
    /// a later load asks again.
    #[tokio::test]
    async fn a_missing_version_is_unavailable() {
        let (_cfg, svc, io, acme) = serving_a_patchless_page().await;
        io.push(|pushed| pushed.versions.clear());
        assert_eq!(
            load(&svc, &acme, "page.tsx", &io).await,
            PullRequestFileOutcome::Failed {
                reason: FileReadFailure::Unavailable,
                until_unix: None,
            }
        );
        let sent = io.requests().len();
        load(&svc, &acme, "page.tsx", &io).await;
        assert!(io.requests().len() > sent, "asked again");
    }

    /// `pull-request-viewer`: *Credential changes*, for a file read: a
    /// credential saved between its requests ends it, keeping nothing.
    #[tokio::test]
    async fn a_credential_saved_mid_file_read_keeps_nothing() {
        let (_cfg, svc, io, acme) = serving_a_patchless_page().await;
        let saver = svc.clone();
        let sent = io.requests().len();
        io.before_request(move |number| {
            if number == sent + 2 {
                saver.set_github_token("ghp_another".to_string()).unwrap();
            }
        });
        assert_eq!(
            load(&svc, &acme, "page.tsx", &io).await,
            PullRequestFileOutcome::Failed {
                reason: FileReadFailure::Transient,
                until_unix: None,
            }
        );
        assert_eq!(io.requests().len(), sent + 2, "nothing sent after the save");
        assert_eq!(
            load(&svc, &acme, "page.tsx", &io).await,
            PullRequestFileOutcome::Changed,
            "the save dropped the cached detail"
        );
    }

    /// `github-pull-requests`: *A pull request outside the snapshot is not
    /// read*, for a file read: a pull request that left its list keeps its
    /// cached detail, and its file read sends nothing.
    #[tokio::test]
    async fn a_file_read_goes_only_to_a_listed_pull_request() {
        let (_cfg, svc, io, acme) = serving_a_patchless_page().await;
        list(&svc, Github, Vec::new());
        let sent = io.requests().len();
        assert_eq!(
            load(&svc, &acme, "page.tsx", &io).await,
            PullRequestFileOutcome::Failed {
                reason: FileReadFailure::Unavailable,
                until_unix: None,
            }
        );
        assert_eq!(io.requests().len(), sent);
    }

    // ------------------------------------------------------------ image reads

    const PNG: &[u8] = include_bytes!("../../openspec-core/tests/fixtures/images/three-by-two.png");
    const GIF: &[u8] =
        include_bytes!("../../openspec-core/tests/fixtures/images/three-by-two-87a.gif");

    async fn see(
        svc: &AppService,
        reference: &PullRequestReference,
        path: &str,
        io: &Arc<FakeIo>,
    ) -> PullRequestImageOutcome {
        svc.pull_request_file_image_with(reference, path, fake::HEAD, fake::BASE, io.clone())
            .await
    }

    /// A service listing `provider`'s `acme/api#42`, whose files include
    /// `icons/app.png`, modified from a PNG to a GIF, and `icons/new.png`,
    /// added, read once so its detail is cached.
    async fn serving_images(
        provider: PullRequestProvider,
    ) -> (
        tempfile::TempDir,
        AppService,
        Arc<FakeIo>,
        PullRequestReference,
    ) {
        let (cfg, svc, io) = serving(
            provider,
            vec![listed_pull_request(provider, "acme/api", 42)],
        );
        io.push(|pushed| {
            fake::image(pushed, "icons/app.png", "modified", Some(PNG), Some(GIF));
            fake::image(pushed, "icons/new.png", "added", None, Some(PNG));
        });
        let acme = pull_request(provider, "acme", "api", 42);
        let read = detail(ask(&svc, &acme, false, false, &io).await);
        let paths: Vec<_> = read
            .files
            .iter()
            .filter_map(|f| f.new_path.as_deref())
            .collect();
        assert!(paths.contains(&"icons/app.png"), "{paths:?}");
        (cfg, svc, io, acme)
    }

    fn images(old: ImageSide, new: ImageSide) -> PullRequestImageOutcome {
        PullRequestImageOutcome::Images { old, new }
    }

    fn image_failed(reason: FileReadFailure) -> PullRequestImageOutcome {
        PullRequestImageOutcome::Failed {
            reason,
            until_unix: None,
        }
    }

    /// `pull-request-viewer`: *A GitHub image read sends at most three
    /// requests*, *The service keeps no bytes*: the compare and both contents
    /// GETs once, then only the contents GETs.
    #[tokio::test]
    async fn a_github_image_read_sends_three_requests_and_then_two() {
        let (_cfg, svc, io, acme) = serving_images(Github).await;
        let api = "https://api.github.com/repos/acme/api";
        let contents = |commit: &str| format!("GET {api}/contents/icons/app.png?ref={commit}");
        let sent = io.requests().len();
        let both = images(ImageSide::of(PNG), ImageSide::of(GIF));
        assert_eq!(see(&svc, &acme, "icons/app.png", &io).await, both);
        assert_eq!(
            io.requests()[sent..],
            [
                format!(
                    "GET {api}/compare/{}...{}?per_page=1",
                    fake::BASE,
                    fake::HEAD
                ),
                contents(fake::MERGE_BASE),
                contents(fake::HEAD),
            ]
        );
        let sent = io.requests().len();
        assert_eq!(see(&svc, &acme, "icons/app.png", &io).await, both);
        assert_eq!(
            io.requests()[sent..],
            [contents(fake::MERGE_BASE), contents(fake::HEAD)]
        );
    }

    /// `pull-request-viewer`: *A merge base already learned is reused*, by a
    /// file read of the same detail; and *An added image reads only its new
    /// version*.
    #[tokio::test]
    async fn an_image_read_reuses_a_file_reads_merge_base_and_an_added_one_reads_once() {
        let (_cfg, svc, io, acme) = serving_a_patchless_page().await;
        io.push(|pushed| fake::image(pushed, "icons/new.png", "added", None, Some(PNG)));
        detail(ask(&svc, &acme, true, false, &io).await);
        hunks_of(load(&svc, &acme, "page.tsx", &io).await);
        let sent = io.requests().len();
        assert_eq!(
            see(&svc, &acme, "icons/new.png", &io).await,
            images(ImageSide::Absent, ImageSide::of(PNG))
        );
        assert_eq!(
            io.requests()[sent..],
            [format!(
                "GET https://api.github.com/repos/acme/api/contents/icons/new.png?ref={}",
                fake::HEAD
            )]
        );
    }

    /// `pull-request-viewer`: *A BitBucket image read reads the merge base and
    /// both versions*, all to `api.bitbucket.org`, and then no `merge-base`.
    #[tokio::test]
    async fn a_bitbucket_image_read_reads_the_merge_base_and_both_versions() {
        let (_cfg, svc, io, acme) = serving_images(Bitbucket).await;
        let api = "https://api.bitbucket.org/2.0/repositories/acme/api";
        let src = |commit: &str| format!("GET {api}/src/{commit}/icons/app.png");
        let sent = io.requests().len();
        let both = images(ImageSide::of(PNG), ImageSide::of(GIF));
        assert_eq!(see(&svc, &acme, "icons/app.png", &io).await, both);
        assert_eq!(
            io.requests()[sent..],
            [
                format!("GET {api}/merge-base/{}..{}", fake::HEAD, fake::BASE),
                src(fake::MERGE_BASE),
                src(fake::HEAD),
            ]
        );
        let sent = io.requests().len();
        assert_eq!(see(&svc, &acme, "icons/app.png", &io).await, both);
        assert_eq!(
            io.requests()[sent..],
            [src(fake::MERGE_BASE), src(fake::HEAD)]
        );
    }

    /// `pull-request-viewer`: *A BitBucket redirect is not followed*: the read
    /// answers `redirected` and requests nothing more.
    #[tokio::test]
    async fn a_bitbucket_redirect_answers_redirected_and_requests_nothing_more() {
        let (_cfg, svc, io, acme) = serving_images(Bitbucket).await;
        io.push(|pushed| pushed.contents_status = 302);
        let sent = io.requests().len();
        assert_eq!(
            see(&svc, &acme, "icons/app.png", &io).await,
            image_failed(FileReadFailure::Redirected)
        );
        let requests = &io.requests()[sent..];
        assert_eq!(
            requests.len(),
            2,
            "the merge base and one version: {requests:?}"
        );
        assert!(requests[1].contains("/src/"), "{requests:?}");
    }

    /// Spends the hourly budget of `limits` through one admitted read, which
    /// then ends.
    fn spend_budget<D: crate::pull_request_limits::Deadlines>(
        limits: &crate::pull_request_limits::ProviderLimits<D>,
    ) {
        use crate::pull_request_limits::{admit_or_fail, Admission};
        let Admission::Admitted(read) = admit_or_fail(limits, true, READ_AT) else {
            panic!("an idle provider admits a read");
        };
        while limits.spent(READ_AT) < limits.budget() {
            read.request(READ_AT).unwrap();
        }
    }

    /// `pull-request-viewer`: *An image read counts against the budget*, on
    /// either provider.
    #[tokio::test]
    async fn a_spent_budget_defers_an_image_read_without_a_request() {
        for provider in [Github, Bitbucket] {
            let (_cfg, svc, io, acme) = serving_images(provider).await;
            match provider {
                Github => spend_budget(&svc.github_limits),
                Bitbucket => spend_budget(&svc.bitbucket_limits),
            }
            let sent = io.requests().len();
            let outcome = see(&svc, &acme, "icons/app.png", &io).await;
            assert!(
                matches!(
                    outcome,
                    PullRequestImageOutcome::Failed {
                        reason: FileReadFailure::Deferred,
                        until_unix: Some(_),
                    }
                ),
                "{provider:?}: {outcome:?}"
            );
            assert_eq!(io.requests().len(), sent, "{provider:?}");
        }
    }

    /// A 429 sets GitHub's REST deadline, or BitBucket's shared one, and
    /// defers the read until it.
    #[tokio::test]
    async fn a_rate_limited_version_sets_the_providers_deadline() {
        for provider in [Github, Bitbucket] {
            let (_cfg, svc, io, acme) = serving_images(provider).await;
            io.push(|pushed| pushed.contents_status = 429);
            let outcome = see(&svc, &acme, "icons/app.png", &io).await;
            let PullRequestImageOutcome::Failed {
                reason: FileReadFailure::Deferred,
                until_unix: Some(until),
            } = outcome
            else {
                panic!("{provider:?}: deferred, got {outcome:?}");
            };
            assert!(until > READ_AT, "{provider:?}");
            let held = match provider {
                Github => svc.github_limits.deadlines().held_until(),
                Bitbucket => svc.bitbucket_limits.deadlines().held_until(),
            };
            assert_eq!(held, until, "{provider:?}");
        }
    }

    /// A version the provider no longer has is unavailable, on either
    /// provider; and `pull-request-viewer`: *An image read after a push
    /// answers changed*, with no request.
    #[tokio::test]
    async fn a_missing_version_is_unavailable_and_another_head_is_changed() {
        for provider in [Github, Bitbucket] {
            let (_cfg, svc, io, acme) = serving_images(provider).await;
            io.push(|pushed| pushed.versions.clear());
            assert_eq!(
                see(&svc, &acme, "icons/app.png", &io).await,
                image_failed(FileReadFailure::Unavailable),
                "{provider:?}"
            );
            let sent = io.requests().len();
            let pushed = svc
                .pull_request_file_image_with(
                    &acme,
                    "icons/app.png",
                    "5555555555555555555555555555555555555555",
                    fake::BASE,
                    io.clone(),
                )
                .await;
            assert_eq!(pushed, PullRequestImageOutcome::Changed, "{provider:?}");
            assert_eq!(
                see(&svc, &acme, "icons/none.png", &io).await,
                PullRequestImageOutcome::Changed,
                "{provider:?}"
            );
            assert_eq!(io.requests().len(), sent, "{provider:?}");
        }
    }

    /// `pull-request-viewer`: *Credential changes*, for an image read: a
    /// credential saved between its requests ends it, keeping nothing.
    #[tokio::test]
    async fn a_credential_saved_mid_image_read_keeps_nothing() {
        let (_cfg, svc, io, acme) = serving_images(Github).await;
        let saver = svc.clone();
        let sent = io.requests().len();
        io.before_request(move |number| {
            if number == sent + 2 {
                saver.set_github_token("ghp_another".to_string()).unwrap();
            }
        });
        assert_eq!(
            see(&svc, &acme, "icons/app.png", &io).await,
            image_failed(FileReadFailure::Transient)
        );
        assert_eq!(io.requests().len(), sent + 2, "nothing sent after the save");
        assert_eq!(
            see(&svc, &acme, "icons/app.png", &io).await,
            PullRequestImageOutcome::Changed,
            "the save dropped the cached detail"
        );
    }

    /// `pull-request-viewer`: *The provider's word is not trusted*: HTML text
    /// is refused as not an image.
    #[tokio::test]
    async fn an_image_read_checks_each_version_by_its_bytes() {
        let (_cfg, svc, io, acme) = serving_images(Github).await;
        io.push(|pushed| {
            for (path, _, bytes) in &mut pushed.versions {
                if path == "icons/new.png" {
                    *bytes = b"<!DOCTYPE html><title>Moved</title>".to_vec();
                }
            }
        });
        assert_eq!(
            see(&svc, &acme, "icons/new.png", &io).await,
            images(
                ImageSide::Absent,
                ImageSide::Refused {
                    reason: openspec_core::ImageRefusal::NotImage,
                }
            )
        );
    }

    /// `pull-request-viewer`: *A disabled provider reads no image*; and an
    /// image read goes only to a listed pull request.
    #[tokio::test]
    async fn a_disabled_or_unlisted_provider_reads_no_image() {
        let (_cfg, svc, io, acme) = serving_images(Github).await;
        let sent = io.requests().len();
        list(&svc, Github, Vec::new());
        assert_eq!(
            see(&svc, &acme, "icons/app.png", &io).await,
            image_failed(FileReadFailure::Unavailable)
        );
        svc.settings.set_github_enabled(false).unwrap();
        assert_eq!(
            see(&svc, &acme, "icons/app.png", &io).await,
            image_failed(FileReadFailure::Refused)
        );
        assert_eq!(io.requests().len(), sent);
    }

    // ------------------------------------------------- the provider setters

    /// `github-pull-requests`: *A deadline survives switching the feature off
    /// and on*, through the service's setter: re-enabling inside a 20-minute
    /// GraphQL deadline publishes and announces `unavailable` before it
    /// returns. Enabling with no deadline publishes nothing.
    #[test]
    fn re_enabling_inside_a_deadline_publishes_unavailable_at_once() {
        use crate::github::{GithubRequest, RateLimit};

        let unavailable = |status, rows: usize, stale: bool| {
            status == PullRequestsStatus::Unavailable && rows == 0 && !stale
        };
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let mut events = svc.subscribe();
        svc.set_github_enabled(true).unwrap();
        svc.set_bitbucket_enabled(true).unwrap();
        assert_eq!(
            svc.github_pull_requests(),
            GithubPullRequestsState::disabled()
        );
        assert!(events.try_recv().is_err(), "no deadline, nothing published");

        let deadline = RateLimit {
            delay: Some(1_200),
            secondary: false,
        };
        svc.github_limits
            .rate_limited(GithubRequest::Query, deadline, now_unix());
        svc.bitbucket_limits.rate_limited(Some(1_200), now_unix());
        svc.set_github_enabled(false).unwrap();
        svc.set_bitbucket_enabled(false).unwrap();
        svc.set_github_enabled(true).unwrap();
        let github = svc.github_pull_requests();
        assert!(unavailable(
            github.status,
            github.rows().count(),
            github.stale
        ));
        assert!(matches!(
            events.try_recv(),
            Ok(CacheEvent::GithubPullRequestsUpdated)
        ));
        svc.set_bitbucket_enabled(true).unwrap();
        let bitbucket = svc.bitbucket_pull_requests();
        assert!(unavailable(
            bitbucket.status,
            bitbucket.pull_requests.len(),
            bitbucket.stale
        ));
        assert!(matches!(
            events.try_recv(),
            Ok(CacheEvent::BitbucketPullRequestsUpdated)
        ));
    }

    /// `pull-request-viewer`: *Provider Enabled Flags Stay Current*: each
    /// flag write raises exactly one notice naming the provider and the flag
    /// as written, an unchanged one included; a saved credential raises
    /// none.
    #[test]
    fn each_flag_write_raises_one_notice_naming_the_provider_and_its_flag() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let mut notices = svc.subscribe_notices();
        svc.set_github_enabled(true).unwrap();
        svc.set_github_enabled(true).unwrap();
        svc.set_bitbucket_enabled(false).unwrap();
        svc.set_github_token("ghp_new".to_string()).unwrap();
        svc.set_bitbucket_credentials("ada".to_string(), "ATBB-new".to_string())
            .unwrap();
        svc.set_github_enabled(false).unwrap();
        let mut heard = Vec::new();
        while let Ok(notice) = notices.try_recv() {
            heard.push(notice);
        }
        let changed = |provider, enabled| {
            ServiceNotice::PullRequestProviderChanged(PullRequestProviderChangedPayload {
                provider,
                enabled,
            })
        };
        assert_eq!(
            heard,
            [
                changed(Github, true),
                changed(Github, true),
                changed(Bitbucket, false),
                changed(Github, false),
            ]
        );
        assert_eq!(
            svc.settings.github_config_view().stored_source,
            crate::settings::StoredCredentialSource::Secure
        );
    }

    /// `pull-request-viewer`: *Toggling the provider resets nothing*,
    /// through the service's own setters.
    #[test]
    fn the_service_setters_keep_the_deadlines_and_the_spent_budget() {
        use crate::github::{GithubRequest, RateLimit};
        use crate::pull_request_limits::{admit_or_fail, Admission};

        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let Admission::Admitted(read) = admit_or_fail(&svc.bitbucket_limits, true, READ_AT) else {
            panic!("an idle provider admits a read");
        };
        for _ in 0..svc.bitbucket_limits.budget() {
            read.request(READ_AT).unwrap();
        }
        drop(read);
        svc.bitbucket_limits.rate_limited(Some(600), READ_AT);
        let limit = RateLimit {
            delay: Some(900),
            secondary: true,
        };
        svc.github_limits
            .rate_limited(GithubRequest::Files, limit, READ_AT);
        let limits = |svc: &AppService| {
            (
                svc.bitbucket_limits.deadlines(),
                svc.bitbucket_limits.spent(READ_AT),
                svc.github_limits.deadlines(),
            )
        };
        let before = limits(&svc);

        for enabled in [true, false, true] {
            svc.set_bitbucket_enabled(enabled).unwrap();
            svc.set_github_enabled(enabled).unwrap();
        }
        svc.set_bitbucket_credentials("ada".to_string(), "ATBB-new".to_string())
            .unwrap();
        svc.set_github_token("ghp_new".to_string()).unwrap();
        assert_eq!(limits(&svc), before);
    }

    /// Disabling a provider or saving its credential drops its cached details
    /// at once and advances its credential generation; enabling it does
    /// neither, and the other provider is untouched.
    #[tokio::test]
    async fn disabling_or_saving_a_credential_drops_the_cache_and_advances_the_generation() {
        let (_cfg, svc, io) = serving(Github, vec![listed_pull_request(Github, "acme/api", 42)]);
        svc.settings.set_bitbucket_enabled(true).unwrap();
        list(
            &svc,
            Bitbucket,
            vec![listed_pull_request(Bitbucket, "acme/api", 7)],
        );
        let (on_github, on_bitbucket) = (
            pull_request(Github, "acme", "api", 42),
            pull_request(Bitbucket, "acme", "api", 7),
        );
        let cached = |reference: &PullRequestReference| {
            let (svc, io, reference) = (svc.clone(), io.clone(), reference.clone());
            async move {
                matches!(
                    ask(&svc, &reference, false, true, &io).await,
                    PullRequestDetailOutcome::Detail { .. }
                )
            }
        };
        let generation = |provider| svc.pull_request_details.generation(provider);
        detail(ask(&svc, &on_github, false, false, &io).await);
        detail(ask(&svc, &on_bitbucket, false, false, &io).await);

        svc.set_github_enabled(true).unwrap();
        assert!(cached(&on_github).await, "enabling drops nothing");
        assert_eq!(generation(Github), 0);

        svc.set_github_token("ghp_new".to_string()).unwrap();
        assert!(!cached(&on_github).await);
        assert!(cached(&on_bitbucket).await);
        assert_eq!((generation(Github), generation(Bitbucket)), (1, 0));

        detail(ask(&svc, &on_github, false, false, &io).await);
        svc.set_github_enabled(false).unwrap();
        svc.set_github_enabled(true).unwrap();
        assert!(!cached(&on_github).await);
        assert_eq!(generation(Github), 2);

        svc.set_bitbucket_credentials("ada".to_string(), "ATBB-new".to_string())
            .unwrap();
        assert!(!cached(&on_bitbucket).await);
        assert_eq!(generation(Bitbucket), 1);
        detail(ask(&svc, &on_bitbucket, false, false, &io).await);
        svc.set_bitbucket_enabled(false).unwrap();
        svc.set_bitbucket_enabled(true).unwrap();
        assert!(!cached(&on_bitbucket).await);
        assert_eq!(generation(Bitbucket), 2);
    }

    // ------------------------------------------------- re-reads

    /// `pull-request-viewer`: *A re-read of the same commits sends only the
    /// query*: a re-read past the freshness rule whose query reports the
    /// cached commits spends one request of the hourly budget, and carries
    /// the cached files.
    #[tokio::test]
    async fn a_github_re_read_of_the_same_commits_sends_only_the_query() {
        let (_cfg, svc, io, acme) = serving_acme();
        let first = detail(ask(&svc, &acme, false, false, &io).await);
        let (sent, spent) = (io.requests().len(), svc.github_limits.spent(READ_AT + 60));
        io.set_now(READ_AT + 60);
        let again = detail(ask(&svc, &acme, false, false, &io).await);
        let requests = io.requests()[sent..].to_vec();
        assert_eq!(requests.len(), 1, "{requests:?}");
        assert!(requests[0].starts_with("POST https://api.github.com/graphql"));
        assert_eq!(svc.github_limits.spent(READ_AT + 60), spent + 1);
        assert_eq!(again.files, first.files);
        assert_eq!(again.read_at_unix, READ_AT + 60);
    }

    /// `pull-request-viewer`: *A re-read of the same commits sends three
    /// GETs*, on BitBucket: the pull request, its comments and its statuses,
    /// three requests of the hourly budget.
    #[tokio::test]
    async fn a_bitbucket_re_read_of_the_same_commits_sends_three_gets() {
        let (_cfg, svc, io) = serving(
            Bitbucket,
            vec![listed_pull_request(Bitbucket, "acme/api", 7)],
        );
        let acme = pull_request(Bitbucket, "acme", "api", 7);
        let first = detail(ask(&svc, &acme, false, false, &io).await);
        assert_eq!(io.requests().len(), 5);
        let spent = svc.bitbucket_limits.spent(READ_AT + 60);
        io.set_now(READ_AT + 60);
        let again = detail(ask(&svc, &acme, false, false, &io).await);
        let api = "https://api.bitbucket.org/2.0/repositories/acme/api/pullrequests/7";
        assert_eq!(
            io.requests()[5..],
            [
                format!("GET {api}"),
                format!("GET {api}/comments?pagelen=100"),
                format!("GET {api}/statuses?pagelen=100"),
            ]
        );
        assert_eq!(svc.bitbucket_limits.spent(READ_AT + 60), spent + 3);
        assert_eq!(again.files, first.files);

        // A push moves the source commit, and with it the links: the files
        // are read again.
        io.push(|pushed| pushed.head = PUSHED.to_string());
        io.set_now(READ_AT + 120);
        detail(ask(&svc, &acme, false, false, &io).await);
        assert_eq!(io.requests().len(), 8 + 5);
    }

    /// `pull-request-viewer`: *A manual refresh reads the files again*, and
    /// keeps the merge base learned for the same commits: the next file read
    /// sends no compare.
    #[tokio::test]
    async fn a_manual_refresh_reads_the_files_and_keeps_the_merge_base() {
        let (_cfg, svc, io, acme) = serving_a_patchless_page().await;
        hunks_of(load(&svc, &acme, "page.tsx", &io).await);
        let sent = io.requests().len();
        io.set_now(READ_AT + 10);
        detail(ask(&svc, &acme, true, false, &io).await);
        let refresh = io.requests()[sent..].to_vec();
        assert_eq!(refresh.len(), 2, "{refresh:?}");
        assert!(refresh[1].starts_with("GET https://api.github.com/repos/acme/api/pulls/42/files"));

        let sent = io.requests().len();
        hunks_of(load(&svc, &acme, "page.tsx", &io).await);
        let api = "https://api.github.com/repos/acme/api";
        assert_eq!(
            io.requests()[sent..],
            [
                format!("GET {api}/contents/page.tsx?ref={}", fake::MERGE_BASE),
                format!("GET {api}/contents/page.tsx?ref={}", fake::HEAD),
            ],
            "the refreshed file is read again, with no compare"
        );
    }

    /// `pull-request-viewer`: *A push reads the files again*: the pages are
    /// requested, the merge base is dropped and a loaded file must be loaded
    /// again, its compare first.
    #[tokio::test]
    async fn a_changed_head_reads_the_files_and_drops_the_merge_base() {
        let (_cfg, svc, io, acme) = serving_a_patchless_page().await;
        hunks_of(load(&svc, &acme, "page.tsx", &io).await);
        io.push(|pushed| {
            pushed.head = PUSHED.to_string();
            pushed.versions.push((
                "page.tsx".to_string(),
                PUSHED.to_string(),
                b"a\nC\nc\n".to_vec(),
            ));
        });
        let sent = io.requests().len();
        io.set_now(READ_AT + 60);
        let pushed = detail(ask(&svc, &acme, false, false, &io).await);
        assert_eq!(pushed.head_commit, PUSHED);
        assert_eq!(
            io.requests().len(),
            sent + 2,
            "the query and the files page"
        );

        let sent = io.requests().len();
        let loaded = svc
            .pull_request_file_with(&acme, "page.tsx", PUSHED, fake::BASE, io.clone())
            .await;
        hunks_of(loaded);
        let api = "https://api.github.com/repos/acme/api";
        assert_eq!(
            io.requests()[sent..],
            [
                format!("GET {api}/compare/{}...{PUSHED}?per_page=1", fake::BASE),
                format!("GET {api}/contents/page.tsx?ref={}", fake::MERGE_BASE),
                format!("GET {api}/contents/page.tsx?ref={PUSHED}"),
            ]
        );
    }

    /// `pull-request-viewer`: *A loaded file stays loaded across a re-read of
    /// the same commits*: the file is answered with no request, and its
    /// hunks stay known to review progress.
    #[tokio::test]
    async fn a_loaded_file_stays_loaded_across_a_reusing_re_read() {
        let (_cfg, svc, io, acme) = serving_a_patchless_page().await;
        let hunks = hunks_of(load(&svc, &acme, "page.tsx", &io).await);
        assert_eq!(
            progress_of(&svc, &acme, "page.tsx").hunks,
            Some(vec![false])
        );
        io.set_now(READ_AT + 60);
        detail(ask(&svc, &acme, false, false, &io).await);
        assert_eq!(
            svc.pull_request_details
                .with_entry(&acme.key(), |detail, _| detail.read_at_unix),
            Some(READ_AT + 60),
            "the re-read was stored"
        );
        assert_eq!(
            progress_of(&svc, &acme, "page.tsx").hunks,
            Some(vec![false])
        );
        io.before_request(|_| panic!("a loaded file is kept across the re-read"));
        assert_eq!(hunks_of(load(&svc, &acme, "page.tsx", &io).await), hunks);
    }

    /// `pull-request-viewer`: *A merge base survives a re-read of the same
    /// commits*, on either provider: after an image read learned it, a
    /// reusing re-read leaves the next image read sending only its version
    /// requests.
    #[tokio::test]
    async fn an_image_reads_merge_base_survives_a_reusing_re_read() {
        for (provider, re_read) in [(Github, 1), (Bitbucket, 3)] {
            let (_cfg, svc, io, acme) = serving_images(provider).await;
            see(&svc, &acme, "icons/app.png", &io).await;
            io.set_now(READ_AT + 60);
            let sent = io.requests().len();
            detail(ask(&svc, &acme, false, false, &io).await);
            assert_eq!(
                io.requests().len(),
                sent + re_read,
                "{provider:?}: the re-read reused the files"
            );
            let sent = io.requests().len();
            assert_eq!(
                see(&svc, &acme, "icons/new.png", &io).await,
                images(ImageSide::Absent, ImageSide::of(PNG)),
                "{provider:?}"
            );
            let requests = io.requests()[sent..].to_vec();
            assert_eq!(requests.len(), 1, "{provider:?}: {requests:?}");
            assert!(requests[0].contains("icons/new.png"), "{provider:?}");
        }
    }

    /// `pull-request-viewer`: *A detail cached under another credential is
    /// not reused*: saving a credential drops the detail, so the next read of
    /// unmoved commits reads the files pages.
    #[tokio::test]
    async fn a_saved_credential_reads_the_files_again() {
        let (_cfg, svc, io, acme) = serving_acme();
        detail(ask(&svc, &acme, false, false, &io).await);
        svc.set_github_token("ghp_new".to_string()).unwrap();
        let sent = io.requests().len();
        detail(ask(&svc, &acme, false, false, &io).await);
        assert_eq!(
            io.requests().len(),
            sent + 2,
            "the query and the files page"
        );
    }

    // ------------------------------------------------- review progress

    use crate::review_progress::{FileReviewProgress, FileReviewState};

    /// The head commit a scripted push moves to.
    const PUSHED: &str = "3333333333333333333333333333333333333333";
    /// The head a second push moves it to.
    const PUSHED_AGAIN: &str = "5555555555555555555555555555555555555555";

    /// The progress of `path` in `reference`'s review progress.
    fn progress_of(
        svc: &AppService,
        reference: &PullRequestReference,
        path: &str,
    ) -> FileReviewProgress {
        svc.review_progress(reference)
            .unwrap()
            .files
            .into_iter()
            .find(|file| file.path == path)
            .unwrap_or_else(|| panic!("{path} is a file of the detail"))
    }

    fn state_of(svc: &AppService, reference: &PullRequestReference, path: &str) -> FileReviewState {
        progress_of(svc, reference, path).state
    }

    /// Every notice heard so far.
    fn heard(notices: &mut broadcast::Receiver<ServiceNotice>) -> Vec<ServiceNotice> {
        let mut heard = Vec::new();
        while let Ok(notice) = notices.try_recv() {
            heard.push(notice);
        }
        heard
    }

    fn review_store_of(cfg: &tempfile::TempDir) -> PathBuf {
        cfg.path().join("review-progress.json")
    }

    /// Reads the detail again after a push: past the freshness rule, as the
    /// row a push updates would make it.
    async fn read_after_push(
        svc: &AppService,
        reference: &PullRequestReference,
        io: &Arc<FakeIo>,
        at: u64,
    ) -> PullRequestDetail {
        io.set_now(at);
        detail(ask(svc, reference, false, false, io).await)
    }

    /// `pull-request-viewer`: *Marking needs a cached detail*, *A mark
    /// against a different head is refused* and *A path outside the detail
    /// is refused*: each refusal, of a mark or an unmark, stores nothing and
    /// announces nothing.
    #[tokio::test]
    async fn every_refused_mark_stores_nothing_and_announces_nothing() {
        let (cfg, svc, io, acme) = serving_acme();
        let mut notices = svc.subscribe_notices();
        assert!(svc
            .set_file_viewed(&acme, "src/lib.rs", true, fake::HEAD, fake::BASE)
            .is_err());
        detail(ask(&svc, &acme, false, false, &io).await);
        for (path, head, base) in [
            ("src/lib.rs", PUSHED, fake::BASE),
            ("src/lib.rs", fake::HEAD, PUSHED),
            ("missing.rs", fake::HEAD, fake::BASE),
        ] {
            for viewed in [true, false] {
                assert!(
                    svc.set_file_viewed(&acme, path, viewed, head, base)
                        .is_err(),
                    "{path} at {head}..{base}, viewed {viewed}"
                );
            }
        }
        let uncached = pull_request(Github, "acme", "api", 7);
        assert!(svc
            .set_file_viewed(&uncached, "src/lib.rs", true, fake::HEAD, fake::BASE)
            .is_err());
        assert!(!review_store_of(&cfg).exists(), "nothing stored");
        assert_eq!(heard(&mut notices), []);
        let progress = svc.review_progress(&acme).unwrap();
        assert_eq!((progress.viewed, progress.total), (0, 2));
    }

    /// `pull-request-viewer`: *Unmarking creates nothing*.
    #[tokio::test]
    async fn unmarking_a_pull_request_with_no_entry_creates_none() {
        let (cfg, svc, io, acme) = serving_acme();
        detail(ask(&svc, &acme, false, false, &io).await);
        let mut notices = svc.subscribe_notices();
        svc.set_file_viewed(&acme, "src/lib.rs", false, fake::HEAD, fake::BASE)
            .unwrap();
        assert!(!review_store_of(&cfg).exists());
        assert_eq!(heard(&mut notices), [], "nothing stored, nothing announced");
        assert_eq!(
            state_of(&svc, &acme, "src/lib.rs"),
            FileReviewState::Unviewed
        );
    }

    /// `pull-request-viewer`: *A mark in one window reaches every view*: each
    /// stored mark and unmark raises one notice, heard by every subscriber,
    /// carrying the pull request as its detail spells it, whatever spelling
    /// marked it.
    #[tokio::test]
    async fn each_stored_mark_or_unmark_raises_one_notice_for_every_view() {
        let (_cfg, svc, io, acme) = serving_acme();
        let spelt = pull_request(Github, "ACME", "Api", 42);
        detail(ask(&svc, &spelt, false, false, &io).await);
        let (mut window, mut tab) = (svc.subscribe_notices(), svc.subscribe_notices());
        svc.set_file_viewed(&spelt, "src/lib.rs", true, fake::HEAD, fake::BASE)
            .unwrap();
        svc.set_file_viewed(&acme, "big.rs", true, fake::HEAD, fake::BASE)
            .unwrap();
        svc.set_file_viewed(&spelt, "src/lib.rs", false, fake::HEAD, fake::BASE)
            .unwrap();
        for heard in [heard(&mut window), heard(&mut tab)] {
            assert_eq!(heard.len(), 3);
            for notice in heard {
                let ServiceNotice::ReviewProgressChanged(reference) = notice else {
                    panic!("a review notice, got {notice:?}");
                };
                assert_eq!(
                    (reference.owner.as_str(), reference.repo.as_str()),
                    ("acme", "api")
                );
                assert_eq!(reference, acme);
            }
        }
        let progress = svc.review_progress(&spelt).unwrap();
        assert_eq!((progress.viewed, progress.total), (1, 2));
        assert_eq!(progress.last_marked_head.as_deref(), Some(fake::HEAD));
        assert_eq!(state_of(&svc, &acme, "big.rs"), FileReviewState::Viewed);
        assert_eq!(
            state_of(&svc, &acme, "src/lib.rs"),
            FileReviewState::Unviewed
        );
    }

    /// `pull-request-viewer`: *A mark survives a restart and never leaves
    /// the machine*: a fresh service over the same directory answers nothing
    /// until the detail is read again, then shows the mark; marking sent no
    /// request.
    #[tokio::test]
    async fn a_mark_survives_a_fresh_service_once_the_detail_is_cached_again() {
        let (cfg, svc, io, acme) = serving_acme();
        detail(ask(&svc, &acme, false, false, &io).await);
        let sent = io.requests().len();
        svc.set_file_viewed(&acme, "big.rs", true, fake::HEAD, fake::BASE)
            .unwrap();
        assert_eq!(io.requests().len(), sent, "the mark goes to no host");
        drop(svc);

        let restarted = AppService::bootstrap(cfg.path().to_path_buf());
        assert!(restarted.settings.github_enabled(), "the flag persisted");
        list(
            &restarted,
            Github,
            vec![listed_pull_request(Github, "acme/api", 42)],
        );
        assert!(
            restarted.review_progress(&acme).is_err(),
            "nothing cached yet"
        );
        let io = FakeIo::new(READ_AT + 3_600);
        detail(ask(&restarted, &acme, false, false, &io).await);
        assert_eq!(
            state_of(&restarted, &acme, "big.rs"),
            FileReviewState::Viewed
        );
        assert_eq!(
            state_of(&restarted, &acme, "src/lib.rs"),
            FileReviewState::Unviewed
        );
    }

    /// `pull-request-viewer`: *Progress is answered only while the provider
    /// is enabled*. Switched off in the settings alone, which leaves the
    /// cached detail where it was, the flag itself refuses progress and
    /// marks; switched on again, the earlier mark is there.
    #[tokio::test]
    async fn a_disabled_provider_refuses_progress_and_marks() {
        let (_cfg, svc, io, acme) = serving_acme();
        detail(ask(&svc, &acme, false, false, &io).await);
        svc.set_file_viewed(&acme, "big.rs", true, fake::HEAD, fake::BASE)
            .unwrap();
        svc.settings.set_github_enabled(false).unwrap();
        assert!(svc.review_progress(&acme).is_err());
        assert!(svc
            .set_file_viewed(&acme, "src/lib.rs", true, fake::HEAD, fake::BASE)
            .is_err());
        svc.settings.set_github_enabled(true).unwrap();
        let progress = svc.review_progress(&acme).unwrap();
        assert_eq!(progress.viewed, 1);
        assert_eq!(
            state_of(&svc, &acme, "src/lib.rs"),
            FileReviewState::Unviewed
        );
    }

    /// `pull-request-viewer`: *A push that changes a file flags it* and *A
    /// push that leaves a file alone keeps its mark*, a withheld file
    /// included; marked again at the new head, the count dates from there.
    #[tokio::test]
    async fn a_push_flags_the_file_it_changed_and_keeps_the_mark_it_left_alone() {
        let (_cfg, svc, io, acme) = serving_acme();
        let read = detail(ask(&svc, &acme, false, false, &io).await);
        assert_eq!(read.files[1].new_path.as_deref(), Some("big.rs"));
        assert_eq!(read.files[1].content, DiffContent::Withheld);
        for path in ["src/lib.rs", "big.rs"] {
            svc.set_file_viewed(&acme, path, true, fake::HEAD, fake::BASE)
                .unwrap();
        }
        io.push(|pushed| {
            pushed.head = PUSHED.to_string();
            pushed.github_files[0]["patch"] = serde_json::json!(fake::added(2));
            pushed.github_files[0]["additions"] = serde_json::json!(2);
        });
        assert_eq!(
            read_after_push(&svc, &acme, &io, READ_AT + 60)
                .await
                .head_commit,
            PUSHED
        );
        let progress = svc.review_progress(&acme).unwrap();
        assert_eq!(
            progress
                .files
                .iter()
                .map(|file| (file.path.as_str(), file.state))
                .collect::<Vec<_>>(),
            [
                ("src/lib.rs", FileReviewState::ChangedSinceViewed),
                ("big.rs", FileReviewState::Viewed),
            ]
        );
        assert_eq!(
            (
                progress.viewed,
                progress.changed_since_viewed,
                progress.total
            ),
            (1, 1, 2)
        );
        assert_eq!(progress.last_marked_head.as_deref(), Some(fake::HEAD));

        svc.set_file_viewed(&acme, "src/lib.rs", true, PUSHED, fake::BASE)
            .unwrap();
        let progress = svc.review_progress(&acme).unwrap();
        assert_eq!((progress.viewed, progress.changed_since_viewed), (2, 0));
        assert_eq!(progress.last_marked_head.as_deref(), Some(PUSHED));
    }

    /// A patch of two hunks far apart, the second adding `second`.
    fn two_hunks(second: &str) -> String {
        format!("@@ -1,2 +1,3 @@\n a\n+b\n c\n@@ -40,2 +41,3 @@\n x\n+{second}\n z")
    }

    /// `pull-request-viewer`: *A hunk mark needs the file's hunks* and *A
    /// hunk past the last is refused*, beside every refusal a file mark has:
    /// none stores anything or announces anything.
    #[tokio::test]
    async fn every_refused_hunk_mark_stores_nothing_and_announces_nothing() {
        let (cfg, svc, _io, acme) = serving_a_patchless_page().await;
        let mut notices = svc.subscribe_notices();
        let uncached = pull_request(Github, "acme", "api", 7);
        assert!(svc
            .set_hunk_viewed(&uncached, "src/lib.rs", 0, true, fake::HEAD, fake::BASE)
            .is_err());
        for (path, hunk, head, base) in [
            ("src/lib.rs", 0, PUSHED, fake::BASE),
            ("src/lib.rs", 0, fake::HEAD, PUSHED),
            ("missing.rs", 0, fake::HEAD, fake::BASE),
            ("src/lib.rs", 1, fake::HEAD, fake::BASE),
            ("page.tsx", 0, fake::HEAD, fake::BASE),
        ] {
            for viewed in [true, false] {
                assert!(
                    svc.set_hunk_viewed(&acme, path, hunk, viewed, head, base)
                        .is_err(),
                    "{path} hunk {hunk} at {head}..{base}, viewed {viewed}"
                );
            }
        }
        svc.settings.set_github_enabled(false).unwrap();
        assert!(svc
            .set_hunk_viewed(&acme, "src/lib.rs", 0, true, fake::HEAD, fake::BASE)
            .is_err());
        assert!(!review_store_of(&cfg).exists(), "nothing stored");
        assert_eq!(heard(&mut notices), []);
    }

    /// `pull-request-viewer`: *Marking a hunk leaves the others alone*,
    /// *Marking the last hunk marks the file*, *A hunk mark reaches every
    /// view*: hunk by hunk the file becomes viewed, an unmark makes it partly
    /// viewed again, and each stored write is announced.
    #[tokio::test]
    async fn hunk_marks_build_up_to_the_file_and_each_is_announced() {
        let (_cfg, svc, io, acme) = serving_acme();
        io.push(|pushed| pushed.github_files[0]["patch"] = serde_json::json!(two_hunks("y")));
        detail(ask(&svc, &acme, false, false, &io).await);
        let mut notices = svc.subscribe_notices();
        svc.set_hunk_viewed(&acme, "src/lib.rs", 1, true, fake::HEAD, fake::BASE)
            .unwrap();
        let partly = progress_of(&svc, &acme, "src/lib.rs");
        assert_eq!(
            (partly.state, partly.hunks),
            (FileReviewState::PartlyViewed, Some(vec![false, true]))
        );
        let progress = svc.review_progress(&acme).unwrap();
        assert_eq!((progress.viewed, progress.changed_since_viewed), (0, 0));
        assert_eq!(progress.last_marked_head.as_deref(), Some(fake::HEAD));
        assert_eq!(
            (progress.head_commit.as_str(), progress.base_commit.as_str()),
            (fake::HEAD, fake::BASE)
        );

        svc.set_hunk_viewed(&acme, "src/lib.rs", 0, true, fake::HEAD, fake::BASE)
            .unwrap();
        assert_eq!(state_of(&svc, &acme, "src/lib.rs"), FileReviewState::Viewed);
        svc.set_hunk_viewed(&acme, "src/lib.rs", 0, false, fake::HEAD, fake::BASE)
            .unwrap();
        let unmarked = progress_of(&svc, &acme, "src/lib.rs");
        assert_eq!(
            (unmarked.state, unmarked.hunks),
            (FileReviewState::PartlyViewed, Some(vec![false, true]))
        );
        let heard = heard(&mut notices);
        assert_eq!(heard.len(), 3);
        assert!(heard
            .iter()
            .all(|notice| *notice == ServiceNotice::ReviewProgressChanged(acme.clone())));
    }

    /// `pull-request-viewer`: *A push that changes a file flags it*, with one
    /// hunk to review and the other still viewed; marking that hunk at the
    /// new head views the file, and *Unmarking a file clears its hunks*.
    #[tokio::test]
    async fn a_push_reopens_only_the_hunk_it_changed() {
        let (_cfg, svc, io, acme) = serving_acme();
        io.push(|pushed| pushed.github_files[0]["patch"] = serde_json::json!(two_hunks("y")));
        detail(ask(&svc, &acme, false, false, &io).await);
        svc.set_file_viewed(&acme, "src/lib.rs", true, fake::HEAD, fake::BASE)
            .unwrap();
        assert_eq!(
            progress_of(&svc, &acme, "src/lib.rs").hunks,
            Some(vec![true, true])
        );

        io.push(|pushed| {
            pushed.head = PUSHED.to_string();
            pushed.github_files[0]["patch"] = serde_json::json!(two_hunks("Y"));
        });
        read_after_push(&svc, &acme, &io, READ_AT + 60).await;
        let changed = progress_of(&svc, &acme, "src/lib.rs");
        assert_eq!(
            (changed.state, changed.hunks),
            (FileReviewState::ChangedSinceViewed, Some(vec![true, false]))
        );
        assert_eq!(svc.review_progress(&acme).unwrap().changed_since_viewed, 1);

        svc.set_hunk_viewed(&acme, "src/lib.rs", 1, true, PUSHED, fake::BASE)
            .unwrap();
        assert_eq!(state_of(&svc, &acme, "src/lib.rs"), FileReviewState::Viewed);
        svc.set_file_viewed(&acme, "src/lib.rs", false, PUSHED, fake::BASE)
            .unwrap();
        let cleared = progress_of(&svc, &acme, "src/lib.rs");
        assert_eq!(
            (cleared.state, cleared.hunks),
            (FileReviewState::Unviewed, Some(vec![false, false]))
        );
    }

    /// `pull-request-viewer`: *A loaded file's hunks become known*: a file
    /// GitHub sent without its patch has no hunk states, and refuses a hunk
    /// mark, until its file read is kept; then its one hunk marks it whole.
    #[tokio::test]
    async fn a_patchless_files_hunks_are_marked_once_its_file_read_is_kept() {
        let (_cfg, svc, io, acme) = serving_a_patchless_page().await;
        assert_eq!(progress_of(&svc, &acme, "page.tsx").hunks, None);
        assert!(svc
            .set_hunk_viewed(&acme, "page.tsx", 0, true, fake::HEAD, fake::BASE)
            .is_err());
        hunks_of(load(&svc, &acme, "page.tsx", &io).await);
        assert_eq!(
            progress_of(&svc, &acme, "page.tsx").hunks,
            Some(vec![false])
        );
        svc.set_hunk_viewed(&acme, "page.tsx", 0, true, fake::HEAD, fake::BASE)
            .unwrap();
        assert_eq!(state_of(&svc, &acme, "page.tsx"), FileReviewState::Viewed);
    }

    /// One file of BitBucket's diff, `menu.txt`, whose added line ends in
    /// `byte`.
    fn menu_diff(byte: u8) -> Vec<u8> {
        let mut diff =
            b"diff --git a/menu.txt b/menu.txt\n--- a/menu.txt\n+++ b/menu.txt\n@@ -1 +1 @@\n-cafe\n+caf"
                .to_vec();
        diff.extend([byte, b'\n']);
        diff
    }

    /// A BitBucket file with text is keyed by its bytes as received, not by
    /// the head: a push that leaves them keeps its mark, and one that turns
    /// a Latin-1 `é` (0xE9) into `è` (0xE8), alike once decoded, flags it.
    #[tokio::test]
    async fn a_bitbucket_patch_changed_in_one_latin1_byte_flags_its_file() {
        let (_cfg, svc, io) = serving(
            Bitbucket,
            vec![listed_pull_request(Bitbucket, "acme/api", 7)],
        );
        let acme = pull_request(Bitbucket, "acme", "api", 7);
        io.push(|pushed| pushed.bitbucket_diff = menu_diff(0xe9));
        detail(ask(&svc, &acme, false, false, &io).await);
        svc.set_file_viewed(&acme, "menu.txt", true, fake::HEAD, fake::BASE)
            .unwrap();

        io.push(|pushed| pushed.head = PUSHED.to_string());
        read_after_push(&svc, &acme, &io, READ_AT + 60).await;
        let kept = progress_of(&svc, &acme, "menu.txt");
        assert_eq!(kept.state, FileReviewState::Viewed);
        assert!(!kept.keyed_by_head);

        io.push(|pushed| {
            pushed.head = PUSHED_AGAIN.to_string();
            pushed.bitbucket_diff = menu_diff(0xe8);
        });
        read_after_push(&svc, &acme, &io, READ_AT + 120).await;
        assert_eq!(
            state_of(&svc, &acme, "menu.txt"),
            FileReviewState::ChangedSinceViewed
        );
    }

    /// `pull-request-viewer`: *A file keyed by the head commit says why it
    /// changed*: a BitBucket binary file, viewed at one head, is changed
    /// since viewed after a push, and keyed by the head.
    #[tokio::test]
    async fn a_bitbucket_binary_file_is_flagged_by_a_push_and_says_why() {
        let (_cfg, svc, io) = serving(
            Bitbucket,
            vec![listed_pull_request(Bitbucket, "acme/api", 7)],
        );
        let acme = pull_request(Bitbucket, "acme", "api", 7);
        io.push(|pushed| {
            pushed.bitbucket_diff = b"diff --git a/logo.png b/logo.png\nindex 1111111..2222222 100644\nBinary files a/logo.png and b/logo.png differ\n".to_vec();
        });
        detail(ask(&svc, &acme, false, false, &io).await);
        svc.set_file_viewed(&acme, "logo.png", true, fake::HEAD, fake::BASE)
            .unwrap();
        let viewed = progress_of(&svc, &acme, "logo.png");
        assert_eq!(viewed.state, FileReviewState::Viewed);
        assert!(viewed.keyed_by_head);

        io.push(|pushed| pushed.head = PUSHED.to_string());
        read_after_push(&svc, &acme, &io, READ_AT + 60).await;
        let pushed = progress_of(&svc, &acme, "logo.png");
        assert_eq!(pushed.state, FileReviewState::ChangedSinceViewed);
        assert!(pushed.keyed_by_head, "the view says why");
    }

    /// `pull-request-viewer`: *A file without a patch is keyed by GitHub's
    /// blob*: a push that leaves its blob alone keeps the mark, and one that
    /// changes the blob flags it.
    #[tokio::test]
    async fn a_github_file_without_a_patch_keeps_its_mark_while_its_blob_holds() {
        let (_cfg, svc, io, acme) = serving_acme();
        let logo = |sha: &str| {
            serde_json::json!([{ "filename": "logo.png", "status": "modified",
                "additions": 0, "deletions": 0, "sha": sha }])
        };
        io.push(|pushed| pushed.github_files = logo("blob-1"));
        detail(ask(&svc, &acme, false, false, &io).await);
        svc.set_file_viewed(&acme, "logo.png", true, fake::HEAD, fake::BASE)
            .unwrap();

        io.push(|pushed| pushed.head = PUSHED.to_string());
        read_after_push(&svc, &acme, &io, READ_AT + 60).await;
        let kept = progress_of(&svc, &acme, "logo.png");
        assert_eq!(kept.state, FileReviewState::Viewed);
        assert!(!kept.keyed_by_head);

        io.push(|pushed| {
            pushed.head = PUSHED_AGAIN.to_string();
            pushed.github_files = logo("blob-2");
        });
        read_after_push(&svc, &acme, &io, READ_AT + 120).await;
        assert_eq!(
            state_of(&svc, &acme, "logo.png"),
            FileReviewState::ChangedSinceViewed
        );
    }

    /// `pull-request-viewer`: *Pruning waits for the lists*, *A disabled
    /// provider's entries are kept*, through the subscriber `bootstrap`
    /// installs. Nothing is pruned at load; once GitHub's list arrives, the
    /// 120-day entry it no longer lists goes, announced, while the one it
    /// lists and the disabled BitBucket's stay.
    #[tokio::test]
    async fn review_progress_is_pruned_once_the_lists_arrive_and_never_at_load() {
        let cfg = tempfile::tempdir().unwrap();
        let old = now_unix() - 120 * 24 * 60 * 60;
        let entry =
            serde_json::json!({ "lastMarkedHead": fake::HEAD, "files": {}, "touchedAt": old });
        let stored = serde_json::json!({
            "github/acme/api/42": entry,
            "github/acme/api/7": entry,
            "bitbucket/acme/api/9": entry,
        });
        std::fs::write(review_store_of(&cfg), stored.to_string()).unwrap();
        let names = || {
            let raw: serde_json::Value =
                serde_json::from_slice(&std::fs::read(review_store_of(&cfg)).unwrap()).unwrap();
            let mut names: Vec<String> = raw.as_object().unwrap().keys().cloned().collect();
            names.sort();
            names
        };

        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        svc.settings.set_github_enabled(true).unwrap();
        let mut notices = svc.subscribe_notices();
        assert_eq!(names().len(), 3, "nothing pruned at load");

        list(
            &svc,
            Github,
            vec![listed_pull_request(Github, "acme/api", 7)],
        );
        svc.watcher.emit(CacheEvent::GithubPullRequestsUpdated);
        let pruned = tokio::time::timeout(Duration::from_secs(10), notices.recv())
            .await
            .expect("pruned within the bound")
            .unwrap();
        assert_eq!(
            pruned,
            ServiceNotice::ReviewProgressChanged(pull_request(Github, "acme", "api", 42))
        );
        assert_eq!(names(), ["bitbucket/acme/api/9", "github/acme/api/7"]);
    }

    // ------------------------------------------------- review skip patterns

    /// Stores `patterns` as the skip patterns, which must be accepted.
    fn skip(svc: &AppService, patterns: &[&str]) {
        let list = patterns.iter().map(|pattern| pattern.to_string()).collect();
        let outcome = svc.set_review_skip_patterns(list).unwrap();
        assert!(
            matches!(outcome, SkipPatternsOutcome::Stored(_)),
            "{outcome:?}"
        );
    }

    /// A file's state, matching pattern and inclusion, as one tuple.
    fn seen_in(
        svc: &AppService,
        reference: &PullRequestReference,
        path: &str,
    ) -> (FileReviewState, Option<String>, bool) {
        let file = progress_of(svc, reference, path);
        (file.state, file.matched, file.included)
    }

    /// `pull-request-viewer`: *Including is refused as a mark is*: with
    /// nothing cached, against another head or base, for a path outside the
    /// detail, and while the provider is off, an inclusion or an exclusion
    /// stores nothing and announces nothing.
    #[tokio::test]
    async fn every_refused_inclusion_stores_nothing_and_announces_nothing() {
        let (cfg, svc, io, acme) = serving_acme();
        let mut notices = svc.subscribe_notices();
        assert!(svc
            .set_file_included(&acme, "src/lib.rs", true, fake::HEAD, fake::BASE)
            .is_err());
        detail(ask(&svc, &acme, false, false, &io).await);
        for (path, head, base) in [
            ("src/lib.rs", PUSHED, fake::BASE),
            ("src/lib.rs", fake::HEAD, PUSHED),
            ("missing.rs", fake::HEAD, fake::BASE),
        ] {
            for included in [true, false] {
                assert!(
                    svc.set_file_included(&acme, path, included, head, base)
                        .is_err(),
                    "{path} at {head}..{base}, included {included}"
                );
            }
        }
        let uncached = pull_request(Github, "acme", "api", 7);
        assert!(svc
            .set_file_included(&uncached, "src/lib.rs", true, fake::HEAD, fake::BASE)
            .is_err());
        svc.settings.set_github_enabled(false).unwrap();
        assert!(svc
            .set_file_included(&acme, "src/lib.rs", true, fake::HEAD, fake::BASE)
            .is_err());
        assert!(!review_store_of(&cfg).exists(), "nothing stored");
        assert_eq!(heard(&mut notices), []);
    }

    /// `pull-request-viewer`: *Including a skipped file*, *Excluding creates
    /// nothing*: a skipped file, once included, is unviewed and still names
    /// its pattern, with no head dating a count; excluded again, it is
    /// skipped. Each stored inclusion and exclusion raises one notice for
    /// every view, and an exclusion of a pull request with no entry creates
    /// none and announces nothing.
    #[tokio::test]
    async fn an_inclusion_and_an_exclusion_each_raise_a_notice_and_date_nothing() {
        let (cfg, svc, io, acme) = serving_acme();
        skip(&svc, &["src/**"]);
        detail(ask(&svc, &acme, false, false, &io).await);
        let skipped = (FileReviewState::Skipped, Some("src/**".to_string()), false);
        assert_eq!(seen_in(&svc, &acme, "src/lib.rs"), skipped);
        assert_eq!(svc.review_progress(&acme).unwrap().skipped, 1);

        let (mut window, mut tab) = (svc.subscribe_notices(), svc.subscribe_notices());
        svc.set_file_included(&acme, "src/lib.rs", false, fake::HEAD, fake::BASE)
            .unwrap();
        assert!(
            !review_store_of(&cfg).exists(),
            "an exclusion creates nothing"
        );
        assert_eq!(heard(&mut window), [], "nothing stored, nothing announced");

        svc.set_file_included(&acme, "src/lib.rs", true, fake::HEAD, fake::BASE)
            .unwrap();
        assert_eq!(
            seen_in(&svc, &acme, "src/lib.rs"),
            (FileReviewState::Unviewed, Some("src/**".to_string()), true)
        );
        let progress = svc.review_progress(&acme).unwrap();
        assert_eq!((progress.skipped, progress.viewed), (0, 0));
        assert_eq!(progress.last_marked_head, None, "including dates nothing");

        svc.set_file_included(&acme, "src/lib.rs", false, fake::HEAD, fake::BASE)
            .unwrap();
        assert_eq!(seen_in(&svc, &acme, "src/lib.rs"), skipped);
        for heard in [heard(&mut window), heard(&mut tab)] {
            assert_eq!(
                heard,
                [
                    ServiceNotice::ReviewProgressChanged(acme.clone()),
                    ServiceNotice::ReviewProgressChanged(acme.clone()),
                ]
            );
        }
    }

    /// `pull-request-viewer`: *Marking a matching file includes it*, through
    /// the service: viewed after the mark, unviewed after the unmark, and
    /// included after both, the mark dating the count.
    #[tokio::test]
    async fn marking_and_unmarking_a_skipped_file_includes_it() {
        let (_cfg, svc, io, acme) = serving_acme();
        skip(&svc, &["src/**"]);
        detail(ask(&svc, &acme, false, false, &io).await);
        svc.set_file_viewed(&acme, "src/lib.rs", true, fake::HEAD, fake::BASE)
            .unwrap();
        assert_eq!(
            seen_in(&svc, &acme, "src/lib.rs"),
            (FileReviewState::Viewed, Some("src/**".to_string()), true)
        );
        svc.set_file_viewed(&acme, "src/lib.rs", false, fake::HEAD, fake::BASE)
            .unwrap();
        assert_eq!(
            seen_in(&svc, &acme, "src/lib.rs"),
            (FileReviewState::Unviewed, Some("src/**".to_string()), true)
        );
        assert_eq!(
            svc.review_progress(&acme)
                .unwrap()
                .last_marked_head
                .as_deref(),
            Some(fake::HEAD)
        );
        // A file no pattern matches is not included by its mark.
        svc.set_hunk_viewed(&acme, "big.rs", 0, true, fake::HEAD, fake::BASE)
            .unwrap();
        assert_eq!(
            seen_in(&svc, &acme, "big.rs"),
            (FileReviewState::Viewed, None, false)
        );
    }

    /// `pull-request-viewer`: *The list starts empty*, *A change reaches
    /// every open pull request*, in the service: a fresh settings file skips
    /// nothing, the next progress read follows the patterns as they are now,
    /// and an inclusion made under one list holds under the next. Storing a
    /// list raises no service notice: the command announces it on its own
    /// transport (`review-skip-patterns` design D9).
    #[tokio::test]
    async fn every_progress_read_follows_the_patterns_stored_now() {
        let (_cfg, svc, io, acme) = serving_acme();
        detail(ask(&svc, &acme, false, false, &io).await);
        assert_eq!(
            svc.settings.review_skip_patterns().patterns,
            Vec::<String>::new()
        );
        let fresh = svc.review_progress(&acme).unwrap();
        assert_eq!(fresh.skipped, 0, "a fresh settings file skips nothing");
        assert!(
            fresh
                .files
                .iter()
                .all(|file| file.matched.is_none() && file.state != FileReviewState::Skipped),
            "{:?}",
            fresh.files
        );
        assert_eq!(
            seen_in(&svc, &acme, "big.rs"),
            (FileReviewState::Unviewed, None, false)
        );
        let mut notices = svc.subscribe_notices();
        skip(&svc, &["*.rs"]);
        assert_eq!(
            heard(&mut notices),
            [],
            "the command emits it, not the service"
        );
        assert_eq!(svc.review_progress(&acme).unwrap().skipped, 2);
        svc.set_file_included(&acme, "big.rs", true, fake::HEAD, fake::BASE)
            .unwrap();
        skip(&svc, &["src/**", "big.rs"]);
        assert_eq!(
            seen_in(&svc, &acme, "src/lib.rs"),
            (FileReviewState::Skipped, Some("src/**".to_string()), false)
        );
        assert_eq!(
            seen_in(&svc, &acme, "big.rs"),
            (FileReviewState::Unviewed, Some("big.rs".to_string()), true)
        );
        skip(&svc, &[]);
        assert_eq!(
            svc.review_progress(&acme).unwrap().skipped,
            0,
            "the empty list"
        );
    }

    /// `set_review_file_groups` answers the repository and the list now
    /// stored once it is accepted, and what it refused otherwise, storing
    /// nothing; a stored list names each file's group on the next progress
    /// read of that repository's pull requests, and of no other's; a name
    /// that is no repository's, or a list that cannot be saved, is an error.
    #[tokio::test]
    async fn storing_a_repositorys_file_groups_groups_its_next_progress_read() {
        let (cfg, svc, io, acme) = serving_acme();
        detail(ask(&svc, &acme, false, false, &io).await);
        let group = |name: &str, pattern: &str| ReviewFileGroup {
            name: name.to_string(),
            patterns: vec![pattern.to_string()],
        };
        let repository = review_groups::repository_key(&acme);
        let spelt = repository.to_uppercase();
        let stored = |groups: Vec<ReviewFileGroup>| {
            Ok(FileGroupsOutcome::Stored(ReviewFileGroupsChangedPayload {
                repository: repository.clone(),
                groups,
            }))
        };
        let before = svc.review_progress(&acme).unwrap();
        assert_eq!(before.groups, Vec::<String>::new());
        assert_eq!(progress_of(&svc, &acme, "src/lib.rs").group, None);

        // Another repository's groups group nothing here.
        let other = format!("{repository}-other");
        svc.set_review_file_groups(&other, vec![group("Elsewhere", "src/**")])
            .unwrap();
        assert_eq!(
            svc.review_progress(&acme).unwrap().groups,
            Vec::<String>::new()
        );

        assert_eq!(
            svc.set_review_file_groups(&format!(" {spelt} "), vec![group(" Source ", " src/** ")]),
            stored(vec![group("Source", "src/**")])
        );
        let after = svc.review_progress(&acme).unwrap();
        assert_eq!(after.groups, ["Source"]);
        assert_eq!(
            progress_of(&svc, &acme, "src/lib.rs").group.as_deref(),
            Some("Source")
        );
        assert_eq!(
            (after.viewed, after.skipped, after.total),
            (before.viewed, before.skipped, before.total),
            "grouping moves no count"
        );

        let refused = svc
            .set_review_file_groups(&repository, vec![group("Skipped", "*.md")])
            .unwrap();
        let FileGroupsOutcome::Refused { refused } = refused else {
            panic!("refused, got {refused:?}");
        };
        assert_eq!(
            refused
                .iter()
                .map(|error| (error.group, error.pattern))
                .collect::<Vec<_>>(),
            [(0, None)]
        );
        assert_eq!(
            svc.settings.repository_file_groups(&repository),
            [group("Source", "src/**")],
            "nothing stored"
        );
        let unnamed = svc
            .set_review_file_groups("acme/api", vec![group("Docs", "*.md")])
            .unwrap_err();
        assert!(unnamed.contains("names no repository"), "{unnamed}");

        assert_eq!(
            svc.set_review_file_groups(&repository, Vec::new()),
            stored(Vec::new())
        );
        assert_eq!(
            svc.review_progress(&acme).unwrap().groups,
            Vec::<String>::new()
        );
        assert_eq!(svc.settings.review_file_groups().repositories.len(), 1);

        let settings = cfg.path().join("settings.json");
        std::fs::remove_file(&settings).unwrap();
        std::fs::create_dir(&settings).unwrap();
        let unsaved = svc
            .set_review_file_groups(&repository, vec![group("Docs", "*.md")])
            .unwrap_err();
        assert!(
            unsaved.starts_with("the file groups could not be saved"),
            "{unsaved}"
        );
    }

    /// `set_review_skip_patterns` answers the list now stored once it is
    /// accepted, the empty one included, and, for a list that is not
    /// accepted, every refused pattern, storing nothing; a list that cannot be
    /// saved is an error.
    #[test]
    fn storing_the_patterns_answers_the_list_now_stored_or_the_refusal() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        assert_eq!(
            svc.set_review_skip_patterns(vec![" docs/** ".to_string()]),
            Ok(SkipPatternsOutcome::Stored(
                ReviewSkipPatternsChangedPayload {
                    patterns: vec!["docs/**".to_string()],
                }
            ))
        );
        let refused = svc
            .set_review_skip_patterns(vec!["*.md".to_string(), "/(x/".to_string()])
            .unwrap();
        let SkipPatternsOutcome::Refused { refused } = refused else {
            panic!("refused, got {refused:?}");
        };
        assert_eq!(
            refused
                .iter()
                .map(|error| (error.index, error.pattern.as_str()))
                .collect::<Vec<_>>(),
            [(1, "/(x/")]
        );
        assert_eq!(
            svc.settings.review_skip_patterns().patterns,
            ["docs/**"],
            "nothing stored"
        );
        assert_eq!(
            svc.set_review_skip_patterns(Vec::new()),
            Ok(SkipPatternsOutcome::Stored(
                ReviewSkipPatternsChangedPayload {
                    patterns: Vec::new(),
                }
            ))
        );
        assert_eq!(
            svc.settings.review_skip_patterns().patterns,
            Vec::<String>::new(),
            "the empty list is stored"
        );

        let settings = cfg.path().join("settings.json");
        std::fs::remove_file(&settings).unwrap();
        std::fs::create_dir(&settings).unwrap();
        let unsaved = svc
            .set_review_skip_patterns(vec!["docs/**".to_string()])
            .unwrap_err();
        assert!(
            unsaved.starts_with("the skip patterns could not be saved"),
            "{unsaved}"
        );
    }

    // ------------------------------------------------- the link opener

    /// `pull-request-viewer`: *An external link opens in the system browser*,
    /// *Other schemes are refused* and *Without a cached detail nothing
    /// opens*: the href comes back only for a cached detail of an enabled
    /// provider, and only over `http` or `https` with a host; nothing is
    /// ever fetched.
    #[tokio::test]
    async fn a_link_opens_only_for_a_cached_detail_and_only_over_http_or_https() {
        let (_cfg, svc, io, acme) = serving_acme();
        let href = "https://example.com/docs#setup";
        assert!(
            svc.open_pull_request_link(&acme, href).is_err(),
            "nothing cached"
        );
        detail(ask(&svc, &acme, false, false, &io).await);
        let sent = io.requests().len();
        assert_eq!(
            svc.open_pull_request_link(&acme, href),
            Ok(href.to_string())
        );
        for refused in [
            "javascript:alert(1)",
            "file:///etc/passwd",
            "data:text/html,<p>",
            "mailto:ada@example.com",
            "vscode://file/etc/passwd",
            "https:///hostless",
            "docs/setup.md",
        ] {
            assert!(
                svc.open_pull_request_link(&acme, refused).is_err(),
                "{refused}"
            );
        }
        let uncached = pull_request(Github, "acme", "api", 7);
        assert!(svc.open_pull_request_link(&uncached, href).is_err());
        assert_eq!(io.requests().len(), sent, "the href is never fetched");

        svc.settings.set_github_enabled(false).unwrap();
        assert!(
            svc.open_pull_request_link(&acme, href).is_err(),
            "the provider is off"
        );
    }

    // --- Non-review readers the pull-request-actions change touched ---------

    /// A registered workspace's active changes are served from the watcher's
    /// cache, so a surface asking for one workspace sees what is on disk.
    #[tokio::test]
    async fn changes_for_serves_a_registered_workspaces_active_changes() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let roots = tempfile::tempdir().unwrap();
        let main = init_openspec_repo(&roots.path().join("main"));
        let change = main.join("openspec/changes/add-thing");
        std::fs::create_dir_all(&change).unwrap();
        std::fs::write(change.join("proposal.md"), "# Add thing").unwrap();

        svc.add_workspace(main.clone()).await.unwrap();

        let ids: Vec<String> = svc
            .changes_for(&main)
            .into_iter()
            .map(|c| c.change_id)
            .collect();
        assert_eq!(ids, vec!["add-thing".to_string()]);
    }

    /// An archive directory name is one directory entry: a name carrying
    /// either path separator is refused even without any `..`, and even when
    /// the nested directory it names really exists under the archive.
    #[tokio::test]
    async fn an_archive_name_with_either_separator_is_refused() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let roots = tempfile::tempdir().unwrap();
        let ws = roots.path().join("ws");
        let nested = ws.join("openspec/changes/archive/outer/2026-01-01-x");
        std::fs::create_dir_all(&nested).unwrap();
        std::fs::write(nested.join("proposal.md"), "# X").unwrap();
        let ws = openspec_core::canonicalize(&ws).unwrap();
        register(&svc, &ws);

        for name in ["outer/2026-01-01-x", "outer\\2026-01-01-x"] {
            assert_eq!(
                svc.archived_artifact_status(&ws, name).await.unwrap_err(),
                "invalid archive directory name",
                "{name}"
            );
        }
        // The plain entry name beside them is served.
        assert!(svc.archived_artifact_status(&ws, "outer").await.is_ok());
    }

    /// The 5 MiB preview cap is inclusive: a file of exactly the cap is read
    /// whole, and one byte more is refused.
    #[tokio::test]
    async fn the_workspace_file_cap_admits_exactly_five_mebibytes() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let roots = tempfile::tempdir().unwrap();
        let ws = roots.path().join("ws");
        std::fs::create_dir_all(ws.join("openspec/changes")).unwrap();
        let cap = usize::try_from(MAX_WORKSPACE_FILE_BYTES).unwrap();
        std::fs::write(ws.join("at-cap.md"), "a".repeat(cap)).unwrap();
        std::fs::write(ws.join("over-cap.md"), "a".repeat(cap + 1)).unwrap();
        let ws = openspec_core::canonicalize(&ws).unwrap();
        register(&svc, &ws);

        assert_eq!(
            svc.read_workspace_file(ws.clone(), "at-cap.md".to_string())
                .await
                .unwrap()
                .len(),
            cap
        );
        assert_eq!(
            svc.read_workspace_file(ws, "over-cap.md".to_string())
                .await
                .unwrap_err(),
            "file is too large to preview"
        );
    }

    /// The graph is marked truncated exactly when history runs past the
    /// limit: a limit equal to the commit count shows everything, one less
    /// shows the newest commits and says more exist.
    #[tokio::test]
    async fn the_commit_graph_is_truncated_only_past_the_limit() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let roots = tempfile::tempdir().unwrap();
        let main = init_openspec_repo(&roots.path().join("main"));
        git(&["commit", "--allow-empty", "-m", "second"], &main);
        git(&["commit", "--allow-empty", "-m", "third"], &main);
        register(&svc, &main);
        let repo = svc.registry.lock().unwrap().repos()[0]
            .as_path()
            .to_path_buf();

        let whole = svc.commit_graph(repo.clone(), 3).await.unwrap();
        assert_eq!((whole.commits.len(), whole.truncated), (3, false));
        let roomy = svc.commit_graph(repo.clone(), 10).await.unwrap();
        assert_eq!((roomy.commits.len(), roomy.truncated), (3, false));
        let short = svc.commit_graph(repo, 2).await.unwrap();
        assert_eq!((short.commits.len(), short.truncated), (2, true));
    }

    /// The developer's own commits reach the Dashboard's heatmap: a commit
    /// authored under a configured alias counts on its day, and one by
    /// somebody else does not.
    #[tokio::test]
    async fn the_dashboard_heatmap_counts_the_developers_commits() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let roots = tempfile::tempdir().unwrap();
        // `init_openspec_repo` commits once as `t@t`.
        let main = init_openspec_repo(&roots.path().join("main"));
        set_email(&main, "someone-else@example.com");
        git(&["commit", "--allow-empty", "-m", "not mine"], &main);
        svc.settings
            .set_identity_aliases(vec![Author::new(None, Some("t@t".to_string()))])
            .unwrap();
        svc.add_workspace(main).await.unwrap();

        let data = svc.dashboard().await.unwrap();
        let commits: u32 = data.progress.heatmap.iter().map(|c| c.commits).sum();
        assert_eq!(commits, 1);
    }

    /// Only an RFC 3986 scheme starts with a letter: a digit- or
    /// symbol-led prefix before a colon is part of a relative reference, so a
    /// file named like `2024:notes.html` is never classified by "scheme".
    #[test]
    fn an_href_scheme_must_start_with_a_letter() {
        assert_eq!(href_scheme("HTTPS://example.com"), Some("https".into()));
        assert_eq!(href_scheme("a+b-c.d:x"), Some("a+b-c.d".into()));
        for relative in ["2024:notes.html", "+x:y", ".hidden:file", ":leading"] {
            assert_eq!(href_scheme(relative), None, "{relative}");
        }
    }

    /// Removing one of a repository's user-registered worktrees keeps the
    /// repository's shared presentation while another user-registered
    /// worktree remains, and drops it once the last one goes, even though an
    /// unrelated user-registered workspace is still registered.
    #[tokio::test]
    async fn repo_presentation_outlives_only_the_repos_own_user_registrations() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let roots = tempfile::tempdir().unwrap();
        let main = init_openspec_repo(&roots.path().join("main"));
        let sibling = roots.path().join("main-feature");
        git(
            &[
                "worktree",
                "add",
                "-b",
                "feature",
                sibling.to_str().unwrap(),
            ],
            &main,
        );
        let sibling = openspec_core::canonicalize(&sibling).unwrap();
        let flat = roots.path().join("flat");
        std::fs::create_dir_all(flat.join("openspec/changes")).unwrap();
        let flat = openspec_core::canonicalize(&flat).unwrap();
        for path in [&main, &sibling, &flat] {
            svc.add_workspace(path.clone()).await.unwrap();
        }
        let repo_id = svc.registry.lock().unwrap().repos()[0]
            .as_path()
            .to_path_buf();
        for worktree in [&main, &sibling] {
            assert_eq!(
                svc.registry
                    .lock()
                    .unwrap()
                    .entry(worktree)
                    .map(|e| e.origin.clone()),
                Some(WorkspaceOrigin::UserRegistered),
                "precondition: {worktree:?} is user-registered"
            );
        }
        svc.set_workspace_presentation(
            main.clone(),
            Some(repo_id.clone()),
            Some("Shared".into()),
            None,
        )
        .unwrap();
        let repo_name = |svc: &AppService| {
            svc.presentation
                .lock()
                .unwrap()
                .lookup_row(&PresentationKey::Repo(repo_id.clone()))
                .0
        };

        assert!(svc.remove_workspace(sibling).await.unwrap());
        assert_eq!(
            repo_name(&svc).as_deref(),
            Some("Shared"),
            "the main worktree is still user-registered"
        );

        assert!(svc.remove_workspace(main).await.unwrap());
        assert_eq!(
            repo_name(&svc),
            None,
            "the flat workspace does not keep the repository's row alive"
        );
    }

    /// The authorisation gate's current-state assembly
    /// (`pull-request-actions`: *Current State Authorises Every Draft and
    /// Submission Boundary*).
    mod review_authorisation {
        use super::*;
        use crate::credential_store::{
            BitbucketCredential, CredentialFingerprint, CredentialSource,
        };
        use crate::events::PullRequestProvider;
        use crate::pull_request_cache::{ReadDetail, RowSignature};
        use crate::pull_request_detail::{PullRequestDetail, PullRequestKey};
        use crate::review_actions::{
            authorise_creation, CommitBasis, ReviewCapabilityName, RowProvenance, SnapshotRow,
        };

        fn reference() -> PullRequestReference {
            PullRequestReference {
                provider: PullRequestProvider::Github,
                owner: "acme".to_string(),
                repo: "api".to_string(),
                number: 7,
            }
        }

        fn row(number: u64) -> PullRequestSummary {
            PullRequestSummary {
                id: number,
                title: format!("PR {number}"),
                repo_full_name: "acme/api".to_string(),
                source_branch: "feature".to_string(),
                destination_branch: "main".to_string(),
                url: format!("https://github.com/acme/api/pull/{number}"),
                draft: false,
                updated_at_unix: 1_700_000_000,
                review: None,
                open_tasks: 0,
                author: None,
                checks: None,
                conflicting: false,
                unresolved_threads: 0,
                source_repo_full_name: "acme/api".to_string(),
            }
        }

        /// The detail one read of `key` left: head/base fixed, read at a
        /// fixture instant, under `credential_fingerprint`'s credential.
        fn read_detail(
            key: &PullRequestKey,
            generation: u64,
            credential_fingerprint: CredentialFingerprint,
        ) -> ReadDetail {
            ReadDetail {
                key: key.clone(),
                detail: PullRequestDetail {
                    reference: PullRequestReference {
                        provider: key.provider,
                        owner: key.owner.clone(),
                        repo: key.repo.clone(),
                        number: key.number,
                    },
                    row: row(key.number),
                    head_branch: "feature".to_string(),
                    base_branch: "main".to_string(),
                    head_commit: "head".to_string(),
                    base_commit: "base".to_string(),
                    author: None,
                    description: String::new(),
                    conversation: Vec::new(),
                    checks: Vec::new(),
                    threads: Vec::new(),
                    files: Vec::new(),
                    unlisted_files: 0,
                    read_at_unix: 1_000,
                    no_longer_listed: false,
                },
                files: Vec::new(),
                signature: RowSignature::of(&row(key.number)),
                generation,
                credential_fingerprint,
                manual_at: None,
                reused: false,
                merge_base: None,
                links: None,
            }
        }

        /// Every fact current for GitHub: creation receives its stamp and
        /// the commits; the BitBucket branch assembles identically through
        /// its own handle.
        #[test]
        fn current_state_of_an_able_pull_request_authorises_a_creation() {
            let cfg = tempfile::tempdir().unwrap();
            let svc = AppService::bootstrap(cfg.path().to_path_buf());
            svc.set_github_token("ghp_assembly".to_string()).unwrap();
            svc.set_github_enabled(true).unwrap();

            // Resolve the credential exactly as the boundary does, so both
            // sides of every comparison are spelled by this crate only.
            let context = crate::github::resolve_credential(
                |name| std::env::var(name).ok(),
                || svc.settings.github_stored_credential(),
            )
            .unwrap()
            .context()
            .clone();
            svc.github.set_with_context(
                GithubPullRequestsState {
                    status: PullRequestsStatus::Ok,
                    stale: false,
                    fetched_at_unix: Some(1_000),
                    authored: Vec::new(),
                    review_requested: vec![row(7)],
                    withheld: 0,
                },
                Some(context.clone()),
                Some(crate::github::GithubSnapshotIdentity::for_service_tests(
                    "U_viewer",
                    &reference().key(),
                    "PR_node7",
                    "U_author",
                )),
            );
            let generation = svc
                .pull_request_details
                .generation(PullRequestProvider::Github);
            assert!(svc.pull_request_details.store(
                read_detail(&reference().key(), generation, context.fingerprint()),
                || true,
            ));

            let state = svc.review_authorisation_state(&reference());
            assert!(state.enabled);
            let resolved = state.resolved.as_ref().unwrap();
            assert_eq!(resolved.source, CredentialSource::Secure);
            assert_eq!(resolved.fingerprint, context.fingerprint().action_digest());
            let snapshot = state.snapshot.as_ref().unwrap();
            assert_eq!(snapshot.fingerprint, resolved.fingerprint);
            assert_eq!(snapshot.actor.as_deref(), Some("U_viewer"));
            assert_eq!(
                snapshot.row,
                Some(SnapshotRow::Trusted {
                    provenance: RowProvenance::ReviewRequested,
                    author: Some("U_author".to_string()),
                })
            );
            assert_eq!(
                state.commits,
                Some(CommitBasis {
                    head: "head".to_string(),
                    base: "base".to_string()
                })
            );
            // The whole thing grants a creation with every capability:
            let granted = authorise_creation(
                &state,
                &[
                    ReviewCapabilityName::Comment,
                    ReviewCapabilityName::Approve,
                    ReviewCapabilityName::RequestChanges,
                    ReviewCapabilityName::InlineComment,
                    ReviewCapabilityName::Reply,
                ],
            )
            .unwrap();
            assert_eq!(granted.stamp.actor, "U_viewer".to_string());
            assert_eq!(granted.stamp.fingerprint, resolved.fingerprint);
            assert_eq!(granted.basis, state.commits);

            // The BitBucket branch assembles identically through its own
            // handle: authored-only rows trust through the stable actor.
            let bitbucket_context = BitbucketCredential::new(
                "ada".to_string(),
                "ATBB_tok".to_string(),
                CredentialSource::Secure,
            )
            .context()
            .clone();
            svc.bitbucket.set_with_context(
                BitbucketPullRequestsState {
                    status: PullRequestsStatus::Ok,
                    stale: false,
                    fetched_at_unix: Some(1_000),
                    pull_requests: vec![row(7)],
                    skipped_workspaces: Vec::new(),
                    reason: None,
                },
                Some(bitbucket_context),
                Some(crate::bitbucket::BitbucketActorIdentity::of_uuid(
                    "bb-uuid-1",
                )),
            );
            let bitbucket_reference = PullRequestReference {
                provider: PullRequestProvider::Bitbucket,
                owner: "acme".to_string(),
                repo: "api".to_string(),
                number: 7,
            };
            let state = svc.review_authorisation_state(&bitbucket_reference);
            let snapshot = state.snapshot.as_ref().unwrap();
            assert_eq!(snapshot.actor.as_deref(), Some("bb-uuid-1"));
            assert_eq!(
                snapshot.row,
                Some(SnapshotRow::Trusted {
                    provenance: RowProvenance::Authored,
                    author: None,
                })
            );
        }

        /// A cached detail answers commits only while it is the entry the
        /// resolved credential's fingerprint read; a re-stored entry read
        /// under any other credential has nothing to hand over.
        #[test]
        fn the_cached_detail_commits_couple_to_the_resolved_fingerprint() {
            let cfg = tempfile::tempdir().unwrap();
            let svc = AppService::bootstrap(cfg.path().to_path_buf());
            svc.set_github_token("ghp_coupled".to_string()).unwrap();
            svc.set_github_enabled(true).unwrap();
            let context = crate::github::resolve_credential(
                |name| std::env::var(name).ok(),
                || svc.settings.github_stored_credential(),
            )
            .unwrap()
            .context()
            .clone();
            let generation = svc
                .pull_request_details
                .generation(PullRequestProvider::Github);
            svc.pull_request_details.store(
                read_detail(&reference().key(), generation, context.fingerprint()),
                || true,
            );
            assert_eq!(
                svc.review_authorisation_state(&reference()).commits,
                Some(CommitBasis {
                    head: "head".to_string(),
                    base: "base".to_string()
                })
            );

            svc.pull_request_details.store(
                ReadDetail {
                    credential_fingerprint: crate::credential_store::test_fingerprint("other"),
                    ..read_detail(&reference().key(), generation, context.fingerprint())
                },
                || true,
            );
            assert_eq!(
                svc.review_authorisation_state(&reference()).commits,
                None,
                "a detail read under another credential is no basis"
            );
        }

        /// A disable saved by another process is seen at the next boundary's
        /// durable resolution — which recovers the pending credential work
        /// under the settings lock — not only at this process's own
        /// enablement.
        #[test]
        fn a_service_sees_another_processs_disable_when_it_resolves_durably() {
            use crate::review_actions::authorise_creation as authorise;

            let cfg = tempfile::tempdir().unwrap();
            let first = AppService::bootstrap(cfg.path().to_path_buf());
            first.set_github_token("ghp_cross".to_string()).unwrap();
            first.set_github_enabled(true).unwrap();
            assert!(
                first.review_authorisation_state(&reference()).enabled,
                "the first process enabled the provider"
            );

            // A second process on the same settings file disables it.
            let second = AppService::bootstrap(cfg.path().to_path_buf());
            second.set_github_enabled(false).unwrap();
            let state = first.review_authorisation_state(&reference());
            assert!(
                !state.enabled,
                "the durable resolution re-read the file the second process disabled"
            );
            assert_eq!(
                authorise(&state, &[ReviewCapabilityName::Comment]),
                Err(crate::review_actions::BlockedReason::NotListed)
            );
        }
    }

    /// The review-draft boundaries (`pull-request-actions`: *Durable
    /// Review Drafts Use Optimistic Revisions*, *Draft Items and Decisions
    /// Are Explicit and Valid*).
    mod review_drafts {
        use super::*;
        use crate::credential_store::{CredentialFingerprint, ResolvedCredentialContext};
        use crate::pull_request_cache::{ReadDetail, RowSignature};
        use crate::pull_request_detail::{DiffSide, PullRequestKey, ReviewThread};
        use crate::review_actions::{
            CommitBasis, DraftItem, DraftItemInput, DraftMutationRefusal, ReviewDecision,
        };
        use openspec_core::{DiffContent, DiffFile, FileStatus, Hunk, Line, LineKind};

        /// The canonical reference every test drafts.
        pub(super) fn reference() -> PullRequestReference {
            PullRequestReference {
                provider: PullRequestProvider::Github,
                owner: "acme".to_string(),
                repo: "api".to_string(),
                number: 7,
            }
        }

        /// The row the snapshot lists, as `acme/api` spells it.
        pub(super) fn row(number: u64) -> PullRequestSummary {
            PullRequestSummary {
                id: number,
                title: format!("PR {number}"),
                repo_full_name: "acme/api".to_string(),
                source_branch: "feature".to_string(),
                destination_branch: "main".to_string(),
                url: format!("https://github.com/acme/api/pull/{number}"),
                draft: false,
                updated_at_unix: 1_700_000_000,
                review: None,
                open_tasks: 0,
                author: None,
                checks: None,
                conflicting: false,
                unresolved_threads: 0,
                source_repo_full_name: "acme/api".to_string(),
            }
        }

        /// One diff file with `hunks` as its content.
        fn file(
            old_path: Option<&str>,
            new_path: Option<&str>,
            status: FileStatus,
            hunks: Vec<Hunk>,
        ) -> DiffFile {
            DiffFile {
                old_path: old_path.map(str::to_string),
                new_path: new_path.map(str::to_string),
                old_mode: None,
                new_mode: None,
                status,
                additions: None,
                deletions: None,
                content: DiffContent::Hunks { hunks },
            }
        }

        /// One hunk carrying one numbered line: old-numbered lines only on
        /// `removed`, new-numbered only on `added`, both on `context`.
        fn hunk(kind: LineKind, old_no: Option<u32>, new_no: Option<u32>) -> Hunk {
            Hunk {
                old_start: 1,
                old_lines: 1,
                new_start: 1,
                new_lines: 1,
                section: None,
                lines: vec![Line {
                    kind,
                    old_no,
                    new_no,
                    text: "the line".to_string(),
                    no_newline: false,
                }],
            }
        }

        /// One thread whose reply target is `id`, replyable as says.
        pub(super) fn thread(id: &str, replyable: bool) -> ReviewThread {
            ReviewThread {
                id: id.to_string(),
                path: "src/api.ts".to_string(),
                side: DiffSide::New,
                line: Some(27),
                start_side: None,
                start_line: None,
                original_line: None,
                original_start_line: None,
                resolved: false,
                outdated: false,
                replyable,
                comments: Vec::new(),
            }
        }

        /// The detail one read of `key` left under `credential_fingerprint`'s
        /// credential, carrying `files`, `threads` and the commits
        /// `head`/`base` — a recovery's stale draft is one whose basis is
        /// not this.
        pub(super) fn read_detail(
            key: &PullRequestKey,
            generation: u64,
            credential_fingerprint: CredentialFingerprint,
            files: Vec<DiffFile>,
            threads: Vec<ReviewThread>,
        ) -> ReadDetail {
            read_basis(
                key,
                generation,
                credential_fingerprint,
                "head",
                "base",
                files,
                threads,
            )
        }

        /// [`read_detail`], spelling the commits the detail carries.
        pub(super) fn read_basis(
            key: &PullRequestKey,
            generation: u64,
            credential_fingerprint: CredentialFingerprint,
            head: &str,
            base: &str,
            files: Vec<DiffFile>,
            threads: Vec<ReviewThread>,
        ) -> ReadDetail {
            ReadDetail {
                key: key.clone(),
                detail: PullRequestDetail {
                    reference: PullRequestReference {
                        provider: key.provider,
                        owner: key.owner.clone(),
                        repo: key.repo.clone(),
                        number: key.number,
                    },
                    row: row(key.number),
                    head_branch: "feature".to_string(),
                    base_branch: "main".to_string(),
                    head_commit: head.to_string(),
                    base_commit: base.to_string(),
                    author: None,
                    description: String::new(),
                    conversation: Vec::new(),
                    checks: Vec::new(),
                    threads,
                    files,
                    unlisted_files: 0,
                    read_at_unix: 1_000,
                    no_longer_listed: false,
                },
                files: Vec::new(),
                signature: RowSignature::of(&row(key.number)),
                generation,
                credential_fingerprint,
                manual_at: None,
                reused: false,
                merge_base: None,
                links: None,
            }
        }

        /// Seeds a freshly bootstrapped service with everything the draft
        /// boundaries want current: a secure GitHub token, the feature on,
        /// the current snapshot listing the row as a review-requested one
        /// whose author is `the_viewer` when `own_author` says so and
        /// another author otherwise, and a cached detail under the resolved
        /// credential. Returns the service and the resolved credential's
        /// context, whose fingerprints assert against.
        pub(super) fn seeded(
            dir: &std::path::Path,
            files: Vec<DiffFile>,
            threads: Vec<ReviewThread>,
            own_author: bool,
        ) -> (AppService, ResolvedCredentialContext) {
            let svc = AppService::bootstrap(dir.to_path_buf());
            let context = seed(&svc, files, threads, own_author);
            (svc, context)
        }

        /// [`seeded`]'s seeding, onto a service the caller built.
        pub(super) fn seed(
            svc: &AppService,
            files: Vec<DiffFile>,
            threads: Vec<ReviewThread>,
            own_author: bool,
        ) -> ResolvedCredentialContext {
            svc.set_github_token("ghpDrafts".to_string()).unwrap();
            svc.set_github_enabled(true).unwrap();
            let context = crate::github::resolve_credential(
                |name| std::env::var(name).ok(),
                || svc.settings.github_stored_credential(),
            )
            .unwrap()
            .context()
            .clone();
            let viewer = "U_viewer";
            let author_of = |viewer: &str| {
                if own_author {
                    viewer.to_string()
                } else {
                    "U_author".to_string()
                }
            };
            svc.github.set_with_context(
                GithubPullRequestsState {
                    status: PullRequestsStatus::Ok,
                    stale: false,
                    fetched_at_unix: Some(1_000),
                    authored: Vec::new(),
                    review_requested: vec![row(7)],
                    withheld: 0,
                },
                Some(context.clone()),
                Some(crate::github::GithubSnapshotIdentity::for_service_tests(
                    viewer,
                    &reference().key(),
                    "PR_node7",
                    &author_of(viewer),
                )),
            );
            let generation = svc
                .pull_request_details
                .generation(PullRequestProvider::Github);
            assert!(svc.pull_request_details.store(
                read_detail(
                    &reference().key(),
                    generation,
                    context.fingerprint(),
                    files,
                    threads,
                ),
                || true,
            ));
            context
        }

        /// The reply target the seeded detail reports replyable.
        pub(super) fn reply_input(body: &str, target: &str) -> DraftItemInput {
            DraftItemInput::NewReply {
                body: body.to_string(),
                target: target.to_string(),
            }
        }

        /// One new one-line inline item on one current line.
        pub(super) fn inline_input(
            body: &str,
            path: &str,
            side: DiffSide,
            line: u32,
        ) -> DraftItemInput {
            DraftItemInput::NewInline {
                body: body.to_string(),
                path: path.to_string(),
                side,
                line,
                start_line: None,
            }
        }

        /// The resolved context of `svc`, as the boundary would again.
        fn resolved_of(svc: &AppService) -> ResolvedCredentialContext {
            crate::github::resolve_credential(
                |name| std::env::var(name).ok(),
                || svc.settings.github_stored_credential(),
            )
            .unwrap()
            .context()
            .clone()
        }

        /// Reads the stored documents once, without changing anything.
        pub(super) fn documents(svc: &AppService) -> crate::review_action_store::ActionDocuments {
            let mut read = None;
            svc.action_store
                .transact(|found| {
                    read = Some(found.clone());
                    ((), false)
                })
                .unwrap();
            read.unwrap()
        }

        /// Concurrent creation yields one current draft
        /// (`pull-request-actions`: *Durable Review Drafts Use Optimistic
        /// Revisions* → *Concurrent creation yields one current draft*):
        /// two threads of one service, both creating, both seeing one
        /// current draft. One transaction creates it, the other's returns
        /// that draft as-is instead of making a competing one.
        #[test]
        fn concurrent_creation_yields_one_current_draft() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, _) = seeded(dir.path(), Vec::new(), Vec::new(), false);
            let reference = reference();
            let (a, b) = std::thread::scope(|scope| {
                let first = scope.spawn(|| svc.create_review_draft(&reference));
                let second = scope.spawn(|| svc.create_review_draft(&reference));
                (first.join().unwrap(), second.join().unwrap())
            });
            let (a, b) = (a.unwrap(), b.unwrap());
            assert_eq!(a.id, b.id, "one current draft for both callers");
            assert_eq!(a.revision, 1);
            assert_eq!(a.summary, "");
            assert_eq!(a.decision, ReviewDecision::Comment);
            assert_eq!(a.items, Vec::new());
            let stored = documents(&svc);
            assert_eq!(
                stored.drafts.len(),
                1,
                "no competing second draft was created"
            );
            assert!(stored.operations.is_empty());
        }

        /// The gate's structured reason blocks creation, and nothing is
        /// recorded (`pull-request-actions`: *Current State Authorises Every
        /// Draft and Submission Boundary*).
        #[test]
        fn a_gated_provider_records_no_draft() {
            let dir = tempfile::tempdir().unwrap();
            let svc = AppService::bootstrap(dir.path().to_path_buf());
            svc.set_github_token("ghpGated".to_string()).unwrap();
            svc.set_github_enabled(true).unwrap();
            assert_eq!(
                svc.create_review_draft(&reference()),
                Err(DraftMutationRefusal::Blocked {
                    reason: crate::review_actions::BlockedReason::NotListed
                })
            );
            assert!(documents(&svc).drafts.is_empty());
        }

        /// A stale expected revision refuses, changes nothing, and carries
        /// the current draft for the caller to re-read
        /// (*Durable Review Drafts Use Optimistic Revisions* → *A stale
        /// window cannot overwrite another window*).
        #[test]
        fn a_stale_expected_revision_refuses_and_carries_the_current_draft() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            svc.create_review_draft(&reference()).unwrap();
            let changed = svc
                .edit_review_draft(
                    &reference(),
                    1,
                    ReviewDecision::Comment,
                    Some("First edit.".to_string()),
                    vec![reply_input("Agreed.", "PRRT_1")],
                )
                .unwrap();
            assert_eq!(changed.revision, 2);
            assert_eq!(changed.items.len(), 1);

            // The other window's edit, made from its stale revision 1 read:
            let conflict = svc.edit_review_draft(
                &reference(),
                1,
                ReviewDecision::Comment,
                Some("The stale window's word.".to_string()),
                Vec::new(),
            );
            assert_eq!(
                conflict,
                Err(DraftMutationRefusal::StaleRevision {
                    current: Box::new(changed.clone())
                })
            );
            // Nothing changed: a well-aimed edit still applies revision 2.
            let after = svc
                .edit_review_draft(
                    &reference(),
                    2,
                    ReviewDecision::RequestChanges,
                    Some("Aimed.".to_string()),
                    Vec::new(),
                )
                .unwrap();
            assert_eq!(after.revision, 3);
            assert_eq!(after.summary, "Aimed.");
        }

        /// Bounds hold before persistence: 30 KiB exactly is stored, one
        /// more byte refused; 100 items stored, a 101st refused; and a
        /// refused mutation changes no revision or content
        /// (*Draft Items and Decisions Are Explicit and Valid* → *Draft
        /// size is bounded before persistence*).
        #[test]
        fn prose_bounds_hold_before_persistence() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            svc.create_review_draft(&reference()).unwrap();

            let atbound = "a".repeat(30 * 1024);
            let over = "a".repeat(30 * 1024 + 1);
            let accepted = svc
                .edit_review_draft(
                    &reference(),
                    1,
                    ReviewDecision::Comment,
                    Some(atbound.clone()),
                    Vec::new(),
                )
                .unwrap();
            assert_eq!(accepted.revision, 2);
            assert_eq!(accepted.summary, atbound, "30 KiB exactly is stored whole");
            assert_eq!(
                svc.edit_review_draft(
                    &reference(),
                    2,
                    ReviewDecision::Comment,
                    Some(over),
                    Vec::new()
                ),
                Err(DraftMutationRefusal::ContentTooLarge),
                "one byte past 30 KiB is refused"
            );
            assert_eq!(
                svc.action_store
                    .draft(&reference())
                    .unwrap()
                    .unwrap()
                    .draft
                    .revision,
                2,
                "the refused edit changed no revision"
            );

            // A whitespace-only summary is empty content, and so is a
            // whitespace-only body.
            assert_eq!(
                svc.edit_review_draft(
                    &reference(),
                    2,
                    ReviewDecision::Comment,
                    Some("   \n ".to_string()),
                    Vec::new()
                ),
                Err(DraftMutationRefusal::EmptyContent { at: None })
            );
            assert_eq!(
                svc.edit_review_draft(
                    &reference(),
                    2,
                    ReviewDecision::Comment,
                    None,
                    vec![reply_input(" \t\r\n", "PRRT_1")]
                ),
                Err(DraftMutationRefusal::EmptyContent { at: Some(0) })
            );

            // The item bound is on the whole edit's list: 100 replies land,
            // and carrying those 100 back plus a 101st is refused — the
            // edit is a whole-list write, so a lone reply input would
            // simply be a one-item list replacing the hundred.
            let hundred = (0..100)
                .map(|index| reply_input(&format!("Reply {index}."), "PRRT_1"))
                .collect::<Vec<_>>();
            let placed = svc
                .edit_review_draft(&reference(), 2, ReviewDecision::Comment, None, hundred)
                .unwrap();
            assert_eq!(placed.revision, 3);
            assert_eq!(placed.items.len(), 100);
            let carried = placed
                .items
                .iter()
                .map(|item| DraftItemInput::Carried { item: item.clone() })
                .collect::<Vec<_>>();
            let mut one_more = carried.clone();
            one_more.push(reply_input("One more.", "PRRT_1"));
            assert_eq!(
                svc.edit_review_draft(&reference(), 3, ReviewDecision::Comment, None, one_more),
                Err(DraftMutationRefusal::ContentTooLarge),
                "a 101st item alongside those carried back is refused"
            );
            assert_eq!(
                svc.action_store
                    .draft(&reference())
                    .unwrap()
                    .unwrap()
                    .draft
                    .revision,
                3,
                "the refused bound edit changed no revision"
            );
            // Carrying the stored 100 back keeps every item's identity
            // whole-list: same UUIDs, same content, revision moving on.
            let carried = svc
                .edit_review_draft(&reference(), 3, ReviewDecision::Comment, None, carried)
                .unwrap();
            assert_eq!(carried.revision, 4);
            assert_eq!(
                carried.items, placed.items,
                "carried items kept their UUIDs and content"
            );
        }

        /// The file keys an inline anchor may name — a renamed file's new
        /// path, a deleted file's old path — and no other path, side or
        /// line the cached detail does not show; a reply names a thread the
        /// current detail reports replyable and nothing else
        /// (*Draft Items and Decisions Are Explicit and Valid* → *A comment
        /// is anchored to one current line*).
        #[test]
        fn an_item_anchors_its_current_file_identity_side_and_line() {
            let files = vec![
                file(
                    Some("src/rename.rs"),
                    Some("src/renamed.rs"),
                    FileStatus::Renamed { similarity: None },
                    vec![hunk(LineKind::Context, Some(8), Some(9))],
                ),
                file(
                    Some("src/deleted.rs"),
                    None,
                    FileStatus::Deleted,
                    vec![hunk(LineKind::Removed, Some(9), None)],
                ),
                file(
                    None,
                    Some("src/added.rs"),
                    FileStatus::Added,
                    vec![hunk(LineKind::Added, None, Some(9))],
                ),
            ];
            let threads = vec![thread("PRRT_1", true), thread("PRRT_2", false)];
            let dir = tempfile::tempdir().unwrap();
            let (svc, _) = seeded(dir.path(), files, threads, false);
            svc.create_review_draft(&reference()).unwrap();

            // A deleted file shows only its old side — its new side anchors
            // nothing, and the request refuses at that item. A renamed
            // file's identity is its new path, a context line being
            // numbered 8 on the old side and 9 on the new one.
            assert_eq!(
                svc.edit_review_draft(
                    &reference(),
                    1,
                    ReviewDecision::Comment,
                    None,
                    vec![
                        inline_input(
                            "New side of the rename.",
                            "src/renamed.rs",
                            DiffSide::New,
                            9
                        ),
                        inline_input(
                            "The side the deletion never shows.",
                            "src/deleted.rs",
                            DiffSide::New,
                            9
                        ),
                        inline_input("The file that was added.", "src/added.rs", DiffSide::New, 9),
                    ],
                ),
                Err(DraftMutationRefusal::StaleAnchor { at: 1 }),
                "a deleted file's new side shows no line"
            );
            // The current trio: the rename's new side, the deletion's old
            // side, the addition's new side.
            let ok = svc
                .edit_review_draft(
                    &reference(),
                    1,
                    ReviewDecision::Comment,
                    None,
                    vec![
                        inline_input(
                            "New side of the rename.",
                            "src/renamed.rs",
                            DiffSide::New,
                            9,
                        ),
                        inline_input(
                            "The deleted file's old side.",
                            "src/deleted.rs",
                            DiffSide::Old,
                            9,
                        ),
                        inline_input("The file that was added.", "src/added.rs", DiffSide::New, 9),
                    ],
                )
                .unwrap();
            assert_eq!(ok.revision, 2);
            assert_eq!(ok.items.len(), 3);

            // The identities that are not keys: a renamed file's old path,
            // a line the diff does not show, a path nothing lists.
            for (at, path, side, line) in [
                (0, "src/rename.rs", DiffSide::New, 9),
                (0, "src/renamed.rs", DiffSide::Old, 9),
                (0, "src/added.rs", DiffSide::New, 27),
                (0, "src/gone.rs", DiffSide::New, 1),
            ] {
                assert_eq!(
                    svc.edit_review_draft(
                        &reference(),
                        2,
                        ReviewDecision::Comment,
                        None,
                        vec![inline_input("Anywhere.", path, side, line)],
                    ),
                    Err(DraftMutationRefusal::StaleAnchor { at }),
                    "{path} at line {line} is not a current anchor"
                );
            }

            // A reply names a current replyable thread and nothing else.
            let replies = vec![
                reply_input("Agreed.", "PRRT_1"),
                reply_input("On a thread that is not replyable.", "PRRT_2"),
            ];
            assert_eq!(
                svc.edit_review_draft(&reference(), 2, ReviewDecision::Comment, None, replies),
                Err(DraftMutationRefusal::StaleAnchor { at: 1 })
            );
            assert_eq!(
                svc.edit_review_draft(
                    &reference(),
                    2,
                    ReviewDecision::Comment,
                    None,
                    vec![reply_input("On a thread that does not exist.", "PRRT_9")]
                ),
                Err(DraftMutationRefusal::StaleAnchor { at: 0 })
            );
            assert_eq!(
                svc.action_store
                    .draft(&reference())
                    .unwrap()
                    .unwrap()
                    .draft
                    .revision,
                2,
                "every refused anchored edit left the revision alone"
            );
        }

        #[test]
        fn draft_comments_anchor_to_a_budget_withheld_file_from_the_cache() {
            let path = "src/large.rs";
            let original = file(
                Some(path),
                Some(path),
                FileStatus::Modified,
                vec![
                    hunk(LineKind::Removed, Some(9), None),
                    hunk(LineKind::Added, None, Some(10)),
                ],
            );
            let dir = tempfile::tempdir().unwrap();
            let (svc, context) = seeded(dir.path(), Vec::new(), Vec::new(), false);
            let generation = svc
                .pull_request_details
                .generation(PullRequestProvider::Github);
            let mut read = read_detail(
                &reference().key(),
                generation,
                context.fingerprint(),
                vec![original.clone()],
                Vec::new(),
            );
            let DiffContent::Hunks { hunks } = original.content else {
                unreachable!()
            };
            read.detail.files[0].content = DiffContent::Withheld;
            read.files = vec![crate::pull_request_detail::CachedFile {
                withheld: Some(hunks),
                ..Default::default()
            }];
            assert!(svc.pull_request_details.store(read, || true));
            svc.create_review_draft(&reference()).unwrap();
            assert!(matches!(
                svc.pull_request_details
                    .file(&reference().key(), path, "head", "base"),
                Ok(crate::pull_request_cache::FileAnswer::Ready(DiffFile {
                    content: DiffContent::Hunks { .. },
                    ..
                }))
            ));
            let draft = svc
                .edit_review_draft(
                    &reference(),
                    1,
                    ReviewDecision::Comment,
                    None,
                    vec![
                        inline_input("Old line", path, DiffSide::Old, 9),
                        inline_input("New line", path, DiffSide::New, 10),
                    ],
                )
                .expect("lines served from the cache are valid draft anchors");
            assert_eq!(draft.items.len(), 2);
            let carried = draft
                .items
                .into_iter()
                .map(|item| DraftItemInput::Carried { item })
                .collect();
            assert!(svc
                .edit_review_draft(&reference(), 2, ReviewDecision::Comment, None, carried)
                .is_ok());
            assert!(
                matches!(
                    svc.pull_request_details
                        .cached(&reference().key(), false)
                        .unwrap()
                        .files[0]
                        .content,
                    DiffContent::Withheld
                ),
                "anchor validation must not expand the initial detail budget"
            );
        }

        #[test]
        fn draft_comments_anchor_to_a_fetched_patchless_file() {
            use crate::pull_request_cache::FileAnswer;
            use crate::pull_request_detail::{CachedFile, FetchPaths, Fetched};

            let path = "src/large.rs";
            let original = file(
                Some(path),
                Some(path),
                FileStatus::Modified,
                vec![hunk(LineKind::Added, None, Some(10))],
            );
            let dir = tempfile::tempdir().unwrap();
            let (svc, context) = seeded(dir.path(), Vec::new(), Vec::new(), false);
            let generation = svc
                .pull_request_details
                .generation(PullRequestProvider::Github);
            let mut read = read_detail(
                &reference().key(),
                generation,
                context.fingerprint(),
                vec![original.clone()],
                Vec::new(),
            );
            read.detail.files[0].content = DiffContent::Withheld;
            read.files = vec![CachedFile {
                fetch: Some(FetchPaths {
                    old: Some(path.to_string()),
                    new: Some(path.to_string()),
                }),
                ..Default::default()
            }];
            assert!(svc.pull_request_details.store(read, || true));
            svc.create_review_draft(&reference()).unwrap();
            let edit = || {
                svc.edit_review_draft(
                    &reference(),
                    1,
                    ReviewDecision::Comment,
                    None,
                    vec![inline_input("Fetched line", path, DiffSide::New, 10)],
                )
            };
            assert_eq!(edit(), Err(DraftMutationRefusal::StaleAnchor { at: 0 }));
            let Ok(FileAnswer::Fetch(fetch)) =
                svc.pull_request_details
                    .file(&reference().key(), path, "head", "base")
            else {
                panic!("a patchless file needs its versions read")
            };
            assert!(svc.pull_request_details.keep_fetched(
                &reference().key(),
                &fetch,
                "merge",
                Fetched {
                    content: original.content,
                    hunks: None
                },
                generation,
                || true,
            ));
            assert_eq!(
                edit().expect("fetched lines are valid anchors").items.len(),
                1
            );
        }

        /// Decision capabilities are enforced on direct service calls
        /// (*Draft Items and Decisions Are Explicit and Valid*): an authored
        /// pull request offers Comment alone, another author's offers every
        /// decision.
        #[test]
        fn decision_capabilities_are_enforced_on_direct_calls() {
            let dir = tempfile::tempdir().unwrap();
            let own = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], true);
            let (svc, _) = own;
            svc.create_review_draft(&reference()).unwrap();
            for decision in [ReviewDecision::Approve, ReviewDecision::RequestChanges] {
                assert_eq!(
                    svc.edit_review_draft(
                        &reference(),
                        1,
                        decision,
                        Some("Self-approval is refused.".to_string()),
                        Vec::new()
                    ),
                    Err(DraftMutationRefusal::Blocked {
                        reason: crate::review_actions::BlockedReason::DecisionUnavailable
                    })
                );
            }
            let comment = svc
                .edit_review_draft(
                    &reference(),
                    1,
                    ReviewDecision::Comment,
                    Some("Commenting on my own.".to_string()),
                    Vec::new(),
                )
                .unwrap();
            assert_eq!(comment.revision, 2);

            // Another author's review-requested pull request: every
            // decision is offered.
            let dir = tempfile::tempdir().unwrap();
            let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            svc.create_review_draft(&reference()).unwrap();
            // An otherwise-empty approval is valid at this boundary
            // (`pull-request-actions`: *An empty approval is valid*) — an
            // approval draft proceeds without a body; its submission
            // eligibility is the freeze's part.
            let empty_approval = svc
                .edit_review_draft(&reference(), 1, ReviewDecision::Approve, None, Vec::new())
                .unwrap();
            assert_eq!(empty_approval.revision, 2);
            assert_eq!(empty_approval.decision, ReviewDecision::Approve);
            assert_eq!(empty_approval.summary, "");
            assert_eq!(empty_approval.items, Vec::new());
            let _ = svc.start_review_draft_over(&reference()).unwrap();
            for decision in [ReviewDecision::Approve, ReviewDecision::RequestChanges] {
                let accepted = svc
                    .edit_review_draft(
                        &reference(),
                        1,
                        decision,
                        Some("Asking changes.".to_string()),
                        Vec::new(),
                    )
                    .unwrap();
                assert_eq!(accepted.revision, 2);
                // Reset for the next decision's edit: Start over replaces
                // the draft and this is the only local path back to an
                // editable one without an operation.
                let restarted = svc.start_review_draft_over(&reference()).unwrap();
                assert_eq!(restarted.revision, 1);
            }
        }

        /// Start over discards rather than copies: a fresh empty draft on a
        /// fresh UUID, revision 1, the current basis, and a stamp derived
        /// from the gate's fresh resolution
        /// (*Durable Review Drafts Use Optimistic Revisions*).
        #[test]
        fn start_over_discards_instead_of_copying() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, context) =
                seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            let old = svc.create_review_draft(&reference()).unwrap();
            let oldsvc = svc
                .edit_review_draft(
                    &reference(),
                    1,
                    ReviewDecision::Approve,
                    Some("The old draft's prose.".to_string()),
                    vec![reply_input("Agreed.", "PRRT_1")],
                )
                .unwrap();
            assert_eq!(oldsvc.revision, 2);

            let restarted = svc.start_review_draft_over(&reference()).unwrap();
            assert_eq!(restarted.revision, 1, "a fresh draft's first revision");
            assert_eq!(restarted.summary, "", "no prose came across");
            assert_eq!(
                restarted.decision,
                ReviewDecision::Comment,
                "the decision restarts"
            );
            assert_eq!(restarted.items, Vec::new(), "no items came across");
            assert_ne!(restarted.id, old.id, "a fresh UUID");
            assert_eq!(
                restarted.basis,
                crate::review_actions::CommitBasis {
                    head: "head".to_string(),
                    base: "base".to_string()
                },
                "the current basis, not the old draft's"
            );

            // The stored stamp is the freshly derived one.
            let (note, stamp) = documents(&svc)
                .drafts
                .get(&crate::review_action_store::reference_key(&reference()))
                .map(|draft| (draft.draft.id.clone(), draft.stamp.clone()))
                .unwrap();
            assert_eq!(note.as_str(), restarted.id.as_str());
            assert_eq!(stamp.fingerprint, context.fingerprint().action_digest());
            assert_eq!(stamp.actor, "U_viewer");
            let stored = documents(&svc);
            assert_eq!(stored.drafts.len(), 1);
            assert!(stored.operations.is_empty(), "no provider request happened");
        }

        /// One UUID per item is what the operation ledger keys its steps
        /// on, so an edit that carries one item twice refuses like any
        /// other view of the draft that is not the current one, and nothing
        /// is stored.
        #[test]
        fn an_edit_carrying_one_item_twice_refuses() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            let draft = super::review_drafts::seeded_comment_draft(&svc);
            let item = draft.items[0].clone();
            let carried = || review_actions::DraftItemInput::Carried { item: item.clone() };

            let refused = svc.edit_review_draft(
                &reference(),
                draft.revision,
                draft.decision,
                Some(draft.summary.clone()),
                vec![carried(), carried()],
            );
            assert!(
                matches!(refused, Err(DraftMutationRefusal::StaleRevision { .. })),
                "{refused:?}"
            );
            assert_eq!(current_draft(&svc), draft, "nothing was stored");

            // Carried once, the same item is an ordinary edit.
            let kept = svc
                .edit_review_draft(
                    &reference(),
                    draft.revision,
                    draft.decision,
                    Some(draft.summary.clone()),
                    vec![carried()],
                )
                .unwrap();
            assert_eq!(kept.items, draft.items);
        }

        /// An edit validates its anchors only against the read of the
        /// draft's own commits: the gate's commit check is repeated under
        /// the cache lock that hands the detail over, so a read that stored
        /// newer commits in between lends no anchors to the old basis.
        #[test]
        fn anchors_validate_only_against_the_drafts_own_commits() {
            let key = reference().key();
            let on = |head: &str, base: &str| {
                read_basis(
                    &key,
                    0,
                    crate::credential_store::test_fingerprint("t"),
                    head,
                    base,
                    Vec::new(),
                    Vec::new(),
                )
                .detail
            };
            let basis = review_actions::CommitBasis {
                head: "head".to_string(),
                base: "base".to_string(),
            };
            assert!(detail_is_on(&on("head", "base"), &basis));
            assert!(!detail_is_on(&on("head2", "base"), &basis), "a push");
            assert!(!detail_is_on(&on("head", "base2"), &basis), "a retarget");
        }

        /// While an unfinished operation exists, Start over refuses; once
        /// the operation is terminal, the draft is replaced
        /// (*Durable Review Drafts Use Optimistic Revisions*).
        #[test]
        fn start_over_is_fenced_while_an_operation_is_unfinished() {
            use crate::review_action_store::ActionOperation;
            use crate::review_actions::OperationPhase;

            let dir = tempfile::tempdir().unwrap();
            let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            let draft = svc.create_review_draft(&reference()).unwrap();
            let (draft_id, stamp) = {
                let stored = svc.action_store.draft(&reference()).unwrap().unwrap();
                (stored.draft.id, stored.stamp)
            };
            let operation = ActionOperation {
                id: "op-1".to_string(),
                draft_id,
                frozen_revision: 1,
                frozen_draft: draft,
                stamp,
                phase: OperationPhase::Paused,
                ledger: Vec::new(),
                last_error: None,
                pending_review_id: None,
                receipt: None,
                sequence: 0,
            };
            let operation_id = operation.id.clone();
            svc.action_store
                .transact(|documents| {
                    documents.operations.insert(operation_id, operation);
                    ((), true)
                })
                .unwrap();
            assert_eq!(
                svc.start_review_draft_over(&reference()),
                Err(DraftMutationRefusal::OperationUnfinished)
            );

            // Terminal again: the draft may be replaced.
            svc.action_store
                .transact(|documents| {
                    if let Some(operation) = documents.operations.get_mut("op-1") {
                        operation.phase = OperationPhase::Abandoned;
                    }
                    ((), true)
                })
                .unwrap();
            let restarted = svc.start_review_draft_over(&reference()).unwrap();
            assert_eq!(restarted.revision, 1);
            assert_eq!(restarted.summary, "");
        }

        /// A detail eviction keeps the draft, which cannot be edited until
        /// a current authorised detail is available
        /// (*Durable Review Drafts Use Optimistic Revisions* → *A detail
        /// eviction keeps the draft*).
        #[test]
        fn a_detail_eviction_keeps_the_draft_which_edits_only_when_a_detail_returns() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, context) =
                seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            svc.create_review_draft(&reference()).unwrap();
            let current = svc
                .edit_review_draft(
                    &reference(),
                    1,
                    ReviewDecision::Comment,
                    Some("Kept.".to_string()),
                    Vec::new(),
                )
                .unwrap();
            assert_eq!(current.revision, 2);

            svc.pull_request_details.forget(PullRequestProvider::Github);
            assert_eq!(
                svc.edit_review_draft(
                    &reference(),
                    2,
                    ReviewDecision::Comment,
                    None,
                    vec![reply_input("Agreed.", "PRRT_1")]
                ),
                Err(DraftMutationRefusal::Blocked {
                    reason: crate::review_actions::BlockedReason::DetailRequired
                }),
                "no current authorised detail establishes the anchors"
            );
            let kept = svc.action_store.draft(&reference()).unwrap().unwrap();
            assert_eq!(kept.draft.revision, 2, "the evicted draft's identity holds");
            assert_eq!(kept.draft.summary, "Kept.");

            // The detail read again under the same credential brings the
            // anchors back and editing along with them.
            let generation = svc
                .pull_request_details
                .generation(PullRequestProvider::Github);
            assert!(svc.pull_request_details.store(
                read_detail(
                    &reference().key(),
                    generation,
                    context.fingerprint(),
                    Vec::new(),
                    vec![thread("PRRT_1", true)],
                ),
                || true,
            ));
            let edited = svc
                .edit_review_draft(
                    &reference(),
                    2,
                    ReviewDecision::Comment,
                    None,
                    vec![reply_input("Agreed.", "PRRT_1")],
                )
                .unwrap();
            assert_eq!(edited.revision, 3);
        }

        /// A saved (replaced) credential fences the draft's edit and its
        /// Start over — until a fresh snapshot under the new credential
        /// re-authorises Start over, which then replaces the draft with a
        /// fresh empty one on the new stamp and copies nothing
        /// (*Durable Review Drafts Use Optimistic Revisions*).
        #[test]
        fn a_credential_change_fences_edits_until_start_over_reauthours() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            svc.create_review_draft(&reference()).unwrap();
            let edited = svc
                .edit_review_draft(
                    &reference(),
                    1,
                    ReviewDecision::Comment,
                    Some("Before the change.".to_string()),
                    Vec::new(),
                )
                .unwrap();

            // The credential is replaced. The current snapshot still
            // carries the earlier credential's fingerprint until a fresh
            // read, so every gate answers fenced.
            svc.set_github_token("ghpReplaced".to_string()).unwrap();
            assert_eq!(
                svc.edit_review_draft(
                    &reference(),
                    edited.revision,
                    ReviewDecision::Comment,
                    None,
                    Vec::new()
                ),
                Err(DraftMutationRefusal::Blocked {
                    reason: crate::review_actions::BlockedReason::CredentialChanged
                })
            );
            assert_eq!(
                svc.start_review_draft_over(&reference()),
                Err(DraftMutationRefusal::Blocked {
                    reason: crate::review_actions::BlockedReason::CredentialChanged
                })
            );

            // The new credential's fresh state is in: Start over runs the
            // fresh creation gate and records the new stamp.
            svc.github.set_with_context(
                GithubPullRequestsState {
                    status: PullRequestsStatus::Ok,
                    stale: false,
                    fetched_at_unix: Some(2_000),
                    authored: Vec::new(),
                    review_requested: vec![row(7)],
                    withheld: 0,
                },
                Some(resolved_of(&svc)),
                Some(crate::github::GithubSnapshotIdentity::for_service_tests(
                    "U_viewer",
                    &reference().key(),
                    "PR_node7",
                    "U_author",
                )),
            );
            let generation = svc
                .pull_request_details
                .generation(PullRequestProvider::Github);
            assert!(svc.pull_request_details.store(
                read_detail(
                    &reference().key(),
                    generation,
                    resolved_of(&svc).fingerprint(),
                    Vec::new(),
                    vec![thread("PRRT_1", true)],
                ),
                || true,
            ));
            let restarted = svc.start_review_draft_over(&reference()).unwrap();
            assert_eq!(restarted.revision, 1);
            assert_eq!(restarted.summary, "");
            let stamp = documents(&svc)
                .drafts
                .get(&crate::review_action_store::reference_key(&reference()))
                .unwrap()
                .stamp
                .clone();
            assert_ne!(
                stamp.fingerprint, edited.basis.head,
                "a stamp's fingerprint is never a draft's basis"
            );
            assert_eq!(
                stamp.fingerprint,
                resolved_of(&svc).fingerprint().action_digest()
            );
        }

        /// A damaged `pull-request-actions.json` refuses every draft
        /// mutation in place, preserving the damaged file
        /// (*Durable Review Drafts Use Optimistic Revisions* → *Corrupt
        /// action state fails closed*).
        #[test]
        fn a_damaged_store_refuses_every_draft_mutation_in_place() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            svc.create_review_draft(&reference()).unwrap();
            let path = dir.path().join("pull-request-actions.json");
            std::fs::write(&path, "{ this is not a document").unwrap();
            let damaged = std::fs::read_to_string(&path).unwrap();

            assert!(matches!(
                svc.create_review_draft(&reference()),
                Err(DraftMutationRefusal::StoreCorrupt { .. })
            ));
            assert!(matches!(
                svc.edit_review_draft(&reference(), 1, ReviewDecision::Comment, None, Vec::new()),
                Err(DraftMutationRefusal::StoreCorrupt { .. })
            ));
            assert!(matches!(
                svc.start_review_draft_over(&reference()),
                Err(DraftMutationRefusal::StoreCorrupt { .. })
            ));
            assert_eq!(
                std::fs::read_to_string(&path).unwrap(),
                damaged,
                "the damaged file is never replaced"
            );
        }
        // ------------------------------------------------- stale-basis recovery
        //
        // The explicit recovery of a stale draft
        // (`pull-request-actions`: *Stale Commit Recovery Never Remaps an
        // Inline Comment*).

        /// Reads the pull request again as a push landing: the same
        /// credential and generation, the commits now `head2`/`base2`.
        fn push_landed(
            svc: &AppService,
            context: &ResolvedCredentialContext,
            files: Vec<DiffFile>,
            threads: Vec<ReviewThread>,
        ) {
            let generation = svc
                .pull_request_details
                .generation(PullRequestProvider::Github);
            assert!(svc.pull_request_details.store(
                read_basis(
                    &reference().key(),
                    generation,
                    context.fingerprint(),
                    "head2",
                    "base2",
                    files,
                    threads,
                ),
                || true,
            ));
        }

        /// The basis a fresh draft is created on, and the one a push moves
        /// everything onto, as the test fixtures spell them.
        fn basis(head: &str, base: &str) -> CommitBasis {
            CommitBasis {
                head: head.to_string(),
                base: base.to_string(),
            }
        }

        /// A push preserves the summary and the still-available decision,
        /// keeps a reply whose exact stable target is still replyable
        /// placed as it stood, and unplaces every inline comment — even
        /// where the new diff shows the same path, side, line and text
        /// (`pull-request-actions`: *Stale Commit Recovery Never Remaps an
        /// Inline Comment* → *A push preserves summary and unplaces
        /// comments*, *An equal-looking line is not an automatic match* and
        /// *A valid reply survives recovery*). Asked onto the now-current
        /// draft again, recovery is refused as a stale revision.
        #[test]
        fn a_push_preserves_the_summary_and_unplaces_comments() {
            let files = vec![file(
                None,
                Some("src/added.rs"),
                FileStatus::Added,
                vec![hunk(LineKind::Added, None, Some(9))],
            )];
            let dir = tempfile::tempdir().unwrap();
            let (svc, context) = seeded(
                dir.path(),
                files.clone(),
                vec![thread("PRRT_1", true)],
                false,
            );
            svc.create_review_draft(&reference()).unwrap();
            let placed = svc
                .edit_review_draft(
                    &reference(),
                    1,
                    ReviewDecision::Approve,
                    Some("The summary.".to_string()),
                    vec![
                        inline_input("On the added file.", "src/added.rs", DiffSide::New, 9),
                        reply_input("Agreed.", "PRRT_1"),
                    ],
                )
                .unwrap();
            assert_eq!(placed.revision, 2, "the placed draft's one edit");
            let anchor_id = placed.items[0].id().to_string();
            let reply_id = placed.items[1].id().to_string();

            // The push: the same file, the same line and the same text —
            // and different commits, which is what makes the draft stale.
            push_landed(&svc, &context, files, vec![thread("PRRT_1", true)]);
            let recovered = svc
                .recover_review_draft_stale_basis(&reference(), 2)
                .unwrap();
            assert_eq!(recovered.revision, 3, "recovery increments once");
            assert_eq!(
                recovered.summary, "The summary.",
                "the summary is preserved"
            );
            assert_eq!(
                recovered.decision,
                ReviewDecision::Approve,
                "a still-available decision is preserved"
            );
            assert_eq!(
                recovered.basis,
                basis("head2", "base2"),
                "the recovered revision records the current commits"
            );
            assert_eq!(
                recovered.items,
                vec![
                    DraftItem::UnplacedInline {
                        id: anchor_id.clone(),
                        body: "On the added file.".to_string(),
                        path: "src/added.rs".to_string(),
                        side: DiffSide::New,
                        line: 9,
                        start_line: None,
                        basis: basis("head", "base"),
                    },
                    DraftItem::PlacedReply {
                        id: reply_id.clone(),
                        body: "Agreed.".to_string(),
                        target: "PRRT_1".to_string(),
                    },
                ],
            );

            // Asked onto the now-current draft again, recovery answers the
            // stale caller with the current draft rather than unplacing
            // every honest anchor onto unchanged commits.
            assert_eq!(
                svc.recover_review_draft_stale_basis(&reference(), 3),
                Err(DraftMutationRefusal::StaleRevision {
                    current: Box::new(recovered.clone())
                })
            );
        }

        /// A reply whose target is gone — or merely no longer reported
        /// replyable — survives recovery only as unplaced prose retaining
        /// its body and former target, and its explicit conversion to a
        /// chosen current replyable target keeps the item's identity
        /// (`pull-request-actions`: *Stale Commit Recovery Never Remaps an
        /// Inline Comment* → *An orphaned reply requires a new explicit
        /// target*).
        #[test]
        fn an_orphaned_reply_requires_and_allows_explicit_conversion() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, context) =
                seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            svc.create_review_draft(&reference()).unwrap();
            let placed = svc
                .edit_review_draft(
                    &reference(),
                    1,
                    ReviewDecision::Comment,
                    None,
                    vec![reply_input("Agreed.", "PRRT_1")],
                )
                .unwrap();
            assert_eq!(placed.revision, 2);
            let reply_id = placed.items[0].id().to_string();

            // The push: the thread remains but is not reported replyable.
            push_landed(
                &svc,
                &context,
                Vec::new(),
                vec![thread("PRRT_1", false), thread("PRRT_2", true)],
            );
            let recovered = svc
                .recover_review_draft_stale_basis(&reference(), 2)
                .unwrap();
            assert_eq!(recovered.revision, 3);
            assert_eq!(
                recovered.items,
                vec![DraftItem::UnplacedReply {
                    id: reply_id.clone(),
                    body: "Agreed.".to_string(),
                    target: "PRRT_1".to_string(),
                }],
                "the body and former target remain, ineligible as prose alone"
            );

            // The explicit conversion: the same item re-placed, onto a
            // current replyable target this time, keeping its id.
            let converted = svc
                .edit_review_draft(
                    &reference(),
                    3,
                    ReviewDecision::Comment,
                    None,
                    vec![DraftItemInput::Carried {
                        item: DraftItem::PlacedReply {
                            id: reply_id.clone(),
                            body: "Agreed.".to_string(),
                            target: "PRRT_2".to_string(),
                        },
                    }],
                )
                .unwrap();
            assert_eq!(converted.revision, 4);
            assert_eq!(
                converted.items,
                vec![DraftItem::PlacedReply {
                    id: reply_id,
                    body: "Agreed.".to_string(),
                    target: "PRRT_2".to_string(),
                }],
                "the conversion kept the item's identity"
            );
        }

        /// An unplaced inline comment converts — keeping its id — the
        /// moment the reviewer explicitly chooses one current line, either
        /// from a recovery's unplacing or through the edit that follows it
        /// (`pull-request-actions`: *Stale Commit Recovery Never Remaps an
        /// Inline Comment* → both origins' conversion clauses).
        #[test]
        fn an_unplaced_comment_converts_by_an_explicit_line() {
            let files = vec![file(
                None,
                Some("src/added.rs"),
                FileStatus::Added,
                vec![hunk(LineKind::Added, None, Some(9))],
            )];
            let dir = tempfile::tempdir().unwrap();
            let (svc, context) = seeded(
                dir.path(),
                files.clone(),
                vec![thread("PRRT_1", true)],
                false,
            );
            svc.create_review_draft(&reference()).unwrap();
            let placed = svc
                .edit_review_draft(
                    &reference(),
                    1,
                    ReviewDecision::Comment,
                    None,
                    vec![inline_input(
                        "On the added file.",
                        "src/added.rs",
                        DiffSide::New,
                        9,
                    )],
                )
                .unwrap();
            assert_eq!(placed.revision, 2);
            let anchor_id = placed.items[0].id().to_string();

            // A push onto a diff that still shows the same line unplaces
            // the comment: its former anchor is reference text only.
            push_landed(&svc, &context, files, vec![]);
            let recovered = svc
                .recover_review_draft_stale_basis(&reference(), 2)
                .unwrap();
            assert_eq!(
                recovered.items[0],
                DraftItem::UnplacedInline {
                    id: anchor_id.clone(),
                    body: "On the added file.".to_string(),
                    path: "src/added.rs".to_string(),
                    side: DiffSide::New,
                    line: 9,
                    start_line: None,
                    basis: basis("head", "base"),
                }
            );

            // The reviewer chooses the line again: explicit, current, and
            // still the same item.
            let converted = svc
                .edit_review_draft(
                    &reference(),
                    3,
                    ReviewDecision::Comment,
                    None,
                    vec![DraftItemInput::Carried {
                        item: DraftItem::PlacedInline {
                            id: anchor_id.clone(),
                            body: "On the added file.".to_string(),
                            path: "src/added.rs".to_string(),
                            side: DiffSide::New,
                            line: 9,
                            start_line: None,
                        },
                    }],
                )
                .unwrap();
            assert_eq!(converted.revision, 4);
            assert_eq!(
                converted.items,
                vec![DraftItem::PlacedInline {
                    id: anchor_id,
                    body: "On the added file.".to_string(),
                    path: "src/added.rs".to_string(),
                    side: DiffSide::New,
                    line: 9,
                    start_line: None,
                }],
                "the conversion kept the item's identity"
            );
        }

        /// Recovery downgrades a decision whose capability no longer
        /// stands, and a confirmed operation is never rewritten onto the
        /// new commits: recovery moves the draft alone, and the frozen
        /// revision of the terminal operation keeps exactly what it
        /// confirmed (`pull-request-actions`: *Stale Commit Recovery Never
        /// Remaps an Inline Comment*).
        #[test]
        fn recovery_downgrades_the_decision_and_leaves_operations_alone() {
            use crate::review_action_store::ActionOperation;
            use crate::review_actions::OperationPhase;

            let dir = tempfile::tempdir().unwrap();
            let (svc, context) =
                seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            svc.create_review_draft(&reference()).unwrap();
            let edited = svc
                .edit_review_draft(
                    &reference(),
                    1,
                    ReviewDecision::Approve,
                    Some("Approval prose.".to_string()),
                    Vec::new(),
                )
                .unwrap();
            assert_eq!(edited.revision, 2);

            // The freeze's stand-in: a terminal operation frozen at
            // revision 2, whose content duplicates the draft's own.
            let (draft_id, stamp) = {
                let stored = svc.action_store.draft(&reference()).unwrap().unwrap();
                (stored.draft.id.clone(), stored.stamp.clone())
            };
            svc.action_store
                .transact(|documents| {
                    documents.operations.insert(
                        "op-7".to_string(),
                        ActionOperation {
                            id: "op-7".to_string(),
                            draft_id,
                            frozen_revision: 2,
                            frozen_draft: edited.clone(),
                            stamp,
                            phase: OperationPhase::Submitted,
                            ledger: Vec::new(),
                            last_error: None,
                            pending_review_id: None,
                            receipt: None,
                            sequence: 0,
                        },
                    );
                    ((), true)
                })
                .unwrap();

            // The pull request becomes the actor's own authorship, and the
            // push lands: neither the decision's availability nor the
            // commits stand as they did.
            svc.github.set_with_context(
                GithubPullRequestsState {
                    status: PullRequestsStatus::Ok,
                    stale: false,
                    fetched_at_unix: Some(2_000),
                    authored: Vec::new(),
                    review_requested: vec![row(7)],
                    withheld: 0,
                },
                Some(resolved_of(&svc)),
                Some(crate::github::GithubSnapshotIdentity::for_service_tests(
                    "U_viewer",
                    &reference().key(),
                    "PR_node7",
                    "U_viewer",
                )),
            );
            push_landed(&svc, &context, Vec::new(), vec![thread("PRRT_1", true)]);

            let recovered = svc
                .recover_review_draft_stale_basis(&reference(), 2)
                .unwrap();
            assert_eq!(recovered.revision, 3);
            assert_eq!(
                recovered.decision,
                ReviewDecision::Comment,
                "the approval its capability no longer offers is downgraded"
            );
            assert_eq!(
                recovered.summary, "Approval prose.",
                "the summary is preserved all the same"
            );

            // The confirmed operation keeps its phase and its frozen
            // revision: recovery is a draft boundary and never rewrites on
            // top of what was confirmed.
            let stored = documents(&svc);
            let operation = stored.operations.get("op-7").unwrap();
            assert_eq!(operation.phase, OperationPhase::Submitted);
            assert_eq!(operation.frozen_revision, 2);
            assert_eq!(
                operation.frozen_draft, edited,
                "the frozen content is the confirmation's, not recovery's"
            );
        }

        /// A carried item naming an id the current draft never minted is
        /// refused as a stale revision: the carried vocabulary can convert
        /// and carry the draft's own items, never invent an identity.
        #[test]
        fn a_carried_item_of_another_draft_is_a_stale_revision() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            svc.create_review_draft(&reference()).unwrap();
            let stored = svc
                .edit_review_draft(
                    &reference(),
                    1,
                    ReviewDecision::Comment,
                    None,
                    vec![reply_input("Agreed.", "PRRT_1")],
                )
                .unwrap();
            assert_eq!(stored.revision, 2);
            let phantom = DraftItemInput::Carried {
                item: DraftItem::PlacedReply {
                    id: "not-this-drafts-id".to_string(),
                    body: "From another draft.".to_string(),
                    target: "PRRT_1".to_string(),
                },
            };
            assert_eq!(
                svc.edit_review_draft(
                    &reference(),
                    2,
                    ReviewDecision::Comment,
                    None,
                    vec![phantom]
                ),
                Err(DraftMutationRefusal::StaleRevision {
                    current: Box::new(stored.clone())
                })
            );
            assert_eq!(
                svc.action_store
                    .draft(&reference())
                    .unwrap()
                    .unwrap()
                    .draft
                    .revision,
                2,
                "the refused edit changed no revision"
            );
        }
        // ------------------------------------------------------- action notices
        //
        // The dedicated invalidation broadcast
        // (`pull-request-actions`: *Review Action State Synchronises Only
        // Native Windows*).

        /// Every accepted draft mutation raises exactly one invalidation
        /// on the action channel — create, edit, Start over, recovery — a
        /// refused one raises none, and the service notices hear nothing
        /// at all: neither do the action mutations place anything on
        /// `ServiceNotice`, nor do the notices place anything on the
        /// action channel. Nothing received carries a body of prose the
        /// mutation carried or a credential-derived key. The operation
        /// kind's sample rides the same helper the freeze and
        /// confirmation boundaries (task 2.7) raise through at their
        /// transition sites, pinning the channel and payload they carry.
        #[test]
        fn draft_mutations_raise_one_invalidation_and_no_notice() {
            use crate::review_actions::{ActionInvalidation, OperationPhase};
            use tokio::sync::broadcast::error::TryRecvError;

            let dir = tempfile::tempdir().unwrap();
            let (svc, context) =
                seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            let mut invalidations = svc.subscribe_action_notices();
            let mut notices = svc.subscribe_notices();
            let mut received = Vec::new();

            let created = svc.create_review_draft(&reference()).unwrap();
            let raised = ActionInvalidation::Draft {
                reference: reference(),
                revision: 1,
            };
            assert_eq!(invalidations.try_recv().unwrap(), raised);
            received.push(raised);
            assert_eq!(created.revision, 1);

            let edited = svc
                .edit_review_draft(
                    &reference(),
                    1,
                    ReviewDecision::Comment,
                    Some("The summary.".to_string()),
                    vec![reply_input("Agreed.", "PRRT_1")],
                )
                .unwrap();
            assert_eq!(edited.revision, 2);
            let raised = ActionInvalidation::Draft {
                reference: reference(),
                revision: 2,
            };
            assert_eq!(invalidations.try_recv().unwrap(), raised);
            received.push(raised);

            // A refused mutation changed nothing: no invalidation.
            assert_eq!(
                svc.edit_review_draft(&reference(), 1, ReviewDecision::Comment, None, Vec::new()),
                Err(DraftMutationRefusal::StaleRevision {
                    current: Box::new(edited.clone())
                })
            );
            assert_eq!(invalidations.try_recv(), Err(TryRecvError::Empty));

            // Start over: one invalidation at the fresh revision 1.
            svc.start_review_draft_over(&reference()).unwrap();
            let raised = ActionInvalidation::Draft {
                reference: reference(),
                revision: 1,
            };
            assert_eq!(invalidations.try_recv().unwrap(), raised);
            received.push(raised);

            // Recovery after a push: one invalidation at the new revision.
            push_landed(&svc, &context, Vec::new(), vec![thread("PRRT_1", true)]);
            svc.recover_review_draft_stale_basis(&reference(), 1)
                .unwrap();
            let raised = ActionInvalidation::Draft {
                reference: reference(),
                revision: 2,
            };
            assert_eq!(invalidations.try_recv().unwrap(), raised);
            received.push(raised);

            // The operation kind, raised exactly as a transition site
            // will: it lands on the action channel alone.
            let raised = ActionInvalidation::Operation {
                reference: reference(),
                phase: OperationPhase::Running,
            };
            svc.notify_action(raised.clone());
            assert_eq!(invalidations.try_recv().unwrap(), raised);
            received.push(raised);

            // And the notices channel heard nothing of any of it — every
            // mutation above passed without one service notice.
            assert_eq!(notices.try_recv(), Err(TryRecvError::Empty));

            // The reverse: a service notice lands on the notices channel
            // and never on the action channel, whatever carries them
            // being different broadcasts entirely.
            svc.notify(ServiceNotice::ReviewProgressChanged(reference()));
            assert!(notices.try_recv().is_ok());
            assert_eq!(invalidations.try_recv(), Err(TryRecvError::Empty));

            // Nothing received carries prose or a credential-derived key:
            // only the canonical reference and a revision or phase.
            let wire = serde_json::to_value(&received).unwrap().to_string();
            for prose in ["The summary.", "Agreed."] {
                assert!(
                    !wire.contains(prose),
                    "draft prose {prose:?} must never ride an invalidation"
                );
            }
            for forbidden in [
                "fingerprint",
                "token",
                "credential",
                "summary",
                "items",
                "receipt",
            ] {
                assert!(
                    !wire.contains(forbidden),
                    "{forbidden} must never ride an invalidation"
                );
            }
        }
        // ----------------------------------------------------- native confirmation
        //
        // The freeze and acceptance boundaries
        // (`pull-request-actions`: *Native Confirmation Freezes One Exact
        // Draft Revision*) — the freeze as a private native value, and
        // acceptance as the atomic journal transition and one run.

        /// Creates and fills a Comment draft its tests freeze: one reply
        /// and a summary.
        pub(super) fn seeded_comment_draft(svc: &AppService) -> review_actions::ReviewDraft {
            svc.create_review_draft(&reference()).unwrap();
            svc.edit_review_draft(
                &reference(),
                1,
                ReviewDecision::Comment,
                Some("The summary.".to_string()),
                vec![reply_input("Agreed.", "PRRT_1")],
            )
            .unwrap()
        }

        /// A refusal's worded story of what the current draft is, as the
        /// store holds it under this very moment.
        pub(super) fn current_draft(svc: &AppService) -> review_actions::ReviewDraft {
            svc.action_store.draft(&reference()).unwrap().unwrap().draft
        }

        /// Cancelling or dropping a frozen confirmation creates no
        /// operation journal and sends no provider mutation, and the
        /// freeze names exactly what the confirmation shows — provider,
        /// repository, pull-request number, decision, summary presence,
        /// item counts, frozen revision — while raising no invalidation:
        /// nothing any reader would re-read changed.
        #[test]
        fn cancelling_a_freeze_writes_nothing() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            let frozen_revision = seeded_comment_draft(&svc).revision;
            let mut invalidations = svc.subscribe_action_notices();

            let (confirmation, frozen) = svc
                .freeze_review_draft(&reference(), frozen_revision)
                .unwrap();
            assert_eq!(
                confirmation,
                review_actions::NativeConfirmation {
                    reference: reference(),
                    decision: review_actions::ReviewDecision::Comment,
                    summary_present: true,
                    inline_comments: 0,
                    replies: 1,
                    frozen_revision,
                },
                "the confirmation names what the reviewer confirmed"
            );
            let stored = current_draft(&svc);
            assert_eq!(frozen.draft, stored, "the whole draft froze whole");
            assert_eq!(
                frozen.stamp,
                documents(&svc).drafts[&reference_key(&reference())].stamp
            );

            // The cancel: the frozen value is dropped, never accepted.
            drop(frozen);
            assert_eq!(
                documents(&svc).operations.len(),
                0,
                "no operation journal was created"
            );
            assert_eq!(
                svc.action_store.unfinished_operation(&reference()).unwrap(),
                None
            );
            assert_eq!(
                invalidations
                    .try_recv()
                    .map(|_| ())
                    .map_err(|error| error.to_string()),
                Err("channel empty".to_string()),
                "freezing changed no state a reader would re-read"
            );
        }

        /// A Comment draft with neither summary nor items cannot freeze,
        /// while an otherwise empty approval freezes — the per-decision
        /// content rules (`pull-request-actions`: *Draft Items and
        /// Decisions Are Explicit and Valid*).
        #[test]
        fn freezing_demands_content_per_decision() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            svc.create_review_draft(&reference()).unwrap();

            assert_eq!(
                svc.freeze_review_draft(&reference(), 1),
                Err(DraftMutationRefusal::NoContent),
                "a Comment draft has no content to confirm"
            );
            // Whitespace is not review content, which the edit boundary
            // itself refuses: no draft ever persists a whitespace summary.
            assert_eq!(
                svc.edit_review_draft(
                    &reference(),
                    1,
                    ReviewDecision::Comment,
                    Some("   ".to_string()),
                    Vec::new()
                ),
                Err(DraftMutationRefusal::EmptyContent { at: None })
            );
            // Request changes demands content the same way.
            svc.edit_review_draft(
                &reference(),
                1,
                ReviewDecision::RequestChanges,
                None,
                Vec::new(),
            )
            .unwrap();
            assert_eq!(
                svc.freeze_review_draft(&reference(), 2),
                Err(DraftMutationRefusal::NoContent)
            );
            // An empty approval is valid.
            svc.edit_review_draft(&reference(), 2, ReviewDecision::Approve, None, Vec::new())
                .unwrap();
            let (confirmation, _frozen) = svc.freeze_review_draft(&reference(), 3).unwrap();
            assert_eq!(
                confirmation,
                review_actions::NativeConfirmation {
                    reference: reference(),
                    decision: review_actions::ReviewDecision::Approve,
                    summary_present: false,
                    inline_comments: 0,
                    replies: 0,
                    frozen_revision: 3,
                }
            );
        }

        /// Two windows freeze the same revision and both accept: exactly
        /// one acceptance persists an operation and may begin provider
        /// work; the other is refused as a claimed revision before any
        /// second journal or provider mutation exists. The winning run
        /// holds its operation's execution lock the whole time, and sees
        /// the journal already live before its first request. The race is
        /// real: both acceptances run on separate threads, and the store's
        /// serialised transactions decide exactly one winner.
        #[test]
        fn two_confirmations_cannot_submit_the_same_revision() {
            use std::sync::Arc;
            use std::sync::Mutex;

            let dir = tempfile::tempdir().unwrap();
            let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            let frozen_revision = seeded_comment_draft(&svc).revision;
            let (_, first_freeze) = svc
                .freeze_review_draft(&reference(), frozen_revision)
                .unwrap();
            let (_, second_freeze) = svc
                .freeze_review_draft(&reference(), frozen_revision)
                .unwrap();
            assert_eq!(first_freeze.draft.id, second_freeze.draft.id);

            // Each thread runs its own acceptance. The one that wins sees
            // the journal live before any provider request, the frozen
            // content exactly as frozen, and the execution lock held
            // against a second acquirer — the other is refused with its
            // runner never started.
            let first_ran = Arc::new(Mutex::new(false));
            let second_ran = Arc::new(Mutex::new(false));
            let (first, second) = std::thread::scope(|scope| {
                let first = {
                    let first_ran = Arc::clone(&first_ran);
                    let svc = &svc;
                    scope.spawn(move || {
                        svc.accept_review_confirmation(first_freeze, move |svc, operation| {
                            *first_ran.lock().unwrap() = true;
                            assert_eq!(operation.phase, review_actions::OperationPhase::Running);
                            let journal = svc
                                .action_store
                                .unfinished_operation(&reference())
                                .unwrap()
                                .unwrap();
                            assert_eq!(journal.id, operation.id, "its journal went first");
                            assert_eq!(journal.frozen_draft, operation.frozen_draft);
                            assert_eq!(journal.frozen_revision, frozen_revision);
                            assert!(
                                svc.action_store
                                    .execution_lock(&operation.id)
                                    .try_lock()
                                    .unwrap()
                                    .is_none(),
                                "the run holds the operation's execution lock"
                            );
                        })
                    })
                };
                let second = {
                    let second_ran = Arc::clone(&second_ran);
                    let svc = &svc;
                    scope.spawn(move || {
                        svc.accept_review_confirmation(second_freeze, move |_svc, _operation| {
                            *second_ran.lock().unwrap() = true;
                        })
                    })
                };
                (first.join().unwrap(), second.join().unwrap())
            });

            // Exactly one acceptance may begin its work; the two threads
            // are unsynchronised, so either may be the winner.
            let (first_won, second_won) = (first.is_ok(), second.is_ok());
            assert_eq!(first_won as u8 + second_won as u8, 1);
            for refused in [&first, &second] {
                if let Err(DraftMutationRefusal::RevisionClaimed { current }) = refused {
                    assert_eq!(*current, Box::new(current_draft(&svc)));
                } else {
                    assert!(refused.is_ok(), "only the claimed revision refuses");
                }
            }
            assert_ne!(*first_ran.lock().unwrap(), *second_ran.lock().unwrap());
            assert_eq!(documents(&svc).operations.len(), 1);
        }

        /// A concurrent newer revision cannot change confirmed content:
        /// revision 2 is frozen, another window edits to revision 3, and
        /// the acceptance runs exactly the frozen revision; revision 3
        /// stays editable, and its own confirmation cannot begin until the
        /// older operation is submitted or abandoned.
        #[test]
        fn a_concurrent_newer_revision_confirms_the_frozen_one() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            let frozen = seeded_comment_draft(&svc);
            let (_, open) = svc.freeze_review_draft(&reference(), 2).unwrap();

            // Another window edits the draft to a later revision.
            let newer = svc
                .edit_review_draft(
                    &reference(),
                    2,
                    ReviewDecision::Comment,
                    Some("A later edit's summary.".to_string()),
                    vec![reply_input("A later reply.", "PRRT_1")],
                )
                .unwrap();
            assert_eq!(newer.revision, 3);

            // The acceptance runs exactly the frozen revision.
            svc.accept_review_confirmation(open, |_svc, operation| {
                assert_eq!(operation.frozen_revision, 2);
                assert_eq!(operation.frozen_draft, frozen);
            })
            .unwrap();
            let stored = documents(&svc);
            assert_eq!(stored.operations.len(), 1);
            assert_eq!(
                stored.operations.values().next().unwrap().frozen_revision,
                2
            );
            assert_eq!(
                current_draft(&svc),
                newer,
                "the newer revision is untouched by the frozen run"
            );

            // Its own confirmation cannot start yet: at most one
            // unfinished operation per canonical pull request — while
            // editing continues, revisions moving on.
            let newer_still = svc
                .edit_review_draft(
                    &reference(),
                    3,
                    ReviewDecision::Comment,
                    Some("Third.".to_string()),
                    vec![reply_input("Third reply.", "PRRT_1")],
                )
                .unwrap();
            assert_eq!(newer_still.revision, 4);
            let (_, later_open) = svc.freeze_review_draft(&reference(), 4).unwrap();
            assert_eq!(
                svc.accept_review_confirmation(later_open, |_svc, _operation| ()),
                Err(DraftMutationRefusal::OperationUnfinished)
            );
        }

        /// A Start-over replacement invalidates an older open
        /// confirmation: freeze one draft, Start over replaces it (no
        /// unfinished operation fences that), and accepting the old frozen
        /// value is refused before an operation is persisted — only the
        /// fresh empty draft remains current.
        #[test]
        fn start_over_replaces_and_invalidates_the_open_confirmation() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            let frozen_revision = seeded_comment_draft(&svc).revision;
            let (_, open) = svc
                .freeze_review_draft(&reference(), frozen_revision)
                .unwrap();

            svc.start_review_draft_over(&reference()).unwrap();
            let restarted = current_draft(&svc);
            assert_eq!(restarted.revision, 1);
            assert_ne!(restarted.id, open.draft.id);

            let ran = std::sync::Arc::new(std::sync::Mutex::new(false));
            let recorded = std::sync::Arc::clone(&ran);
            let refused = svc
                .accept_review_confirmation(open, |_svc, _operation| {
                    *recorded.lock().unwrap() = true;
                })
                .expect_err("a replaced draft's freeze does not revive");
            match refused {
                DraftMutationRefusal::StaleRevision { current } => {
                    assert_eq!(*current, restarted);
                }
                other => panic!("unexpected refusal: {other:?}"),
            }
            assert!(!*recorded.lock().unwrap());
            assert_eq!(documents(&svc).operations.len(), 0);
        }

        /// A credential change in the interval between acceptance's
        /// authorisation read — however long the dialog was open — and the
        /// first provider request fences the operation: the
        /// re-authorising gate refuses before any journal or request.
        #[test]
        fn a_credential_change_in_the_dialog_interval_refuses_acceptance() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            let frozen_revision = seeded_comment_draft(&svc).revision;
            let (_, open) = svc
                .freeze_review_draft(&reference(), frozen_revision)
                .unwrap();

            // The credential is replaced while the dialog stays open.
            svc.set_github_token("ghpReplaced".to_string()).unwrap();

            let ran = std::sync::Arc::new(std::sync::Mutex::new(false));
            let recorded = std::sync::Arc::clone(&ran);
            assert_eq!(
                svc.accept_review_confirmation(open, |_svc, _operation| {
                    *recorded.lock().unwrap() = true;
                }),
                Err(DraftMutationRefusal::Blocked {
                    reason: crate::review_actions::BlockedReason::CredentialChanged
                })
            );
            assert!(!*recorded.lock().unwrap(), "no provider request was sent");
            assert_eq!(
                documents(&svc).operations.len(),
                0,
                "no operation journal was created"
            );
        }

        /// The mandatory pre-request gate repeats after the journal is
        /// live and before the run's first mutation, so a credential that
        /// changes in that narrow interval fences the operation. The fake
        /// runner proves the journal precedes it — the operation is
        /// already durably `running` — and that the gate it hands the run
        /// re-reads current state rather than trusting acceptance's read.
        /// The refusal above did not touch the journal: the run stays
        /// live, its paused transition being the runner's own duty, which
        /// the orchestration task completes.
        #[test]
        fn the_pre_request_gate_catches_a_change_after_the_journal() {
            use crate::review_actions::BlockedReason;

            let dir = tempfile::tempdir().unwrap();
            let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            let frozen_revision = seeded_comment_draft(&svc).revision;
            let (_, open) = svc
                .freeze_review_draft(&reference(), frozen_revision)
                .unwrap();

            svc.accept_review_confirmation(open, |svc, operation| {
                // The journal precedes any provider request.
                let journal = svc
                    .action_store
                    .unfinished_operation(&reference())
                    .unwrap()
                    .unwrap();
                assert_eq!(journal.id, operation.id);
                assert_eq!(journal.phase, review_actions::OperationPhase::Running);

                // Time passes; another process replaces the credential.
                // The run's own gate re-reads the world rather than
                // trusting acceptance's read.
                svc.set_github_token("ghpReplaced".to_string()).unwrap();
                assert_eq!(
                    svc.review_operation_run_gate(
                        &operation.frozen_draft.reference,
                        &operation.stamp,
                        &operation.frozen_draft,
                    ),
                    Err(review_actions::DraftMutationRefusal::Blocked {
                        reason: BlockedReason::CredentialChanged
                    })
                );
            })
            .unwrap();
            assert_eq!(
                documents(&svc).operations.len(),
                1,
                "one journal, durable before the first request"
            );
        }

        /// The run's gate is asked fresh before *every* request, exactly as
        /// the review transport does, and each fresh ask reads the durable
        /// credential as it stands then: two threads on one shared service,
        /// another process's clear and save each land between two of the
        /// run's asks, and each one fences the next — a clear as nothing
        /// resolved at all, a save as a fingerprint that is not the stamped
        /// one (`pull-request-actions`: *Current State Authorises Every
        /// Draft and Submission Boundary*).
        #[test]
        fn each_fresh_ask_fences_a_save_and_a_clear_from_another_process() {
            use crate::review_actions::{BlockedReason, DraftMutationRefusal};
            use std::sync::mpsc;

            let dir = tempfile::tempdir().unwrap();
            let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            let frozen_revision = seeded_comment_draft(&svc).revision;
            let (_, open) = svc
                .freeze_review_draft(&reference(), frozen_revision)
                .unwrap();

            svc.accept_review_confirmation(open, |svc, operation| {
                let ask = || {
                    svc.review_operation_run_gate(
                        &operation.frozen_draft.reference,
                        &operation.stamp,
                        &operation.frozen_draft,
                    )
                };

                // The first ask, before anything committed: the run is
                // clear to send.
                assert!(
                    ask().is_ok(),
                    "before anything commits, the run is clear to send"
                );

                // Another process, another thread on the shared service,
                // acts between the run's requests. It waits for the run to
                // ask again, commits exactly one change, and answers.
                let (run_asks, landed) = mpsc::channel::<()>();
                let (other_done, other_answered) = mpsc::channel::<()>();
                let another = svc.clone();
                let other = std::thread::spawn(move || {
                    // An empty string is how a token is cleared — nothing
                    // is stored after it — and a replacement saves over
                    // what the run was stamped under.
                    for token in [String::new(), "ghpReplaced".to_string()] {
                        landed.recv().expect("the run asks again");
                        another.set_github_token(token).unwrap();
                        other_done.send(()).unwrap();
                    }
                });

                // A cleared credential: the very next fresh ask refuses
                // with the gate's answer for nothing resolved, and no
                // request follows it.
                run_asks.send(()).unwrap();
                other_answered.recv().expect("the clear landed");
                assert!(
                    matches!(
                        ask(),
                        Err(DraftMutationRefusal::Blocked {
                            reason: BlockedReason::LegacyCredential
                        })
                    ),
                    "a cleared credential fences the very next fresh ask"
                );

                // A saved replacement: the next fresh ask after it is
                // fenced by the stamp's fingerprint no longer matching.
                run_asks.send(()).unwrap();
                other_answered.recv().expect("the save landed");
                assert!(
                    matches!(
                        ask(),
                        Err(DraftMutationRefusal::Blocked {
                            reason: BlockedReason::CredentialChanged
                        })
                    ),
                    "a saved replacement fences the next fresh ask by fingerprint"
                );

                other.join().unwrap();
            })
            .unwrap();
        }

        /// A recovered draft's unplaced reply is ineligible for
        /// submission: freezing refuses at that item and persists no
        /// operation (`pull-request-actions`: *Every unplaced item SHALL
        /// be ineligible for submission until the reviewer explicitly
        /// chooses one current line ... or one current replyable thread*).
        #[test]
        fn freeze_refuses_unplaced_items() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, context) =
                seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            let frozen_revision = seeded_comment_draft(&svc).revision;

            // A push lands; explicit recovery unplaces the reply.
            let generation = svc
                .pull_request_details
                .generation(PullRequestProvider::Github);
            assert!(svc.pull_request_details.store(
                read_basis(
                    &reference().key(),
                    generation,
                    context.fingerprint(),
                    "head2",
                    "base2",
                    Vec::new(),
                    vec![thread("PRRT_1", false)]
                ),
                || true,
            ));
            svc.recover_review_draft_stale_basis(&reference(), frozen_revision)
                .unwrap();

            assert_eq!(
                svc.freeze_review_draft(&reference(), frozen_revision + 1),
                Err(DraftMutationRefusal::StaleAnchor { at: 0 })
            );
            assert_eq!(documents(&svc).operations.len(), 0);
        }

        /// Recovery is an optimistic edit like any other: asked at a
        /// revision the draft has already moved past, it refuses as a stale
        /// revision carrying the current draft, and nothing is unplaced
        /// (`pull-request-actions`: *Durable Review Drafts Use Optimistic
        /// Revisions*).
        #[test]
        fn recovery_at_an_older_revision_refuses_and_unplaces_nothing() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, context) =
                seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            let draft = seeded_comment_draft(&svc);
            push_landed(&svc, &context, Vec::new(), vec![thread("PRRT_1", true)]);

            assert_eq!(
                svc.recover_review_draft_stale_basis(&reference(), draft.revision - 1),
                Err(DraftMutationRefusal::StaleRevision {
                    current: Box::new(draft.clone())
                })
            );
            assert_eq!(current_draft(&svc), draft, "the draft is untouched");

            let recovered = svc
                .recover_review_draft_stale_basis(&reference(), draft.revision)
                .unwrap();
            assert_eq!(recovered.revision, draft.revision + 1);
            assert_eq!(recovered.basis, basis("head2", "base2"));
        }

        /// The state read says whether the draft's commits are still the
        /// pull request's: not on the commits it was created on, and so
        /// once a push lands (`pull-request-actions`: *Stale Commit Recovery
        /// Never Remaps an Inline Comment*).
        #[test]
        fn the_state_read_reports_a_stale_basis_only_after_a_push() {
            use crate::review_actions::BlockedReason;

            let dir = tempfile::tempdir().unwrap();
            let (svc, context) =
                seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            seeded_comment_draft(&svc);
            assert!(!svc.review_action_state(&reference()).unwrap().stale_basis);

            push_landed(&svc, &context, Vec::new(), vec![thread("PRRT_1", true)]);
            let state = svc.review_action_state(&reference()).unwrap();
            assert!(state.stale_basis);
            assert_eq!(state.blocked_reason, Some(BlockedReason::StaleCommits));
            assert_eq!(
                state.draft.unwrap().basis,
                basis("head", "base"),
                "a draft holding content waits for its reviewer's recovery"
            );
        }

        /// A draft that holds nothing follows a push when its state is next
        /// read: one new revision of the same draft on the current commits,
        /// announced like any other draft write, and nothing left blocked.
        /// The read after it finds nothing to move
        /// (`pull-request-actions`: *An Empty Draft Follows the Commits*).
        #[test]
        fn an_empty_draft_follows_a_push_when_its_state_is_read() {
            use crate::review_actions::ActionInvalidation;
            use tokio::sync::broadcast::error::TryRecvError;

            let dir = tempfile::tempdir().unwrap();
            let (svc, context) =
                seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            let created = svc.create_review_draft(&reference()).unwrap();
            push_landed(&svc, &context, Vec::new(), vec![thread("PRRT_1", true)]);
            let mut invalidations = svc.subscribe_action_notices();

            let state = svc.review_action_state(&reference()).unwrap();
            assert_eq!(state.blocked_reason, None);
            assert!(!state.stale_basis);
            let moved = state.draft.unwrap();
            assert_eq!(moved.id, created.id);
            assert_eq!(moved.revision, created.revision + 1);
            assert_eq!(moved.basis, basis("head2", "base2"));
            assert_eq!(moved, current_draft(&svc));
            assert_eq!(
                invalidations.try_recv().unwrap(),
                ActionInvalidation::Draft {
                    reference: reference(),
                    revision: moved.revision,
                }
            );

            let again = svc.review_action_state(&reference()).unwrap();
            assert_eq!(again.draft.unwrap(), moved);
            assert_eq!(invalidations.try_recv(), Err(TryRecvError::Empty));

            // The moved draft takes a reply on the current detail at once.
            svc.edit_review_draft(
                &reference(),
                moved.revision,
                ReviewDecision::Comment,
                None,
                vec![reply_input("Agreed.", "PRRT_1")],
            )
            .unwrap();
        }

        /// An empty draft on which the reviewer selected Approve stays on
        /// its commits after a push: the state reports it stale, and only
        /// the explicit recovery moves it.
        #[test]
        fn an_empty_draft_with_a_selected_approval_waits_for_recovery() {
            use crate::review_actions::BlockedReason;

            let dir = tempfile::tempdir().unwrap();
            let (svc, context) =
                seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            svc.create_review_draft(&reference()).unwrap();
            let approving = svc
                .edit_review_draft(&reference(), 1, ReviewDecision::Approve, None, Vec::new())
                .unwrap();
            push_landed(&svc, &context, Vec::new(), vec![thread("PRRT_1", true)]);

            let state = svc.review_action_state(&reference()).unwrap();
            assert_eq!(state.blocked_reason, Some(BlockedReason::StaleCommits));
            assert!(state.stale_basis);
            assert_eq!(state.draft.unwrap(), approving);

            let recovered = svc
                .recover_review_draft_stale_basis(&reference(), approving.revision)
                .unwrap();
            assert_eq!(recovered.basis, basis("head2", "base2"));
            assert_eq!(recovered.decision, ReviewDecision::Approve);
        }

        /// An empty draft moves only under the recovery gate: with the pull
        /// request off the provider's list the gate refuses, so the draft
        /// stays as stored and the read reports why it is blocked.
        #[test]
        fn an_empty_draft_stays_put_when_the_recovery_gate_refuses() {
            use crate::review_actions::BlockedReason;
            use tokio::sync::broadcast::error::TryRecvError;

            let dir = tempfile::tempdir().unwrap();
            let (svc, context) =
                seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            let created = svc.create_review_draft(&reference()).unwrap();
            push_landed(&svc, &context, Vec::new(), vec![thread("PRRT_1", true)]);
            svc.github.set_with_context(
                GithubPullRequestsState {
                    status: PullRequestsStatus::Ok,
                    stale: false,
                    fetched_at_unix: Some(2_000),
                    authored: Vec::new(),
                    review_requested: Vec::new(),
                    withheld: 0,
                },
                Some(context),
                None,
            );
            let mut invalidations = svc.subscribe_action_notices();

            let state = svc.review_action_state(&reference()).unwrap();
            assert_eq!(state.blocked_reason, Some(BlockedReason::NotListed));
            assert!(state.stale_basis);
            assert_eq!(state.draft.unwrap(), created);
            assert_eq!(current_draft(&svc), created);
            assert_eq!(invalidations.try_recv(), Err(TryRecvError::Empty));
        }
    }
    /// The review-operation runner (`pull-request-actions`: *Interrupted
    /// Operations Reconcile Without Automatic Mutation*, *Review Operations
    /// Respect Provider Failure Boundaries*, *Current State Authorises Every
    /// Draft and Submission Boundary*). Each test scripts one provider's
    /// replies and proves what the journal, the ledger and the wire say.
    mod review_operations {
        use super::review_drafts::{
            current_draft, read_basis, read_detail, reference, reply_input, row, seeded,
            seeded_comment_draft, thread,
        };
        use super::*;
        use crate::review_action_io::{ActionBody, ActionIo, ActionReply};
        use crate::review_actions::{
            BlockedReason, DraftItem, DraftMutationRefusal, LedgerOutcome, LedgerStep,
            OperationPhase, ReviewDecision, ReviewDraft, ReviewReceipt,
        };
        use serde_json::{json, Value};
        use std::collections::{HashMap, HashSet};
        use std::sync::{mpsc, Arc, Mutex};

        // ------------------------------------- the GitHub run's failure arms

        /// The GitHub run's stops: every refusal, rate limit, stale answer,
        /// lost reply and vanished review the runner may meet at each of its
        /// requests, and what the journal says afterwards
        /// (`pull-request-actions`: *Review Operations Respect Provider
        /// Failure Boundaries*, *GitHub Submission Owns a Commit-Pinned
        /// Pending Review*).
        mod github_run_failures {
            use super::super::review_drafts::inline_input;
            use super::*;
            use crate::github_review as gh;
            use crate::pull_request_detail::DiffSide;
            use crate::review_action_io::{permission_reason, CredentialRefused};
            use crate::review_action_store::ActionOperation;
            use crate::review_actions::worded;
            use openspec_core::{DiffContent, DiffFile, FileStatus, Hunk, Line, LineKind};
            use std::sync::atomic::{AtomicBool, Ordering};

            /// The node id the seeded snapshot trusts for the pull request.
            const NODE: &str = "PR_node7";
            const PENDING: &str = "SpecForgePendingReviews";
            const CREATE: &str = "SpecForgeCreatePendingReview";
            const ADD_REPLY: &str = "SpecForgeAddReply";
            const ADD_THREAD: &str = "SpecForgeAddThread";
            const CLEANUP: &str = "SpecForgeCommentCleanup";
            const SUBMIT: &str = "SpecForgeSubmitReview";
            const STATE: &str = "SpecForgeReviewState";
            const DELETE: &str = "SpecForgeDeleteReview";

            const GONE: &str = "the owned pending review is no longer pending on GitHub";

            /// What a stage does with one request: `None` hands it to the
            /// scripted provider, `Some` answers in its place — and
            /// `Some(None)` is a request that changed nothing and whose reply
            /// never arrived.
            type Staged = Option<Option<ActionReply>>;

            /// One test's own turn of events: the request's operation name
            /// and which of that name's requests this is, counted from one.
            type Stage = dyn Fn(&ScriptedIo, &str, usize) -> Staged + Send + Sync;

            /// The scripted provider behind one test's stage, which may
            /// answer any request itself or change the world before the
            /// provider answers it.
            struct StagedIo {
                world: Arc<ScriptedIo>,
                stage: Box<Stage>,
                seen: Mutex<HashMap<String, usize>>,
                sent: Mutex<Vec<(String, Value)>>,
            }

            impl StagedIo {
                /// Every request this run sent, by operation name, whoever
                /// answered it.
                fn calls(&self) -> Vec<String> {
                    self.sent
                        .lock()
                        .unwrap()
                        .iter()
                        .map(|(op, _)| op.clone())
                        .collect()
                }

                /// The variables of the one request sent under `op`.
                fn variables(&self, op: &str) -> Value {
                    let sent = self.sent.lock().unwrap();
                    let mut matching = sent.iter().filter(|(name, _)| name == op);
                    let (_, variables) = matching.next().expect("the request was sent");
                    assert!(matching.next().is_none(), "sent once");
                    variables.clone()
                }
            }

            impl ActionIo for StagedIo {
                fn now(&self) -> u64 {
                    self.world.now()
                }

                fn github_post(&self, token: &str, body: String) -> Option<ActionReply> {
                    let value: Value = serde_json::from_str(&body).unwrap();
                    let op = operation_name(value["query"].as_str().unwrap()).to_string();
                    let nth = {
                        let mut seen = self.seen.lock().unwrap();
                        let nth = seen.entry(op.clone()).or_insert(0);
                        *nth += 1;
                        *nth
                    };
                    self.sent
                        .lock()
                        .unwrap()
                        .push((op.clone(), value["variables"].clone()));
                    match (self.stage)(&self.world, &op, nth) {
                        Some(answer) => answer,
                        None => self.world.github_post(token, body),
                    }
                }

                fn bitbucket_get(&self, _: &str, _: &str, _: &str) -> Option<ActionReply> {
                    None
                }

                fn bitbucket_post(
                    &self,
                    _: &str,
                    _: &str,
                    _: &str,
                    _: String,
                ) -> Option<ActionReply> {
                    None
                }
            }

            /// One answer a stage gives in the provider's place.
            #[derive(Clone)]
            enum Answer {
                /// A 200 whose errors all name this kind.
                Names(&'static str),
                /// No reply at all, and no effect.
                Lost,
                /// A 200 carrying this body.
                Body(Value),
            }

            const RATE_LIMITED: Answer = Answer::Names("RATE_LIMITED");
            const FORBIDDEN: Answer = Answer::Names("FORBIDDEN");
            const UNPROCESSABLE: Answer = Answer::Names("UNPROCESSABLE");

            impl Answer {
                fn staged(&self) -> Staged {
                    match self {
                        Answer::Names(kind) => Some(reply_json(json!({
                            "errors": [{ "type": kind, "message": "scripted" }]
                        }))),
                        Answer::Lost => Some(None),
                        Answer::Body(body) => Some(reply_json(body.clone())),
                    }
                }
            }

            /// The submit's own answer naming the review in `state`.
            fn submit_answer(state: &str) -> Answer {
                Answer::Body(json!({
                    "data": { "submitPullRequestReview": { "pullRequestReview": {
                        "id": "RV_1",
                        "state": state,
                        "body": "The summary.",
                    } } }
                }))
            }

            /// The by-id state read's answer naming the review in `state`.
            fn state_answer(state: &str) -> Answer {
                Answer::Body(json!({
                    "data": { "node": { "id": "RV_1", "state": state, "body": "The summary." } }
                }))
            }

            /// The sentence a 200 naming `FORBIDDEN` is worded with.
            fn not_permitted() -> &'static str {
                permission_reason(CredentialRefused::NotPermitted)
            }

            /// The sentence a request refused after [`credential_replacer`]
            /// ran is worded with.
            fn credential_changed() -> String {
                worded(BlockedReason::CredentialChanged)
            }

            /// A seeded service whose one thread is replyable.
            fn service(dir: &std::path::Path) -> (AppService, ResolvedCredentialContext) {
                seeded(dir, Vec::new(), vec![thread("PRRT_1", true)], false)
            }

            /// Installs the scripted provider behind `stage`.
            fn stage(
                svc: &AppService,
                stage: impl Fn(&ScriptedIo, &str, usize) -> Staged + Send + Sync + 'static,
            ) -> Arc<StagedIo> {
                let io = Arc::new(StagedIo {
                    world: ScriptedIo::github_only(),
                    stage: Box::new(stage),
                    seen: Mutex::new(HashMap::new()),
                    sent: Mutex::new(Vec::new()),
                });
                svc.set_action_io_for_tests(io.clone());
                io
            }

            /// The scripted provider with nothing staged.
            fn unstaged(svc: &AppService) -> Arc<StagedIo> {
                stage(svc, |_, _, _| None)
            }

            /// A stage answering the `nth` request named `op` with `answer`.
            fn answering(
                svc: &AppService,
                op: &'static str,
                nth: usize,
                answer: Answer,
            ) -> Arc<StagedIo> {
                stage(svc, move |_, name, at| {
                    (name == op && at == nth).then(|| answer.staged()).flatten()
                })
            }

            /// Replaces the stored credential when called: every later
            /// request's clearance refuses, since the operation was stamped
            /// under the credential before it.
            fn credential_replacer(svc: &AppService) -> impl Fn() + Send + Sync + 'static {
                let settings = svc.settings.clone();
                move || {
                    settings
                        .set_github_token("ghpReplaced".to_string())
                        .unwrap()
                }
            }

            /// A stage that replaces the credential while the `nth` request
            /// named `op` is on its way, so the request after it is refused
            /// unsent.
            fn refusing_after(svc: &AppService, op: &'static str, nth: usize) -> Arc<StagedIo> {
                let replace = credential_replacer(svc);
                stage(svc, move |_, name, at| {
                    if name == op && at == nth {
                        replace();
                    }
                    None
                })
            }

            /// The current draft frozen and accepted, its run never started:
            /// the operation as a crash right after acceptance leaves it.
            fn accepted(svc: &AppService) -> ActionOperation {
                let draft = current_draft(svc);
                let (_, freeze) = svc
                    .freeze_review_draft(&reference(), draft.revision)
                    .unwrap();
                svc.accept_review_confirmation(freeze, |_svc, _operation| ())
                    .unwrap();
                last_operation(svc)
            }

            /// The operation, which the run left paused.
            fn paused(svc: &AppService) -> ActionOperation {
                let operation = last_operation(svc);
                assert_eq!(operation.phase, OperationPhase::Paused, "{operation:?}");
                operation
            }

            /// The runner's own sender over the installed provider, as each
            /// run builds it.
            fn with_sender<R>(
                svc: &AppService,
                operation: &ActionOperation,
                f: impl FnOnce(&gh::GithubReviewSender<'_>) -> R,
            ) -> R {
                let io = svc.review_action_io();
                let enabled = || provider_enabled(&svc.settings, PullRequestProvider::Github);
                let authority = GithubRequestAuthority {
                    service: svc,
                    reference: reference(),
                    stamp: operation.stamp.clone(),
                };
                let sender =
                    gh::GithubReviewSender::new(&svc.github_limits, &*io, &enabled, &authority);
                f(&sender)
            }

            /// The snapshot as a failed refresh leaves it: the same rows,
            /// credential and identities, marked stale, so no node id in it
            /// is trusted.
            fn snapshot_goes_stale(svc: &AppService) {
                svc.github.set_with_context(
                    GithubPullRequestsState {
                        status: PullRequestsStatus::Ok,
                        stale: true,
                        fetched_at_unix: Some(1_000),
                        authored: Vec::new(),
                        review_requested: vec![row(7)],
                        withheld: 0,
                    },
                    svc.github.credential_context(),
                    svc.github.identity(),
                );
            }

            /// A run paused with its owned review `RV_1` pending and nothing
            /// in its ledger: the reply's write was lost and proven absent.
            fn paused_with_an_empty_review(svc: &AppService, io: &StagedIo) -> ActionOperation {
                io.world.loss(ADD_REPLY, Loss::ReplyWithoutEffect);
                seeded_comment_draft(svc);
                submit_current(svc).unwrap();
                let operation = paused(svc);
                assert_eq!(operation.pending_review_id.as_deref(), Some("RV_1"));
                assert!(operation.ledger.is_empty(), "{:?}", operation.ledger);
                operation
            }

            /// A run paused with its reply confirmed as `C_1` on the pending
            /// review `RV_1`, still carrying its marker: the write's answer
            /// was lost and a reconciliation read found it.
            fn paused_with_a_confirmed_reply(
                svc: &AppService,
                io: &StagedIo,
            ) -> (ActionOperation, LedgerStep) {
                io.world.loss(ADD_REPLY, Loss::Reply);
                let draft = seeded_comment_draft(svc);
                submit_current(svc).unwrap();
                let operation = paused(svc);
                let step = reply_step(&draft, 0);
                assert_eq!(
                    outcome_of(&operation, &step),
                    Some(LedgerOutcome::Confirmed {
                        provider_id: Some("C_1".to_string())
                    })
                );
                (operation, step)
            }

            /// Abandons the paused operation and answers its receipt and the
            /// sentence beside it.
            fn abandoned(svc: &AppService) -> (ReviewReceipt, Option<String>) {
                svc.abandon_review_operation(&reference()).unwrap();
                let operation = last_operation(svc);
                assert_eq!(operation.phase, OperationPhase::Abandoned);
                (operation.receipt.unwrap(), operation.last_error)
            }

            /// The receipt of a cleanup that could not delete `RV_1`.
            fn remains() -> ReviewReceipt {
                ReviewReceipt {
                    review_id: None,
                    decision: None,
                    remaining_pending_review: Some("RV_1".to_string()),
                }
            }

            // ------------------------------------------------- the run's start

            /// A run whose pull request has no trusted node id in the current
            /// snapshot pauses before its first request.
            #[test]
            fn a_run_without_a_trusted_node_id_pauses_unsent() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = service(dir.path());
                let io = unstaged(&svc);
                seeded_comment_draft(&svc);
                let operation = accepted(&svc);
                snapshot_goes_stale(&svc);

                assert_eq!(svc.run_github_operation(&operation, None), Ok(()));

                assert_eq!(
                    paused(&svc).last_error.as_deref(),
                    Some("the pull request's trusted provider identity is not in the current snapshot")
                );
                assert!(io.calls().is_empty(), "nothing was sent");
            }

            /// A journal that loses the operation under its own run ends the
            /// run with no operation, after the one pass that was under way.
            #[test]
            fn an_operation_removed_under_its_run_ends_the_run() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = service(dir.path());
                let armed = Arc::new(AtomicBool::new(false));
                let io = {
                    let armed = armed.clone();
                    let store = svc.action_store.clone();
                    stage(&svc, move |_, name, _| {
                        if name == PENDING && armed.load(Ordering::SeqCst) {
                            store
                                .transact(|documents| {
                                    documents.operations.clear();
                                    ((), true)
                                })
                                .unwrap();
                        }
                        None
                    })
                };
                let (operation, _) = paused_with_a_confirmed_reply(&svc, &io);
                let before = io.calls().len();
                armed.store(true, Ordering::SeqCst);

                assert_eq!(
                    svc.run_github_operation(&operation, None),
                    Err(DraftMutationRefusal::NoOperation)
                );
                assert_eq!(io.calls()[before..], [PENDING]);
            }

            /// A run that meets a confirmed step skips it, and one that finds
            /// every step confirmed finishes from the ledger's own decision:
            /// one pass over the owned review, no write and no state read.
            #[test]
            fn a_run_over_a_fully_confirmed_journal_finishes_from_the_ledger() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = service(dir.path());
                let io = unstaged(&svc);
                let (operation, _) = paused_with_a_confirmed_reply(&svc, &io);
                for (step, provider_id) in [
                    (LedgerStep::Summary, None),
                    (LedgerStep::Decision, Some("RV_1".to_string())),
                ] {
                    svc.action_store
                        .journal_outcome(
                            &operation.id,
                            &step,
                            LedgerOutcome::Confirmed { provider_id },
                            OperationPhase::Paused,
                            None,
                        )
                        .unwrap();
                }
                let before = io.calls().len();

                assert_eq!(svc.run_github_operation(&operation, None), Ok(()));

                let finished = last_operation(&svc);
                assert_eq!(finished.phase, OperationPhase::Submitted);
                assert_eq!(
                    finished.receipt,
                    Some(ReviewReceipt {
                        review_id: Some("RV_1".to_string()),
                        decision: Some(ReviewDecision::Comment),
                        remaining_pending_review: None,
                    })
                );
                assert_eq!(io.calls()[before..], [PENDING]);
            }

            /// A run that meets a step still uncertain pauses in front of it
            /// and writes nothing: no reconciliation read has decided it.
            #[test]
            fn a_run_stops_in_front_of_an_uncertain_step() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = service(dir.path());
                // The reply's answer is lost, and so is the read after it.
                let io = answering(&svc, PENDING, 3, FORBIDDEN);
                io.world.loss(ADD_REPLY, Loss::ReplyWithoutEffect);
                let draft = seeded_comment_draft(&svc);
                submit_current(&svc).unwrap();
                let operation = paused(&svc);
                assert_eq!(
                    outcome_of(&operation, &reply_step(&draft, 0)),
                    Some(LedgerOutcome::Uncertain)
                );
                let before = io.calls().len();

                assert_eq!(svc.run_github_operation(&operation, None), Ok(()));

                let after = paused(&svc);
                assert_eq!(
                    after.last_error.as_deref(),
                    Some("the step has an attempt no reconciliation read has decided")
                );
                assert_eq!(after.ledger, operation.ledger);
                assert_eq!(io.calls()[before..], [PENDING]);
            }

            /// A run that meets a failed step pauses in front of it, naming
            /// the failure, and never sends the write again.
            #[test]
            fn a_run_stops_in_front_of_a_failed_step() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = service(dir.path());
                let io = answering(&svc, ADD_REPLY, 1, FORBIDDEN);
                let draft = seeded_comment_draft(&svc);
                submit_current(&svc).unwrap();
                let operation = paused(&svc);
                assert_eq!(
                    outcome_of(&operation, &reply_step(&draft, 0)),
                    Some(LedgerOutcome::Failed {
                        reason: not_permitted().to_string()
                    })
                );
                let before = io.calls().len();

                assert_eq!(svc.run_github_operation(&operation, None), Ok(()));

                let after = paused(&svc);
                assert_eq!(
                    after.last_error,
                    Some(format!(
                        "the step failed and is not retried under this credential: {}",
                        not_permitted()
                    ))
                );
                assert_eq!(after.ledger, operation.ledger);
                assert_eq!(io.calls()[before..], [PENDING]);
            }

            // ------------------------------------------ the owned pending review

            /// A run whose recorded review is no longer pending, and whose
            /// submit was attempted, lets the review's own state decide: a
            /// review submitted as the frozen decision finishes the operation.
            #[test]
            fn a_run_finding_its_attempted_review_gone_reads_its_state() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = service(dir.path());
                // The submit lands, its answer is lost, and so is the state
                // read after it.
                let io = answering(&svc, STATE, 1, Answer::Lost);
                io.world.loss(SUBMIT, Loss::Reply);
                seeded_comment_draft(&svc);
                submit_current(&svc).unwrap();
                let operation = paused(&svc);
                assert_eq!(
                    outcome_of(&operation, &LedgerStep::Decision),
                    Some(LedgerOutcome::Uncertain)
                );
                let before = io.calls().len();

                assert_eq!(svc.run_github_operation(&operation, None), Ok(()));

                let finished = last_operation(&svc);
                assert_eq!(finished.phase, OperationPhase::Submitted);
                assert_eq!(
                    finished
                        .receipt
                        .as_ref()
                        .and_then(|receipt| receipt.review_id.clone()),
                    Some("RV_1".to_string())
                );
                assert_eq!(io.calls()[before..], [PENDING, STATE]);
            }

            /// Resume's first pass over a recorded review is refused: the run
            /// stops there, paused with the refusal, and sends nothing else.
            #[test]
            fn a_refused_pass_over_the_recorded_review_stops_the_resume() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = service(dir.path());
                let io = answering(&svc, PENDING, 4, FORBIDDEN);
                paused_with_an_empty_review(&svc, &io);
                let before = io.calls().len();

                assert_eq!(svc.resume_review_operation(&reference()), Ok(()));

                let after = paused(&svc);
                assert_eq!(after.last_error.as_deref(), Some(not_permitted()));
                assert_eq!(after.pending_review_id.as_deref(), Some("RV_1"));
                assert_eq!(io.calls()[before..], [PENDING]);
            }

            /// A create whose answer was lost, and whose reconciling pass
            /// failed too, leaves no review recorded; Resume's first pass
            /// then adopts the marked review the create left, and never
            /// creates a second.
            #[test]
            fn resume_adopts_the_marked_review_a_lost_create_left() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = service(dir.path());
                let io = answering(&svc, PENDING, 2, FORBIDDEN);
                io.world.loss(CREATE, Loss::Reply);
                seeded_comment_draft(&svc);

                submit_current(&svc).unwrap();

                let stopped = paused(&svc);
                assert_eq!(stopped.pending_review_id, None);
                assert_eq!(stopped.last_error.as_deref(), Some(not_permitted()));
                assert_eq!(io.calls(), [PENDING, CREATE, PENDING]);

                assert_eq!(svc.resume_review_operation(&reference()), Ok(()));

                let finished = last_operation(&svc);
                assert_eq!(finished.phase, OperationPhase::Submitted);
                assert_eq!(finished.pending_review_id.as_deref(), Some("RV_1"));
                assert_eq!(count(&io.calls(), CREATE), 1, "adopted, not created again");
                assert!(io.world.submitted("RV_1").is_some());
            }

            /// A create the provider rate-limits, refuses or calls stale
            /// pauses the run with that sentence, no review recorded and no
            /// second attempt.
            #[test]
            fn a_create_the_provider_turns_down_pauses_with_its_reason() {
                for (answer, reason) in [
                    (
                        RATE_LIMITED,
                        "the provider rate-limited the pending review's creation; the deadline holds until it passes",
                    ),
                    (FORBIDDEN, not_permitted()),
                    (
                        UNPROCESSABLE,
                        "GitHub does not accept the frozen head commit for a new pending review",
                    ),
                ] {
                    let dir = tempfile::tempdir().unwrap();
                    let (svc, _) = service(dir.path());
                    let io = answering(&svc, CREATE, 1, answer);
                    seeded_comment_draft(&svc);

                    submit_current(&svc).unwrap();

                    let stopped = paused(&svc);
                    assert_eq!(stopped.last_error.as_deref(), Some(reason));
                    assert_eq!(stopped.pending_review_id, None);
                    assert!(stopped.ledger.is_empty());
                    assert_eq!(io.calls(), [PENDING, CREATE], "{reason}");
                }
            }

            /// A create whose clearance refuses is never sent, and the run
            /// pauses with the gate's own sentence.
            #[test]
            fn a_create_refused_by_its_clearance_is_not_sent() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = service(dir.path());
                let io = refusing_after(&svc, PENDING, 1);
                seeded_comment_draft(&svc);

                submit_current(&svc).unwrap();

                let stopped = paused(&svc);
                assert_eq!(stopped.last_error, Some(credential_changed()));
                assert_eq!(stopped.pending_review_id, None);
                assert_eq!(io.calls(), [PENDING]);
                assert!(io.world.reviews().is_empty());
            }

            /// A create lost without effect is retried exactly once, after a
            /// whole pass proved no marked review exists; the retry's review
            /// is recorded and the run goes on.
            #[test]
            fn a_create_proven_absent_is_retried_once() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = service(dir.path());
                let io = answering(&svc, CREATE, 1, Answer::Lost);
                seeded_comment_draft(&svc);

                submit_current(&svc).unwrap();

                let finished = last_operation(&svc);
                assert_eq!(finished.phase, OperationPhase::Submitted);
                assert_eq!(finished.pending_review_id.as_deref(), Some("RV_1"));
                assert_eq!(io.calls()[..4], [PENDING, CREATE, PENDING, CREATE]);
                assert_eq!(count(&io.calls(), CREATE), 2);
            }

            /// A create lost twice is not attempted a third time: the run
            /// pauses, unable to prove the creation either way.
            #[test]
            fn a_create_lost_twice_pauses_unproven() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = service(dir.path());
                let io = stage(&svc, |_, name, nth| {
                    // A run that never stops retrying fails here, not by
                    // running for ever.
                    assert!(name != CREATE || nth <= 2, "a third create was sent");
                    (name == CREATE).then(|| Answer::Lost.staged()).flatten()
                });
                seeded_comment_draft(&svc);

                submit_current(&svc).unwrap();

                let stopped = paused(&svc);
                assert_eq!(
                    stopped.last_error.as_deref(),
                    Some("the pending review's creation could not be proven either way")
                );
                assert_eq!(stopped.pending_review_id, None);
                assert_eq!(io.calls(), [PENDING, CREATE, PENDING, CREATE]);
            }

            // ------------------------------------------------- the whole pass

            /// A pass asked for an operation the journal does not hold reads
            /// nothing and reports no operation.
            #[test]
            fn a_pass_for_an_unknown_operation_reads_nothing() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = service(dir.path());
                let io = unstaged(&svc);
                seeded_comment_draft(&svc);
                let operation = accepted(&svc);

                let look = with_sender(&svc, &operation, |sender| {
                    svc.github_look("no-such-operation", sender, NODE)
                });

                assert!(matches!(look, Err(DraftMutationRefusal::NoOperation)));
                assert!(io.calls().is_empty());
            }

            /// A pass whose comment connections did not end within its page
            /// budget proves nothing: the run pauses before the write the
            /// pass stood in front of.
            #[test]
            fn a_pass_that_reached_its_bound_pauses_before_the_write() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = service(dir.path());
                let io = unstaged(&svc);
                io.world.github.lock().unwrap().truncate_after = Some(CREATE.to_string());
                seeded_comment_draft(&svc);

                submit_current(&svc).unwrap();

                let stopped = paused(&svc);
                assert_eq!(
                    stopped.last_error.as_deref(),
                    Some("the pending-review read reached its ten-page bound and proved nothing")
                );
                assert!(stopped.ledger.is_empty());
                assert_eq!(count(&io.calls(), ADD_REPLY), 0);
            }

            /// An unrelated pending review appearing beside the owned one
            /// pauses the run with the sentence naming both, before any
            /// content write.
            #[test]
            fn an_unrelated_review_beside_the_owned_one_pauses_the_run() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = service(dir.path());
                let io = stage(&svc, |world, name, _| {
                    if name == CREATE {
                        world.github.lock().unwrap().reviews.push(ScriptReview {
                            id: "RV_other".to_string(),
                            author: Some("U_viewer".to_string()),
                            body: "a review started on github.com".to_string(),
                            comments: Vec::new(),
                        });
                    }
                    None
                });
                seeded_comment_draft(&svc);

                submit_current(&svc).unwrap();

                let stopped = paused(&svc);
                assert_eq!(
                    stopped.last_error.as_deref(),
                    Some("the pending review carries foreign content beside unrelated pending reviews; handle it on GitHub")
                );
                assert!(stopped.ledger.is_empty());
                assert_eq!(io.calls(), [PENDING, CREATE, PENDING]);
            }

            /// A pass the provider rate-limits, calls stale or never answers
            /// pauses the run with that sentence, before the write it stood
            /// in front of.
            #[test]
            fn a_pass_the_provider_turns_down_pauses_with_its_reason() {
                for (answer, reason) in [
                    (
                        RATE_LIMITED,
                        "the provider rate-limited the pending-review read; the deadline holds until it passes",
                    ),
                    (
                        UNPROCESSABLE,
                        "the pull request's provider state is no longer current",
                    ),
                    (Answer::Lost, "the pending-review read proved nothing"),
                ] {
                    let dir = tempfile::tempdir().unwrap();
                    let (svc, _) = service(dir.path());
                    let io = answering(&svc, PENDING, 2, answer);
                    seeded_comment_draft(&svc);

                    submit_current(&svc).unwrap();

                    let stopped = paused(&svc);
                    assert_eq!(stopped.last_error.as_deref(), Some(reason));
                    assert_eq!(stopped.pending_review_id.as_deref(), Some("RV_1"));
                    assert!(stopped.ledger.is_empty());
                    assert_eq!(io.calls(), [PENDING, CREATE, PENDING], "{reason}");
                }
            }

            /// A pass whose clearance refuses is never sent, and the run
            /// pauses with the gate's own sentence.
            #[test]
            fn a_pass_refused_by_its_clearance_pauses_with_the_gates_reason() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = service(dir.path());
                let io = refusing_after(&svc, CREATE, 1);
                seeded_comment_draft(&svc);

                submit_current(&svc).unwrap();

                let stopped = paused(&svc);
                assert_eq!(stopped.last_error, Some(credential_changed()));
                assert!(stopped.ledger.is_empty());
                assert_eq!(io.calls(), [PENDING, CREATE]);
            }

            /// A pass that read its reviews is no reason to stop; handed one
            /// all the same, the stop words it as an answer it could not
            /// trust rather than as any refusal.
            #[test]
            fn stopping_over_a_read_pass_says_it_could_not_be_trusted() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = service(dir.path());
                unstaged(&svc);
                seeded_comment_draft(&svc);
                let operation = accepted(&svc);

                assert_eq!(
                    svc.stop_github_read(
                        &operation,
                        gh::PendingPass::Read {
                            reviews: Vec::new(),
                            complete: true,
                        },
                    ),
                    Ok(())
                );

                assert_eq!(
                    paused(&svc).last_error.as_deref(),
                    Some("the pending-review read answered no reviews it could trust")
                );
            }

            // ------------------------------------------------- the item write

            /// A step that carries no content has no item write: nothing is
            /// read or sent, and the run goes on.
            #[test]
            fn a_step_without_content_writes_nothing() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = service(dir.path());
                let io = unstaged(&svc);
                seeded_comment_draft(&svc);
                let operation = accepted(&svc);

                let went_on = with_sender(&svc, &operation, |sender| {
                    svc.write_github_item(&operation, sender, "RV_1", NODE, &LedgerStep::Summary)
                });

                assert_eq!(went_on, Ok(true));
                assert!(io.calls().is_empty());
                assert_eq!(last_operation(&svc), operation);
            }

            /// A step naming an item the frozen draft does not hold fails
            /// before any request.
            #[test]
            fn a_step_naming_no_frozen_item_fails_unsent() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = service(dir.path());
                let io = unstaged(&svc);
                seeded_comment_draft(&svc);
                let operation = accepted(&svc);
                let ghost = LedgerStep::Reply {
                    item: "no-such-item".to_string(),
                };

                let went_on = with_sender(&svc, &operation, |sender| {
                    svc.write_github_item(&operation, sender, "RV_1", NODE, &ghost)
                });

                assert_eq!(went_on, Ok(false));
                let stopped = paused(&svc);
                assert_eq!(
                    outcome_of(&stopped, &ghost),
                    Some(LedgerOutcome::Failed {
                        reason: "the frozen step names no item of the frozen draft".to_string()
                    })
                );
                assert!(io.calls().is_empty());
            }

            /// An item whose marker the review already carries twice is not
            /// written again: the pass before the write pauses the run.
            #[test]
            fn an_item_whose_marker_is_already_duplicated_is_not_written() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = service(dir.path());
                let io = unstaged(&svc);
                let (operation, step) = paused_with_a_confirmed_reply(&svc, &io);
                let LedgerStep::Reply { item } = &step else {
                    panic!("the seeded draft's item is a reply");
                };
                let marker = gh::item_marker(&operation.id, item);
                io.world.github.lock().unwrap().reviews[0].comments[0].body =
                    format!("{marker}{marker}Agreed.");
                let before = io.calls().len();

                let went_on = with_sender(&svc, &operation, |sender| {
                    svc.write_github_item(&operation, sender, "RV_1", NODE, &step)
                });

                assert_eq!(went_on, Ok(false));
                assert_eq!(
                    paused(&svc).last_error.as_deref(),
                    Some("the item's marker is already in the review in a form nothing may repeat")
                );
                assert_eq!(io.calls()[before..], [PENDING]);
            }

            /// A review deleted elsewhere before an item's write pauses the
            /// run in front of that write.
            #[test]
            fn a_review_gone_before_an_item_write_pauses_unwritten() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = service(dir.path());
                let io = unstaged(&svc);
                io.world.github.lock().unwrap().delete_after = Some(CREATE.to_string());
                seeded_comment_draft(&svc);

                submit_current(&svc).unwrap();

                let stopped = paused(&svc);
                assert_eq!(stopped.last_error.as_deref(), Some(GONE));
                assert!(stopped.ledger.is_empty());
                assert_eq!(io.calls(), [PENDING, CREATE, PENDING]);
            }

            /// An inline comment is written as a review thread on its frozen
            /// path, side and line, carrying its provisional body, and the
            /// thread's first comment confirms it.
            #[test]
            fn an_inline_comment_is_written_as_a_thread_on_its_frozen_line() {
                let files = vec![DiffFile {
                    old_path: None,
                    new_path: Some("src/added.rs".to_string()),
                    old_mode: None,
                    new_mode: None,
                    status: FileStatus::Added,
                    additions: None,
                    deletions: None,
                    content: DiffContent::Hunks {
                        hunks: vec![Hunk {
                            old_start: 1,
                            old_lines: 1,
                            new_start: 1,
                            new_lines: 1,
                            section: None,
                            lines: vec![Line {
                                kind: LineKind::Added,
                                old_no: None,
                                new_no: Some(9),
                                text: "the line".to_string(),
                                no_newline: false,
                            }],
                        }],
                    },
                }];
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = seeded(dir.path(), files, Vec::new(), false);
                let io = unstaged(&svc);
                svc.create_review_draft(&reference()).unwrap();
                let draft = svc
                    .edit_review_draft(
                        &reference(),
                        1,
                        ReviewDecision::Comment,
                        None,
                        vec![inline_input(
                            "On the line.",
                            "src/added.rs",
                            DiffSide::New,
                            9,
                        )],
                    )
                    .unwrap();
                let item = item_ids(&draft)[0].clone();

                submit_current(&svc).unwrap();

                let finished = last_operation(&svc);
                assert_eq!(finished.phase, OperationPhase::Submitted);
                assert_eq!(
                    outcome_of(&finished, &LedgerStep::InlineComment { item: item.clone() }),
                    Some(LedgerOutcome::Confirmed {
                        provider_id: Some("C_1".to_string())
                    })
                );
                assert_eq!(count(&io.calls(), ADD_REPLY), 0);
                let marker = gh::item_marker(&finished.id, &item);
                assert_eq!(
                    io.variables(ADD_THREAD),
                    json!({ "input": {
                        "pullRequestReviewId": "RV_1",
                        "path": "src/added.rs",
                        "line": 9,
                        "side": "RIGHT",
                        "body": gh::provisional_body(&marker, "On the line."),
                    } })
                );
            }

            /// A frozen item that is unplaced has no line or thread a write
            /// could name: its step fails, and nothing is sent for it.
            #[test]
            fn an_unplaced_frozen_item_fails_its_step_unwritten() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = service(dir.path());
                let io = unstaged(&svc);
                let draft = seeded_comment_draft(&svc);
                let step = reply_step(&draft, 0);
                let mut operation = accepted(&svc);
                let review_id = with_sender(&svc, &operation, |sender| {
                    svc.ensure_github_review(&operation, sender, NODE)
                });
                assert_eq!(review_id, Ok(Some("RV_1".to_string())));
                let DraftItem::PlacedReply { id, body, target } =
                    operation.frozen_draft.items[0].clone()
                else {
                    panic!("the seeded draft's item is a placed reply");
                };
                operation.frozen_draft.items[0] = DraftItem::UnplacedReply { id, body, target };

                let went_on = with_sender(&svc, &operation, |sender| {
                    svc.write_github_item(&operation, sender, "RV_1", NODE, &step)
                });

                assert_eq!(went_on, Ok(false));
                assert_eq!(
                    outcome_of(&paused(&svc), &step),
                    Some(LedgerOutcome::Failed {
                        reason: "a frozen step names an unplaced item, which no write may invent"
                            .to_string()
                    })
                );
                assert_eq!(io.calls(), [PENDING, CREATE, PENDING]);
            }

            /// The pass after a confirmed write finds the review gone, or is
            /// itself refused: the write stays confirmed and the run pauses
            /// before the cleanup.
            #[test]
            fn a_confirmed_write_whose_following_pass_fails_pauses_the_run() {
                for (deleted, reason) in [(true, GONE), (false, not_permitted())] {
                    let dir = tempfile::tempdir().unwrap();
                    let (svc, _) = service(dir.path());
                    let io = if deleted {
                        let io = unstaged(&svc);
                        io.world.github.lock().unwrap().delete_after = Some(ADD_REPLY.to_string());
                        io
                    } else {
                        answering(&svc, PENDING, 3, FORBIDDEN)
                    };
                    let draft = seeded_comment_draft(&svc);

                    submit_current(&svc).unwrap();

                    let stopped = paused(&svc);
                    assert_eq!(stopped.last_error.as_deref(), Some(reason));
                    assert_eq!(
                        outcome_of(&stopped, &reply_step(&draft, 0)),
                        Some(LedgerOutcome::Confirmed {
                            provider_id: Some("C_1".to_string())
                        })
                    );
                    assert_eq!(
                        io.calls(),
                        [PENDING, CREATE, PENDING, ADD_REPLY, PENDING],
                        "{reason}"
                    );
                }
            }

            /// A rate-limited item write may or may not have landed: its
            /// step stays uncertain and no read is sent across the deadline.
            #[test]
            fn a_rate_limited_item_write_stays_uncertain() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = service(dir.path());
                let io = answering(&svc, ADD_REPLY, 1, RATE_LIMITED);
                let draft = seeded_comment_draft(&svc);

                submit_current(&svc).unwrap();

                let stopped = paused(&svc);
                assert_eq!(
                    stopped.last_error.as_deref(),
                    Some("the provider rate-limited the item write; a read must decide it before any resume")
                );
                assert_eq!(
                    outcome_of(&stopped, &reply_step(&draft, 0)),
                    Some(LedgerOutcome::Uncertain)
                );
                assert_eq!(io.calls(), [PENDING, CREATE, PENDING, ADD_REPLY]);
            }

            /// An item write GitHub calls unprocessable fails its step for
            /// good: a stale anchor is never tried against another line.
            #[test]
            fn an_unprocessable_item_write_fails_its_step() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = service(dir.path());
                let io = answering(&svc, ADD_REPLY, 1, UNPROCESSABLE);
                let draft = seeded_comment_draft(&svc);

                submit_current(&svc).unwrap();

                let reason = "GitHub refused the item's anchor as unprocessable; a stale anchor is never retried against another line";
                let stopped = paused(&svc);
                assert_eq!(stopped.last_error.as_deref(), Some(reason));
                assert_eq!(
                    outcome_of(&stopped, &reply_step(&draft, 0)),
                    Some(LedgerOutcome::Failed {
                        reason: reason.to_string()
                    })
                );
                assert_eq!(io.calls(), [PENDING, CREATE, PENDING, ADD_REPLY]);
            }

            /// An item write whose clearance refuses was never sent: its
            /// attempting marker is removed, and the pause carries the gate's
            /// sentence.
            #[test]
            fn an_item_write_refused_by_its_clearance_is_proven_unsent() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = service(dir.path());
                let io = refusing_after(&svc, PENDING, 2);
                let draft = seeded_comment_draft(&svc);

                submit_current(&svc).unwrap();

                let stopped = paused(&svc);
                assert_eq!(stopped.last_error, Some(credential_changed()));
                assert_eq!(outcome_of(&stopped, &reply_step(&draft, 0)), None);
                assert_eq!(io.calls(), [PENDING, CREATE, PENDING]);
            }

            /// An item write's lost answer cannot be reconciled without a
            /// recorded review: the step stays uncertain, and nothing is read.
            #[test]
            fn a_lost_item_answer_without_a_recorded_review_stays_uncertain() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = service(dir.path());
                let io = unstaged(&svc);
                let draft = seeded_comment_draft(&svc);
                let step = reply_step(&draft, 0);
                let operation = accepted(&svc);
                assert_eq!(operation.pending_review_id, None);

                let reconciled = with_sender(&svc, &operation, |sender| {
                    svc.reconcile_github_item(&operation, &step, "marker", sender, NODE)
                });

                assert_eq!(reconciled, Ok(()));
                let stopped = paused(&svc);
                assert_eq!(
                    stopped.last_error.as_deref(),
                    Some("the item write's answer was lost and no pending review is recorded")
                );
                assert_eq!(outcome_of(&stopped, &step), Some(LedgerOutcome::Uncertain));
                assert!(io.calls().is_empty());
            }

            /// An item write's lost answer whose reconciliation read is
            /// refused stays uncertain, whether or not the write landed.
            #[test]
            fn a_lost_item_answer_with_a_refused_reconciliation_read_stays_uncertain() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = service(dir.path());
                let io = answering(&svc, PENDING, 3, FORBIDDEN);
                io.world.loss(ADD_REPLY, Loss::Reply);
                let draft = seeded_comment_draft(&svc);

                submit_current(&svc).unwrap();

                let stopped = paused(&svc);
                assert_eq!(
                    stopped.last_error.as_deref(),
                    Some("the item write's answer was lost and the reconciliation read proved nothing")
                );
                assert_eq!(
                    outcome_of(&stopped, &reply_step(&draft, 0)),
                    Some(LedgerOutcome::Uncertain)
                );
                assert_eq!(io.calls(), [PENDING, CREATE, PENDING, ADD_REPLY, PENDING]);
            }

            // ---------------------------------------------------- the submit

            /// The review is gone at the submit's first pass, with no submit
            /// attempted: the decision is left untouched, and neither a
            /// cleanup nor a state read is sent.
            #[test]
            fn a_review_gone_at_the_submits_first_pass_leaves_the_decision_untouched() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = service(dir.path());
                let io = stage(&svc, |world, name, nth| {
                    if name == PENDING && nth == 4 {
                        world.github.lock().unwrap().reviews.clear();
                    }
                    None
                });
                seeded_comment_draft(&svc);

                submit_current(&svc).unwrap();

                let stopped = paused(&svc);
                assert_eq!(stopped.last_error.as_deref(), Some(GONE));
                assert_eq!(outcome_of(&stopped, &LedgerStep::Decision), None);
                assert_eq!(
                    io.calls(),
                    [PENDING, CREATE, PENDING, ADD_REPLY, PENDING, PENDING]
                );
            }

            /// Either pass in front of the submit being refused stops the
            /// run there: before the cleanup, or after it and before the
            /// submit.
            #[test]
            fn a_refused_pass_in_front_of_the_submit_stops_the_run() {
                for (nth, cleanups) in [(4, 0), (5, 1)] {
                    let dir = tempfile::tempdir().unwrap();
                    let (svc, _) = service(dir.path());
                    let io = answering(&svc, PENDING, nth, FORBIDDEN);
                    seeded_comment_draft(&svc);

                    submit_current(&svc).unwrap();

                    let stopped = paused(&svc);
                    assert_eq!(stopped.last_error.as_deref(), Some(not_permitted()));
                    assert_eq!(outcome_of(&stopped, &LedgerStep::Decision), None);
                    assert_eq!(count(&io.calls(), PENDING), nth);
                    assert_eq!(count(&io.calls(), CLEANUP), cleanups);
                    assert_eq!(count(&io.calls(), SUBMIT), 0);
                }
            }

            /// A journal that loses the operation right before its submit
            /// ends the run with no operation, and the submit is not sent.
            #[test]
            fn an_operation_removed_before_its_submit_is_not_submitted() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = service(dir.path());
                let io = {
                    let store = svc.action_store.clone();
                    stage(&svc, move |_, name, nth| {
                        if name == PENDING && nth == 5 {
                            store
                                .transact(|documents| {
                                    documents.operations.clear();
                                    ((), true)
                                })
                                .unwrap();
                        }
                        None
                    })
                };
                seeded_comment_draft(&svc);

                assert_eq!(submit_current(&svc), Err(DraftMutationRefusal::NoOperation));
                assert_eq!(count(&io.calls(), SUBMIT), 0);
                assert_eq!(io.world.reviews().len(), 1, "the review is still pending");
            }

            /// A run paused because its submit did not land, the review
            /// still pending with its comment already clean.
            fn paused_with_an_unlanded_submit(
                svc: &AppService,
            ) -> (Arc<StagedIo>, ActionOperation) {
                let io = answering(svc, SUBMIT, 1, submit_answer("PENDING"));
                seeded_comment_draft(svc);
                submit_current(svc).unwrap();
                let operation = paused(svc);
                assert_eq!(outcome_of(&operation, &LedgerStep::Decision), None);
                (io, operation)
            }

            /// Journals the decision's outcome as some earlier submit left it.
            fn journal_decision(
                svc: &AppService,
                operation: &ActionOperation,
                outcome: LedgerOutcome,
            ) {
                svc.action_store
                    .journal_outcome(
                        &operation.id,
                        &LedgerStep::Decision,
                        outcome,
                        OperationPhase::Paused,
                        None,
                    )
                    .unwrap();
            }

            /// The submit step run over the recorded review, directly.
            fn submit_step(
                svc: &AppService,
                operation: &ActionOperation,
            ) -> Result<(), DraftMutationRefusal> {
                with_sender(svc, operation, |sender| {
                    svc.submit_github_operation(operation, sender, "RV_1", NODE)
                })
            }

            /// A submit step that finds its decision already confirmed
            /// finishes from the journal, and submits nothing.
            #[test]
            fn a_submit_step_over_a_confirmed_decision_finishes_unsent() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = service(dir.path());
                let (io, operation) = paused_with_an_unlanded_submit(&svc);
                journal_decision(
                    &svc,
                    &operation,
                    LedgerOutcome::Confirmed {
                        provider_id: Some("RV_1".to_string()),
                    },
                );
                let before = io.calls().len();

                assert_eq!(submit_step(&svc, &operation), Ok(()));

                let finished = last_operation(&svc);
                assert_eq!(finished.phase, OperationPhase::Submitted);
                assert_eq!(
                    finished
                        .receipt
                        .as_ref()
                        .and_then(|receipt| receipt.review_id.clone()),
                    Some("RV_1".to_string())
                );
                assert_eq!(io.calls()[before..], [PENDING, PENDING]);
            }

            /// A submit step that finds its decision uncertain submits
            /// nothing: the review's own state decides, and a review still
            /// pending proves the earlier submit absent.
            #[test]
            fn a_submit_step_over_an_uncertain_decision_reads_the_state() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = service(dir.path());
                let (io, operation) = paused_with_an_unlanded_submit(&svc);
                journal_decision(&svc, &operation, LedgerOutcome::Uncertain);
                let before = io.calls().len();

                assert_eq!(submit_step(&svc, &operation), Ok(()));

                let stopped = paused(&svc);
                assert_eq!(
                    stopped.last_error.as_deref(),
                    Some("the submission was proven absent; Resume may submit it again")
                );
                assert_eq!(outcome_of(&stopped, &LedgerStep::Decision), None);
                assert_eq!(io.calls()[before..], [PENDING, PENDING, STATE]);
            }

            /// A submit step that finds its decision failed pauses naming
            /// the failure, and neither submits nor reads the state.
            #[test]
            fn a_submit_step_over_a_failed_decision_is_not_retried() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = service(dir.path());
                let (io, operation) = paused_with_an_unlanded_submit(&svc);
                journal_decision(
                    &svc,
                    &operation,
                    LedgerOutcome::Failed {
                        reason: "it was dismissed".to_string(),
                    },
                );
                let before = io.calls().len();

                assert_eq!(submit_step(&svc, &operation), Ok(()));

                let stopped = paused(&svc);
                assert_eq!(
                    stopped.last_error.as_deref(),
                    Some("the decision failed and is not retried: it was dismissed")
                );
                assert_eq!(
                    outcome_of(&stopped, &LedgerStep::Decision),
                    Some(LedgerOutcome::Failed {
                        reason: "it was dismissed".to_string()
                    })
                );
                assert_eq!(io.calls()[before..], [PENDING, PENDING]);
            }

            /// A submit step that finds the review gone after a submit was
            /// attempted lets the review's state decide: submitted as the
            /// frozen decision, it finishes the operation.
            #[test]
            fn a_submit_step_finding_its_attempted_review_gone_reads_its_state() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = service(dir.path());
                let (io, operation) = paused_with_an_unlanded_submit(&svc);
                journal_decision(&svc, &operation, LedgerOutcome::Uncertain);
                {
                    let mut world = io.world.github.lock().unwrap();
                    world.reviews.clear();
                    world.submitted.insert(
                        "RV_1".to_string(),
                        ("COMMENTED".to_string(), "The summary.".to_string()),
                    );
                }
                let before = io.calls().len();

                assert_eq!(submit_step(&svc, &operation), Ok(()));

                assert_eq!(last_operation(&svc).phase, OperationPhase::Submitted);
                assert_eq!(io.calls()[before..], [PENDING, STATE]);
            }

            /// A submit that did not land is proven absent by its own answer;
            /// Resume submits it again, without cleaning the already clean
            /// comment a second time.
            #[test]
            fn resume_submits_again_after_a_submit_that_did_not_land() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = service(dir.path());
                let (io, operation) = paused_with_an_unlanded_submit(&svc);
                assert_eq!(
                    operation.last_error.as_deref(),
                    Some("the submission did not land; Resume may submit it again")
                );

                assert_eq!(svc.resume_review_operation(&reference()), Ok(()));

                assert_eq!(last_operation(&svc).phase, OperationPhase::Submitted);
                assert_eq!(count(&io.calls(), CLEANUP), 1);
                assert_eq!(count(&io.calls(), SUBMIT), 2);
                assert_eq!(
                    io.world.submitted("RV_1"),
                    Some(("COMMENTED".to_string(), "The summary.".to_string()))
                );
            }

            /// What each answer to the submit leaves of the decision: failed
            /// for good, uncertain until a read decides, each with its own
            /// sentence — and never a second submit.
            #[test]
            fn a_submit_the_provider_turns_down_settles_the_decision_by_its_answer() {
                let failed = |reason: &str| {
                    Some(LedgerOutcome::Failed {
                        reason: reason.to_string(),
                    })
                };
                let uncertain = Some(LedgerOutcome::Uncertain);
                for (answer, reason, outcome) in [
                    (
                        submit_answer("DISMISSED"),
                        "the pending review was dismissed by another client",
                        failed("the pending review was dismissed by another client"),
                    ),
                    (
                        submit_answer("SOMETHING_NEW"),
                        "the submission's answer named no state this build trusts",
                        uncertain.clone(),
                    ),
                    (
                        RATE_LIMITED,
                        "the provider rate-limited the submission; a read must decide it before any resume",
                        uncertain.clone(),
                    ),
                    (FORBIDDEN, not_permitted(), failed(not_permitted())),
                    (
                        UNPROCESSABLE,
                        "GitHub refused the submission as stale",
                        failed("GitHub refused the submission as stale"),
                    ),
                ] {
                    let dir = tempfile::tempdir().unwrap();
                    let (svc, _) = service(dir.path());
                    let io = answering(&svc, SUBMIT, 1, answer);
                    seeded_comment_draft(&svc);

                    submit_current(&svc).unwrap();

                    let stopped = paused(&svc);
                    assert_eq!(stopped.last_error.as_deref(), Some(reason));
                    assert_eq!(outcome_of(&stopped, &LedgerStep::Decision), outcome);
                    assert_eq!(io.calls().last().map(String::as_str), Some(SUBMIT));
                    assert_eq!(count(&io.calls(), SUBMIT), 1);
                }
            }

            /// A submit whose clearance refuses was never sent: its
            /// attempting marker is removed and the review stays pending.
            #[test]
            fn a_submit_refused_by_its_clearance_is_proven_unsent() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = service(dir.path());
                let io = refusing_after(&svc, PENDING, 5);
                seeded_comment_draft(&svc);

                submit_current(&svc).unwrap();

                let stopped = paused(&svc);
                assert_eq!(stopped.last_error, Some(credential_changed()));
                assert_eq!(outcome_of(&stopped, &LedgerStep::Decision), None);
                assert_eq!(count(&io.calls(), SUBMIT), 0);
                assert_eq!(io.world.reviews().len(), 1);
            }

            // ----------------------------------------------- the marker cleanup

            /// The run from its decision step, directly: the content steps
            /// before it are skipped, whatever the ledger holds for them.
            fn run_from_the_decision(svc: &AppService, operation: &ActionOperation) {
                assert_eq!(
                    svc.run_github_operation(operation, Some(&LedgerStep::Decision)),
                    Ok(())
                );
            }

            /// A submit step reached while a content step has no ledger
            /// entry stops before any cleanup or submit.
            #[test]
            fn a_content_step_without_a_ledger_entry_stops_the_submit() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = service(dir.path());
                let io = unstaged(&svc);
                seeded_comment_draft(&svc);
                let operation = accepted(&svc);

                run_from_the_decision(&svc, &operation);

                let stopped = paused(&svc);
                assert_eq!(
                    stopped.last_error.as_deref(),
                    Some("a content step has no ledger entry before submission")
                );
                assert!(stopped.ledger.is_empty());
                assert_eq!(io.calls(), [PENDING, CREATE, PENDING]);
            }

            /// A submit step reached while a content step is confirmed
            /// without a provider id, or not confirmed at all, stops before
            /// any cleanup or submit.
            #[test]
            fn a_content_step_without_a_confirmed_comment_id_stops_the_submit() {
                for outcome in [
                    LedgerOutcome::Confirmed { provider_id: None },
                    LedgerOutcome::Uncertain,
                ] {
                    let dir = tempfile::tempdir().unwrap();
                    let (svc, _) = service(dir.path());
                    let io = unstaged(&svc);
                    let draft = seeded_comment_draft(&svc);
                    let operation = accepted(&svc);
                    svc.action_store
                        .journal_outcome(
                            &operation.id,
                            &reply_step(&draft, 0),
                            outcome.clone(),
                            OperationPhase::Running,
                            None,
                        )
                        .unwrap();

                    run_from_the_decision(&svc, &operation);

                    let stopped = paused(&svc);
                    assert_eq!(
                        stopped.last_error.as_deref(),
                        Some("a content step has no confirmed provider id before submission")
                    );
                    assert_eq!(outcome_of(&stopped, &reply_step(&draft, 0)), Some(outcome));
                    assert_eq!(io.calls(), [PENDING, CREATE, PENDING]);
                }
            }

            /// A submit step whose confirmed comment the owned review does
            /// not list stops before any cleanup or submit.
            #[test]
            fn a_confirmed_comment_missing_from_the_review_stops_the_submit() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = service(dir.path());
                let io = unstaged(&svc);
                let draft = seeded_comment_draft(&svc);
                let operation = accepted(&svc);
                svc.action_store
                    .journal_outcome(
                        &operation.id,
                        &reply_step(&draft, 0),
                        LedgerOutcome::Confirmed {
                            provider_id: Some("C_elsewhere".to_string()),
                        },
                        OperationPhase::Running,
                        None,
                    )
                    .unwrap();

                run_from_the_decision(&svc, &operation);

                assert_eq!(
                    paused(&svc).last_error.as_deref(),
                    Some("a confirmed comment is missing from the owned pending review")
                );
                assert_eq!(io.calls(), [PENDING, CREATE, PENDING]);
            }

            /// A confirmed comment whose body is neither its frozen prose nor
            /// its provisional form was edited by another hand: no cleanup
            /// overwrites it and nothing is submitted.
            #[test]
            fn a_confirmed_comment_edited_elsewhere_is_never_overwritten() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = service(dir.path());
                let io = unstaged(&svc);
                paused_with_a_confirmed_reply(&svc, &io);
                io.world.github.lock().unwrap().reviews[0].comments[0].body =
                    "Edited on github.com.".to_string();

                assert_eq!(svc.resume_review_operation(&reference()), Ok(()));

                assert_eq!(
                    paused(&svc).last_error.as_deref(),
                    Some("an owned pending comment carries content this operation did not write")
                );
                assert_eq!(count(&io.calls(), CLEANUP), 0);
                assert_eq!(count(&io.calls(), SUBMIT), 0);
                assert_eq!(
                    io.world.reviews()[0].comments[0].body,
                    "Edited on github.com."
                );
            }

            /// A cleanup edit the provider rate-limits, refuses or calls
            /// stale pauses the run with that sentence, before any submit.
            #[test]
            fn a_cleanup_the_provider_turns_down_pauses_before_the_submit() {
                for (answer, reason) in [
                    (
                        RATE_LIMITED,
                        "the provider rate-limited a cleanup edit; the deadline holds until it passes",
                    ),
                    (FORBIDDEN, not_permitted()),
                    (UNPROCESSABLE, "GitHub refused the cleanup edit as stale"),
                ] {
                    let dir = tempfile::tempdir().unwrap();
                    let (svc, _) = service(dir.path());
                    let io = answering(&svc, CLEANUP, 1, answer);
                    let draft = seeded_comment_draft(&svc);

                    submit_current(&svc).unwrap();

                    let stopped = paused(&svc);
                    assert_eq!(stopped.last_error.as_deref(), Some(reason));
                    assert_eq!(
                        outcome_of(&stopped, &reply_step(&draft, 0)),
                        Some(LedgerOutcome::Confirmed {
                            provider_id: Some("C_1".to_string())
                        })
                    );
                    assert_eq!(io.calls().last().map(String::as_str), Some(CLEANUP));
                    assert_eq!(count(&io.calls(), CLEANUP), 1, "{reason}");
                }
            }

            /// A cleanup edit whose clearance refuses is never sent, and the
            /// run pauses with the gate's own sentence.
            #[test]
            fn a_cleanup_refused_by_its_clearance_is_not_sent() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = service(dir.path());
                let io = refusing_after(&svc, PENDING, 4);
                seeded_comment_draft(&svc);

                submit_current(&svc).unwrap();

                assert_eq!(paused(&svc).last_error, Some(credential_changed()));
                assert_eq!(count(&io.calls(), CLEANUP), 0);
                assert_eq!(count(&io.calls(), SUBMIT), 0);
            }

            /// A cleanup edit whose answer is lost, and whose reconciling
            /// pass is refused too, cannot be reconciled: the run pauses
            /// saying so and submits nothing.
            #[test]
            fn a_lost_cleanup_answer_with_a_refused_pass_is_not_reconciled() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = service(dir.path());
                let io = answering(&svc, PENDING, 5, FORBIDDEN);
                io.world.loss(CLEANUP, Loss::Reply);
                seeded_comment_draft(&svc);

                submit_current(&svc).unwrap();

                assert_eq!(
                    paused(&svc).last_error.as_deref(),
                    Some("the cleanup edit's result could not be reconciled")
                );
                assert_eq!(io.calls().last().map(String::as_str), Some(PENDING));
                assert_eq!(count(&io.calls(), SUBMIT), 0);
            }

            // ------------------------------------------- the review's state read

            /// The state read asked for an operation the journal does not
            /// hold reads nothing and reports no operation.
            #[test]
            fn a_state_read_for_an_unknown_operation_reads_nothing() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = service(dir.path());
                let io = unstaged(&svc);
                seeded_comment_draft(&svc);
                let mut unknown = accepted(&svc);
                unknown.id = "no-such-operation".to_string();

                let read = with_sender(&svc, &unknown, |sender| {
                    svc.reconcile_github_final(&unknown, sender, "RV_1")
                });

                assert_eq!(read, Err(DraftMutationRefusal::NoOperation));
                assert!(io.calls().is_empty());
            }

            /// A lost submit answer is decided only by a state read that
            /// names the review submitted or pending: every other answer
            /// leaves the decision uncertain, never failed and never absent,
            /// with the sentence for what the read came to.
            #[test]
            fn a_state_read_that_proves_nothing_leaves_the_decision_uncertain() {
                for (answer, reason) in [
                    (
                        state_answer("DISMISSED"),
                        "the review's state is not one this build trusts",
                    ),
                    (
                        RATE_LIMITED,
                        "the provider rate-limited the review's state read",
                    ),
                    (
                        UNPROCESSABLE,
                        "the review's state read was refused as stale",
                    ),
                    (
                        Answer::Body(json!({ "data": { "node": null } })),
                        "the operation's review no longer exists on GitHub; nothing was submitted",
                    ),
                    (Answer::Lost, "the review's state could not be read"),
                ] {
                    let dir = tempfile::tempdir().unwrap();
                    let (svc, _) = service(dir.path());
                    let io = answering(&svc, STATE, 1, answer);
                    io.world.loss(SUBMIT, Loss::Reply);
                    seeded_comment_draft(&svc);

                    submit_current(&svc).unwrap();

                    let stopped = paused(&svc);
                    assert_eq!(stopped.last_error.as_deref(), Some(reason));
                    assert_eq!(
                        outcome_of(&stopped, &LedgerStep::Decision),
                        Some(LedgerOutcome::Uncertain),
                        "{reason}"
                    );
                    assert_eq!(count(&io.calls(), SUBMIT), 1);
                    assert_eq!(count(&io.calls(), STATE), 1);
                }
            }

            /// A state read whose clearance refuses is never sent, and the
            /// lost submit's decision stays uncertain under the gate's
            /// sentence.
            #[test]
            fn a_state_read_refused_by_its_clearance_leaves_the_decision_uncertain() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = service(dir.path());
                let io = refusing_after(&svc, SUBMIT, 1);
                io.world.loss(SUBMIT, Loss::Reply);
                seeded_comment_draft(&svc);

                submit_current(&svc).unwrap();

                let stopped = paused(&svc);
                assert_eq!(stopped.last_error, Some(credential_changed()));
                assert_eq!(
                    outcome_of(&stopped, &LedgerStep::Decision),
                    Some(LedgerOutcome::Uncertain)
                );
                assert_eq!(count(&io.calls(), STATE), 0);
            }

            // ------------------------------------- a paused run's reconciliation

            /// A run paused with its reply's write uncertain: the answer was
            /// lost, and the read after it refused.
            fn paused_with_an_uncertain_reply(
                svc: &AppService,
            ) -> (Arc<StagedIo>, ActionOperation, LedgerStep) {
                let io = answering(svc, PENDING, 3, FORBIDDEN);
                io.world.loss(ADD_REPLY, Loss::ReplyWithoutEffect);
                let draft = seeded_comment_draft(svc);
                submit_current(svc).unwrap();
                let operation = paused(svc);
                let step = reply_step(&draft, 0);
                assert_eq!(
                    outcome_of(&operation, &step),
                    Some(LedgerOutcome::Uncertain)
                );
                (io, operation, step)
            }

            /// Without a trusted node id nothing can be read: the uncertain
            /// write stays exactly as it was.
            #[test]
            fn a_reconciliation_without_a_trusted_node_id_reads_nothing() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = service(dir.path());
                let (io, operation, _) = paused_with_an_uncertain_reply(&svc);
                snapshot_goes_stale(&svc);
                let before = io.calls().len();

                assert_eq!(svc.reconcile_github_operation(&operation), Ok(()));

                assert_eq!(last_operation(&svc), operation);
                assert_eq!(io.calls().len(), before);
            }

            /// A reconciliation of an operation the journal no longer holds
            /// stops without a read.
            #[test]
            fn a_reconciliation_of_an_unknown_operation_reads_nothing() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = service(dir.path());
                let (io, mut operation, _) = paused_with_an_uncertain_reply(&svc);
                let stored = operation.clone();
                operation.id = "no-such-operation".to_string();
                let before = io.calls().len();

                assert_eq!(svc.reconcile_github_operation(&operation), Ok(()));

                assert_eq!(last_operation(&svc), stored);
                assert_eq!(io.calls().len(), before);
            }

            /// A step the journal has since dropped — proven absent after
            /// the caller read the operation — is not read for again.
            #[test]
            fn a_reconciliation_skips_a_step_the_journal_no_longer_holds() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = service(dir.path());
                let (io, operation, step) = paused_with_an_uncertain_reply(&svc);
                let settled = svc
                    .action_store
                    .journal_absent(&operation.id, &step, None)
                    .unwrap();
                let before = io.calls().len();

                assert_eq!(svc.reconcile_github_operation(&operation), Ok(()));

                assert_eq!(last_operation(&svc), settled);
                assert_eq!(io.calls().len(), before);
            }

            /// An uncertain summary has no read of its own, and an uncertain
            /// decision without a recorded review has no review to read:
            /// both stay uncertain and nothing is sent.
            #[test]
            fn an_uncertain_summary_or_reviewless_decision_is_left_alone() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = service(dir.path());
                let io = unstaged(&svc);
                seeded_comment_draft(&svc);
                let accepted = accepted(&svc);
                for step in [LedgerStep::Summary, LedgerStep::Decision] {
                    svc.action_store
                        .journal_outcome(
                            &accepted.id,
                            &step,
                            LedgerOutcome::Uncertain,
                            OperationPhase::Paused,
                            None,
                        )
                        .unwrap();
                }
                let operation = paused(&svc);
                assert_eq!(operation.pending_review_id, None);

                assert_eq!(svc.reconcile_github_operation(&operation), Ok(()));

                assert_eq!(last_operation(&svc), operation);
                assert!(io.calls().is_empty());
            }

            // ------------------------------------------------ Abandon's cleanup

            /// Abandon without a trusted node id reads and deletes nothing:
            /// the receipt names the review that may remain.
            #[test]
            fn abandon_without_a_trusted_node_id_leaves_the_review() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = service(dir.path());
                let io = unstaged(&svc);
                paused_with_an_empty_review(&svc, &io);
                snapshot_goes_stale(&svc);
                let before = io.calls().len();

                let (receipt, reason) = abandoned(&svc);

                assert_eq!(receipt, remains());
                assert_eq!(
                    reason.as_deref(),
                    Some("the pull request's trusted identity is no longer current; the pending review may remain on GitHub")
                );
                assert_eq!(io.calls().len(), before);
                assert_eq!(io.world.reviews().len(), 1);
            }

            /// Abandon's read being rate-limited, refused or cut short at
            /// its bound deletes nothing: the receipt names the review that
            /// may remain, with the sentence for why.
            #[test]
            fn abandon_whose_read_proves_nothing_leaves_the_review() {
                let refused = format!(
                    "{}; the pending review may remain on GitHub",
                    not_permitted()
                );
                for (answer, reason) in [
                    (
                        Some(RATE_LIMITED),
                        "GitHub rate-limited the cleanup read; the pending review may remain",
                    ),
                    (Some(FORBIDDEN), refused.as_str()),
                    (
                        None,
                        "the pending-review read reached its bound; it may remain on GitHub",
                    ),
                ] {
                    let dir = tempfile::tempdir().unwrap();
                    let (svc, _) = service(dir.path());
                    // With nothing staged, the read's comment connections
                    // never end instead.
                    let truncated = answer.is_none();
                    let io = match answer {
                        Some(answer) => answering(&svc, PENDING, 4, answer),
                        None => unstaged(&svc),
                    };
                    paused_with_an_empty_review(&svc, &io);
                    io.world.github.lock().unwrap().truncate_comments = truncated;

                    let (receipt, last_error) = abandoned(&svc);

                    assert_eq!(receipt, remains());
                    assert_eq!(last_error.as_deref(), Some(reason));
                    assert_eq!(count(&io.calls(), DELETE), 0);
                    assert_eq!(io.world.reviews().len(), 1, "{reason}");
                }
            }

            /// Abandon whose commits moved since the freeze may still read,
            /// but a deletion is a mutation the acting gate no longer
            /// permits: the owned review is left and named.
            #[test]
            fn abandon_under_a_moved_basis_reads_but_does_not_delete() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, context) = service(dir.path());
                let io = unstaged(&svc);
                paused_with_an_empty_review(&svc, &io);
                svc.pull_request_details.invalidate(&reference().key());
                let generation = svc
                    .pull_request_details
                    .generation(PullRequestProvider::Github);
                assert!(svc.pull_request_details.store(
                    read_basis(
                        &reference().key(),
                        generation,
                        context.fingerprint(),
                        "pushed",
                        "base",
                        Vec::new(),
                        vec![thread("PRRT_1", true)],
                    ),
                    || true,
                ));
                let before = io.calls().len();

                let (receipt, reason) = abandoned(&svc);

                assert_eq!(receipt, remains());
                assert_eq!(
                    reason.as_deref(),
                    Some("current authorisation no longer permits cleanup; the pending review may remain on GitHub")
                );
                assert_eq!(io.calls()[before..], [PENDING]);
                assert_eq!(io.world.reviews().len(), 1);
            }

            /// A deletion the provider rate-limits, refuses or calls stale
            /// is not repeated: the receipt names the review that may
            /// remain, with the sentence for why.
            #[test]
            fn abandon_whose_deletion_is_turned_down_leaves_the_review() {
                let refused = format!(
                    "{}; the pending review may remain on GitHub",
                    not_permitted()
                );
                for (answer, reason) in [
                    (
                        RATE_LIMITED,
                        "GitHub rate-limited the cleanup; the pending review may remain",
                    ),
                    (FORBIDDEN, refused.as_str()),
                    (
                        UNPROCESSABLE,
                        "the cleanup was refused; the pending review may remain on GitHub",
                    ),
                ] {
                    let dir = tempfile::tempdir().unwrap();
                    let (svc, _) = service(dir.path());
                    let io = answering(&svc, DELETE, 1, answer);
                    paused_with_an_empty_review(&svc, &io);

                    let (receipt, last_error) = abandoned(&svc);

                    assert_eq!(receipt, remains());
                    assert_eq!(last_error.as_deref(), Some(reason));
                    assert_eq!(count(&io.calls(), DELETE), 1);
                    assert_eq!(io.calls().last().map(String::as_str), Some(DELETE));
                    assert_eq!(io.world.reviews().len(), 1, "{reason}");
                }
            }

            /// A deletion whose answer is lost is never repeated: the
            /// review's own state read decides, calling it deleted only when
            /// no review exists at its id, and otherwise saying it may remain.
            #[test]
            fn abandon_whose_deletion_answer_is_lost_reads_the_reviews_state() {
                for (loss, receipt, reason, left) in [
                    (
                        Loss::Reply,
                        ReviewReceipt {
                            review_id: None,
                            decision: None,
                            remaining_pending_review: None,
                        },
                        None,
                        0,
                    ),
                    (
                        Loss::ReplyWithoutEffect,
                        remains(),
                        Some("the review's state could not be proven; it may remain on GitHub"),
                        1,
                    ),
                ] {
                    let dir = tempfile::tempdir().unwrap();
                    let (svc, _) = service(dir.path());
                    let io = unstaged(&svc);
                    paused_with_an_empty_review(&svc, &io);
                    io.world.loss(DELETE, loss);
                    let before = io.calls().len();

                    let (abandoned, last_error) = abandoned(&svc);

                    assert_eq!(abandoned, receipt);
                    assert_eq!(last_error.as_deref(), reason);
                    assert_eq!(io.calls()[before..], [PENDING, DELETE, STATE]);
                    assert_eq!(io.world.reviews().len(), left);
                }
            }

            /// A review Abandon finds submitted elsewhere is named in the
            /// receipt with the decision it was submitted as.
            #[test]
            fn abandon_names_the_decision_a_review_was_submitted_as_elsewhere() {
                for (state, decision) in [
                    ("APPROVED", ReviewDecision::Approve),
                    ("CHANGES_REQUESTED", ReviewDecision::RequestChanges),
                ] {
                    let dir = tempfile::tempdir().unwrap();
                    let (svc, _) = service(dir.path());
                    let io = unstaged(&svc);
                    paused_with_an_empty_review(&svc, &io);
                    {
                        let mut world = io.world.github.lock().unwrap();
                        world.reviews.clear();
                        world
                            .submitted
                            .insert("RV_1".to_string(), (state.to_string(), String::new()));
                    }

                    let (receipt, _) = abandoned(&svc);

                    assert_eq!(
                        receipt,
                        ReviewReceipt {
                            review_id: Some("RV_1".to_string()),
                            decision: Some(decision),
                            remaining_pending_review: None,
                        }
                    );
                    assert_eq!(count(&io.calls(), DELETE), 0);
                }
            }

            /// A review that is no longer pending, and whose state read
            /// names nothing this build trusts, is neither called deleted
            /// nor published: the receipt says it may remain.
            #[test]
            fn abandon_of_a_review_in_an_unknown_state_says_it_may_remain() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = service(dir.path());
                let io = unstaged(&svc);
                paused_with_an_empty_review(&svc, &io);
                {
                    let mut world = io.world.github.lock().unwrap();
                    world.reviews.clear();
                    world.submitted.insert(
                        "RV_1".to_string(),
                        ("SOMETHING_NEW".to_string(), String::new()),
                    );
                }

                let (receipt, reason) = abandoned(&svc);

                assert_eq!(receipt, remains());
                assert_eq!(
                    reason.as_deref(),
                    Some("the review's state could not be proven; it may remain on GitHub")
                );
                assert_eq!(count(&io.calls(), DELETE), 0);
            }
        }

        // ------------------------------------------------- the scripted provider

        #[derive(Debug, Clone, PartialEq, Eq)]
        struct ScriptComment {
            id: String,
            body: String,
        }

        #[derive(Debug, Clone, PartialEq, Eq)]
        struct ScriptReview {
            id: String,
            author: Option<String>,
            body: String,
            comments: Vec<ScriptComment>,
        }

        /// What one named request does with its answer: apply its effect and
        /// lose the reply, apply nothing and lose the reply, or apply its
        /// effect twice and lose the reply.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        enum Loss {
            Reply,
            ReplyWithoutEffect,
            Duplicate,
        }

        struct GithubWorld {
            reviews: Vec<ScriptReview>,
            submitted: HashMap<String, (String, String)>,
            next_review: usize,
            next_comment: usize,
            losses: HashMap<String, Loss>,
            foreign: HashSet<String>,
            /// Named operations GitHub answers with a 403.
            refused: HashSet<String>,
            /// After this named operation, the next pending read finds every
            /// pending review deleted (as on github.com).
            delete_after: Option<String>,
            delete_on_next_pending: bool,
            /// After this named operation, the next pending read finds the
            /// first pending review under another id, marker intact.
            rename_after: Option<String>,
            rename_on_next_pending: bool,
            /// A submit records, and answers, this review state instead of
            /// the event it was sent.
            submit_as: Option<&'static str>,
            /// After this named operation, every pending read lists each
            /// pending review twice: a connection that is not one whole
            /// answer.
            duplicate_after: Option<String>,
            duplicate_reviews: bool,
            /// After this named operation, every pending read's comment
            /// connections name a further page whose continuation never
            /// names the review again, so no read proves the comments whole.
            truncate_after: Option<String>,
            truncate_comments: bool,
            /// A cleanup edit lands this body instead of the one it was
            /// sent, and answers it: another hand edited the comment.
            cleanup_lands: Option<String>,
            calls: Vec<String>,
        }

        impl GithubWorld {
            fn new(reviews: Vec<ScriptReview>) -> Self {
                Self {
                    reviews,
                    submitted: HashMap::new(),
                    next_review: 0,
                    next_comment: 0,
                    losses: HashMap::new(),
                    foreign: HashSet::new(),
                    refused: HashSet::new(),
                    delete_after: None,
                    delete_on_next_pending: false,
                    rename_after: None,
                    rename_on_next_pending: false,
                    submit_as: None,
                    duplicate_after: None,
                    duplicate_reviews: false,
                    truncate_after: None,
                    truncate_comments: false,
                    cleanup_lands: None,
                    calls: Vec::new(),
                }
            }

            fn pending(&self) -> Value {
                let comments_page = if self.truncate_comments {
                    json!({ "hasNextPage": true, "endCursor": "C_more" })
                } else {
                    json!({ "hasNextPage": false })
                };
                let listed = if self.duplicate_reviews { 2 } else { 1 };
                let reviews: Vec<Value> = std::iter::repeat_n(&self.reviews, listed)
                    .flatten()
                    .map(|review| {
                        let author = match &review.author {
                            Some(author) => {
                                json!({ "__typename": "User", "id": author, "login": "viewer" })
                            }
                            None => Value::Null,
                        };
                        let comments: Vec<Value> = review
                            .comments
                            .iter()
                            .map(|comment| json!({ "id": comment.id, "body": comment.body }))
                            .collect();
                        json!({
                            "id": review.id,
                            "author": author,
                            "body": review.body,
                            "comments": {
                                "nodes": comments,
                                "pageInfo": comments_page,
                            },
                        })
                    })
                    .collect();
                json!({
                    "data": { "node": { "reviews": {
                        "nodes": reviews,
                        "pageInfo": { "hasNextPage": false },
                    } } }
                })
            }

            fn create_review(&mut self, body: &str) -> String {
                self.next_review += 1;
                let id = format!("RV_{}", self.next_review);
                self.reviews.push(ScriptReview {
                    id: id.clone(),
                    author: Some("U_viewer".to_string()),
                    body: body.to_string(),
                    comments: Vec::new(),
                });
                id
            }

            fn add_foreign(&mut self, review_id: &str) {
                self.next_comment += 1;
                let id = format!("C_{}", self.next_comment);
                if let Some(review) = self.reviews.iter_mut().find(|r| r.id == review_id) {
                    review.comments.push(ScriptComment {
                        id,
                        body: "written on github.com".to_string(),
                    });
                }
            }

            /// Writes one comment (or two, for a duplicate) onto the named
            /// review and answers its stable id and thread id. A lost write
            /// that never landed writes nothing.
            fn write_comment(
                &mut self,
                review_id: &str,
                body: &str,
                loss: Option<Loss>,
            ) -> (String, String) {
                let copies = match loss {
                    Some(Loss::ReplyWithoutEffect) => 0,
                    Some(Loss::Duplicate) => 2,
                    _ => 1,
                };
                let mut first = None;
                for _ in 0..copies {
                    self.next_comment += 1;
                    let id = format!("C_{}", self.next_comment);
                    if first.is_none() {
                        first = Some(id.clone());
                    }
                    if let Some(review) = self.reviews.iter_mut().find(|r| r.id == review_id) {
                        review.comments.push(ScriptComment {
                            id,
                            body: body.to_string(),
                        });
                    }
                }
                let comment_id = first.unwrap_or_else(|| {
                    self.next_comment += 1;
                    format!("C_{}", self.next_comment)
                });
                let thread_id = format!("T_{comment_id}");
                (comment_id, thread_id)
            }

            fn clean_comment(&mut self, id: &str, body: &str, loss: Option<Loss>) {
                if loss == Some(Loss::ReplyWithoutEffect) {
                    return;
                }
                for review in &mut self.reviews {
                    for comment in &mut review.comments {
                        if comment.id == id {
                            comment.body = body.to_string();
                        }
                    }
                }
            }

            /// Submits as GitHub does: the review's state becomes the
            /// event it was submitted as (`COMMENTED`, `APPROVED`,
            /// `CHANGES_REQUESTED`); there is no `SUBMITTED` review state.
            fn submit(
                &mut self,
                review_id: &str,
                event: &str,
                body: &str,
                loss: Option<Loss>,
            ) -> Value {
                let state = match event {
                    "COMMENT" => "COMMENTED",
                    "APPROVE" => "APPROVED",
                    "REQUEST_CHANGES" => "CHANGES_REQUESTED",
                    _ => return invalid_input(),
                };
                let state = self.submit_as.unwrap_or(state);
                if loss != Some(Loss::ReplyWithoutEffect) {
                    self.reviews.retain(|review| review.id != review_id);
                    self.submitted
                        .insert(review_id.to_string(), (state.to_string(), body.to_string()));
                }
                json!({
                    "data": { "submitPullRequestReview": { "pullRequestReview": {
                        "id": review_id,
                        "state": state,
                        "body": body,
                    } } }
                })
            }

            fn state(&self, review_id: &str) -> Value {
                if let Some((state, body)) = self.submitted.get(review_id) {
                    json!({ "data": { "node": { "id": review_id, "state": state, "body": body } } })
                } else if let Some(review) = self.reviews.iter().find(|r| r.id == review_id) {
                    json!({ "data": { "node": {
                        "id": review_id,
                        "state": "PENDING",
                        "body": review.body,
                    } } })
                } else {
                    json!({ "data": { "node": null } })
                }
            }

            fn post(&mut self, body: &str) -> Option<ActionReply> {
                let value: Value = serde_json::from_str(body).ok()?;
                let query = value.get("query")?.as_str()?;
                let op = operation_name(query).to_string();
                self.calls.push(op.clone());
                let variables = value.get("variables").cloned().unwrap_or(Value::Null);
                if self.refused.contains(&op) {
                    return Some(ActionReply {
                        status: 403,
                        retry_after: None,
                        remaining: None,
                        reset: None,
                        body: ActionBody::Complete(b"{}".to_vec()),
                    });
                }
                let loss = self.losses.remove(&op);
                if self.delete_after.as_deref() == Some(op.as_str()) {
                    self.delete_after = None;
                    self.delete_on_next_pending = true;
                }
                if self.rename_after.as_deref() == Some(op.as_str()) {
                    self.rename_after = None;
                    self.rename_on_next_pending = true;
                }
                if self.duplicate_after.as_deref() == Some(op.as_str()) {
                    self.duplicate_after = None;
                    self.duplicate_reviews = true;
                }
                if self.truncate_after.as_deref() == Some(op.as_str()) {
                    self.truncate_after = None;
                    self.truncate_comments = true;
                }
                let answer = match op.as_str() {
                    "SpecForgePendingReviews"
                        if self.truncate_comments
                            && variables
                                .get("commentsAfter")
                                .is_some_and(|after| !after.is_null()) =>
                    {
                        // The continuation lists no review at all.
                        return reply_json(json!({
                            "data": { "node": { "reviews": {
                                "nodes": [],
                                "pageInfo": { "hasNextPage": false },
                            } } }
                        }));
                    }
                    "SpecForgePendingReviews" => {
                        if std::mem::take(&mut self.delete_on_next_pending) {
                            self.reviews.clear();
                        }
                        if std::mem::take(&mut self.rename_on_next_pending) {
                            if let Some(review) = self.reviews.first_mut() {
                                review.id = "RV_other".to_string();
                            }
                        }
                        if loss.is_some() {
                            return None;
                        }
                        return reply_json(self.pending());
                    }
                    "SpecForgeCreatePendingReview" => {
                        let body_text = variables
                            .pointer("/input/body")
                            .and_then(Value::as_str)
                            .unwrap_or("");
                        let review_id = self.create_review(body_text);
                        json!({
                            "data": { "addPullRequestReview": {
                                "pullRequestReview": { "id": review_id },
                            } }
                        })
                    }
                    "SpecForgeAddReply"
                        if !variables
                            .pointer("/input/pullRequestReviewThreadId")
                            .and_then(Value::as_str)
                            .is_some_and(|id| id.starts_with("PRRT_")) =>
                    {
                        // GitHub's thread reply names a review thread's node
                        // id; anything else fails variable validation.
                        return reply_json(invalid_input());
                    }
                    "SpecForgeCommentCleanup"
                        if variables
                            .pointer("/input/pullRequestReviewCommentId")
                            .and_then(Value::as_str)
                            .is_none() =>
                    {
                        return reply_json(invalid_input());
                    }
                    "SpecForgeDeleteReview"
                        if variables
                            .pointer("/input/pullRequestReviewId")
                            .and_then(Value::as_str)
                            .is_none() =>
                    {
                        return reply_json(invalid_input());
                    }
                    "SpecForgeAddThread" | "SpecForgeAddReply" => {
                        let review_id = variables
                            .pointer("/input/pullRequestReviewId")
                            .and_then(Value::as_str)
                            .unwrap_or("");
                        let comment_body = variables
                            .pointer("/input/body")
                            .and_then(Value::as_str)
                            .unwrap_or("");
                        let (comment_id, thread_id) =
                            self.write_comment(review_id, comment_body, loss);
                        if self.foreign.remove(&op) {
                            self.add_foreign(review_id);
                        }
                        if op == "SpecForgeAddThread" {
                            json!({
                                "data": { "addPullRequestReviewThread": { "thread": {
                                    "id": thread_id,
                                    "comments": {
                                        "nodes": [{
                                            "id": comment_id,
                                            "body": comment_body,
                                        }],
                                        "pageInfo": { "hasNextPage": false },
                                    },
                                } } }
                            })
                        } else {
                            json!({
                                "data": { "addPullRequestReviewThreadReply": {
                                    "comment": {
                                        "id": comment_id,
                                        "body": comment_body,
                                    },
                                } }
                            })
                        }
                    }
                    "SpecForgeCommentCleanup" => {
                        let comment_id = variables
                            .pointer("/input/pullRequestReviewCommentId")
                            .and_then(Value::as_str)
                            .unwrap_or("");
                        let sent = variables
                            .pointer("/input/body")
                            .and_then(Value::as_str)
                            .unwrap_or("");
                        let landed = self.cleanup_lands.clone();
                        let clean = landed.as_deref().unwrap_or(sent);
                        self.clean_comment(comment_id, clean, loss);
                        json!({
                            "data": { "updatePullRequestReviewComment": {
                                "pullRequestReviewComment": {
                                    "id": comment_id,
                                    "body": clean,
                                },
                            } }
                        })
                    }
                    "SpecForgeSubmitReview" => {
                        let review_id = variables
                            .pointer("/input/pullRequestReviewId")
                            .and_then(Value::as_str)
                            .unwrap_or("");
                        let event = variables
                            .pointer("/input/event")
                            .and_then(Value::as_str)
                            .unwrap_or("");
                        let body_text = variables
                            .pointer("/input/body")
                            .and_then(Value::as_str)
                            .unwrap_or("");
                        self.submit(review_id, event, body_text, loss)
                    }
                    "SpecForgeReviewState" => {
                        let review_id = variables
                            .get("reviewId")
                            .and_then(Value::as_str)
                            .unwrap_or("");
                        self.state(review_id)
                    }
                    "SpecForgeDeleteReview" => {
                        let review_id = variables
                            .pointer("/input/pullRequestReviewId")
                            .and_then(Value::as_str)
                            .unwrap_or("");
                        if loss != Some(Loss::ReplyWithoutEffect) {
                            self.reviews.retain(|review| review.id != review_id);
                        }
                        json!({
                            "data": { "deletePullRequestReview": {
                                "clientMutationId": "deleted",
                            } }
                        })
                    }
                    _ => return None,
                };
                if loss.is_some() {
                    None
                } else {
                    reply_json(answer)
                }
            }
        }

        fn operation_name(query: &str) -> &str {
            let rest = query.trim_start();
            let rest = rest
                .strip_prefix("query ")
                .or_else(|| rest.strip_prefix("mutation "))
                .unwrap_or(rest);
            rest.split(['(', ' ', '{']).next().unwrap_or("")
        }

        fn reply_json(value: Value) -> Option<ActionReply> {
            Some(ActionReply {
                status: 200,
                retry_after: None,
                remaining: None,
                reset: None,
                body: ActionBody::Complete(value.to_string().into_bytes()),
            })
        }

        /// GitHub's answer to variables its input type does not accept:
        /// errors and no data, the kind under the top-level `type`.
        fn invalid_input() -> Value {
            json!({
                "errors": [{
                    "type": "INVALID",
                    "message": "Variable $input of type ... was provided invalid value",
                }]
            })
        }

        /// One BitBucket pull request's state: both commits, the actor's
        /// participant entry, and the comments the operation wrote.
        struct BitbucketWorld {
            head: String,
            base: String,
            comments: Vec<ScriptComment>,
            next_comment: u64,
            participant: Option<&'static str>,
            calls: Vec<String>,
            bodies: Vec<String>,
            /// The next comment POST's reply is lost; with `true` its
            /// comment is committed only later, when `land_late` says so —
            /// a write BitBucket finished after the client gave up on it.
            lose_next_post: Option<bool>,
            late: Vec<ScriptComment>,
            /// Comment reads answer 403.
            refuse_comment_reads: bool,
            /// The next POST lands, then the source commit moves to this
            /// one: a push racing the write.
            head_after_next_post: Option<String>,
            /// After the next POST, pull-request reads answer 403, so no
            /// read proves the commits after it.
            refuse_reads_after_next_post: bool,
            refuse_pull_request_reads: bool,
            /// The username and API token each request carried.
            credentials: Vec<(String, String)>,
        }

        impl Default for BitbucketWorld {
            fn default() -> Self {
                Self {
                    head: "head".to_string(),
                    base: "base".to_string(),
                    comments: Vec::new(),
                    next_comment: 0,
                    participant: None,
                    calls: Vec::new(),
                    bodies: Vec::new(),
                    lose_next_post: None,
                    late: Vec::new(),
                    refuse_comment_reads: false,
                    head_after_next_post: None,
                    refuse_reads_after_next_post: false,
                    refuse_pull_request_reads: false,
                    credentials: Vec::new(),
                }
            }
        }

        impl BitbucketWorld {
            fn land_late(&mut self) {
                self.comments.append(&mut self.late);
            }

            fn get(&mut self, url: &str) -> Option<ActionReply> {
                self.calls.push(format!("GET {url}"));
                let refused = if url.contains("/comments") {
                    self.refuse_comment_reads
                } else {
                    self.refuse_pull_request_reads
                };
                if refused {
                    return Some(ActionReply {
                        status: 403,
                        retry_after: None,
                        remaining: None,
                        reset: None,
                        body: ActionBody::Complete(b"{}".to_vec()),
                    });
                }
                let answer = if url.contains("/comments") {
                    let values: Vec<Value> = self
                        .comments
                        .iter()
                        .map(|comment| {
                            json!({
                                "id": comment.id.parse::<u64>().unwrap_or(0),
                                "content": { "raw": comment.body },
                            })
                        })
                        .collect();
                    json!({ "values": values, "next": null })
                } else {
                    let participants = match self.participant {
                        Some(state) => json!([{
                            "user": { "uuid": "bb-uuid-1" },
                            "approved": state == "approved",
                            "state": state,
                        }]),
                        None => json!([]),
                    };
                    json!({
                        "source": { "commit": { "hash": self.head } },
                        "destination": { "commit": { "hash": self.base } },
                        "participants": participants,
                    })
                };
                reply_json(answer)
            }

            /// One POST, then whatever the world does after it lands.
            fn post(&mut self, url: &str, body: &str) -> Option<ActionReply> {
                let answer = self.post_answer(url, body);
                if let Some(head) = self.head_after_next_post.take() {
                    self.head = head;
                }
                if std::mem::take(&mut self.refuse_reads_after_next_post) {
                    self.refuse_pull_request_reads = true;
                }
                answer
            }

            fn post_answer(&mut self, url: &str, body: &str) -> Option<ActionReply> {
                self.calls.push(format!("POST {url}"));
                if url.ends_with("/approve") || url.ends_with("/request-changes") {
                    let state = if url.ends_with("/approve") {
                        "approved"
                    } else {
                        "changes_requested"
                    };
                    self.participant = Some(state);
                    return reply_json(json!({
                        "user": { "uuid": "bb-uuid-1" },
                        "approved": state == "approved",
                        "state": state,
                    }));
                }
                let value: Value = serde_json::from_str(body).ok()?;
                let raw = value
                    .pointer("/content/raw")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                self.bodies.push(body.to_string());
                self.next_comment += 1;
                let id = self.next_comment;
                let comment = ScriptComment {
                    id: id.to_string(),
                    body: raw.to_string(),
                };
                match self.lose_next_post.take() {
                    Some(true) => {
                        self.late.push(comment);
                        None
                    }
                    Some(false) => {
                        self.comments.push(comment);
                        None
                    }
                    None => {
                        self.comments.push(comment);
                        reply_json(json!({ "id": id }))
                    }
                }
            }
        }

        struct ScriptedIo {
            github: Mutex<GithubWorld>,
            bitbucket: Mutex<BitbucketWorld>,
            now: Mutex<u64>,
            hold: Mutex<Option<IoHold>>,
        }

        const NOW: u64 = 1_800_000_000;

        impl ScriptedIo {
            fn new(reviews: Vec<ScriptReview>) -> Arc<Self> {
                Arc::new(Self {
                    github: Mutex::new(GithubWorld::new(reviews)),
                    bitbucket: Mutex::new(BitbucketWorld::default()),
                    now: Mutex::new(NOW),
                    hold: Mutex::new(None),
                })
            }

            fn github_only() -> Arc<Self> {
                Self::new(Vec::new())
            }

            fn loss(&self, op: &str, loss: Loss) {
                self.github
                    .lock()
                    .unwrap()
                    .losses
                    .insert(op.to_string(), loss);
            }

            fn foreign(&self, op: &str) {
                self.github.lock().unwrap().foreign.insert(op.to_string());
            }

            fn calls(&self) -> Vec<String> {
                self.github.lock().unwrap().calls.clone()
            }

            fn reviews(&self) -> Vec<ScriptReview> {
                self.github.lock().unwrap().reviews.clone()
            }

            fn submitted(&self, id: &str) -> Option<(String, String)> {
                self.github.lock().unwrap().submitted.get(id).cloned()
            }

            fn bitbucket_calls(&self) -> Vec<String> {
                self.bitbucket.lock().unwrap().calls.clone()
            }

            fn bitbucket_bodies(&self) -> Vec<String> {
                self.bitbucket.lock().unwrap().bodies.clone()
            }

            fn bitbucket_comments(&self) -> Vec<ScriptComment> {
                self.bitbucket.lock().unwrap().comments.clone()
            }

            /// Blocks the next pending-review read until the test releases
            /// it, so a second caller can race the run that owns the lock.
            /// Both sides wait a bounded time and then panic: a run that never
            /// sends its pending read fails the test promptly instead of
            /// leaving it blocked, which the mutation gate would report as a
            /// timeout rather than a catch.
            fn hold_next_pending(&self) -> TestHold {
                let (entered_tx, entered) = mpsc::channel();
                let (release, release_rx) = mpsc::channel();
                *self.hold.lock().unwrap() = Some(IoHold {
                    entered: entered_tx,
                    release: release_rx,
                });
                TestHold { entered, release }
            }
        }

        /// How long either side of a held pending read waits for the other.
        const HOLD_BOUND: std::time::Duration = std::time::Duration::from_secs(10);

        /// The fake's half of a held pending read: it says it has entered,
        /// then waits to be released.
        struct IoHold {
            entered: mpsc::Sender<()>,
            release: mpsc::Receiver<()>,
        }

        /// The test's half of a held pending read.
        struct TestHold {
            entered: mpsc::Receiver<()>,
            release: mpsc::Sender<()>,
        }

        impl ActionIo for ScriptedIo {
            fn now(&self) -> u64 {
                *self.now.lock().unwrap()
            }

            fn github_post(&self, _token: &str, body: String) -> Option<ActionReply> {
                let pending = serde_json::from_str::<Value>(&body)
                    .ok()
                    .and_then(|value| {
                        value
                            .get("query")
                            .and_then(Value::as_str)
                            .map(operation_name)
                            .map(str::to_string)
                    })
                    .as_deref()
                    == Some("SpecForgePendingReviews");
                if pending {
                    let hold = self.hold.lock().unwrap().take();
                    if let Some(hold) = hold {
                        let _ = hold.entered.send(());
                        hold.release
                            .recv_timeout(HOLD_BOUND)
                            .expect("the test never released the held pending read");
                    }
                }
                self.github.lock().unwrap().post(&body)
            }

            fn bitbucket_get(&self, username: &str, token: &str, url: &str) -> Option<ActionReply> {
                let mut world = self.bitbucket.lock().unwrap();
                world
                    .credentials
                    .push((username.to_string(), token.to_string()));
                world.get(url)
            }

            fn bitbucket_post(
                &self,
                username: &str,
                token: &str,
                url: &str,
                json: String,
            ) -> Option<ActionReply> {
                let mut world = self.bitbucket.lock().unwrap();
                world
                    .credentials
                    .push((username.to_string(), token.to_string()));
                world.post(url, &json)
            }
        }

        // ------------------------------------------------------------ helpers

        fn last_operation(svc: &AppService) -> crate::review_action_store::ActionOperation {
            svc.action_store
                .last_operation(&reference())
                .unwrap()
                .unwrap()
        }

        fn operation_of(
            svc: &AppService,
            reference: &PullRequestReference,
        ) -> crate::review_action_store::ActionOperation {
            svc.action_store.last_operation(reference).unwrap().unwrap()
        }

        fn item_ids(draft: &ReviewDraft) -> Vec<String> {
            draft
                .items
                .iter()
                .map(|item| match item {
                    DraftItem::PlacedInline { id, .. }
                    | DraftItem::UnplacedInline { id, .. }
                    | DraftItem::PlacedReply { id, .. }
                    | DraftItem::UnplacedReply { id, .. } => id.clone(),
                })
                .collect()
        }

        fn reply_step(draft: &ReviewDraft, at: usize) -> LedgerStep {
            LedgerStep::Reply {
                item: item_ids(draft)[at].clone(),
            }
        }

        fn outcome_of(
            operation: &crate::review_action_store::ActionOperation,
            step: &LedgerStep,
        ) -> Option<LedgerOutcome> {
            operation
                .ledger
                .iter()
                .find(|entry| entry.step == *step)
                .map(|entry| entry.outcome.clone())
        }

        fn count(calls: &[String], op: &str) -> usize {
            calls.iter().filter(|call| call.as_str() == op).count()
        }

        /// Freeze and submit one current draft in one call.
        fn submit_current(svc: &AppService) -> Result<(), DraftMutationRefusal> {
            let draft = super::review_drafts::current_draft(svc);
            let (_, freeze) = svc
                .freeze_review_draft(&reference(), draft.revision)
                .unwrap();
            svc.submit_review_confirmation(freeze)
        }

        fn seeded_bitbucket(dir: &std::path::Path) -> (AppService, PullRequestReference) {
            let svc = AppService::bootstrap(dir.to_path_buf());
            svc.set_bitbucket_credentials("ada".to_string(), "ATBB_tok".to_string())
                .unwrap();
            svc.set_bitbucket_enabled(true).unwrap();
            let context = crate::bitbucket::resolve_credential(
                |name| std::env::var(name).ok(),
                || svc.settings.bitbucket_stored_credential(),
            )
            .unwrap()
            .context()
            .clone();
            let reference = PullRequestReference {
                provider: PullRequestProvider::Bitbucket,
                owner: "acme".to_string(),
                repo: "api".to_string(),
                number: 7,
            };
            svc.bitbucket.set_with_context(
                crate::bitbucket::BitbucketPullRequestsState {
                    status: PullRequestsStatus::Ok,
                    stale: false,
                    fetched_at_unix: Some(1_000),
                    pull_requests: vec![row(7)],
                    skipped_workspaces: Vec::new(),
                    reason: None,
                },
                Some(context.clone()),
                Some(crate::bitbucket::BitbucketActorIdentity::of_uuid(
                    "bb-uuid-1",
                )),
            );
            let generation = svc
                .pull_request_details
                .generation(PullRequestProvider::Bitbucket);
            assert!(svc.pull_request_details.store(
                read_detail(
                    &reference.key(),
                    generation,
                    context.fingerprint(),
                    Vec::new(),
                    vec![thread("11", true), thread("12", true)],
                ),
                || true,
            ));
            (svc, reference)
        }

        // -------------------------------------------------------------- tests

        /// A fresh Comment submission creates the owned pending review, writes
        /// its reply, cleans the item marker, submits the same review with the
        /// clean summary, and finishes through the ledger: every step
        /// confirmed, the receipt naming the review, the detail invalidated
        /// and one ordinary refresh scheduled (`pull-request-actions`:
        /// *GitHub Submission Owns a Commit-Pinned Pending Review*,
        /// *Completion refreshes through the read model*).
        #[test]
        fn a_comment_submission_writes_cleans_and_submits_in_order() {
            use crate::review_actions::ActionInvalidation;

            let dir = tempfile::tempdir().unwrap();
            let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            let io = ScriptedIo::github_only();
            svc.set_action_io_for_tests(io.clone());
            let draft = seeded_comment_draft(&svc);
            let mut invalidations = svc.subscribe_action_notices();

            submit_current(&svc).unwrap();

            // What was posted leaves the draft in the transition that records
            // it, so a second Submit cannot post it again; the windows hear
            // the draft's new revision before the submission itself.
            let emptied = current_draft(&svc);
            assert_eq!(emptied.id, draft.id, "the same draft, not a new one");
            assert_eq!(emptied.revision, draft.revision + 1);
            assert!(emptied.items.is_empty(), "{emptied:?}");
            assert_eq!(emptied.summary, "");
            assert_eq!(emptied.decision, ReviewDecision::Comment);
            let mut heard = Vec::new();
            while let Ok(invalidation) = invalidations.try_recv() {
                heard.push(invalidation);
            }
            let draft_heard = heard.iter().position(|invalidation| {
                *invalidation
                    == ActionInvalidation::Draft {
                        reference: reference(),
                        revision: draft.revision + 1,
                    }
            });
            let submitted_heard = heard.iter().position(|invalidation| {
                *invalidation
                    == ActionInvalidation::Operation {
                        reference: reference(),
                        phase: OperationPhase::Submitted,
                    }
            });
            assert!(
                matches!((draft_heard, submitted_heard), (Some(d), Some(s)) if d < s),
                "{heard:?}"
            );

            assert_eq!(
                io.calls(),
                [
                    "SpecForgePendingReviews",
                    "SpecForgeCreatePendingReview",
                    "SpecForgePendingReviews",
                    "SpecForgeAddReply",
                    "SpecForgePendingReviews",
                    "SpecForgePendingReviews",
                    "SpecForgeCommentCleanup",
                    "SpecForgePendingReviews",
                    "SpecForgeSubmitReview",
                ],
                "the create, the reply, its cleanup and the submit each stand behind a whole pass"
            );
            let operation = last_operation(&svc);
            assert_eq!(operation.phase, OperationPhase::Submitted);
            assert_eq!(
                operation.receipt,
                Some(ReviewReceipt {
                    review_id: Some("RV_1".to_string()),
                    decision: Some(ReviewDecision::Comment),
                    remaining_pending_review: None,
                })
            );
            assert_eq!(
                outcome_of(&operation, &reply_step(&draft, 0)),
                Some(LedgerOutcome::Confirmed {
                    provider_id: Some("C_1".to_string())
                })
            );
            assert_eq!(
                outcome_of(&operation, &LedgerStep::Summary),
                Some(LedgerOutcome::Confirmed { provider_id: None })
            );
            assert_eq!(
                outcome_of(&operation, &LedgerStep::Decision),
                Some(LedgerOutcome::Confirmed {
                    provider_id: Some("RV_1".to_string())
                })
            );
            assert!(
                io.reviews().is_empty(),
                "the review was submitted, not left pending"
            );
            assert_eq!(
                io.submitted("RV_1"),
                Some(("COMMENTED".to_string(), "The summary.".to_string()))
            );
            assert_eq!(svc.take_scheduled_refreshes(), vec![reference()]);
            assert!(
                svc.pull_request_details
                    .cached(&reference().key(), false)
                    .is_none(),
                "the completed submission invalidated the cached detail"
            );
            assert!(svc.take_scheduled_refreshes().is_empty(), "drained once");
        }

        /// A create whose reply is lost is reconciled by one whole pass: the
        /// marked review it created is adopted and recorded, and no second
        /// create is sent (`pull-request-actions`: *GitHub Submission Owns a
        /// Commit-Pinned Pending Review*).
        #[test]
        fn a_lost_create_is_reconciled_by_the_marked_review() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            let io = ScriptedIo::github_only();
            svc.set_action_io_for_tests(io.clone());
            io.loss("SpecForgeCreatePendingReview", Loss::Reply);
            seeded_comment_draft(&svc);

            submit_current(&svc).unwrap();

            let calls = io.calls();
            assert_eq!(count(&calls, "SpecForgeCreatePendingReview"), 1);
            let operation = last_operation(&svc);
            assert_eq!(operation.phase, OperationPhase::Submitted);
            assert_eq!(operation.pending_review_id, Some("RV_1".to_string()));
            assert_eq!(
                operation
                    .receipt
                    .as_ref()
                    .and_then(|receipt| receipt.review_id.clone()),
                Some("RV_1".to_string())
            );
        }

        /// A reply whose answer is lost but whose marker landed is confirmed
        /// by the reconciliation read and the operation stays paused: the
        /// next mutation waits for Resume, and a state read confirms without
        /// continuing (`pull-request-actions`: *Reconciliation confirms but
        /// does not continue*).
        #[test]
        fn an_uncertain_item_confirmed_by_its_marker_stays_paused_for_resume() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            let io = ScriptedIo::github_only();
            svc.set_action_io_for_tests(io.clone());
            io.loss("SpecForgeAddReply", Loss::Reply);
            let draft = seeded_comment_draft(&svc);

            submit_current(&svc).unwrap();

            let paused = last_operation(&svc);
            assert_eq!(paused.phase, OperationPhase::Paused);
            assert_eq!(
                outcome_of(&paused, &reply_step(&draft, 0)),
                Some(LedgerOutcome::Confirmed {
                    provider_id: Some("C_1".to_string())
                }),
                "the unique marker confirmed the write"
            );
            assert_eq!(
                count(&io.calls(), "SpecForgeSubmitReview"),
                0,
                "nothing continues after an ambiguous write"
            );

            // The native state read reconciles nothing new and never returns
            // the operation to running.
            let state = svc.review_action_state(&reference()).unwrap();
            let observed = state.operation.unwrap();
            assert_eq!(observed.phase, OperationPhase::Paused);
            assert_eq!(observed.ledger, paused.ledger);
            assert_eq!(count(&io.calls(), "SpecForgeAddReply"), 1);

            // Only an explicit Resume crosses the boundary, and it skips the
            // confirmed write.
            svc.resume_review_operation(&reference()).unwrap();
            assert_eq!(last_operation(&svc).phase, OperationPhase::Submitted);
            assert_eq!(count(&io.calls(), "SpecForgeAddReply"), 1);
            assert_eq!(count(&io.calls(), "SpecForgeSubmitReview"), 1);
        }

        /// A reply whose answer and effect are both lost is proven absent by a
        /// complete read: its attempting entry is removed, the operation stays
        /// paused, and only an explicit Resume attempts it again
        /// (`pull-request-actions`: *An uncertain effect is partial but not
        /// retryable*).
        #[test]
        fn an_absent_item_after_a_complete_read_is_retried_only_by_resume() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            let io = ScriptedIo::github_only();
            svc.set_action_io_for_tests(io.clone());
            io.loss("SpecForgeAddReply", Loss::ReplyWithoutEffect);
            let draft = seeded_comment_draft(&svc);

            submit_current(&svc).unwrap();

            let paused = last_operation(&svc);
            assert_eq!(paused.phase, OperationPhase::Paused);
            assert_eq!(
                outcome_of(&paused, &reply_step(&draft, 0)),
                None,
                "the attempting entry was removed by the proved absence"
            );
            assert!(
                paused
                    .last_error
                    .as_deref()
                    .is_some_and(|reason| reason.contains("proven absent")),
                "the pause names the proved absence: {:?}",
                paused.last_error
            );
            assert_eq!(count(&io.calls(), "SpecForgeAddReply"), 1);

            svc.resume_review_operation(&reference()).unwrap();
            assert_eq!(last_operation(&svc).phase, OperationPhase::Submitted);
            assert_eq!(
                count(&io.calls(), "SpecForgeAddReply"),
                2,
                "Resume is the one explicit retry"
            );
        }

        /// A duplicate marker is ambiguous: the write stays uncertain, the
        /// partial result reports it, Resume refuses as ineligible, and
        /// Abandon preserves the uncertain effect without deleting the review
        /// (`pull-request-actions`: *An uncertain effect is partial but not
        /// retryable*).
        #[test]
        fn a_duplicate_marker_is_never_retried_and_stays_partial() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            let io = ScriptedIo::github_only();
            svc.set_action_io_for_tests(io.clone());
            io.loss("SpecForgeAddReply", Loss::Duplicate);
            let draft = seeded_comment_draft(&svc);

            submit_current(&svc).unwrap();

            let paused = last_operation(&svc);
            assert_eq!(paused.phase, OperationPhase::Paused);
            assert_eq!(
                outcome_of(&paused, &reply_step(&draft, 0)),
                Some(LedgerOutcome::Uncertain)
            );
            let state = svc.review_action_state(&reference()).unwrap();
            let partial = state.operation.unwrap().partial.unwrap();
            assert_eq!(partial.succeeded.len(), 0);
            assert_eq!(partial.unresolved.len(), 1);
            assert_eq!(partial.unresolved[0].step, reply_step(&draft, 0));
            assert_eq!(partial.failed.len(), 0);

            assert!(matches!(
                svc.resume_review_operation(&reference()),
                Err(DraftMutationRefusal::OperationNotEligible { .. })
            ));
            assert_eq!(count(&io.calls(), "SpecForgeAddReply"), 1);
            assert_eq!(count(&io.calls(), "SpecForgeSubmitReview"), 0);

            svc.abandon_review_operation(&reference()).unwrap();
            let abandoned = last_operation(&svc);
            assert_eq!(abandoned.phase, OperationPhase::Abandoned);
            assert_eq!(
                abandoned
                    .receipt
                    .as_ref()
                    .and_then(|receipt| receipt.remaining_pending_review.clone()),
                Some("RV_1".to_string()),
                "the duplicated review may remain for manual handling"
            );
            assert_eq!(count(&io.calls(), "SpecForgeDeleteReview"), 0);
            assert_eq!(io.reviews().len(), 1, "no unsafe deletion was sent");
        }

        /// Another pending review that this operation did not write stops the
        /// run before any create or content write; the operation is paused
        /// with no partial provider effect
        /// (`pull-request-actions`: *Content added elsewhere makes the owned
        /// review foreign*).
        #[test]
        fn an_unrelated_pending_review_stops_before_any_write() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            let io = ScriptedIo::new(vec![ScriptReview {
                id: "RV_other".to_string(),
                author: Some("U_viewer".to_string()),
                body: "a review started on github.com".to_string(),
                comments: Vec::new(),
            }]);
            svc.set_action_io_for_tests(io.clone());
            seeded_comment_draft(&svc);

            submit_current(&svc).unwrap();

            let paused = last_operation(&svc);
            assert_eq!(paused.phase, OperationPhase::Paused);
            assert_eq!(paused.pending_review_id, None);
            assert!(
                paused
                    .last_error
                    .as_deref()
                    .is_some_and(|reason| reason.contains("another pending review")),
                "the pause names the unrelated review: {:?}",
                paused.last_error
            );
            assert_eq!(io.calls(), ["SpecForgePendingReviews"]);
            assert!(paused.ledger.is_empty());
            let state = svc.review_action_state(&reference()).unwrap();
            let partial = state.operation.unwrap().partial.unwrap();
            assert!(partial.succeeded.is_empty());
            assert!(partial.unresolved.is_empty());
            assert!(partial.failed.is_empty());
        }

        /// A crash leaves a live phase; only an opener that acquires the
        /// released execution lock may normalise it to paused, and a live
        /// owner's lock keeps the phase and refuses Resume and Abandon. A
        /// restart reads the same operation id and ledger and sends nothing
        /// (`pull-request-actions`: *Restart never resumes by itself*,
        /// *A provider commits a write but its reply is lost*).
        #[test]
        fn a_crashed_run_is_paused_only_under_its_released_lock_and_restart_keeps_it() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            let io = ScriptedIo::github_only();
            svc.set_action_io_for_tests(io.clone());
            let draft = seeded_comment_draft(&svc);
            let (_, freeze) = svc
                .freeze_review_draft(&reference(), draft.revision)
                .unwrap();
            svc.accept_review_confirmation(freeze, |_svc, _operation| ())
                .unwrap();
            let crashed = last_operation(&svc);
            assert_eq!(crashed.phase, OperationPhase::Running);
            let id = crashed.id.clone();

            // A live owner holds the lock: the state read exposes the live
            // phase, and neither explicit action may take it.
            let lock = svc.action_store.execution_lock(&id);
            let guard = lock.try_lock().unwrap().unwrap();
            let state = svc.review_action_state(&reference()).unwrap();
            assert_eq!(
                state.operation.as_ref().unwrap().phase,
                OperationPhase::Running
            );
            assert_eq!(
                svc.resume_review_operation(&reference()),
                Err(DraftMutationRefusal::OperationLive)
            );
            assert_eq!(
                svc.abandon_review_operation(&reference()),
                Err(DraftMutationRefusal::OperationLive)
            );
            drop(guard);

            // A second process opens the same file after the crash: the
            // released lock proves the residue dead, and the journal is kept
            // whole.
            let restarted = AppService::bootstrap(dir.path().to_path_buf());
            let state = restarted.review_action_state(&reference()).unwrap();
            let paused = state.operation.unwrap();
            assert_eq!(paused.id, id);
            assert_eq!(paused.phase, OperationPhase::Paused);
            assert_eq!(paused.ledger, crashed.ledger);
            assert_eq!(
                last_operation(&restarted).frozen_revision,
                crashed.frozen_revision
            );
            assert!(io.calls().is_empty(), "no provider request was sent");
        }

        /// A replacement credential fences a paused operation's Resume before
        /// any request: the frozen stamp is never silently transferred
        /// (`pull-request-actions`: *Current State Authorises Every Draft and
        /// Submission Boundary*).
        #[test]
        fn a_replacement_credential_fences_resume() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            let io = ScriptedIo::github_only();
            svc.set_action_io_for_tests(io.clone());
            let draft = seeded_comment_draft(&svc);
            let (_, freeze) = svc
                .freeze_review_draft(&reference(), draft.revision)
                .unwrap();
            svc.accept_review_confirmation(freeze, |_svc, _operation| ())
                .unwrap();
            svc.review_action_state(&reference()).unwrap();
            let paused = last_operation(&svc);
            assert_eq!(paused.phase, OperationPhase::Paused);
            let stamp = paused.stamp.clone();

            svc.set_github_token("ghpReplaced".to_string()).unwrap();

            assert_eq!(
                svc.resume_review_operation(&reference()),
                Err(DraftMutationRefusal::Blocked {
                    reason: BlockedReason::CredentialChanged
                })
            );
            assert!(
                io.calls().is_empty(),
                "nothing was sent under the new credential"
            );
            let still = last_operation(&svc);
            assert_eq!(still.phase, OperationPhase::Paused);
            assert_eq!(still.stamp, stamp, "the frozen stamp was not rewritten");
        }

        /// A pending review carrying foreign content pauses the run with the
        /// confirmed item in its partial result; Abandon then makes only the
        /// local terminal transition, retaining the pending-review reference
        /// and sending no deletion (`pull-request-actions`: *A fenced operation
        /// can be abandoned locally*).
        #[test]
        fn foreign_content_pauses_and_abandon_is_local_only() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            let io = ScriptedIo::github_only();
            svc.set_action_io_for_tests(io.clone());
            io.foreign("SpecForgeAddReply");
            let draft = seeded_comment_draft(&svc);

            submit_current(&svc).unwrap();

            let paused = last_operation(&svc);
            assert_eq!(paused.phase, OperationPhase::Paused);
            assert_eq!(paused.pending_review_id, Some("RV_1".to_string()));
            assert_eq!(
                outcome_of(&paused, &reply_step(&draft, 0)),
                Some(LedgerOutcome::Confirmed {
                    provider_id: Some("C_1".to_string())
                }),
                "the confirmed write is preserved beside the foreign content"
            );
            let state = svc.review_action_state(&reference()).unwrap();
            let partial = state.operation.unwrap().partial.unwrap();
            assert_eq!(partial.succeeded.len(), 1);
            assert_eq!(partial.succeeded[0].step, reply_step(&draft, 0));
            assert!(partial.unresolved.is_empty());

            // The credential is replaced before Abandon: cleanup is fenced,
            // but the local transition still happens.
            svc.set_github_token("ghpReplaced".to_string()).unwrap();
            svc.abandon_review_operation(&reference()).unwrap();

            let abandoned = last_operation(&svc);
            assert_eq!(abandoned.phase, OperationPhase::Abandoned);
            assert_eq!(
                abandoned.receipt.as_ref().unwrap(),
                &ReviewReceipt {
                    review_id: None,
                    decision: None,
                    remaining_pending_review: Some("RV_1".to_string()),
                }
            );
            assert!(
                abandoned
                    .last_error
                    .as_deref()
                    .is_some_and(|reason| reason.contains("may remain")),
                "the receipt says provider-side handling may remain: {:?}",
                abandoned.last_error
            );
            assert_eq!(count(&io.calls(), "SpecForgeDeleteReview"), 0);
            assert_eq!(io.reviews().len(), 1, "the fenced review was not deleted");
        }

        /// An owned review whose cleanup reply is lost but whose edit did not
        /// land stays paused; Abandon then deletes exactly that review and
        /// finishes with no remaining provider state
        /// (`pull-request-actions`: *An ambiguous or failed cleanup still ends
        /// in local abandonment*).
        #[test]
        fn abandon_deletes_the_owned_pending_review() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            let io = ScriptedIo::github_only();
            svc.set_action_io_for_tests(io.clone());
            io.loss("SpecForgeCommentCleanup", Loss::ReplyWithoutEffect);
            seeded_comment_draft(&svc);

            submit_current(&svc).unwrap();

            let paused = last_operation(&svc);
            assert_eq!(paused.phase, OperationPhase::Paused);
            assert!(
                paused
                    .last_error
                    .as_deref()
                    .is_some_and(|reason| reason.contains("Resume may clean it again")),
                "the cleanup's lost answer paused the run: {:?}",
                paused.last_error
            );

            svc.abandon_review_operation(&reference()).unwrap();

            let abandoned = last_operation(&svc);
            assert_eq!(abandoned.phase, OperationPhase::Abandoned);
            assert_eq!(
                abandoned.receipt.as_ref().unwrap(),
                &ReviewReceipt {
                    review_id: None,
                    decision: None,
                    remaining_pending_review: None,
                }
            );
            assert_eq!(count(&io.calls(), "SpecForgeDeleteReview"), 1);
            assert!(
                io.reviews().is_empty(),
                "the exact owned review was deleted"
            );
        }

        /// A review that is no longer pending because the reviewer submitted
        /// it on github.com was published, not deleted. Abandon reads the
        /// review's own state, deletes nothing, and its receipt names the
        /// published review instead of claiming a clean cleanup.
        #[test]
        fn abandon_names_a_review_submitted_elsewhere_rather_than_cleaning_it() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            let io = ScriptedIo::github_only();
            svc.set_action_io_for_tests(io.clone());
            io.loss("SpecForgeCommentCleanup", Loss::ReplyWithoutEffect);
            seeded_comment_draft(&svc);
            submit_current(&svc).unwrap();
            assert_eq!(last_operation(&svc).phase, OperationPhase::Paused);
            {
                let mut world = io.github.lock().unwrap();
                let review = world.reviews.remove(0);
                world.submitted.insert(
                    review.id.clone(),
                    ("COMMENTED".to_string(), "Published there.".to_string()),
                );
            }

            svc.abandon_review_operation(&reference()).unwrap();

            let abandoned = last_operation(&svc);
            assert_eq!(abandoned.phase, OperationPhase::Abandoned);
            assert_eq!(
                abandoned.receipt.as_ref().unwrap(),
                &ReviewReceipt {
                    review_id: Some("RV_1".to_string()),
                    decision: Some(ReviewDecision::Comment),
                    remaining_pending_review: None,
                }
            );
            assert!(abandoned
                .last_error
                .as_deref()
                .is_some_and(|reason| reason.contains("published, not deleted")));
            assert_eq!(count(&io.calls(), "SpecForgeDeleteReview"), 0);
        }

        /// A reply whose answer was lost and that a read proved absent can
        /// still land afterwards. The pass before Resume writes it sees the
        /// marker and confirms the write instead of adding a second copy.
        #[test]
        fn resume_confirms_a_github_write_that_landed_after_its_absence_proof() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            let io = ScriptedIo::github_only();
            svc.set_action_io_for_tests(io.clone());
            io.loss("SpecForgeAddReply", Loss::ReplyWithoutEffect);
            let draft = seeded_comment_draft(&svc);
            submit_current(&svc).unwrap();
            let paused = last_operation(&svc);
            assert_eq!(paused.phase, OperationPhase::Paused);
            let step = reply_step(&draft, 0);
            assert_eq!(outcome_of(&paused, &step), None, "proven absent");

            // GitHub finishes the write after all.
            let late = crate::github_review::provisional_body(
                &crate::github_review::item_marker(&paused.id, &item_ids(&draft)[0]),
                "Agreed.",
            );
            {
                let mut world = io.github.lock().unwrap();
                world.reviews[0].comments.push(ScriptComment {
                    id: "C_late".to_string(),
                    body: late,
                });
            }

            assert_eq!(svc.resume_review_operation(&reference()), Ok(()));
            let finished = last_operation(&svc);
            assert_eq!(finished.phase, OperationPhase::Submitted);
            assert_eq!(
                outcome_of(&finished, &step),
                Some(LedgerOutcome::Confirmed {
                    provider_id: Some("C_late".to_string())
                })
            );
            assert_eq!(
                count(&io.calls(), "SpecForgeAddReply"),
                1,
                "the late reply was confirmed, not written again"
            );
        }

        /// A submit whose answer was lost is decided by the review's state:
        /// submitted as the frozen decision, it finishes the operation.
        #[test]
        fn a_lost_submit_reply_found_submitted_as_the_decision_finishes() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            let io = ScriptedIo::github_only();
            svc.set_action_io_for_tests(io.clone());
            io.loss("SpecForgeSubmitReview", Loss::Reply);
            seeded_comment_draft(&svc);
            submit_current(&svc).unwrap();

            let finished = last_operation(&svc);
            assert_eq!(finished.phase, OperationPhase::Submitted);
            assert_eq!(count(&io.calls(), "SpecForgeReviewState"), 1);
            assert_eq!(count(&io.calls(), "SpecForgeSubmitReview"), 1);
        }

        /// A submit whose own answer names another event than the one sent
        /// is not claimed as the frozen decision.
        #[test]
        fn a_submit_answer_naming_another_decision_is_not_claimed() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            let io = ScriptedIo::github_only();
            svc.set_action_io_for_tests(io.clone());
            io.github.lock().unwrap().submit_as = Some("APPROVED");
            seeded_comment_draft(&svc);
            submit_current(&svc).unwrap();

            let paused = last_operation(&svc);
            assert_eq!(paused.phase, OperationPhase::Paused);
            assert_eq!(
                outcome_of(&paused, &LedgerStep::Decision),
                Some(LedgerOutcome::Uncertain)
            );
            assert_eq!(paused.last_error.as_deref(), Some(SUBMITTED_OTHERWISE));
        }

        /// The pass before an item write finds this operation's marked review
        /// under another id than the one it recorded: nothing is written.
        #[test]
        fn an_item_write_refuses_a_marked_review_it_did_not_record() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            let io = ScriptedIo::github_only();
            svc.set_action_io_for_tests(io.clone());
            io.github.lock().unwrap().rename_after =
                Some("SpecForgeCreatePendingReview".to_string());
            seeded_comment_draft(&svc);
            submit_current(&svc).unwrap();

            let paused = last_operation(&svc);
            assert_eq!(paused.phase, OperationPhase::Paused);
            assert_eq!(
                paused.last_error.as_deref(),
                Some("the operation's marked review is not the one it recorded")
            );
            assert_eq!(count(&io.calls(), "SpecForgeAddReply"), 0);
        }

        /// Abandon of a review deleted on github.com: its own state read
        /// answers a null node, which proves the deletion — the receipt says
        /// nothing remains, and nothing is deleted twice.
        #[test]
        fn abandon_of_a_review_deleted_elsewhere_is_clean() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            let io = ScriptedIo::github_only();
            svc.set_action_io_for_tests(io.clone());
            io.loss("SpecForgeCommentCleanup", Loss::ReplyWithoutEffect);
            seeded_comment_draft(&svc);
            submit_current(&svc).unwrap();
            io.github.lock().unwrap().reviews.clear();

            svc.abandon_review_operation(&reference()).unwrap();

            let abandoned = last_operation(&svc);
            assert_eq!(
                abandoned.receipt.as_ref().unwrap(),
                &ReviewReceipt {
                    review_id: None,
                    decision: None,
                    remaining_pending_review: None,
                }
            );
            assert_eq!(abandoned.last_error, None);
            assert_eq!(count(&io.calls(), "SpecForgeDeleteReview"), 0);
        }

        /// Abandon of a review that was submitted and then dismissed: it was
        /// published, so the receipt names it, with no decision it can vouch
        /// for.
        #[test]
        fn abandon_names_a_dismissed_review_as_published() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            let io = ScriptedIo::github_only();
            svc.set_action_io_for_tests(io.clone());
            io.loss("SpecForgeCommentCleanup", Loss::ReplyWithoutEffect);
            seeded_comment_draft(&svc);
            submit_current(&svc).unwrap();
            {
                let mut world = io.github.lock().unwrap();
                let review = world.reviews.remove(0);
                world
                    .submitted
                    .insert(review.id.clone(), ("DISMISSED".to_string(), String::new()));
            }

            svc.abandon_review_operation(&reference()).unwrap();

            assert_eq!(
                last_operation(&svc).receipt.as_ref().unwrap(),
                &ReviewReceipt {
                    review_id: Some("RV_1".to_string()),
                    decision: None,
                    remaining_pending_review: None,
                }
            );
        }

        /// The owned review vanishes (deleted on github.com) before this run
        /// ever attempted its submit: nothing of this operation's could have
        /// submitted it, so the decision is left untouched — not journalled
        /// uncertain, which would block Resume — and the run pauses.
        #[test]
        fn a_review_gone_before_any_submit_leaves_the_decision_untouched() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            let io = ScriptedIo::github_only();
            svc.set_action_io_for_tests(io.clone());
            io.github.lock().unwrap().delete_after = Some("SpecForgeCommentCleanup".to_string());
            seeded_comment_draft(&svc);
            submit_current(&svc).unwrap();

            let paused = last_operation(&svc);
            assert_eq!(paused.phase, OperationPhase::Paused);
            assert_eq!(outcome_of(&paused, &LedgerStep::Decision), None);
            assert_eq!(
                paused.last_error.as_deref(),
                Some("the owned pending review is no longer pending on GitHub")
            );
            assert_eq!(count(&io.calls(), "SpecForgeSubmitReview"), 0);
            assert_eq!(count(&io.calls(), "SpecForgeReviewState"), 0);
        }

        /// A submit whose answer was lost, followed by a refused state read:
        /// the refusal proves nothing about whether the submit landed, so
        /// the decision stays uncertain rather than failed.
        #[test]
        fn a_refused_github_state_read_leaves_the_submit_uncertain() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            let io = ScriptedIo::github_only();
            svc.set_action_io_for_tests(io.clone());
            io.loss("SpecForgeSubmitReview", Loss::Reply);
            io.github
                .lock()
                .unwrap()
                .refused
                .insert("SpecForgeReviewState".to_string());
            seeded_comment_draft(&svc);
            submit_current(&svc).unwrap();

            let paused = last_operation(&svc);
            assert_eq!(paused.phase, OperationPhase::Paused);
            assert_eq!(
                outcome_of(&paused, &LedgerStep::Decision),
                Some(LedgerOutcome::Uncertain)
            );
            assert!(io.submitted("RV_1").is_some(), "the submit did land");
        }

        /// GitHub names a submitted review by the event it was submitted
        /// as. A review the reviewer submitted on github.com as another
        /// decision than the confirmed one is not this operation's
        /// submission: the decision stays uncertain and nothing claims the
        /// confirmed decision was applied.
        #[test]
        fn a_review_submitted_elsewhere_as_another_decision_is_not_claimed() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            let io = ScriptedIo::github_only();
            svc.set_action_io_for_tests(io.clone());
            // The submit is lost without effect: the review stays pending
            // and the operation pauses with the decision proven absent.
            io.loss("SpecForgeSubmitReview", Loss::ReplyWithoutEffect);
            seeded_comment_draft(&svc);
            submit_current(&svc).unwrap();
            let paused = last_operation(&svc);
            assert_eq!(paused.phase, OperationPhase::Paused);
            assert_eq!(outcome_of(&paused, &LedgerStep::Decision), None);

            // A crash left the decision's attempting marker behind, and the
            // reviewer then submitted that pending review on github.com as
            // an approval, not the confirmed Comment.
            svc.action_store
                .journal_outcome(
                    &paused.id,
                    &LedgerStep::Decision,
                    LedgerOutcome::Uncertain,
                    OperationPhase::Paused,
                    Some("the submit's answer was lost".to_string()),
                )
                .unwrap();
            {
                let mut world = io.github.lock().unwrap();
                let review = world.reviews.remove(0);
                world
                    .submitted
                    .insert(review.id.clone(), ("APPROVED".to_string(), String::new()));
            }

            // The state read's reconciliation reads the review's state.
            svc.review_action_state(&reference()).unwrap();
            let after = last_operation(&svc);
            assert_eq!(count(&io.calls(), "SpecForgeReviewState"), 2);
            assert_eq!(after.phase, OperationPhase::Paused);
            assert_eq!(
                outcome_of(&after, &LedgerStep::Decision),
                Some(LedgerOutcome::Uncertain)
            );
            assert_eq!(after.last_error.as_deref(), Some(SUBMITTED_OTHERWISE));
            assert_eq!(after.receipt, None, "no receipt claims the Comment");
            assert_eq!(count(&io.calls(), "SpecForgeSubmitReview"), 1);
        }

        /// Two same-process Resumes race for one operation: the winner holds
        /// the execution lock across its provider reads, and the loser is
        /// refused as live before any request or journal transition
        /// (`pull-request-actions`: *A state read races Resume or Abandon*).
        #[test]
        fn a_same_process_resume_race_has_one_runner() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            let io = ScriptedIo::github_only();
            svc.set_action_io_for_tests(io.clone());
            let draft = seeded_comment_draft(&svc);
            let (_, freeze) = svc
                .freeze_review_draft(&reference(), draft.revision)
                .unwrap();
            svc.accept_review_confirmation(freeze, |_svc, _operation| ())
                .unwrap();
            svc.review_action_state(&reference()).unwrap();
            assert_eq!(last_operation(&svc).phase, OperationPhase::Paused);

            let hold = io.hold_next_pending();
            let winner = {
                let svc = svc.clone();
                let reference = reference();
                std::thread::spawn(move || svc.resume_review_operation(&reference))
            };
            hold.entered
                .recv_timeout(HOLD_BOUND)
                .expect("the resume never sent its pending read");
            let state = svc.review_action_state(&reference()).unwrap();
            assert_eq!(
                state.operation.unwrap().phase,
                OperationPhase::Running,
                "the state read found the live lock and normalised nothing"
            );
            assert_eq!(
                svc.resume_review_operation(&reference()),
                Err(DraftMutationRefusal::OperationLive)
            );
            hold.release.send(()).unwrap();
            winner.join().unwrap().unwrap();
            assert_eq!(last_operation(&svc).phase, OperationPhase::Submitted);
            assert_eq!(count(&io.calls(), "SpecForgeCreatePendingReview"), 1);
            assert_eq!(count(&io.calls(), "SpecForgeSubmitReview"), 1);
        }

        /// A BitBucket draft with one reply and a summary, frozen and
        /// submitted.
        fn submit_bitbucket_reply(svc: &AppService, bitbucket: &PullRequestReference) {
            svc.create_review_draft(bitbucket).unwrap();
            let draft = svc
                .edit_review_draft(
                    bitbucket,
                    1,
                    ReviewDecision::Comment,
                    Some("The summary.".to_string()),
                    vec![reply_input("First.", "11")],
                )
                .unwrap();
            let (_, freeze) = svc.freeze_review_draft(bitbucket, draft.revision).unwrap();
            svc.submit_review_confirmation(freeze).unwrap();
        }

        /// A POST that timed out and that a read proved absent can still
        /// land afterwards. Resume reads the marker again before repeating
        /// it: the late comment is confirmed, never posted a second time.
        #[test]
        fn resume_confirms_a_bitbucket_write_that_landed_after_its_absence_proof() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, bitbucket) = seeded_bitbucket(dir.path());
            let io = ScriptedIo::github_only();
            svc.set_action_io_for_tests(io.clone());
            io.bitbucket.lock().unwrap().lose_next_post = Some(true);
            submit_bitbucket_reply(&svc, &bitbucket);

            let paused = operation_of(&svc, &bitbucket);
            assert_eq!(paused.phase, OperationPhase::Paused);
            assert!(paused.ledger.is_empty(), "the reply was proven absent");
            assert_eq!(io.bitbucket_bodies().len(), 1);

            io.bitbucket.lock().unwrap().land_late();
            assert_eq!(svc.resume_review_operation(&bitbucket), Ok(()));

            let finished = operation_of(&svc, &bitbucket);
            assert_eq!(finished.phase, OperationPhase::Submitted);
            assert_eq!(
                io.bitbucket_bodies().len(),
                2,
                "the late reply was confirmed; only the summary was posted"
            );
            assert_eq!(io.bitbucket_comments().len(), 2, "no duplicate reply");
        }

        /// A refused reconciliation read proves nothing about a write whose
        /// answer was lost: the step stays uncertain, never failed, so the
        /// receipt keeps it as a possible effect.
        #[test]
        fn a_refused_bitbucket_reconciliation_read_leaves_the_write_uncertain() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, bitbucket) = seeded_bitbucket(dir.path());
            let io = ScriptedIo::github_only();
            svc.set_action_io_for_tests(io.clone());
            {
                let mut world = io.bitbucket.lock().unwrap();
                world.lose_next_post = Some(false);
                world.refuse_comment_reads = true;
            }
            submit_bitbucket_reply(&svc, &bitbucket);

            let paused = operation_of(&svc, &bitbucket);
            assert_eq!(paused.phase, OperationPhase::Paused);
            assert_eq!(paused.ledger.len(), 1);
            assert_eq!(paused.ledger[0].outcome, LedgerOutcome::Uncertain);
            assert_eq!(io.bitbucket_comments().len(), 1, "the reply did land");
        }

        /// A BitBucket Comment submission writes each frozen reply in order,
        /// then the non-empty summary, each behind its commit guard, and
        /// finishes without touching a decision endpoint
        /// (`pull-request-actions`: *BitBucket Submission Is Sequential and
        /// Durably Partial*).
        #[test]
        fn a_bitbucket_comment_writes_replies_then_summary_and_finishes() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, bitbucket) = seeded_bitbucket(dir.path());
            let io = ScriptedIo::github_only();
            svc.set_action_io_for_tests(io.clone());
            svc.create_review_draft(&bitbucket).unwrap();
            let draft = svc
                .edit_review_draft(
                    &bitbucket,
                    1,
                    ReviewDecision::Comment,
                    Some("The summary.".to_string()),
                    vec![reply_input("First.", "11"), reply_input("Second.", "12")],
                )
                .unwrap();

            let (_, freeze) = svc.freeze_review_draft(&bitbucket, draft.revision).unwrap();
            svc.submit_review_confirmation(freeze).unwrap();

            let operation = operation_of(&svc, &bitbucket);
            assert_eq!(operation.phase, OperationPhase::Submitted);
            assert_eq!(
                operation.receipt,
                Some(ReviewReceipt {
                    review_id: None,
                    decision: None,
                    remaining_pending_review: None,
                })
            );
            let ids = item_ids(&draft);
            let bodies = io.bitbucket_bodies();
            assert_eq!(bodies.len(), 3, "two replies and the summary, no decision");
            let first: Value = serde_json::from_str(&bodies[0]).unwrap();
            let second: Value = serde_json::from_str(&bodies[1]).unwrap();
            let summary: Value = serde_json::from_str(&bodies[2]).unwrap();
            assert_eq!(
                first.pointer("/content/raw").and_then(Value::as_str),
                Some(
                    crate::github_review::provisional_body(
                        &crate::github_review::item_marker(&operation.id, &ids[0]),
                        "First.",
                    )
                    .as_str()
                )
            );
            assert_eq!(
                first.pointer("/parent/id").and_then(Value::as_u64),
                Some(11)
            );
            assert_eq!(
                second.pointer("/content/raw").and_then(Value::as_str),
                Some(
                    crate::github_review::provisional_body(
                        &crate::github_review::item_marker(&operation.id, &ids[1]),
                        "Second.",
                    )
                    .as_str()
                )
            );
            assert_eq!(
                second.pointer("/parent/id").and_then(Value::as_u64),
                Some(12)
            );
            assert_eq!(
                summary.pointer("/content/raw").and_then(Value::as_str),
                Some(
                    crate::github_review::provisional_body(
                        &crate::github_review::item_marker(&operation.id, "summary"),
                        "The summary.",
                    )
                    .as_str()
                )
            );
            assert!(
                summary.get("parent").is_none(),
                "the summary is one general comment"
            );
            assert!(
                io.bitbucket_calls()
                    .iter()
                    .all(|call| !call.contains("/approve") && !call.contains("/request-changes")),
                "a Comment has no decision endpoint"
            );
            assert_eq!(io.bitbucket_comments().len(), 3);
        }

        /// A native state read reconciles an uncertain write under the
        /// stamped credential and actor even though the cached commits have
        /// moved, confirms it, and never continues; Resume still re-asserts
        /// the frozen commits and refuses as stale without a request
        /// (`pull-request-actions`: *Interrupted Operations Reconcile Without
        /// Automatic Mutation*; *Reconciliation confirms but does not
        /// continue*).
        #[test]
        fn a_state_read_reconciles_an_uncertain_write_under_moved_commits() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, context) =
                seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            let io = ScriptedIo::github_only();
            svc.set_action_io_for_tests(io.clone());
            io.loss("SpecForgeAddReply", Loss::Reply);
            let draft = seeded_comment_draft(&svc);

            submit_current(&svc).unwrap();
            let paused = last_operation(&svc);
            assert_eq!(paused.phase, OperationPhase::Paused);
            let step = reply_step(&draft, 0);
            // A crash right after the ambiguous write, before its own
            // reconciliation read: the durable attempting entry stands
            // uncertain.
            svc.action_store
                .journal_outcome(
                    &paused.id,
                    &step,
                    LedgerOutcome::Uncertain,
                    OperationPhase::Paused,
                    Some("the write's answer was lost".to_string()),
                )
                .unwrap();

            // A push lands: the cached detail is current under the same
            // credential, but its commits are not the frozen basis.
            let generation = svc
                .pull_request_details
                .generation(PullRequestProvider::Github);
            assert!(svc.pull_request_details.store(
                read_basis(
                    &reference().key(),
                    generation,
                    context.fingerprint(),
                    "head2",
                    "base",
                    Vec::new(),
                    vec![thread("PRRT_1", true)],
                ),
                || true,
            ));

            let before = io.calls().len();
            let state = svc.review_action_state(&reference()).unwrap();
            assert_eq!(state.operation.unwrap().phase, OperationPhase::Paused);
            let reconciled = last_operation(&svc);
            assert_eq!(
                outcome_of(&reconciled, &step),
                Some(LedgerOutcome::Confirmed {
                    provider_id: Some("C_1".to_string())
                }),
                "the bounded read proved the marker and confirmed the write"
            );
            assert_eq!(
                io.calls()[before..].to_vec(),
                ["SpecForgePendingReviews"],
                "the reconciliation read sent no mutation"
            );
            assert_eq!(count(&io.calls(), "SpecForgeAddReply"), 1);
            assert_eq!(count(&io.calls(), "SpecForgeCreatePendingReview"), 1);
            assert_eq!(count(&io.calls(), "SpecForgeSubmitReview"), 0);

            // Resume re-asserts the frozen commits: the push fences it
            // before any request, and the confirmed write stays.
            assert_eq!(
                svc.resume_review_operation(&reference()),
                Err(DraftMutationRefusal::Blocked {
                    reason: BlockedReason::StaleCommits
                })
            );
            assert_eq!(io.calls().len(), before + 1, "Resume sent nothing");
            assert_eq!(last_operation(&svc).phase, OperationPhase::Paused);
        }

        /// The ordinary detail read a submission triggers, answered: the
        /// scripted provider serves no detail, so a test that keeps working
        /// after a submission stores the seeded one again.
        fn restore_detail(svc: &AppService, context: &ResolvedCredentialContext) {
            let generation = svc
                .pull_request_details
                .generation(PullRequestProvider::Github);
            assert!(svc.pull_request_details.store(
                read_detail(
                    &reference().key(),
                    generation,
                    context.fingerprint(),
                    Vec::new(),
                    vec![thread("PRRT_1", true)],
                ),
                || true,
            ));
        }

        /// Start over restarts revisions at 1 under a new draft UUID, so a
        /// replaced draft's operation claims nothing of the new draft: the
        /// new draft's revision 2 submits even though the old draft's
        /// revision 2 was confirmed (`pull-request-actions`: *a draft
        /// revision SHALL belong to at most one operation*).
        #[test]
        fn a_replaced_drafts_operation_does_not_claim_the_new_drafts_revision() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, context) =
                seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            let io = ScriptedIo::github_only();
            svc.set_action_io_for_tests(io.clone());
            let old = seeded_comment_draft(&svc);
            assert_eq!(old.revision, 2);
            submit_current(&svc).unwrap();
            assert_eq!(last_operation(&svc).phase, OperationPhase::Submitted);

            restore_detail(&svc, &context);
            let fresh = svc.start_review_draft_over(&reference()).unwrap();
            let fresh = svc
                .edit_review_draft(
                    &reference(),
                    fresh.revision,
                    ReviewDecision::Comment,
                    Some("Another pass.".to_string()),
                    Vec::new(),
                )
                .unwrap();
            assert_eq!(fresh.revision, old.revision, "the revisions collide");

            submit_current(&svc).unwrap();
            let latest = last_operation(&svc);
            assert_eq!(latest.draft_id, fresh.id);
            assert_eq!(latest.phase, OperationPhase::Submitted);
        }

        /// The status shows the operation accepted last, not the one with
        /// the highest frozen revision: an older draft's operation can carry
        /// the higher revision once Start over has restarted them.
        #[test]
        fn the_last_operation_is_the_newest_not_the_highest_revision() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, context) =
                seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            let io = ScriptedIo::github_only();
            svc.set_action_io_for_tests(io.clone());
            let old = seeded_comment_draft(&svc);
            let old = svc
                .edit_review_draft(
                    &reference(),
                    old.revision,
                    ReviewDecision::Comment,
                    Some("A longer summary.".to_string()),
                    Vec::new(),
                )
                .unwrap();
            assert_eq!(old.revision, 3);
            submit_current(&svc).unwrap();

            restore_detail(&svc, &context);
            let fresh = svc.start_review_draft_over(&reference()).unwrap();
            let fresh = svc
                .edit_review_draft(
                    &reference(),
                    fresh.revision,
                    ReviewDecision::Comment,
                    Some("Another pass.".to_string()),
                    Vec::new(),
                )
                .unwrap();
            assert!(fresh.revision < old.revision);
            submit_current(&svc).unwrap();

            assert_eq!(last_operation(&svc).draft_id, fresh.id);
            let state = svc.review_action_state(&reference()).unwrap();
            let shown = state.operation.unwrap().id;
            assert_eq!(
                shown,
                last_operation(&svc).id,
                "the state read shows it too"
            );
        }

        /// A state read that reconciles a paused operation and proves
        /// nothing new leaves the journal alone and sends no notice. Every
        /// native window answers an operation notice by reading state again,
        /// so a notice per unproductive reconciliation would loop for as long
        /// as the pull request stays open.
        #[test]
        fn an_unproductive_reconciliation_notifies_once() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            let io = ScriptedIo::github_only();
            svc.set_action_io_for_tests(io.clone());
            io.loss("SpecForgeAddReply", Loss::Reply);
            let draft = seeded_comment_draft(&svc);

            submit_current(&svc).unwrap();
            let paused = last_operation(&svc);
            let step = reply_step(&draft, 0);
            svc.action_store
                .journal_outcome(
                    &paused.id,
                    &step,
                    LedgerOutcome::Uncertain,
                    OperationPhase::Paused,
                    Some("the write's answer was lost".to_string()),
                )
                .unwrap();
            // The owned pending review is gone from every read, so the
            // reconciliation can never prove the write either way.
            io.github.lock().unwrap().reviews.clear();

            let mut invalidations = svc.subscribe_action_notices();
            svc.review_action_state(&reference()).unwrap();
            let first = last_operation(&svc);
            assert_eq!(outcome_of(&first, &step), Some(LedgerOutcome::Uncertain));
            assert!(
                invalidations.try_recv().is_ok(),
                "the first reconciliation changed the reason and says so"
            );
            assert!(invalidations.try_recv().is_err());

            let reads = count(&io.calls(), "SpecForgePendingReviews");
            svc.review_action_state(&reference()).unwrap();
            assert_eq!(
                count(&io.calls(), "SpecForgePendingReviews"),
                reads + 1,
                "the second read did reconcile"
            );
            assert_eq!(last_operation(&svc), first, "and changed nothing");
            assert!(
                invalidations.try_recv().is_err(),
                "an unchanged journal sends no notice"
            );
        }

        /// A live run's execution lock is the whole proof across processes:
        /// a second process's state read leaves the live phase untouched,
        /// and its Resume and Abandon refuse as live before any request.
        /// Once the lock is released, the same read normalises the residue
        /// to paused (`pull-request-actions`: *A state read races Resume or
        /// Abandon*, *Restart never resumes by itself*).
        #[test]
        fn a_second_process_refuses_a_live_operations_resume_and_abandon() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            let io = ScriptedIo::github_only();
            svc.set_action_io_for_tests(io.clone());
            let draft = seeded_comment_draft(&svc);
            let (_, freeze) = svc
                .freeze_review_draft(&reference(), draft.revision)
                .unwrap();
            svc.accept_review_confirmation(freeze, |_svc, _operation| ())
                .unwrap();
            let id = last_operation(&svc).id.clone();
            let lock = svc.action_store.execution_lock(&id);
            let guard = lock.try_lock().unwrap().unwrap();

            let second = AppService::bootstrap(dir.path().to_path_buf());
            let state = second.review_action_state(&reference()).unwrap();
            assert_eq!(
                state.operation.unwrap().phase,
                OperationPhase::Running,
                "a live owner's phase is not crash residue"
            );
            assert_eq!(
                second.resume_review_operation(&reference()),
                Err(DraftMutationRefusal::OperationLive)
            );
            assert_eq!(
                second.abandon_review_operation(&reference()),
                Err(DraftMutationRefusal::OperationLive)
            );
            assert!(io.calls().is_empty(), "no provider request was sent");

            drop(guard);
            let state = second.review_action_state(&reference()).unwrap();
            assert_eq!(
                state.operation.unwrap().phase,
                OperationPhase::Paused,
                "the released lock proves the residue dead"
            );
            assert!(io.calls().is_empty(), "the state read sent nothing");
        }

        /// A credential replaced by another process is durable state this
        /// process sees at Resume's gate: the frozen stamp is fenced before
        /// any request, and the journal stays exactly as it was
        /// (`pull-request-actions`: *Current State Authorises Every Draft and
        /// Submission Boundary*).
        #[test]
        fn a_second_processs_credential_replacement_fences_the_first_processs_resume() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            let io = ScriptedIo::github_only();
            svc.set_action_io_for_tests(io.clone());
            let draft = seeded_comment_draft(&svc);
            let (_, freeze) = svc
                .freeze_review_draft(&reference(), draft.revision)
                .unwrap();
            svc.accept_review_confirmation(freeze, |_svc, _operation| ())
                .unwrap();
            svc.review_action_state(&reference()).unwrap();
            let paused = last_operation(&svc);
            assert_eq!(paused.phase, OperationPhase::Paused);
            let stamp = paused.stamp.clone();

            let second = AppService::bootstrap(dir.path().to_path_buf());
            second
                .set_github_token("ghpCrossReplaced".to_string())
                .unwrap();

            // This test's settings stores use per-process in-memory
            // credential storage, so the first process cannot read the new
            // secure entry the second wrote; production's shared OS store
            // would name `CredentialChanged` instead. Either answer is the
            // same fence: no usable current credential for the frozen stamp.
            assert!(
                matches!(
                    svc.resume_review_operation(&reference()),
                    Err(DraftMutationRefusal::Blocked {
                        reason: BlockedReason::CredentialChanged | BlockedReason::LegacyCredential
                    })
                ),
                "the durable replacement fenced Resume"
            );
            assert!(
                io.calls().is_empty(),
                "nothing was sent under the new credential"
            );
            let still = last_operation(&svc);
            assert_eq!(still.phase, OperationPhase::Paused);
            assert_eq!(still.stamp, stamp, "the frozen stamp was not rewritten");
        }

        // ---------------------------------------------- the acceptance gate

        /// A secure store that answers like the in-memory one until it has
        /// been read `available` times, and refuses every read after: the
        /// operating system's store locking between two boundaries.
        #[derive(Default)]
        struct LockingStore {
            inner: crate::credential_store::InMemoryCredentialStore,
            reads: std::sync::atomic::AtomicUsize,
            available: Mutex<Option<usize>>,
        }

        impl LockingStore {
            fn reads(&self) -> usize {
                self.reads.load(std::sync::atomic::Ordering::SeqCst)
            }

            fn lock_after(&self, reads: usize) {
                *self.available.lock().unwrap() = Some(reads);
            }
        }

        impl crate::credential_store::CredentialStore for LockingStore {
            fn read(
                &self,
                id: &crate::credential_store::CredentialEntryId,
            ) -> Result<Option<String>, crate::credential_store::CredentialStoreError> {
                let read = self.reads.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                if self
                    .available
                    .lock()
                    .unwrap()
                    .is_some_and(|available| read >= available)
                {
                    return Err(crate::credential_store::CredentialStoreError::new(
                        crate::credential_store::CredentialStoreOperation::Read,
                        "the store is locked",
                    ));
                }
                self.inner.read(id)
            }

            fn write(
                &self,
                id: &crate::credential_store::CredentialEntryId,
                secret: &str,
            ) -> Result<(), crate::credential_store::CredentialStoreError> {
                self.inner.write(id, secret)
            }

            fn delete(
                &self,
                id: &crate::credential_store::CredentialEntryId,
            ) -> Result<(), crate::credential_store::CredentialStoreError> {
                self.inner.delete(id)
            }
        }

        /// The pre-request gate repeats once the journal is durable. A
        /// credential that stops resolving in exactly that interval leaves
        /// the operation persisted but paused with the gate's reason, and
        /// no provider request is sent (`pull-request-actions`: *Native
        /// Confirmation Freezes One Exact Draft Revision*).
        #[test]
        fn a_credential_lost_after_the_journal_pauses_the_operation_unsent() {
            let dir = tempfile::tempdir().unwrap();
            let store = Arc::new(LockingStore::default());
            let mut svc = AppService::bootstrap(dir.path().to_path_buf());
            svc.settings = Arc::new(SettingsStore::load_with_credential_store(
                dir.path().join("settings.json"),
                store.clone(),
            ));
            super::review_drafts::seed(&svc, Vec::new(), vec![thread("PRRT_1", true)], false);
            let io = ScriptedIo::github_only();
            svc.set_action_io_for_tests(io.clone());
            let draft = seeded_comment_draft(&svc);
            let (_, freeze) = svc
                .freeze_review_draft(&reference(), draft.revision)
                .unwrap();

            // One gate's worth of reads, measured: acceptance's own gate gets
            // exactly that many, and the store locks before the next one.
            let before = store.reads();
            svc.review_operation_run_gate(&reference(), &freeze.stamp, &freeze.draft)
                .unwrap();
            let per_gate = store.reads() - before;
            assert!(per_gate > 0, "the gate resolves the credential afresh");
            store.lock_after(store.reads() + per_gate);

            let refused = svc.submit_review_confirmation(freeze);
            assert!(
                matches!(refused, Err(DraftMutationRefusal::Blocked { .. })),
                "{refused:?}"
            );
            let paused = last_operation(&svc);
            assert_eq!(paused.phase, OperationPhase::Paused);
            assert!(paused.last_error.is_some(), "the pause names the gate");
            assert!(paused.ledger.is_empty());
            assert!(io.calls().is_empty(), "nothing was sent");
        }

        // ------------------------------------------------ GitHub stop paths

        /// An item write GitHub refuses with a 403 fails its step: the ledger
        /// says so, the operation pauses, and Resume refuses to retry it under
        /// the same credential (`pull-request-actions`: *Review Operations
        /// Respect Provider Failure Boundaries*).
        #[test]
        fn a_refused_item_write_fails_its_step_and_is_never_retried() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            let io = ScriptedIo::github_only();
            svc.set_action_io_for_tests(io.clone());
            io.github
                .lock()
                .unwrap()
                .refused
                .insert("SpecForgeAddReply".to_string());
            let draft = seeded_comment_draft(&svc);

            submit_current(&svc).unwrap();

            let paused = last_operation(&svc);
            assert_eq!(paused.phase, OperationPhase::Paused);
            assert!(
                matches!(
                    outcome_of(&paused, &reply_step(&draft, 0)),
                    Some(LedgerOutcome::Failed { .. })
                ),
                "{:?}",
                paused.ledger
            );
            assert!(matches!(
                svc.resume_review_operation(&reference()),
                Err(DraftMutationRefusal::OperationNotEligible { .. })
            ));
            assert_eq!(count(&io.calls(), "SpecForgeAddReply"), 1);
        }

        /// A pending-review read GitHub refuses stops the run before any
        /// write, and leaves the operation paused with the refusal's reason
        /// rather than running.
        #[test]
        fn a_refused_pending_read_pauses_before_any_write() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            let io = ScriptedIo::github_only();
            svc.set_action_io_for_tests(io.clone());
            io.github
                .lock()
                .unwrap()
                .refused
                .insert("SpecForgePendingReviews".to_string());
            seeded_comment_draft(&svc);

            submit_current(&svc).unwrap();

            let paused = last_operation(&svc);
            assert_eq!(paused.phase, OperationPhase::Paused);
            assert!(paused.last_error.is_some(), "the pause names the refusal");
            assert!(paused.ledger.is_empty());
            assert_eq!(io.calls(), ["SpecForgePendingReviews"]);
        }

        /// The pass before the submit finds this operation's marked review
        /// under another id than the one it recorded: no cleanup edit
        /// touches that review, and nothing is submitted.
        #[test]
        fn a_submit_refuses_a_marked_review_it_did_not_record() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            let io = ScriptedIo::github_only();
            svc.set_action_io_for_tests(io.clone());
            io.github.lock().unwrap().rename_after = Some("SpecForgeAddReply".to_string());
            seeded_comment_draft(&svc);

            submit_current(&svc).unwrap();

            let paused = last_operation(&svc);
            assert_eq!(paused.phase, OperationPhase::Paused);
            assert_eq!(
                paused.last_error.as_deref(),
                Some("the operation's marked review is not the one it recorded")
            );
            assert_eq!(count(&io.calls(), "SpecForgeCommentCleanup"), 0);
            assert_eq!(count(&io.calls(), "SpecForgeSubmitReview"), 0);
        }

        /// The cleanup changed the review, and the pass right before the
        /// submit finds this operation's marked review under another id:
        /// nothing is submitted.
        #[test]
        fn the_pass_after_the_cleanup_refuses_a_review_it_did_not_record() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            let io = ScriptedIo::github_only();
            svc.set_action_io_for_tests(io.clone());
            io.github.lock().unwrap().rename_after = Some("SpecForgeCommentCleanup".to_string());
            seeded_comment_draft(&svc);

            submit_current(&svc).unwrap();

            let paused = last_operation(&svc);
            assert_eq!(paused.phase, OperationPhase::Paused);
            assert_eq!(
                paused.last_error.as_deref(),
                Some("the operation's marked review is not the one it recorded")
            );
            assert_eq!(count(&io.calls(), "SpecForgeCommentCleanup"), 1);
            assert_eq!(count(&io.calls(), "SpecForgeSubmitReview"), 0);
            assert_eq!(io.submitted("RV_1"), None);
        }

        /// A cleanup edit that lands another body than the frozen prose —
        /// another hand edited the comment — stops the run before the
        /// submit.
        #[test]
        fn a_cleanup_landing_another_body_stops_before_the_submit() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            let io = ScriptedIo::github_only();
            svc.set_action_io_for_tests(io.clone());
            io.github.lock().unwrap().cleanup_lands = Some("Edited on github.com.".to_string());
            seeded_comment_draft(&svc);

            submit_current(&svc).unwrap();

            let paused = last_operation(&svc);
            assert_eq!(paused.phase, OperationPhase::Paused);
            assert_eq!(
                paused.last_error.as_deref(),
                Some("the cleanup edit left a body other than the frozen prose")
            );
            assert_eq!(count(&io.calls(), "SpecForgeSubmitReview"), 0);
        }

        /// A cleanup edit whose answer is lost but whose edit landed is
        /// confirmed by the whole pass after it, and the run submits.
        #[test]
        fn a_lost_cleanup_answer_whose_edit_landed_continues_to_the_submit() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            let io = ScriptedIo::github_only();
            svc.set_action_io_for_tests(io.clone());
            io.loss("SpecForgeCommentCleanup", Loss::Reply);
            seeded_comment_draft(&svc);

            submit_current(&svc).unwrap();

            assert_eq!(last_operation(&svc).phase, OperationPhase::Submitted);
            assert_eq!(count(&io.calls(), "SpecForgeCommentCleanup"), 1);
            assert_eq!(count(&io.calls(), "SpecForgeSubmitReview"), 1);
        }

        /// A cleanup edit whose answer is lost, and whose comment then reads
        /// as neither the frozen prose nor its provisional form, cannot be
        /// reconciled: the pause does not offer to clean it again.
        #[test]
        fn a_lost_cleanup_answer_finding_another_body_is_not_cleaned_again() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            let io = ScriptedIo::github_only();
            svc.set_action_io_for_tests(io.clone());
            io.loss("SpecForgeCommentCleanup", Loss::Reply);
            io.github.lock().unwrap().cleanup_lands = Some("Edited on github.com.".to_string());
            seeded_comment_draft(&svc);

            submit_current(&svc).unwrap();

            let paused = last_operation(&svc);
            assert_eq!(paused.phase, OperationPhase::Paused);
            assert_eq!(
                paused.last_error.as_deref(),
                Some("the cleanup edit's result could not be reconciled")
            );
            assert_eq!(count(&io.calls(), "SpecForgeSubmitReview"), 0);
        }

        // --------------------------------- reconciliation reads that fall short

        /// A lost reply's reconciliation read whose comment connection names
        /// a page it could not reach confirms nothing, even where it sees the
        /// marker once: a duplicate may sit on the page it did not reach.
        #[test]
        fn a_marker_seen_on_a_partial_comment_read_stays_uncertain() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            let io = ScriptedIo::github_only();
            svc.set_action_io_for_tests(io.clone());
            io.loss("SpecForgeAddReply", Loss::Reply);
            io.github.lock().unwrap().truncate_after = Some("SpecForgeAddReply".to_string());
            let draft = seeded_comment_draft(&svc);

            submit_current(&svc).unwrap();

            let paused = last_operation(&svc);
            assert_eq!(paused.phase, OperationPhase::Paused);
            assert_eq!(
                outcome_of(&paused, &reply_step(&draft, 0)),
                Some(LedgerOutcome::Uncertain)
            );
        }

        /// A lost reply's marker missing from a partial comment read is not
        /// proven absent either: the write stays uncertain, and the pause
        /// says the read proved nothing.
        #[test]
        fn a_marker_missing_from_a_partial_comment_read_stays_uncertain() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            let io = ScriptedIo::github_only();
            svc.set_action_io_for_tests(io.clone());
            io.loss("SpecForgeAddReply", Loss::ReplyWithoutEffect);
            io.github.lock().unwrap().truncate_after = Some("SpecForgeAddReply".to_string());
            let draft = seeded_comment_draft(&svc);

            submit_current(&svc).unwrap();

            let paused = last_operation(&svc);
            assert_eq!(
                outcome_of(&paused, &reply_step(&draft, 0)),
                Some(LedgerOutcome::Uncertain)
            );
            assert_eq!(
                paused.last_error.as_deref(),
                Some("the item write's reconciliation read proved nothing")
            );
        }

        /// A reconciliation read that lists the owned review twice is not
        /// one whole answer: a marker it does not find is not proven absent,
        /// so the write stays uncertain instead of eligible for Resume.
        #[test]
        fn a_marker_missing_from_an_incomplete_review_read_stays_uncertain() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            let io = ScriptedIo::github_only();
            svc.set_action_io_for_tests(io.clone());
            io.loss("SpecForgeAddReply", Loss::ReplyWithoutEffect);
            io.github.lock().unwrap().duplicate_after = Some("SpecForgeAddReply".to_string());
            let draft = seeded_comment_draft(&svc);

            submit_current(&svc).unwrap();

            let paused = last_operation(&svc);
            assert_eq!(
                outcome_of(&paused, &reply_step(&draft, 0)),
                Some(LedgerOutcome::Uncertain)
            );
            assert!(matches!(
                svc.resume_review_operation(&reference()),
                Err(DraftMutationRefusal::OperationNotEligible { .. })
            ));
            assert_eq!(count(&io.calls(), "SpecForgeAddReply"), 1);
        }

        // ------------------------------------------- resumes of a paused run

        /// Resume's first pass finds this operation's marked review under
        /// another id than the one it recorded: the run stops right there,
        /// with no further read and no write.
        #[test]
        fn resume_stops_at_a_marked_review_it_did_not_record() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            let io = ScriptedIo::github_only();
            svc.set_action_io_for_tests(io.clone());
            io.loss("SpecForgeCommentCleanup", Loss::ReplyWithoutEffect);
            seeded_comment_draft(&svc);
            submit_current(&svc).unwrap();
            assert_eq!(last_operation(&svc).phase, OperationPhase::Paused);
            io.github.lock().unwrap().reviews[0].id = "RV_other".to_string();

            let before = io.calls().len();
            assert_eq!(svc.resume_review_operation(&reference()), Ok(()));

            let paused = last_operation(&svc);
            assert_eq!(paused.phase, OperationPhase::Paused);
            assert_eq!(
                paused.last_error.as_deref(),
                Some("the operation's marked review is not the one it recorded")
            );
            assert_eq!(io.calls()[before..], ["SpecForgePendingReviews"]);
        }

        /// Resume finds the owned review gone before this operation ever
        /// attempted its submit: nothing of its own can have submitted it,
        /// so no state read is spent and the decision stays untouched.
        #[test]
        fn resume_of_a_review_gone_before_any_submit_reads_no_state() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            let io = ScriptedIo::github_only();
            svc.set_action_io_for_tests(io.clone());
            io.loss("SpecForgeCommentCleanup", Loss::ReplyWithoutEffect);
            seeded_comment_draft(&svc);
            submit_current(&svc).unwrap();
            io.github.lock().unwrap().reviews.clear();

            assert_eq!(svc.resume_review_operation(&reference()), Ok(()));

            let paused = last_operation(&svc);
            assert_eq!(paused.phase, OperationPhase::Paused);
            assert_eq!(
                paused.last_error.as_deref(),
                Some("the operation's owned pending review is no longer pending on GitHub")
            );
            assert_eq!(outcome_of(&paused, &LedgerStep::Decision), None);
            assert_eq!(count(&io.calls(), "SpecForgeReviewState"), 0);
        }

        /// A run that crashed leaves a live phase behind. Resume itself
        /// normalises it under the released lock and continues, with no
        /// state read needed first (`pull-request-actions`: *Restart never
        /// resumes by itself*).
        #[test]
        fn resume_normalises_a_crashed_run_itself() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            let io = ScriptedIo::github_only();
            svc.set_action_io_for_tests(io.clone());
            let draft = seeded_comment_draft(&svc);
            let (_, freeze) = svc
                .freeze_review_draft(&reference(), draft.revision)
                .unwrap();
            svc.accept_review_confirmation(freeze, |_svc, _operation| ())
                .unwrap();
            assert_eq!(last_operation(&svc).phase, OperationPhase::Running);

            assert_eq!(svc.resume_review_operation(&reference()), Ok(()));

            assert_eq!(last_operation(&svc).phase, OperationPhase::Submitted);
            assert_eq!(count(&io.calls(), "SpecForgeSubmitReview"), 1);
        }

        /// A GitHub Comment of one reply and no summary still submits as its
        /// last step. Paused before it, the operation is not complete: a
        /// state read sends nothing, and Resume submits it.
        #[test]
        fn a_reply_only_comment_is_complete_only_once_submitted() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            let io = ScriptedIo::github_only();
            svc.set_action_io_for_tests(io.clone());
            io.loss("SpecForgeCommentCleanup", Loss::ReplyWithoutEffect);
            svc.create_review_draft(&reference()).unwrap();
            svc.edit_review_draft(
                &reference(),
                1,
                ReviewDecision::Comment,
                None,
                vec![reply_input("Agreed.", "PRRT_1")],
            )
            .unwrap();
            submit_current(&svc).unwrap();
            assert_eq!(last_operation(&svc).phase, OperationPhase::Paused);

            let before = io.calls().len();
            let state = svc.review_action_state(&reference()).unwrap();
            assert_eq!(state.operation.unwrap().phase, OperationPhase::Paused);
            assert_eq!(io.calls().len(), before, "the state read sent nothing");

            assert_eq!(svc.resume_review_operation(&reference()), Ok(()));
            assert_eq!(last_operation(&svc).phase, OperationPhase::Submitted);
            assert_eq!(count(&io.calls(), "SpecForgeSubmitReview"), 1);
            assert_eq!(
                io.submitted("RV_1"),
                Some(("COMMENTED".to_string(), String::new()))
            );
        }

        /// A journal whose every step is confirmed but whose terminal
        /// transition is missing — a crash after the submit's confirmation —
        /// is finished by Resume from the ledger alone: nothing is sent, and
        /// the receipt names the review the decision's confirmation recorded.
        #[test]
        fn resume_finishes_a_fully_confirmed_journal_from_its_ledger() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            let io = ScriptedIo::github_only();
            svc.set_action_io_for_tests(io.clone());
            io.loss("SpecForgeCommentCleanup", Loss::ReplyWithoutEffect);
            seeded_comment_draft(&svc);
            submit_current(&svc).unwrap();
            let paused = last_operation(&svc);
            for (step, provider_id) in [
                (LedgerStep::Summary, None),
                (LedgerStep::Decision, Some("RV_1".to_string())),
            ] {
                svc.action_store
                    .journal_outcome(
                        &paused.id,
                        &step,
                        LedgerOutcome::Confirmed { provider_id },
                        OperationPhase::Paused,
                        None,
                    )
                    .unwrap();
            }

            let before = io.calls().len();
            assert_eq!(svc.resume_review_operation(&reference()), Ok(()));

            let finished = last_operation(&svc);
            assert_eq!(finished.phase, OperationPhase::Submitted);
            assert_eq!(
                finished
                    .receipt
                    .as_ref()
                    .and_then(|receipt| receipt.review_id.clone()),
                Some("RV_1".to_string())
            );
            assert_eq!(io.calls().len(), before, "nothing was sent");
        }

        /// An abandoned operation is finished: a later state read reconciles
        /// none of its uncertain effects and sends nothing.
        #[test]
        fn a_state_read_leaves_an_abandoned_operation_alone() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
            let io = ScriptedIo::github_only();
            svc.set_action_io_for_tests(io.clone());
            io.loss("SpecForgeAddReply", Loss::Duplicate);
            seeded_comment_draft(&svc);
            submit_current(&svc).unwrap();
            svc.abandon_review_operation(&reference()).unwrap();
            let abandoned = last_operation(&svc);
            assert_eq!(abandoned.phase, OperationPhase::Abandoned);

            let before = io.calls().len();
            let state = svc.review_action_state(&reference()).unwrap();

            assert_eq!(state.operation.unwrap().phase, OperationPhase::Abandoned);
            assert_eq!(io.calls().len(), before, "the state read sent nothing");
            assert_eq!(last_operation(&svc), abandoned);
        }

        // ----------------------------------------------- BitBucket boundaries

        /// Every BitBucket request carries the username and API token of the
        /// stored credential the operation was authorised under.
        #[test]
        fn every_bitbucket_request_carries_the_stored_credential() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, bitbucket) = seeded_bitbucket(dir.path());
            let io = ScriptedIo::github_only();
            svc.set_action_io_for_tests(io.clone());

            submit_bitbucket_reply(&svc, &bitbucket);

            assert_eq!(
                operation_of(&svc, &bitbucket).phase,
                OperationPhase::Submitted
            );
            let credentials = io.bitbucket.lock().unwrap().credentials.clone();
            assert!(!credentials.is_empty());
            assert!(
                credentials
                    .iter()
                    .all(|(username, token)| username == "ada" && token == "ATBB_tok"),
                "{credentials:?}"
            );
        }

        /// A BitBucket draft whose only content is its summary, frozen and
        /// submitted.
        fn submit_bitbucket_summary(svc: &AppService, bitbucket: &PullRequestReference) {
            svc.create_review_draft(bitbucket).unwrap();
            let draft = svc
                .edit_review_draft(
                    bitbucket,
                    1,
                    ReviewDecision::Comment,
                    Some("The summary.".to_string()),
                    Vec::new(),
                )
                .unwrap();
            let (_, freeze) = svc.freeze_review_draft(bitbucket, draft.revision).unwrap();
            svc.submit_review_confirmation(freeze).unwrap();
        }

        /// A write that lands while a push moves the source commit is
        /// confirmed — its effect remains — and the run pauses at the moved
        /// commits instead of writing on (`pull-request-actions`:
        /// *BitBucket Submission Is Sequential and Durably Partial*).
        #[test]
        fn a_bitbucket_write_racing_a_push_is_confirmed_and_pauses() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, bitbucket) = seeded_bitbucket(dir.path());
            let io = ScriptedIo::github_only();
            svc.set_action_io_for_tests(io.clone());
            io.bitbucket.lock().unwrap().head_after_next_post = Some("head2".to_string());

            submit_bitbucket_reply(&svc, &bitbucket);

            let paused = operation_of(&svc, &bitbucket);
            assert_eq!(paused.phase, OperationPhase::Paused);
            assert_eq!(paused.ledger.len(), 1);
            assert_eq!(
                paused.ledger[0].outcome,
                LedgerOutcome::Confirmed {
                    provider_id: Some("1".to_string())
                }
            );
            assert_eq!(io.bitbucket_bodies().len(), 1, "the summary was not posted");
        }

        /// A write whose answer is lost while a push moves the source commit
        /// cannot be trusted by its marker: it stays uncertain, and the pause
        /// says the write raced the commit change.
        #[test]
        fn a_lost_bitbucket_write_racing_a_push_stays_uncertain() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, bitbucket) = seeded_bitbucket(dir.path());
            let io = ScriptedIo::github_only();
            svc.set_action_io_for_tests(io.clone());
            {
                let mut world = io.bitbucket.lock().unwrap();
                world.lose_next_post = Some(false);
                world.head_after_next_post = Some("head2".to_string());
            }

            submit_bitbucket_reply(&svc, &bitbucket);

            let paused = operation_of(&svc, &bitbucket);
            assert_eq!(paused.phase, OperationPhase::Paused);
            assert_eq!(paused.ledger.len(), 1);
            assert_eq!(paused.ledger[0].outcome, LedgerOutcome::Uncertain);
            assert_eq!(
                paused.last_error.as_deref(),
                Some("the write raced a commit change and its marker cannot be trusted")
            );
        }

        /// A write that lands while the commits after it cannot be read is
        /// confirmed, and the run pauses on the unproven commits.
        #[test]
        fn a_bitbucket_write_with_unprovable_commits_after_it_is_confirmed_and_pauses() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, bitbucket) = seeded_bitbucket(dir.path());
            let io = ScriptedIo::github_only();
            svc.set_action_io_for_tests(io.clone());
            io.bitbucket.lock().unwrap().refuse_reads_after_next_post = true;

            submit_bitbucket_reply(&svc, &bitbucket);

            let paused = operation_of(&svc, &bitbucket);
            assert_eq!(paused.phase, OperationPhase::Paused);
            assert_eq!(paused.ledger.len(), 1);
            assert_eq!(
                paused.ledger[0].outcome,
                LedgerOutcome::Confirmed {
                    provider_id: Some("1".to_string())
                }
            );
            assert_eq!(io.bitbucket_bodies().len(), 1);
        }

        /// The source commit moved before the first write: nothing is
        /// posted, and the step fails as stale rather than waiting for a
        /// Resume onto commits nobody reviewed.
        #[test]
        fn a_bitbucket_write_whose_commits_moved_before_it_fails_unsent() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, bitbucket) = seeded_bitbucket(dir.path());
            let io = ScriptedIo::github_only();
            svc.set_action_io_for_tests(io.clone());
            io.bitbucket.lock().unwrap().head = "head2".to_string();

            submit_bitbucket_reply(&svc, &bitbucket);

            let paused = operation_of(&svc, &bitbucket);
            assert_eq!(paused.phase, OperationPhase::Paused);
            assert_eq!(paused.ledger.len(), 1);
            assert!(
                matches!(paused.ledger[0].outcome, LedgerOutcome::Failed { .. }),
                "{:?}",
                paused.ledger
            );
            assert!(io.bitbucket_bodies().is_empty(), "nothing was posted");
        }

        /// The summary — a BitBucket Comment's last step — lands while a
        /// push moves the commits: every step is confirmed, and the next
        /// state read finishes the operation from its ledger without another
        /// request.
        #[test]
        fn a_state_read_finishes_a_bitbucket_operation_whose_every_step_is_confirmed() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, bitbucket) = seeded_bitbucket(dir.path());
            let io = ScriptedIo::github_only();
            svc.set_action_io_for_tests(io.clone());
            io.bitbucket.lock().unwrap().head_after_next_post = Some("head2".to_string());
            submit_bitbucket_summary(&svc, &bitbucket);
            assert_eq!(operation_of(&svc, &bitbucket).phase, OperationPhase::Paused);

            let before = io.bitbucket_calls().len();
            let state = svc.review_action_state(&bitbucket).unwrap();

            assert_eq!(state.operation.unwrap().phase, OperationPhase::Submitted);
            assert_eq!(io.bitbucket_calls().len(), before, "nothing was sent");
        }

        /// The same journal, finished by Resume instead: the ledger's
        /// confirmed writes need no request, and the receipt names no
        /// review, a BitBucket content-only operation having none.
        #[test]
        fn resume_finishes_a_bitbucket_operation_whose_every_step_is_confirmed() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, bitbucket) = seeded_bitbucket(dir.path());
            let io = ScriptedIo::github_only();
            svc.set_action_io_for_tests(io.clone());
            io.bitbucket.lock().unwrap().head_after_next_post = Some("head2".to_string());
            submit_bitbucket_summary(&svc, &bitbucket);

            let before = io.bitbucket_calls().len();
            assert_eq!(svc.resume_review_operation(&bitbucket), Ok(()));

            let finished = operation_of(&svc, &bitbucket);
            assert_eq!(finished.phase, OperationPhase::Submitted);
            assert_eq!(
                finished.receipt,
                Some(ReviewReceipt {
                    review_id: None,
                    decision: None,
                    remaining_pending_review: None,
                })
            );
            assert_eq!(io.bitbucket_calls().len(), before, "nothing was sent");
        }

        /// A lost write whose reconciliation read was refused stays
        /// uncertain. Once reads are answered again, the next state read
        /// confirms it by its marker without a mutation, and Resume
        /// continues with the summary.
        #[test]
        fn a_later_state_read_confirms_an_uncertain_bitbucket_write() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, bitbucket) = seeded_bitbucket(dir.path());
            let io = ScriptedIo::github_only();
            svc.set_action_io_for_tests(io.clone());
            {
                let mut world = io.bitbucket.lock().unwrap();
                world.lose_next_post = Some(false);
                world.refuse_comment_reads = true;
            }
            submit_bitbucket_reply(&svc, &bitbucket);
            assert_eq!(
                operation_of(&svc, &bitbucket).ledger[0].outcome,
                LedgerOutcome::Uncertain
            );
            io.bitbucket.lock().unwrap().refuse_comment_reads = false;

            svc.review_action_state(&bitbucket).unwrap();

            let reconciled = operation_of(&svc, &bitbucket);
            assert_eq!(reconciled.phase, OperationPhase::Paused);
            assert_eq!(
                reconciled.ledger[0].outcome,
                LedgerOutcome::Confirmed {
                    provider_id: Some("1".to_string())
                }
            );
            assert_eq!(io.bitbucket_bodies().len(), 1, "the read posted nothing");

            assert_eq!(svc.resume_review_operation(&bitbucket), Ok(()));
            assert_eq!(
                operation_of(&svc, &bitbucket).phase,
                OperationPhase::Submitted
            );
            assert_eq!(io.bitbucket_bodies().len(), 2, "only the summary followed");
        }

        /// A BitBucket operation journalled with its approval's answer lost.
        /// No run of this build writes one — every BitBucket row it lists is
        /// the actor's own authorship, which offers no decision — so the
        /// journal is written as such a run would have left it: the reply
        /// and summary confirmed, the approval uncertain, the run paused.
        fn journal_lost_bitbucket_approval(svc: &AppService, bitbucket: &PullRequestReference) {
            svc.create_review_draft(bitbucket).unwrap();
            let draft = svc
                .edit_review_draft(
                    bitbucket,
                    1,
                    ReviewDecision::Comment,
                    Some("The summary.".to_string()),
                    vec![reply_input("First.", "11")],
                )
                .unwrap();
            let (_, freeze) = svc.freeze_review_draft(bitbucket, draft.revision).unwrap();
            svc.accept_review_confirmation(freeze, |_svc, _operation| ())
                .unwrap();
            let id = operation_of(svc, bitbucket).id;
            svc.action_store
                .transact(|documents| {
                    let operation = documents.operations.get_mut(&id).unwrap();
                    operation.frozen_draft.decision = ReviewDecision::Approve;
                    operation.ledger =
                        review_actions::operation_steps(&operation.frozen_draft, false)
                            .into_iter()
                            .enumerate()
                            .map(|(at, step)| review_actions::LedgerEntry {
                                outcome: if step == LedgerStep::Decision {
                                    LedgerOutcome::Uncertain
                                } else {
                                    LedgerOutcome::Confirmed {
                                        provider_id: Some((at + 1).to_string()),
                                    }
                                },
                                step,
                            })
                            .collect();
                    operation.phase = OperationPhase::Paused;
                    ((), true)
                })
                .unwrap();
        }

        /// A lost approval the actor's participant entry shows is confirmed
        /// by the state read's reconciliation, which finishes the operation
        /// exactly once and sends no mutation.
        #[test]
        fn a_state_read_confirms_a_lost_bitbucket_decision_the_participant_shows() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, bitbucket) = seeded_bitbucket(dir.path());
            let io = ScriptedIo::github_only();
            svc.set_action_io_for_tests(io.clone());
            journal_lost_bitbucket_approval(&svc, &bitbucket);
            io.bitbucket.lock().unwrap().participant = Some("approved");

            svc.review_action_state(&bitbucket).unwrap();

            let finished = operation_of(&svc, &bitbucket);
            assert_eq!(finished.phase, OperationPhase::Submitted);
            assert_eq!(
                finished
                    .receipt
                    .as_ref()
                    .and_then(|receipt| receipt.decision),
                Some(ReviewDecision::Approve)
            );
            assert_eq!(svc.take_scheduled_refreshes(), vec![bitbucket.clone()]);
            assert!(
                io.bitbucket_calls()
                    .iter()
                    .all(|call| call.starts_with("GET ")),
                "{:?}",
                io.bitbucket_calls()
            );
        }

        /// A participant entry showing the other decision does not confirm a
        /// lost approval: it stays uncertain and the operation paused.
        #[test]
        fn a_participant_showing_another_decision_does_not_confirm_a_lost_one() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, bitbucket) = seeded_bitbucket(dir.path());
            let io = ScriptedIo::github_only();
            svc.set_action_io_for_tests(io.clone());
            journal_lost_bitbucket_approval(&svc, &bitbucket);
            io.bitbucket.lock().unwrap().participant = Some("changes_requested");

            svc.review_action_state(&bitbucket).unwrap();

            let paused = operation_of(&svc, &bitbucket);
            assert_eq!(paused.phase, OperationPhase::Paused);
            assert_eq!(
                outcome_of(&paused, &LedgerStep::Decision),
                Some(LedgerOutcome::Uncertain)
            );
            assert_eq!(paused.receipt, None);
        }

        /// A participant entry carrying no decision proves a lost approval
        /// absent: its attempting entry is removed, for an explicit Resume.
        #[test]
        fn a_participant_without_a_decision_proves_a_lost_one_absent() {
            let dir = tempfile::tempdir().unwrap();
            let (svc, bitbucket) = seeded_bitbucket(dir.path());
            let io = ScriptedIo::github_only();
            svc.set_action_io_for_tests(io.clone());
            journal_lost_bitbucket_approval(&svc, &bitbucket);

            svc.review_action_state(&bitbucket).unwrap();

            let paused = operation_of(&svc, &bitbucket);
            assert_eq!(paused.phase, OperationPhase::Paused);
            assert_eq!(outcome_of(&paused, &LedgerStep::Decision), None);
            assert_eq!(
                paused.last_error.as_deref(),
                Some("the decision was proven absent; Resume may attempt it again")
            );
        }

        /// Immediate pull-request actions (`pull-request-actions`:
        /// *Immediate Pull-Request Actions*): one cleared request each, its
        /// answer read once, the cached detail dropped only on success.
        mod immediate_actions {
            use super::*;
            use crate::pull_request_actions::{
                MergeMethod, PullRequestAction, PullRequestActionRefusal,
            };

            /// A few requests' worth of provider: it records what was sent,
            /// by method, and answers the replies it was given in order.
            #[derive(Default)]
            struct OneReply {
                sent: Mutex<Vec<(String, String, String)>>,
                replies: Mutex<std::collections::VecDeque<ActionReply>>,
            }

            impl OneReply {
                fn answering(status: u16, body: Value) -> Arc<Self> {
                    Self::answering_all(vec![(status, body)])
                }

                fn answering_all(replies: Vec<(u16, Value)>) -> Arc<Self> {
                    let io = Arc::new(Self::default());
                    io.replies
                        .lock()
                        .unwrap()
                        .extend(replies.into_iter().map(|(status, body)| ActionReply {
                            status,
                            retry_after: None,
                            remaining: None,
                            reset: None,
                            body: ActionBody::Complete(body.to_string().into_bytes()),
                        }));
                    io
                }

                fn silent() -> Arc<Self> {
                    Arc::new(Self::default())
                }

                fn sent(&self) -> Vec<(String, String, String)> {
                    self.sent.lock().unwrap().clone()
                }

                fn record(&self, method: &str, url: &str, body: &str) -> Option<ActionReply> {
                    self.sent.lock().unwrap().push((
                        method.to_string(),
                        url.to_string(),
                        body.to_string(),
                    ));
                    self.replies.lock().unwrap().pop_front()
                }
            }

            impl ActionIo for OneReply {
                fn now(&self) -> u64 {
                    1_000
                }
                fn github_post(&self, _token: &str, body: String) -> Option<ActionReply> {
                    self.record("POST", "graphql", &body)
                }
                fn bitbucket_get(&self, _u: &str, _t: &str, url: &str) -> Option<ActionReply> {
                    self.record("GET", url, "")
                }
                fn bitbucket_post(
                    &self,
                    _u: &str,
                    _t: &str,
                    url: &str,
                    json: String,
                ) -> Option<ActionReply> {
                    self.record("POST", url, &json)
                }
                fn bitbucket_delete(&self, _u: &str, _t: &str, url: &str) -> Option<ActionReply> {
                    self.record("DELETE", url, "")
                }
                fn bitbucket_put(
                    &self,
                    _u: &str,
                    _t: &str,
                    url: &str,
                    json: String,
                ) -> Option<ActionReply> {
                    self.record("PUT", url, &json)
                }
            }

            fn resolve(thread: &str) -> PullRequestAction {
                PullRequestAction::ResolveThread {
                    thread_id: thread.to_string(),
                }
            }

            fn variables(body: &str) -> Value {
                serde_json::from_str::<Value>(body).unwrap()["variables"].clone()
            }

            fn cached(svc: &AppService, reference: &PullRequestReference) -> bool {
                svc.pull_request_details
                    .cached(&reference.key(), false)
                    .is_some()
            }

            const BB: &str = "https://api.bitbucket.org/2.0/repositories/acme/api/pullrequests/7";

            #[test]
            fn resolving_a_github_thread_sends_one_request_and_drops_the_detail() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", false)], false);
                let io = OneReply::answering(
                    200,
                    json!({ "data": { "resolveReviewThread": { "thread": { "id": "PRRT_1", "isResolved": true } } } }),
                );
                svc.set_action_io_for_tests(io.clone());

                svc.act_on_pull_request(&reference(), &resolve("PRRT_1"))
                    .unwrap();

                let sent = io.sent();
                assert_eq!(sent.len(), 1, "{sent:?}");
                assert_eq!(variables(&sent[0].2)["input"]["threadId"], "PRRT_1");
                assert!(!cached(&svc, &reference()), "the detail is read again");
            }

            #[test]
            fn reopening_a_github_thread_sends_the_unresolve_document() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
                let io = OneReply::answering(
                    200,
                    json!({ "data": { "unresolveReviewThread": { "thread": {} } } }),
                );
                svc.set_action_io_for_tests(io.clone());

                svc.act_on_pull_request(
                    &reference(),
                    &PullRequestAction::UnresolveThread {
                        thread_id: "PRRT_1".to_string(),
                    },
                )
                .unwrap();

                let sent = io.sent();
                assert!(sent[0].2.contains("SpecForgeUnresolveThread"), "{sent:?}");
            }

            #[test]
            fn an_unknown_thread_sends_nothing() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
                let io = OneReply::silent();
                svc.set_action_io_for_tests(io.clone());

                assert_eq!(
                    svc.act_on_pull_request(&reference(), &resolve("PRRT_9")),
                    Err(PullRequestActionRefusal::UnknownThread)
                );
                assert!(io.sent().is_empty());
                assert!(cached(&svc, &reference()));
            }

            #[test]
            fn a_github_merge_names_the_trusted_node_and_the_head_read() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = seeded(dir.path(), Vec::new(), Vec::new(), false);
                let head = svc
                    .pull_request_details
                    .cached(&reference().key(), false)
                    .unwrap()
                    .head_commit;
                let io = OneReply::answering(
                    200,
                    json!({ "data": { "mergePullRequest": { "pullRequest": { "state": "MERGED" } } } }),
                );
                svc.set_action_io_for_tests(io.clone());

                svc.act_on_pull_request(
                    &reference(),
                    &PullRequestAction::Merge {
                        method: MergeMethod::Squash,
                    },
                )
                .unwrap();

                let input = variables(&io.sent()[0].2)["input"].clone();
                assert_eq!(input["pullRequestId"], "PR_node7");
                assert_eq!(input["mergeMethod"], "SQUASH");
                assert_eq!(input["expectedHeadOid"], head.as_str());
                assert!(!head.is_empty());
            }

            #[test]
            fn an_authored_pull_request_can_be_closed() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = seeded(dir.path(), Vec::new(), Vec::new(), true);
                let io = OneReply::answering(
                    200,
                    json!({ "data": { "closePullRequest": { "pullRequest": {} } } }),
                );
                svc.set_action_io_for_tests(io.clone());

                svc.act_on_pull_request(&reference(), &PullRequestAction::Close)
                    .unwrap();
                assert_eq!(io.sent().len(), 1);
            }

            #[test]
            fn a_github_refusal_keeps_the_detail_and_names_the_reason() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = seeded(dir.path(), Vec::new(), Vec::new(), false);
                let io = OneReply::answering(
                    200,
                    json!({ "errors": [{ "type": "UNPROCESSABLE", "message": "Head branch was modified" }] }),
                );
                svc.set_action_io_for_tests(io.clone());

                assert_eq!(
                    svc.act_on_pull_request(
                        &reference(),
                        &PullRequestAction::Merge {
                            method: MergeMethod::Merge
                        }
                    ),
                    Err(PullRequestActionRefusal::Provider {
                        message: "Head branch was modified".to_string()
                    })
                );
                assert!(cached(&svc, &reference()));
            }

            #[test]
            fn no_answer_is_uncertain_and_keeps_the_detail() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
                let io = OneReply::silent();
                svc.set_action_io_for_tests(io.clone());

                assert_eq!(
                    svc.act_on_pull_request(&reference(), &resolve("PRRT_1")),
                    Err(PullRequestActionRefusal::Uncertain)
                );
                assert_eq!(io.sent().len(), 1, "sent once, never repeated");
                assert!(cached(&svc, &reference()));
            }

            #[test]
            fn a_disabled_provider_is_refused_before_anything_is_sent() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
                let io = OneReply::silent();
                svc.set_action_io_for_tests(io.clone());
                svc.set_github_enabled(false).unwrap();

                assert_eq!(
                    svc.act_on_pull_request(&reference(), &resolve("PRRT_1")),
                    Err(PullRequestActionRefusal::Blocked {
                        reason: BlockedReason::NotListed
                    })
                );
                assert!(io.sent().is_empty());
            }

            #[test]
            fn bitbucket_resolves_and_reopens_a_thread_on_its_root_comment() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, bitbucket) = seeded_bitbucket(dir.path());
                let io = OneReply::answering(200, json!({ "type": "comment_resolution" }));
                svc.set_action_io_for_tests(io.clone());
                svc.act_on_pull_request(&bitbucket, &resolve("11")).unwrap();
                assert_eq!(
                    io.sent(),
                    [(
                        "POST".to_string(),
                        format!("{BB}/comments/11/resolve"),
                        "{}".to_string()
                    )]
                );
                assert!(!cached(&svc, &bitbucket));

                let again = tempfile::tempdir().unwrap();
                let (svc, bitbucket) = seeded_bitbucket(again.path());
                let io = OneReply::answering(204, json!(null));
                svc.set_action_io_for_tests(io.clone());
                svc.act_on_pull_request(
                    &bitbucket,
                    &PullRequestAction::UnresolveThread {
                        thread_id: "12".to_string(),
                    },
                )
                .unwrap();
                assert_eq!(
                    io.sent(),
                    [(
                        "DELETE".to_string(),
                        format!("{BB}/comments/12/resolve"),
                        String::new()
                    )]
                );
            }

            #[test]
            fn bitbucket_declines_and_merges_on_the_pull_request() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, bitbucket) = seeded_bitbucket(dir.path());
                let io = OneReply::answering(200, json!({ "state": "DECLINED" }));
                svc.set_action_io_for_tests(io.clone());
                svc.act_on_pull_request(&bitbucket, &PullRequestAction::Close)
                    .unwrap();
                assert_eq!(io.sent()[0].1, format!("{BB}/decline"));

                let again = tempfile::tempdir().unwrap();
                let (svc, bitbucket) = seeded_bitbucket(again.path());
                let io = OneReply::answering_all(vec![
                    (200, commits("head", "base")),
                    (200, json!({ "state": "MERGED" })),
                ]);
                svc.set_action_io_for_tests(io.clone());
                svc.act_on_pull_request(
                    &bitbucket,
                    &PullRequestAction::Merge {
                        method: MergeMethod::Rebase,
                    },
                )
                .unwrap();
                let sent = io.sent();
                assert_eq!(sent[0].0, "GET", "the live commits are read first");
                assert_eq!(sent[0].1, BB);
                let (method, url, body) = sent[1].clone();
                assert_eq!(method, "POST");
                assert_eq!(url, format!("{BB}/merge"));
                assert_eq!(
                    serde_json::from_str::<Value>(&body).unwrap()["merge_strategy"],
                    "fast_forward"
                );
            }

            // ---- conversation comments (*Conversation Comment Actions*) ----

            /// One conversation entry: a review summary when `review`, with
            /// the permission flags and BitBucket author ids given.
            fn entry(
                id: &str,
                review: bool,
                can_edit: bool,
                can_delete: bool,
                author_ids: &[&str],
            ) -> crate::pull_request_detail::ConversationEntry {
                crate::pull_request_detail::ConversationEntry {
                    review: review.then_some(crate::pull_request_detail::ReviewState::Commented),
                    comment: crate::pull_request_detail::PullRequestComment {
                        id: id.to_string(),
                        author: Some("ada".to_string()),
                        body: "First pass.".to_string(),
                        posted_at_unix: 1_000,
                        url: None,
                        minimized_reason: None,
                        deleted: false,
                        viewer_can_edit: can_edit,
                        viewer_can_delete: can_delete,
                        author_ids: author_ids.iter().map(|id| id.to_string()).collect(),
                    },
                    resolved: None,
                }
            }

            /// Replaces the cached detail of `reference` with one holding
            /// `conversation`, under the provider's current credential.
            fn converse(
                svc: &AppService,
                reference: &PullRequestReference,
                conversation: Vec<crate::pull_request_detail::ConversationEntry>,
            ) {
                let fingerprint = match reference.provider {
                    PullRequestProvider::Github => crate::github::resolve_credential(
                        |name| std::env::var(name).ok(),
                        || svc.settings.github_stored_credential(),
                    )
                    .unwrap()
                    .context()
                    .fingerprint(),
                    PullRequestProvider::Bitbucket => crate::bitbucket::resolve_credential(
                        |name| std::env::var(name).ok(),
                        || svc.settings.bitbucket_stored_credential(),
                    )
                    .unwrap()
                    .context()
                    .fingerprint(),
                };
                let generation = svc.pull_request_details.generation(reference.provider);
                let mut read = read_detail(
                    &reference.key(),
                    generation,
                    fingerprint,
                    Vec::new(),
                    Vec::new(),
                );
                read.detail.conversation = conversation;
                svc.pull_request_details.invalidate(&reference.key());
                assert!(svc.pull_request_details.store(read, || true));
            }

            fn add(body: &str, reply_to: Option<&str>) -> PullRequestAction {
                PullRequestAction::AddComment {
                    body: body.to_string(),
                    reply_to: reply_to.map(str::to_string),
                }
            }

            fn edit(id: &str) -> PullRequestAction {
                PullRequestAction::EditComment {
                    comment_id: id.to_string(),
                    body: "Second pass.".to_string(),
                }
            }

            fn delete(id: &str) -> PullRequestAction {
                PullRequestAction::DeleteComment {
                    comment_id: id.to_string(),
                }
            }

            fn query(body: &str) -> String {
                serde_json::from_str::<Value>(body).unwrap()["query"]
                    .as_str()
                    .unwrap()
                    .to_string()
            }

            #[test]
            fn github_adds_a_conversation_comment_on_the_trusted_node() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = seeded(dir.path(), Vec::new(), Vec::new(), false);
                let io = OneReply::answering(
                    200,
                    json!({ "data": { "addComment": { "commentEdge": { "node": { "id": "IC_1" } } } } }),
                );
                svc.set_action_io_for_tests(io.clone());

                svc.act_on_pull_request(&reference(), &add("Looks good.", None))
                    .unwrap();

                let sent = io.sent();
                assert_eq!(sent.len(), 1, "{sent:?}");
                assert_eq!(
                    query(&sent[0].2),
                    crate::pull_request_actions::ADD_COMMENT_MUTATION
                );
                let input = &variables(&sent[0].2)["input"];
                assert_eq!(input["subjectId"], "PR_node7");
                assert_eq!(input["body"], "Looks good.");
                assert!(!cached(&svc, &reference()), "the detail is read again");
            }

            #[test]
            fn github_edits_by_what_the_cached_entry_is() {
                use crate::pull_request_actions::{
                    UPDATE_COMMENT_MUTATION, UPDATE_REVIEW_MUTATION,
                };
                for (id, review, document, id_field) in [
                    ("IC_1", false, UPDATE_COMMENT_MUTATION, "id"),
                    ("PRR_1", true, UPDATE_REVIEW_MUTATION, "pullRequestReviewId"),
                ] {
                    let dir = tempfile::tempdir().unwrap();
                    let (svc, _) = seeded(dir.path(), Vec::new(), Vec::new(), false);
                    converse(
                        &svc,
                        &reference(),
                        vec![entry(id, review, true, false, &[])],
                    );
                    let field = if review {
                        "updatePullRequestReview"
                    } else {
                        "updateIssueComment"
                    };
                    let io = OneReply::answering(200, json!({ "data": { field: { "id": id } } }));
                    svc.set_action_io_for_tests(io.clone());

                    svc.act_on_pull_request(&reference(), &edit(id)).unwrap();

                    let sent = io.sent();
                    assert_eq!(query(&sent[0].2), document);
                    let input = &variables(&sent[0].2)["input"];
                    assert_eq!(input[id_field], id);
                    assert_eq!(input["body"], "Second pass.");
                }
            }

            #[test]
            fn github_deletes_a_comment_it_allows() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = seeded(dir.path(), Vec::new(), Vec::new(), false);
                converse(
                    &svc,
                    &reference(),
                    vec![entry("IC_1", false, true, true, &[])],
                );
                let io = OneReply::answering(
                    200,
                    json!({ "data": { "deleteIssueComment": { "clientMutationId": null } } }),
                );
                svc.set_action_io_for_tests(io.clone());

                svc.act_on_pull_request(&reference(), &delete("IC_1"))
                    .unwrap();

                let sent = io.sent();
                assert_eq!(
                    query(&sent[0].2),
                    crate::pull_request_actions::DELETE_COMMENT_MUTATION
                );
                assert_eq!(variables(&sent[0].2)["input"]["id"], "IC_1");
            }

            #[test]
            fn github_refuses_what_it_does_not_allow_before_sending() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = seeded(dir.path(), Vec::new(), Vec::new(), false);
                converse(
                    &svc,
                    &reference(),
                    vec![
                        entry("IC_2", false, false, false, &[]),
                        entry("PRR_1", true, true, false, &[]),
                    ],
                );
                let io = OneReply::silent();
                svc.set_action_io_for_tests(io.clone());

                for (action, refusal) in [
                    (edit("IC_2"), PullRequestActionRefusal::NotPermitted),
                    (delete("IC_2"), PullRequestActionRefusal::NotPermitted),
                    (delete("PRR_1"), PullRequestActionRefusal::NotPermitted),
                    (edit("IC_9"), PullRequestActionRefusal::UnknownComment),
                    (
                        add("Agreed.", Some("IC_2")),
                        PullRequestActionRefusal::Unsupported {
                            reason: "GitHub's conversation has no threaded replies".to_string(),
                        },
                    ),
                ] {
                    assert_eq!(
                        svc.act_on_pull_request(&reference(), &action),
                        Err(refusal),
                        "{action:?}"
                    );
                }
                assert!(io.sent().is_empty());
                assert!(cached(&svc, &reference()), "a refusal keeps the detail");
            }

            #[test]
            fn an_invalid_body_is_refused_before_the_gate() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = seeded(dir.path(), Vec::new(), Vec::new(), false);
                let io = OneReply::silent();
                svc.set_action_io_for_tests(io.clone());
                svc.set_github_enabled(false).unwrap();

                assert_eq!(
                    svc.act_on_pull_request(&reference(), &add(" \n\t", None)),
                    Err(PullRequestActionRefusal::InvalidBody {
                        reason: "a comment cannot be empty".to_string()
                    })
                );
                assert!(io.sent().is_empty());
            }

            #[test]
            fn bitbucket_changes_only_the_actors_own_comments() {
                let own = || entry("41", false, false, false, &["bb-uuid-1"]);
                let other = entry("42", false, false, false, &["bb-uuid-2"]);

                let dir = tempfile::tempdir().unwrap();
                let (svc, bitbucket) = seeded_bitbucket(dir.path());
                converse(&svc, &bitbucket, vec![own(), other.clone()]);
                let io = OneReply::answering(200, json!({ "id": 41 }));
                svc.set_action_io_for_tests(io.clone());
                svc.act_on_pull_request(&bitbucket, &edit("41")).unwrap();
                let (method, url, body) = io.sent()[0].clone();
                assert_eq!((method.as_str(), url), ("PUT", format!("{BB}/comments/41")));
                assert_eq!(
                    serde_json::from_str::<Value>(&body).unwrap(),
                    json!({ "content": { "raw": "Second pass." } })
                );

                let again = tempfile::tempdir().unwrap();
                let (svc, bitbucket) = seeded_bitbucket(again.path());
                converse(&svc, &bitbucket, vec![own(), other]);
                let io = OneReply::answering(204, json!(null));
                svc.set_action_io_for_tests(io.clone());
                for action in [edit("42"), delete("42")] {
                    assert_eq!(
                        svc.act_on_pull_request(&bitbucket, &action),
                        Err(PullRequestActionRefusal::NotPermitted)
                    );
                }
                assert!(io.sent().is_empty());
                svc.act_on_pull_request(&bitbucket, &delete("41")).unwrap();
                assert_eq!(
                    io.sent(),
                    [(
                        "DELETE".to_string(),
                        format!("{BB}/comments/41"),
                        String::new()
                    )]
                );
            }

            #[test]
            fn bitbucket_threads_a_reply_under_a_conversation_comment() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, bitbucket) = seeded_bitbucket(dir.path());
                converse(
                    &svc,
                    &bitbucket,
                    vec![entry("41", false, false, false, &["bb-uuid-2"])],
                );
                let io = OneReply::answering(201, json!({ "id": 43 }));
                svc.set_action_io_for_tests(io.clone());

                // A review thread's root is not a conversation comment.
                assert_eq!(
                    svc.act_on_pull_request(&bitbucket, &add("Agreed.", Some("11"))),
                    Err(PullRequestActionRefusal::UnknownComment)
                );
                svc.act_on_pull_request(&bitbucket, &add("Agreed.", Some("41")))
                    .unwrap();
                let (method, url, body) = io.sent()[0].clone();
                assert_eq!((method.as_str(), url), ("POST", format!("{BB}/comments")));
                assert_eq!(
                    serde_json::from_str::<Value>(&body).unwrap(),
                    json!({ "content": { "raw": "Agreed." }, "parent": { "id": 41 } })
                );
            }

            /// `pull-request-actions`: *BitBucket General Comments Resolve* —
            /// a top-level conversation comment resolves and reopens on its
            /// own number; a reply, which carries no resolution, is no
            /// thread and sends nothing.
            #[test]
            fn bitbucket_resolves_a_top_level_conversation_comment_only() {
                let resolvable = |id: &str, resolved: Option<bool>| {
                    crate::pull_request_detail::ConversationEntry {
                        resolved,
                        ..entry(id, false, false, false, &[])
                    }
                };
                let dir = tempfile::tempdir().unwrap();
                let (svc, bitbucket) = seeded_bitbucket(dir.path());
                converse(
                    &svc,
                    &bitbucket,
                    vec![resolvable("41", Some(false)), resolvable("42", None)],
                );
                let io = OneReply::answering(200, json!({ "type": "comment_resolution" }));
                svc.set_action_io_for_tests(io.clone());
                assert_eq!(
                    svc.act_on_pull_request(&bitbucket, &resolve("42")),
                    Err(PullRequestActionRefusal::UnknownThread)
                );
                assert!(io.sent().is_empty());
                svc.act_on_pull_request(&bitbucket, &resolve("41")).unwrap();
                assert_eq!(
                    io.sent(),
                    [(
                        "POST".to_string(),
                        format!("{BB}/comments/41/resolve"),
                        "{}".to_string()
                    )]
                );

                let again = tempfile::tempdir().unwrap();
                let (svc, bitbucket) = seeded_bitbucket(again.path());
                converse(&svc, &bitbucket, vec![resolvable("41", Some(true))]);
                let io = OneReply::answering(204, json!(null));
                svc.set_action_io_for_tests(io.clone());
                svc.act_on_pull_request(
                    &bitbucket,
                    &PullRequestAction::UnresolveThread {
                        thread_id: "41".to_string(),
                    },
                )
                .unwrap();
                assert_eq!(
                    io.sent(),
                    [(
                        "DELETE".to_string(),
                        format!("{BB}/comments/41/resolve"),
                        String::new()
                    )]
                );
            }

            #[tokio::test]
            async fn a_bitbucket_detail_names_the_readers_own_comments() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, bitbucket) = seeded_bitbucket(dir.path());
                let mut deleted = entry("43", false, false, false, &["bb-uuid-1"]);
                deleted.comment.deleted = true;
                converse(
                    &svc,
                    &bitbucket,
                    vec![
                        entry("41", false, false, false, &["bb-uuid-1"]),
                        entry("42", false, false, false, &["bb-uuid-2"]),
                        deleted,
                    ],
                );

                let PullRequestDetailOutcome::Detail { detail } =
                    svc.pull_request_detail(bitbucket, false, true).await
                else {
                    panic!("the cached detail");
                };
                let flags: Vec<(bool, bool)> = detail
                    .conversation
                    .iter()
                    .map(|entry| {
                        (
                            entry.comment.viewer_can_edit,
                            entry.comment.viewer_can_delete,
                        )
                    })
                    .collect();
                assert_eq!(flags, [(true, true), (false, false), (false, false)]);
            }

            fn commits(head: &str, base: &str) -> Value {
                json!({
                    "source": { "commit": { "hash": head } },
                    "destination": { "commit": { "hash": base } },
                })
            }

            /// BitBucket's merge takes no expected head: a push after the
            /// last read is caught by the commit read, and nothing merges.
            #[test]
            fn a_bitbucket_merge_after_a_push_is_refused_before_merging() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, bitbucket) = seeded_bitbucket(dir.path());
                let io = OneReply::answering_all(vec![(200, commits("pushed", "base"))]);
                svc.set_action_io_for_tests(io.clone());
                assert_eq!(
                    svc.act_on_pull_request(
                        &bitbucket,
                        &PullRequestAction::Merge {
                            method: MergeMethod::Merge
                        }
                    ),
                    Err(PullRequestActionRefusal::Blocked {
                        reason: BlockedReason::StaleCommits
                    })
                );
                let sent = io.sent();
                assert_eq!(sent.len(), 1, "{sent:?}");
                assert_eq!(sent[0].0, "GET");
                assert!(cached(&svc, &bitbucket));
            }

            #[test]
            fn bitbucket_cannot_reopen_and_asks_nothing() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, bitbucket) = seeded_bitbucket(dir.path());
                let io = OneReply::silent();
                svc.set_action_io_for_tests(io.clone());
                // Unsupported outranks the gate: disabled, it still says why.
                svc.set_bitbucket_enabled(false).unwrap();
                assert!(matches!(
                    svc.act_on_pull_request(&bitbucket, &PullRequestAction::Reopen),
                    Err(PullRequestActionRefusal::Unsupported { .. })
                ));
                assert!(io.sent().is_empty());
            }
        }
    }
}
