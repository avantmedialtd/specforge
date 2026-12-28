//! The `/api/invoke` command table.
//!
//! One arm per command the browser skin and terminal may drive, mirroring the
//! Tauri `#[command]` handlers in `specforge/commands.rs` — but both sides are
//! thin: they deserialize args and call the shared `AppService` /
//! `SettingsStore` / `WatcherManager` surface, where the real logic lives. New
//! served commands need a new arm here and a new arm in the Tauri crate, never
//! new routes.
//!
//! Commands that act on the serving host or write credentials deliberately
//! have **no** arm — `open_artifact_link`, `open_pull_request`, the window
//! openers and size setters, `launch_on_login`, `set_github_token` and
//! `set_bitbucket_credentials`. They fall through to the `unknown command`
//! error before any service method runs (`web-ui`: *Read-Only Parity With the
//! Desktop Frontend*; `settings-view`: *Provider Credential Editing Is
//! Desktop-Only*).
//!
//! Review actions have no arm here either, for a different reason: the browser
//! skin does review pull requests (`pull-request-actions`: *Pull-Request
//! Reviews in the Desktop App and the Browser Skin*), but that whole write
//! surface is `review.rs`, which the invoke handler consults before this
//! table, behind its own boundary (*Browser Review Actions Hold to the
//! Trusted Boundary*). Called directly, this table still answers
//! `unknown command` for every one of them.
//!
//! Argument keys are camelCase, matching what the frontend sends (Tauri maps
//! snake_case Rust params to camelCase on the JS side; the web transport sends
//! the same shape, so one `api.ts` serves both hosts).

use std::path::PathBuf;
use std::time::Duration;

use openspec_app::events::{
    EVENT_COMMIT_HISTORY_ENABLED_CHANGED, EVENT_DOCUMENT_WIDTH_CHANGED,
    EVENT_REVIEW_FILE_GROUPS_CHANGED, EVENT_REVIEW_SKIP_PATTERNS_CHANGED,
    EVENT_WORKSPACE_PRESENTATION_UPDATED,
};
use openspec_app::{
    AppService, Appearance, DocumentWidth, FileFilter, FileGroupsOutcome, PullRequestReference,
    ReviewFileGroup, SkipPatternsOutcome,
};
use openspec_core::{ArchiveScope, Author, FileScope, PaletteColor};
use serde::Deserialize;
use serde_json::Value;
use tokio::sync::broadcast;

