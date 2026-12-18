//! `#[tauri::command]` handlers exposed to the frontend.
//!
//! Each handler converts errors to `String` since Tauri serialises the
//! return type to JSON for the JS side. Most handlers borrow shared state
//! via `State<'_, T>`; async handlers release any `std::sync::Mutex`
//! guards before crossing `await` boundaries.

use crate::events::{
    EVENT_COMMIT_HISTORY_ENABLED_CHANGED, EVENT_DOCUMENT_WIDTH_CHANGED,
    EVENT_REVIEW_FILE_GROUPS_CHANGED, EVENT_REVIEW_SKIP_PATTERNS_CHANGED,
    EVENT_WORKSPACE_PRESENTATION_UPDATED,
};
use crate::review_confirmation::{self, ReviewConfirmationOutcome};
use openspec_app::pull_request_actions::{PullRequestAction, PullRequestActionRefusal};
use openspec_app::review_actions::{
    DraftItemInput, DraftMutationRefusal, ReviewActionState, ReviewDecision, ReviewDraft,
};
use openspec_app::{
    AppService, Appearance, ArtifactRead, BitbucketConfigView, BitbucketPullRequestsState,
    ChatGptQuotaState, ClaudeQuotaState, DocumentWidth, FileFilter, FileTextOutcome,
    GithubConfigView, GithubPullRequestsState, IdentityInfo, ImageVersions, LinkResolution,
    PrContentLoading, PrContentPreference, PullRequestCommitsOutcome,
    PullRequestContentImageOutcome, PullRequestDetailOutcome, PullRequestFileOutcome,
    PullRequestFileTextOutcome, PullRequestImageOutcome, PullRequestLinks, PullRequestReference,
    ReviewProgress, ReviewSkipPatterns, SettingsStore, SkipPatternsOutcome, WebServerConfig,
};
use openspec_app::{FileGroupsOutcome, ReviewFileGroup, ReviewFileGroups};
use openspec_core::{
    ArchiveScope, ArchivedChangeRow, Author, ChangeData, CommitGraph, DashboardData, DiffFile,
    FileScope, IdentityConfig, PaletteColor, RegisteredWorkspace, WatcherManager, WorkspaceFileRow,
    WorkspaceGarden, WorkspaceView,
};
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{Emitter, State};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_opener::OpenerExt;

type SharedSettings = Arc<SettingsStore>;

#[tauri::command]
pub async fn register_workspace(
    path: String,
    svc: State<'_, AppService>,
) -> Result<RegisteredWorkspace, String> {
    // The whole orchestration — register + watcher wiring + aggregate refresh —
    // lives in `AppService` so both frontends share one tested path.
    svc.add_workspace(PathBuf::from(path)).await
}

#[tauri::command]
pub async fn unregister_workspace(
    path: String,
    svc: State<'_, AppService>,
) -> Result<bool, String> {
    svc.remove_workspace(PathBuf::from(path)).await
}

/// The user-registered workspaces, with presentation overrides joined in.
/// Async so the registry and presentation reads, and the serialization, run
/// off the main thread; the rows are `AppService::list_workspaces`', the one
/// implementation every transport shares.
#[tauri::command]
pub async fn list_workspaces(
    svc: State<'_, AppService>,
) -> Result<Vec<RegisteredWorkspace>, String> {
    svc.list_workspaces()
}

#[tauri::command]
pub fn get_changes(
    workspace: String,
    watcher: State<'_, WatcherManager>,
) -> Result<Vec<ChangeData>, String> {
    Ok(watcher.changes_for(&PathBuf::from(workspace)))
}

/// Reports which artifacts an archived change has on disk, so the Archive view
/// can offer per-artifact navigation (proposal / design / tasks / capability
/// specs). On-demand and per-change — only when a change is opened — so it
/// stays off the watcher's aggregation path. `dir_name` is one archive
/// directory entry (`<YYYY-MM-DD>-<id>`), never a path. Async, and the
/// service authorizes and stats on the blocking pool, so the main thread never
/// waits on the filesystem or the registry.
#[tauri::command]
pub async fn archived_artifact_status(
    workspace: String,
    dir_name: String,
    svc: State<'_, AppService>,
) -> Result<openspec_core::ArtifactStatus, String> {
    svc.archived_artifact_status(&PathBuf::from(workspace), &dir_name)
        .await
}

/// The Archive browser's listing for one top-level row: the union of archived
/// changes across every tracked worktree of a repository (or the single folder
/// of a flat workspace), de-duplicated on the bare logical change id. Called on
/// demand when the Archive view opens or its scope changes.
#[tauri::command]
pub async fn list_archived_rows(
    scope: ArchiveScope,
    svc: State<'_, AppService>,
) -> Result<Vec<ArchivedChangeRow>, String> {
    svc.list_archived_rows(scope).await
}

/// Returns one entry per tracked top-level workspace: either an aggregated
/// [`WorkspaceView::Repo`] grouping all worktrees of a git repository, or
/// a [`WorkspaceView::Flat`] for a non-git workspace. This is the command
/// the new repo/instance-aware tree consumes.
///
/// Delegates to [`openspec_app::AppService::workspace_views`] — the same
/// accessor `specforge-web` and `specforge-tui` read — so the disabled-row
/// exclusion and the presentation join (display name + tint) have exactly one
/// implementation, in the crate `cargo test` and `cargo mutants` can reach.
/// `get_dashboard` reads the unfiltered snapshot instead — a parked workspace
/// stays in the record even as it leaves the tree.
///
/// Async so the clone, filter, join and serialization run off the main thread.
#[tauri::command]
pub async fn get_workspace_views(svc: State<'_, AppService>) -> Result<Vec<WorkspaceView>, String> {
    Ok(svc.workspace_views())
}

/// Persists the display-name and tint-colour overrides for a top-level row.
/// The frontend passes `repo_id` when editing a repository group's row and
/// omits it for a flat workspace; the command picks the appropriate
/// presentation key from there. Emits `workspace-presentation-updated` on
/// success so the frontend refetches.
#[tauri::command]
pub fn set_workspace_presentation(
    uri: PathBuf,
    repo_id: Option<PathBuf>,
    display_name: Option<String>,
    color: Option<PaletteColor>,
    svc: State<'_, AppService>,
    app: tauri::AppHandle,
) -> Result<(), String> {
    svc.set_workspace_presentation(uri, repo_id, display_name, color)?;
    let _ = app.emit(EVENT_WORKSPACE_PRESENTATION_UPDATED, ());
    Ok(())
}

