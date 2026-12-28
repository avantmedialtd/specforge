//! The headless application service shared by both frontends.
//!
//! `AppService` owns the stateful handles (registry, settings, presentation,
//! activity log, watcher) and exposes the read surface both the Tauri shell and
//! the terminal frontend render. The orchestration that previously lived behind
//! `#[tauri::command]` in the shell — most importantly the ~270-line dashboard
//! assembly — lives here as plain methods, so it is callable in-process by
//! either frontend and reachable from `cargo test`.

use std::collections::BTreeSet;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex};

use openspec_core::{
    build_backfill, change_lifecycle_checked, commit_activity_with_authors, commit_base,
    commit_file_blobs, commit_file_diff, commit_file_list, commit_file_text, commit_log,
    commit_log_authored_checked, commit_patch, compute_dashboard, compute_garden, compute_progress,
    day_axis, detect_candidate_identities, eager_by_lines, event_is_me, first_identity,
    git_common_dir, group_archived_rows, group_workspace_file_rows, identity_probe_paths, is_me,
    is_object_id, layout_commit_graph, list_archived_summaries, local_today, mark_divergent_rows,
    markdown_files, parse_artifact_status, parse_proposal_title, register_unlocked, sort_plots,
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
use crate::gitattributes::GitAttributes;
use crate::github::{GithubLimits, GithubPullRequestsHandle, GithubPullRequestsState};
use crate::proxy::ProxyConfigView;
use crate::pull_request_cache::{
    AttributesFetch, CommitsAnswer, FileAnswer, FileChanged, GeneratedStep, PullRequestDetails,
    TextAnswer,
};
use crate::pull_request_content_images::{
    read_content_image, ContentImageFailure, ContentImageIo, ContentImageLimits,
    LiveContentImageIo, PullRequestContentImageOutcome,
};
use crate::pull_request_detail::{
    listed_row, openable_link, CachedFile, FileLines, FileTextOutcome, ImageSide, ImageVersions,
    PullRequestCommitsOutcome, PullRequestDetail, PullRequestDetailOutcome, PullRequestFileOutcome,
    PullRequestFileTextOutcome, PullRequestImageOutcome, PullRequestKey, PullRequestReference,
    ReadEnd,
};
use crate::pull_request_read::{
    commits_failure, file_failure, image_failure, now_unix, provider_enabled, read_pull_request,
    read_pull_request_attributes, read_pull_request_commits, read_pull_request_file,
    read_pull_request_image, read_pull_request_text, text_failure, text_refused, DetailIo, LiveIo,
    ReadContext,
};
use crate::pull_request_seen::{PullRequestSeenStore, PullRequestSeenUpdate, SeenPair};
use crate::quota::{ClaudeQuotaState, QuotaHandle};
use crate::review_actions;
use crate::review_groups::{self, FileGroupsOutcome, ReviewFileGroup};
use crate::review_progress::{self, Lists, ReviewProgress, ReviewProgressStore, ReviewWrite};
use crate::review_skip::{ReviewSkipPatterns, SkipPatternsOutcome, SkipRule};
use crate::settings::{
    Appearance, FileFilter, PrContentLoading, PrContentPreference, SettingsLoad, SettingsStore,
};
use openspec_core::config_file::preserve_corrupt_config;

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
/// Size cap for a workspace file browser read, including images.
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
/// is what catches a symlink escape. File eligibility is checked separately.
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
    Ok(resolved)
}

fn is_markdown(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("md"))
}

/// Preview contents only; no filesystem URLs or opaque binary data.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum WorkspacePreview {
    Markdown { body: String },
    Text { body: String },
    Image { image: ImageSide },
    Unsupported { reason: String },
}

impl WorkspacePreview {
    // Metadata can go stale between the size check and the read.
    fn read(path: &Path, reader: impl Read) -> Result<Self, String> {
        let mut bytes = Vec::new();
        reader
            .take(MAX_WORKSPACE_FILE_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        if bytes.len() as u64 > MAX_WORKSPACE_FILE_BYTES {
            return Err("file is too large to preview".into());
        }
        Ok(Self::from_bytes(path, bytes))
    }

    fn from_bytes(path: &Path, bytes: Vec<u8>) -> Self {
        match ImageSide::of(&bytes) {
            image @ ImageSide::Image { .. } => return Self::Image { image },
            ImageSide::Refused {
                reason: openspec_core::ImageRefusal::TooManyPixels,
            } => {
                return Self::Unsupported {
                    reason: "This image exceeds the 40 megapixel limit.".into(),
                };
            }
            _ => {}
        }
        match String::from_utf8(bytes) {
            Ok(body) if !body.contains('\0') => {
                if is_markdown(path) {
                    Self::Markdown { body }
                } else {
                    Self::Text { body }
                }
            }
            _ => Self::Unsupported {
                reason: "This file is binary or isn't UTF-8 text.".into(),
            },
        }
    }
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

/// One GitHub request's clearance, answering the token of the exact
/// resolution it authorised.
struct GithubRequestAuthority<'a> {
    service: &'a AppService,
    reference: PullRequestReference,
    stamp: review_actions::ActionAuthorisationStamp,
}

impl crate::review_action_io::GithubAuthority for GithubRequestAuthority<'_> {
    fn clear_to_send(&self) -> Result<String, review_actions::BlockedReason> {
        let (resolved, state) = self.service.review_resolution(&self.reference);
        review_actions::authorise_request(&state, &self.stamp)?;
        match resolved {
            Some(ReviewCredential::Github(credential)) => Ok(credential.token().to_string()),
            // coverage:off — unreachable by construction, kept as a refusal
            // rather than a panic: `authorise_request` grants only over a
            // resolved credential, and a GitHub reference resolves no other
            // provider's. The gate's refusals are tested in `review_actions`.
            _ => Err(review_actions::BlockedReason::LegacyCredential),
            // coverage:on
        }
    }
}

/// One BitBucket request's clearance, answering the username and API
/// token of the exact resolution it authorised.
struct BitbucketRequestAuthority<'a> {
    service: &'a AppService,
    reference: PullRequestReference,
    stamp: review_actions::ActionAuthorisationStamp,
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
            // coverage:off — unreachable by construction, kept as a refusal
            // rather than a panic: `authorise_request` grants only over a
            // resolved credential, and a BitBucket reference resolves no
            // other provider's. The gate's refusals are tested in
            // `review_actions`.
            _ => Err(review_actions::BlockedReason::LegacyCredential),
            // coverage:on
        }
    }
}

// --------------------------------------------------- the runner's vocabulary
//
// The small provider-neutral readings the runner below shares: what one
// whole pending-state pass proved about the operation's own review, what
// one bounded marker hunt proved, and how a cleanup ended. None of them
// is persisted; each is rebuilt from a fresh read.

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
    /// `pull-request-seen.json`, the update badges' baselines. See
    /// `pull_request_seen.rs`.
    pub(crate) seen_store: Arc<PullRequestSeenStore>,
    /// The service's own broadcast of [`ServiceNotice`]s: state no
    /// `CacheEvent` describes, which every window and every served tab of this
    /// service must hear whichever transport changed it. See
    /// [`Self::subscribe_notices`].
    notices: broadcast::Sender<ServiceNotice>,
    /// The review-action invalidation broadcast: a separate channel, not a
    /// [`ServiceNotice`], that the desktop's review windows and every served
    /// tab hear. Each invalidation carries the canonical reference and
    /// nothing else. See [`Self::subscribe_action_notices`].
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

/// Loads `workspaces.json` for [`AppService::bootstrap`]. A file that cannot
/// be read or does not parse is moved aside and the registry starts empty.
fn load_registry(workspaces_path: PathBuf) -> WorkspaceRegistry {
    match WorkspaceRegistry::load(workspaces_path.clone()) {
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
    }
}

impl AppService {
    /// The runner's transport: the real one, unless this process is a test
    /// that scripted another. Cloned per run, never held across one.
    fn review_action_io(&self) -> Arc<dyn crate::review_action_io::ActionIo> {
        #[cfg(test)]
        if let Some(io) = self.action_io.lock().unwrap().as_ref() {
            return Arc::clone(io);
        }
        // coverage:off — the real transport, whose every method is the one
        // real HTTPS request. A test reaching this line would have a run send
        // to the provider; every run's decisions are tested over the scripted
        // transport `set_action_io_for_tests` injects.
        Arc::new(crate::review_action_io::LiveActionIo)
        // coverage:on
    }

    /// Injects the scripted transport for this service's operation runs.
    #[cfg(test)]
    pub(crate) fn set_action_io_for_tests(&self, io: Arc<dyn crate::review_action_io::ActionIo>) {
        *self.action_io.lock().unwrap() = Some(io);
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
        // And the update badges' baselines: what the reader has seen of each
        // pull request.
        let pull_request_seen_path = config_dir.join("pull-request-seen.json");

        let registry = load_registry(workspaces_path);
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
            seen_store: Arc::new(PullRequestSeenStore::open(pull_request_seen_path)),
            notices: broadcast::channel(NOTICE_CHANNEL_CAPACITY).0,
            action_notices: broadcast::channel(ACTION_NOTICE_CHANNEL_CAPACITY).0,
            lifecycle_cache: LifecycleCache::new(),
            commit_activity_cache: CommitActivityCache::new(),
            garden_cache: GardenCache::new(),
            #[cfg(test)]
            action_io: Arc::new(Mutex::new(None)),
        };

        svc.github.sync_hidden(&svc.settings);
        svc.bitbucket.sync_hidden(&svc.settings);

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
    /// the canonical reference, enough for a re-read and nothing more.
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
    /// an action took effect at the provider: every subscribed window or
    /// served tab showing that pull request reads it again. With nobody
    /// subscribed it goes nowhere, which is not an error. Never called for a
    /// refused action: a refusal changed nothing, so no reader is stale.
    ///
    /// Public so a frontend's forwarding test can raise one without a
    /// provider; no frontend calls it in production.
    pub fn notify_action(&self, invalidation: review_actions::ActionInvalidation) {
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
        std::thread::spawn(move || backfill_and_nudge(&registry, &activity, &watcher, &cache));
    }

    /// The latest Claude usage-quota snapshot. `Disabled` until the poller has
    /// run with the opt-in feature enabled. A cheap mutex read — safe to call
    /// from a render path.
    pub fn claude_quota(&self) -> ClaudeQuotaState {
        self.quota.get()
    }

    // coverage:off — the spawn of a poll loop that never returns, and whose
    // enabled path reads this machine's real Claude credential and sends the
    // real usage request. The loop's decisions are tested in `quota.rs`.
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
    // coverage:on

    /// The latest ChatGPT usage-quota snapshot. `Disabled` until the poller
    /// has run with the opt-in feature enabled. A cheap mutex read — safe to
    /// call from a render path.
    pub fn chatgpt_quota(&self) -> ChatGptQuotaState {
        self.chatgpt_quota.get()
    }

    // coverage:off — the spawn of a poll loop that never returns, and whose
    // enabled path reads this machine's real ChatGPT credential and sends the
    // real usage request. The loop's decisions are tested in
    // `chatgpt_quota.rs`.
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
    // coverage:on