/// Dispatch one command by name. Returns the JSON-serialised result, or an error
/// message the HTTP layer turns into a `{ "error": ... }` envelope. Unknown
/// commands are rejected (never silently ignored).
pub async fn dispatch(
    svc: &AppService,
    extra_tx: &broadcast::Sender<(String, Value)>,
    command: &str,
    args: Value,
) -> Result<Value, String> {
    let value = match command {
        // ---- Workspaces -------------------------------------------------
        "register_workspace" => {
            let a: PathArg = parse(args)?;
            to_val(svc.add_workspace(PathBuf::from(a.path)).await?)?
        }
        "unregister_workspace" => {
            let a: PathArg = parse(args)?;
            to_val(svc.remove_workspace(PathBuf::from(a.path)).await?)?
        }
        // Inline on purpose: memory only, under the registry's short lock
        // (git never runs while it is held).
        "list_workspaces" => to_val(svc.list_workspaces()?)?,
        "get_changes" => {
            let a: WorkspaceArg = parse(args)?;
            to_val(svc.changes_for(&PathBuf::from(a.workspace)))?
        }
        "get_workspace_views" => to_val(svc.workspace_views())?,
        "get_active_count" => to_val(svc.active_count())?,
        "set_workspace_presentation" => {
            let a: PresentationArg = parse(args)?;
            svc.set_workspace_presentation(
                PathBuf::from(a.uri),
                a.repo_id.map(PathBuf::from),
                a.display_name,
                a.color,
            )?;
            // Not a CacheEvent — emit on the app-event channel so the SSE stream
            // delivers `workspace-presentation-updated` to refetch the tree.
            let _ = extra_tx.send((
                EVENT_WORKSPACE_PRESENTATION_UPDATED.to_string(),
                Value::Null,
            ));
            Value::Null
        }
        "set_workspace_disabled" => {
            let a: DisabledArg = parse(args)?;
            svc.set_workspace_disabled(
                PathBuf::from(a.uri),
                a.repo_id.map(PathBuf::from),
                a.disabled,
            )
            .await?;
            let _ = extra_tx.send((
                EVENT_WORKSPACE_PRESENTATION_UPDATED.to_string(),
                Value::Null,
            ));
            Value::Null
        }

        // ---- Archive ----------------------------------------------------
        "archived_artifact_status" => {
            let a: ArchivedArg = parse(args)?;
            to_val(
                svc.archived_artifact_status(&PathBuf::from(a.workspace), &a.dir_name)
                    .await?,
            )?
        }
        "list_archived_rows" => {
            let a: ArchiveScopeArg = parse(args)?;
            to_val(svc.list_archived_rows(a.scope).await?)?
        }

        // ---- Artifacts --------------------------------------------------
        "read_artifact" => {
            let a: ReadArtifactArg = parse(args)?;
            to_val(
                svc.read_artifact(
                    &PathBuf::from(a.workspace),
                    &a.change_id,
                    &a.artifact_kind,
                    a.capability.as_deref(),
                )
                .await?,
            )?
        }
        "list_markdown_files" => {
            let a: RootArg = parse(args)?;
            to_val(svc.list_markdown_files(PathBuf::from(a.root)).await?)?
        }
        "list_workspace_file_rows" => {
            let a: FileScopeArg = parse(args)?;
            to_val(
                svc.list_workspace_file_rows(a.scope, a.compare_copies.unwrap_or(true))
                    .await?,
            )?
        }
        "read_workspace_file" => {
            let a: ReadWorkspaceFileArg = parse(args)?;
            to_val(
                svc.read_workspace_file(PathBuf::from(a.root), a.rel_path)
                    .await?,
            )?
        }
        // The browser has no window label to own a registration, so the
        // frontend mints a per-page client id and sends it here; the SSE
        // stream carries the same id and releases everything it owns when the
        // connection drops (see `sse.rs`). That is what makes a closed — or
        // killed — tab unable to strand a watch.
        "watch_document" => {
            let a: DocumentWatchArg = parse(args)?;
            to_val(
                svc.watch_document(&a.client_id, PathBuf::from(a.root), a.rel_path)
                    .await?,
            )?
        }
        "unwatch_document" => {
            let a: DocumentWatchArg = parse(args)?;
            svc.unwatch_document(&a.client_id, PathBuf::from(a.root), a.rel_path)
                .await;
            Value::Null
        }

        // ---- Desktop-only: opening artifact links -----------------------
        // Deliberately not mirrored (see the `web-ui` capability's *Link
        // Handling in the Browser Skin* requirement): the open operation acts
        // on the *serving host's* filesystem/OS, and a browser request must
        // never be able to make the server machine launch an application or
        // open a file. `MarkdownView` never invokes this command on the web
        // transport (`isWeb()` branches to a non-navigating affordance
        // instead), so reaching this arm at all means either a stale/crafted
        // client request — reject it the same clear way `launch_on_login`
        // does, rather than silently no-op or fall through as a generic
        // "unknown command".
        "open_artifact_link" => {
            return Err(
                "opening links is a desktop-only capability and is not available in the web UI"
                    .to_string(),
            )
        }
        // `open_pull_request` goes further and has NO arm at all, so it falls
        // through to `unknown command` below (`bitbucket-pull-requests`:
        // *Opening a Pull Request*, design D8): the transport simply has no
        // operation that opens a URL on the serving host. In the browser skin a
        // row links to its pull request's `/pr/...` address instead, and the
        // provider's page is the view header's opener-isolated link, an
        // `<a target="_blank" rel="noopener noreferrer">`.
        // `open_pull_request_is_an_unknown_command_on_the_web_transport` pins it.
        //
        // The pull-request viewer's three desktop-only commands have none
        // either, each pinned the same way by a test named for it
        // (`pull-request-viewer`: *Pull-Request Window*, *Desktop Link Opener*,
        // *Pull-Request Window Geometry*):
        // - `open_pull_request_link` would open a link on the serving host; the
        //   browser skin opens pull-request links as opener-isolated tabs;
        // - `open_pull_request_window` would open a window on the serving host;
        //   the browser skin's pull-request window is a tab it opens itself;
        // - `set_pull_request_window_size` sizes a native window, which this
        //   transport never opens.
        //
        // Credential editing is desktop-only too (`settings-view`: *Provider
        // Credential Editing Is Desktop-Only*): `set_github_token` and
        // `set_bitbucket_credentials` have no arm, so a crafted request cannot
        // store a secret in the serving host's keychain or replace one the
        // desktop put there. The getters stay mirrored and never return the
        // secret, which is what the browser skin's Settings reads.
        //
        // The review-action commands have no arm here on purpose
        // (`pull-request-actions`: *Pull-Request Reviews in the Desktop App
        // and the Browser Skin*): the invoke handler hands them to
        // `review.rs` before it ever reaches this table, so the browser
        // skin's provider-write surface and its boundary are one file. A
        // direct call of this function with one of their names is an
        // unknown command.

        // ---- Dashboard / garden -----------------------------------------
        "get_dashboard" => to_val(svc.dashboard().await?)?,
        "get_commit_garden" => to_val(svc.commit_garden().await?)?,

        // ---- Commit graph -----------------------------------------------
        "get_commit_graph" => {
            let a: CommitGraphArg = parse(args)?;
            to_val(svc.commit_graph(PathBuf::from(a.repo_id), a.limit).await?)?
        }
        "get_commit_detail" => {
            let a: CommitDetailArg = parse(args)?;
            to_val(svc.commit_detail(PathBuf::from(a.repo_id), a.sha).await?)?
        }
        "get_commit_diff" => {
            let a: CommitDiffArg = parse(args)?;
            to_val(
                svc.commit_diff(PathBuf::from(a.repo_id), a.sha, a.path, a.old_path)
                    .await?,
            )?
        }
        // An image file's versions take the arguments a file's load does.
        "get_commit_file_image" => {
            let a: CommitDiffArg = parse(args)?;
            to_val(
                svc.commit_file_image(PathBuf::from(a.repo_id), a.sha, a.path, a.old_path)
                    .await?,
            )?
        }
        // So does a file's text, read for context expansion.
        "get_commit_file_text" => {
            let a: CommitDiffArg = parse(args)?;
            to_val(
                svc.commit_file_text(PathBuf::from(a.repo_id), a.sha, a.path, a.old_path)
                    .await?,
            )?
        }

        // ---- Identity ---------------------------------------------------
        // The candidates' git reads run on the blocking pool inside the
        // service; the config alone reads no git at all.
        "get_identity" => to_val(svc.identity_info().await?)?,
        "get_identity_config" => to_val(svc.identity_config())?,
        "set_display_name" => {
            let a: NameArg = parse(args)?;
            svc.settings
                .set_display_name(a.name)
                .map_err(|e| e.to_string())?;
            Value::Null
        }
        "set_identity_aliases" => {
            let a: AliasesArg = parse(args)?;
            svc.settings
                .set_identity_aliases(a.aliases)
                .map_err(|e| e.to_string())?;
            Value::Null
        }
        // ---- Settings: quota / notifications ----------------------------
        "get_claude_quota" => to_val(svc.claude_quota())?,
        "get_claude_quota_enabled" => to_val(svc.settings.claude_quota_enabled())?,
        "set_claude_quota_enabled" => {
            let a: EnabledArg = parse(args)?;
            svc.settings
                .set_claude_quota_enabled(a.enabled)
                .map_err(|e| e.to_string())?;
            Value::Null
        }
        "get_chatgpt_quota" => to_val(svc.chatgpt_quota())?,
        "get_chatgpt_quota_enabled" => to_val(svc.settings.chatgpt_quota_enabled())?,
        "set_chatgpt_quota_enabled" => {
            let a: EnabledArg = parse(args)?;
            svc.settings
                .set_chatgpt_quota_enabled(a.enabled)
                .map_err(|e| e.to_string())?;
            Value::Null
        }
        // ---- Settings: the environment's proxy ---------------------------
        // Served here as on the desktop: `specforge-serve` is the frontend a
        // proxy-only machine most likely runs, and the setting only ever
        // selects the proxy the server's own environment already names. The
        // view carries variable names, never a value.
        "get_proxy_config" => to_val(svc.proxy_config())?,
        "set_use_env_proxy" => {
            let a: EnabledArg = parse(args)?;
            svc.set_use_env_proxy(a.enabled)
                .map_err(|e| e.to_string())?;
            Value::Null
        }
        // ---- Settings: BitBucket pull requests ---------------------------
        // The getter serves `BitbucketConfigView`, which never carries the
        // token: on a Tailscale or non-loopback bind this is reachable by
        // anyone who can reach the page.
        "get_bitbucket_config" => to_val(svc.settings.bitbucket_config_view())?,
        // The flag and the credential go through the service, the one path
        // every transport's write takes (`pull-request-viewer`: *Provider
        // Enabled Flags Stay Current*): disabling or saving drops the
        // provider's cached details, enabling inside a deadline publishes
        // `unavailable` at once, and a flag write raises
        // `pull-request-provider-changed` on the service's broadcast, which
        // reaches every tab and every desktop window. Nothing is sent on
        // `extra_tx`, which would reach this transport's tabs alone.
        "set_bitbucket_enabled" => {
            let a: EnabledArg = parse(args)?;
            svc.set_bitbucket_enabled(a.enabled)
                .map_err(|e| e.to_string())?;
            Value::Null
        }
        // Not a credential, so it is served here as the switch is. The store
        // refuses a value outside its range; the poller reads the setting on
        // its next tick.
        "set_bitbucket_refresh_secs" => {
            let a: SecsArg = parse(args)?;
            svc.settings
                .set_bitbucket_refresh_secs(a.secs)
                .map_err(|e| e.to_string())?;
            Value::Null
        }
        // Renamed from the provider-less `get_my_pull_requests`, which now
        // answers `unknown command` (`bitbucket-pull-requests`: *The
        // Snapshot Is Announced on the Cache Stream*).
        "get_bitbucket_pull_requests" => to_val(svc.bitbucket_pull_requests())?,

        // ---- Settings: GitHub pull requests ------------------------------
        // The getter serves `GithubConfigView`, which never carries the
        // token, for the same reason as the BitBucket getter above.
        "get_github_config" => to_val(svc.settings.github_config_view())?,
        // Through the service, as BitBucket's twins are above.
        "set_github_enabled" => {
            let a: EnabledArg = parse(args)?;
            svc.set_github_enabled(a.enabled)
                .map_err(|e| e.to_string())?;
            Value::Null
        }
        "set_github_refresh_secs" => {
            let a: SecsArg = parse(args)?;
            svc.settings
                .set_github_refresh_secs(a.secs)
                .map_err(|e| e.to_string())?;
            Value::Null
        }
        "get_github_pull_requests" => to_val(svc.github_pull_requests())?,
        // A pure read of in-memory state (plus, at most, one local
        // `git remote -v` per warm repository): no host-side effect, so
        // unlike `open_pull_request` it is served here too.
        "get_pull_request_links" => to_val(svc.pull_request_links().await)?,

        // ---- Pull-request viewer -----------------------------------------
        // Served here too. A read answers only for a pull request the host's
        // account already lists, through its row, and only while its provider
        // is enabled (`pull-request-viewer`: *Detail Reads Are Scoped to the
        // Snapshot*); review progress is the reader's local state, never a
        // write to either host (*Review Progress*). Each stored mark raises
        // `review-progress-changed` on the service's broadcast, never here.
        "get_pull_request_detail" => {
            let a: PullRequestDetailArg = parse(args)?;
            to_val(
                svc.pull_request_detail(a.reference, a.manual, a.cached_only)
                    .await,
            )?
        }
        "get_pull_request_file" => {
            let a: PullRequestFileArg = parse(args)?;
            to_val(
                svc.pull_request_file(&a.reference, &a.path, &a.head, &a.base)
                    .await,
            )?
        }
        "get_pull_request_file_image" => {
            let a: PullRequestFileArg = parse(args)?;
            to_val(
                svc.pull_request_file_image(&a.reference, &a.path, &a.head, &a.base)
                    .await,
            )?
        }
        // A read like the image read: no write, so it lives here, not among
        // the review arms.
        "get_pull_request_file_text" => {
            let a: PullRequestFileArg = parse(args)?;
            to_val(
                svc.pull_request_file_text(&a.reference, &a.path, &a.head, &a.base)
                    .await,
            )?
        }
        // The rail's commits read: no write either.
        "get_pull_request_commits" => {
            let a: PullRequestCommitsArg = parse(args)?;
            to_val(
                svc.pull_request_commits(&a.reference, &a.head, &a.base)
                    .await,
            )?
        }
        "get_pr_content_loading" => to_val(svc.pr_content_loading().await?)?,
        "set_pr_content_loading" => {
            let a: PrContentLoadingArg = parse(args)?;
            to_val(svc.set_pr_content_loading(a.preference, a.enabled).await?)?
        }
        "get_pull_request_content_image" => {
            let a: ContentImageArg = parse(args)?;
            to_val(
                svc.pull_request_content_image(a.reference, a.body_digest, a.source)
                    .await,
            )?
        }
        // ---- Pull requests: the update badges' baselines ----------------
        // Both read `pull-request-seen.json` afresh, so they run on the
        // blocking pool. A change is announced by the service's notice once
        // stored, as `set_appearance` is.
        "get_pull_request_seen" => {
            let svc = svc.clone();
            to_val(
                tokio::task::spawn_blocking(move || svc.pull_request_seen())
                    .await
                    .map_err(|e| e.to_string())?
                    .map_err(|e| e.to_string())?,
            )?
        }
        "update_pull_request_seen" => {
            let a: SeenUpdateArg = parse(args)?;
            let svc = svc.clone();
            tokio::task::spawn_blocking(move || svc.update_pull_request_seen(&a.update))
                .await
                .map_err(|e| e.to_string())?
                .map_err(|e| e.to_string())?;
            Value::Null
        }

        // They read `review-progress.json` afresh, and a mark or an inclusion
        // syncs its write, so they run on the blocking pool rather than on the
        // runtime.
        "get_review_progress" => {
            let a: ReferenceArg = parse(args)?;
            let svc = svc.clone();
            to_val(
                tokio::task::spawn_blocking(move || svc.review_progress(&a.reference))
                    .await
                    .map_err(|e| e.to_string())??,
            )?
        }
        "set_file_viewed" => {
            let a: FileViewedArg = parse(args)?;
            let svc = svc.clone();
            tokio::task::spawn_blocking(move || {
                svc.set_file_viewed(&a.reference, &a.path, a.viewed, &a.head, &a.base)
            })
            .await
            .map_err(|e| e.to_string())??;
            Value::Null
        }
        "set_hunk_viewed" => {
            let a: HunkViewedArg = parse(args)?;
            let svc = svc.clone();
            tokio::task::spawn_blocking(move || {
                svc.set_hunk_viewed(&a.reference, &a.path, a.hunk, a.viewed, &a.head, &a.base)
            })
            .await
            .map_err(|e| e.to_string())??;
            Value::Null
        }
        "set_file_included" => {
            let a: FileIncludedArg = parse(args)?;
            let svc = svc.clone();
            tokio::task::spawn_blocking(move || {
                svc.set_file_included(&a.reference, &a.path, a.included, &a.head, &a.base)
            })
            .await
            .map_err(|e| e.to_string())??;
            Value::Null
        }

        // ---- Settings: reading width -------------------------------------
        "get_document_width" => to_val(svc.settings.document_width())?,
        "set_document_width" => {
            let a: DocumentWidthArg = parse(args)?;
            svc.settings
                .set_document_width(a.width)
                .map_err(|e| e.to_string())?;
            // Not a CacheEvent — emit on the app-event channel so the SSE
            // stream delivers `document-width-changed` to every connected
            // surface, including a reader tab already open at the old width.
            let _ = extra_tx.send((
                EVENT_DOCUMENT_WIDTH_CHANGED.to_string(),
                serde_json::to_value(a.width).map_err(|e| e.to_string())?,
            ));
            Value::Null
        }

        // ---- Settings: appearance ------------------------------------------
        "get_appearance" => to_val(svc.settings.appearance())?,
        // Through the service, which raises `appearance-changed` on its own
        // broadcast once the pair is stored: the SSE stream's notice arm
        // carries it to every tab and the desktop's notice forwarder to every
        // window, whichever transport chose it. Nothing is sent on
        // `extra_tx`, which would reach this transport's tabs alone.
        "set_appearance" => {
            let a: AppearanceArg = parse(args)?;
            svc.set_appearance(a.appearance)
                .map_err(|e| e.to_string())?;
            Value::Null
        }

        // ---- Settings: default file filter --------------------------------
        "get_default_file_filter" => to_val(svc.settings.default_file_filter())?,
        // Announced by the service's notice once stored, as `set_appearance`.
        "set_default_file_filter" => {
            let a: FileFilterArg = parse(args)?;
            svc.set_default_file_filter(a.filter)
                .map_err(|e| e.to_string())?;
            Value::Null
        }

        // ---- Settings: commit history ------------------------------------
        "get_commit_history_enabled" => to_val(svc.settings.commit_history_enabled())?,
        "set_commit_history_enabled" => {
            let a: EnabledArg = parse(args)?;
            svc.settings
                .set_commit_history_enabled(a.enabled)
                .map_err(|e| e.to_string())?;
            // Not a CacheEvent — emit on the app-event channel so the SSE
            // stream tells every connected surface to add or drop its graph.
            let _ = extra_tx.send((
                EVENT_COMMIT_HISTORY_ENABLED_CHANGED.to_string(),
                Value::Bool(a.enabled),
            ));
            Value::Null
        }

        // ---- Settings: review file groups --------------------------------
        // Served here as on the desktop, on the skip patterns' terms below.
        "get_review_file_groups" => to_val(svc.settings.review_file_groups())?,
        "get_hidden_pull_request_repositories" => to_val(svc.hidden_pull_request_repositories())?,
        "set_pull_request_repository_visibility" => {
            let a: RepositoryVisibilityArg = parse(args)?;
            svc.set_pull_request_repository_visibility(&a.repository, a.visible)?;
            Value::Null
        }
        "get_draft_visibility" => to_val(svc.draft_visibility())?,
        "set_draft_visibility" => {
            let a: RepositoryVisibilityArg = parse(args)?;
            svc.set_draft_visibility(&a.repository, a.visible)?;
            Value::Null
        }
        "set_review_file_groups" => {
            let a: FileGroupsArg = parse(args)?;
            let outcome = svc.set_review_file_groups(&a.repository, a.groups)?;
            if let FileGroupsOutcome::Stored(payload) = &outcome {
                let _ = extra_tx.send((
                    EVENT_REVIEW_FILE_GROUPS_CHANGED.to_string(),
                    serde_json::to_value(payload).map_err(|e| e.to_string())?,
                ));
            }
            to_val(outcome)?
        }

        // ---- Settings: review skip patterns ------------------------------
        // Served here as on the desktop: the patterns are local state of the
        // person using SpecForge (`pull-request-viewer`: *Review Skip
        // Patterns*).
        "get_review_skip_patterns" => to_val(svc.settings.review_skip_patterns())?,
        "set_review_skip_patterns" => {
            let a: SkipPatternsArg = parse(args)?;
            let outcome = svc.set_review_skip_patterns(a.patterns)?;
            // Not a CacheEvent, nor a service notice — emit on the app-event
            // channel so the SSE stream tells every connected surface, as
            // `set_commit_history_enabled` does. A refused list stored
            // nothing, so it announces nothing.
            if let SkipPatternsOutcome::Stored(payload) = &outcome {
                let _ = extra_tx.send((
                    EVENT_REVIEW_SKIP_PATTERNS_CHANGED.to_string(),
                    serde_json::to_value(payload).map_err(|e| e.to_string())?,
                ));
            }
            to_val(outcome)?
        }

        "get_notifications_enabled" => to_val(svc.settings.snapshot().notifications_enabled)?,
        "set_notifications_enabled" => {
            let a: EnabledArg = parse(args)?;
            svc.settings
                .set_notifications_enabled(a.enabled)
                .map_err(|e| e.to_string())?;
            Value::Null
        }

        // ---- Settings: tree node state ----------------------------------
        "get_collapsed_tree_node_ids" => to_val(svc.settings.snapshot().collapsed_tree_node_ids)?,
        "set_collapsed_tree_node_ids" => {
            let a: IdsArg = parse(args)?;
            svc.settings
                .set_collapsed_tree_node_ids(a.ids)
                .map_err(|e| e.to_string())?;
            Value::Null
        }
        "get_expanded_tree_node_ids" => to_val(svc.settings.snapshot().expanded_tree_node_ids)?,
        "set_expanded_tree_node_ids" => {
            let a: IdsArg = parse(args)?;
            svc.settings
                .set_expanded_tree_node_ids(a.ids)
                .map_err(|e| e.to_string())?;
            Value::Null
        }
        "get_favorite_change_ids" => to_val(svc.settings.snapshot().favorite_change_ids)?,
        "update_favorite_change_ids" => {
            let a: FavoriteDeltaArg = parse(args)?;
            to_val(
                svc.settings
                    .update_favorite_change_ids(a.add, a.remove)
                    .map_err(|e| e.to_string())?,
            )?
        }

        // ---- Settings: WSL poll (Windows-only; null elsewhere) ----------
        "get_wsl_poll_interval_secs" => {
            #[cfg(target_os = "windows")]
            let v: Option<u64> = Some(svc.settings.wsl_poll_interval_secs());
            #[cfg(not(target_os = "windows"))]
            let v: Option<u64> = None;
            to_val(v)?
        }
        "set_wsl_poll_interval_secs" => {
            let a: SecsArg = parse(args)?;
            svc.settings
                .set_wsl_poll_interval_secs(a.secs)
                .map_err(|e| e.to_string())?;
            svc.watcher.set_poll_interval(Duration::from_secs(a.secs));
            Value::Null
        }

        // ---- Desktop-only: launch-on-login ------------------------------
        // Managed by the OS via the autostart plugin, which the headless server
        // has no access to. The web Settings view hides the control; if called
        // anyway, fail clearly rather than lie about success.
        "get_launch_on_login" | "set_launch_on_login" => {
            return Err(
                "launch-on-login is managed by the desktop app and is not available in the web UI"
                    .to_string(),
            )
        }

        other => return Err(format!("unknown command: {other}")),
    };
    Ok(value)
}