/// Parks or un-parks a top-level row. Keyed exactly like
/// [`set_workspace_presentation`] — `repo_id` for a repository group, omitted
/// for a flat workspace — but a separate command so a disable toggle can never
/// clobber the row's display name or tint. The service refreshes the aggregated
/// view before returning, so the frontend's next `get_workspace_views` already
/// reflects the change. Emits `workspace-presentation-updated` so it refetches.
#[tauri::command]
pub async fn set_workspace_disabled(
    uri: PathBuf,
    repo_id: Option<PathBuf>,
    disabled: bool,
    svc: State<'_, AppService>,
    app: tauri::AppHandle,
) -> Result<(), String> {
    svc.set_workspace_disabled(uri, repo_id, disabled).await?;
    let _ = app.emit(EVENT_WORKSPACE_PRESENTATION_UPDATED, ());
    Ok(())
}

#[tauri::command]
pub fn get_active_count(watcher: State<'_, WatcherManager>) -> Result<usize, String> {
    // Counts non-archived logical changes across every tracked entry. A
    // logical change touched by multiple worktrees contributes 1.
    Ok(watcher.total_active_logical_count())
}

/// Aggregate the global Dashboard payload. Delegates to the shared
/// [`openspec_app::AppService`] so the assembly stays unit-testable and
/// identical to the terminal frontend.
#[tauri::command]
pub async fn get_dashboard(svc: State<'_, AppService>) -> Result<DashboardData, String> {
    svc.dashboard().await
}

/// The commit garden: one stylized plant per top-level entry. Delegates to
/// [`openspec_app::AppService`].
#[tauri::command]
pub async fn get_commit_garden(svc: State<'_, AppService>) -> Result<Vec<WorkspaceGarden>, String> {
    svc.commit_garden().await
}

/// Returns the raw markdown for one artifact of a change.
///
/// `artifact_kind` must be one of `"proposal"`, `"design"`, `"tasks"`, or
/// `"spec"`. The `capability` argument is required (and only used) when
/// kind is `"spec"`.
///
/// A path-traversal guard canonicalises the resolved file and rejects
/// anything outside the workspace's `openspec/changes/` subtree.
#[tauri::command]
pub async fn read_artifact(
    workspace: String,
    change_id: String,
    artifact_kind: String,
    capability: Option<String>,
    svc: State<'_, AppService>,
) -> Result<ArtifactRead, String> {
    // The path-resolution + traversal guard lives in `AppService` (shared with
    // the terminal and web frontends); this command is a thin transport wrapper.
    svc.read_artifact(
        &PathBuf::from(workspace),
        &change_id,
        &artifact_kind,
        capability.as_deref(),
    )
    .await
}

/// Lists the markdown files under a workspace browse root — a repository's
/// main worktree or a flat workspace folder. Delegates to
/// [`openspec_app::AppService::list_markdown_files`].
#[tauri::command]
pub async fn list_markdown_files(
    root: String,
    svc: State<'_, AppService>,
) -> Result<Vec<String>, String> {
    svc.list_markdown_files(PathBuf::from(root)).await
}

/// The file browser's listing for one top-level row: the union of the markdown
/// enumerations of every tracked worktree of a repository (or the single folder
/// of a flat workspace), de-duplicated on the root-relative path, with rows
/// whose copies differ marked. Delegates to
/// [`openspec_app::AppService::list_workspace_file_rows`].
#[tauri::command]
pub async fn list_workspace_file_rows(
    scope: FileScope,
    svc: State<'_, AppService>,
) -> Result<Vec<WorkspaceFileRow>, String> {
    svc.list_workspace_file_rows(scope).await
}

/// Reads one markdown file from a workspace browse root. Unlike
/// `read_artifact`, not confined to `openspec/changes/`; delegates to
/// [`openspec_app::AppService::read_workspace_file`] for the traversal guard.
#[tauri::command]
pub async fn read_workspace_file(
    root: String,
    rel_path: String,
    svc: State<'_, AppService>,
) -> Result<String, String> {
    svc.read_workspace_file(PathBuf::from(root), rel_path).await
}

/// Open — or focus — a reader window showing the document at `address_path`.
///
/// `address_path` is an encoded Address path (`encodeAddress`'s output) and
/// `title` is the document's display name; both come from the frontend, which
/// is the layer that owns address encoding and knows how a document names
/// itself. See [`crate::reader`] for identity, geometry and close behaviour.
///
/// Async for the reason `open_pull_request_window` is: building a window from
/// a synchronous command deadlocks on WebView2.
#[tauri::command]
pub async fn open_reader_window(
    app: tauri::AppHandle,
    address_path: String,
    title: String,
) -> Result<(), String> {
    crate::reader::open_reader(&app, &address_path, &title).map_err(|e| e.to_string())
}

/// Persist the size a reader window was resized to, so the next reader opens
/// at it. One shared geometry for every reader — see `AppSettings::reader_window`.
#[tauri::command]
pub fn set_reader_window_size(
    width: f64,
    height: f64,
    settings: State<'_, SharedSettings>,
) -> Result<(), String> {
    settings
        .set_reader_window(width, height)
        .map_err(|e| e.to_string())
}

/// Open — or focus — the pull-request window showing the pull request at
/// `address_path` (`pull-request-viewer`: *Pull-Request Window*).
///
/// `address_path` is an encoded pull-request address and `title` its
/// `pullRequestTitle`, both from the frontend, which encodes the address from
/// the matched snapshot row; the window sanitises the title again. The window
/// that asked is the launcher, whose monitor's work area the new window fits.
/// See [`crate::pull_request_window`]. Desktop-only: the web transport has no
/// arm for it, so nothing opens on a serving host.
///
/// Async so the window is built off the main thread: Tauri documents that
/// building one from a synchronous command deadlocks on Windows.
#[tauri::command]
pub async fn open_pull_request_window(
    app: tauri::AppHandle,
    window: tauri::Window,
    address_path: String,
    title: String,
) -> Result<(), String> {
    crate::pull_request_window::open_pull_request_window(&app, &window, &address_path, &title)
        .map_err(|e| e.to_string())
}

/// Open — or focus — the zoom window of an image file (`diff-view`: *Image
/// Comparison*, Zooming). `address_path` is the frontend's
/// `imageWindowAddress`, which names the versions by reference, and `title`
/// its `imageWindowTitle`, sanitised again by the window. The window reads
/// the versions itself, through the same commands its host uses. See
/// [`crate::image_window`]. Desktop-only, like `open_pull_request_window`:
/// the browser skin opens a tab instead, and the web transport has no arm.
///
/// Async for the reason `open_pull_request_window` is.
#[tauri::command]
pub async fn open_image_window(
    app: tauri::AppHandle,
    window: tauri::Window,
    address_path: String,
    title: String,
) -> Result<(), String> {
    crate::image_window::open_image_window(&app, &window, &address_path, &title)
        .map_err(|e| e.to_string())
}