    /// The latest BitBucket pull-request snapshot. `Disabled` until the poller
    /// has run with the opt-in feature enabled. A cheap mutex read — safe to
    /// call from a render path.
    pub fn bitbucket_pull_requests(&self) -> BitbucketPullRequestsState {
        let mut snapshot = self.bitbucket.get();
        let visible = self.visible_pull_request("bitbucket");
        snapshot.pull_requests.retain(&visible);
        snapshot.review_requested.retain(visible);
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

    pub fn hidden_pull_request_repositories(&self) -> std::collections::BTreeSet<String> {
        self.settings.hidden_pull_request_repositories()
    }

    pub fn set_pull_request_repository_visibility(
        &self,
        repository: &str,
        visible: bool,
    ) -> Result<(), String> {
        let key = crate::settings::discovery_key(repository)?;
        self.settings
            .set_repository_visibility(&key, visible)
            .map_err(|error| error.to_string())?;
        self.watcher.emit(if key.starts_with("github/") {
            self.github.sync_hidden(&self.settings);
            CacheEvent::GithubPullRequestsUpdated
        } else {
            self.bitbucket.sync_hidden(&self.settings);
            CacheEvent::BitbucketPullRequestsUpdated
        });
        Ok(())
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
            .chain(bitbucket.rows().map(|row| ("bitbucket", row)))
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

    /// What one pull request's review surfaces read of its actions
    /// (`pull-request-actions`: *Current State Authorises Every Action*):
    /// the five capabilities current state offers, and the reason commenting
    /// is blocked for when it is. Nothing is stored and no provider is
    /// asked.
    pub fn review_action_state(
        &self,
        reference: &PullRequestReference,
    ) -> review_actions::ReviewActionState {
        let (_, state) = self.review_resolution(reference);
        review_actions::ReviewActionState {
            reference: reference.clone(),
            capabilities: review_actions::current_capabilities(&state),
            blocked_reason: review_actions::authorise_action(
                &state,
                &[review_actions::ReviewCapabilityName::Comment],
            )
            .err(),
        }
    }

    /// One immediate pull-request action: resolving or reopening a review
    /// thread, merging, closing or reopening the pull request, a
    /// conversation comment, a comment on lines of the diff, a reply to a
    /// review thread, or a review decision (`pull-request-actions`:
    /// *Immediate Pull-Request Actions*). The gate runs first, for the
    /// capability the action needs, and its stamp clears the one request
    /// through the cleared transport. A thread action names a thread of the
    /// cached detail read under the same credential, and a comment on lines
    /// names lines that detail shows; a merge, a comment on lines and a
    /// decision carry that detail's head commit, so GitHub refuses or pins
    /// them once the branch has moved. On success the cached detail is
    /// dropped, so the view's next read shows what the provider holds.
    /// Nothing is stored, journalled or retried.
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
        let granted = review_actions::authorise_action(&state, &[action.capability()])
            .map_err(|reason| Refusal::Blocked { reason })?;
        let Some(credential) = resolved else {
            // coverage:off — unreachable by construction, kept as a refusal
            // rather than a panic: the gate above grants only over a resolved
            // credential (`review_actions::gate`, tested there).
            return Err(Refusal::Blocked {
                reason: review_actions::BlockedReason::LegacyCredential,
            });
            // coverage:on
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
        // A comment on lines names lines the cached detail shows, and a
        // reply a thread it reports replyable, both as read under the same
        // credential.
        let anchored = match action {
            pra::PullRequestAction::AddInlineComment {
                path,
                side,
                line,
                start_line,
                ..
            } => self.pull_request_details.with_fingerprinted_entry(
                &key,
                credential.context().fingerprint(),
                |detail, files| {
                    review_actions::line_shown(detail, files, path, *side, *start_line, *line)
                },
            ),
            pra::PullRequestAction::ReplyToThread { thread_id, .. } => self
                .pull_request_details
                .with_fingerprinted_entry(&key, credential.context().fingerprint(), |detail, _| {
                    review_actions::replyable_thread(detail, thread_id)
                }),
            _ => Some(true),
        };
        if anchored != Some(true) {
            return Err(Refusal::StaleAnchor);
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
                if pra::bitbucket_needs_commit_guard(action) {
                    // BitBucket's merge takes no expected head and its
                    // comments no commit, so the live commits are read first
                    // and must still be the ones the view last read.
                    let read = pra::read_bitbucket_commits(
                        transport.get(&pra::pull_request_url(reference)),
                    );
                    pra::bitbucket_commit_guard(&read, granted.basis.as_ref())?;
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
        self.notify_action(review_actions::ActionInvalidation {
            reference: reference.clone(),
        });
        Ok(())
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
        if bitbucket.rows().next().is_none()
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
            self.registry.clone(),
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
            && (self.bitbucket.get().rows().any(|pr| pr.url == url)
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

    /// A changed file's new version as lines, for context expansion — the
    /// service half of `get_pull_request_file_text` (`pull-request-viewer`:
    /// *Pull-Request File Text Reads*). `head` and `base` are the commits the
    /// view rendered.
    ///
    /// Refused while the provider is disabled, and `Changed` with nothing
    /// cached, against another commit, or for a path not among the detail's
    /// files. Lines a text read of this detail already kept come from the
    /// cache with no request, and a deleted file is refused with none.
    /// Otherwise one request on the blocking pool, only while the pull
    /// request is in its provider's current snapshot and spelt as its row
    /// spells it, which re-checks the enabled flag and the credential
    /// generation before it is sent.
    pub async fn pull_request_file_text(
        &self,
        reference: &PullRequestReference,
        path: &str,
        head: &str,
        base: &str,
    ) -> PullRequestFileTextOutcome {
        self.pull_request_file_text_with(reference, path, head, base, Arc::new(LiveIo))
            .await
    }

    /// [`Self::pull_request_file_text`] over `io`: the clock, the
    /// credential's sources and the transport, which tests script.
    pub(crate) async fn pull_request_file_text_with(
        &self,
        reference: &PullRequestReference,
        path: &str,
        head: &str,
        base: &str,
        io: Arc<dyn DetailIo>,
    ) -> PullRequestFileTextOutcome {
        let provider = reference.provider;
        if !provider_enabled(&self.settings, provider) {
            return text_failure(ReadEnd::Abandoned, false);
        }
        let fetch = match self
            .pull_request_details
            .text(&reference.key(), path, head, base)
        {
            Err(FileChanged) => return PullRequestFileTextOutcome::Changed,
            Ok(TextAnswer::Ready(text)) => {
                return PullRequestFileTextOutcome::Text {
                    lines: FileLines::new(text),
                }
            }
            Ok(TextAnswer::Deleted) => return text_refused(),
            Ok(TextAnswer::Fetch(fetch)) => fetch,
        };
        // A text read goes only to a pull request its snapshot lists now, as
        // its row spells it.
        let listed = listed_row(reference, &self.bitbucket.get(), &self.github.get())
            .and_then(|row| PullRequestReference::of_row(provider, &row));
        let Some(listed) = listed else {
            return text_failure(ReadEnd::Unavailable, true);
        };
        let context = self.read_context();
        tokio::task::spawn_blocking(move || read_pull_request_text(&context, &listed, fetch, &*io))
            .await
            .unwrap_or_else(|_| text_failure(ReadEnd::Transient, true))
    }

    /// A pull request's commits, newest first, for the rail — the service
    /// half of `get_pull_request_commits` (`pull-request-viewer`:
    /// *Pull-Request Commit Reads*). `head` and `base` are the commits the
    /// view rendered.
    ///
    /// Refused while the provider is disabled, and `Changed` with nothing
    /// cached or against another commit. Commits a commits read of this
    /// detail already kept come from the cache with no request. Otherwise one
    /// request on the blocking pool, only while the pull request is in its
    /// provider's current snapshot and spelt as its row spells it, which
    /// re-checks the enabled flag and the credential generation before it is
    /// sent: at most one per pull request and commits, every ask meanwhile
    /// receiving its outcome.
    pub async fn pull_request_commits(
        &self,
        reference: &PullRequestReference,
        head: &str,
        base: &str,
    ) -> PullRequestCommitsOutcome {
        self.pull_request_commits_with(reference, head, base, Arc::new(LiveIo))
            .await
    }

    /// [`Self::pull_request_commits`] over `io`: the clock, the credential's
    /// sources and the transport, which tests script.
    pub(crate) async fn pull_request_commits_with(
        &self,
        reference: &PullRequestReference,
        head: &str,
        base: &str,
        io: Arc<dyn DetailIo>,
    ) -> PullRequestCommitsOutcome {
        let provider = reference.provider;
        if !provider_enabled(&self.settings, provider) {
            return commits_failure(ReadEnd::Abandoned, false);
        }
        let key = reference.key();
        let fetch = match self.pull_request_details.commits(&key, head, base) {
            Err(FileChanged) => return PullRequestCommitsOutcome::Changed,
            Ok(CommitsAnswer::Ready(commits)) => return PullRequestCommitsOutcome::of(commits),
            Ok(CommitsAnswer::Fetch(fetch)) => fetch,
        };
        // A commits read goes only to a pull request its snapshot lists now,
        // as its row spells it.
        let listed = listed_row(reference, &self.bitbucket.get(), &self.github.get())
            .and_then(|row| PullRequestReference::of_row(provider, &row));
        let Some(listed) = listed else {
            return commits_failure(ReadEnd::Unavailable, true);
        };
        let context = self.read_context();
        self.pull_request_details
            .read_commits_once((key, head.to_string(), base.to_string()), move || {
                read_pull_request_commits(&context, &listed, fetch, &*io)
            })
            .await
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
    ///
    /// The first answer at a detail's commits also starts the attributes
    /// read of the base commit's root `.gitattributes`, never the head's nor
    /// the diff's (`pull-request-viewer`: *Generated Files Are Collapsed*). The answer does
    /// not wait for it: once it learns a file that could mark one generated,
    /// it raises `review-progress-changed`, and the view reads again.
    pub fn review_progress(
        &self,
        reference: &PullRequestReference,
    ) -> Result<ReviewProgress, String> {
        #[cfg(not(test))]
        // coverage:off — compiled out of this crate's unit tests, which
        // read progress over a scripted transport through
        // `review_progress_with`: this is the real provider request.
        let io: Option<Arc<dyn DetailIo>> = Some(Arc::new(LiveIo));
        // coverage:on
        #[cfg(test)]
        let io = None;
        self.review_progress_with(reference, io)
            .map(|(progress, _)| progress)
    }

    /// [`Self::review_progress`] over `io`, which starts the attributes read
    /// when one is needed and `io` is given, beside the read's task, which
    /// answers whether it learnt attributes that could change the progress.
    /// The read starts only for a pull request its provider's snapshot lists
    /// now, as its row spells it, and only on a runtime.
    pub(crate) fn review_progress_with(
        &self,
        reference: &PullRequestReference,
        io: Option<Arc<dyn DetailIo>>,
    ) -> Result<(ReviewProgress, Option<tokio::task::JoinHandle<bool>>), String> {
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
        let empty = BTreeSet::new();
        let (progress, at, read) = self
            .generated_paths(&key)
            .and_then(|(kept, at, read)| {
                let progress = self
                    .pull_request_details
                    .with_entry(&key, |detail, files| {
                        // Paths matched for another detail, if one was stored
                        // meanwhile, are not this one's.
                        let generated = if at.matches(detail) { &*kept } else { &empty };
                        review_progress::progress_grouped(
                            detail,
                            files,
                            entry.as_ref(),
                            &rule,
                            &groups,
                            generated,
                        )
                    })?;
                Some((progress, at, read))
            })
            .ok_or_else(|| "no detail of this pull request is cached".to_string())?;
        let learning = read
            .then_some(at)
            .zip(io)
            .and_then(|(fetch, io)| self.learn_attributes(reference, fetch, io));
        Ok((progress, learning))
    }

    /// The paths of `key`'s cached detail its base commit's root
    /// `.gitattributes` marks generated (`pull-request-viewer`: *Generated
    /// Files Are Skipped*), the commits and credential they are of, and
    /// whether an attributes read is still to learn the file. Matched once,
    /// outside the cache lock, and kept: later asks take the kept set. `None`
    /// when nothing is cached.
    fn generated_paths(
        &self,
        key: &PullRequestKey,
    ) -> Option<(Arc<BTreeSet<String>>, AttributesFetch, bool)> {
        let details = &self.pull_request_details;
        let (step, at) = details.generated_step(key)?;
        let matched = |attributes: &GitAttributes, paths: &[String]| {
            Arc::new(attributes.generated(paths.iter().map(String::as_str)))
        };
        let (generated, read) = match step {
            GeneratedStep::Known(generated) => (generated, false),
            GeneratedStep::Match { attributes, paths } => {
                let generated = matched(&attributes, &paths);
                details.keep_generated(key, &at, &attributes, generated.clone());
                (generated, false)
            }
            GeneratedStep::Unknown { read } => (Arc::default(), read),
        };
        Some((generated, at, read))
    }

    /// Starts the attributes read of `reference`'s base commit
    /// (`pull-request-viewer`: *Generated Files Are Collapsed*), at most one
    /// per pull request, base and credential at a time, whatever the head,
    /// and answers its task. Nothing
    /// starts, and nothing is sent, for a pull request its provider's
    /// snapshot does not list now, or off a runtime. A read that learns
    /// attributes that could mark a file generated raises
    /// `review-progress-changed`, carrying the reference as its row spells
    /// it.
    fn learn_attributes(
        &self,
        reference: &PullRequestReference,
        fetch: AttributesFetch,
        io: Arc<dyn DetailIo>,
    ) -> Option<tokio::task::JoinHandle<bool>> {
        let provider = reference.provider;
        let listed = listed_row(reference, &self.bitbucket.get(), &self.github.get())
            .and_then(|row| PullRequestReference::of_row(provider, &row))?;
        let runtime = tokio::runtime::Handle::try_current().ok()?;
        let key = fetch.read_key(listed.key());
        let context = self.read_context();
        let details = self.pull_request_details.clone();
        let notices = self.notices.clone();
        Some(runtime.spawn(async move {
            details
                .read_attributes_once(key, move || {
                    let learnt = read_pull_request_attributes(&context, &listed, &fetch, &*io);
                    if learnt {
                        let _ = notices.send(ServiceNotice::ReviewProgressChanged(listed));
                    }
                    learnt
                })
                .await
        }))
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

    /// The update badges' baselines, oldest first: `get_pull_request_seen`
    /// on both transports (`spec-browser`: *Update Baselines Are Kept by the
    /// Service*). Read from the file now, so what a second SpecForge on the
    /// same configuration directory stored is answered too.
    pub fn pull_request_seen(&self) -> std::io::Result<Vec<SeenPair>> {
        self.seen_store.pairs()
    }

    /// Applies `update` to the update badges' baselines and announces what
    /// changed, once stored, to every window and every served tab:
    /// `update_pull_request_seen` on both transports. An update that alters
    /// nothing stores nothing and announces nothing, and neither does one
    /// that is refused or cannot be saved.
    pub fn update_pull_request_seen(&self, update: &PullRequestSeenUpdate) -> std::io::Result<()> {
        // Announced under the store's lock: two writes are heard in the
        // order they were stored, so every client ends on the later one.
        self.seen_store.update(update, |done| {
            self.notify(ServiceNotice::PullRequestSeenChanged(done.clone()));
        })?;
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
            if !folder.uri.is_dir() {
                // coverage:off — a race no test can order: every added
                // folder was a directory when the registration gathered it a
                // moment ago, so only its removal since then arrives here.
                continue;
                // coverage:on
            }
            if let Err(e) = self.watcher.add_workspace(folder.clone()).await {
                eprintln!("failed to add watcher for {}: {e}", folder.uri.display());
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
        let Some(entry) = reg.entry(&primary.uri) else {
            // coverage:off — a race no test can order: `primary` was
            // registered by this very call, so only another task
            // unregistering it during the awaits above arrives here.
            return Ok(ws);
            // coverage:on
        };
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
    /// files in every tracked worktree of a repository —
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
        compare_copies: bool,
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
                let paths = if matches!(scope, FileScope::Repo { .. })
                    || git_common_dir(&worktree).is_some()
                {
                    openspec_core::git::workspace_files(&worktree).unwrap_or_else(|| {
                        eprintln!("file listing skipped for {}", worktree.display());
                        Vec::new()
                    })
                } else {
                    openspec_core::walk_workspace_files(&worktree)
                };
                listings.push((worktree, paths));
            }
            let mut rows = group_workspace_file_rows(listings);
            // Divergence is determined AFTER the union is built, over the
            // pooled rows only — it never gates the enumeration, and the tree
            // is derived from the path list alone (*The tree renders before
            // divergence is known*).
            if compare_copies {
                mark_divergent_rows(&mut rows);
            }
            Ok(rows)
        })
        .await
        .map_err(|e| e.to_string())?
    }

    /// Markdown has always been readable by name, including unlisted artifacts.
    /// For every other file, require the exact root and path a listing can
    /// return. In particular, a forged web request cannot read an ignored .env
    /// by naming it directly or by following a tracked symlink.
    fn workspace_document(&self, root: &Path, rel_path: &str) -> Result<PathBuf, String> {
        let resolved = guard_workspace_document(root, rel_path)?;
        if is_markdown(Path::new(rel_path)) && is_markdown(&resolved) {
            return Ok(resolved);
        }
        let git = {
            let registry = self.registry.lock().map_err(|e| e.to_string())?;
            registry
                .entry(root)
                .ok_or("unregistered workspace")?
                .repo_id
                .is_some()
        };
        if root.join(rel_path) != resolved || !resolved.is_file() {
            return Err("file not found or not a regular workspace file".into());
        }
        let listed = if git || git_common_dir(root).is_some() {
            openspec_core::git::lists_file(root, rel_path)
        } else {
            openspec_core::files::flat_file_visible(rel_path)
        };
        if !listed {
            return Err("file is excluded from this workspace".into());
        }
        Ok(resolved)
    }

    /// Read at most one byte beyond the cap, even if the file grows after stat.
    pub async fn read_workspace_file(
        &self,
        root: PathBuf,
        rel_path: String,
    ) -> Result<WorkspacePreview, String> {
        let svc = self.clone();
        tokio::task::spawn_blocking(move || -> Result<WorkspacePreview, String> {
            // Authorized on the blocking pool: the repository fallback runs
            // `git rev-parse`.
            let root = svc.ensure_browse_root(&root)?;
            let resolved = svc.workspace_document(&root, &rel_path)?;
            // The guard deliberately does not require the file to exist — a
            // document watch outlives a deleted file. A *read* does, so the
            // existence check lands here, keeping this call's error surface
            // exactly what it was before the guard was shared.
            let metadata =
                std::fs::metadata(&resolved).map_err(|e| format!("file not found: {e}"))?;
            if !metadata.is_file() {
                return Err("not a regular file".into());
            }
            if metadata.len() > MAX_WORKSPACE_FILE_BYTES {
                return Err("file is too large to preview".to_string());
            }
            let file = std::fs::File::open(&resolved).map_err(|e| e.to_string())?;
            WorkspacePreview::read(&resolved, file)
        })
        .await
        .map_err(|e| e.to_string())?
    }

    /// Register interest in one document, so a surface displaying it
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
            svc.workspace_document(&root, &rel_path)?;
            svc.documents
                .acquire(&owner, DocumentKey::new(root, rel_path))
                // coverage:off — the operating system refusing a watch (an
                // inotify limit, a permission error): an OS error no test
                // can provoke on every platform. The refusals this command
                // decides itself are tested above the watch.
                .map_err(|e| e.to_string())
            // coverage:on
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

    /// A changed file's new version in a commit as lines, for context
    /// expansion in commit detail (`commit-graph`: *Commit File Text
    /// Reads*), or a refusal for a deleted file or a version that is not text
    /// or is past 8 MiB. `path` and `old_path` are as [`Self::commit_diff`]
    /// takes them. Read from local git in at most four processes, whatever
    /// the file's size.
    pub async fn commit_file_text(
        &self,
        repo_id: PathBuf,
        sha: String,
        path: String,
        old_path: Option<String>,
    ) -> Result<FileTextOutcome, String> {
        if !is_object_id(&sha) {
            return Err("invalid commit reference".to_string());
        }
        let repo = self.ensure_registered_repo(&repo_id)?;
        tokio::task::spawn_blocking(move || {
            commit_file_text(&repo, &sha, &path, old_path.as_deref()).map(FileTextOutcome::of)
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
        // coverage:off — `modified()` fails only on a platform that keeps no
        // modification times, which none of the tested ones is.
        .ok()?
        // coverage:on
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
        let main_wt = backfill_root(&repo_id, worktree_list(&repo_id));
        let lifecycles = cache.get_or_compute(&repo_id, change_lifecycle_checked);
        let task_history = task_completion_history(&repo_id, BACKFILL_SINCE);
        let events = build_backfill(&main_wt, &lifecycles, &task_history);
        recorded |= !events.is_empty();
        log.record_all(events);
    }
    recorded
}

/// [`AppService::spawn_backfill`]'s thread: the backfill, then one
/// `GraphChanged` per repository, only when the backfill recorded something.
fn backfill_and_nudge(
    registry: &Arc<Mutex<WorkspaceRegistry>>,
    activity: &Arc<ActivityLog>,
    watcher: &WatcherManager,
    cache: &LifecycleCache,
) {
    if !backfill_activity(registry, activity, cache) {
        return;
    }
    let repos = registry.lock().map(|r| r.repos()).unwrap_or_default();
    for repo_id in repos {
        watcher.emit(CacheEvent::GraphChanged {
            repo_id: repo_id.into_path_buf(),
        });
    }
}

/// The directory a repository's backfilled achievements are recorded
/// against: its main worktree, else the directory holding its git directory,
/// else the git directory itself.
fn backfill_root(repo_id: &RepoId, worktrees: Vec<openspec_core::WorktreeInfo>) -> PathBuf {
    worktrees
        .into_iter()
        .find(|wt| wt.is_main)
        .map(|wt| wt.path)
        .or_else(|| repo_id.as_path().parent().map(Path::to_path_buf))
        .unwrap_or_else(|| repo_id.as_path().to_path_buf())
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
        PullRequestProvider::Bitbucket,
        PullRequestRole::ReviewRequested,
        &bitbucket.review_requested,
    ));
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
            let e = svc
                .commit_file_text(repo.clone(), bad.to_string(), "f.rs".to_string(), None)
                .await
                .unwrap_err();
            assert_eq!(e, "invalid commit reference", "commit_file_text({bad:?})");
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
                svc.commit_file_image(
                    outsider_repo.clone(),
                    OBJ.to_string(),
                    "f.png".to_string(),
                    None
                )
                .await
                .unwrap_err(),
                "unregistered repository"
            );
            assert_eq!(
                svc.commit_file_text(outsider_repo, OBJ.to_string(), "f.rs".to_string(), None)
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

    /// `commit-graph`: *Expanding a commit's file*, *A binary file is
    /// refused*: the new version's lines from local git, or a refusal.
    #[tokio::test]
    async fn a_commit_text_read_answers_lines_or_a_refusal() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let roots = tempfile::tempdir().unwrap();
        let root = init_openspec_repo(&roots.path().join("app"));
        register(&svc, &root);
        std::fs::write(root.join("a.rs"), "one\n").unwrap();
        std::fs::write(root.join("b.bin"), b"a\0b").unwrap();
        git(&["add", "-A"], &root);
        git(&["commit", "-m", "add"], &root);
        let (repo, ids) = repo_and_commits(&svc, 1);
        assert_eq!(
            svc.commit_file_text(repo.clone(), ids[0].clone(), "a.rs".to_string(), None)
                .await,
            Ok(FileTextOutcome::Text {
                lines: vec!["one".to_string()]
            })
        );
        assert_eq!(
            svc.commit_file_text(repo, ids[0].clone(), "b.bin".to_string(), None)
                .await,
            Ok(FileTextOutcome::Refused)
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
            WorkspacePreview::Markdown {
                body: "# secret".into()
            }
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
            WorkspacePreview::Markdown {
                body: "# notes".into()
            }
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
            WorkspacePreview::Markdown {
                body: "# notes".into()
            }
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
            WorkspacePreview::Markdown { body: "# a".into() }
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

    #[tokio::test]
    async fn flat_workspace_previews_observe_current_exclusions() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let roots = tempfile::tempdir().unwrap();
        let root = roots.path().canonicalize().unwrap();
        std::fs::create_dir_all(root.join("openspec/changes")).unwrap();
        std::fs::create_dir(root.join("folder.md")).unwrap();
        std::fs::write(root.join("LICENSE"), "text").unwrap();
        register(&svc, &root);
        let scope = || FileScope::Flat {
            workspace: root.clone(),
        };
        let rows = svc.list_workspace_file_rows(scope(), false).await.unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].path, "LICENSE");
        let read = |path: &str| svc.read_workspace_file(root.clone(), path.into());
        assert_eq!(
            read("LICENSE").await.unwrap(),
            WorkspacePreview::Text {
                body: "text".into()
            }
        );
        assert_eq!(read("folder.md").await.unwrap_err(), "not a regular file");

        // A git init after registration must activate ignores immediately.
        git(&["init", "-b", "main"], &root);
        std::fs::write(root.join(".gitignore"), "LICENSE\n").unwrap();
        assert!(read("LICENSE").await.is_err());
        let rows = svc.list_workspace_file_rows(scope(), false).await.unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].path, ".gitignore");
    }

    #[test]
    fn workspace_preview_limits_apply_to_the_actual_bytes() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("unreadable");
        let write_only = std::fs::File::create(&path).unwrap();
        assert!(WorkspacePreview::read(&path, write_only).is_err());
        assert_eq!(
            WorkspacePreview::read(Path::new("large"), std::io::repeat(b'x')).unwrap_err(),
            "file is too large to preview"
        );
        let mut png =
            include_bytes!("../../openspec-core/tests/fixtures/images/three-by-two.png").to_vec();
        png[16..20].copy_from_slice(&30_000_u32.to_be_bytes());
        png[20..24].copy_from_slice(&30_000_u32.to_be_bytes());
        assert_eq!(
            WorkspacePreview::from_bytes(Path::new("large.png"), png),
            WorkspacePreview::Unsupported {
                reason: "This image exceeds the 40 megapixel limit.".into()
            }
        );
    }

    #[tokio::test]
    async fn workspace_previews_follow_the_listing_and_check_the_bytes() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let roots = tempfile::tempdir().unwrap();
        let root = init_openspec_repo(&roots.path().join("repo"));
        let png = include_bytes!("../../openspec-core/tests/fixtures/images/three-by-two.png");
        std::fs::write(root.join(".gitignore"), ".env\nhidden.md\n").unwrap();
        std::fs::write(root.join(".env"), "private").unwrap();
        std::fs::write(root.join("hidden.md"), "doc").unwrap();
        std::fs::write(root.join("icon.PNG"), png).unwrap();
        std::fs::write(root.join("a.rs"), "fn main() {}").unwrap();
        std::fs::write(root.join("raw.bin"), b"abc\0def").unwrap();
        std::fs::write(root.join("bad.bin"), [255]).unwrap();
        register(&svc, &root);
        let rows = svc
            .list_workspace_file_rows(
                FileScope::Repo {
                    repo_id: sole_repo_id(&svc),
                },
                false,
            )
            .await
            .unwrap();
        assert_eq!(
            rows.iter().map(|r| r.path.as_str()).collect::<Vec<_>>(),
            [".gitignore", "a.rs", "bad.bin", "icon.PNG", "raw.bin"]
        );
        let read = |path: &str| svc.read_workspace_file(root.clone(), path.into());
        assert_eq!(
            read("a.rs").await.unwrap(),
            WorkspacePreview::Text {
                body: "fn main() {}".into()
            }
        );
        assert_eq!(
            read("hidden.md").await.unwrap(),
            WorkspacePreview::Markdown { body: "doc".into() }
        );
        assert_eq!(
            read("icon.PNG").await.unwrap(),
            WorkspacePreview::Image {
                image: ImageSide::of(png)
            }
        );
        for path in ["raw.bin", "bad.bin"] {
            assert!(matches!(
                read(path).await.unwrap(),
                WorkspacePreview::Unsupported { .. }
            ));
        }
        for path in [".env", ".git/config", "openspec", "../a.rs"] {
            assert!(read(path).await.is_err(), "{path}");
            assert!(
                svc.watch_document("w", root.clone(), path.into())
                    .await
                    .is_err(),
                "{path}"
            );
        }
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(root.join(".env"), root.join("alias.rs")).unwrap();
            assert!(read("alias.rs").await.is_err());
            std::os::unix::fs::symlink(root.join(".env"), root.join("alias.md")).unwrap();
            assert!(read("alias.md").await.is_err());
        }
        svc.watch_document("w", root.clone(), "a.rs".into())
            .await
            .unwrap();
        assert_eq!(svc.documents.registration_count(), 1);
        svc.unwatch_document("w", root.clone(), "a.rs".into()).await;
        assert_eq!(svc.documents.registration_count(), 0);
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

