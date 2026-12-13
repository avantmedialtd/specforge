//! Per-repository monitors that keep the registry's discovered-worktree
//! set in sync with `git worktree list`, refresh the cached default branch
//! when the repository's git config or `origin/HEAD` ref changes, signal
//! commit-graph movement, and refresh the working-tree status rollup.
//!
//! One [`RepoMonitor`] is installed per repository that has at least one
//! tracked workspace. It owns a **single** `notify` debouncer watching every
//! repo-level git path; a debounced batch is classified by event path and
//! dispatched to the affected concerns, each run at most once per batch.
//! Dropping the monitor tears down the watcher and aborts its task.

use crate::git::{self, RepoId};
use crate::registry::WorkspaceRegistry;
use crate::watcher::{CacheEvent, WatcherManager};
use notify::{RecursiveMode, Watcher};
use notify_debouncer_full::DebounceEventResult;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

/// Watches a single git repository for worktree adds/removes, default-branch
/// changes, commit-graph movement, and working-tree index changes — all through
/// one underlying `notify` watcher. Dropping the monitor disposes it.
pub struct RepoMonitor {
    repo_id: RepoId,
    default_branch: Arc<RwLock<Option<String>>>,
    /// The held debouncer keeps its internal watcher thread alive until the
    /// entry is dropped. `None` when it could not be built, in which case no
    /// git event of this repository is ever observed.
    debouncer: Option<crate::native_watch::NativeDebouncer>,
    /// Whether every watch that carries a status signal was established when
    /// the monitor was installed (see [`git_events_observable`]).
    watches_established: bool,
    task: Option<JoinHandle<()>>,
}

/// Whether a repository's status-bearing git events will reach its monitor,
/// given what `install_watcher` managed to watch: the git dir itself
/// (`HEAD`, `index`, `packed-refs`, `config`) must be watched, and `refs/` and
/// `worktrees/` must be watched wherever they exist (`None`: absent, so not
/// attempted). A `reftable` repository moves its refs and `HEAD` inside
/// `reftable/`, which nothing watches, so it never counts as observed.
///
/// A watch can fail while the debouncer still builds — on Linux, an exhausted
/// `max_user_watches` (monitors install after every `openspec/` watcher) or
/// an unreadable directory — so the debouncer alone proves nothing.
fn git_events_observable(
    git_dir_watched: bool,
    refs_watched: Option<bool>,
    worktrees_watched: Option<bool>,
    uses_reftable: bool,
) -> bool {
    git_dir_watched
        && refs_watched != Some(false)
        && worktrees_watched != Some(false)
        && !uses_reftable
}

impl RepoMonitor {
    /// Install a monitor for `repo_id`. Spawns one tokio task driven by a single
    /// debouncer that watches `.git/worktrees/` (recursive), `.git/config`,
    /// `.git/refs` (recursive, which also covers `refs/remotes/origin/HEAD`),
    /// `.git/HEAD`, `.git/logs/HEAD`, `.git/packed-refs`, and `.git/index`. Each
    /// path is best-effort — a missing one (the common case for `logs/HEAD` /
    /// `packed-refs` before they exist) is simply not watched and is picked up on
    /// the next sync once it appears.
    ///
    /// Remote-tracking refs and tags aside, a change to any of them re-statuses
    /// every worktree of the repository (see [`Concerns`]'s `status`, and
    /// `remotes` for `config`). A file batch narrows its own recompute to one
    /// worktree and reuses the rest, so these events are what keeps a
    /// sibling's branch, dirty bit and spec states fresh.
    pub fn install(
        repo_id: RepoId,
        registry: Arc<Mutex<WorkspaceRegistry>>,
        watcher: WatcherManager,
        debounce: Duration,
    ) -> Self {
        let default_branch = Arc::new(RwLock::new(git::default_branch(&repo_id)));
        let (debouncer, watches_established, task) = install_watcher(
            &repo_id,
            registry,
            watcher,
            default_branch.clone(),
            debounce,
        );

        Self {
            repo_id,
            default_branch,
            debouncer,
            watches_established,
            task,
        }
    }

    pub fn repo_id(&self) -> &RepoId {
        &self.repo_id
    }

    pub fn default_branch(&self) -> Option<String> {
        self.default_branch.read().unwrap().clone()
    }

    /// Whether the repository's status-bearing git events (index, `HEAD`,
    /// local branch refs, config) reach `refresh_status_for`: the watcher was
    /// built, every watch it needs was established, and the task that
    /// dispatches its batches is still running (a panicked task leaves the
    /// debouncer alive but deaf). The watcher records and reuses a worktree's
    /// git state only while this holds.
    pub(crate) fn observes_git_events(&self) -> bool {
        self.debouncer.is_some()
            && self.watches_established
            && self.task.as_ref().is_some_and(|task| !task.is_finished())
    }
}

impl Drop for RepoMonitor {
    fn drop(&mut self) {
        if let Some(t) = self.task.take() {
            t.abort();
        }
    }
}