/// Persist the size a pull-request window was resized to, so the next one
/// opens at it. One shared size for every pull-request window, apart from the
/// readers' — see `AppSettings::pull_request_window`. The setter floors it at
/// the window's minimum. Desktop-only, like [`set_reader_window_size`].
#[tauri::command]
pub fn set_pull_request_window_size(
    width: f64,
    height: f64,
    settings: State<'_, SharedSettings>,
) -> Result<(), String> {
    settings
        .set_pull_request_window(width, height)
        .map_err(|e| e.to_string())
}

/// Register the calling window's interest in one markdown document, so its
/// rendered content is refreshed when the file changes on disk.
///
/// The **window's own label** is the owner, so no identifier has to be minted
/// or plumbed through the frontend: a window is exactly the unit that can go
/// away, and `lib.rs` releases everything a window owned when it is destroyed.
/// The authorization and path guard live in the shared layer — see
/// [`openspec_app::AppService::watch_document`].
#[tauri::command]
pub async fn watch_document(
    window: tauri::Window,
    root: String,
    rel_path: String,
    svc: State<'_, AppService>,
) -> Result<(), String> {
    svc.watch_document(window.label(), PathBuf::from(root), rel_path)
        .await
}

/// Release one registration taken by [`watch_document`] for the calling window.
#[tauri::command]
pub async fn unwatch_document(
    window: tauri::Window,
    root: String,
    rel_path: String,
    svc: State<'_, AppService>,
) -> Result<(), String> {
    svc.unwatch_document(window.label(), PathBuf::from(root), rel_path)
        .await;
    Ok(())
}

/// Opens a link clicked in rendered artifact markdown. The validated
/// resolve-and-classify pipeline lives in
/// [`openspec_app::AppService::open_artifact_link`]; this command is a thin
/// transport wrapper that hands the classified result to
/// `tauri-plugin-opener`'s Rust API — the frontend never gains a general
/// open-URL or open-path capability, since the opener's own invoke surface is
/// never exposed to JS (no `@tauri-apps/plugin-opener`, no `opener:*`
/// capability permission). A refused, dangling, or inert-at-the-service-layer
/// link surfaces as an `Err` the frontend renders as a quiet failure — never a
/// panic, never a navigation.
///
/// Async, and the service authorizes and resolves on the blocking pool (the
/// repository fallback runs `git rev-parse`), so a click never blocks the
/// window; the opener call follows the await.
#[tauri::command]
pub async fn open_artifact_link(
    root: String,
    base_path: String,
    href: String,
    svc: State<'_, AppService>,
    app: tauri::AppHandle,
) -> Result<(), String> {
    match svc
        .open_artifact_link(&PathBuf::from(root), &base_path, &href)
        .await?
    {
        LinkResolution::External(url) => app
            .opener()
            .open_url(url, None::<&str>)
            .map_err(|e| e.to_string()),
        LinkResolution::File(path) => app
            .opener()
            .open_path(path.to_string_lossy().to_string(), None::<&str>)
            .map_err(|e| e.to_string()),
        LinkResolution::Inert => Err("this link has no open behaviour".to_string()),
        LinkResolution::Refused(reason) => Err(reason),
    }
}

/// Build the commit-graph for a repository, identified by its git common
/// directory (`repo_id`, as carried on `RepoView.repoId`). Reads up to
/// `limit` commits across all refs and lays them out into lanes/edges. Runs
/// the blocking `git` calls off the async runtime. Returns an empty graph
/// (not an error) when the repo can't be read, so the rail degrades to empty.
#[tauri::command]
pub async fn get_commit_graph(
    repo_id: PathBuf,
    limit: usize,
    svc: State<'_, AppService>,
) -> Result<CommitGraph, String> {
    svc.commit_graph(repo_id, limit).await
}

/// The files a commit changed, in the diff model the commit-detail view's
/// diff view renders: each file with its status, paths, modes and counts, the
/// ones the budgets let through with their hunks, and every other file with a
/// patch withheld.
#[tauri::command]
pub async fn get_commit_detail(
    repo_id: PathBuf,
    sha: String,
    svc: State<'_, AppService>,
) -> Result<Vec<DiffFile>, String> {
    svc.commit_detail(repo_id, sha).await
}

/// One file of a commit, read alone as a withheld file's "Load diff" asks, in
/// the diff model: its hunks, or too large to preview. A renamed file passes
/// its `old_path` too, so it loads as one renamed file.
#[tauri::command]
pub async fn get_commit_diff(
    repo_id: PathBuf,
    sha: String,
    path: String,
    old_path: Option<String>,
    svc: State<'_, AppService>,
) -> Result<DiffFile, String> {
    svc.commit_diff(repo_id, sha, path, old_path).await
}

/// An image file's two versions in a commit, read as its section nears the
/// view, each an image, absent, or refused. A renamed file passes its
/// `old_path` too.
#[tauri::command]
pub async fn get_commit_file_image(
    repo_id: PathBuf,
    sha: String,
    path: String,
    old_path: Option<String>,
    svc: State<'_, AppService>,
) -> Result<ImageVersions, String> {
    svc.commit_file_image(repo_id, sha, path, old_path).await
}

/// A changed file's new version in a commit as lines, read when the reader
/// first expands its context: its lines, or a refusal. A renamed file passes
/// its `old_path` too.
#[tauri::command]
pub async fn get_commit_file_text(
    repo_id: PathBuf,
    sha: String,
    path: String,
    old_path: Option<String>,
    svc: State<'_, AppService>,
) -> Result<FileTextOutcome, String> {
    svc.commit_file_text(repo_id, sha, path, old_path).await
}