/// Serialize a command result to JSON.
fn to_val<T: serde::Serialize>(value: T) -> Result<Value, String> {
    serde_json::to_value(value).map_err(|e| format!("failed to serialize result: {e}"))
}

/// Deserialize a command's arguments object into its typed shape.
fn parse<T: serde::de::DeserializeOwned>(args: Value) -> Result<T, String> {
    serde_json::from_value(args).map_err(|e| format!("invalid arguments: {e}"))
}

// ---------------------------------------------------------------------------
// Argument shapes. camelCase to match the frontend's `invoke(cmd, args)` keys.
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PathArg {
    path: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WorkspaceArg {
    workspace: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ArchivedArg {
    workspace: String,
    dir_name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ArchiveScopeArg {
    scope: ArchiveScope,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FileScopeArg {
    scope: FileScope,
    compare_copies: Option<bool>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReadArtifactArg {
    workspace: String,
    change_id: String,
    artifact_kind: String,
    #[serde(default)]
    capability: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RootArg {
    root: String,
}

/// The argument of `update_pull_request_seen`, as `src/api.ts` sends it.
#[derive(Deserialize)]
struct SeenUpdateArg {
    update: openspec_app::PullRequestSeenUpdate,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReadWorkspaceFileArg {
    root: String,
    rel_path: String,
}

/// Arguments for the document-watch commands. `clientId` identifies the page
/// holding the registration — see the `watch_document` arm.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DocumentWatchArg {
    client_id: String,
    root: String,
    rel_path: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CommitGraphArg {
    repo_id: String,
    limit: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CommitDetailArg {
    repo_id: String,
    sha: String,
}

/// `oldPath` is sent for a renamed file only; `api.ts` leaves it out
/// otherwise, which reads as none.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CommitDiffArg {
    repo_id: String,
    sha: String,
    path: String,
    #[serde(default)]
    old_path: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct EnabledArg {
    enabled: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DocumentWidthArg {
    width: DocumentWidth,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AppearanceArg {
    appearance: Appearance,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FileFilterArg {
    filter: FileFilter,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PrContentLoadingArg {
    preference: openspec_app::PrContentPreference,
    enabled: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ContentImageArg {
    reference: PullRequestReference,
    body_digest: String,
    source: String,
}

/// The pull request a viewer command names: `{ provider, owner, repo, number }`,
/// whose own fields `PullRequestReference` renames to the camelCase
/// `src/api.ts` sends.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReferenceArg {
    reference: PullRequestReference,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PullRequestDetailArg {
    reference: PullRequestReference,
    manual: bool,
    cached_only: bool,
}

/// `path` is the file's key (`newPath ?? oldPath`), and `head` and `base` the
/// commits of the detail the view rendered.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PullRequestFileArg {
    reference: PullRequestReference,
    path: String,
    head: String,
    base: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PullRequestCommitsArg {
    reference: PullRequestReference,
    head: String,
    base: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FileViewedArg {
    reference: PullRequestReference,
    path: String,
    viewed: bool,
    head: String,
    base: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct HunkViewedArg {
    reference: PullRequestReference,
    path: String,
    hunk: usize,
    viewed: bool,
    head: String,
    base: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FileIncludedArg {
    reference: PullRequestReference,
    path: String,
    included: bool,
    head: String,
    base: String,
}

/// A repository and the list of file groups to store for it, the empty one
/// included. Always a list.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FileGroupsArg {
    repository: String,
    groups: Vec<ReviewFileGroup>,
}

#[derive(Deserialize)]
struct RepositoryVisibilityArg {
    repository: String,
    visible: bool,
}

/// The list of skip patterns to store, the empty one included. Always a
/// list: `null` or a missing key is refused as invalid arguments.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SkipPatternsArg {
    patterns: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NameArg {
    #[serde(default)]
    name: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AliasesArg {
    aliases: Vec<Author>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SecsArg {
    secs: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct IdsArg {
    ids: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FavoriteDeltaArg {
    add: Vec<String>,
    remove: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PresentationArg {
    uri: String,
    #[serde(default)]
    repo_id: Option<String>,
    #[serde(default)]
    display_name: Option<String>,
    #[serde(default)]
    color: Option<PaletteColor>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DisabledArg {
    uri: String,
    #[serde(default)]
    repo_id: Option<String>,
    disabled: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use openspec_app::{
        notice_envelope, PullRequestWindowGeometry, EVENT_PULL_REQUEST_PROVIDER_CHANGED,
    };
    use serde_json::json;

    /// `set_document_width` must announce itself on the app-event channel.
    ///
    /// This asserts the emit in the arm above, which nothing else does. The
    /// round-trip test in `tests/server.rs` drives the router without
    /// subscribing, so `broadcast::Sender::send` there returns `Err` with zero
    /// receivers and the arm's `let _ = ...` discards it — the emit could be
    /// deleted outright and that test would still pass. The `sse.rs` test is
    /// no help either: it publishes on `extra_tx` by hand, exercising the
    /// stream rather than the producer.
    ///
    /// The name is compared against the constant, not a string literal, so a
    /// rename that missed one transport fails here instead of silently
    /// splitting the two hosts' event vocabularies.
    #[tokio::test]
    async fn set_document_width_emits_the_change_event() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let (tx, mut rx) = broadcast::channel(8);

        dispatch(&svc, &tx, "set_document_width", json!({ "width": "full" }))
            .await
            .expect("set_document_width should succeed");

        let (name, payload) = rx.try_recv().expect("an event must have been emitted");
        assert_eq!(name, EVENT_DOCUMENT_WIDTH_CHANGED);
        assert_eq!(
            payload,
            Value::String("full".into()),
            "the payload carries the new rung, so a listener re-stamps without a round trip"
        );
    }

    /// `theme-system`: *The Appearance Persists and Reaches Every Window* and
    /// `settings-view`: *Appearance is offered in the browser skin*. The
    /// getter is routed and answers the default pair before anything is
    /// stored; the setter takes the frontend's literal argument JSON, stores
    /// both halves, and announces the pair as the service's notice — the one
    /// that reaches every tab and every desktop window — and never on
    /// `extra_tx`, which would reach this transport's tabs alone.
    #[tokio::test]
    async fn set_appearance_stores_the_pair_and_raises_the_service_notice() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let (tx, mut rx) = broadcast::channel(8);
        let mut notices = svc.subscribe_notices();

        let initial = dispatch(&svc, &tx, "get_appearance", json!({}))
            .await
            .expect("get_appearance should succeed");
        assert_eq!(initial, json!({ "theme": "forge", "scheme": "system" }));

        dispatch(
            &svc,
            &tx,
            "set_appearance",
            json!({ "appearance": { "theme": "folio", "scheme": "dark" } }),
        )
        .await
        .expect("set_appearance should succeed");

        let notice = notices.try_recv().expect("the service announced it");
        assert_eq!(
            notice_envelope(&notice),
            (
                openspec_app::EVENT_APPEARANCE_CHANGED,
                json!({ "theme": "folio", "scheme": "dark" })
            )
        );
        assert!(
            rx.try_recv().is_err(),
            "nothing on this transport's channel"
        );

        let read = dispatch(&svc, &tx, "get_appearance", json!({}))
            .await
            .expect("get_appearance should succeed");
        assert_eq!(
            read,
            json!({ "theme": "folio", "scheme": "dark" }),
            "the getter reads back what was stored"
        );
        assert!(notices.try_recv().is_err(), "and a read announces nothing");
    }

    /// The update badges' baselines over the web transport (`spec-browser`:
    /// *Update Baselines Are Kept by the Service*): read as a list of pairs,
    /// written as a change, announced by the service with what changed, and a
    /// change that alters nothing or is out of bounds announces nothing.
    #[tokio::test]
    async fn pull_request_seen_commands_store_and_raise_the_service_notice() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let (tx, mut rx) = broadcast::channel(8);
        let mut notices = svc.subscribe_notices();

        let initial = dispatch(&svc, &tx, "get_pull_request_seen", json!({}))
            .await
            .expect("get_pull_request_seen should succeed");
        assert_eq!(initial, json!([]));
        assert!(notices.try_recv().is_err(), "a read announces nothing");

        let first = json!({ "seed": [
            ["github/acme/api/1", "passing:0,0,0,0,0:abc:1:2"],
            ["bitbucket/acme/api/7", "none:0,0,0,0,0"],
        ] });
        dispatch(
            &svc,
            &tx,
            "update_pull_request_seen",
            json!({ "update": first }),
        )
        .await
        .expect("update_pull_request_seen should succeed");
        let notice = notices.try_recv().expect("the service announced it");
        assert_eq!(
            notice_envelope(&notice),
            (
                openspec_app::events::EVENT_PULL_REQUEST_SEEN_CHANGED,
                json!({ "set": first["seed"], "remove": [] })
            )
        );
        assert!(
            rx.try_recv().is_err(),
            "nothing on this transport's channel"
        );

        dispatch(
            &svc,
            &tx,
            "update_pull_request_seen",
            json!({ "update": {
                "seed": [["github/acme/api/1", "pending:0,0,0,0,0"]],
                "set": [["github/acme/api/1", "failing:0,0,0,0,0:abc:1:2"]],
                "remove": ["bitbucket/acme/api/7", "github/acme/api/9"],
            } }),
        )
        .await
        .expect("update_pull_request_seen should succeed");
        let notice = notices.try_recv().expect("the service announced it");
        assert_eq!(
            notice_envelope(&notice).1,
            json!({
                "set": [["github/acme/api/1", "failing:0,0,0,0,0:abc:1:2"]],
                "remove": ["bitbucket/acme/api/7"],
            })
        );
        let read = dispatch(&svc, &tx, "get_pull_request_seen", json!({}))
            .await
            .expect("get_pull_request_seen should succeed");
        assert_eq!(
            read,
            json!([["github/acme/api/1", "failing:0,0,0,0,0:abc:1:2"]]),
            "the getter reads back what was stored"
        );

        dispatch(
            &svc,
            &tx,
            "update_pull_request_seen",
            json!({ "update": {
                "seed": [["github/acme/api/1", "pending:0,0,0,0,0"]],
                "adopt": [["github/acme/api/1", "pending:0,0,0,0,0", "pending:0,0,0,0,0:abc:1:2"]],
                "remove": ["github/acme/api/9"],
            } }),
        )
        .await
        .expect("an update that alters nothing still succeeds");
        assert!(notices.try_recv().is_err(), "and announces nothing");

        // An adoption over the baseline that is held is stored and announced.
        dispatch(
            &svc,
            &tx,
            "update_pull_request_seen",
            json!({ "update": { "adopt": [[
                "github/acme/api/1",
                "failing:0,0,0,0,0:abc:1:2",
                "failing:0,0,0,0,0:def:2:2",
            ]] } }),
        )
        .await
        .expect("update_pull_request_seen should succeed");
        let notice = notices.try_recv().expect("the service announced it");
        assert_eq!(
            notice_envelope(&notice).1,
            json!({ "set": [["github/acme/api/1", "failing:0,0,0,0,0:def:2:2"]], "remove": [] })
        );
        let read = dispatch(&svc, &tx, "get_pull_request_seen", json!({}))
            .await
            .unwrap();

        for refused in [
            json!({}),
            json!({ "change": { "set": [["github/acme/api/2", "none:"]] } }),
            json!({ "update": { "set": [["", "none:"]] } }),
            json!({ "update": { "seed": [["github/acme/api/2", "b".repeat(257)]] } }),
            json!({ "update": { "set": [["github/acme/api/2"]] } }),
        ] {
            assert!(
                dispatch(&svc, &tx, "update_pull_request_seen", refused.clone())
                    .await
                    .is_err(),
                "{refused}"
            );
        }
        assert!(
            notices.try_recv().is_err(),
            "a refused write announces nothing"
        );
        assert_eq!(
            dispatch(&svc, &tx, "get_pull_request_seen", json!({}))
                .await
                .unwrap(),
            read,
            "and stores nothing"
        );
    }

    #[tokio::test]
    async fn default_file_filter_commands_store_and_raise_the_service_notice() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let (tx, mut rx) = broadcast::channel(8);
        let mut notices = svc.subscribe_notices();

        let initial = dispatch(&svc, &tx, "get_default_file_filter", json!({}))
            .await
            .expect("get_default_file_filter should succeed");
        assert_eq!(initial, json!("all"));
        assert!(notices.try_recv().is_err(), "a read announces nothing");

        dispatch(
            &svc,
            &tx,
            "set_default_file_filter",
            json!({ "filter": "unreviewed" }),
        )
        .await
        .expect("set_default_file_filter should succeed");

        let notice = notices.try_recv().expect("the service announced it");
        assert_eq!(
            notice_envelope(&notice),
            (
                openspec_app::events::EVENT_DEFAULT_FILE_FILTER_CHANGED,
                json!("unreviewed")
            )
        );
        assert!(
            rx.try_recv().is_err(),
            "nothing on this transport's channel"
        );
        let read = dispatch(&svc, &tx, "get_default_file_filter", json!({}))
            .await
            .expect("get_default_file_filter should succeed");
        assert_eq!(
            read,
            json!("unreviewed"),
            "the getter reads back what was stored"
        );

        assert!(
            dispatch(&svc, &tx, "set_default_file_filter", json!({}))
                .await
                .is_err(),
            "a write without a filter is refused"
        );
        assert!(notices.try_recv().is_err(), "and announces nothing");
    }

    #[tokio::test]
    async fn pr_content_loading_commands_share_service_authority_and_notices() {
        let dir = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(dir.path().into());
        let (tx, mut extra) = broadcast::channel(16);
        let mut notices = svc.subscribe_notices();
        assert_eq!(
            dispatch(&svc, &tx, "get_pr_content_loading", json!({}))
                .await
                .unwrap(),
            json!({"autoShowImages": false, "autoLoadLargeDiffs": false})
        );
        let pair = dispatch(
            &svc,
            &tx,
            "set_pr_content_loading",
            json!({"preference": "autoShowImages", "enabled": true}),
        )
        .await
        .unwrap();
        assert_eq!(
            pair,
            json!({"autoShowImages": true, "autoLoadLargeDiffs": false})
        );
        let notice = notices.try_recv().unwrap();
        assert_eq!(
            openspec_app::notice_envelope(&notice),
            ("pr-content-loading-changed", pair.clone())
        );
        assert!(extra.try_recv().is_err(), "only the service broadcasts");
        assert_eq!(
            dispatch(&svc, &tx, "get_pr_content_loading", json!({}))
                .await
                .unwrap(),
            pair
        );
        assert!(dispatch(
            &svc,
            &tx,
            "set_pr_content_loading",
            json!({"preference": "invalid", "enabled": true})
        )
        .await
        .is_err());
        assert!(notices.try_recv().is_err());
        let outcome = dispatch(
            &svc,
            &tx,
            "get_pull_request_content_image",
            json!({
                "reference": {"provider":"github","owner":"acme","repo":"api","number":42},
                "bodyDigest":"caller-only", "source":"https://images.example/a?sig=secret"
            }),
        )
        .await
        .unwrap();
        assert_eq!(outcome, json!({"kind":"stale"}));
        assert!(dispatch(
            &svc,
            &tx,
            "get_pull_request_content_image",
            json!({
                "reference": {"provider":"github","owner":"acme","repo":"api","number":42},
                "body_digest":"wrong wire key", "source":"https://images.example/a"
            })
        )
        .await
        .is_err());
    }

    /// An unrecognised half sent by the frontend is accepted as its default,
    /// as `set_document_width` accepts an unknown rung: the pair is never an
    /// error to send, so a newer bundle against an older server cannot fail
    /// the control outright.
    #[tokio::test]
    async fn set_appearance_folds_an_unknown_half_to_its_default() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let (tx, _rx) = broadcast::channel(8);

        dispatch(
            &svc,
            &tx,
            "set_appearance",
            json!({ "appearance": { "theme": "neon", "scheme": "light" } }),
        )
        .await
        .expect("set_appearance should succeed");

        assert_eq!(
            to_val(svc.settings.appearance()).unwrap(),
            json!({ "theme": "forge", "scheme": "light" })
        );
    }

    /// The proxy setting is served to the browser skin with the frontend's
    /// literal argument JSON: stored by the setter, and read back by the
    /// getter as the camelCase view, which names variables and has no field
    /// for a value (`outbound-https-trust`: *A Proxy Is Honoured Only on
    /// Request*).
    #[tokio::test]
    async fn the_proxy_setting_is_served_on_the_web_transport() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let (tx, _rx) = broadcast::channel(8);

        let before = dispatch(&svc, &tx, "get_proxy_config", json!({}))
            .await
            .expect("get_proxy_config should succeed");
        assert_eq!(before["enabled"], false);

        dispatch(&svc, &tx, "set_use_env_proxy", json!({ "enabled": true }))
            .await
            .expect("set_use_env_proxy should succeed");
        assert!(svc.settings.use_env_proxy(), "persisted");

        let after = dispatch(&svc, &tx, "get_proxy_config", json!({}))
            .await
            .unwrap();
        assert_eq!(after["enabled"], true);
        let mut keys: Vec<_> = after.as_object().unwrap().keys().cloned().collect();
        keys.sort();
        assert_eq!(keys, ["enabled", "usable", "variables"]);
    }

    /// The Commit history switch must reach a connected browser skin, not only
    /// the desktop webview: an open tab adds or drops its graph from this event
    /// (`commit-graph`: *Commit History Can Be Turned Off*). Compared against
    /// the constant for the reason the reading-width test above gives, and with
    /// the frontend's literal argument JSON, since a missing or misnamed arm
    /// fails only at runtime in the browser.
    #[tokio::test]
    async fn set_commit_history_enabled_emits_the_change_event() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let (tx, mut rx) = broadcast::channel(8);

        dispatch(
            &svc,
            &tx,
            "set_commit_history_enabled",
            json!({ "enabled": false }),
        )
        .await
        .expect("set_commit_history_enabled should succeed");

        let (name, payload) = rx.try_recv().expect("an event must have been emitted");
        assert_eq!(name, EVENT_COMMIT_HISTORY_ENABLED_CHANGED);
        assert_eq!(payload, Value::Bool(false), "the payload is the new value");
        assert!(
            !svc.settings.commit_history_enabled(),
            "and it was persisted"
        );

        let read = dispatch(&svc, &tx, "get_commit_history_enabled", json!({}))
            .await
            .expect("get_commit_history_enabled should succeed");
        assert_eq!(
            read,
            Value::Bool(false),
            "the getter is routed and reads it back"
        );
        assert!(rx.try_recv().is_err(), "and a read announces nothing");
    }

    /// The Dashboard's profile band reads the saved identity configuration
    /// through `get_identity_config` on this transport too, in the camelCase
    /// shape `src/types.ts` mirrors, and with no candidates attached.
    #[tokio::test]
    async fn get_identity_config_returns_the_saved_config_in_camel_case() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let (tx, _rx) = broadcast::channel(8);
        dispatch(&svc, &tx, "set_display_name", json!({ "name": "Ada" }))
            .await
            .unwrap();
        dispatch(
            &svc,
            &tx,
            "set_identity_aliases",
            json!({ "aliases": [{ "name": "Ada L", "email": "ada@example.com" }] }),
        )
        .await
        .unwrap();

        let config = dispatch(&svc, &tx, "get_identity_config", Value::Null)
            .await
            .expect("get_identity_config is routed");
        assert_eq!(
            config,
            json!({
                "displayName": "Ada",
                "aliases": [{ "name": "Ada L", "email": "ada@example.com" }],
            })
        );

        // `get_identity` keeps its shape: the same config, plus candidates.
        let info = dispatch(&svc, &tx, "get_identity", Value::Null)
            .await
            .expect("get_identity is routed");
        assert_eq!(info["config"], config);
        assert!(info["candidates"].is_array());
        let mut keys: Vec<&str> = info
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        assert_eq!(keys, vec!["candidates", "config"]);
    }

    /// `archived_artifact_status` is awaited on this transport now, and keeps
    /// its arguments, its refusal and its payload.
    #[tokio::test]
    async fn archived_artifact_status_keeps_its_wire_shape() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let (tx, _rx) = broadcast::channel(8);
        let roots = tempfile::tempdir().unwrap();
        let ws = roots.path().join("ws");
        let archived = ws.join("openspec/changes/archive/2026-01-01-add-x");
        std::fs::create_dir_all(&archived).unwrap();
        std::fs::write(archived.join("proposal.md"), "# X").unwrap();
        dispatch(&svc, &tx, "register_workspace", json!({ "path": ws }))
            .await
            .unwrap();

        let status = dispatch(
            &svc,
            &tx,
            "archived_artifact_status",
            json!({ "workspace": ws, "dirName": "2026-01-01-add-x" }),
        )
        .await
        .expect("archived_artifact_status is routed");
        assert_eq!(status["proposal"], Value::Bool(true));
        assert_eq!(status["tasks"], Value::Bool(false));

        let err = dispatch(
            &svc,
            &tx,
            "archived_artifact_status",
            json!({ "workspace": roots.path(), "dirName": "2026-01-01-add-x" }),
        )
        .await
        .expect_err("an unregistered workspace is refused");
        assert_eq!(err, "unregistered workspace");
    }

    /// The file browser's union listing must be reachable through THIS
    /// transport, with the literal argument JSON `src/api.ts` sends.
    ///
    /// Two runtime-only failures meet here and nothing else can see either.
    /// A missing arm compiles, passes `tsc` and `cargo test`, and fails only in
    /// the browser with `unknown command`. And `FileScope` is an enum with
    /// struct variants, where `rename_all` alone leaves the inner field
    /// snake_case — `ArchiveScope` shipped exactly that way and every
    /// repository-scoped listing failed with `missing field repo_id`, with the
    /// whole suite green.
    ///
    /// The assertion is the *authorization* refusal, which is reached only
    /// after the command has been routed and its arguments deserialized: an
    /// unrouted command or an unparsed `repoId` produces a different message.
    #[tokio::test]
    async fn list_workspace_file_rows_is_routed_and_parses_the_frontends_json() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let (tx, _rx) = broadcast::channel(8);

        let err = dispatch(
            &svc,
            &tx,
            "list_workspace_file_rows",
            json!({ "scope": { "kind": "repo", "repoId": "/nope/.git" } }),
        )
        .await
        .expect_err("an unregistered repository is refused");
        assert_eq!(err, "unregistered repository");

        let err = dispatch(
            &svc,
            &tx,
            "list_workspace_file_rows",
            json!({ "scope": { "kind": "flat", "workspace": "/nope" } }),
        )
        .await
        .expect_err("an unregistered workspace is refused");
        assert_eq!(err, "unregistered workspace");
    }

    #[tokio::test]
    async fn workspace_file_preview_uses_the_same_path_as_the_listing() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_owned());
        let (tx, _rx) = broadcast::channel(8);
        let workspace = tempfile::tempdir().unwrap();
        let root = workspace.path();
        std::fs::create_dir(root.join("openspec")).unwrap();
        std::fs::write(root.join("source.ts"), "let x = 1").unwrap();
        dispatch(&svc, &tx, "register_workspace", json!({ "path": root }))
            .await
            .unwrap();
        let rows = dispatch(
            &svc,
            &tx,
            "list_workspace_file_rows",
            json!({
                "scope": {"kind": "flat", "workspace": root}, "compareCopies": false
            }),
        )
        .await
        .unwrap();
        assert_eq!(rows[0]["path"], "source.ts");
        let preview = dispatch(
            &svc,
            &tx,
            "read_workspace_file",
            json!({
                "root": root, "relPath": rows[0]["path"]
            }),
        )
        .await
        .unwrap();
        assert_eq!(preview, json!({"kind":"text", "body":"let x = 1"}));
    }

    /// Both commit reads must be reachable through THIS transport with the
    /// literal argument JSON `src/api.ts` sends: `get_commit_detail`, and
    /// `get_commit_diff` with `oldPath`, as a renamed file's "Load diff" sends
    /// it, and without, as every other file's does.
    ///
    /// The assertion is the registration refusal, which is reached only once
    /// the arm has routed the command and parsed its arguments, past the
    /// object-id check the valid sha clears: an unrouted command, or arguments
    /// that do not parse, fail with a different message.
    #[tokio::test]
    async fn commit_reads_are_routed_and_parse_the_frontends_json() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let (tx, _rx) = broadcast::channel(8);
        let sha = "0123456789abcdef0123456789abcdef01234567";

        for (command, args) in [
            (
                "get_commit_detail",
                json!({ "repoId": "/nope/.git", "sha": sha }),
            ),
            (
                "get_commit_diff",
                json!({
                    "repoId": "/nope/.git",
                    "sha": sha,
                    "path": "src/new.ts",
                    "oldPath": "src/old.ts",
                }),
            ),
            (
                "get_commit_diff",
                json!({ "repoId": "/nope/.git", "sha": sha, "path": "src/new.ts" }),
            ),
            (
                "get_commit_file_image",
                json!({
                    "repoId": "/nope/.git",
                    "sha": sha,
                    "path": "icons/new.png",
                    "oldPath": "icons/old.png",
                }),
            ),
            (
                "get_commit_file_image",
                json!({ "repoId": "/nope/.git", "sha": sha, "path": "icons/app.png" }),
            ),
            (
                "get_commit_file_text",
                json!({
                    "repoId": "/nope/.git",
                    "sha": sha,
                    "path": "src/new.ts",
                    "oldPath": "src/old.ts",
                }),
            ),
            (
                "get_commit_file_text",
                json!({ "repoId": "/nope/.git", "sha": sha, "path": "src/app.ts" }),
            ),
        ] {
            let err = dispatch(&svc, &tx, command, args.clone())
                .await
                .expect_err("an unregistered repository is refused");
            assert_eq!(err, "unregistered repository", "{command} {args}");
        }
    }

    /// The provider-less getter is retired: a script still calling it gets
    /// the exact unknown-command error rather than silently BitBucket data
    /// (`bitbucket-pull-requests`: *The Snapshot Is Announced on the Cache
    /// Stream*).
    #[tokio::test]
    async fn get_my_pull_requests_is_an_unknown_command() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let (tx, _rx) = broadcast::channel(8);

        let err = dispatch(&svc, &tx, "get_my_pull_requests", json!({}))
            .await
            .expect_err("the old name is gone");
        assert_eq!(err, "unknown command: get_my_pull_requests");
        let renamed = dispatch(&svc, &tx, "get_bitbucket_pull_requests", json!({}))
            .await
            .expect("the renamed getter answers");
        assert_eq!(renamed["status"], "disabled");
    }

    /// The provider config getters stay mirrored, and their safe view carries
    /// no credential — only availability and source state. The setters that
    /// would change one are desktop-only (`settings-view`: *Provider
    /// Credential Editing Is Desktop-Only*); the table test below pins their
    /// refusal. The snapshot getter still serves the two-list shape.
    #[tokio::test]
    async fn provider_config_getters_serve_the_safe_view_without_credentials() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let (tx, _rx) = broadcast::channel(8);

        for (command, provider) in [
            ("get_github_config", "github"),
            ("get_bitbucket_config", "bitbucket"),
        ] {
            let view = dispatch(&svc, &tx, command, json!({}))
                .await
                .expect("the getter answers");
            let mut keys: Vec<&str> = view
                .as_object()
                .unwrap()
                .keys()
                .map(String::as_str)
                .collect();
            keys.sort();
            assert_eq!(
                keys,
                [
                    "activeSource",
                    "credentialAvailable",
                    "enabled",
                    "refreshSecs",
                    "storedSource",
                ],
                "{provider}"
            );
            assert_eq!(view["credentialAvailable"], false, "{provider}");
            assert_eq!(view["enabled"], false, "{provider}");
            let text = view.to_string();
            for forbidden in ["token", "apiToken", "s3cret", "ghp_"] {
                assert!(
                    !text.contains(forbidden),
                    "{provider} config leaked `{forbidden}`: {view}"
                );
            }
        }

        let snapshot = dispatch(&svc, &tx, "get_github_pull_requests", json!({}))
            .await
            .expect("get_github_pull_requests should succeed");
        assert_eq!(snapshot["status"], "disabled");
        assert!(snapshot["authored"].is_array());
        assert!(snapshot["reviewRequested"].is_array());
    }

    /// The links snapshot is served over the web transport and has the shape
    /// the frontend mirrors: the links from both ends, and each pull request's
    /// repositories. With nothing enabled it is empty and announces nothing.
    #[tokio::test]
    async fn get_pull_request_links_returns_the_snapshot_shape() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let (tx, mut rx) = broadcast::channel(8);

        let links = dispatch(&svc, &tx, "get_pull_request_links", json!({}))
            .await
            .expect("get_pull_request_links should succeed");

        assert_eq!(
            links,
            json!({ "worktrees": [], "pullRequests": [], "repositories": [] })
        );
        assert!(rx.try_recv().is_err(), "a read is not a change");
    }

    /// The web transport must have no operation that opens a URL on the
    /// serving host (`web-ui`: *Link Handling in the Browser Skin*). Asserted
    /// as the exact unknown-command error, so a later "helpful" arm — even one
    /// that refused — would fail here and have to argue its case.
    #[tokio::test]
    async fn open_pull_request_is_an_unknown_command_on_the_web_transport() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let (tx, mut rx) = broadcast::channel(8);

        let err = dispatch(
            &svc,
            &tx,
            "open_pull_request",
            json!({ "url": "https://bitbucket.org/acme/app/pull-requests/7" }),
        )
        .await
        .expect_err("the web transport cannot open a pull request");

        assert_eq!(err, "unknown command: open_pull_request");
        assert!(rx.try_recv().is_err(), "and nothing was announced");
    }

    /// The pull request `src/api.ts` names, as the literal JSON it sends.
    fn reference_json(provider: &str) -> Value {
        json!({ "provider": provider, "owner": "acme", "repo": "api", "number": 42 })
    }

    const HEAD: &str = "0123456789abcdef0123456789abcdef01234567";
    const BASE: &str = "89abcdef0123456789abcdef0123456789abcdef";

    fn now_unix() -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs()
    }

    /// `get_pull_request_detail` takes the camelCase arguments `src/api.ts`
    /// sends, `cachedOnly` included, and for a pull request in no snapshot
    /// answers before any request: refused while GitHub is off, then not
    /// listed, or not cached for a cache-only call. It spends nothing of
    /// GitHub's detail budget and announces nothing on either channel
    /// (`pull-request-viewer`: *Detail Reads Are Scoped to the Snapshot*).
    #[tokio::test]
    async fn get_pull_request_detail_outside_the_snapshot_sends_nothing() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let (tx, mut rx) = broadcast::channel(8);
        let ask = |cached_only: bool| {
            json!({
                "reference": reference_json("github"),
                "manual": false,
                "cachedOnly": cached_only,
            })
        };

        let refused = dispatch(&svc, &tx, "get_pull_request_detail", ask(false))
            .await
            .expect("every answer is an outcome");
        assert_eq!(refused, json!({ "kind": "refused" }), "GitHub is off");

        svc.set_github_enabled(true).unwrap();
        let mut notices = svc.subscribe_notices();
        let not_listed = dispatch(&svc, &tx, "get_pull_request_detail", ask(false))
            .await
            .expect("every answer is an outcome");
        assert_eq!(not_listed, json!({ "kind": "notListed" }));
        let not_cached = dispatch(&svc, &tx, "get_pull_request_detail", ask(true))
            .await
            .expect("every answer is an outcome");
        assert_eq!(
            not_cached,
            json!({ "kind": "notCached" }),
            "`cachedOnly` was read"
        );

        assert_eq!(svc.github_limits.spent(now_unix()), 0, "nothing was sent");
        assert_eq!(svc.github_limits.in_flight(), 0);
        assert!(rx.try_recv().is_err(), "a read announces nothing");
        assert!(notices.try_recv().is_err());
    }

    /// `get_pull_request_file` takes its four arguments as `src/api.ts` sends
    /// them, and with nothing cached answers `changed`, an answer reached
    /// only once they parse, so the view reads the pull request again.
    #[tokio::test]
    async fn get_pull_request_file_answers_changed_with_nothing_cached() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let (tx, _rx) = broadcast::channel(8);
        svc.set_bitbucket_enabled(true).unwrap();

        let err = dispatch(
            &svc,
            &tx,
            "get_pull_request_file",
            json!({
                "reference": reference_json("bitbucket"),
                "path": "src/lib.rs",
                "head": HEAD,
                "base": BASE,
            }),
        )
        .await
        .expect("an outcome, not an error");
        assert_eq!(err, json!({ "kind": "changed" }));
    }

    /// `pull-request-viewer`: *The browser skin reads images*:
    /// `get_pull_request_file_image` takes its four arguments as `src/api.ts`
    /// sends them, and answers as the desktop application would: `changed`
    /// with nothing cached, and `failed` with `refused` while its provider is
    /// disabled.
    #[tokio::test]
    async fn get_pull_request_file_image_is_served_on_the_web_transport() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let (tx, _rx) = broadcast::channel(8);
        svc.set_bitbucket_enabled(true).unwrap();
        let ask = |provider: &str| {
            json!({
                "reference": reference_json(provider),
                "path": "icons/app.png",
                "head": HEAD,
                "base": BASE,
            })
        };

        let changed = dispatch(&svc, &tx, "get_pull_request_file_image", ask("bitbucket"))
            .await
            .expect("an outcome, not an error");
        assert_eq!(changed, json!({ "kind": "changed" }));
        let refused = dispatch(&svc, &tx, "get_pull_request_file_image", ask("github"))
            .await
            .expect("an outcome, not an error");
        assert_eq!(
            refused,
            json!({ "kind": "failed", "reason": "refused", "untilUnix": null })
        );
    }

    /// `pull-request-viewer`: *Pull-Request File Text Reads*, in the browser
    /// skin: `get_pull_request_file_text` takes its four arguments as
    /// `src/api.ts` sends them, and answers as the desktop application would:
    /// `changed` with nothing cached, and `failed` with `refused` while its
    /// provider is disabled.
    #[tokio::test]
    async fn get_pull_request_file_text_is_served_on_the_web_transport() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let (tx, _rx) = broadcast::channel(8);
        svc.set_github_enabled(true).unwrap();
        let ask = |provider: &str| {
            json!({
                "reference": reference_json(provider),
                "path": "src/app.ts",
                "head": HEAD,
                "base": BASE,
            })
        };

        let changed = dispatch(&svc, &tx, "get_pull_request_file_text", ask("github"))
            .await
            .expect("an outcome, not an error");
        assert_eq!(changed, json!({ "kind": "changed" }));
        let refused = dispatch(&svc, &tx, "get_pull_request_file_text", ask("bitbucket"))
            .await
            .expect("an outcome, not an error");
        assert_eq!(
            refused,
            json!({ "kind": "failed", "reason": "refused", "untilUnix": null })
        );
    }

    /// `pull-request-viewer`: *Pull-Request Commit Reads*, in the browser
    /// skin: `get_pull_request_commits` takes its three arguments as
    /// `src/api.ts` sends them, and answers as the desktop application
    /// would: `changed` with nothing cached, and `failed` with `refused`
    /// while its provider is disabled.
    #[tokio::test]
    async fn get_pull_request_commits_is_served_on_the_web_transport() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let (tx, _rx) = broadcast::channel(8);
        svc.set_github_enabled(true).unwrap();
        let ask = |provider: &str| json!({ "reference": reference_json(provider), "head": HEAD, "base": BASE });

        let changed = dispatch(&svc, &tx, "get_pull_request_commits", ask("github"))
            .await
            .expect("an outcome, not an error");
        assert_eq!(changed, json!({ "kind": "changed" }));
        let refused = dispatch(&svc, &tx, "get_pull_request_commits", ask("bitbucket"))
            .await
            .expect("an outcome, not an error");
        assert_eq!(
            refused,
            json!({ "kind": "failed", "reason": "refused", "untilUnix": null })
        );
    }

    /// A mark needs a cached detail to key the file from: without one,
    /// `set_file_viewed` — routed with the arguments `src/api.ts` sends — is
    /// refused, `review-progress.json` is never created, and nothing is
    /// announced (`pull-request-viewer`: *Review Progress*).
    #[tokio::test]
    async fn set_file_viewed_without_a_cached_detail_is_refused_and_stores_nothing() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let (tx, mut rx) = broadcast::channel(8);
        svc.set_github_enabled(true).unwrap();
        let mut notices = svc.subscribe_notices();

        let err = dispatch(
            &svc,
            &tx,
            "set_file_viewed",
            json!({
                "reference": reference_json("github"),
                "path": "src/lib.rs",
                "viewed": true,
                "head": HEAD,
                "base": BASE,
            }),
        )
        .await
        .expect_err("nothing is cached to key the file from");
        assert_eq!(err, "no detail of this pull request is cached");
        assert!(
            !cfg.path().join("review-progress.json").exists(),
            "nothing was stored"
        );
        assert!(notices.try_recv().is_err(), "nothing was announced");
        assert!(rx.try_recv().is_err());
    }

    /// `set_hunk_viewed` is routed with the arguments `src/api.ts` sends, the
    /// hunk's index among them, and is refused as a file mark is without a
    /// cached detail, storing and announcing nothing (`pull-request-viewer`:
    /// *The browser skin marks hunks*).
    #[tokio::test]
    async fn set_hunk_viewed_without_a_cached_detail_is_refused_and_stores_nothing() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let (tx, mut rx) = broadcast::channel(8);
        svc.set_github_enabled(true).unwrap();
        let mut notices = svc.subscribe_notices();

        let err = dispatch(
            &svc,
            &tx,
            "set_hunk_viewed",
            json!({
                "reference": reference_json("github"),
                "path": "src/lib.rs",
                "hunk": 0,
                "viewed": true,
                "head": HEAD,
                "base": BASE,
            }),
        )
        .await
        .expect_err("nothing is cached to key the hunk from");
        assert_eq!(err, "no detail of this pull request is cached");
        assert!(
            !cfg.path().join("review-progress.json").exists(),
            "nothing was stored"
        );
        assert!(notices.try_recv().is_err(), "nothing was announced");
        assert!(rx.try_recv().is_err());
    }

    /// `set_file_included` is routed with the arguments `src/api.ts` sends
    /// and refused as a mark is: while GitHub is off, and without a cached
    /// detail to check the path against, storing and announcing nothing
    /// (`pull-request-viewer`: *Including is refused as a mark is*). That a
    /// stored inclusion raises `review-progress-changed` on the service's
    /// broadcast, which the SSE stream's notice arm carries to every tab, is
    /// `openspec-app`'s to show: no detail can be cached from here.
    #[tokio::test]
    async fn set_file_included_is_routed_and_refused_as_a_mark_is() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let (tx, mut rx) = broadcast::channel(8);
        let mut notices = svc.subscribe_notices();
        let args = json!({
            "reference": reference_json("github"),
            "path": "tests/parse.rs",
            "included": true,
            "head": HEAD,
            "base": BASE,
        });

        let err = dispatch(&svc, &tx, "set_file_included", args.clone())
            .await
            .expect_err("GitHub is off");
        assert_eq!(err, "the pull request's provider is disabled");
        svc.set_github_enabled(true).unwrap();
        let _ = notices.try_recv();
        let err = dispatch(&svc, &tx, "set_file_included", args)
            .await
            .expect_err("nothing is cached to check the path against");
        assert_eq!(err, "no detail of this pull request is cached");

        assert!(
            !cfg.path().join("review-progress.json").exists(),
            "nothing was stored"
        );
        assert!(notices.try_recv().is_err(), "nothing was announced");
        assert!(rx.try_recv().is_err());
    }

    /// The file groups over this transport: a fresh settings file answers no
    /// repository; a refused list answers what it refused, stores and
    /// announces nothing; an accepted one is stored trimmed under its
    /// repository and announced on the app-event channel; a missing list, a
    /// missing repository or a name that is no repository's stores nothing.
    #[tokio::test]
    async fn the_file_groups_are_read_refused_stored_and_announced() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let (tx, mut rx) = broadcast::channel(8);
        let mut notices = svc.subscribe_notices();

        let read = dispatch(&svc, &tx, "get_review_file_groups", json!({}))
            .await
            .expect("get_review_file_groups should succeed");
        assert_eq!(read, json!({ "repositories": [] }));

        let refused = dispatch(
            &svc,
            &tx,
            "set_review_file_groups",
            json!({ "repository": "github/acme/api", "groups": [{ "name": "", "patterns": ["*.md"] }] }),
        )
        .await
        .expect("a refusal is an answer, not an error");
        assert_eq!(refused["kind"], "refused");
        assert_eq!(refused["refused"][0]["group"], 0);
        assert_eq!(refused["refused"][0]["reason"], "the name is empty");
        assert!(rx.try_recv().is_err(), "a refused list announces nothing");
        assert!(svc.settings.review_file_groups().repositories.is_empty());

        let stored = dispatch(
            &svc,
            &tx,
            "set_review_file_groups",
            json!({ "repository": "GitHub/Acme/API", "groups": [{ "name": " Tests ", "patterns": [" *.test.ts "] }] }),
        )
        .await
        .expect("set_review_file_groups should succeed");
        let list = json!([{ "name": "Tests", "patterns": ["*.test.ts"] }]);
        assert_eq!(
            stored,
            json!({ "kind": "stored", "repository": "github/acme/api", "groups": list })
        );
        let (name, payload) = rx.try_recv().expect("an event must have been emitted");
        assert_eq!(name, EVENT_REVIEW_FILE_GROUPS_CHANGED);
        assert_eq!(
            payload,
            json!({ "repository": "github/acme/api", "groups": list })
        );
        let read = dispatch(&svc, &tx, "get_review_file_groups", json!({}))
            .await
            .unwrap();
        assert_eq!(
            read,
            json!({ "repositories": [{ "repository": "github/acme/api", "groups": list, "errors": [] }] })
        );

        for args in [
            json!({}),
            json!({ "repository": "github/acme/api" }),
            json!({ "groups": [] }),
        ] {
            let err = dispatch(&svc, &tx, "set_review_file_groups", args.clone())
                .await
                .expect_err("a repository and a list");
            assert!(err.starts_with("invalid arguments"), "{args}: {err}");
        }
        let err = dispatch(
            &svc,
            &tx,
            "set_review_file_groups",
            json!({ "repository": "acme/api", "groups": [] }),
        )
        .await
        .expect_err("no repository is named");
        assert!(err.contains("names no repository"), "{err}");
        assert!(rx.try_recv().is_err());
        assert_eq!(svc.settings.review_file_groups().repositories.len(), 1);
        assert!(notices.try_recv().is_err(), "no service notice");
    }

    /// `pull-request-viewer`: *The list starts empty*, over this transport: a
    /// fresh settings file answers the empty list, with no pattern in error,
    /// and a read announces nothing.
    #[tokio::test]
    async fn get_review_skip_patterns_answers_the_empty_list_on_a_fresh_settings_file() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let (tx, mut rx) = broadcast::channel(8);

        let read = dispatch(&svc, &tx, "get_review_skip_patterns", json!({}))
            .await
            .expect("get_review_skip_patterns should succeed");

        assert_eq!(read, json!({ "patterns": [], "errors": [] }));
        assert!(rx.try_recv().is_err(), "a read is not a change");
    }

    /// `pull-request-viewer`: *The browser skin edits the patterns*: a list
    /// that is not accepted answers its refused patterns, stores nothing and
    /// announces nothing; an accepted one is stored trimmed and announced on
    /// the app-event channel with the list now stored, as is the empty list
    /// once every pattern is removed. The argument is always a list: `null`,
    /// or no list at all, is refused as invalid arguments, storing and
    /// announcing nothing. None raises a service notice: the command emits it.
    #[tokio::test]
    async fn set_review_skip_patterns_refuses_a_bad_list_and_emits_on_a_good_one() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let (tx, mut rx) = broadcast::channel(8);
        let mut notices = svc.subscribe_notices();

        let refused = dispatch(
            &svc,
            &tx,
            "set_review_skip_patterns",
            json!({ "patterns": ["*.md", "/(unclosed/"] }),
        )
        .await
        .expect("a refusal is an answer, not an error");
        assert_eq!(refused["kind"], "refused");
        assert_eq!(refused["refused"][0]["index"], 1);
        assert_eq!(refused["refused"][0]["pattern"], "/(unclosed/");
        assert_eq!(
            refused["refused"][0]["reason"],
            "the regular expression does not compile: unclosed group"
        );
        assert!(rx.try_recv().is_err(), "a refused list announces nothing");
        assert!(
            svc.settings.review_skip_patterns().patterns.is_empty(),
            "nothing stored"
        );

        let stored = dispatch(
            &svc,
            &tx,
            "set_review_skip_patterns",
            json!({ "patterns": [" docs/** "] }),
        )
        .await
        .expect("set_review_skip_patterns should succeed");
        assert_eq!(stored, json!({ "kind": "stored", "patterns": ["docs/**"] }));
        let (name, payload) = rx.try_recv().expect("an event must have been emitted");
        assert_eq!(name, EVENT_REVIEW_SKIP_PATTERNS_CHANGED);
        assert_eq!(
            payload,
            json!({ "patterns": ["docs/**"] }),
            "the payload is the list now stored"
        );
        assert_eq!(svc.settings.review_skip_patterns().patterns, ["docs/**"]);

        for args in [json!({ "patterns": null }), json!({})] {
            let err = dispatch(&svc, &tx, "set_review_skip_patterns", args.clone())
                .await
                .expect_err("the patterns are a list, never null");
            assert!(err.starts_with("invalid arguments"), "{args}: {err}");
        }
        assert!(
            rx.try_recv().is_err(),
            "a refused argument announces nothing"
        );
        assert_eq!(
            svc.settings.review_skip_patterns().patterns,
            ["docs/**"],
            "nothing stored"
        );

        let emptied = dispatch(
            &svc,
            &tx,
            "set_review_skip_patterns",
            json!({ "patterns": [] }),
        )
        .await
        .expect("the empty list is stored");
        assert_eq!(emptied, json!({ "kind": "stored", "patterns": [] }));
        let (name, payload) = rx.try_recv().expect("the empty list is announced too");
        assert_eq!(name, EVENT_REVIEW_SKIP_PATTERNS_CHANGED);
        assert_eq!(payload, json!({ "patterns": [] }));
        assert!(svc.settings.review_skip_patterns().patterns.is_empty());
        assert!(notices.try_recv().is_err(), "no service notice");
    }

    /// Progress is answered only while its provider is enabled, as a detail
    /// is: `get_review_progress` refuses without content while GitHub is off,
    /// and once it is on, with nothing cached, has no files to answer for.
    #[tokio::test]
    async fn get_review_progress_refuses_while_the_provider_is_disabled() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let (tx, _rx) = broadcast::channel(8);
        let args = json!({ "reference": reference_json("github") });

        let err = dispatch(&svc, &tx, "get_review_progress", args.clone())
            .await
            .expect_err("GitHub is off");
        assert_eq!(err, "the pull request's provider is disabled");

        svc.set_github_enabled(true).unwrap();
        let err = dispatch(&svc, &tx, "get_review_progress", args)
            .await
            .expect_err("nothing is cached");
        assert_eq!(err, "no detail of this pull request is cached");
    }

    /// The web transport's answer to one of the viewer's desktop-only
    /// commands: the exact unknown-command error, with nothing announced on
    /// either channel. Returns the service, so a caller can check that
    /// nothing changed.
    async fn assert_unknown_on_the_web_transport(
        command: &str,
        args: Value,
    ) -> (AppService, tempfile::TempDir) {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let (tx, mut rx) = broadcast::channel(8);
        let mut notices = svc.subscribe_notices();

        let err = dispatch(&svc, &tx, command, args)
            .await
            .expect_err("a desktop-only command is not served here");
        assert_eq!(err, format!("unknown command: {command}"));
        assert!(rx.try_recv().is_err(), "and nothing was announced");
        assert!(notices.try_recv().is_err());
        (svc, cfg)
    }

    /// The command table has no arm for a credential setter or for any
    /// review-action command, so a direct call refuses each as an unknown
    /// command before settings or a provider transport is touched. For the
    /// credential setters that is the whole story: they are off this
    /// transport (`settings-view`: *Provider Credential Editing Is
    /// Desktop-Only*), and so are the retired draft and submission commands
    /// on every path. The two review commands are answered, but only by
    /// `review.rs`, which the
    /// invoke handler consults first and which holds them to its boundary
    /// (`pull-request-actions`: *Pull-Request Reviews in the Desktop App and
    /// the Browser Skin*, *Browser Review Actions Hold to the Trusted
    /// Boundary*). An arm added here would be a second write path that skips
    /// that boundary, and fails this test.
    #[tokio::test]
    async fn credential_setters_and_review_actions_have_no_arm_in_the_command_table() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let (tx, mut rx) = broadcast::channel(8);
        let mut notices = svc.subscribe_notices();
        let settings_before = serde_json::to_value(svc.settings.snapshot()).unwrap();
        let reference = reference_json("github");

        for (command, args) in [
            ("set_github_token", json!({ "token": "ghp_s3cret" })),
            (
                "set_bitbucket_credentials",
                json!({ "username": "ada", "apiToken": "s3cret-token" }),
            ),
            (
                "act_on_pull_request",
                json!({ "reference": reference.clone(), "action": { "kind": "close" } }),
            ),
            (
                "get_review_action_state",
                json!({ "reference": reference.clone() }),
            ),
            (
                "create_review_draft",
                json!({ "reference": reference.clone() }),
            ),
            (
                "edit_review_draft",
                json!({
                    "reference": reference.clone(),
                    "expectedRevision": 1,
                    "decision": "comment",
                    "summary": null,
                    "items": [],
                }),
            ),
            (
                "recover_review_draft",
                json!({ "reference": reference.clone(), "expectedRevision": 1 }),
            ),
            (
                "start_review_draft_over",
                json!({ "reference": reference.clone() }),
            ),
            (
                "submit_review",
                json!({ "reference": reference.clone(), "expectedRevision": 1 }),
            ),
            (
                "resume_review_operation",
                json!({ "reference": reference.clone() }),
            ),
            (
                "abandon_review_operation",
                json!({ "reference": reference.clone() }),
            ),
            (
                "prepare_review_submission",
                json!({ "reference": reference.clone(), "expectedRevision": 1 }),
            ),
            (
                "confirm_review_submission",
                json!({ "id": "5f0c9a0e-0000-4000-8000-000000000000" }),
            ),
            (
                "cancel_review_submission",
                json!({ "id": "5f0c9a0e-0000-4000-8000-000000000000" }),
            ),
        ] {
            let err = dispatch(&svc, &tx, command, args)
                .await
                .expect_err("the command table has no arm for it");
            assert_eq!(err, format!("unknown command: {command}"));
            assert!(rx.try_recv().is_err(), "{command} announced on extra_tx");
            assert!(notices.try_recv().is_err(), "{command} raised a notice");
        }

        assert_eq!(
            serde_json::to_value(svc.settings.snapshot()).unwrap(),
            settings_before,
            "no credential setter reached settings"
        );
        assert!(
            !svc.settings.github_config_view().credential_available
                && !svc.settings.bitbucket_config_view().credential_available,
            "no credential setter stored a secret"
        );
        assert!(
            !cfg.path().join("pull-request-actions.json").exists(),
            "no retired command wrote the old action journal"
        );
        assert!(
            !cfg.path().join("settings.json").exists(),
            "no command wrote a settings file"
        );
    }

    /// No window opens on the serving host (`pull-request-viewer`:
    /// *Pull-Request Window*): the browser skin opens the pull request's tab
    /// itself.
    #[tokio::test]
    async fn open_pull_request_window_is_an_unknown_command_on_the_web_transport() {
        assert_unknown_on_the_web_transport(
            "open_pull_request_window",
            json!({ "addressPath": "/pr/github/acme/api/42", "title": "#42 — acme/api" }),
        )
        .await;
    }

    /// No window opens on the serving host for a zoom either (`diff-view`:
    /// *Image Comparison*, Zooming): the browser skin opens the file's zoom
    /// tab itself.
    #[tokio::test]
    async fn open_image_window_is_an_unknown_command_on_the_web_transport() {
        assert_unknown_on_the_web_transport(
            "open_image_window",
            json!({ "addressPath": "{}", "title": "icons/app.png — zoom" }),
        )
        .await;
    }

    /// No link opens on the serving host (`pull-request-viewer`: *Desktop Link
    /// Opener*): the browser skin opens pull-request links as opener-isolated
    /// tabs.
    #[tokio::test]
    async fn open_pull_request_link_is_an_unknown_command_on_the_web_transport() {
        assert_unknown_on_the_web_transport(
            "open_pull_request_link",
            json!({
                "reference": reference_json("github"),
                "href": "https://github.com/acme/api/pull/42",
            }),
        )
        .await;
    }

    /// The pull-request window's size is the desktop's alone
    /// (`pull-request-viewer`: *Pull-Request Window Geometry*).
    #[tokio::test]
    async fn set_pull_request_window_size_is_an_unknown_command_on_the_web_transport() {
        let (svc, _cfg) = assert_unknown_on_the_web_transport(
            "set_pull_request_window_size",
            json!({ "width": 1440, "height": 900 }),
        )
        .await;
        assert_eq!(
            svc.settings.pull_request_window(),
            PullRequestWindowGeometry::default(),
            "the remembered size is untouched"
        );
    }

    /// Each provider's refresh interval is set from the browser on its own,
    /// read back through that provider's getter, and a value outside the
    /// accepted range is refused with the stored one kept.
    #[tokio::test]
    async fn each_providers_refresh_interval_is_set_on_its_own() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let (tx, _rx) = broadcast::channel(8);

        for (setter, secs) in [
            ("set_github_refresh_secs", 600),
            ("set_bitbucket_refresh_secs", 90),
        ] {
            dispatch(&svc, &tx, setter, json!({ "secs": secs }))
                .await
                .expect("an accepted interval is stored");
        }

        for (setter, getter, stored) in [
            ("set_github_refresh_secs", "get_github_config", 600),
            ("set_bitbucket_refresh_secs", "get_bitbucket_config", 90),
        ] {
            let err = dispatch(&svc, &tx, setter, json!({ "secs": 59 }))
                .await
                .expect_err("below the floor");
            assert_eq!(
                err, "the refresh interval must be between 60 and 86400 seconds",
                "{setter}"
            );
            let view = dispatch(&svc, &tx, getter, json!({})).await.unwrap();
            assert_eq!(view["refreshSecs"], stored, "{getter}");
        }
    }

    /// A provider toggle from the browser goes through the service, which
    /// raises `pull-request-provider-changed` on its own broadcast — reaching
    /// every tab and every desktop window — and nothing goes on this
    /// transport's own channel, which would reach its own tabs alone
    /// (`pull-request-viewer`: *Provider Enabled Flags Stay Current*).
    #[tokio::test]
    async fn a_provider_toggle_raises_its_notice_on_the_service_broadcast() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let (tx, mut rx) = broadcast::channel(8);
        let mut notices = svc.subscribe_notices();

        dispatch(&svc, &tx, "set_github_enabled", json!({ "enabled": true }))
            .await
            .expect("set_github_enabled should succeed");
        let (name, payload) = notice_envelope(&notices.try_recv().expect("a notice was raised"));
        assert_eq!(name, EVENT_PULL_REQUEST_PROVIDER_CHANGED);
        assert_eq!(payload, json!({ "provider": "github", "enabled": true }));
        assert!(notices.try_recv().is_err(), "exactly one");
        assert!(svc.settings.github_enabled(), "and the flag was stored");

        dispatch(
            &svc,
            &tx,
            "set_bitbucket_enabled",
            json!({ "enabled": false }),
        )
        .await
        .expect("set_bitbucket_enabled should succeed");
        let (name, payload) = notice_envelope(&notices.try_recv().expect("a notice was raised"));
        assert_eq!(name, EVENT_PULL_REQUEST_PROVIDER_CHANGED);
        assert_eq!(
            payload,
            json!({ "provider": "bitbucket", "enabled": false })
        );

        assert!(
            rx.try_recv().is_err(),
            "nothing on the transport's own app-event channel"
        );
    }

    /// The getter must not announce anything — a read that emitted would make
    /// every surface re-stamp on every poll.
    #[tokio::test]
    async fn get_document_width_emits_nothing() {
        let cfg = tempfile::tempdir().unwrap();
        let svc = AppService::bootstrap(cfg.path().to_path_buf());
        let (tx, mut rx) = broadcast::channel(8);

        dispatch(&svc, &tx, "get_document_width", json!({}))
            .await
            .expect("get_document_width should succeed");

        assert!(rx.try_recv().is_err(), "a read is not a change");
    }
}