/// The set of concerns a single debounced batch touches. A batch can touch more
/// than one (e.g. a checkout moves both refs and the index); each set concern is
/// dispatched exactly once, which is what coalesces a burst into one refresh.
#[derive(Default, Debug, PartialEq, Eq)]
struct Concerns {
    /// A worktree was added or removed (`.git/worktrees/<name>` appeared/vanished).
    reconcile: bool,
    /// The default branch may have moved (`.git/config` or `origin/HEAD`).
    default_branch: bool,
    /// History moved — emit `GraphChanged` (`.git/refs`, `HEAD`, `logs/HEAD`,
    /// `packed-refs`).
    graph: bool,
    /// Working-tree status, branch or upstream may have changed: `.git/index`,
    /// anything under `.git/worktrees/<name>/` (a linked worktree's index and
    /// `HEAD`), and the main worktree's `HEAD`, `logs/HEAD`, `packed-refs` and
    /// local branches under `refs/heads/`. `git switch -c`, `git branch -m` and
    /// `git reset --soft` move those while leaving `.git/index` untouched, and
    /// a file batch reuses a sibling worktree's recorded state, so a git event
    /// is the only thing that re-reads it (`working-tree-status`: *Status
    /// Freshness*). Remote-tracking refs stay out, so an ordinary fetch costs
    /// no status (a pruning fetch that rewrites `packed-refs` does).
    status: bool,
    /// The repository's remotes or a branch's upstream may have changed —
    /// `.git/config` itself, and deliberately NOT `refs/remotes/origin/*`,
    /// which every fetch, pull and push touches (`pull-request-worktree-links`:
    /// *Repository Remote Identities*, "A fetch does not re-read remotes").
    remotes: bool,
}

impl Concerns {
    /// OR another batch-path's concerns into this set. Merging is what collapses
    /// a burst (many paths, possibly many of the same concern) into a single
    /// dispatch per concern.
    fn merge(&mut self, other: Concerns) {
        self.reconcile |= other.reconcile;
        self.default_branch |= other.default_branch;
        self.graph |= other.graph;
        self.status |= other.status;
        self.remotes |= other.remotes;
    }
}

/// The repo-level git paths a [`RepoMonitor`] watches, precomputed once so each
/// debounced path can be classified into the [`Concerns`] it touches.
struct RepoPaths {
    worktrees_dir: PathBuf,
    config_path: PathBuf,
    origin_dir: PathBuf,
    refs_dir: PathBuf,
    heads_dir: PathBuf,
    index_path: PathBuf,
    head: PathBuf,
    logs_head: PathBuf,
    packed_refs: PathBuf,
}

impl RepoPaths {
    fn new(git_dir: &Path) -> Self {
        Self {
            worktrees_dir: git_dir.join("worktrees"),
            config_path: git_dir.join("config"),
            origin_dir: git_dir.join("refs/remotes/origin"),
            refs_dir: git_dir.join("refs"),
            heads_dir: git_dir.join("refs/heads"),
            index_path: git_dir.join("index"),
            head: git_dir.join("HEAD"),
            logs_head: git_dir.join("logs/HEAD"),
            packed_refs: git_dir.join("packed-refs"),
        }
    }

    /// Classify a single changed path into the concerns it touches. A path may
    /// touch more than one (e.g. `refs/remotes/origin/HEAD` is both a graph ref
    /// and a default-branch signal).
    fn classify(&self, path: &Path) -> Concerns {
        let mut c = Concerns::default();
        if path.starts_with(&self.worktrees_dir)
            || path == self.index_path
            || path == self.head
            || path == self.logs_head
            || path == self.packed_refs
            || path.starts_with(&self.heads_dir)
        {
            c.status = true;
        }
        // Any event under `.git/worktrees/` may signal a worktree add/remove.
        // `git worktree add` emits the new entry's directory event interleaved
        // with the metadata it writes, so that event can arrive before
        // `git worktree list` would report it; keying reconcile on the whole
        // subtree (not just the bare entry) guarantees a later, settled batch
        // reconciles it. `reconcile` is idempotent and cheap (one
        // `git worktree list`), so the extra calls during linked-worktree git
        // activity are immaterial.
        if path.starts_with(&self.worktrees_dir) {
            c.reconcile = true;
        }
        if path == self.config_path || path.starts_with(&self.origin_dir) {
            c.default_branch = true;
        }
        if path == self.config_path {
            c.remotes = true;
        }
        if path.starts_with(&self.refs_dir)
            || path == self.head
            || path == self.logs_head
            || path == self.packed_refs
            || self.is_linked_worktree_head(path)
        {
            c.graph = true;
        }
        c
    }

    /// A linked worktree's `HEAD` or reflog, `worktrees/<name>/HEAD` or
    /// `worktrees/<name>/logs/HEAD`. A commit on a detached HEAD there moves
    /// no ref under `refs/`, so these are its only history-moved signal, as
    /// `HEAD` and `logs/HEAD` are for the main worktree.
    fn is_linked_worktree_head(&self, path: &Path) -> bool {
        let Ok(rest) = path.strip_prefix(&self.worktrees_dir) else {
            return false;
        };
        let parts: Vec<_> = rest.components().map(|c| c.as_os_str()).collect();
        matches!(parts[..], [_, head] if head == "HEAD")
            || matches!(parts[..], [_, logs, head] if logs == "logs" && head == "HEAD")
    }
}

