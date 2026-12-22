//! Headless core for the SpecForge application.
//!
//! Owns the registered-workspace list and its persistence, filesystem
//! watching, OpenSpec parsing, the in-memory cache, and the data shapes
//! shared with the Tauri shell. UI concerns live in `specforge`.

pub mod activity_log;
pub mod cache;
pub mod config_file;
pub mod dashboard;
pub mod diff;
pub mod document_watch;
pub mod files;
pub mod garden;
pub mod git;
pub mod graph;
pub mod identity;
pub mod image;
pub mod native_watch;
pub mod parser;
pub mod paths;
pub mod pr_content_image;
pub mod presentation;
pub mod registry;
pub mod repo_cache;
pub mod repo_monitor;
pub mod repo_view;
pub mod self_write;
pub mod types;
pub mod watcher;
pub mod wsl;

pub use activity_log::{
    build_backfill, day_axis, diff_achievements, event_is_me, today_str, Achievement,
    AchievementKind, ActivityLog,
};
pub use cache::WorkspaceCache;
pub use dashboard::{
    compute_dashboard, compute_progress, DashboardData, HeatmapCell, ProgressData, RepoBreakdown,
    ShipEntry, StreakInfo, SummaryMetrics, TodayProgress,
};
pub use diff::{
    diff_versions, diff_versions_with_bodies, eager_alone, eager_by_lines, eager_files, parse_diff,
    parse_diff_with_spans, parse_hunks, parse_hunks_with_bodies, withhold_files, ByteBudget,
    DiffContent, DiffFile, FileStatus, Hunk, Line, LineKind, PatchSize, SpannedFile, VersionsDiff,
};
pub use document_watch::{DocumentChange, DocumentKey, DocumentWatchError, DocumentWatcher};
pub use files::{
    group_workspace_file_rows, mark_divergent_rows, walk_markdown_files, walk_workspace_files,
};
pub use garden::{
    compute_garden, local_today, plot_order, sort_plots, GardenCommit, WorkspaceGarden,
};
pub use git::{
    change_lifecycle, change_lifecycle_checked, commit_activity_with_authors, commit_base,
    commit_file_blobs, commit_file_diff, commit_file_list, commit_file_text, commit_log,
    commit_log_authored_checked, commit_patch, current_branch, default_branch, git_common_dir,
    git_identity, is_object_id, markdown_files, parse_remote_url, remote_urls,
    task_completion_history, worktree_branch_and_status, worktree_list, AuthoredCommit, BlobSide,
    BranchState, ChangeLifecycle, CommitBase, CommitReadError, CommitRef, FileBlobs,
    LifecycleError, RawCommit, RefKind, Remote, RemoteIdentity, RemoteTransport, RepoId,
    SpecCommitState, WorktreeInfo, WorktreeStatus,
};
pub use graph::{layout as layout_commit_graph, CommitGraph, EdgeSegment, LaidOutCommit};
pub use identity::{
    detect_candidate_identities, detect_candidate_identities_with, first_identity,
    first_identity_with, identity_probe_paths, is_me, Author, IdentityConfig,
};
pub use image::{ImageCheck, ImageRefusal, IMAGE_PIXELS_LIMIT};
pub use parser::{
    archive_dir_date, archive_dir_logical_id, group_archived_rows, list_active_changes,
    list_archived_changes, list_archived_stubs, list_archived_summaries, parse_all_archived,
    parse_all_changes, parse_artifact_status, parse_change, parse_proposal_title, parse_tasks_md,
    ParsedTasks,
};
pub use paths::{canonicalize, canonicalize_existing_prefix, deepest_existing_dir};
pub use presentation::{
    PresentationEntry, PresentationError, PresentationKey, WorkspacePresentationStore,
};
pub use registry::{
    gather_registration, gather_worktrees, reconcile_unlocked, reconcile_unlocked_with,
    register_unlocked, register_unlocked_with, Applied, Reconciled, Registered, RegistrationError,
    RegistrationFacts, RegistryEntry, WorkspaceOrigin, WorkspaceRegistry, WorktreeFacts,
    OPTIMISTIC_ATTEMPTS,
};
pub use repo_cache::{CommitActivityCache, GardenCache, LifecycleCache, RepoCache};
pub use repo_view::{
    aggregate, compute_views, diff_views, ChangeInstance, DivergenceLabel, LogicalChange,
    RepoSnapshot, RepoView, ViewInput, WorkspaceView, WorktreeSnapshot,
};
pub use self_write::SelfWriteTracker;
pub use types::{
    ArchiveScope, ArchivedChangeCopy, ArchivedChangeRow, ArchivedChangeSummary, ArtifactStatus,
    ChangeData, FileScope, PaletteColor, RegisteredWorkspace, Section, Task, WorkspaceFileCopy,
    WorkspaceFileRow, WorkspaceFolder,
};
pub use watcher::{CacheEvent, WatcherError, WatcherManager};
pub use wsl::{is_wsl_path, parse_wsl_path, watch_strategy, wsl_to_unc, WatchStrategy, WslPath};