#[tauri::command]
pub fn get_launch_on_login(app: tauri::AppHandle) -> Result<bool, String> {
    app.autolaunch().is_enabled().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn set_launch_on_login(enabled: bool, app: tauri::AppHandle) -> Result<(), String> {
    let manager = app.autolaunch();
    if enabled {
        manager.enable().map_err(|e| e.to_string())?;
    } else {
        manager.disable().map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// The latest opt-in Claude usage-quota snapshot. Delegates to
/// [`openspec_app::AppService`]; returns the `Disabled` snapshot when the
/// feature is off. The frontend re-reads this on each `quota-updated` event.
#[tauri::command]
pub fn get_claude_quota(svc: State<'_, AppService>) -> Result<ClaudeQuotaState, String> {
    Ok(svc.claude_quota())
}

#[tauri::command]
pub fn get_claude_quota_enabled(settings: State<'_, SharedSettings>) -> Result<bool, String> {
    Ok(settings.claude_quota_enabled())
}

/// Toggle the opt-in quota feature. The background poller re-reads this flag on
/// its next tick (within a couple of seconds), so no explicit restart is needed.
#[tauri::command]
pub fn set_claude_quota_enabled(
    enabled: bool,
    settings: State<'_, SharedSettings>,
) -> Result<(), String> {
    settings
        .set_claude_quota_enabled(enabled)
        .map_err(|e| e.to_string())
}

/// The latest opt-in ChatGPT usage-quota snapshot. Delegates to
/// [`openspec_app::AppService`]; returns the `Disabled` snapshot when the
/// feature is off. The frontend re-reads this on each `quota-updated` event —
/// the same event the Claude gauge uses (see `chatgpt_quota.rs`).
#[tauri::command]
pub fn get_chatgpt_quota(svc: State<'_, AppService>) -> Result<ChatGptQuotaState, String> {
    Ok(svc.chatgpt_quota())
}

#[tauri::command]
pub fn get_chatgpt_quota_enabled(settings: State<'_, SharedSettings>) -> Result<bool, String> {
    Ok(settings.chatgpt_quota_enabled())
}

/// Toggle the opt-in ChatGPT quota feature. The background poller re-reads
/// this flag on its next tick (within a couple of seconds), so no explicit
/// restart is needed.
#[tauri::command]
pub fn set_chatgpt_quota_enabled(
    enabled: bool,
    settings: State<'_, SharedSettings>,
) -> Result<(), String> {
    settings
        .set_chatgpt_quota_enabled(enabled)
        .map_err(|e| e.to_string())
}

/// The proxy setting as the Settings view shows it: whether it is on, and the
/// names of the proxy variables SpecForge's environment sets, never a value
/// (`outbound-https-trust`: *A Proxy Is Honoured Only on Request*).
#[tauri::command]
pub fn get_proxy_config(
    svc: State<'_, AppService>,
) -> Result<openspec_app::ProxyConfigView, String> {
    Ok(svc.proxy_config())
}

/// Turn the proxy setting on or off. The service stores it and applies it, so
/// the next provider request follows it without a restart.
#[tauri::command]
pub fn set_use_env_proxy(enabled: bool, svc: State<'_, AppService>) -> Result<(), String> {
    svc.set_use_env_proxy(enabled).map_err(|e| e.to_string())
}

/// The WSL polling-watcher interval (seconds), or `None` on platforms where WSL
/// workspaces cannot occur (macOS, Linux). The frontend uses `None` to hide the
/// control entirely — so the setting is "absent off Windows" by contract,
/// without the frontend needing a platform plugin.
#[tauri::command]
pub fn get_wsl_poll_interval_secs(
    settings: State<'_, SharedSettings>,
) -> Result<Option<u64>, String> {
    #[cfg(target_os = "windows")]
    {
        Ok(Some(settings.wsl_poll_interval_secs()))
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = settings;
        Ok(None)
    }
}

/// Persist a new WSL polling-watcher interval and apply it to the live watcher
/// (takes effect for watchers established afterwards).
#[tauri::command]
pub fn set_wsl_poll_interval_secs(
    secs: u64,
    settings: State<'_, SharedSettings>,
    watcher: State<'_, WatcherManager>,
) -> Result<(), String> {
    settings
        .set_wsl_poll_interval_secs(secs)
        .map_err(|e| e.to_string())?;
    watcher.set_poll_interval(std::time::Duration::from_secs(secs));
    Ok(())
}

#[tauri::command]
pub fn get_document_width(settings: State<'_, SharedSettings>) -> Result<DocumentWidth, String> {
    Ok(settings.document_width())
}

/// Persist the reader's chosen reading width and tell every window about it.
///
/// The emit is what reaches a reader window that is already open: the frontend
/// mirrors the value into `localStorage` for its own next cold start, but that
/// mirror is only read before mount, so a live window would otherwise keep the
/// width it launched with until it was reopened. Direct-emit rather than a
/// `CacheEvent`, following [`set_workspace_presentation`].
#[tauri::command]
pub fn set_document_width(
    width: DocumentWidth,
    settings: State<'_, SharedSettings>,
    app: tauri::AppHandle,
) -> Result<(), String> {
    settings
        .set_document_width(width)
        .map_err(|e| e.to_string())?;
    let _ = app.emit(EVENT_DOCUMENT_WIDTH_CHANGED, width);
    Ok(())
}

#[tauri::command]
pub fn get_appearance(settings: State<'_, SharedSettings>) -> Result<Appearance, String> {
    Ok(settings.appearance())
}

/// Persist the chosen theme and scheme and tell every window and every served
/// tab about them (`theme-system`: *The Appearance Persists and Reaches Every
/// Window*).
///
/// Unlike [`set_document_width`], the announcement is not a direct emit: it is
/// the service's `appearance-changed` notice, raised once the pair is stored,
/// which `events::spawn_notice_forwarder` carries to every window here (and
/// re-themes their native chrome) and the embedded web server's event stream
/// carries to every tab. A direct emit would reach this transport alone.
#[tauri::command]
pub fn set_appearance(appearance: Appearance, svc: State<'_, AppService>) -> Result<(), String> {
    svc.set_appearance(appearance).map_err(|e| e.to_string())
}

/// The filter a pull request's Files tab starts on (`pr-review-workspace`: *A
/// Default File Filter*). Granted to the main and pull-request windows.
#[tauri::command]
pub fn get_default_file_filter(settings: State<'_, SharedSettings>) -> Result<FileFilter, String> {
    Ok(settings.default_file_filter())
}

/// Persist the default file filter. Announced, as [`set_appearance`] is, by
/// the service's `default-file-filter-changed` notice once stored, so every
/// window and every served tab hears it. Main window only.
#[tauri::command]
pub fn set_default_file_filter(
    filter: FileFilter,
    svc: State<'_, AppService>,
) -> Result<(), String> {
    svc.set_default_file_filter(filter)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_commit_history_enabled(settings: State<'_, SharedSettings>) -> Result<bool, String> {
    Ok(settings.commit_history_enabled())
}

/// Persist the Commit history switch and tell every window about it, so an
/// open main window — and a connected browser skin — adds or drops its graph
/// without a reload (`commit-graph`: *Commit History Can Be Turned Off*).
/// Direct-emit rather than a `CacheEvent`, following [`set_document_width`].
#[tauri::command]
pub fn set_commit_history_enabled(
    enabled: bool,
    settings: State<'_, SharedSettings>,
    app: tauri::AppHandle,
) -> Result<(), String> {
    settings
        .set_commit_history_enabled(enabled)
        .map_err(|e| e.to_string())?;
    let _ = app.emit(EVENT_COMMIT_HISTORY_ENABLED_CHANGED, enabled);
    Ok(())
}

/// The BitBucket pull-request configuration the Settings view shows. The token
/// is write-only: the view reports only whether one is set.
#[tauri::command]
pub fn get_bitbucket_config(
    settings: State<'_, SharedSettings>,
) -> Result<BitbucketConfigView, String> {
    Ok(settings.bitbucket_config_view())
}

/// Toggle the opt-in BitBucket pull-request tracking. The background poller re-reads this
/// flag on its next tick (within a couple of seconds), so no explicit restart
/// is needed.
///
/// Through [`openspec_app::AppService::set_bitbucket_enabled`], the one path
/// every transport's toggle takes (`pull-request-viewer`: *Provider Enabled
/// Flags Stay Current*): disabling drops BitBucket's cached pull-request
/// details, enabling inside a rate-limit deadline publishes `unavailable` at
/// once, and every write raises `pull-request-provider-changed` on the
/// service's broadcast, which reaches every window and every served tab.
#[tauri::command]
pub fn set_bitbucket_enabled(enabled: bool, svc: State<'_, AppService>) -> Result<(), String> {
    svc.set_bitbucket_enabled(enabled)
        .map_err(|e| e.to_string())
}

/// Replace the stored BitBucket credential pair; an empty token clears it. The
/// poller's next refresh uses the new pair. Through the service, which drops
/// BitBucket's cached pull-request details, so a read in flight under the old
/// credential lands nowhere.
#[tauri::command]
pub fn set_bitbucket_credentials(
    username: String,
    api_token: String,
    svc: State<'_, AppService>,
) -> Result<(), String> {
    svc.set_bitbucket_credentials(username, api_token)
        .map_err(|e| e.to_string())
}

/// Set how often (seconds) the BitBucket poller refreshes, the twin of
/// [`set_github_refresh_secs`].
#[tauri::command]
pub fn set_bitbucket_refresh_secs(
    secs: u64,
    settings: State<'_, SharedSettings>,
) -> Result<(), String> {
    settings
        .set_bitbucket_refresh_secs(secs)
        .map_err(|e| e.to_string())
}

/// The latest BitBucket pull-request snapshot; `Disabled` while the feature is
/// off. The frontend re-reads this on each `bitbucket-pull-requests-updated`
/// event.
#[tauri::command]
pub fn get_bitbucket_pull_requests(
    svc: State<'_, AppService>,
) -> Result<BitbucketPullRequestsState, String> {
    Ok(svc.bitbucket_pull_requests())
}

/// The GitHub configuration, token reported only as `tokenSet`.
#[tauri::command]
pub fn get_github_config(settings: State<'_, SharedSettings>) -> Result<GithubConfigView, String> {
    Ok(settings.github_config_view())
}

/// Toggle the opt-in GitHub pull-request tracking. The poller re-reads the flag on its next
/// tick, so no explicit restart is needed. Through the service, as
/// [`set_bitbucket_enabled`] is, for the same reasons.
#[tauri::command]
pub fn set_github_enabled(enabled: bool, svc: State<'_, AppService>) -> Result<(), String> {
    svc.set_github_enabled(enabled).map_err(|e| e.to_string())
}

/// Set how often (seconds) the GitHub poller refreshes. The poller re-reads
/// the setting on its next tick. A value outside the accepted range is refused.
#[tauri::command]
pub fn set_github_refresh_secs(
    secs: u64,
    settings: State<'_, SharedSettings>,
) -> Result<(), String> {
    settings
        .set_github_refresh_secs(secs)
        .map_err(|e| e.to_string())
}

/// Replace the stored GitHub token; an empty one clears it. The poller's next
/// refresh uses it (unless `GH_TOKEN` or `GITHUB_TOKEN` overrides it). Through
/// the service, as [`set_bitbucket_credentials`] is.
#[tauri::command]
pub fn set_github_token(token: String, svc: State<'_, AppService>) -> Result<(), String> {
    svc.set_github_token(token).map_err(|e| e.to_string())
}

/// The latest GitHub pull-request snapshot; `Disabled` while the feature is
/// off. The frontend re-reads this on each `github-pull-requests-updated`
/// event.
#[tauri::command]
pub fn get_github_pull_requests(
    svc: State<'_, AppService>,
) -> Result<GithubPullRequestsState, String> {
    Ok(svc.github_pull_requests())
}

/// Which tracked worktrees each open pull request comes from, and the
/// reverse (`pull-request-worktree-links`). A local join with no network
/// request; the frontend re-reads it whenever the views or either
/// pull-request snapshot change.
///
/// Async: a remotes memo miss spawns `git remote -v`, which must not run on
/// the main thread (the service moves it onto the blocking pool).
#[tauri::command]
pub async fn get_pull_request_links(
    svc: State<'_, AppService>,
) -> Result<PullRequestLinks, String> {
    Ok(svc.pull_request_links().await)
}

/// Open a pull request's web page in the system browser. The service refuses
/// any URL that is not a row of the current BitBucket or GitHub snapshot, so — as with
/// [`open_artifact_link`] — the frontend never gains a general open-URL
/// capability. Desktop-only by design: the web transport has no arm for it.
#[tauri::command]
pub fn open_pull_request(
    url: String,
    svc: State<'_, AppService>,
    app: tauri::AppHandle,
) -> Result<(), String> {
    let url = svc.open_pull_request(&url)?;
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| e.to_string())
}

/// One pull request's detail, as its view renders it (`pull-request-viewer`:
/// *Detail Reads Are Scoped to the Snapshot*). Delegates to
/// [`openspec_app::AppService::pull_request_detail`], which looks `reference`
/// up in its provider's snapshot, reads only through the matched row, and
/// runs any read on the blocking pool. Every answer is an outcome, a refusal
/// and a deferral included.
#[tauri::command]
pub async fn get_pull_request_detail(
    reference: PullRequestReference,
    manual: bool,
    cached_only: bool,
    svc: State<'_, AppService>,
) -> Result<PullRequestDetailOutcome, String> {
    Ok(svc
        .pull_request_detail(reference, manual, cached_only)
        .await)
}

/// One withheld file of a pull request's detail: from the cached detail, or
/// read by a file read when GitHub sent it without its patch. `head` and
/// `base` are the commits the view rendered. Delegates to
/// [`openspec_app::AppService::pull_request_file`].
#[tauri::command]
pub async fn get_pull_request_file(
    reference: PullRequestReference,
    path: String,
    head: String,
    base: String,
    svc: State<'_, AppService>,
) -> Result<PullRequestFileOutcome, String> {
    Ok(svc.pull_request_file(&reference, &path, &head, &base).await)
}

/// An image file's two versions in a pull request, read when the reader asks.
/// `head` and `base` are the commits the view rendered. Delegates to
/// [`openspec_app::AppService::pull_request_file_image`].
#[tauri::command]
pub async fn get_pull_request_file_image(
    reference: PullRequestReference,
    path: String,
    head: String,
    base: String,
    svc: State<'_, AppService>,
) -> Result<PullRequestImageOutcome, String> {
    Ok(svc
        .pull_request_file_image(&reference, &path, &head, &base)
        .await)
}

/// A changed file's new version in a pull request as lines, read when the
/// reader first expands its context. `head` and `base` are the commits the
/// view rendered. Delegates to
/// [`openspec_app::AppService::pull_request_file_text`].
#[tauri::command]
pub async fn get_pull_request_file_text(
    reference: PullRequestReference,
    path: String,
    head: String,
    base: String,
    svc: State<'_, AppService>,
) -> Result<PullRequestFileTextOutcome, String> {
    Ok(svc
        .pull_request_file_text(&reference, &path, &head, &base)
        .await)
}

/// A pull request's commits, newest first, for the rail beside its view.
/// `head` and `base` are the commits the view rendered. Delegates to
/// [`openspec_app::AppService::pull_request_commits`].
#[tauri::command]
pub async fn get_pull_request_commits(
    reference: PullRequestReference,
    head: String,
    base: String,
    svc: State<'_, AppService>,
) -> Result<PullRequestCommitsOutcome, String> {
    Ok(svc.pull_request_commits(&reference, &head, &base).await)
}

#[tauri::command]
pub async fn get_pull_request_content_image(
    reference: PullRequestReference,
    body_digest: String,
    source: String,
    svc: State<'_, AppService>,
) -> Result<PullRequestContentImageOutcome, String> {
    Ok(svc
        .pull_request_content_image(reference, body_digest, source)
        .await)
}

#[tauri::command]
pub async fn get_pr_content_loading(
    svc: State<'_, AppService>,
) -> Result<PrContentLoading, String> {
    svc.pr_content_loading().await
}

#[tauri::command]
pub async fn set_pr_content_loading(
    preference: PrContentPreference,
    enabled: bool,
    svc: State<'_, AppService>,
) -> Result<PrContentLoading, String> {
    svc.set_pr_content_loading(preference, enabled).await
}

/// A pull request's review progress on this machine (`pull-request-viewer`:
/// *Review Progress*). Delegates to
/// [`openspec_app::AppService::review_progress`], which reads
/// `review-progress.json` afresh, so it runs on the blocking pool.
#[tauri::command]
pub async fn get_review_progress(
    reference: PullRequestReference,
    svc: State<'_, AppService>,
) -> Result<ReviewProgress, String> {
    let svc = svc.inner().clone();
    tauri::async_runtime::spawn_blocking(move || svc.review_progress(&reference))
        .await
        .map_err(|e| e.to_string())?
}

/// Mark one file of a pull request viewed, or unmark it. Delegates to
/// [`openspec_app::AppService::set_file_viewed`], which keys the file from
/// its cached detail and writes `review-progress.json` atomically — synced,
/// so on the blocking pool — then raises `review-progress-changed` on the
/// service's broadcast for every window and every served tab.
#[tauri::command]
pub async fn set_file_viewed(
    reference: PullRequestReference,
    path: String,
    viewed: bool,
    head: String,
    base: String,
    svc: State<'_, AppService>,
) -> Result<(), String> {
    let svc = svc.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        svc.set_file_viewed(&reference, &path, viewed, &head, &base)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Mark one hunk of a file of a pull request viewed, or unmark it: `hunk`
/// counts the file's hunks from zero, as the view renders them. Delegates to
/// [`openspec_app::AppService::set_hunk_viewed`], which keys the hunk and its
/// file from the cached detail and writes `review-progress.json` as a file
/// mark does, on the blocking pool for the same reason.
#[tauri::command]
pub async fn set_hunk_viewed(
    reference: PullRequestReference,
    path: String,
    hunk: usize,
    viewed: bool,
    head: String,
    base: String,
    svc: State<'_, AppService>,
) -> Result<(), String> {
    let svc = svc.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        svc.set_hunk_viewed(&reference, &path, hunk, viewed, &head, &base)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Include one file of a pull request in the review, or exclude it, as its
/// Review and Skip controls ask (`pull-request-viewer`: *Review Progress*).
/// Delegates to [`openspec_app::AppService::set_file_included`], which checks
/// the request against the cached detail as a mark is checked and writes
/// `review-progress.json` atomically — on the blocking pool, as a mark is —
/// then raises `review-progress-changed` on the service's broadcast for every
/// window and every served tab.
#[tauri::command]
pub async fn set_file_included(
    reference: PullRequestReference,
    path: String,
    included: bool,
    head: String,
    base: String,
    svc: State<'_, AppService>,
) -> Result<(), String> {
    let svc = svc.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        svc.set_file_included(&reference, &path, included, &head, &base)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The review skip patterns the Settings view shows (`pull-request-viewer`:
/// *Review Skip Patterns*): the stored list, empty until one is stored, and
/// each pattern a hand-edited settings file holds that a list would not be
/// accepted with.
#[tauri::command]
pub fn get_review_skip_patterns(
    settings: State<'_, SharedSettings>,
) -> Result<ReviewSkipPatterns, String> {
    Ok(settings.review_skip_patterns())
}

/// Store the review skip patterns, the empty list included, and tell every
/// window, so every pull-request view reads its progress again and an open
/// Settings view shows the list without being reopened. A list that is not
/// accepted answers its refused patterns, stores nothing and announces
/// nothing. Direct-emit rather than a service notice, following
/// [`set_commit_history_enabled`] (`review-skip-patterns` design D9).
#[tauri::command]
pub fn set_review_skip_patterns(
    patterns: Vec<String>,
    svc: State<'_, AppService>,
    app: tauri::AppHandle,
) -> Result<SkipPatternsOutcome, String> {
    let outcome = svc.set_review_skip_patterns(patterns)?;
    if let SkipPatternsOutcome::Stored(payload) = &outcome {
        let _ = app.emit(EVENT_REVIEW_SKIP_PATTERNS_CHANGED, payload);
    }
    Ok(outcome)
}

#[tauri::command]
pub fn get_hidden_pull_request_repositories(
    svc: State<'_, AppService>,
) -> std::collections::BTreeSet<String> {
    svc.hidden_pull_request_repositories()
}

#[tauri::command]
pub fn set_pull_request_repository_visibility(
    repository: String,
    visible: bool,
    svc: State<'_, AppService>,
) -> Result<(), String> {
    svc.set_pull_request_repository_visibility(&repository, visible)
}

#[tauri::command]
pub fn get_draft_visibility(
    svc: State<'_, AppService>,
) -> std::collections::BTreeMap<String, bool> {
    svc.draft_visibility()
}

#[tauri::command]
pub fn set_draft_visibility(
    repository: String,
    visible: bool,
    svc: State<'_, AppService>,
) -> Result<(), String> {
    svc.set_draft_visibility(&repository, visible)
}

/// The review file groups the Settings view shows (`pull-request-viewer`:
/// *Review File Groups*): every repository with stored groups, and each name
/// and pattern a hand-edited settings file holds that a list would not be
/// accepted with.
#[tauri::command]
pub fn get_review_file_groups(
    settings: State<'_, SharedSettings>,
) -> Result<ReviewFileGroups, String> {
    Ok(settings.review_file_groups())
}

/// Store one repository's file groups, the empty list included, and tell
/// every window, so every pull-request view reads its progress again and an
/// open Settings view shows the list. A list that is not accepted answers
/// what it refused, stores nothing and announces nothing. Direct-emit,
/// following [`set_review_skip_patterns`].
#[tauri::command]
pub fn set_review_file_groups(
    repository: String,
    groups: Vec<ReviewFileGroup>,
    svc: State<'_, AppService>,
    app: tauri::AppHandle,
) -> Result<FileGroupsOutcome, String> {
    let outcome = svc.set_review_file_groups(&repository, groups)?;
    if let FileGroupsOutcome::Stored(payload) = &outcome {
        let _ = app.emit(EVENT_REVIEW_FILE_GROUPS_CHANGED, payload);
    }
    Ok(outcome)
}

/// Open a link from a pull request in the system browser: a link in its
/// content, a check's link, or its own page once it has left its list
/// (`pull-request-viewer`: *Desktop Link Opener*). The service returns the
/// href only when it is an absolute `http` or `https` URL with a host and
/// `reference` has a cached detail, and never fetches it; this command hands
/// what it accepted to `tauri-plugin-opener`'s Rust API, as
/// [`open_pull_request`] does. Desktop-only: the web transport has no arm for
/// it, so nothing opens on a serving host.
#[tauri::command]
pub fn open_pull_request_link(
    reference: PullRequestReference,
    href: String,
    svc: State<'_, AppService>,
    app: tauri::AppHandle,
) -> Result<(), String> {
    let href = svc.open_pull_request_link(&reference, &href)?;
    app.opener()
        .open_url(href, None::<&str>)
        .map_err(|e| e.to_string())
}

// ------------------------------------------------------ desktop review actions
//
// These commands are the desktop's provider-write path. Seven of them — the
// state read, the four draft mutations, Resume and Abandon — have a twin with
// the same name and arguments on the web transport
// (`crates/specforge-web/src/review.rs`), where the browser skin's composer
// drives the same `AppService` methods; `submit_review` is native-only,
// and the web transport confirms in the page against a freeze it holds
// instead. The
// terminal starts no action client (`pull-request-actions`: *Pull-Request
// Reviews in the Desktop App and the Browser Skin*). Every one runs
// its filesystem, credential-store or provider work on the blocking pool; the
// main thread keeps painting. Their refusals stay structured —
// `DraftMutationRefusal` carries the current draft for a revision conflict —
// so the composer can re-read authoritative state instead of guessing.

/// Runs one review-action service call on the blocking pool, mapping a task
/// panic or cancellation to a store failure rather than a silent success.
async fn review_blocking<T, F>(work: F) -> Result<T, DraftMutationRefusal>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, DraftMutationRefusal> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|error| DraftMutationRefusal::StoreFailure {
            reason: format!("the review action ended unexpectedly: {error}"),
        })?
}

/// One pull request's current review-action state: the draft, the five
/// capabilities, the one blocking reason and the unfinished or last
/// operation. A state read may reconcile a paused operation's uncertain
/// writes with bounded provider reads, which is why it runs on the blocking
/// pool.
#[tauri::command]
pub async fn get_review_action_state(
    reference: PullRequestReference,
    svc: State<'_, AppService>,
) -> Result<ReviewActionState, DraftMutationRefusal> {
    let svc = svc.inner().clone();
    review_blocking(move || svc.review_action_state(&reference)).await
}

/// The current draft, created empty when none exists. A concurrent create
/// returns the same current draft rather than a competing one.
#[tauri::command]
pub async fn create_review_draft(
    reference: PullRequestReference,
    svc: State<'_, AppService>,
) -> Result<ReviewDraft, DraftMutationRefusal> {
    let svc = svc.inner().clone();
    review_blocking(move || svc.create_review_draft(&reference)).await
}

/// One revision-checked whole-draft edit. `expected_revision` is the
/// revision the composer read; a mismatch changes nothing and returns the
/// current draft in `StaleRevision`.
#[tauri::command]
pub async fn edit_review_draft(
    reference: PullRequestReference,
    expected_revision: u64,
    decision: ReviewDecision,
    summary: Option<String>,
    items: Vec<DraftItemInput>,
    svc: State<'_, AppService>,
) -> Result<ReviewDraft, DraftMutationRefusal> {
    let svc = svc.inner().clone();
    review_blocking(move || {
        svc.edit_review_draft(&reference, expected_revision, decision, summary, items)
    })
    .await
}

/// Explicit stale recovery: move the draft onto the cached detail's current
/// commits, preserving the summary and valid placements while unplacing every
/// inline item and reply whose anchor no longer exists. Never an automatic
/// remap.
#[tauri::command]
pub async fn recover_review_draft(
    reference: PullRequestReference,
    expected_revision: u64,
    svc: State<'_, AppService>,
) -> Result<ReviewDraft, DraftMutationRefusal> {
    let svc = svc.inner().clone();
    review_blocking(move || svc.recover_review_draft_stale_basis(&reference, expected_revision))
        .await
}

/// One immediate pull-request action: resolve or reopen a review thread,
/// merge, close or reopen the pull request. One cleared provider request,
/// sent at once; nothing is drafted or journalled.
#[tauri::command]
pub async fn act_on_pull_request(
    reference: PullRequestReference,
    action: PullRequestAction,
    svc: State<'_, AppService>,
) -> Result<(), PullRequestActionRefusal> {
    let svc = svc.inner().clone();
    tauri::async_runtime::spawn_blocking(move || svc.act_on_pull_request(&reference, &action))
        .await
        .map_err(|_| PullRequestActionRefusal::Uncertain)?
}

/// Start over: replace the current draft with a fresh empty one — a new UUID,
/// revision 1, the current basis and no content. Local-only; an older open
/// confirmation for the replaced UUID is refused at acceptance.
#[tauri::command]
pub async fn start_review_draft_over(
    reference: PullRequestReference,
    svc: State<'_, AppService>,
) -> Result<ReviewDraft, DraftMutationRefusal> {
    let svc = svc.inner().clone();
    review_blocking(move || svc.start_review_draft_over(&reference)).await
}

/// The initial submission path: freeze the expected revision, then persist
/// and run exactly that frozen operation. The reviewer's Submit in the
/// Finish-review sheet is the decision; no operating-system prompt asks it
/// again. The frozen draft never crosses IPC. Native-only: the web transport
/// has no arm for it.
#[tauri::command]
pub async fn submit_review(
    reference: PullRequestReference,
    expected_revision: u64,
    svc: State<'_, AppService>,
) -> Result<ReviewConfirmationOutcome, DraftMutationRefusal> {
    let svc = svc.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        review_confirmation::freeze_and_submit(&svc, &reference, expected_revision)
    })
    .await
    .map_err(|error| DraftMutationRefusal::StoreFailure {
        reason: format!("the review submission ended unexpectedly: {error}"),
    })?
}

/// Explicit Resume of one paused operation, under its execution lock. It
/// skips every confirmed step and stops at the first unresolved eligible one;
/// an uncertain or failed step refuses as not eligible and sends nothing.
#[tauri::command]
pub async fn resume_review_operation(
    reference: PullRequestReference,
    svc: State<'_, AppService>,
) -> Result<(), DraftMutationRefusal> {
    let svc = svc.inner().clone();
    review_blocking(move || svc.resume_review_operation(&reference)).await
}

/// Explicit Abandon of one unfinished operation: preserve confirmed and
/// uncertain effects, attempt provider cleanup only when current
/// authorisation permits it, and always make the local terminal transition.
#[tauri::command]
pub async fn abandon_review_operation(
    reference: PullRequestReference,
    svc: State<'_, AppService>,
) -> Result<(), DraftMutationRefusal> {
    let svc = svc.inner().clone();
    review_blocking(move || svc.abandon_review_operation(&reference)).await
}

#[tauri::command]
pub fn get_notifications_enabled(settings: State<'_, SharedSettings>) -> Result<bool, String> {
    Ok(settings.snapshot().notifications_enabled)
}

#[tauri::command]
pub fn set_notifications_enabled(
    enabled: bool,
    settings: State<'_, SharedSettings>,
) -> Result<(), String> {
    settings
        .set_notifications_enabled(enabled)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_collapsed_tree_node_ids(
    settings: State<'_, SharedSettings>,
) -> Result<Vec<String>, String> {
    Ok(settings.snapshot().collapsed_tree_node_ids)
}

#[tauri::command]
pub fn set_collapsed_tree_node_ids(
    ids: Vec<String>,
    settings: State<'_, SharedSettings>,
) -> Result<(), String> {
    settings
        .set_collapsed_tree_node_ids(ids)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_expanded_tree_node_ids(
    settings: State<'_, SharedSettings>,
) -> Result<Vec<String>, String> {
    Ok(settings.snapshot().expanded_tree_node_ids)
}

#[tauri::command]
pub fn set_expanded_tree_node_ids(
    ids: Vec<String>,
    settings: State<'_, SharedSettings>,
) -> Result<(), String> {
    settings
        .set_expanded_tree_node_ids(ids)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_favorite_change_ids(settings: State<'_, SharedSettings>) -> Result<Vec<String>, String> {
    Ok(settings.snapshot().favorite_change_ids)
}

/// Apply a favorites delta and return the merged list. Deltas (not whole-list
/// replacement) keep concurrent clients sharing this settings file from
/// erasing each other's favorites.
#[tauri::command]
pub fn update_favorite_change_ids(
    add: Vec<String>,
    remove: Vec<String>,
    settings: State<'_, SharedSettings>,
) -> Result<Vec<String>, String> {
    settings
        .update_favorite_change_ids(add, remove)
        .map_err(|e| e.to_string())
}

/// The identity payload for Settings › Identity: the saved configuration and
/// the candidates detected afresh from git. Async, and the git reads run on
/// the blocking pool inside the service.
#[tauri::command]
pub async fn get_identity(svc: State<'_, AppService>) -> Result<IdentityInfo, String> {
    svc.identity_info().await
}

/// The saved identity configuration alone, for the Dashboard's profile band:
/// no candidates, so no git process (`developer-identity`: *Bounded Candidate
/// Identity Detection*).
#[tauri::command]
pub fn get_identity_config(svc: State<'_, AppService>) -> Result<IdentityConfig, String> {
    Ok(svc.identity_config())
}

#[tauri::command]
pub fn set_display_name(
    name: Option<String>,
    settings: State<'_, SharedSettings>,
) -> Result<(), String> {
    settings.set_display_name(name).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn set_identity_aliases(
    aliases: Vec<Author>,
    settings: State<'_, SharedSettings>,
) -> Result<(), String> {
    settings
        .set_identity_aliases(aliases)
        .map_err(|e| e.to_string())
}

/// The embedded web-UI configuration (enabled + loopback port) for the
/// desktop-only "Web UI" settings section.
#[tauri::command]
pub fn get_web_config(settings: State<'_, SharedSettings>) -> Result<WebServerConfig, String> {
    Ok(settings.web_config())
}

/// Enable or disable the embedded web server. Persisted; applied on next launch.
#[tauri::command]
pub fn set_web_enabled(enabled: bool, settings: State<'_, SharedSettings>) -> Result<(), String> {
    settings.set_web_enabled(enabled).map_err(|e| e.to_string())
}

/// Set the embedded web server's loopback port. Persisted; applied on next launch.
#[tauri::command]
pub fn set_web_port(port: u16, settings: State<'_, SharedSettings>) -> Result<(), String> {
    settings.set_web_port(port).map_err(|e| e.to_string())
}

/// Enable or disable Tailscale Serve access for the web UI. Persisted; applied
/// when the server next builds its router (next launch).
#[tauri::command]
pub fn set_web_tailscale_enabled(
    enabled: bool,
    settings: State<'_, SharedSettings>,
) -> Result<(), String> {
    settings
        .set_web_tailscale_enabled(enabled)
        .map_err(|e| e.to_string())
}

/// Set the manual Tailscale MagicDNS-name override (empty clears it, restoring
/// auto-discovery).
#[tauri::command]
pub fn set_web_tailscale_name(
    name: Option<String>,
    settings: State<'_, SharedSettings>,
) -> Result<(), String> {
    settings
        .set_web_tailscale_name(name)
        .map_err(|e| e.to_string())
}

/// Replace the Tailscale per-user login allow-list (empty = trust the whole
/// tailnet).
#[tauri::command]
pub fn set_web_tailscale_allowed_logins(
    logins: Vec<String>,
    settings: State<'_, SharedSettings>,
) -> Result<(), String> {
    settings
        .set_web_tailscale_allowed_logins(logins)
        .map_err(|e| e.to_string())
}

/// The tailnet name the web server would currently trust — the manual override,
/// else discovered from local Tailscale state, else `None`. Lets the Settings
/// view show a resolved (or missing) name so a stale/absent one is diagnosable.
///
/// Async, with discovery on the blocking pool: `tailscale status --json` may
/// take up to its bound, and the window must keep painting meanwhile.
#[tauri::command]
pub async fn resolve_tailscale_name(
    settings: State<'_, SharedSettings>,
) -> Result<Option<String>, String> {
    let name = settings.web_config().tailscale.name;
    tauri::async_runtime::spawn_blocking(move || {
        specforge_web::tailscale::resolve_name(name.as_deref())
    })
    .await
    .map_err(|e| e.to_string())
}