/// Build the single debouncer and the processing task for a repository.
fn install_watcher(
    repo_id: &RepoId,
    registry: Arc<Mutex<WorkspaceRegistry>>,
    watcher: WatcherManager,
    default_branch: Arc<RwLock<Option<String>>>,
    debounce: Duration,
) -> (
    Option<crate::native_watch::NativeDebouncer>,
    bool,
    Option<JoinHandle<()>>,
) {
    let git_dir = repo_id.as_path().to_path_buf();
    let worktrees_dir = git_dir.join("worktrees");
    // `git` lazily creates `.git/worktrees/` on the first `git worktree add`.
    // Force-create it so the watcher attaches immediately and catches the very
    // first worktree the user (or harness) adds. A pre-existing empty
    // `.git/worktrees/` is benign — git treats it the same as missing.
    let _ = std::fs::create_dir_all(&worktrees_dir);

    let (tx, mut rx) = mpsc::unbounded_channel::<DebounceEventResult>();
    let debouncer_result = crate::native_watch::new_native_debouncer(debounce, move |result| {
        let _ = tx.send(result);
    });
    let Ok(mut debouncer) = debouncer_result else {
        // coverage:off — the operating system refusing a watcher (on Linux,
        // an exhausted inotify instance limit), which no test can provoke.
        // What a monitor without one reports is tested on a built one
        // (`a_monitor_observes_git_events_only_with_a_watcher`).
        return (None, false, None);
        // coverage:on
    };

    // One watcher, every repo-level path. `.git/refs` recursively also covers
    // `refs/remotes/origin/HEAD`, so origin is not watched separately. Each
    // `.watch()` is best-effort.
    //
    // `config`, `HEAD`, `packed-refs` and `index` are watched through the git
    // dir itself, non-recursively, rather than as individual files: git never
    // edits them in place — it writes `<name>.lock` and renames it over — and
    // on Linux an inotify watch on a file dies with the inode the rename
    // replaces, so a per-file watch saw the first rewrite and nothing after it
    // (`pull-request-worktree-links`: *Repository Remote Identities*; tasks.md
    // 1.8). A directory watch survives the rename. Every other entry of the git
    // dir (`*.lock`, `FETCH_HEAD`, `ORIG_HEAD`, …) classifies to no concern.
    // `logs/HEAD` is appended to in place, so its file watch is kept.
    //
    // Every watch is attempted; the outcome of each one that carries a status
    // signal decides whether the repository counts as observed.
    let watches_established = {
        let w = debouncer.watcher();
        let worktrees_watched = worktrees_dir
            .is_dir()
            .then(|| w.watch(&worktrees_dir, RecursiveMode::Recursive).is_ok());
        let git_dir_watched = w.watch(&git_dir, RecursiveMode::NonRecursive).is_ok();
        let refs_dir = git_dir.join("refs");
        let refs_watched = refs_dir
            .is_dir()
            .then(|| w.watch(&refs_dir, RecursiveMode::Recursive).is_ok());
        let logs_head = git_dir.join("logs/HEAD");
        if logs_head.is_file() {
            // `HEAD` itself, watched through the git dir, carries the signal.
            let _ = w.watch(&logs_head, RecursiveMode::NonRecursive);
        }
        git_events_observable(
            git_dir_watched,
            refs_watched,
            worktrees_watched,
            git_dir.join("reftable").is_dir(),
        )
    };

    let repo_id = repo_id.clone();
    let task = tokio::spawn(async move {
        let paths = RepoPaths::new(repo_id.as_path());

        while let Some(result) = rx.recv().await {
            // A batch of watcher errors names no path to act on.
            let Ok(events) = result else { continue };

            // Merge every changed path's concerns into one set, so a burst of
            // many paths collapses to a single dispatch per concern.
            let mut concerns = Concerns::default();
            for event in &events {
                for path in &event.paths {
                    concerns.merge(paths.classify(path));
                }
            }

            // Dispatch each concern at most once per batch. Reconcile first so a
            // newly-added worktree is registered before the status recompute that
            // follows reflects it.
            if concerns.reconcile {
                reconcile(&repo_id, &registry, &watcher).await;
            }
            if concerns.default_branch {
                // Off the async runtime — `git::default_branch` shells out
                // (up to 3 spawns: the documented cascade), and a tokio
                // worker must not block on that subprocess I/O.
                let repo_id_for_blocking = repo_id.clone();
                let next =
                    tokio::task::spawn_blocking(move || git::default_branch(&repo_id_for_blocking))
                        .await
                        .unwrap();
                *default_branch.write().unwrap() = next;
                // `.git/config` is also the signal that invalidates the
                // memoized local git identity (`user.name`/`user.email` can
                // change in the same edit as `init.defaultBranch`), so both
                // are refreshed from this one dispatch.
                watcher.invalidate_identity(&repo_id);
            }
            if concerns.remotes {
                // Drop the memoized remotes; the next pull-request join
                // re-reads them (one `git remote -v`). The status refresh
                // below then re-reads each worktree's upstream — which
                // `git branch -u` / `git push -u` change through config
                // alone — and announces the refresh, so open views re-read
                // the links without a restart.
                watcher.invalidate_remotes(&repo_id);
            }
            if concerns.graph {
                watcher.emit(CacheEvent::GraphChanged {
                    repo_id: repo_id.as_path().to_path_buf(),
                });
            }
            if concerns.status || concerns.remotes {
                // Repo-scoped: a git event in this repo never triggers a
                // `git status` sweep of the other registered repos. Off the
                // async runtime, matching the `default_branch` dispatch above
                // and `reconcile`, whose git runs on the blocking pool with
                // no registry lock held — this fires on every `.git/index`
                // write, the hottest of the four concerns, and
                // `refresh_status_for` shells out to `git status` per
                // worktree via the scoped recompute (plus now serializes
                // against any other in-flight recompute on the dedicated
                // `recompute` lock), so it must not run inline on a tokio
                // worker.
                let watcher_for_blocking = watcher.clone();
                let repo_id_for_blocking = repo_id.clone();
                tokio::task::spawn_blocking(move || {
                    watcher_for_blocking.refresh_status_for(&repo_id_for_blocking);
                })
                .await
                .unwrap();
            }
        }
    });

    (Some(debouncer), watches_established, Some(task))
}