        let initial = svc
            .list_workspace_file_rows(
                FileScope::Repo {
                    repo_id: sole_repo_id(&svc),
                },
                false,
            )
            .await
            .unwrap();
        assert_eq!(initial.len(), 4);
        assert!(initial.iter().all(|r| !r.differs));

        let rows = svc
            .list_workspace_file_rows(
                FileScope::Repo {
                    repo_id: sole_repo_id(&svc),
                },
                true,
            )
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
            svc.list_workspace_file_rows(
                FileScope::Repo {
                    repo_id: outsider.join(".git"),
                },
                true
            )
            .await
            .unwrap_err(),
            "unregistered repository"
        );
        // A flat scope naming an unregistered folder is refused too.
        assert_eq!(
            svc.list_workspace_file_rows(
                FileScope::Flat {
                    workspace: outsider.clone(),
                },
                true
            )
            .await
            .unwrap_err(),
            "unregistered workspace"
        );

        let rows = svc
            .list_workspace_file_rows(
                FileScope::Repo {
                    repo_id: sole_repo_id(&svc),
                },
                true,
            )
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
            .list_workspace_file_rows(
                FileScope::Repo {
                    repo_id: sole_repo_id(&svc),
                },
                true,
            )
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
            WorkspacePreview::Markdown {
                body: "# draft".into()
            }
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
            .list_workspace_file_rows(
                FileScope::Repo {
                    repo_id: sole_repo_id(&svc),
                },
                true,
            )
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
            std::fs::write(ws.join(".hidden"), "plain").unwrap();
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
                ".hidden",
                "file is excluded from this workspace",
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
            review_requested: Vec::new(),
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
                head_commit: None,
                commits: None,
                comments: None,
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
    async fn failed_repository_hide_keeps_the_snapshot_and_sends_no_update() {
        let cfg = tempfile::tempdir().unwrap();
        std::fs::create_dir(cfg.path().join("settings.json")).unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let github = github_listing(&["mine"], &[]);
        svc.github.set(github.clone());
        let mut updates = svc.subscribe();
        assert!(svc
            .set_pull_request_repository_visibility("github/acme/app", false)
            .is_err());
        assert!(svc.hidden_pull_request_repositories().is_empty());
        assert_eq!(svc.github.get(), github);
        assert!(matches!(
            updates.try_recv(),
            Err(broadcast::error::TryRecvError::Empty)
        ));
    }

    #[tokio::test]
    async fn hidden_repositories_stay_out_of_late_snapshots_and_links_until_restored() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let mut github = github_listing(&["mine"], &["review", "other"]);
        github.review_requested[1].repo_full_name = "acme/other".into();
        let mut bitbucket = listing(&["bb"]);
        bitbucket.review_requested = bitbucket.pull_requests.clone();
        svc.github.set(github.clone());
        svc.bitbucket.set(bitbucket.clone());
        let mut updates = svc.subscribe();
        let key = "GitHub/ACME/App";
        svc.set_pull_request_repository_visibility(key, false)
            .unwrap();
        assert!(matches!(
            updates.try_recv(),
            Ok(CacheEvent::GithubPullRequestsUpdated)
        ));
        assert!(svc.open_pull_request("mine").is_err());
        assert_eq!(svc.bitbucket.get(), bitbucket);
        svc.github.set(github.clone());
        assert!(svc.github.get().authored.is_empty());
        assert_eq!(
            svc.github.get().review_requested,
            github.review_requested[1..]
        );
        svc.set_pull_request_repository_visibility("bitbucket/acme/app", false)
            .unwrap();
        assert!(matches!(
            updates.try_recv(),
            Ok(CacheEvent::BitbucketPullRequestsUpdated)
        ));
        assert_eq!(svc.bitbucket.get().rows().count(), 0);
        let links = svc.pull_request_links().await;
        assert_eq!(links.repositories.len(), 1);
        assert_eq!(links.repositories[0].url, "other");

        let reopened = AppService::bootstrap(cfg.path().to_path_buf());
        reopened.github.set(github.clone());
        reopened.bitbucket.set(bitbucket);
        assert_eq!(reopened.github.get().rows().count(), 1);
        assert_eq!(reopened.bitbucket.get().rows().count(), 0);
        reopened
            .set_pull_request_repository_visibility(key, true)
            .unwrap();
        reopened.github.set(github.clone());
        assert_eq!(reopened.github.get(), github);
        assert_eq!(
            reopened.hidden_pull_request_repositories(),
            ["bitbucket/acme/app".to_string()].into()
        );
        for bad in [
            "github/a/b:foo",
            "github/a/b OR repo:foo",
            "bitbucket/a/b\"",
            "github/../b",
        ] {
            assert!(reopened
                .set_pull_request_repository_visibility(bad, false)
                .is_err());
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
    /// A BitBucket pull request awaiting the account's review opens like an
    /// authored one, and a hidden repository's review rows are filtered from
    /// the served snapshot like its authored rows.
    #[test]
    fn open_pull_request_accepts_rows_from_both_bitbucket_lists() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let mine = "https://bitbucket.org/acme/app/pull-requests/1";
        let theirs = "https://bitbucket.org/acme/app/pull-requests/2";
        let state = BitbucketPullRequestsState {
            review_requested: listing(&[theirs]).pull_requests,
            ..listing(&[mine])
        };
        svc.bitbucket.set(state.clone());
        assert_eq!(svc.open_pull_request(mine), Ok(mine.to_string()));
        assert_eq!(svc.open_pull_request(theirs), Ok(theirs.to_string()));
        assert_eq!(svc.bitbucket_pull_requests(), state);
    }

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
        let bb_theirs = "https://bitbucket.org/acme/app/pull-requests/4";
        let mine = "https://github.com/acme/app/pull/2";
        let theirs = "https://github.com/acme/app/pull/3";
        // Set out of order on purpose: the service must impose the order.
        svc.github.set(github_listing(&[mine], &[theirs]));
        svc.bitbucket.set(BitbucketPullRequestsState {
            review_requested: listing(&[bb_theirs]).pull_requests,
            ..listing(&[bb])
        });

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
                (
                    PullRequestProvider::Bitbucket,
                    PullRequestRole::ReviewRequested,
                    bb_theirs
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
            head_commit: None,
            commits: None,
            comments: None,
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
                review_requested: Vec::new(),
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

    /// The failure and refusal paths of the startup, workspace, file and
    /// commit commands that no feature's own tests reach: a damaged file that
    /// cannot be moved aside, a store that refuses to save, a folder that
    /// went away, a blocking task the runtime cancelled.
    mod failure_paths {
        use super::*;
        use std::future::Future;
        use std::task::{Context, Poll, Waker};

        // ------------------------------------------------------- startup

        /// A registry that does not parse is moved aside and the service
        /// starts with none of its workspaces, never over the damaged file
        /// (`workspace-registry`: a corrupt registry is preserved).
        #[test]
        fn bootstrap_moves_an_unparseable_registry_aside_and_starts_empty() {
            let cfg = tempfile::tempdir().unwrap();
            let registry = cfg.path().join("workspaces.json");
            let damaged = r#"{"workspaces": [{"uri": "/ws", "#;
            std::fs::write(&registry, damaged).unwrap();

            let svc = AppService::bootstrap(cfg.path().to_path_buf());

            assert_eq!(
                std::fs::read_to_string(cfg.path().join("workspaces.json.corrupt-0")).unwrap(),
                damaged
            );
            assert!(!registry.exists(), "the damaged file was moved, not copied");
            assert!(svc.registry.lock().unwrap().folders().is_empty());
        }

        /// A damaged registry that cannot be moved aside is left where it
        /// is, and the registry still starts empty. Every `.corrupt-<n>`
        /// sibling of a 250-byte name exceeds the 255-byte file-name limit,
        /// so the move fails for real.
        #[test]
        fn a_damaged_registry_that_cannot_be_moved_aside_is_left_in_place() {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("w".repeat(250));
            std::fs::write(&path, "{ damaged").unwrap();

            let registry = load_registry(path.clone());

            assert!(registry.folders().is_empty());
            assert_eq!(std::fs::read_to_string(&path).unwrap(), "{ damaged");
            assert_eq!(
                std::fs::read_dir(dir.path()).unwrap().count(),
                1,
                "no backup was made"
            );
        }

        /// A presentation file that does not parse and cannot be moved aside
        /// stays untouched, and the store refuses every save over it, saying
        /// why (`workspace-registry`: *Presentation Store Saves Atomically
        /// and Survives Damage*).
        #[test]
        fn a_damaged_presentation_file_that_cannot_be_moved_aside_holds_the_store() {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("p".repeat(250));
            std::fs::write(&path, "{ damaged").unwrap();

            let mut store = load_presentation(path.clone());

            assert!(store.is_empty());
            let err = store
                .set_disabled(PresentationKey::flat("/ws"), true)
                .unwrap_err()
                .to_string();
            assert!(
                err.contains("it does not parse (")
                    && err.contains(") and could not be moved aside"),
                "{err}"
            );
            assert!(err.ends_with("SpecForge will not save over it"), "{err}");
            assert_eq!(std::fs::read_to_string(&path).unwrap(), "{ damaged");
        }

        /// The first-run identity seed runs only while no alias is stored:
        /// a configured identity survives a restart beside a repository
        /// whose own git identity is another.
        #[test]
        fn bootstrap_keeps_a_stored_identity_instead_of_seeding_one() {
            let cfg = tempfile::tempdir().unwrap();
            let roots = tempfile::tempdir().unwrap();
            let root = init_openspec_repo(&roots.path().join("repo"));
            let chosen = IdentityConfig {
                display_name: Some("Chosen".to_string()),
                aliases: vec![Author::new(
                    Some("Chosen".to_string()),
                    Some("chosen@example.com".to_string()),
                )],
            };
            {
                let svc = AppService::bootstrap(cfg.path().to_path_buf());
                register(&svc, &root);
                svc.settings.set_identity(chosen.clone()).unwrap();
            }

            let svc = AppService::bootstrap(cfg.path().to_path_buf());

            assert_eq!(svc.identity_config(), chosen);
        }

        /// `populate` watches what it can: a registered folder that has gone
        /// is skipped, one whose watcher cannot start (a regular file where
        /// `openspec/changes` belongs) is reported and skipped, and the
        /// healthy workspace beside them is served all the same.
        #[tokio::test]
        async fn populate_survives_a_missing_folder_and_a_watcher_that_cannot_start() {
            let cfg = tempfile::tempdir().unwrap();
            let roots = tempfile::tempdir().unwrap();
            let healthy = init_openspec_repo(&roots.path().join("healthy"));
            add_change(&healthy, "add-thing");
            let gone = roots.path().join("gone");
            std::fs::create_dir_all(gone.join("openspec/changes")).unwrap();
            let gone = openspec_core::canonicalize(&gone).unwrap();
            let sick = roots.path().join("sick");
            std::fs::create_dir_all(sick.join("openspec")).unwrap();
            std::fs::write(sick.join("openspec/changes"), "not a directory").unwrap();
            let sick = openspec_core::canonicalize(&sick).unwrap();
            {
                let svc = AppService::bootstrap(cfg.path().to_path_buf());
                for path in [&gone, &sick, &healthy] {
                    register(&svc, path);
                }
            }
            std::fs::remove_dir_all(&gone).unwrap();

            let svc = AppService::bootstrap(cfg.path().to_path_buf());
            svc.populate().await;

            let ids: Vec<String> = svc
                .changes_for(&healthy)
                .into_iter()
                .map(|c| c.change_id)
                .collect();
            assert_eq!(ids, vec!["add-thing".to_string()]);
            assert!(svc.changes_for(&sick).is_empty());
            assert!(svc.changes_for(&gone).is_empty());
        }

        // ------------------------------------------------------ the backfill

        /// Every cache event heard so far.
        fn emitted(events: &mut broadcast::Receiver<CacheEvent>) -> Vec<CacheEvent> {
            let mut heard = Vec::new();
            while let Ok(event) = events.try_recv() {
                heard.push(event);
            }
            heard
        }

        /// The launch backfill nudges each repository's graph only when it
        /// recorded something: a first launch over a repository with history
        /// announces that repository once, and the next pass, with the log
        /// no longer empty, announces nothing.
        #[test]
        fn the_backfill_nudges_the_graph_only_when_it_recorded_something() {
            let cfg = tempfile::tempdir().unwrap();
            let ws = tempfile::tempdir().unwrap();
            let svc = AppService::bootstrap(cfg.path().to_path_buf());
            register(&svc, &repo_with_history(ws.path()));
            let repo_id = sole_repo_id(&svc);
            let mut events = svc.subscribe();

            backfill_and_nudge(
                &svc.registry,
                &svc.activity,
                &svc.watcher,
                &svc.lifecycle_cache,
            );
            let graph_changes: Vec<PathBuf> = emitted(&mut events)
                .into_iter()
                .filter_map(|event| match event {
                    CacheEvent::GraphChanged { repo_id } => Some(repo_id),
                    _ => None,
                })
                .collect();
            assert_eq!(graph_changes, vec![repo_id]);
            assert!(!svc.activity.is_empty());

            backfill_and_nudge(
                &svc.registry,
                &svc.activity,
                &svc.watcher,
                &svc.lifecycle_cache,
            );
            assert!(
                !emitted(&mut events)
                    .iter()
                    .any(|event| matches!(event, CacheEvent::GraphChanged { .. })),
                "a pass that records nothing announces nothing"
            );
        }

        /// The spawned backfill is that same pass on its own thread: its
        /// nudge arrives on the cache stream.
        #[tokio::test]
        async fn the_spawned_backfill_announces_the_repository_it_seeded() {
            let cfg = tempfile::tempdir().unwrap();
            let ws = tempfile::tempdir().unwrap();
            let svc = AppService::bootstrap(cfg.path().to_path_buf());
            register(&svc, &repo_with_history(ws.path()));
            let repo_id = sole_repo_id(&svc);
            let mut events = svc.subscribe();

            svc.spawn_backfill();

            let announced = tokio::time::timeout(Duration::from_secs(60), async {
                loop {
                    match events.recv().await {
                        Ok(CacheEvent::GraphChanged { repo_id }) => break repo_id,
                        Ok(_) => continue,
                        Err(e) => panic!("cache stream closed: {e}"),
                    }
                }
            })
            .await
            .expect("the backfill announces the seeded repository");
            assert_eq!(announced, repo_id);
            assert!(!svc.activity.is_empty());
        }

        fn worktree(path: &str, is_main: bool) -> openspec_core::WorktreeInfo {
            openspec_core::WorktreeInfo {
                path: PathBuf::from(path),
                branch: None,
                is_main,
                is_prunable: false,
            }
        }

        /// Backfilled achievements are recorded against the main worktree;
        /// when git lists none, against the directory holding the git
        /// directory; and for a git directory with no parent, against itself.
        #[test]
        fn the_backfill_root_is_the_main_worktree_then_the_git_directorys_parent() {
            let repo = RepoId(PathBuf::from("/repos/api/.git"));
            assert_eq!(
                backfill_root(
                    &repo,
                    vec![
                        worktree("/trees/feature", false),
                        worktree("/trees/main", true)
                    ]
                ),
                PathBuf::from("/trees/main")
            );
            assert_eq!(
                backfill_root(&repo, vec![worktree("/trees/feature", false)]),
                PathBuf::from("/repos/api")
            );
            assert_eq!(
                backfill_root(&repo, Vec::new()),
                PathBuf::from("/repos/api")
            );
            let rootless = RepoId(PathBuf::from("/"));
            assert_eq!(backfill_root(&rootless, Vec::new()), PathBuf::from("/"));
        }

        /// Poisons `lock` the only way a mutex is: a thread panics holding it.
        fn poison<T: Send + 'static>(lock: &Arc<Mutex<T>>) {
            let held = lock.clone();
            let panicked = std::thread::spawn(move || {
                let _guard = held.lock().unwrap();
                panic!("poisoning the lock for the test");
            })
            .join();
            assert!(panicked.is_err());
            assert!(lock.is_poisoned());
        }

        /// A registry lock a panicking thread poisoned backfills nothing
        /// rather than panic the launch thread too.
        #[test]
        fn a_poisoned_registry_backfills_nothing() {
            let cfg = tempfile::tempdir().unwrap();
            let ws = tempfile::tempdir().unwrap();
            let svc = AppService::bootstrap(cfg.path().to_path_buf());
            register(&svc, &repo_with_history(ws.path()));
            poison(&svc.registry);

            assert!(!backfill(&svc));
            assert!(svc.activity.is_empty());
        }

        /// The display name a view carries.
        fn shown_name(view: &WorkspaceView) -> Option<&str> {
            match view {
                WorkspaceView::Repo(repo) => repo.display_name.as_deref(),
                WorkspaceView::Flat { display_name, .. } => display_name.as_deref(),
            }
        }

        /// With the presentation lock poisoned the tree is still served,
        /// without the names and colours the store would have joined in.
        #[tokio::test]
        async fn a_poisoned_presentation_store_still_serves_the_views() {
            let cfg = tempfile::tempdir().unwrap();
            let roots = tempfile::tempdir().unwrap();
            let svc = AppService::bootstrap(cfg.path().to_path_buf());
            let flat = registered_flat_workspace(&svc, roots.path(), "flat");
            svc.set_workspace_presentation(flat.clone(), None, Some("Renamed".into()), None)
                .unwrap();
            svc.populate().await;
            let named = svc.workspace_views();
            assert_eq!(named.len(), 1, "{named:?}");
            assert_eq!(shown_name(&named[0]), Some("Renamed"));

            poison(&svc.presentation);

            let views = svc.workspace_views();
            assert_eq!(views.len(), 1, "{views:?}");
            assert_eq!(shown_name(&views[0]), None);
        }

        // ------------------------------------------------- small decisions

        /// The shared document guard refuses an absolute path before it
        /// touches the disk.
        #[test]
        fn the_document_guard_refuses_an_absolute_path() {
            let root = tempfile::tempdir().unwrap();
            let absolute = root.path().join("notes.md");
            std::fs::write(&absolute, "# notes").unwrap();
            assert_eq!(
                guard_workspace_document(root.path(), absolute.to_str().unwrap()),
                Err("path must be relative".to_string())
            );
        }

        /// Both quota snapshots read disabled until a poller has run.
        #[test]
        fn the_quota_snapshots_read_disabled_before_any_poll() {
            let cfg = tempfile::tempdir().unwrap();
            let svc = AppService::bootstrap(cfg.path().to_path_buf());
            assert_eq!(svc.claude_quota(), ClaudeQuotaState::disabled());
            assert_eq!(svc.chatgpt_quota(), ChatGptQuotaState::disabled());
        }

        /// The row key of a workspace is its repository's when it is inside
        /// one, and its own flat key otherwise, an unknown path included.
        #[test]
        fn a_row_key_is_the_repositorys_or_the_folders_own() {
            let cfg = tempfile::tempdir().unwrap();
            let roots = tempfile::tempdir().unwrap();
            let svc = AppService::bootstrap(cfg.path().to_path_buf());
            let repo = init_openspec_repo(&roots.path().join("repo"));
            register(&svc, &repo);
            let flat = registered_flat_workspace(&svc, roots.path(), "flat");

            assert_eq!(
                row_key_for_workspace(&svc.registry, &repo),
                PresentationKey::Repo(sole_repo_id(&svc))
            );
            assert_eq!(
                row_key_for_workspace(&svc.registry, &flat),
                PresentationKey::Flat(flat.clone())
            );
            let unknown = roots.path().join("unknown");
            assert_eq!(
                row_key_for_workspace(&svc.registry, &unknown),
                PresentationKey::Flat(unknown)
            );
        }

        /// A file's modification time is `None` when it has no metadata to
        /// read, never a stand-in.
        #[tokio::test]
        async fn a_missing_file_has_no_modification_time() {
            let dir = tempfile::tempdir().unwrap();
            assert_eq!(
                artifact_modified_at(&dir.path().join("absent.md")).await,
                None
            );
        }

        /// The design artifact resolves to `design.md`, and a workspace with
        /// no `openspec/changes` directory says so instead of blaming the
        /// artifact.
        #[test]
        fn an_artifact_path_names_design_and_needs_the_changes_directory() {
            let ws = tempfile::tempdir().unwrap();
            assert!(resolve_artifact_path(ws.path(), "add-x", "design", None)
                .unwrap_err()
                .starts_with("workspace changes directory missing: "));

            let change = ws.path().join("openspec/changes/add-x");
            std::fs::create_dir_all(&change).unwrap();
            std::fs::write(change.join("design.md"), "# design").unwrap();
            std::fs::write(change.join("proposal.md"), "# proposal").unwrap();
            assert_eq!(
                resolve_artifact_path(ws.path(), "add-x", "design", None).unwrap(),
                openspec_core::canonicalize(&change.join("design.md")).unwrap()
            );
        }

        /// A scheme holds only letters, digits, `+`, `-` and `.`: a prefix
        /// with any other character before the colon is no scheme, so the
        /// href is a relative path.
        #[test]
        fn an_href_scheme_holds_no_other_character() {
            for relative in ["my notes:draft.html", "a_b:c", "a/b:c.html"] {
                assert_eq!(href_scheme(relative), None, "{relative}");
            }
        }

        /// A link is refused, each with its own reason, when it is absolute
        /// (spelt plainly or percent-encoded), when the viewed file's own
        /// path is absolute or climbs with `..`, and when the root is gone.
        #[test]
        fn a_link_is_refused_for_an_absolute_target_a_bad_base_or_a_missing_root() {
            let root = tempfile::tempdir().unwrap();
            std::fs::write(root.path().join("page.html"), "<p>").unwrap();
            let target = root.path().join("page.html");
            let refused = |reason: &str| LinkResolution::Refused(reason.to_string());

            assert_eq!(
                resolve_artifact_link(root.path(), "doc.md", target.to_str().unwrap()),
                refused("absolute links are not allowed")
            );
            let encoded = target.to_str().unwrap().replace('/', "%2F");
            assert_eq!(
                resolve_artifact_link(root.path(), "doc.md", &encoded),
                refused("absolute links are not allowed")
            );
            let absolute_base = root.path().join("doc.md");
            assert_eq!(
                resolve_artifact_link(root.path(), absolute_base.to_str().unwrap(), "page.html"),
                refused("the viewed file's path must be relative")
            );
            assert_eq!(
                resolve_artifact_link(root.path(), "../doc.md", "page.html"),
                refused("the viewed file's path must not contain `..`")
            );
            assert_eq!(
                resolve_artifact_link(&root.path().join("gone"), "doc.md", "page.html"),
                refused("workspace root not found")
            );
            assert_eq!(
                resolve_artifact_link(root.path(), "doc.md", "page.html"),
                LinkResolution::File(openspec_core::canonicalize(&target).unwrap())
            );
        }

        // ---------------------------------------------- stores that refuse

        /// A draft-visibility switch the settings store refuses to save is
        /// not announced: no list is told to redraw for a change that did
        /// not happen.
        #[test]
        fn a_draft_visibility_that_cannot_be_saved_is_not_announced() {
            let cfg = tempfile::tempdir().unwrap();
            std::fs::create_dir(cfg.path().join("settings.json")).unwrap();
            let svc = AppService::bootstrap(cfg.path().to_path_buf());
            let mut events = svc.subscribe();

            let err = svc
                .set_draft_visibility("github/acme/api", false)
                .unwrap_err();

            assert!(err.contains("will not save over it"), "{err}");
            assert_eq!(emitted(&mut events), []);
        }

        /// A review-progress store that cannot be read refuses the progress
        /// read and the mark, each saying which, and announces nothing.
        #[tokio::test]
        async fn an_unreadable_review_progress_store_refuses_the_read_and_the_mark() {
            let (cfg, svc, io, acme) = serving_acme();
            detail(ask(&svc, &acme, false, false, &io).await);
            std::fs::create_dir(review_store_of(&cfg)).unwrap();
            let read_error = std::fs::read(review_store_of(&cfg)).unwrap_err();
            let mut notices = svc.subscribe_notices();

            assert_eq!(
                svc.review_progress(&acme).unwrap_err(),
                format!("the review progress could not be read: {read_error}")
            );
            assert_eq!(
                svc.set_file_viewed(&acme, "src/lib.rs", true, fake::HEAD, fake::BASE)
                    .unwrap_err(),
                format!("the review progress could not be saved: {read_error}")
            );
            assert_eq!(heard(&mut notices), []);
        }

        /// The PR loading preferences are read from the file each time, and
        /// a file that cannot be read answers the one plain refusal.
        #[tokio::test]
        async fn unreadable_pr_loading_preferences_are_refused() {
            let cfg = tempfile::tempdir().unwrap();
            let svc = AppService::bootstrap(cfg.path().to_path_buf());
            assert!(svc.pr_content_loading().await.is_ok());
            let _ = std::fs::remove_file(cfg.path().join("settings.json"));
            std::fs::create_dir(cfg.path().join("settings.json")).unwrap();

            assert_eq!(
                svc.pr_content_loading().await,
                Err("PR loading preferences could not be read".to_string())
            );
        }

        /// Disabling a row the presentation store refuses to save changes
        /// nothing and says why.
        #[tokio::test]
        async fn a_disabled_flag_that_cannot_be_saved_is_refused() {
            let cfg = tempfile::tempdir().unwrap();
            std::fs::create_dir(cfg.path().join("presentation.json")).unwrap();
            let roots = tempfile::tempdir().unwrap();
            let svc = AppService::bootstrap(cfg.path().to_path_buf());
            let flat = registered_flat_workspace(&svc, roots.path(), "flat");

            let err = svc
                .set_workspace_disabled(flat.clone(), None, true)
                .await
                .unwrap_err();

            assert!(err.ends_with("SpecForge will not save over it"), "{err}");
            let listed = svc.list_workspaces().unwrap();
            assert_eq!(listed.len(), 1);
            assert!(!listed[0].disabled);
        }

        // -------------------------------------- workspaces, files and commits

        /// Registering a folder whose watcher cannot start (a regular file
        /// where `openspec/changes` belongs) still registers it: the failure
        /// is the watcher's, reported, and not the registration's.
        #[tokio::test]
        async fn a_workspace_whose_watcher_cannot_start_is_still_registered() {
            let cfg = tempfile::tempdir().unwrap();
            let roots = tempfile::tempdir().unwrap();
            let svc = AppService::bootstrap(cfg.path().to_path_buf());
            let sick = roots.path().join("sick");
            std::fs::create_dir_all(sick.join("openspec")).unwrap();
            std::fs::write(sick.join("openspec/changes"), "not a directory").unwrap();
            let sick = openspec_core::canonicalize(&sick).unwrap();

            let registered = svc.add_workspace(sick.clone()).await.unwrap();

            assert_eq!(registered.uri, sick);
            let listed = svc.list_workspaces().unwrap();
            assert_eq!(listed.len(), 1);
            assert_eq!(listed[0].uri, sick);
            assert!(svc.changes_for(&sick).is_empty());
        }

        /// A repository identifier that resolves to nothing on disk is an
        /// unregistered repository, exactly as one that exists but was never
        /// registered is.
        #[tokio::test]
        async fn a_repository_path_that_does_not_exist_is_unregistered() {
            let cfg = tempfile::tempdir().unwrap();
            let roots = tempfile::tempdir().unwrap();
            let svc = AppService::bootstrap(cfg.path().to_path_buf());
            register(&svc, &init_openspec_repo(&roots.path().join("repo")));

            assert_eq!(
                svc.commit_graph(roots.path().join("gone/.git"), 10)
                    .await
                    .unwrap_err(),
                "unregistered repository"
            );
        }

        /// An artifact that is not UTF-8 is an error of the read, not a
        /// lossy body.
        #[tokio::test]
        async fn an_artifact_that_is_not_utf8_fails_the_read() {
            let cfg = tempfile::tempdir().unwrap();
            let roots = tempfile::tempdir().unwrap();
            let svc = AppService::bootstrap(cfg.path().to_path_buf());
            let flat = registered_flat_workspace(&svc, roots.path(), "flat");
            let change = flat.join("openspec/changes/add-x");
            std::fs::create_dir_all(&change).unwrap();
            std::fs::write(change.join("proposal.md"), [0xff, 0xfe, b'#']).unwrap();

            let err = svc
                .read_artifact(&flat, "add-x", "proposal", None)
                .await
                .unwrap_err();

            assert!(err.contains("valid UTF-8"), "{err}");
        }

        /// A repository whose index git cannot read: the single-root
        /// listing, asked for exactly that root, fails and says so, while
        /// the union over the repository's worktrees keeps the files of the
        /// worktree that can still be listed.
        #[tokio::test]
        async fn an_unlistable_worktree_fails_its_own_listing_and_not_the_union() {
            let cfg = tempfile::tempdir().unwrap();
            let roots = tempfile::tempdir().unwrap();
            let svc = AppService::bootstrap(cfg.path().to_path_buf());
            let main = init_openspec_repo(&roots.path().join("main"));
            std::fs::write(main.join("main.md"), "# main").unwrap();
            let other = roots.path().join("other");
            git(
                &["worktree", "add", "-b", "other", other.to_str().unwrap()],
                &main,
            );
            let other = openspec_core::canonicalize(&other).unwrap();
            std::fs::write(other.join("healthy.md"), "# healthy").unwrap();
            svc.add_workspace(main.clone()).await.unwrap();
            assert_eq!(
                svc.list_markdown_files(main.clone()).await.unwrap(),
                vec!["main.md".to_string()]
            );

            // A truncated index: `git ls-files` exits with a failure there,
            // and only there — the other worktree has its own index.
            std::fs::write(main.join(".git/index"), "not an index").unwrap();

            assert_eq!(
                svc.list_markdown_files(main.clone()).await.unwrap_err(),
                "failed to list files: git is unavailable or the repository could not be read"
            );
            let rows = svc
                .list_workspace_file_rows(
                    FileScope::Repo {
                        repo_id: sole_repo_id(&svc),
                    },
                    true,
                )
                .await
                .unwrap();
            assert_eq!(
                rows.iter().map(|r| r.path.as_str()).collect::<Vec<_>>(),
                vec!["healthy.md"]
            );
            assert_eq!(rows[0].copies.len(), 1);
            assert_eq!(rows[0].copies[0].worktree_path, other);
        }

        /// An image read of a commit the repository does not hold is an
        /// error, not two absent sides.
        #[tokio::test]
        async fn an_image_read_of_an_unknown_commit_fails() {
            let cfg = tempfile::tempdir().unwrap();
            let roots = tempfile::tempdir().unwrap();
            let svc = AppService::bootstrap(cfg.path().to_path_buf());
            register(&svc, &init_openspec_repo(&roots.path().join("repo")));

            let read = svc
                .commit_file_image(
                    sole_repo_id(&svc),
                    OBJ.to_string(),
                    "icon.png".to_string(),
                    None,
                )
                .await;

            assert!(read.is_err(), "{read:?}");
            let text = svc
                .commit_file_text(
                    sole_repo_id(&svc),
                    OBJ.to_string(),
                    "icon.rs".to_string(),
                    None,
                )
                .await;
            assert!(text.is_err(), "{text:?}");
        }

        /// A flat workspace has no repository to link a pull request to: the
        /// join passes over it and links the repository beside it.
        #[tokio::test]
        async fn pull_request_links_pass_over_a_flat_workspace() {
            let cfg = tempfile::tempdir().unwrap();
            let svc = AppService::bootstrap(cfg.path().to_path_buf());
            let roots = tempfile::tempdir().unwrap();
            let main = init_openspec_repo(&roots.path().join("api"));
            git(
                &["remote", "add", "origin", "git@github.com:acme/app.git"],
                &main,
            );
            git(&["checkout", "-b", "feature"], &main);
            let flat = roots.path().join("flat");
            std::fs::create_dir_all(flat.join("openspec/changes")).unwrap();
            svc.add_workspace(flat).await.unwrap();
            svc.add_workspace(main.clone()).await.unwrap();
            svc.watcher.aggregate_and_emit();
            assert_eq!(svc.workspace_views().len(), 2);

            let url = "https://github.com/acme/app/pull/1";
            svc.github.set(github_listing(&[url], &[]));
            let links = svc.pull_request_links().await;

            assert_eq!(links.pull_requests.len(), 1, "{links:?}");
            assert_eq!(links.pull_requests[0].worktrees.len(), 1);
            assert_eq!(links.pull_requests[0].worktrees[0].worktree_path, main);
            assert_eq!(links.repositories.len(), 1, "{links:?}");
        }

        // ------------------------------------------- the live-transport doors

        /// The public image and content-image reads are the scripted ones
        /// over the live transport, and refuse exactly as they do before
        /// that transport is ever asked: with the provider disabled, with
        /// nothing cached, and for content no cached detail published.
        #[tokio::test]
        async fn the_public_image_reads_refuse_before_any_request() {
            let (_cfg, svc, _io, acme) = serving_images(Github).await;

            assert_eq!(
                svc.pull_request_file_image(&acme, "icons/app.png", PUSHED, fake::BASE)
                    .await,
                PullRequestImageOutcome::Changed
            );
            assert_eq!(
                svc.pull_request_content_image(
                    acme.clone(),
                    "no such digest".to_string(),
                    "https://example.com/image.png".to_string(),
                )
                .await,
                PullRequestContentImageOutcome::Stale
            );
            svc.settings.set_github_enabled(false).unwrap();
            assert_eq!(
                svc.pull_request_file_image(&acme, "icons/app.png", fake::HEAD, fake::BASE)
                    .await,
                image_failed(FileReadFailure::Refused)
            );
        }

        // ------------------------------------------ cancelled blocking work

        /// Runs `future` to completion inside a runtime that has already
        /// shut down, where every `spawn_blocking` is cancelled at once: how
        /// a command still in flight meets the process shutting down.
        fn on_a_stopped_runtime<F: Future>(future: F) -> F::Output {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .build()
                .unwrap();
            let handle = runtime.handle().clone();
            runtime.shutdown_background();
            let _entered = handle.enter();
            let mut future = std::pin::pin!(future);
            let mut context = Context::from_waker(Waker::noop());
            for _ in 0..64 {
                if let Poll::Ready(output) = future.as_mut().poll(&mut context) {
                    return output;
                }
            }
            panic!("the command never settled on a stopped runtime");
        }

        fn cancelled<T: std::fmt::Debug>(outcome: Result<T, String>, command: &str) {
            let err = outcome.expect_err(command);
            assert!(err.contains("cancelled"), "{command}: {err}");
        }

        /// Every command that hands its work to the blocking pool answers
        /// an error when the runtime cancels that work, instead of
        /// panicking the task that awaited it.
        #[test]
        fn a_command_whose_blocking_work_is_cancelled_reports_it() {
            let cfg = tempfile::tempdir().unwrap();
            let roots = tempfile::tempdir().unwrap();
            let svc = AppService::bootstrap(cfg.path().to_path_buf());
            let repo = init_openspec_repo(&roots.path().join("repo"));
            register(&svc, &repo);
            let repo_id = sole_repo_id(&svc);
            let flat = registered_flat_workspace(&svc, roots.path(), "flat");
            let sha = || OBJ.to_string();

            on_a_stopped_runtime(async {
                cancelled(svc.add_workspace(roots.path().join("new")).await, "add");
                cancelled(
                    svc.set_workspace_disabled(flat.clone(), None, true).await,
                    "disable",
                );
                cancelled(
                    svc.list_archived_rows(ArchiveScope::Flat {
                        workspace: flat.clone(),
                    })
                    .await,
                    "archive rows",
                );
                cancelled(
                    svc.archived_artifact_status(&flat, "2026-01-01-add-x")
                        .await,
                    "archive status",
                );
                cancelled(
                    svc.list_markdown_files(flat.clone()).await,
                    "markdown files",
                );
                cancelled(
                    svc.list_workspace_file_rows(
                        FileScope::Flat {
                            workspace: flat.clone(),
                        },
                        true,
                    )
                    .await,
                    "file rows",
                );
                cancelled(
                    svc.read_workspace_file(flat.clone(), "notes.md".to_string())
                        .await,
                    "read file",
                );
                cancelled(
                    svc.watch_document("window", flat.clone(), "notes.md".to_string())
                        .await,
                    "watch",
                );
                cancelled(
                    svc.open_artifact_link(&flat, "notes.md", "page.html").await,
                    "open link",
                );
                cancelled(svc.identity_info().await, "identity");
                cancelled(svc.commit_graph(repo_id.clone(), 10).await, "graph");
                cancelled(svc.commit_detail(repo_id.clone(), sha()).await, "detail");
                cancelled(
                    svc.commit_diff(repo_id.clone(), sha(), "a.rs".to_string(), None)
                        .await,
                    "diff",
                );
                cancelled(
                    svc.commit_file_image(repo_id.clone(), sha(), "a.png".to_string(), None)
                        .await,
                    "image",
                );
                cancelled(
                    svc.commit_file_text(repo_id.clone(), sha(), "a.rs".to_string(), None)
                        .await,
                    "text",
                );
                cancelled(svc.commit_garden().await, "garden");
                cancelled(svc.dashboard().await, "dashboard");
                assert_eq!(
                    svc.pr_content_loading().await,
                    Err("PR loading preferences could not be read".to_string())
                );
                assert_eq!(
                    svc.set_pr_content_loading(PrContentPreference::AutoShowImages, true)
                        .await,
                    Err("PR loading preferences could not be saved".to_string())
                );
                // A release has nothing to answer: it reports and returns.
                svc.unwatch_document("window", flat.clone(), "notes.md".to_string())
                    .await;
            });

            // Nothing the cancelled work would have done was done.
            assert_eq!(svc.list_workspaces().unwrap().len(), 2);
            assert!(!svc.settings.pr_content_loading().unwrap().auto_show_images);
        }

        /// A detail, file, image, text or commits read whose blocking work the
        /// runtime cancelled is a transient failure: a later load asks again.
        #[tokio::test]
        async fn a_cancelled_detail_file_image_text_or_commits_read_is_a_transient_failure() {
            let (_cfg, svc, io, acme) = serving_a_patchless_page().await;
            let sent = io.requests().len();
            assert_eq!(
                on_a_stopped_runtime(load(&svc, &acme, "page.tsx", &io)),
                PullRequestFileOutcome::Failed {
                    reason: FileReadFailure::Transient,
                    until_unix: None,
                }
            );
            assert_eq!(io.requests().len(), sent);

            let (_cfg, svc, io, acme) = serving_images(Github).await;
            let sent = io.requests().len();
            assert_eq!(
                on_a_stopped_runtime(see(&svc, &acme, "icons/app.png", &io)),
                image_failed(FileReadFailure::Transient)
            );
            assert_eq!(io.requests().len(), sent);

            let (_cfg, svc, io, acme) = serving_text(Github).await;
            let sent = io.requests().len();
            assert_eq!(
                on_a_stopped_runtime(read_text(&svc, &acme, "web/app.ts", &io)),
                text_failed(FileReadFailure::Transient)
            );
            assert_eq!(io.requests().len(), sent);
            let (_cfg, svc, io, acme) = serving_commits(Github).await;
            let sent = io.requests().len();
            assert_eq!(
                on_a_stopped_runtime(read_commits(&svc, &acme, &io)),
                commits_failed(FileReadFailure::Transient)
            );
            assert_eq!(io.requests().len(), sent);

            // A detail read too: its flight leaves with nothing in its way.
            let (_cfg, svc, io) =
                serving(Github, vec![listed_pull_request(Github, "acme/api", 42)]);
            let acme = pull_request(Github, "acme", "api", 42);
            assert_eq!(
                on_a_stopped_runtime(ask(&svc, &acme, false, false, &io)),
                PullRequestDetailOutcome::Transient
            );
            assert!(io.requests().is_empty());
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
                state: crate::pull_request_detail::PullRequestState::Open,
                reviewers: Vec::new(),
                awaited_reviewers: Vec::new(),
                awaited_teams: 0,
                omitted_comments: 0,
                omitted_threads: 0,
                provider_viewed: Vec::new(),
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
        async fn pull_request_seen_announces_what_a_write_changed_and_nothing_else() {
            use crate::pull_request_seen::PullRequestSeenChange;
            let cfg = tempfile::tempdir().unwrap();
            let svc = AppService::bootstrap(cfg.path().into());
            let mut notices = svc.subscribe_notices();
            let pair = |key: &str, baseline: &str| (key.to_string(), baseline.to_string());
            assert_eq!(svc.pull_request_seen().unwrap(), Vec::new());

            let first = vec![
                pair("github/acme/api/1", "passing:0,0,0,0,0"),
                pair("github/acme/api/2", "none:0,0,0,0,0"),
            ];
            svc.update_pull_request_seen(&PullRequestSeenUpdate {
                seed: first.clone(),
                ..PullRequestSeenUpdate::default()
            })
            .unwrap();
            assert_eq!(
                heard(&mut notices),
                [ServiceNotice::PullRequestSeenChanged(
                    PullRequestSeenChange {
                        set: first.clone(),
                        remove: Vec::new(),
                    }
                )]
            );
            assert_eq!(svc.pull_request_seen().unwrap(), first);
            assert_eq!(
                AppService::bootstrap(cfg.path().into())
                    .pull_request_seen()
                    .unwrap(),
                first,
                "stored, not only held"
            );

            // A seed of a key that is held, an adoption over a baseline
            // that is not the one held, a pair already stored, one changed,
            // one key gone and one that never was: the notice carries the
            // two that changed anything.
            svc.update_pull_request_seen(&PullRequestSeenUpdate {
                seed: vec![pair("github/acme/api/1", "failing:0,0,0,0,0")],
                adopt: vec![(
                    "github/acme/api/1".to_string(),
                    "pending:0,0,0,0,0".to_string(),
                    "pending:0,0,0,0,0:abc:1:2".to_string(),
                )],
                set: vec![
                    pair("github/acme/api/1", "passing:0,0,0,0,0"),
                    pair("github/acme/api/3", "failing:0,0,0,0,0"),
                ],
                remove: vec![
                    "github/acme/api/2".to_string(),
                    "github/acme/api/9".to_string(),
                ],
            })
            .unwrap();
            assert_eq!(
                heard(&mut notices),
                [ServiceNotice::PullRequestSeenChanged(
                    PullRequestSeenChange {
                        set: vec![pair("github/acme/api/3", "failing:0,0,0,0,0")],
                        remove: vec!["github/acme/api/2".to_string()],
                    }
                )]
            );

            let stored = svc.pull_request_seen().unwrap();
            svc.update_pull_request_seen(&PullRequestSeenUpdate {
                seed: vec![pair("github/acme/api/1", "failing:0,0,0,0,0")],
                set: stored.clone(),
                remove: vec!["github/acme/api/9".to_string()],
                ..PullRequestSeenUpdate::default()
            })
            .unwrap();
            assert!(
                heard(&mut notices).is_empty(),
                "a write that changes nothing announces nothing"
            );

            assert!(svc
                .update_pull_request_seen(&PullRequestSeenUpdate {
                    set: vec![pair("", "none:")],
                    ..PullRequestSeenUpdate::default()
                })
                .is_err());
            assert!(
                heard(&mut notices).is_empty(),
                "a refused write announces nothing"
            );
            assert_eq!(svc.pull_request_seen().unwrap(), stored);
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
        // Bounded by the room left, never by the count reaching the budget:
        // a count that stopped rising would otherwise spin here for ever.
        for _ in limits.spent(READ_AT)..limits.budget() {
            read.request(READ_AT).unwrap();
        }
        assert_eq!(
            limits.spent(READ_AT),
            limits.budget(),
            "the budget is spent"
        );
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
        // Bounded by the room left, never by the count reaching the budget:
        // a count that stopped rising would otherwise spin here for ever.
        for _ in limits.spent(READ_AT)..limits.budget() {
            read.request(READ_AT).unwrap();
        }
        assert_eq!(
            limits.spent(READ_AT),
            limits.budget(),
            "the budget is spent"
        );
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

    // ------------------------------------------------------- file text reads

    async fn read_text(
        svc: &AppService,
        reference: &PullRequestReference,
        path: &str,
        io: &Arc<FakeIo>,
    ) -> PullRequestFileTextOutcome {
        svc.pull_request_file_text_with(reference, path, fake::HEAD, fake::BASE, io.clone())
            .await
    }

    /// A text answer of the version `text`, as served: the wire splits it
    /// into its lines (see `wire_shape.rs`).
    fn text_of(text: &str) -> PullRequestFileTextOutcome {
        PullRequestFileTextOutcome::Text {
            lines: FileLines::new(Arc::from(text)),
        }
    }

    fn text_failed(reason: FileReadFailure) -> PullRequestFileTextOutcome {
        PullRequestFileTextOutcome::Failed {
            reason,
            until_unix: None,
        }
    }

    /// A service listing `provider`'s `acme/api#42`, whose files include
    /// `web/app.ts`, modified, with a CRLF line at the head, read once so its
    /// detail is cached.
    async fn serving_text(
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
            fake::image(
                pushed,
                "web/app.ts",
                "modified",
                Some(b"old\n"),
                Some(b"one\r\ntwo\n"),
            );
            fake::image(
                pushed,
                "web/bin.ts",
                "modified",
                Some(b"a\n"),
                Some(b"a\0b\n"),
            );
        });
        let acme = pull_request(provider, "acme", "api", 42);
        detail(ask(&svc, &acme, false, false, &io).await);
        (cfg, svc, io, acme)
    }

    /// `pull-request-viewer`: *One read serves every expansion of a file*;
    /// `github-pull-requests`: *A file text read sends one contents GET*;
    /// `bitbucket-pull-requests`: *A file text read sends one src GET*: one
    /// request of the new path at the head commit, no compare or merge base,
    /// and nothing for the second ask.
    #[tokio::test]
    async fn a_text_read_sends_one_request_and_then_none() {
        for (provider, request) in [
            (
                Github,
                format!(
                    "GET https://api.github.com/repos/acme/api/contents/web/app.ts?ref={}",
                    fake::HEAD
                ),
            ),
            (
                Bitbucket,
                format!(
                    "GET https://api.bitbucket.org/2.0/repositories/acme/api/src/{}/web/app.ts",
                    fake::HEAD
                ),
            ),
        ] {
            let (_cfg, svc, io, acme) = serving_text(provider).await;
            let sent = io.requests().len();
            let lines = text_of("one\r\ntwo\n");
            assert_eq!(read_text(&svc, &acme, "web/app.ts", &io).await, lines);
            assert_eq!(io.requests()[sent..], [request], "{provider:?}");
            assert_eq!(read_text(&svc, &acme, "web/app.ts", &io).await, lines);
            assert_eq!(io.requests().len(), sent + 1, "{provider:?}");
        }
    }

    /// `commit-graph`: *A binary file is refused*, as a pull request reads
    /// one: refused, and kept nowhere, so a later ask reads again.
    #[tokio::test]
    async fn a_version_that_is_not_text_is_refused_and_not_kept() {
        let (_cfg, svc, io, acme) = serving_text(Github).await;
        let sent = io.requests().len();
        for _ in 0..2 {
            assert_eq!(
                read_text(&svc, &acme, "web/bin.ts", &io).await,
                text_failed(FileReadFailure::Refused)
            );
        }
        assert_eq!(io.requests().len(), sent + 2);
    }

    /// `pull-request-viewer`: *A deleted file has no context to read*.
    #[tokio::test]
    async fn a_deleted_files_text_is_refused_without_a_request() {
        let (cfg, svc, io) = serving(Github, vec![listed_pull_request(Github, "acme/api", 42)]);
        io.push(|pushed| fake::patchless(pushed, "gone.ts", "removed", Some(b"a\n"), None));
        let acme = pull_request(Github, "acme", "api", 42);
        detail(ask(&svc, &acme, false, false, &io).await);
        let sent = io.requests().len();
        assert_eq!(
            read_text(&svc, &acme, "gone.ts", &io).await,
            text_failed(FileReadFailure::Refused)
        );
        assert_eq!(io.requests().len(), sent);
        drop(cfg);
    }

    /// `pull-request-viewer`: *A push since the view's read*: another head,
    /// or a path the detail does not list, answers changed with no request.
    #[tokio::test]
    async fn a_text_read_after_a_push_answers_changed() {
        let (_cfg, svc, io, acme) = serving_text(Bitbucket).await;
        let sent = io.requests().len();
        let pushed = svc
            .pull_request_file_text_with(
                &acme,
                "web/app.ts",
                "5555555555555555555555555555555555555555",
                fake::BASE,
                io.clone(),
            )
            .await;
        assert_eq!(pushed, PullRequestFileTextOutcome::Changed);
        assert_eq!(
            read_text(&svc, &acme, "web/none.ts", &io).await,
            PullRequestFileTextOutcome::Changed
        );
        assert_eq!(io.requests().len(), sent);
    }

    /// The public text read is the scripted one over the live transport, and
    /// refuses exactly as it does before that transport is ever asked: after
    /// a push the view has not read, and with the provider disabled.
    #[tokio::test]
    async fn the_public_text_read_refuses_before_any_request() {
        let (_cfg, svc, _io, acme) = serving_text(Github).await;
        assert_eq!(
            svc.pull_request_file_text(
                &acme,
                "web/app.ts",
                "5555555555555555555555555555555555555555",
                fake::BASE
            )
            .await,
            PullRequestFileTextOutcome::Changed
        );
        svc.settings.set_github_enabled(false).unwrap();
        assert_eq!(
            svc.pull_request_file_text(&acme, "web/app.ts", fake::HEAD, fake::BASE)
                .await,
            text_failed(FileReadFailure::Refused)
        );
    }

    /// `pull-request-viewer`: *Pull-Request File Text Reads*: refused while
    /// the provider is disabled and unavailable for a pull request the
    /// snapshot no longer lists, sending nothing either way.
    #[tokio::test]
    async fn a_disabled_or_unlisted_provider_reads_no_text() {
        let (_cfg, svc, io, acme) = serving_text(Bitbucket).await;
        let sent = io.requests().len();
        list(&svc, Bitbucket, Vec::new());
        assert_eq!(
            read_text(&svc, &acme, "web/app.ts", &io).await,
            text_failed(FileReadFailure::Unavailable)
        );
        svc.settings.set_bitbucket_enabled(false).unwrap();
        assert_eq!(
            read_text(&svc, &acme, "web/app.ts", &io).await,
            text_failed(FileReadFailure::Refused)
        );
        assert_eq!(io.requests().len(), sent);
    }

    /// `pull-request-viewer`: *Credential changes*, for a text read: a
    /// credential saved while its request is out keeps nothing and answers
    /// transient.
    #[tokio::test]
    async fn a_credential_saved_mid_text_read_keeps_nothing() {
        let (_cfg, svc, io, acme) = serving_text(Github).await;
        let saver = svc.clone();
        let sent = io.requests().len();
        io.before_request(move |number| {
            if number == sent + 1 {
                saver.set_github_token("ghp_another".to_string()).unwrap();
            }
        });
        assert_eq!(
            read_text(&svc, &acme, "web/app.ts", &io).await,
            text_failed(FileReadFailure::Transient)
        );
        assert_eq!(
            read_text(&svc, &acme, "web/app.ts", &io).await,
            PullRequestFileTextOutcome::Changed,
            "the save dropped the cached detail"
        );
    }

    /// A text read counts against the budget and is classified as an image
    /// read's version: deferred without a request once the budget is spent,
    /// and on BitBucket a redirect is redirected.
    #[tokio::test]
    async fn a_text_read_is_budgeted_and_classified_as_an_image_read() {
        for provider in [Github, Bitbucket] {
            let (_cfg, svc, io, acme) = serving_text(provider).await;
            match provider {
                Github => spend_budget(&svc.github_limits),
                Bitbucket => spend_budget(&svc.bitbucket_limits),
            }
            let sent = io.requests().len();
            let outcome = read_text(&svc, &acme, "web/app.ts", &io).await;
            assert!(
                matches!(
                    outcome,
                    PullRequestFileTextOutcome::Failed {
                        reason: FileReadFailure::Deferred,
                        until_unix: Some(_),
                    }
                ),
                "{provider:?}: {outcome:?}"
            );
            assert_eq!(io.requests().len(), sent, "{provider:?}");
        }
        let (_cfg, svc, io, acme) = serving_text(Bitbucket).await;
        io.push(|pushed| pushed.contents_status = 302);
        assert_eq!(
            read_text(&svc, &acme, "web/app.ts", &io).await,
            text_failed(FileReadFailure::Redirected)
        );
        let (_cfg, svc, io, acme) = serving_text(Github).await;
        io.withhold_credentials();
        assert_eq!(
            read_text(&svc, &acme, "web/app.ts", &io).await,
            text_failed(FileReadFailure::Unauthenticated)
        );
    }

    // ------------------------------------------------------- attributes reads

    /// The head a push moves every scripted pull request to, in the
    /// attributes tests.
    const ATTRIBUTES_PUSHED: &str = "6666666666666666666666666666666666666666";
    /// The base a retarget moves every scripted pull request to, in the
    /// attributes tests.
    const ATTRIBUTES_RETARGETED: &str = "7777777777777777777777777777777777777777";

    /// A service listing `provider`'s `acme/api#42`, whose files include
    /// `dist/app.js`, with `attributes` as its base's root `.gitattributes`
    /// when given, read once so its detail is cached.
    async fn serving_attributes(
        provider: PullRequestProvider,
        attributes: Option<&'static [u8]>,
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
            fake::image(pushed, "dist/app.js", "added", None, Some(b"x"));
            if let Some(attributes) = attributes {
                let base = pushed.base.clone();
                pushed
                    .versions
                    .push((".gitattributes".to_string(), base, attributes.to_vec()));
            }
        });
        let acme = pull_request(provider, "acme", "api", 42);
        detail(ask(&svc, &acme, false, false, &io).await);
        (cfg, svc, io, acme)
    }

    /// Adds to `pushed`, on both providers, a change of the root
    /// `.gitattributes` with `status` (`added`, `modified` or `removed`): an
    /// added or modified one's new version holds `line`, the pull request's
    /// own attributes, which must decide nothing.
    fn change_gitattributes(pushed: &mut fake::Pushed, status: &str, line: &str) {
        let (header, old, new, hunk) = match status {
            "added" => (
                "new file mode 100644\n",
                "/dev/null",
                "b/.gitattributes",
                format!("@@ -0,0 +1 @@\n+{line}"),
            ),
            "removed" => (
                "deleted file mode 100644\n",
                "a/.gitattributes",
                "/dev/null",
                "@@ -1 +0,0 @@\n-*.png binary".to_string(),
            ),
            _ => (
                "",
                "a/.gitattributes",
                "b/.gitattributes",
                format!("@@ -1 +1 @@\n-*.png binary\n+{line}"),
            ),
        };
        if let Some(files) = pushed.github_files.as_array_mut() {
            files.push(serde_json::json!({
                "filename": ".gitattributes", "status": status, "additions": 1,
                "deletions": 1, "sha": "sha-attributes", "patch": hunk,
            }));
        }
        let section = format!(
            "diff --git a/.gitattributes b/.gitattributes\n{header}--- {old}\n+++ {new}\n{hunk}\n"
        );
        pushed.bitbucket_diff.extend_from_slice(section.as_bytes());
    }

    /// The state of every file in `progress`, by path, and whether it is
    /// generated.
    fn states(
        progress: &ReviewProgress,
    ) -> std::collections::BTreeMap<String, (FileReviewState, bool)> {
        progress
            .files
            .iter()
            .map(|file| (file.path.clone(), (file.state, file.generated)))
            .collect()
    }

    /// The progress of `reference` over `io`, and whether that ask started
    /// an attributes read, awaited to its answer.
    async fn learn(
        svc: &AppService,
        reference: &PullRequestReference,
        io: &Arc<FakeIo>,
    ) -> (ReviewProgress, Option<bool>) {
        let (progress, learning) = svc
            .review_progress_with(reference, Some(io.clone() as Arc<dyn DetailIo>))
            .unwrap();
        let learnt = match learning {
            Some(task) => Some(task.await.unwrap()),
            None => None,
        };
        (progress, learnt)
    }

    /// `dist/app.js`'s state in `progress`, and whether it is generated.
    fn dist(progress: &ReviewProgress) -> (FileReviewState, bool) {
        let file = progress
            .files
            .iter()
            .find(|file| file.path == "dist/app.js")
            .expect("dist/app.js is a file of the detail");
        (file.state, file.generated)
    }

    /// `pull-request-viewer`: *A generated file is counted and collapsed* and *The
    /// attributes are read once*; `github-pull-requests` and
    /// `bitbucket-pull-requests`, for an attributes read: the first progress
    /// ask sends one GET of the root `.gitattributes` at the base, answers
    /// before it lands, and once it lands `review-progress-changed` is raised
    /// and `dist/app.js` is flagged generated, still unviewed and counted,
    /// never skipped. Later asks send nothing.
    #[tokio::test]
    async fn the_first_progress_ask_reads_the_attributes_once_and_flags_generated_files() {
        for (provider, request) in [
            (
                Github,
                format!(
                    "GET https://api.github.com/repos/acme/api/contents/.gitattributes?ref={}",
                    fake::BASE
                ),
            ),
            (
                Bitbucket,
                format!(
                    "GET https://api.bitbucket.org/2.0/repositories/acme/api/src/{}/.gitattributes",
                    fake::BASE
                ),
            ),
        ] {
            let (_cfg, svc, io, acme) =
                serving_attributes(provider, Some(b"dist/** linguist-generated\n")).await;
            let mut notices = svc.subscribe_notices();
            let sent = io.requests().len();
            let (before, learnt) = learn(&svc, &acme, &io).await;
            assert_eq!(
                dist(&before),
                (FileReviewState::Unviewed, false),
                "{provider:?}"
            );
            assert_eq!(learnt, Some(true), "{provider:?}");
            assert_eq!(io.requests()[sent..], [request], "{provider:?}");
            assert_eq!(
                heard(&mut notices),
                [ServiceNotice::ReviewProgressChanged(acme.clone())],
                "{provider:?}"
            );
            for _ in 0..2 {
                let (after, learnt) = learn(&svc, &acme, &io).await;
                assert_eq!(
                    dist(&after),
                    (FileReviewState::Unviewed, true),
                    "{provider:?}"
                );
                assert_eq!(
                    (after.skipped, after.total),
                    (before.skipped, before.total),
                    "{provider:?}: counted as before"
                );
                assert_eq!(learnt, None, "{provider:?}");
            }
            assert_eq!(io.requests().len(), sent + 1, "{provider:?}");
            // The public read answers from the cache, and so sends nothing.
            assert!(dist(&svc.review_progress(&acme).unwrap()).1);
            assert_eq!(io.requests().len(), sent + 1, "{provider:?}");
        }
    }

    /// `pull-request-viewer`: *No .gitattributes*: a 404 leaves nothing
    /// generated and the progress unchanged, raises nothing, and is not read
    /// again; and so does a file that marks nothing generated.
    #[tokio::test]
    async fn no_gitattributes_leaves_progress_unchanged_and_is_not_read_again() {
        for attributes in [None, Some(&b"*.png binary\n"[..])] {
            for provider in [Github, Bitbucket] {
                let (_cfg, svc, io, acme) = serving_attributes(provider, attributes).await;
                let mut notices = svc.subscribe_notices();
                let sent = io.requests().len();
                let (before, learnt) = learn(&svc, &acme, &io).await;
                assert_eq!(learnt, Some(false), "{provider:?}");
                let (after, learnt) = learn(&svc, &acme, &io).await;
                assert_eq!(learnt, None, "{provider:?}");
                assert_eq!(after, before, "{provider:?}");
                assert_eq!(dist(&after), (FileReviewState::Unviewed, false));
                assert_eq!(io.requests().len(), sent + 1, "{provider:?}");
                assert!(heard(&mut notices).is_empty(), "{provider:?}");
            }
        }
    }

    /// `pull-request-viewer`: *Generated Files Are Collapsed*: a failed read —
    /// a server error, a BitBucket redirect never followed, a version that is
    /// not text — leaves nothing generated and sends nothing more until the
    /// next detail read. Each detail read, a re-read of the same commits
    /// included, allows one retry: one that fails again sends nothing more,
    /// and one that succeeds learns the file.
    #[tokio::test]
    async fn a_failed_read_is_retried_once_after_each_detail_read() {
        type Failure = (PullRequestProvider, fn(&mut fake::Pushed));
        let failures: [Failure; 4] = [
            (Github, |pushed| pushed.contents_status = 500),
            (Bitbucket, |pushed| pushed.contents_status = 302),
            (Bitbucket, |pushed| pushed.contents_status = 500),
            (Github, |pushed| {
                for version in &mut pushed.versions {
                    version.2 = b"dist/** linguist-generated\0".to_vec();
                }
            }),
        ];
        for (provider, fail) in failures {
            let (_cfg, svc, io, acme) =
                serving_attributes(provider, Some(b"dist/** linguist-generated\n")).await;
            io.push(fail);
            let mut notices = svc.subscribe_notices();
            let sent = io.requests().len();
            assert_eq!(learn(&svc, &acme, &io).await.1, Some(false), "{provider:?}");
            let (progress, learnt) = learn(&svc, &acme, &io).await;
            assert_eq!(learnt, None, "{provider:?}");
            assert_eq!(dist(&progress), (FileReviewState::Unviewed, false));
            assert_eq!(io.requests().len(), sent + 1, "{provider:?}");
            assert!(heard(&mut notices).is_empty(), "{provider:?}");

            // A re-read of the same commits allows one retry, which fails
            // again and sends nothing more.
            detail(ask(&svc, &acme, true, false, &io).await);
            let sent = io.requests().len();
            assert_eq!(learn(&svc, &acme, &io).await.1, Some(false), "{provider:?}");
            assert_eq!(learn(&svc, &acme, &io).await.1, None, "{provider:?}");
            assert_eq!(io.requests().len(), sent + 1, "{provider:?}");

            // The next one's retry succeeds.
            io.push(|pushed| {
                pushed.contents_status = 200;
                let base = pushed.base.clone();
                pushed.versions = vec![(
                    ".gitattributes".to_string(),
                    base,
                    b"dist/** linguist-generated\n".to_vec(),
                )];
            });
            io.set_now(READ_AT + 120);
            detail(ask(&svc, &acme, true, false, &io).await);
            let sent = io.requests().len();
            assert_eq!(learn(&svc, &acme, &io).await.1, Some(true), "{provider:?}");
            assert_eq!(io.requests().len(), sent + 1, "{provider:?}");
            assert_eq!(
                dist(&learn(&svc, &acme, &io).await.0),
                (FileReviewState::Unviewed, true),
                "{provider:?}"
            );
            assert_eq!(io.requests().len(), sent + 1, "{provider:?}");
        }
    }

    /// `pull-request-viewer`: *A pull request cannot skip its own files*,
    /// on both providers: the base has no `.gitattributes` and the pull
    /// request adds one marking `src/**` generated. The one attributes read
    /// names the base, answers 404, and nothing is generated: every changed
    /// file under `src/` stays to be viewed.
    #[tokio::test]
    async fn a_pull_request_adding_gitattributes_skips_nothing() {
        for provider in [Github, Bitbucket] {
            let (_cfg, svc, io) = serving(
                provider,
                vec![listed_pull_request(provider, "acme/api", 42)],
            );
            io.push(|pushed| {
                fake::image(pushed, "src/app.rs", "added", None, Some(b"x"));
                fake::image(pushed, "src/lib/mod.rs", "modified", Some(b"x"), Some(b"y"));
                change_gitattributes(pushed, "added", "src/** linguist-generated");
                // The head holds the pull request's file; only the base is
                // ever read.
                let head = pushed.head.clone();
                pushed.versions.push((
                    ".gitattributes".to_string(),
                    head,
                    b"src/** linguist-generated\n".to_vec(),
                ));
            });
            let acme = pull_request(provider, "acme", "api", 42);
            detail(ask(&svc, &acme, false, false, &io).await);
            let sent = io.requests().len();
            let mut notices = svc.subscribe_notices();
            assert_eq!(learn(&svc, &acme, &io).await.1, Some(false), "{provider:?}");
            let request = match provider {
                Github => format!(
                    "GET https://api.github.com/repos/acme/api/contents/.gitattributes?ref={}",
                    fake::BASE
                ),
                Bitbucket => format!(
                    "GET https://api.bitbucket.org/2.0/repositories/acme/api/src/{}/.gitattributes",
                    fake::BASE
                ),
            };
            assert_eq!(io.requests()[sent..], [request], "{provider:?}");
            assert!(heard(&mut notices).is_empty(), "{provider:?}");
            let (progress, _) = learn(&svc, &acme, &io).await;
            let states = states(&progress);
            for path in ["src/app.rs", "src/lib/mod.rs", ".gitattributes"] {
                assert_eq!(
                    states.get(path),
                    Some(&(FileReviewState::Unviewed, false)),
                    "{provider:?} {path}"
                );
            }
            assert_eq!(progress.skipped, 0, "{provider:?}");
        }
    }

    /// `pull-request-viewer`: *Generated Files Are Collapsed*, on both
    /// providers: a pull request that modifies or deletes `.gitattributes`
    /// still follows the base's, whatever its own version says.
    #[tokio::test]
    async fn a_pull_request_changing_gitattributes_follows_the_bases() {
        for provider in [Github, Bitbucket] {
            for status in ["modified", "removed"] {
                let (_cfg, svc, io) = serving(
                    provider,
                    vec![listed_pull_request(provider, "acme/api", 42)],
                );
                io.push(|pushed| {
                    fake::image(pushed, "dist/app.js", "added", None, Some(b"x"));
                    fake::image(pushed, "src/app.rs", "added", None, Some(b"x"));
                    change_gitattributes(pushed, status, "src/** linguist-generated");
                    let base = pushed.base.clone();
                    pushed.versions.push((
                        ".gitattributes".to_string(),
                        base,
                        b"dist/** linguist-generated\n".to_vec(),
                    ));
                });
                let acme = pull_request(provider, "acme", "api", 42);
                detail(ask(&svc, &acme, false, false, &io).await);
                assert_eq!(learn(&svc, &acme, &io).await.1, Some(true), "{provider:?}");
                let states = states(&learn(&svc, &acme, &io).await.0);
                assert_eq!(
                    states.get("dist/app.js"),
                    Some(&(FileReviewState::Unviewed, true)),
                    "{provider:?} {status}"
                );
                assert_eq!(
                    states.get("src/app.rs"),
                    Some(&(FileReviewState::Unviewed, false)),
                    "{provider:?} {status}"
                );
            }
        }
    }

    /// `pull-request-viewer`: *.gitattributes is never generated*: with the
    /// base's `* linguist-generated`, every changed file but `.gitattributes`
    /// is flagged generated.
    #[tokio::test]
    async fn gitattributes_itself_is_never_generated() {
        let (_cfg, svc, io) = serving(Github, vec![listed_pull_request(Github, "acme/api", 42)]);
        io.push(|pushed| {
            fake::image(pushed, "dist/app.js", "added", None, Some(b"x"));
            change_gitattributes(pushed, "modified", "*.png binary");
            let base = pushed.base.clone();
            pushed.versions.push((
                ".gitattributes".to_string(),
                base,
                b"* linguist-generated\n".to_vec(),
            ));
        });
        let acme = pull_request(Github, "acme", "api", 42);
        detail(ask(&svc, &acme, false, false, &io).await);
        assert_eq!(learn(&svc, &acme, &io).await.1, Some(true));
        let states = states(&learn(&svc, &acme, &io).await.0);
        assert_eq!(
            states.get(".gitattributes"),
            Some(&(FileReviewState::Unviewed, false))
        );
        assert_eq!(
            states.get("dist/app.js"),
            Some(&(FileReviewState::Unviewed, true))
        );
    }

    /// `pull-request-viewer`: *A generated file is counted and collapsed*: a generated
    /// file is marked as any file is, counts among the files viewed, and a
    /// mark or an unmark includes nothing, since nothing skips it.
    #[tokio::test]
    async fn a_generated_file_is_marked_and_counted_as_any_file() {
        let (_cfg, svc, io, acme) =
            serving_attributes(Github, Some(b"dist/** linguist-generated\n")).await;
        assert_eq!(learn(&svc, &acme, &io).await.1, Some(true));
        let before = learn(&svc, &acme, &io).await.0;
        svc.set_file_viewed(&acme, "dist/app.js", true, fake::HEAD, fake::BASE)
            .unwrap();
        let viewed = learn(&svc, &acme, &io).await.0;
        assert_eq!(dist(&viewed), (FileReviewState::Viewed, true));
        assert_eq!(
            (viewed.viewed, viewed.skipped, viewed.total),
            (before.viewed + 1, 0, before.total)
        );
        svc.set_file_viewed(&acme, "dist/app.js", false, fake::HEAD, fake::BASE)
            .unwrap();
        let file = progress_of(&svc, &acme, "dist/app.js");
        assert_eq!(
            (file.state, file.included, file.generated),
            (FileReviewState::Unviewed, false, true)
        );
    }

    /// The generated paths are matched once per detail: a later progress
    /// ask, or a mark, takes the kept set rather than matching again.
    #[tokio::test]
    async fn a_later_progress_ask_does_not_match_again() {
        let (_cfg, svc, io, acme) =
            serving_attributes(Github, Some(b"dist/** linguist-generated\n")).await;
        assert_eq!(learn(&svc, &acme, &io).await.1, Some(true));
        let kept = |svc: &AppService| match svc.pull_request_details.generated_step(&acme.key()) {
            Some((GeneratedStep::Known(generated), _)) => generated,
            other => panic!("not kept: {other:?}"),
        };
        learn(&svc, &acme, &io).await;
        let first = kept(&svc);
        assert_eq!(*first, BTreeSet::from(["dist/app.js".to_string()]));
        learn(&svc, &acme, &io).await;
        svc.set_file_viewed(&acme, "dist/app.js", true, fake::HEAD, fake::BASE)
            .unwrap();
        assert!(Arc::ptr_eq(&first, &kept(&svc)));
    }

    /// The attributes are kept per base commit: a push keeps them and sends
    /// nothing, and a retarget reads the new base's, on both providers.
    #[tokio::test]
    async fn the_attributes_are_kept_per_base_commit() {
        for provider in [Github, Bitbucket] {
            let (_cfg, svc, io, acme) =
                serving_attributes(provider, Some(b"dist/** linguist-generated\n")).await;
            assert_eq!(learn(&svc, &acme, &io).await.1, Some(true), "{provider:?}");
            io.push(|pushed| pushed.head = ATTRIBUTES_PUSHED.to_string());
            read_after_push(&svc, &acme, &io, READ_AT + 60).await;
            let sent = io.requests().len();
            let (progress, learnt) = learn(&svc, &acme, &io).await;
            assert_eq!(learnt, None, "{provider:?}: a push keeps the base's");
            assert_eq!(io.requests().len(), sent, "{provider:?}");
            assert_eq!(
                dist(&progress),
                (FileReviewState::Unviewed, true),
                "{provider:?}"
            );

            io.push(|pushed| pushed.base = ATTRIBUTES_RETARGETED.to_string());
            read_after_push(&svc, &acme, &io, READ_AT + 120).await;
            let sent = io.requests().len();
            let (_, learnt) = learn(&svc, &acme, &io).await;
            assert_eq!(learnt, Some(false), "{provider:?}: no file at the new base");
            let request = match provider {
                Github => format!(
                    "GET https://api.github.com/repos/acme/api/contents/.gitattributes?ref={ATTRIBUTES_RETARGETED}"
                ),
                Bitbucket => format!(
                    "GET https://api.bitbucket.org/2.0/repositories/acme/api/src/{ATTRIBUTES_RETARGETED}/.gitattributes"
                ),
            };
            assert_eq!(io.requests()[sent..], [request], "{provider:?}");
            assert_eq!(
                dist(&learn(&svc, &acme, &io).await.0),
                (FileReviewState::Unviewed, false),
                "{provider:?}"
            );
        }
    }

    /// `github-pull-requests` and `bitbucket-pull-requests`: *No request
    /// while disabled* and *A pull request outside the snapshot is not
    /// read*, for an attributes read: an unlisted pull request starts no
    /// read and sends nothing, and a disabled provider refuses progress
    /// itself; a spent budget defers the read, sending nothing.
    #[tokio::test]
    async fn an_attributes_read_goes_only_to_a_listed_enabled_budgeted_pull_request() {
        for provider in [Github, Bitbucket] {
            let (_cfg, svc, io, acme) =
                serving_attributes(provider, Some(b"dist/** linguist-generated\n")).await;
            let sent = io.requests().len();
            list(&svc, provider, Vec::new());
            assert_eq!(learn(&svc, &acme, &io).await.1, None, "{provider:?}");
            match provider {
                Github => svc.settings.set_github_enabled(false),
                Bitbucket => svc.settings.set_bitbucket_enabled(false),
            }
            .unwrap();
            assert!(svc
                .review_progress_with(&acme, Some(io.clone() as Arc<dyn DetailIo>))
                .is_err());
            assert_eq!(io.requests().len(), sent, "{provider:?}");

            let (_cfg, svc, io, acme) =
                serving_attributes(provider, Some(b"dist/** linguist-generated\n")).await;
            match provider {
                Github => spend_budget(&svc.github_limits),
                Bitbucket => spend_budget(&svc.bitbucket_limits),
            }
            let sent = io.requests().len();
            assert_eq!(learn(&svc, &acme, &io).await.1, Some(false), "{provider:?}");
            assert_eq!(io.requests().len(), sent, "{provider:?}");
        }
    }

    /// *Credential changes*, for an attributes read: a provider disabled
    /// while its request is out keeps nothing, and a read whose detail has
    /// learnt its attributes since it was asked sends nothing.
    #[tokio::test]
    async fn an_attributes_read_keeps_nothing_across_a_change_and_never_reads_twice() {
        let (_cfg, svc, io, acme) =
            serving_attributes(Github, Some(b"dist/** linguist-generated\n")).await;
        let saver = svc.clone();
        let sent = io.requests().len();
        io.before_request(move |number| {
            if number == sent + 1 {
                saver.settings.set_github_enabled(false).unwrap();
            }
        });
        assert_eq!(learn(&svc, &acme, &io).await.1, Some(false));
        assert_eq!(io.requests().len(), sent + 1);

        let (_cfg, svc, io, acme) =
            serving_attributes(Github, Some(b"dist/** linguist-generated\n")).await;
        let (step, fetch) = svc
            .pull_request_details
            .generated_step(&acme.key())
            .unwrap();
        assert!(
            matches!(step, GeneratedStep::Unknown { read: true }),
            "nothing learnt yet"
        );
        assert_eq!(learn(&svc, &acme, &io).await.1, Some(true));
        let sent = io.requests().len();
        assert!(!read_pull_request_attributes(
            &svc.read_context(),
            &acme,
            &fetch,
            &*io
        ));
        assert_eq!(io.requests().len(), sent);
    }

    /// A progress ask off a runtime, as from a plain thread, starts no read.
    #[test]
    fn a_progress_ask_off_a_runtime_starts_no_read() {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let (_cfg, svc, io, acme) = runtime.block_on(serving_attributes(
            Github,
            Some(b"dist/** linguist-generated\n"),
        ));
        let sent = io.requests().len();
        let (_, learning) = svc
            .review_progress_with(&acme, Some(io.clone() as Arc<dyn DetailIo>))
            .unwrap();
        assert!(learning.is_none());
        assert_eq!(io.requests().len(), sent);
    }

    // ------------------------------------------------------- commits reads

    async fn read_commits(
        svc: &AppService,
        reference: &PullRequestReference,
        io: &Arc<FakeIo>,
    ) -> PullRequestCommitsOutcome {
        svc.pull_request_commits_with(reference, fake::HEAD, fake::BASE, io.clone())
            .await
    }

    fn commits_failed(reason: FileReadFailure) -> PullRequestCommitsOutcome {
        PullRequestCommitsOutcome::Failed {
            reason,
            until_unix: None,
        }
    }

    /// A service listing `provider`'s `acme/api#42`, read once so its detail
    /// is cached.
    async fn serving_commits(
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
        let acme = pull_request(provider, "acme", "api", 42);
        detail(ask(&svc, &acme, false, false, &io).await);
        (cfg, svc, io, acme)
    }

    /// The ids of the commits an outcome lists, in its order, and its total.
    fn listed(outcome: &PullRequestCommitsOutcome) -> (Vec<&str>, Option<u32>) {
        let PullRequestCommitsOutcome::Commits { commits, total } = outcome else {
            panic!("expected commits, got {outcome:?}");
        };
        (
            commits.iter().map(|commit| commit.id.as_str()).collect(),
            *total,
        )
    }

    /// `pull-request-viewer`: *Pull-Request Commit Reads*;
    /// `github-pull-requests`: *A commits read stays on the API host*;
    /// `bitbucket-pull-requests`: *A commits read follows only a checked
    /// payload link*: one request, newest first, and none for the second ask.
    #[tokio::test]
    async fn a_commits_read_sends_one_request_and_then_none() {
        for (provider, request) in [
            (Github, "POST https://api.github.com/graphql {".to_string()),
            (Bitbucket, format!("GET {}?pagelen=50", fake::COMMITS_LINK)),
        ] {
            let (_cfg, svc, io, acme) = serving_commits(provider).await;
            let sent = io.requests().len();
            let outcome = read_commits(&svc, &acme, &io).await;
            assert_eq!(
                listed(&outcome),
                (vec![fake::HEAD, fake::FIRST_COMMIT], Some(2)),
                "{provider:?}"
            );
            let requests = io.requests();
            assert_eq!(requests.len(), sent + 1, "{provider:?}");
            assert!(
                requests[sent].starts_with(&request),
                "{provider:?}: {}",
                requests[sent]
            );
            if provider == Github {
                assert!(requests[sent].contains("SpecForgePullRequestCommits"));
            }
            assert_eq!(read_commits(&svc, &acme, &io).await, outcome);
            assert_eq!(io.requests().len(), sent + 1, "{provider:?}");
        }
    }

    /// A push between the view's read and the rail's: the provider lists the
    /// commits as they are now, without the head the view rendered, so the
    /// read answers changed and keeps nothing; the next ask reads again.
    #[tokio::test]
    async fn commits_without_the_rendered_head_answer_changed_and_are_not_kept() {
        for provider in [Github, Bitbucket] {
            let (_cfg, svc, io, acme) = serving_commits(provider).await;
            io.push(|pushed| {
                pushed.commits = vec![
                    (
                        fake::FIRST_COMMIT.to_string(),
                        "Start the queue".to_string(),
                    ),
                    (
                        "5555555555555555555555555555555555555555".to_string(),
                        "Pushed since".to_string(),
                    ),
                ];
            });
            let sent = io.requests().len();
            assert_eq!(
                read_commits(&svc, &acme, &io).await,
                PullRequestCommitsOutcome::Changed,
                "{provider:?}"
            );
            assert_eq!(
                read_commits(&svc, &acme, &io).await,
                PullRequestCommitsOutcome::Changed,
                "{provider:?}: nothing was kept, so it asks again"
            );
            assert_eq!(io.requests().len(), sent + 2, "{provider:?}");
        }
    }

    /// `bitbucket-pull-requests`: *A commits read follows only a checked
    /// payload link*: a payload naming no commits link, or one off the API,
    /// sends nothing and answers unavailable.
    #[tokio::test]
    async fn a_bitbucket_payload_without_a_followable_commits_link_reads_nothing() {
        for link in [
            None,
            Some("https://evil.example/2.0/repositories/acme/api/pullrequests/42/commits"),
        ] {
            let (cfg, svc, io) = serving(
                Bitbucket,
                vec![listed_pull_request(Bitbucket, "acme/api", 42)],
            );
            io.push(|pushed| pushed.bitbucket_commits_link = link.map(str::to_string));
            let acme = pull_request(Bitbucket, "acme", "api", 42);
            detail(ask(&svc, &acme, false, false, &io).await);
            let sent = io.requests().len();
            assert_eq!(
                read_commits(&svc, &acme, &io).await,
                commits_failed(FileReadFailure::Unavailable),
                "{link:?}"
            );
            assert_eq!(io.requests().len(), sent, "{link:?}");
            drop(cfg);
        }
    }

    /// `pull-request-viewer`: *A push since the view's read*, for commits:
    /// another head or base, or nothing cached, answers changed with no
    /// request.
    #[tokio::test]
    async fn a_commits_read_after_a_push_answers_changed() {
        let (_cfg, svc, io, acme) = serving_commits(Github).await;
        let sent = io.requests().len();
        for (head, base) in [
            ("5555555555555555555555555555555555555555", fake::BASE),
            (fake::HEAD, "5555555555555555555555555555555555555555"),
        ] {
            assert_eq!(
                svc.pull_request_commits_with(&acme, head, base, io.clone())
                    .await,
                PullRequestCommitsOutcome::Changed
            );
        }
        let other = pull_request(Github, "acme", "api", 7);
        assert_eq!(
            read_commits(&svc, &other, &io).await,
            PullRequestCommitsOutcome::Changed
        );
        assert_eq!(io.requests().len(), sent);
    }

    /// The public commits read is the scripted one over the live transport,
    /// and refuses exactly as it does before that transport is ever asked.
    #[tokio::test]
    async fn the_public_commits_read_refuses_before_any_request() {
        let (_cfg, svc, _io, acme) = serving_commits(Github).await;
        assert_eq!(
            svc.pull_request_commits(
                &acme,
                "5555555555555555555555555555555555555555",
                fake::BASE
            )
            .await,
            PullRequestCommitsOutcome::Changed
        );
        svc.settings.set_github_enabled(false).unwrap();
        assert_eq!(
            svc.pull_request_commits(&acme, fake::HEAD, fake::BASE)
                .await,
            commits_failed(FileReadFailure::Refused)
        );
    }

    /// `pull-request-viewer`: *Pull-Request Commit Reads*: refused while the
    /// provider is disabled and unavailable for a pull request the snapshot
    /// no longer lists, sending nothing either way.
    #[tokio::test]
    async fn a_disabled_or_unlisted_provider_reads_no_commits() {
        for provider in [Github, Bitbucket] {
            let (_cfg, svc, io, acme) = serving_commits(provider).await;
            let sent = io.requests().len();
            list(&svc, provider, Vec::new());
            assert_eq!(
                read_commits(&svc, &acme, &io).await,
                commits_failed(FileReadFailure::Unavailable)
            );
            match provider {
                Github => svc.settings.set_github_enabled(false).unwrap(),
                Bitbucket => svc.settings.set_bitbucket_enabled(false).unwrap(),
            }
            assert_eq!(
                read_commits(&svc, &acme, &io).await,
                commits_failed(FileReadFailure::Refused)
            );
            assert_eq!(io.requests().len(), sent, "{provider:?}");
        }
    }

    /// A commits read goes to the pull request as its row spells it, not as
    /// the ask does.
    #[tokio::test]
    async fn a_commits_read_names_the_pull_request_as_its_row_does() {
        let (_cfg, svc, io, _acme) = serving_commits(Github).await;
        let shouted = pull_request(Github, "ACME", "Api", 42);
        let sent = io.requests().len();
        listed(&read_commits(&svc, &shouted, &io).await);
        assert!(
            io.requests()[sent]
                .contains(r#""variables":{"name":"api","number":42,"owner":"acme"}"#),
            "{}",
            io.requests()[sent]
        );
    }

    /// `pull-request-viewer`: *Credential changes*, for a commits read: a
    /// credential saved while its request is out keeps nothing and answers
    /// transient.
    #[tokio::test]
    async fn a_credential_saved_mid_commits_read_keeps_nothing() {
        let (_cfg, svc, io, acme) = serving_commits(Github).await;
        let saver = svc.clone();
        let sent = io.requests().len();
        io.before_request(move |number| {
            if number == sent + 1 {
                saver.set_github_token("ghp_another".to_string()).unwrap();
            }
        });
        assert_eq!(
            read_commits(&svc, &acme, &io).await,
            commits_failed(FileReadFailure::Transient)
        );
        assert_eq!(
            read_commits(&svc, &acme, &io).await,
            PullRequestCommitsOutcome::Changed,
            "the save dropped the cached detail"
        );
    }

    /// A commits read counts against the detail budget and is classified as
    /// a detail read: deferred without a request once the budget is spent,
    /// unavailable on a BitBucket redirect, and unauthenticated with no
    /// credential.
    #[tokio::test]
    async fn a_commits_read_is_budgeted_and_classified_as_a_detail_read() {
        for provider in [Github, Bitbucket] {
            let (_cfg, svc, io, acme) = serving_commits(provider).await;
            match provider {
                Github => spend_budget(&svc.github_limits),
                Bitbucket => spend_budget(&svc.bitbucket_limits),
            }
            let sent = io.requests().len();
            let outcome = read_commits(&svc, &acme, &io).await;
            assert!(
                matches!(
                    outcome,
                    PullRequestCommitsOutcome::Failed {
                        reason: FileReadFailure::Deferred,
                        until_unix: Some(_),
                    }
                ),
                "{provider:?}: {outcome:?}"
            );
            assert_eq!(io.requests().len(), sent, "{provider:?}");
        }
        let (_cfg, svc, io, acme) = serving_commits(Bitbucket).await;
        io.push(|pushed| pushed.commits_status = 302);
        assert_eq!(
            read_commits(&svc, &acme, &io).await,
            commits_failed(FileReadFailure::Unavailable)
        );
        let (_cfg, svc, io, acme) = serving_commits(Bitbucket).await;
        io.withhold_credentials();
        assert_eq!(
            read_commits(&svc, &acme, &io).await,
            commits_failed(FileReadFailure::Unauthenticated)
        );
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
        assert_eq!(cap, 5_242_880, "five mebibytes");
        std::fs::write(ws.join("at-cap.md"), "a".repeat(cap)).unwrap();
        std::fs::write(ws.join("over-cap.md"), "a".repeat(cap + 1)).unwrap();
        let ws = openspec_core::canonicalize(&ws).unwrap();
        register(&svc, &ws);

        assert_eq!(
            svc.read_workspace_file(ws.clone(), "at-cap.md".to_string())
                .await
                .unwrap(),
            WorkspacePreview::Markdown {
                body: "a".repeat(cap)
            }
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
            authorise_action, CommitBasis, ReviewCapabilityName, RowProvenance, SnapshotRow,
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
                head_commit: None,
                commits: None,
                comments: None,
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
                    state: crate::pull_request_detail::PullRequestState::Open,
                    reviewers: Vec::new(),
                    awaited_reviewers: Vec::new(),
                    awaited_teams: 0,
                    omitted_comments: 0,
                    omitted_threads: 0,
                    provider_viewed: Vec::new(),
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
            let granted = authorise_action(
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
                    review_requested: Vec::new(),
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

            // A review-requested row trusts through its author's id, so the
            // gate can tell the actor from the author.
            let review_context = BitbucketCredential::new(
                "ada".to_string(),
                "ATBB_tok".to_string(),
                CredentialSource::Secure,
            )
            .context()
            .clone();
            svc.bitbucket.adopt(
                BitbucketPullRequestsState {
                    review_requested: vec![row(8)],
                    status: PullRequestsStatus::Ok,
                    stale: false,
                    fetched_at_unix: Some(1_000),
                    pull_requests: vec![row(7)],
                    skipped_workspaces: Vec::new(),
                    reason: None,
                },
                Some(review_context),
                Some(crate::bitbucket::BitbucketActorIdentity::of_uuid(
                    "bb-uuid-1",
                )),
                vec![crate::bitbucket::ReviewAuthor::of_uuid(
                    "acme/api",
                    8,
                    "bb-uuid-2",
                )],
            );
            let review_reference = PullRequestReference {
                number: 8,
                ..bitbucket_reference
            };
            let state = svc.review_authorisation_state(&review_reference);
            assert_eq!(
                state.snapshot.unwrap().row,
                Some(SnapshotRow::Trusted {
                    provenance: RowProvenance::ReviewRequested,
                    author: Some("bb-uuid-2".to_string()),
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
            use crate::review_actions::authorise_action as authorise;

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

    /// What the review-action tests share: one listed GitHub pull request
    /// with a cached detail read under the current credential.
    mod review_fixtures {
        use super::*;
        use crate::credential_store::{CredentialFingerprint, ResolvedCredentialContext};
        use crate::pull_request_cache::{ReadDetail, RowSignature};
        use crate::pull_request_detail::{DiffSide, PullRequestKey, ReviewThread};
        use openspec_core::{DiffContent, DiffFile, FileStatus, Hunk, Line, LineKind};

        /// The canonical reference every test acts on.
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
                head_commit: None,
                commits: None,
                comments: None,
            }
        }

        /// One diff file with `hunks` as its content.
        pub(super) fn file(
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
        pub(super) fn hunk(kind: LineKind, old_no: Option<u32>, new_no: Option<u32>) -> Hunk {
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
                    state: crate::pull_request_detail::PullRequestState::Open,
                    reviewers: Vec::new(),
                    awaited_reviewers: Vec::new(),
                    awaited_teams: 0,
                    omitted_comments: 0,
                    omitted_threads: 0,
                    provider_viewed: Vec::new(),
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
    }

    /// The immediate actions and the state the review surfaces read
    /// (`pull-request-actions`: *Immediate Pull-Request Actions*, *Current
    /// State Authorises Every Action*). Each test scripts one provider's
    /// replies and proves what was sent.
    mod review_action_tests {
        use super::review_fixtures::{file, hunk, read_detail, reference, row, seeded, thread};
        use super::*;
        use crate::review_action_io::{ActionBody, ActionIo, ActionReply};
        use crate::review_actions::BlockedReason;
        use serde_json::{json, Value};
        use std::sync::{Arc, Mutex};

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
                    review_requested: Vec::new(),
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

        /// Immediate pull-request actions (`pull-request-actions`:
        /// *Immediate Pull-Request Actions*): one cleared request each, its
        /// answer read once, the cached detail dropped only on success.
        mod immediate_actions {
            use super::*;
            use crate::pull_request_actions::{
                MergeMethod, PullRequestAction, PullRequestActionRefusal, ReviewDecision,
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

            // ---- the send-time clearance (*Current State Authorises Every
            // Action*): what each request authority hands the transport ----

            /// [`OneReply`] that also keeps the credential each request was
            /// handed, and runs a step once, during the first BitBucket GET:
            /// the moment between an action's two cleared requests.
            struct Witness {
                inner: Arc<OneReply>,
                credentials: Mutex<Vec<(String, String)>>,
                during_get: Mutex<Option<Box<dyn FnOnce() + Send>>>,
            }

            impl Witness {
                fn over(inner: Arc<OneReply>) -> Arc<Self> {
                    Arc::new(Self {
                        inner,
                        credentials: Mutex::new(Vec::new()),
                        during_get: Mutex::new(None),
                    })
                }

                fn credentials(&self) -> Vec<(String, String)> {
                    self.credentials.lock().unwrap().clone()
                }

                fn keep(&self, username: &str, token: &str) {
                    self.credentials
                        .lock()
                        .unwrap()
                        .push((username.to_string(), token.to_string()));
                }
            }

            impl ActionIo for Witness {
                fn now(&self) -> u64 {
                    self.inner.now()
                }
                fn github_post(&self, token: &str, body: String) -> Option<ActionReply> {
                    self.keep("", token);
                    self.inner.github_post(token, body)
                }
                fn bitbucket_get(&self, u: &str, t: &str, url: &str) -> Option<ActionReply> {
                    self.keep(u, t);
                    let step = self.during_get.lock().unwrap().take();
                    if let Some(step) = step {
                        step();
                    }
                    self.inner.bitbucket_get(u, t, url)
                }
                fn bitbucket_post(
                    &self,
                    u: &str,
                    t: &str,
                    url: &str,
                    json: String,
                ) -> Option<ActionReply> {
                    self.keep(u, t);
                    self.inner.bitbucket_post(u, t, url, json)
                }
                fn bitbucket_delete(&self, u: &str, t: &str, url: &str) -> Option<ActionReply> {
                    self.keep(u, t);
                    self.inner.bitbucket_delete(u, t, url)
                }
                fn bitbucket_put(
                    &self,
                    u: &str,
                    t: &str,
                    url: &str,
                    json: String,
                ) -> Option<ActionReply> {
                    self.keep(u, t);
                    self.inner.bitbucket_put(u, t, url, json)
                }
            }

            #[test]
            fn a_github_action_is_sent_under_the_resolved_token() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", false)], false);
                let token = crate::github::resolve_credential(
                    |name| std::env::var(name).ok(),
                    || svc.settings.github_stored_credential(),
                )
                .unwrap()
                .token()
                .to_string();
                assert!(!token.is_empty());
                let io = Witness::over(OneReply::answering(
                    200,
                    json!({ "data": { "resolveReviewThread": { "thread": { "id": "PRRT_1", "isResolved": true } } } }),
                ));
                svc.set_action_io_for_tests(io.clone());

                svc.act_on_pull_request(&reference(), &resolve("PRRT_1"))
                    .unwrap();

                assert_eq!(io.credentials(), vec![(String::new(), token)]);
            }

            #[test]
            fn a_bitbucket_action_is_sent_under_the_resolved_username_and_token() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, bitbucket) = seeded_bitbucket(dir.path());
                let resolved = crate::bitbucket::resolve_credential(
                    |name| std::env::var(name).ok(),
                    || svc.settings.bitbucket_stored_credential(),
                )
                .unwrap();
                let pair = (
                    resolved.username().to_string(),
                    resolved.api_token().to_string(),
                );
                assert!(!pair.0.is_empty() && !pair.1.is_empty());
                assert_ne!(pair.0, pair.1, "a swapped pair would otherwise pass");
                let io = Witness::over(OneReply::answering_all(vec![
                    (200, commits("head", "base")),
                    (200, json!({ "state": "MERGED" })),
                ]));
                svc.set_action_io_for_tests(io.clone());

                svc.act_on_pull_request(
                    &bitbucket,
                    &PullRequestAction::Merge {
                        method: MergeMethod::Merge,
                    },
                )
                .unwrap();

                assert_eq!(io.credentials(), vec![pair.clone(), pair]);
            }

            /// Each request is cleared again as it is sent: a credential
            /// saved after the commit read ends the action before its merge.
            #[test]
            fn a_bitbucket_credential_saved_between_two_requests_sends_no_second() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, bitbucket) = seeded_bitbucket(dir.path());
                let inner = OneReply::answering_all(vec![
                    (200, commits("head", "base")),
                    (200, json!({ "state": "MERGED" })),
                ]);
                let io = Witness::over(inner.clone());
                let saving = svc.clone();
                *io.during_get.lock().unwrap() = Some(Box::new(move || {
                    saving
                        .set_bitbucket_credentials("ada".to_string(), "ATBB_other".to_string())
                        .unwrap();
                }));
                svc.set_action_io_for_tests(io.clone());

                assert_eq!(
                    svc.act_on_pull_request(
                        &bitbucket,
                        &PullRequestAction::Merge {
                            method: MergeMethod::Merge
                        }
                    ),
                    Err(PullRequestActionRefusal::Blocked {
                        reason: BlockedReason::CredentialChanged
                    })
                );
                let sent = inner.sent();
                assert_eq!(sent.len(), 1, "{sent:?}");
                assert_eq!(sent[0].0, "GET");
                assert_eq!(io.credentials().len(), 1);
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

            // ---- review comments and the decision ----

            const PATH: &str = "src/api.ts";

            /// One file whose only line is new line 27, with new line 28
            /// after it in the same hunk.
            fn two_lines() -> Vec<openspec_core::DiffFile> {
                let mut lines = hunk(openspec_core::LineKind::Added, None, Some(27));
                lines
                    .lines
                    .extend(hunk(openspec_core::LineKind::Added, None, Some(28)).lines);
                vec![file(
                    Some(PATH),
                    Some(PATH),
                    openspec_core::FileStatus::Modified,
                    vec![lines],
                )]
            }

            fn inline(start_line: Option<u32>, line: u32) -> PullRequestAction {
                PullRequestAction::AddInlineComment {
                    path: PATH.to_string(),
                    side: crate::pull_request_detail::DiffSide::New,
                    line,
                    start_line,
                    body: "Why?".to_string(),
                }
            }

            fn reply(thread: &str) -> PullRequestAction {
                PullRequestAction::ReplyToThread {
                    thread_id: thread.to_string(),
                    body: "Agreed.".to_string(),
                }
            }

            fn decide(decision: ReviewDecision, body: Option<&str>) -> PullRequestAction {
                PullRequestAction::SubmitReview {
                    decision,
                    body: body.map(str::to_string),
                }
            }

            fn reviewed() -> Value {
                json!({ "data": { "addPullRequestReview": {
                    "pullRequestReview": { "id": "R_1", "state": "COMMENTED" }
                } } })
            }

            /// `pull-request-actions`: *Review Comments Post at Once*. One
            /// request, pinned to the head the reviewer saw, and every view
            /// of the pull request is told to read it again.
            #[test]
            fn a_github_comment_on_lines_is_posted_at_once() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = seeded(dir.path(), two_lines(), Vec::new(), true);
                let io = OneReply::answering(200, reviewed());
                svc.set_action_io_for_tests(io.clone());
                let mut notices = svc.subscribe_action_notices();

                svc.act_on_pull_request(&reference(), &inline(Some(27), 28))
                    .unwrap();

                let sent = io.sent();
                assert_eq!(sent.len(), 1, "{sent:?}");
                assert_eq!(
                    variables(&sent[0].2)["input"],
                    json!({
                        "pullRequestId": "PR_node7",
                        "commitOID": "head",
                        "event": "COMMENT",
                        "threads": [{
                            "path": PATH, "line": 28, "side": "RIGHT",
                            "startLine": 27, "startSide": "RIGHT", "body": "Why?"
                        }]
                    })
                );
                assert!(!cached(&svc, &reference()), "the detail is read again");
                assert_eq!(
                    notices.try_recv().unwrap(),
                    review_actions::ActionInvalidation {
                        reference: reference()
                    }
                );
                assert!(notices.try_recv().is_err(), "one action, one notice");
            }

            #[test]
            fn a_comment_on_a_line_the_detail_does_not_show_sends_nothing() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = seeded(dir.path(), two_lines(), Vec::new(), false);
                let io = OneReply::silent();
                svc.set_action_io_for_tests(io.clone());
                let mut notices = svc.subscribe_action_notices();
                for action in [inline(None, 29), inline(Some(26), 27), inline(Some(28), 27)] {
                    assert_eq!(
                        svc.act_on_pull_request(&reference(), &action),
                        Err(PullRequestActionRefusal::StaleAnchor),
                        "{action:?}"
                    );
                }
                assert!(io.sent().is_empty());
                assert!(cached(&svc, &reference()));
                assert!(notices.try_recv().is_err(), "a refusal tells no view");
            }

            #[test]
            fn a_github_reply_goes_to_a_replyable_thread_of_the_detail() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = seeded(
                    dir.path(),
                    Vec::new(),
                    vec![thread("PRRT_1", true), thread("PRRT_2", false)],
                    false,
                );
                let io = OneReply::answering(
                    200,
                    json!({ "data": { "addPullRequestReviewThreadReply": {
                        "comment": { "id": "C_1", "state": "SUBMITTED" }
                    } } }),
                );
                svc.set_action_io_for_tests(io.clone());
                for stale in ["PRRT_2", "PRRT_gone"] {
                    assert_eq!(
                        svc.act_on_pull_request(&reference(), &reply(stale)),
                        Err(PullRequestActionRefusal::StaleAnchor),
                        "{stale}"
                    );
                }
                assert!(io.sent().is_empty());

                svc.act_on_pull_request(&reference(), &reply("PRRT_1"))
                    .unwrap();
                let sent = io.sent();
                assert_eq!(sent.len(), 1, "{sent:?}");
                assert_eq!(
                    variables(&sent[0].2)["input"],
                    json!({ "pullRequestReviewThreadId": "PRRT_1", "body": "Agreed." })
                );
                assert!(!cached(&svc, &reference()));
            }

            /// A reply GitHub put into the account's pending review is not
            /// published, so it is not reported as posted.
            #[test]
            fn a_github_reply_held_in_a_pending_review_is_not_reported_posted() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = seeded(dir.path(), Vec::new(), vec![thread("PRRT_1", true)], false);
                let io = OneReply::answering(
                    200,
                    json!({ "data": { "addPullRequestReviewThreadReply": {
                        "comment": { "id": "C_1", "state": "PENDING" }
                    } } }),
                );
                svc.set_action_io_for_tests(io.clone());
                assert_eq!(
                    svc.act_on_pull_request(&reference(), &reply("PRRT_1")),
                    Err(PullRequestActionRefusal::HeldPending)
                );
                assert_eq!(io.sent().len(), 1);
            }

            /// `pull-request-actions`: *The Review Decision Is Its Own
            /// Action*.
            #[test]
            fn a_github_decision_is_one_review_and_never_ones_own() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = seeded(dir.path(), Vec::new(), Vec::new(), false);
                let io = OneReply::answering_all(vec![(200, reviewed()), (200, reviewed())]);
                svc.set_action_io_for_tests(io.clone());
                svc.act_on_pull_request(&reference(), &decide(ReviewDecision::Approve, None))
                    .unwrap();
                seed_again(&svc);
                svc.act_on_pull_request(
                    &reference(),
                    &decide(ReviewDecision::RequestChanges, Some("Fix it.")),
                )
                .unwrap();
                let sent = io.sent();
                assert_eq!(sent.len(), 2, "{sent:?}");
                assert_eq!(
                    variables(&sent[0].2)["input"],
                    json!({ "pullRequestId": "PR_node7", "commitOID": "head", "event": "APPROVE" })
                );
                assert_eq!(
                    variables(&sent[1].2)["input"],
                    json!({
                        "pullRequestId": "PR_node7", "commitOID": "head",
                        "event": "REQUEST_CHANGES", "body": "Fix it."
                    })
                );

                // A request for changes that says nothing is refused before
                // the gate, and one's own pull request takes no decision.
                seed_again(&svc);
                assert!(matches!(
                    svc.act_on_pull_request(
                        &reference(),
                        &decide(ReviewDecision::RequestChanges, None)
                    ),
                    Err(PullRequestActionRefusal::InvalidBody { .. })
                ));
                let own = tempfile::tempdir().unwrap();
                let (svc, _) = seeded(own.path(), Vec::new(), Vec::new(), true);
                let io = OneReply::silent();
                svc.set_action_io_for_tests(io.clone());
                for decision in [ReviewDecision::Approve, ReviewDecision::RequestChanges] {
                    assert_eq!(
                        svc.act_on_pull_request(&reference(), &decide(decision, Some("x"))),
                        Err(PullRequestActionRefusal::Blocked {
                            reason: BlockedReason::DecisionUnavailable
                        })
                    );
                }
                assert!(io.sent().is_empty());
            }

            /// Stores the GitHub fixture's detail again, as a view's read
            /// after an action does.
            fn seed_again(svc: &AppService) {
                converse(svc, &reference(), Vec::new());
            }

            /// Replaces a BitBucket fixture's cached detail with one holding
            /// `files` and the fixture's two replyable threads.
            fn bitbucket_files(
                svc: &AppService,
                reference: &PullRequestReference,
                files: Vec<openspec_core::DiffFile>,
            ) {
                let fingerprint = crate::bitbucket::resolve_credential(
                    |name| std::env::var(name).ok(),
                    || svc.settings.bitbucket_stored_credential(),
                )
                .unwrap()
                .context()
                .fingerprint();
                let generation = svc.pull_request_details.generation(reference.provider);
                let read = read_detail(
                    &reference.key(),
                    generation,
                    fingerprint,
                    files,
                    vec![thread("11", true)],
                );
                svc.pull_request_details.invalidate(&reference.key());
                assert!(svc.pull_request_details.store(read, || true));
            }

            /// BitBucket's comments take no commit, so the live commits are
            /// read first, as before a merge.
            #[test]
            fn a_bitbucket_comment_on_lines_follows_a_read_of_the_live_commits() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, bitbucket) = seeded_bitbucket(dir.path());
                bitbucket_files(&svc, &bitbucket, two_lines());
                let io = OneReply::answering_all(vec![
                    (200, commits("head", "base")),
                    (201, json!({ "id": 90 })),
                ]);
                svc.set_action_io_for_tests(io.clone());
                svc.act_on_pull_request(&bitbucket, &inline(None, 27))
                    .unwrap();
                let sent = io.sent();
                assert_eq!(sent.len(), 2, "{sent:?}");
                assert_eq!((sent[0].0.as_str(), sent[0].1.as_str()), ("GET", BB));
                assert_eq!(sent[1].0, "POST");
                assert_eq!(sent[1].1, format!("{BB}/comments"));
                assert_eq!(
                    serde_json::from_str::<Value>(&sent[1].2).unwrap(),
                    json!({ "content": { "raw": "Why?" }, "inline": { "path": PATH, "to": 27 } })
                );
                assert!(!cached(&svc, &bitbucket));

                // A push since the last read: the comment is not sent.
                bitbucket_files(&svc, &bitbucket, two_lines());
                let io = OneReply::answering_all(vec![(200, commits("pushed", "base"))]);
                svc.set_action_io_for_tests(io.clone());
                assert_eq!(
                    svc.act_on_pull_request(&bitbucket, &inline(None, 27)),
                    Err(PullRequestActionRefusal::Blocked {
                        reason: BlockedReason::StaleCommits
                    })
                );
                assert_eq!(io.sent().len(), 1);
                assert!(cached(&svc, &bitbucket));
            }

            #[test]
            fn a_bitbucket_reply_is_threaded_under_the_root_comment() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, bitbucket) = seeded_bitbucket(dir.path());
                let io = OneReply::answering(201, json!({ "id": 91 }));
                svc.set_action_io_for_tests(io.clone());
                svc.act_on_pull_request(&bitbucket, &reply("11")).unwrap();
                let sent = io.sent();
                assert_eq!(sent.len(), 1, "no commit read precedes a reply: {sent:?}");
                assert_eq!(sent[0].1, format!("{BB}/comments"));
                assert_eq!(
                    serde_json::from_str::<Value>(&sent[0].2).unwrap(),
                    json!({ "content": { "raw": "Agreed." }, "parent": { "id": 11 } })
                );
                // A thread the detail does not hold is no anchor.
                bitbucket_files(&svc, &bitbucket, Vec::new());
                assert_eq!(
                    svc.act_on_pull_request(&bitbucket, &reply("99")),
                    Err(PullRequestActionRefusal::StaleAnchor)
                );
            }

            /// An authored BitBucket row offers no decision, and a decision
            /// with a note is refused before the gate.
            #[test]
            fn a_bitbucket_decision_follows_the_rows_capability() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, bitbucket) = seeded_bitbucket(dir.path());
                let io = OneReply::silent();
                svc.set_action_io_for_tests(io.clone());
                assert_eq!(
                    svc.act_on_pull_request(&bitbucket, &decide(ReviewDecision::Approve, None)),
                    Err(PullRequestActionRefusal::Blocked {
                        reason: BlockedReason::DecisionUnavailable
                    })
                );
                assert!(matches!(
                    svc.act_on_pull_request(
                        &bitbucket,
                        &decide(ReviewDecision::Approve, Some("Nice."))
                    ),
                    Err(PullRequestActionRefusal::Unsupported { .. })
                ));
                assert!(io.sent().is_empty());
            }

            // ---- the state the review surfaces read ----

            fn available(state: &review_actions::ReviewActionState) -> Vec<bool> {
                state
                    .capabilities
                    .iter()
                    .map(|capability| capability.available)
                    .collect()
            }

            /// `pull-request-actions`: *Current State Authorises Every
            /// Action*.
            #[test]
            fn the_action_state_names_what_current_state_offers() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = seeded(dir.path(), Vec::new(), Vec::new(), false);
                let state = svc.review_action_state(&reference());
                assert_eq!(state.reference, reference());
                assert_eq!(state.blocked_reason, None);
                assert_eq!(available(&state), [true; 5]);

                let own = tempfile::tempdir().unwrap();
                let (svc, _) = seeded(own.path(), Vec::new(), Vec::new(), true);
                let state = svc.review_action_state(&reference());
                assert_eq!(state.blocked_reason, None, "one's own takes comments");
                assert_eq!(available(&state), [true, false, false, true, true]);

                // Nothing configured: every action is unavailable, for the
                // reason the gate gives.
                let bare = tempfile::tempdir().unwrap();
                let svc = AppService::bootstrap(bare.path().to_path_buf());
                let state = svc.review_action_state(&reference());
                assert_eq!(state.blocked_reason, Some(BlockedReason::LegacyCredential));
                assert_eq!(available(&state), [false; 5]);
                assert!(state
                    .capabilities
                    .iter()
                    .all(|capability| capability.reason.is_some()));
            }

            /// The state before a view's own read lands: listed, but no
            /// detail establishes the commits yet.
            #[test]
            fn the_action_state_waits_for_a_read_of_the_pull_request() {
                let dir = tempfile::tempdir().unwrap();
                let (svc, _) = seeded(dir.path(), Vec::new(), Vec::new(), false);
                svc.pull_request_details.invalidate(&reference().key());
                assert_eq!(
                    svc.review_action_state(&reference()).blocked_reason,
                    Some(BlockedReason::DetailRequired)
                );
            }
        }
    }
}