/// Reconcile the registry's discovered set for `repo_id` against
/// `git worktree list`, adding watchers for newly-appeared worktrees and
/// removing watchers for vanished ones. Idempotent — calling twice with no
/// on-disk change is a no-op. Emits `Updated` events so frontend subscribers
/// learn about the new/removed instance contents.
async fn reconcile(
    repo_id: &RepoId,
    registry: &Arc<Mutex<WorkspaceRegistry>>,
    watcher: &WatcherManager,
) {
    // Off the async runtime and off the registry lock: `git worktree list`
    // and the per-worktree stats run on the blocking pool with no lock held,
    // and only the short apply takes the registry (`workspace-registry`:
    // *Registry Lock Excludes Git Subprocesses*). This fires on every index
    // write in any linked worktree, so a command waiting on the registry must
    // never wait on git here.
    let registry_for_blocking = registry.clone();
    let repo_id_for_blocking = repo_id.clone();
    let reconciled = tokio::task::spawn_blocking(move || {
        crate::registry::reconcile_unlocked(&registry_for_blocking, &repo_id_for_blocking)
    })
    .await;
    let Ok(Some((added, removed))) = reconciled else {
        return;
    };
    apply_reconciled(watcher, added, removed).await;
}

/// Bring `watcher` in line with what a reconcile reported: stop watching the
/// `removed` paths, start watching the `added` folders, recompute once, and
/// emit the batch's events.
async fn apply_reconciled(
    watcher: &WatcherManager,
    added: Vec<crate::types::WorkspaceFolder>,
    removed: Vec<PathBuf>,
) {
    if added.is_empty() && removed.is_empty() {
        return;
    }

    // Stop watching paths that are gone first so we never leave a stale
    // watcher pinning a path that's been deleted. The per-worktree
    // `WorkspaceRemoved` / `Updated` raw events are *buffered* here rather
    // than emitted inline — `WatcherManager::emit`'s documented contract
    // requires the aggregated snapshot to be refreshed *before* any raw
    // cache event is emitted, so a subscriber reacting to the very first
    // event already sees the post-batch `workspace_views()` (otherwise a
    // frontend that fetches in response to `WorkspaceRemoved` could still
    // observe the removed worktree in the snapshot — it flashes in the tree
    // before the recompute catches up). Only the aggregated recompute below
    // is coalesced to a single call for the whole batch (previously this
    // loop called `refresh_aggregated_view()` on every iteration — a batch
    // touching N worktrees performed N full sweeps).
    let mut raw_events = Vec::new();
    for path in &removed {
        watcher.remove_workspace(path);
        raw_events.push(CacheEvent::WorkspaceRemoved {
            workspace: path.clone(),
        });
    }
    for folder in added {
        if !folder.uri.is_dir() {
            continue;
        }
        let workspace_path = folder.uri.clone();
        if let Err(e) = watcher.add_workspace(folder).await {
            eprintln!("failed to install watcher for discovered worktree: {e}");
            continue;
        }
        raw_events.push(CacheEvent::Updated {
            workspace: workspace_path,
        });
    }

    // One recompute for the whole batch rather than one per added/removed
    // worktree. Off the async runtime, matching the window-focus refresh
    // (`crates/specforge/src/lib.rs`): the recompute shells out to
    // `git status`/`git branch` per worktree, and a tokio worker must not
    // block on that subprocess I/O.
    let watcher_for_blocking = watcher.clone();
    let derived =
        tokio::task::spawn_blocking(move || watcher_for_blocking.refresh_aggregated_view())
            .await
            .unwrap();

    // Now emit: the aggregated snapshot already reflects the post-batch
    // state (the recompute above has completed), so every event below is
    // safe for a subscriber to react to by reading `workspace_views()`
    // immediately. Raw per-worktree events first (per the coalescing
    // contract), then the derived logical/instance diff events, computed
    // once against the post-batch set of worktrees.
    for event in raw_events {
        watcher.emit(event);
    }
    for event in derived {
        watcher.emit(event);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths() -> RepoPaths {
        RepoPaths::new(Path::new("/repo/.git"))
    }

    fn classify(path: &str) -> Concerns {
        paths().classify(Path::new(path))
    }

    /// A monitor whose watcher could not be built observes nothing, which is
    /// what turns off sibling reuse for its repository.
    #[tokio::test]
    async fn a_monitor_observes_git_events_only_with_a_watcher() {
        let tmp = tempfile::TempDir::new().unwrap();
        let repo_id = RepoId(tmp.path().join(".git"));
        std::fs::create_dir_all(repo_id.as_path()).unwrap();
        let registry = Arc::new(Mutex::new(WorkspaceRegistry::new(
            tmp.path().join("ws.json"),
        )));
        let watcher = WatcherManager::new(Duration::from_millis(50));
        let installed = RepoMonitor::install(
            repo_id.clone(),
            registry,
            watcher,
            Duration::from_millis(50),
        );
        assert!(installed.observes_git_events());

        let unwatched = RepoMonitor {
            repo_id,
            default_branch: Arc::new(RwLock::new(None)),
            debouncer: None,
            watches_established: true,
            task: None,
        };
        assert!(!unwatched.observes_git_events());
    }

    /// The debouncer can build while a watch fails (an exhausted inotify
    /// budget, an unreadable directory): any failed status-bearing watch, or
    /// a reftable store, leaves the repository unobserved. An absent
    /// directory was never attempted and costs nothing.
    #[test]
    fn a_repository_is_observed_only_when_every_status_watch_held() {
        assert!(git_events_observable(true, Some(true), Some(true), false));
        assert!(
            git_events_observable(true, None, None, false),
            "absent dirs"
        );
        assert!(
            !git_events_observable(false, Some(true), Some(true), false),
            "git dir"
        );
        assert!(
            !git_events_observable(true, Some(false), Some(true), false),
            "refs"
        );
        assert!(
            !git_events_observable(true, Some(true), Some(false), false),
            "worktrees"
        );
        assert!(
            !git_events_observable(true, Some(true), Some(true), true),
            "reftable"
        );
    }

    /// `git init --ref-format=reftable` keeps `HEAD` and every ref inside
    /// `reftable/`, which the monitor does not watch. Skipped where the local
    /// git predates reftable (2.45).
    #[tokio::test]
    async fn a_reftable_repository_is_not_observed() {
        let tmp = tempfile::TempDir::new().unwrap();
        let ok = std::process::Command::new("git")
            .args(["init", "-q", "--ref-format=reftable"])
            .current_dir(tmp.path())
            .status()
            .is_ok_and(|s| s.success());
        if !ok {
            return;
        }
        let repo_id = RepoId(tmp.path().canonicalize().unwrap().join(".git"));
        assert!(repo_id.as_path().join("reftable").is_dir());
        let monitor = RepoMonitor::install(
            repo_id,
            Arc::new(Mutex::new(WorkspaceRegistry::new(
                tmp.path().join("ws.json"),
            ))),
            WatcherManager::new(Duration::from_millis(50)),
            Duration::from_millis(50),
        );
        assert!(!monitor.observes_git_events());
    }

    #[test]
    fn index_change_is_status_only() {
        assert_eq!(
            classify("/repo/.git/index"),
            Concerns {
                status: true,
                ..Default::default()
            }
        );
    }

    #[test]
    fn config_change_is_default_branch_and_remotes() {
        assert_eq!(
            classify("/repo/.git/config"),
            Concerns {
                default_branch: true,
                remotes: true,
                ..Default::default()
            }
        );
    }

    /// The git-dir watch also sees git's scratch files; they are no concern,
    /// so a `config.lock` write does not re-read remotes before the rename
    /// that the watch reports as `config` lands.
    #[test]
    fn scratch_files_in_the_git_dir_are_no_concern() {
        for path in [
            "/repo/.git/config.lock",
            "/repo/.git/index.lock",
            "/repo/.git/HEAD.lock",
            "/repo/.git/FETCH_HEAD",
            "/repo/.git/ORIG_HEAD",
            "/repo/.git/COMMIT_EDITMSG",
        ] {
            assert_eq!(classify(path), Concerns::default(), "{path}");
        }
    }

    /// A fetch rewrites remote-tracking refs, not the config: it must not
    /// re-read remotes or trigger the remotes concern's status refresh.
    #[test]
    fn a_remote_tracking_ref_is_not_a_remotes_change() {
        let c = classify("/repo/.git/refs/remotes/origin/main");
        assert!(!c.remotes, "{c:?}");
        assert!(c.default_branch, "still the default-branch signal");
        let head = classify("/repo/.git/refs/remotes/origin/HEAD");
        assert!(!head.remotes, "{head:?}");
        let other_remote = classify("/repo/.git/refs/remotes/ada/fix");
        assert!(!other_remote.remotes, "{other_remote:?}");
    }

    /// A local branch moving (a commit, `git branch -m`, `git reset`) can
    /// change any worktree's branch or spec states without touching the index.
    #[test]
    fn local_ref_change_is_graph_and_status() {
        let both = Concerns {
            graph: true,
            status: true,
            ..Default::default()
        };
        assert_eq!(classify("/repo/.git/refs/heads/main"), both);
        assert_eq!(classify("/repo/.git/refs/heads/feature/x"), both);
    }

    /// A tag or a remote-tracking ref is history only: a fetch must not
    /// re-status the repository.
    #[test]
    fn tags_and_remote_tracking_refs_are_graph_only() {
        let graph = Concerns {
            graph: true,
            ..Default::default()
        };
        assert_eq!(classify("/repo/.git/refs/tags/v1"), graph);
        assert_eq!(classify("/repo/.git/refs/remotes/ada/fix"), graph);
        assert_eq!(classify("/repo/.git/refs/headsup"), graph);
    }

    /// `git switch -c`, `git branch -m` and `git reset --soft` write the main
    /// worktree's `HEAD`, reflog or packed refs and leave `.git/index` alone.
    #[test]
    fn head_and_logs_and_packed_refs_are_graph_and_status() {
        let both = Concerns {
            graph: true,
            status: true,
            ..Default::default()
        };
        assert_eq!(classify("/repo/.git/HEAD"), both);
        assert_eq!(classify("/repo/.git/logs/HEAD"), both);
        assert_eq!(classify("/repo/.git/packed-refs"), both);
    }

    #[test]
    fn origin_head_is_both_default_branch_and_graph() {
        // `refs/remotes/origin/HEAD` lives under `refs/` (graph) and under the
        // origin dir (default-branch signal) — it must trigger both.
        assert_eq!(
            classify("/repo/.git/refs/remotes/origin/HEAD"),
            Concerns {
                default_branch: true,
                graph: true,
                ..Default::default()
            }
        );
    }

    /// A detached-HEAD commit in a linked worktree writes only its own `HEAD`
    /// and reflog, so both are history moves as well as status and reconcile.
    #[test]
    fn a_linked_worktree_head_and_reflog_are_graph_too() {
        let all = Concerns {
            reconcile: true,
            status: true,
            graph: true,
            ..Default::default()
        };
        assert_eq!(classify("/repo/.git/worktrees/wt2/HEAD"), all);
        assert_eq!(classify("/repo/.git/worktrees/wt2/logs/HEAD"), all);
    }

    #[test]
    fn a_linked_worktree_index_and_other_files_stay_status_and_reconcile() {
        let local = Concerns {
            reconcile: true,
            status: true,
            ..Default::default()
        };
        for path in [
            "/repo/.git/worktrees/wt2/index",
            "/repo/.git/worktrees/wt2/ORIG_HEAD",
            "/repo/.git/worktrees/wt2/HEAD.lock",
            "/repo/.git/worktrees/wt2/logs/ORIG_HEAD",
            "/repo/.git/worktrees/wt2/refs/HEAD",
            "/repo/.git/worktrees/HEAD",
            "/repo/.git/worktrees/wt2/x/logs/HEAD",
            "/repo/.git/worktrees/wt2/logs/x/HEAD",
        ] {
            assert_eq!(classify(path), local, "{path}");
        }
    }

    #[test]
    fn worktree_entry_is_reconcile_and_status() {
        assert_eq!(
            classify("/repo/.git/worktrees/wt2"),
            Concerns {
                reconcile: true,
                status: true,
                ..Default::default()
            }
        );
    }

    #[test]
    fn linked_worktree_index_is_reconcile_and_status() {
        assert_eq!(
            classify("/repo/.git/worktrees/wt2/index"),
            Concerns {
                reconcile: true,
                status: true,
                ..Default::default()
            }
        );
    }

    #[test]
    fn unrelated_git_path_touches_nothing() {
        assert_eq!(classify("/repo/.git/COMMIT_EDITMSG"), Concerns::default());
    }

    #[test]
    fn commit_burst_coalesces_to_one_status_and_one_graph() {
        // A commit writes the index plus refs/HEAD/logs in one batch. Merging the
        // per-path concerns must collapse to a single status + single graph
        // dispatch (not one per path) — the coalescing guarantee.
        let p = paths();
        let mut concerns = Concerns::default();
        for path in [
            "/repo/.git/index",
            "/repo/.git/refs/heads/main",
            "/repo/.git/HEAD",
            "/repo/.git/logs/HEAD",
        ] {
            concerns.merge(p.classify(Path::new(path)));
        }
        assert_eq!(
            concerns,
            Concerns {
                status: true,
                graph: true,
                ..Default::default()
            }
        );
    }

    /// Merging only ever adds a concern: one path's concern survives every
    /// other path of the batch, whether those raise it again or not at all.
    #[test]
    fn a_merged_concern_stays_set_whatever_is_merged_after_it() {
        let singles: [fn() -> Concerns; 5] = [
            || Concerns {
                reconcile: true,
                ..Default::default()
            },
            || Concerns {
                default_branch: true,
                ..Default::default()
            },
            || Concerns {
                graph: true,
                ..Default::default()
            },
            || Concerns {
                status: true,
                ..Default::default()
            },
            || Concerns {
                remotes: true,
                ..Default::default()
            },
        ];
        for single in singles {
            let mut concerns = Concerns::default();
            concerns.merge(single());
            assert_eq!(concerns, single(), "raised from nothing");
            concerns.merge(Concerns::default());
            assert_eq!(concerns, single(), "kept through a path without it");
            concerns.merge(single());
            assert_eq!(concerns, single(), "kept through a path raising it again");
        }
    }

    // -------------------------------------------------------------------
    // `reconcile()` invocation counting, called directly (bypassing the
    // debouncer entirely) so the assertion has zero dependency on
    // filesystem-event timing or debounce-batch splitting. This is
    // deliberately *not* driven through the real notify watcher: an
    // earlier version of this test lived in `tests/repo_monitor.rs` and
    // drove it by issuing real `git worktree add` calls and waiting for the
    // debouncer to settle, which proved flaky under `cargo test --workspace`
    // (heavy scheduling contention could stretch the gap between `reconcile`'s
    // own recompute finishing and the *independent* `concerns.status`
    // dispatch's recompute starting — both now serialize on the `recompute`
    // lock — well past any reasonable fixed "quiet" window). Calling
    // `reconcile` directly and awaiting it to completion sidesteps that
    // entirely: every git call it issues is guaranteed to be in the log the
    // moment `.await` returns, no polling required.
    // -------------------------------------------------------------------

    fn test_git(args: &[&str], cwd: &Path) {
        let out = std::process::Command::new("git")
            .args(args)
            .current_dir(cwd)
            .output()
            .expect("git invocation");
        assert!(
            out.status.success(),
            "git {:?} failed: {}",
            args,
            String::from_utf8_lossy(&out.stderr)
        );
    }

    fn test_init_openspec_repo(root: &Path) -> PathBuf {
        std::fs::create_dir_all(root.join("openspec/changes")).unwrap();
        test_git(&["init", "-b", "main"], root);
        test_git(&["config", "user.email", "t@t"], root);
        test_git(&["config", "user.name", "t"], root);
        test_git(&["commit", "--allow-empty", "-m", "init"], root);
        root.canonicalize().unwrap()
    }

    #[tokio::test]
    async fn reconcile_adding_three_worktrees_performs_exactly_one_recompute() {
        crate::git::invocation_log::enable();
        let tmp = tempfile::TempDir::new().unwrap();
        let root = test_init_openspec_repo(&tmp.path().join("repo"));

        let cfg = tmp.path().join("workspaces.json");
        let registry = Arc::new(Mutex::new(WorkspaceRegistry::new(cfg)));
        registry.lock().unwrap().register(root.clone()).unwrap();
        let watcher =
            WatcherManager::with_registry(Duration::from_millis(50), Some(registry.clone()));
        {
            let folders = registry.lock().unwrap().folders();
            for folder in folders {
                watcher.add_workspace(folder).await.unwrap();
            }
        }
        watcher.aggregate_and_emit();
        let repo_id = registry
            .lock()
            .unwrap()
            .entry(&root)
            .unwrap()
            .repo_id
            .clone()
            .unwrap();

        // Add all 3 worktrees on disk BEFORE calling reconcile — a single
        // `reconcile` call's own `git worktree list` diff then discovers all
        // 3 as newly-added in one pass, exactly like a settled debounced
        // batch would.
        for w in 1..=3 {
            let wt = tmp.path().join(format!("wt{w}"));
            test_git(
                &[
                    "worktree",
                    "add",
                    "-b",
                    &format!("b{w}"),
                    wt.to_str().unwrap(),
                ],
                &root,
            );
            std::fs::create_dir_all(wt.join("openspec/changes")).unwrap();
        }

        let mark = crate::git::invocation_log::mark();
        reconcile(&repo_id, &registry, &watcher).await;

        // `invocation_log` is process-global and shared with every other
        // test running concurrently in this same lib-test binary — filter
        // to this test's own tempdir so an unrelated test's git calls
        // landing inside this `mark`..`recorded_since` window (very
        // plausible under `cargo test --workspace`'s parallelism) can't
        // inflate the counts below. See the `invocation_log` module doc.
        // Canonicalized because recorded anchors are (via `root`'s own
        // `.canonicalize()` above) — `tmp.path()` itself is frequently a
        // symlinked form (e.g. macOS's `/var/...` vs. `/private/var/...`)
        // that would never prefix-match otherwise.
        let tmp_canonical = tmp.path().canonicalize().unwrap();
        let invocations: Vec<_> = crate::git::invocation_log::recorded_since(mark)
            .into_iter()
            .filter(|inv| inv.anchor.starts_with(&tmp_canonical))
            .collect();
        let status_calls = invocations
            .iter()
            .filter(|inv| inv.args.iter().any(|a| a == "status"))
            .count();
        assert_eq!(
            status_calls, 4,
            "one reconcile() call over a repo with 4 worktrees (main + 3 added) must \
             perform exactly one coalesced recompute — 4 status calls, not one recompute \
             per added worktree: {invocations:?}"
        );
        let worktree_list_calls = invocations
            .iter()
            .filter(|inv| inv.args.first().map(String::as_str) == Some("worktree"))
            .count();
        assert_eq!(
            worktree_list_calls, 1,
            "exactly one `git worktree list` call, the uncontended `reconcile_unlocked` gather: \
             the recompute resolves the main worktree with no subprocess \
             (`workspace-registry`: *Main Worktree Resolved Without a Subprocess*), and \
             no call is made per added worktree: {invocations:?}"
        );
    }

    fn installed_at(tmp: &Path) -> (RepoId, RepoMonitor) {
        let repo_id = RepoId(tmp.join(".git"));
        std::fs::create_dir_all(repo_id.as_path()).unwrap();
        let registry = Arc::new(Mutex::new(WorkspaceRegistry::new(tmp.join("ws.json"))));
        let monitor = RepoMonitor::install(
            repo_id.clone(),
            registry,
            WatcherManager::new(Duration::from_millis(40)),
            Duration::from_millis(40),
        );
        (repo_id, monitor)
    }

    #[tokio::test]
    async fn a_monitor_names_the_repository_it_was_installed_for() {
        let tmp = tempfile::TempDir::new().unwrap();
        let (repo_id, monitor) = installed_at(tmp.path());
        assert_eq!(monitor.repo_id(), &repo_id);
    }

    /// The task reads the debouncer's batches until the debouncer is gone;
    /// it is aborted with the monitor, so only a debouncer dropped ahead of
    /// it lets the loop end by itself.
    #[tokio::test]
    async fn the_task_ends_when_its_debouncer_is_dropped() {
        let tmp = tempfile::TempDir::new().unwrap();
        let (_repo_id, mut monitor) = installed_at(tmp.path());
        let task = monitor.task.take().expect("a task was spawned");

        drop(monitor.debouncer.take());
        tokio::time::timeout(Duration::from_secs(30), task)
            .await
            .expect("the task outlived its debouncer")
            .expect("the task ended without panicking");
        assert!(!monitor.observes_git_events());
    }

    fn events_so_far(rx: &mut tokio::sync::broadcast::Receiver<CacheEvent>) -> Vec<CacheEvent> {
        std::iter::from_fn(|| rx.try_recv().ok()).collect()
    }

    /// A monitor reports the default branch it resolved when it was
    /// installed.
    #[tokio::test]
    async fn a_monitor_answers_with_the_default_branch_it_resolved() {
        let tmp = tempfile::TempDir::new().unwrap();
        let root = test_init_openspec_repo(&tmp.path().join("repo"));
        test_git(&["config", "init.defaultBranch", "trunk"], &root);
        let registry = Arc::new(Mutex::new(WorkspaceRegistry::new(
            tmp.path().join("ws.json"),
        )));
        let monitor = RepoMonitor::install(
            RepoId(root.join(".git")),
            registry,
            WatcherManager::new(Duration::from_millis(40)),
            Duration::from_millis(40),
        );
        assert_eq!(monitor.default_branch().as_deref(), Some("trunk"));
    }

    /// Dropping a monitor aborts its task where it stands, in the middle of a
    /// batch included: a task left to end by itself would first finish the
    /// dispatch it is in, here a status refresh parked behind the registry
    /// lock for as long as the test holds it.
    #[tokio::test]
    async fn dropping_a_monitor_aborts_its_task_in_the_middle_of_a_batch() {
        let tmp = tempfile::TempDir::new().unwrap();
        // Canonical, so the paths the watcher reports match the classifier's.
        let root = tmp.path().canonicalize().unwrap();
        let repo_id = RepoId(root.join(".git"));
        std::fs::create_dir_all(repo_id.as_path()).unwrap();
        let registry = Arc::new(Mutex::new(WorkspaceRegistry::new(root.join("ws.json"))));
        let watcher =
            WatcherManager::with_registry(Duration::from_millis(40), Some(registry.clone()));
        let mut rx = watcher.subscribe();
        let monitor = RepoMonitor::install(
            repo_id.clone(),
            registry.clone(),
            watcher,
            Duration::from_millis(40),
        );

        // Hold the registry on a thread of its own until released (or until
        // this test unwinds, which hangs up `release`).
        let (release, released) = std::sync::mpsc::channel::<()>();
        let (locked, is_locked) = std::sync::mpsc::channel::<()>();
        let holder = std::thread::spawn(move || {
            let _held = registry.lock().unwrap();
            locked.send(()).unwrap();
            let _ = released.recv();
        });
        is_locked
            .recv_timeout(Duration::from_secs(30))
            .expect("the registry was locked");

        // `HEAD` moving is a graph and a status concern. The graph event is
        // emitted first, and on this single-threaded runtime the task runs
        // on from there to its next await, the status refresh, before this
        // test can read the event. Written until it is seen: a watch that
        // was only just established may not report its first moments.
        let head = repo_id.as_path().join("HEAD");
        let deadline = std::time::Instant::now() + Duration::from_secs(30);
        let mut graph_changed = false;
        let mut attempt = 0;
        while !graph_changed && std::time::Instant::now() < deadline {
            attempt += 1;
            std::fs::write(&head, format!("ref: refs/heads/b{attempt}\n")).unwrap();
            graph_changed = matches!(
                tokio::time::timeout(Duration::from_millis(500), rx.recv()).await,
                Ok(Ok(CacheEvent::GraphChanged { .. }))
            );
        }
        assert!(graph_changed, "the HEAD write reached the monitor");
        let task = monitor.task.as_ref().expect("a task").abort_handle();
        assert!(!task.is_finished(), "parked behind the registry lock");

        drop(monitor);
        let aborted = tokio::time::timeout(Duration::from_secs(5), async {
            while !task.is_finished() {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await;
        assert!(
            aborted.is_ok(),
            "the task outlived its monitor, still waiting on its batch"
        );

        drop(release);
        holder.join().unwrap();
    }

    #[tokio::test]
    async fn a_reconcile_through_a_poisoned_registry_changes_nothing() {
        let tmp = tempfile::TempDir::new().unwrap();
        let registry = Arc::new(Mutex::new(WorkspaceRegistry::new(
            tmp.path().join("ws.json"),
        )));
        let poisoner = registry.clone();
        let panicked = std::thread::spawn(move || {
            let _held = poisoner.lock().unwrap();
            panic!("poisoning the registry lock for the test");
        })
        .join();
        assert!(panicked.is_err());
        let watcher = WatcherManager::new(Duration::from_millis(40));
        let mut rx = watcher.subscribe();

        reconcile(&RepoId(tmp.path().join(".git")), &registry, &watcher).await;

        assert!(events_so_far(&mut rx).is_empty());
        assert_eq!(watcher.watched_count(), 0);
    }

    /// Of three folders a reconcile reports, only the one that can be watched
    /// is: one is gone by the time it is applied, and one cannot be parsed,
    /// its `openspec/changes` being a file.
    #[tokio::test]
    async fn an_applied_reconcile_watches_only_the_folders_it_can() {
        let tmp = tempfile::TempDir::new().unwrap();
        let root = tmp.path().canonicalize().unwrap();
        let folder = |name: &str| crate::types::WorkspaceFolder::from_path(root.join(name));
        std::fs::create_dir_all(root.join("good/openspec/changes")).unwrap();
        std::fs::create_dir_all(root.join("unparseable/openspec")).unwrap();
        std::fs::write(root.join("unparseable/openspec/changes"), "a file").unwrap();
        let watcher = WatcherManager::new(Duration::from_millis(40));
        let mut rx = watcher.subscribe();

        apply_reconciled(&watcher, Vec::new(), Vec::new()).await;
        assert!(events_so_far(&mut rx).is_empty(), "nothing to apply");

        let added = vec![folder("gone"), folder("unparseable"), folder("good")];
        apply_reconciled(&watcher, added, vec![root.join("removed")]).await;

        assert!(watcher.is_watching(&root.join("good")));
        assert!(!watcher.is_watching(&root.join("unparseable")));
        assert!(!watcher.is_watching(&root.join("gone")));
        let raw: Vec<CacheEvent> = events_so_far(&mut rx)
            .into_iter()
            .filter(|event| {
                matches!(
                    event,
                    CacheEvent::Updated { .. } | CacheEvent::WorkspaceRemoved { .. }
                )
            })
            .collect();
        assert_eq!(
            raw,
            [
                CacheEvent::WorkspaceRemoved {
                    workspace: root.join("removed")
                },
                CacheEvent::Updated {
                    workspace: root.join("good")
                },
            ]
        );
    }
}
