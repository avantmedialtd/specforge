//! Thin wrapper over the system `git` binary.
//!
//! All operations shell out to `git`. If `git` is missing or returns a
//! non-zero exit code the relevant function returns `None` (or an empty
//! list) — callers degrade gracefully to "not a git repository" rather
//! than failing.
//!
//! Operations used:
//! - `rev-parse --git-common-dir` — identify the repo a workspace belongs to
//! - `symbolic-ref --short refs/remotes/origin/HEAD` — default branch from remote
//! - `config --get init.defaultBranch` — default branch fallback
//! - `branch --show-current` — current branch of a worktree
//! - `worktree list --porcelain` — enumerate every worktree of a repo

use crate::diff::{
    parse_diff, text_lines, ByteBudget, DiffContent, DiffFile, FileStatus,
    REQUESTED_FILE_BYTES_LIMIT, STREAMED_READ_BYTES_LIMIT,
};
use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{ChildStdout, Command, Stdio};

/// Canonical absolute path to a repository's git common directory (the one
/// shared by every worktree). Two worktrees of the same repository have the
/// same `RepoId`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RepoId(pub PathBuf);

impl RepoId {
    pub fn as_path(&self) -> &Path {
        &self.0
    }
    pub fn into_path_buf(self) -> PathBuf {
        self.0
    }
}

/// A worktree's current branch and the upstream it tracks, read from the one
/// `git status --porcelain=v2 --branch` invocation that also yields its
/// [`WorktreeStatus`] (`pull-request-worktree-links`: *Worktree Upstreams Are
/// Recorded*).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BranchState {
    /// The checked-out branch; `None` for a detached HEAD.
    pub head: Option<String>,
    /// The raw `# branch.upstream` value — `<remote>/<branch>`, where the
    /// remote name may itself contain `/`, so splitting it needs the
    /// repository's remote names. `None` when the branch tracks nothing.
    pub upstream: Option<String>,
}

/// One configured remote and its fetch URL as git resolves it (after
/// `url.<base>.insteadOf` rewrites), from `git remote -v`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Remote {
    pub name: String,
    pub url: String,
}

/// How a remote URL reaches its host. Only an SSH remote on an unrecognised
/// host can be an SSH host alias, which is why the transport is kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemoteTransport {
    Ssh,
    Https,
}

/// A remote URL reduced to what a pull request is matched against: the host
/// and the `owner/name` path, both lower-cased
/// (`pull-request-worktree-links`: *Repository Remote Identities*).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteIdentity {
    pub transport: RemoteTransport,
    pub host: String,
    pub path: String,
}

/// A single worktree of a repository, as parsed from
/// `git worktree list --porcelain`. `branch` is `None` for detached HEAD or
/// bare worktrees. `is_main` marks the canonical first entry (the directory
/// that contains `.git/`, not a `.git` file). `is_prunable` marks worktrees
/// whose on-disk path is missing but whose metadata still exists under
/// `.git/worktrees/<name>/`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorktreeInfo {
    pub path: PathBuf,
    pub branch: Option<String>,
    pub is_main: bool,
    pub is_prunable: bool,
}

/// The kind of a ref decoration attached to a commit, parsed from
/// `git log`'s `%D` placeholder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RefKind {
    /// A local branch head (e.g. `master`).
    LocalBranch,
    /// A remote-tracking branch head (e.g. `origin/master`).
    RemoteBranch,
    /// An annotated or lightweight tag (e.g. `v0.1.0`).
    Tag,
    /// The `HEAD` pointer itself (present on the checked-out commit).
    Head,
}

/// A single ref decoration on a commit. `name` is the human-facing label
/// (`master`, `origin/master`, `v0.1.0`, or `HEAD`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitRef {
    pub name: String,
    pub kind: RefKind,
}

/// A single git trailer — a `Key: value` line from the last paragraph of a
/// commit message, as recognised by git's own trailer parser (`%(trailers)`).
/// Captured verbatim and rendered as neutral metadata; no key is special-cased.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Trailer {
    pub key: String,
    pub value: String,
}

/// One commit as extracted from `git log` — the raw input to the graph
/// layout. Not itself an IPC type; the layout converts it into a serialised
/// laid-out commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawCommit {
    /// Full 40-char commit hash.
    pub id: String,
    /// Parent hashes in git's order (first parent is the mainline).
    pub parents: Vec<String>,
    pub author: String,
    /// Author date, ISO-8601 / strict (`%aI`).
    pub date: String,
    pub subject: String,
    /// Structured ref decorations parsed from `%D`.
    pub refs: Vec<CommitRef>,
    /// Git trailers from the message's last paragraph, in git's order.
    pub trailers: Vec<Trailer>,
}

/// One commit with its parents, ref decorations, and **full** author identity,
/// for the commit garden. Like [`RawCommit`] but carries the author email
/// (`%ae`) so a node can be attributed to an author; it keeps refs (so the
/// garden's graph can show branch/tag/HEAD labels) and drops trailers. Not an
/// IPC type — the garden derivation consumes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthoredCommit {
    pub id: String,
    pub parents: Vec<String>,
    pub author: crate::identity::Author,
    /// Author date, ISO-8601 / strict (`%aI`).
    pub date: String,
    pub subject: String,
    pub refs: Vec<CommitRef>,
}

/// What a commit's diff reads compare, read by [`commit_base`]: the commit
/// against its first parent, or a root commit against the empty tree
/// (`commit-graph`: *Commit Detail View*). Its field is private, so the parent
/// a read diffs against is always the one git reported and never one a caller
/// supplied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitBase {
    /// What a read passes after `--end-of-options`, each a full hex id git
    /// reported: the first parent and then the commit, or the commit alone
    /// for a root commit, which the reads' fixed `--root` flag diffs against
    /// the empty tree.
    revisions: Vec<String>,
}

/// Why a read of a commit's diff failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum CommitReadError {
    /// `git` is unavailable, exited non-zero, or wrote output that could not
    /// be read, as for a reference that names no commit.
    #[error("commit could not be read")]
    CommandFailed,
    /// A one-file read named no file the commit changed, as a path that was
    /// not valid UTF-8 and reached the caller decoded lossily does.
    #[error("no such file in commit")]
    NoSuchFile,
    /// The reference is not a hexadecimal object id, so `git` was not run.
    #[error("invalid commit reference")]
    InvalidReference,
}

/// How a git invocation is anchored: in a working directory (`current_dir`) or
/// against a bare git dir (`--git-dir`). Centralising the two shapes is what
/// lets one place route WSL-hosted repositories through `wsl.exe` to the
/// distribution's native git.
#[derive(Clone, Copy)]
enum GitAnchor<'a> {
    Cwd(&'a Path),
    GitDir(&'a Path),
}

/// The packaged app is a GUI-subsystem process with no console, so a
/// console-subsystem child (`git.exe`, `wsl.exe`) would otherwise be given a
/// fresh console whose window flashes on screen for every invocation.
/// `CREATE_NO_WINDOW` gives the child an invisible console instead — console
/// APIs still work, and stdio is piped by the `.output()` call sites anyway.
#[cfg(target_os = "windows")]
fn suppress_console_window(cmd: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    cmd.creation_flags(CREATE_NO_WINDOW);
}

/// Test-only instrumentation: records every [`git_command`] invocation's
/// anchor path and arguments, so tests can assert *how many* git subprocesses
/// an operation issued and *for which repository* — the property the
/// coalescing and scoping work in this module exists to bound. Not
/// `#[cfg(test)]`, deliberately: integration tests under `openspec-core/tests/`
/// compile this crate as an ordinary dependency, and `#[cfg(test)]` items are
/// invisible outside the crate's own unit-test build. Recording is off by
/// default ([`enable`] turns it on) and, when off, costs one relaxed atomic
/// load per invocation — negligible next to the invocation's own ~25ms
/// process-spawn cost, and nothing production code ever calls, so a real
/// build's log stays permanently empty.
///
/// Recording is process-global, so tests running concurrently in the same
/// binary all append to the same log. This is safe without serializing tests:
/// take a [`mark`] before the operation under test, inspect only
/// [`recorded_since`] that mark, and filter by a path unique to the test
/// (its own `TempDir`) — a concurrently-running unrelated test's invocations
/// land outside that filter even if they interleave in the shared log.
///
/// Test-only in intent despite the public, unconditionally-compiled API —
/// `#[doc(hidden)]` keeps it out of generated documentation without making
/// it actually private (which the cross-crate visibility above requires).
#[doc(hidden)]
pub mod invocation_log {
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Mutex;

    /// One recorded `git`/`wsl.exe` invocation.
    #[derive(Debug, Clone)]
    pub struct Invocation {
        pub anchor: PathBuf,
        pub args: Vec<String>,
    }

    static ENABLED: AtomicBool = AtomicBool::new(false);
    static LOG: Mutex<Vec<Invocation>> = Mutex::new(Vec::new());

    pub(super) fn record(anchor: &Path, args: &[&str]) {
        if !ENABLED.load(Ordering::Relaxed) {
            return;
        }
        // Poison-tolerant: this is test-only instrumentation shared by the
        // whole process, so one panicking test must not wedge every other
        // test's ability to record/read invocations for the rest of the run.
        LOG.lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(Invocation {
                anchor: anchor.to_path_buf(),
                args: args.iter().map(|s| s.to_string()).collect(),
            });
    }

    /// Begin recording. Idempotent; has no matching `disable` — tests are
    /// short-lived processes, so "on for the rest of this test binary" is
    /// sufficient, and it keeps this module from ever turning recording back
    /// off underneath a different concurrently-running test.
    pub fn enable() {
        ENABLED.store(true, Ordering::Relaxed);
    }

    /// Current log length — snapshot before the operation under test, then
    /// pass to [`recorded_since`] to see only what that operation logged.
    pub fn mark() -> usize {
        LOG.lock().unwrap_or_else(|e| e.into_inner()).len()
    }

    /// Every invocation recorded since `mark`.
    pub fn recorded_since(mark: usize) -> Vec<Invocation> {
        LOG.lock().unwrap_or_else(|e| e.into_inner())[mark..].to_vec()
    }
}

/// Build a `git` command for `args`, anchored per `anchor`. For a WSL-hosted
/// anchor path (Windows only) the command runs the distribution's native git
/// via `wsl.exe`, with the anchor path translated to its Linux form; otherwise
/// it is a plain `git` invocation. Path arguments inside `args` are assumed to
/// be repo-relative (`openspec/changes`, `<sha>:<path>`, refs) — never absolute
/// Windows paths — so they need no translation; the only path that crosses the
/// boundary is the anchor.
fn git_command(anchor: GitAnchor, args: &[&str]) -> Command {
    let anchor_path = match anchor {
        GitAnchor::Cwd(p) | GitAnchor::GitDir(p) => p,
    };
    invocation_log::record(anchor_path, args);

    #[cfg(target_os = "windows")]
    {
        if let Some(wsl) = crate::wsl::parse_wsl_path(anchor_path) {
            let wsl_anchor = match anchor {
                GitAnchor::Cwd(_) => crate::wsl::WslGitAnchor::Cwd(&wsl.linux_path),
                GitAnchor::GitDir(_) => crate::wsl::WslGitAnchor::GitDir(&wsl.linux_path),
            };
            let mut cmd = Command::new("wsl.exe");
            cmd.args(crate::wsl::wsl_git_command_args(
                &wsl.distro,
                wsl_anchor,
                args,
            ));
            suppress_console_window(&mut cmd);
            return cmd;
        }
    }
    let mut cmd = Command::new("git");
    match anchor {
        GitAnchor::Cwd(p) => {
            cmd.current_dir(p);
        }
        GitAnchor::GitDir(p) => {
            cmd.arg("--git-dir").arg(p);
        }
    }
    cmd.args(args);
    #[cfg(target_os = "windows")]
    suppress_console_window(&mut cmd);
    cmd
}

/// What a git query printed, trimmed of the newline that ends it: `None` when
/// it is not UTF-8 or when git printed nothing, as it does for a value set to
/// the empty string and for the branch of a detached HEAD.
fn printed_value(stdout: Vec<u8>) -> Option<String> {
    let raw = String::from_utf8(stdout).ok()?;
    let trimmed = raw.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

/// Detect the git common directory that owns `path`. Returns `None` when
/// `path` is not inside a git repository or when `git` is missing on PATH.
pub fn git_common_dir(path: &Path) -> Option<RepoId> {
    let output = git_command(GitAnchor::Cwd(path), &["rev-parse", "--git-common-dir"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let printed = printed_value(output.stdout)?;
    let candidate = Path::new(&printed);
    let absolute = if candidate.is_absolute() {
        candidate.to_path_buf()
    } else {
        path.join(candidate)
    };
    crate::paths::canonicalize(&absolute).ok().map(RepoId)
}

/// The root of the working tree that contains `path`, as git itself resolves it
/// (`git rev-parse --show-toplevel`): the deepest linked worktree, a
/// submodule's own working tree, or a `--separate-git-dir` repository's work
/// tree — never a git directory, which `git worktree list` can name as a
/// repository's main worktree. `None` outside any working tree (inside a bare
/// repository or a git directory) and when `git` is missing on PATH.
pub fn worktree_toplevel(path: &Path) -> Option<PathBuf> {
    let output = git_command(GitAnchor::Cwd(path), &["rev-parse", "--show-toplevel"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let printed = printed_value(output.stdout)?;
    let trimmed = printed.as_str();
    // A WSL repository's git answers with a Linux path; translate it to the
    // UNC form every other path for that repository takes, as `worktree_list`
    // does, so the registry never holds two spellings of one folder.
    #[cfg(target_os = "windows")]
    if let Some(wsl) = crate::wsl::parse_wsl_path(path) {
        return crate::paths::canonicalize(&crate::wsl::wsl_to_unc(&wsl.distro, trimmed)).ok();
    }
    crate::paths::canonicalize(Path::new(trimmed)).ok()
}

/// Resolve the default branch of a repository via the documented cascade:
///
/// 1. `refs/remotes/origin/HEAD` (stripped of the `origin/` prefix)
/// 2. `init.defaultBranch` from the repository's config
/// 3. The branch currently checked out in the main worktree
///
/// Returns `None` when every step fails (e.g. brand-new bare repo with no
/// remote, no init config, and a detached HEAD in the main worktree).
pub fn default_branch(common_dir: &RepoId) -> Option<String> {
    // Neither read answers with an empty value (`printed_value`), and a ref
    // name cannot end in the `/` that would leave nothing after `origin/`.
    if let Some(value) = symbolic_ref(common_dir, "refs/remotes/origin/HEAD") {
        return Some(value.strip_prefix("origin/").unwrap_or(&value).to_string());
    }
    if let Some(value) = config_get(common_dir, "init.defaultBranch") {
        return Some(value);
    }
    current_branch(&main_worktree_for_common_dir(&common_dir.0))
}

/// Branch currently checked out in `worktree_path`, or `None` if HEAD is
/// detached or if `git` reports nothing usable.
pub fn current_branch(worktree_path: &Path) -> Option<String> {
    let output = git_command(GitAnchor::Cwd(worktree_path), &["branch", "--show-current"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    printed_value(output.stdout)
}

/// Git commit state of a single change's `openspec/changes/<id>/` directory
/// within one worktree. `Untracked` is a directory git has never seen (a
/// brand-new spec that exists only as uncommitted files in a worktree);
/// `Modified` is a tracked directory with staged or unstaged edits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SpecCommitState {
    Committed,
    Modified,
    Untracked,
}

/// Working-tree status of one git worktree: the whole-worktree dirty bit plus a
/// per-change commit-state classification for the change ids the caller asked
/// about. Internal — does not cross the IPC boundary; only the derived
/// [`SpecCommitState`] and the `RepoView` rollup booleans are serialized.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WorktreeStatus {
    /// True when the worktree has any uncommitted change at all (staged,
    /// unstaged, or untracked), regardless of whether it touches `openspec/`.
    pub dirty: bool,
    /// Non-`Committed` states keyed by change id. An id absent from the map is
    /// `Committed` (see [`WorktreeStatus::spec_state`]).
    pub spec_states: std::collections::HashMap<String, SpecCommitState>,
}

impl WorktreeStatus {
    /// A clean worktree: not dirty, every change committed. The
    /// graceful-degradation result when git is unavailable, and a test helper.
    pub fn clean() -> Self {
        Self::default()
    }

    /// Commit state of `change_id`, defaulting to `Committed` for any id not in
    /// the map.
    pub fn spec_state(&self, change_id: &str) -> SpecCommitState {
        self.spec_states
            .get(change_id)
            .copied()
            .unwrap_or(SpecCommitState::Committed)
    }
}

/// Compute a worktree's current branch and working-tree status in a single
/// invocation — `git status --porcelain=v2 --branch` emits a `# branch.head`
/// header line alongside entry lines classifying the worktree's dirty state,
/// replacing what used to be a separate `current_branch` call plus a
/// `git status --porcelain` (v1) call with one spawn per worktree.
/// `--no-optional-locks` avoids the index-rewrite feedback loop (see
/// `--no-optional-locks` below); `--untracked-files=all` / `--no-renames` /
/// `core.quotepath=false` pin the entry-line shape. Routed through
/// [`git_command`] so the WSL backend applies unchanged.
///
/// Degrades to `(None, WorktreeStatus::clean())` when git is missing or the
/// command fails.
///
/// **v1/v2 format note** (verified against real git 2.50.1, while both
/// parsers still existed side by side): a path containing a plain space was
/// C-quoted by the short `--porcelain` format but *not* by `--porcelain=v2`,
/// independent of `core.quotepath` — the two formats were otherwise
/// equivalent for every entry shape this parses. That was a correctness
/// *improvement* in this v2 parser, not a regression: the old v1 parser
/// never unescaped quoted lines, so a space-containing change id was
/// silently misreported as `Committed`; this parser classifies it correctly
/// (see `v2_status_correctly_classifies_a_path_containing_a_space`).
pub fn worktree_branch_and_status(
    worktree: &Path,
    change_ids: &[String],
) -> (BranchState, WorktreeStatus) {
    try_worktree_branch_and_status(worktree, change_ids).unwrap_or_default()
}

/// [`worktree_branch_and_status`] without the degradation: `None` when git is
/// missing or the command fails, so a caller that remembers the result (the
/// watcher's per-worktree git-state memo) can tell a read it must not keep
/// from a genuinely clean, branchless worktree.
pub(crate) fn try_worktree_branch_and_status(
    worktree: &Path,
    change_ids: &[String],
) -> Option<(BranchState, WorktreeStatus)> {
    let output = match git_command(
        GitAnchor::Cwd(worktree),
        &[
            "--no-optional-locks",
            "-c",
            "core.quotepath=false",
            "status",
            "--porcelain=v2",
            "--branch",
            "--untracked-files=all",
            "--no-renames",
        ],
    )
    .output()
    {
        Ok(o) if o.status.success() => o,
        _ => return None,
    };
    let raw = String::from_utf8_lossy(&output.stdout);
    Some(parse_status_porcelain_v2(&raw, change_ids))
}

/// Parse `git status --porcelain=v2 --branch` (`--no-renames`) output into a
/// branch name and a [`WorktreeStatus`]. Split out from
/// [`worktree_branch_and_status`] so it is unit-testable without invoking
/// git. A tracked modification outranks an untracked entry (precedence:
/// Modified > Untracked > Committed) over the v2 line shapes:
///
/// - `# branch.head <name>` — the branch (`(detached)` → `None`, matching
///   `current_branch`'s contract for a detached HEAD)
/// - `1 <XY> <sub> <mH> <mI> <mW> <hH> <hI> <path>` — an ordinary tracked
///   entry (7 metadata columns before the path)
/// - `u <XY> <sub> <m1> <m2> <m3> <mW> <h1> <h2> <h3> <path>` — an unmerged
///   (conflict) entry, also tracked (9 metadata columns before the path)
/// - `2 <XY> <sub> <mH> <mI> <mW> <hH> <hI> <Xscore> <path>\t<origPath>` — a
///   renamed/copied entry; doesn't occur with `--no-renames`, handled anyway
///   for robustness (8 metadata columns, then a TAB-separated orig path)
/// - `? <path>` — untracked
///
/// Unlike v1, the line-type prefix alone distinguishes tracked from
/// untracked (only `?` lines are untracked), so the `XY` code itself never
/// needs parsing.
fn parse_status_porcelain_v2(raw: &str, change_ids: &[String]) -> (BranchState, WorktreeStatus) {
    let prefixes: Vec<String> = change_ids
        .iter()
        .map(|id| format!("openspec/changes/{id}/"))
        .collect();
    let mut tracked = vec![false; change_ids.len()];
    let mut untracked = vec![false; change_ids.len()];
    let mut dirty = false;
    let mut branch = BranchState::default();

    for line in raw.lines() {
        if let Some(rest) = line.strip_prefix("# branch.head ") {
            branch.head = (rest != "(detached)").then(|| rest.to_string());
            continue;
        }
        // Printed only when the branch tracks something; split into remote
        // and branch later, against the repository's remote names.
        if let Some(rest) = line.strip_prefix("# branch.upstream ") {
            branch.upstream = Some(rest.to_string());
            continue;
        }
        if let Some(rest) = line.strip_prefix("1 ") {
            dirty = true;
            mark_prefix_v2(v2_path_after(rest, 7), &prefixes, &mut tracked);
        } else if let Some(rest) = line.strip_prefix("u ") {
            dirty = true;
            mark_prefix_v2(v2_path_after(rest, 9), &prefixes, &mut tracked);
        } else if let Some(rest) = line.strip_prefix("2 ") {
            dirty = true;
            let combined = v2_path_after(rest, 8);
            let path = combined.split('\t').next().unwrap_or(combined);
            mark_prefix_v2(path, &prefixes, &mut tracked);
        } else if let Some(path) = line.strip_prefix("? ") {
            dirty = true;
            mark_prefix_v2(path, &prefixes, &mut untracked);
        }
        // Other `#` header lines (branch.oid, branch.ab) and
        // `!` (ignored, not requested here) carry nothing this caller needs.
    }

    let mut spec_states = std::collections::HashMap::new();
    for (i, id) in change_ids.iter().enumerate() {
        let state = if tracked[i] {
            SpecCommitState::Modified
        } else if untracked[i] {
            SpecCommitState::Untracked
        } else {
            continue;
        };
        spec_states.insert(id.clone(), state);
    }

    (branch, WorktreeStatus { dirty, spec_states })
}

/// Extract the pathname from a v2 entry line's fields after skipping `skip`
/// space-separated metadata columns (status code, submodule state, modes,
/// object ids, …) — the remaining text, which may itself contain spaces, is
/// the path.
fn v2_path_after(rest: &str, skip: usize) -> &str {
    rest.splitn(skip + 1, ' ').last().unwrap_or("")
}

/// Flag every `prefixes[i]` that `path` starts with in the corresponding
/// `flags[i]` — shared by every v2 entry-line branch in
/// [`parse_status_porcelain_v2`].
fn mark_prefix_v2(path: &str, prefixes: &[String], flags: &mut [bool]) {
    for (i, prefix) in prefixes.iter().enumerate() {
        if path.starts_with(prefix.as_str()) {
            flags[i] = true;
        }
    }
}

/// List the markdown files git can see in `worktree`: everything in the index
/// (`--cached`) plus untracked files git does not ignore (`--others
/// --exclude-standard`), pathspec-limited to `*.md` case-insensitively
/// (`:(icase)`). Reads the index rather than walking the working tree, so an
/// ignored directory (`node_modules/`, `target/`, …) is never visited.
/// Deduped and sorted (an unmerged index entry can repeat a
/// path across stages). Paths come back repo-relative with forward slashes on
/// every platform. Returns `None` on spawn/exit failure, matching the other
/// helpers here.
pub fn markdown_files(worktree: &Path) -> Option<Vec<String>> {
    listed_files(worktree, Some(":(icase)*.md"))
}

/// All tracked and unignored paths, including dotfiles and extensionless files.
pub fn workspace_files(worktree: &Path) -> Option<Vec<String>> {
    listed_files(worktree, None)
}

/// Recheck one file at read time. A directory pathspec may return descendants;
/// only an exact match authorizes the request.
pub fn lists_file(worktree: &Path, path: &str) -> bool {
    listed_files(worktree, Some(&format!(":(literal){path}")))
        .is_some_and(|files| files.iter().any(|file| file == path))
}

fn listed_files(worktree: &Path, pathspec: Option<&str>) -> Option<Vec<String>> {
    let mut args = vec![
        "ls-files",
        "--cached",
        "--others",
        "--exclude-standard",
        "-z",
        "--",
    ];
    args.extend(pathspec);
    let output = git_command(GitAnchor::Cwd(worktree), &args).output().ok()?;
    if !output.status.success() {
        return None;
    }
    // A path the string-based address cannot represent must not blank the tree.
    let mut files: Vec<_> = output
        .stdout
        .split(|&b| b == 0)
        .filter(|path| !path.is_empty())
        .filter_map(|path| std::str::from_utf8(path).ok().map(str::to_owned))
        .collect();
    files.sort_unstable();
    files.dedup();
    Some(files)
}

/// The local git identity (`user.name` / `user.email`) in effect at `path`,
/// read with git's normal repository-local → global cascade. Returns `None`
/// when `git` is missing or neither value is configured; an [`Author`]
/// (`crate::identity::Author`) with only one component when only one is set.
/// This is the identity the watcher stamps on live achievements for a workspace.
pub fn git_identity(path: &Path) -> Option<crate::identity::Author> {
    let name = git_config_value(path, "user.name");
    let email = git_config_value(path, "user.email");
    if name.is_none() && email.is_none() {
        return None;
    }
    Some(crate::identity::Author { name, email })
}

/// Read a single git config value as seen from `path` (repo-local with global
/// fallback, git's default). `None` on any error or an empty value.
fn git_config_value(path: &Path, key: &str) -> Option<String> {
    let output = git_command(GitAnchor::Cwd(path), &["config", "--get", key])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    printed_value(output.stdout)
}

/// Enumerate every worktree of the repository identified by `common_dir`.
/// Returns an empty vec on error (git missing, command failed) — callers
/// treat that the same as "not a git repository."
pub fn worktree_list(common_dir: &RepoId) -> Vec<WorktreeInfo> {
    let output = match git_command(
        GitAnchor::GitDir(&common_dir.0),
        &["worktree", "list", "--porcelain"],
    )
    .output()
    {
        Ok(o) if o.status.success() => o,
        _ => return Vec::new(),
    };
    let raw = match String::from_utf8(output.stdout) {
        Ok(s) => s,
        Err(_) => return Vec::new(),
    };
    // A WSL repo's git reports Linux worktree paths; translate them to the
    // Windows UNC form so the registry stores the same shape it does for the
    // user-registered workspace. `None` elsewhere keeps native canonicalisation.
    #[cfg(target_os = "windows")]
    let wsl_distro = crate::wsl::parse_wsl_path(&common_dir.0).map(|w| w.distro);
    #[cfg(not(target_os = "windows"))]
    let wsl_distro: Option<String> = None;
    parse_worktree_porcelain(&raw, wsl_distro.as_deref())
}

fn parse_worktree_porcelain(text: &str, wsl_distro: Option<&str>) -> Vec<WorktreeInfo> {
    let mut out = Vec::new();
    let blocks: Vec<&str> = text
        .split("\n\n")
        .filter(|b| !b.trim().is_empty())
        .collect();
    for (idx, block) in blocks.iter().enumerate() {
        let mut path: Option<PathBuf> = None;
        let mut branch: Option<String> = None;
        let mut prunable = false;
        for line in block.lines() {
            if let Some(rest) = line.strip_prefix("worktree ") {
                path = Some(PathBuf::from(rest));
            } else if let Some(rest) = line.strip_prefix("branch ") {
                let stripped = rest.strip_prefix("refs/heads/").unwrap_or(rest);
                if !stripped.is_empty() {
                    branch = Some(stripped.to_string());
                }
            } else if line.starts_with("prunable") {
                prunable = true;
            }
        }
        let Some(path) = path else { continue };
        let resolved = match wsl_distro {
            // WSL: git reports Linux paths; translate to the Windows UNC form.
            // The registry canonicalises the result (over 9P) the same way it
            // does the user-registered workspace, keeping one stable RepoId.
            Some(distro) => crate::wsl::wsl_to_unc(distro, &path.to_string_lossy()),
            // For prunable worktrees the path is missing on disk so canonicalize
            // fails — fall back to the literal path so we can still identify it
            // for removal.
            None => crate::paths::canonicalize(&path).unwrap_or(path),
        };
        out.push(WorktreeInfo {
            path: resolved,
            branch,
            is_main: idx == 0,
            is_prunable: prunable,
        });
    }
    out
}

fn symbolic_ref(common_dir: &RepoId, ref_name: &str) -> Option<String> {
    let output = git_command(
        GitAnchor::GitDir(&common_dir.0),
        &["symbolic-ref", "--short", ref_name],
    )
    .output()
    .ok()?;
    if !output.status.success() {
        return None;
    }
    printed_value(output.stdout)
}

fn config_get(common_dir: &RepoId, key: &str) -> Option<String> {
    let output = git_command(GitAnchor::GitDir(&common_dir.0), &["config", "--get", key])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    printed_value(output.stdout)
}

/// The main worktree of the repository whose git common directory is
/// `common_dir`, derived with no subprocess.
///
/// This reproduces git's own rule (`worktree.c: get_main_worktree`): the main
/// worktree is the real path of the common dir with a trailing `/.git`
/// component stripped. When the common dir is *not* `<work>/.git` — a
/// submodule's `<super>/.git/modules/<name>`, a `--separate-git-dir` store, or
/// a bare repository — git reports the common dir itself, and so does this.
/// Verified against `git worktree list --porcelain` for all four layouts by
/// `main_worktree_derivation_matches_git_worktree_list` in this file's tests.
///
/// Taking the parent unconditionally — the rule this replaced — is right only
/// for the `<work>/.git` layout; for the other three it names the wrong
/// directory, which is what made a parked submodule's `RepoView::name` read
/// `modules`.
pub fn main_worktree_for_common_dir(common_dir: &Path) -> PathBuf {
    // A path with a file name always has a parent.
    match common_dir.parent() {
        Some(parent) if common_dir.file_name() == Some(std::ffi::OsStr::new(".git")) => {
            parent.to_path_buf()
        }
        _ => common_dir.to_path_buf(),
    }
}

/// Every configured remote with its fetch URL, from one
/// `git --git-dir <common> remote -v` — the URLs as git resolves them, so
/// `insteadOf` rewrites are already applied. Empty on any error. Routed through
/// [`git_command`], so it is counted in the invocation log and WSL-routed like
/// every other call.
pub fn remote_urls(common_dir: &RepoId) -> Vec<Remote> {
    let output = git_command(GitAnchor::GitDir(&common_dir.0), &["remote", "-v"]).output();
    match output {
        Ok(o) if o.status.success() => parse_remote_v(&String::from_utf8_lossy(&o.stdout)),
        _ => Vec::new(),
    }
}

/// Parse `git remote -v` output (`<name>\t<url> (fetch|push)` per line) into
/// one [`Remote`] per name, from its `(fetch)` line, in output order.
///
/// In a partial clone (`git clone --filter=…`, `scalar clone`) git appends the
/// remote's object filter after the marker — `origin\t<url> (fetch) [blob:none]`
/// — so the marker is found from the right and a ` [<filter>]` tail accepted.
fn parse_remote_v(raw: &str) -> Vec<Remote> {
    let mut remotes: Vec<Remote> = Vec::new();
    for line in raw.lines() {
        let Some((rest, tail)) = line.rsplit_once(" (fetch)") else {
            continue;
        };
        if !(tail.is_empty() || (tail.starts_with(" [") && tail.ends_with(']'))) {
            continue;
        }
        let Some((name, url)) = rest.split_once(char::is_whitespace) else {
            continue;
        };
        let (name, url) = (name.trim(), url.trim());
        if name.is_empty() || url.is_empty() || remotes.iter().any(|r| r.name == name) {
            continue;
        }
        remotes.push(Remote {
            name: name.to_string(),
            url: url.to_string(),
        });
    }
    remotes
}

/// Parse a remote URL into a [`RemoteIdentity`], or `None` when it names no
/// `owner/name` on a host: the scp-like form (`git@host:owner/name.git`),
/// `ssh://[user@]host[:port]/owner/name`, and
/// `https://[user@]host[:port]/owner/name`, ignoring a trailing `.git` and a
/// trailing `/`. Local paths, `file://`, and any other scheme have no
/// identity; so does a path that is not exactly two segments.
pub fn parse_remote_url(url: &str) -> Option<RemoteIdentity> {
    let url = url.trim();
    let (transport, host, path) = if let Some(rest) = url.strip_prefix("https://") {
        let (authority, path) = rest.split_once('/')?;
        (RemoteTransport::Https, url_host(authority)?, path)
    } else if let Some(rest) = url.strip_prefix("ssh://") {
        let (authority, path) = rest.split_once('/')?;
        (RemoteTransport::Ssh, url_host(authority)?, path)
    } else if url.contains("://") {
        return None;
    } else {
        // scp-like `[user@]host:path`. A `/` before the first `:` makes it a
        // local path, and a one-letter "host" is a Windows drive (`C:/repo`).
        let (authority, path) = url.split_once(':')?;
        if authority.contains('/') || authority.contains('\\') {
            return None;
        }
        let host = authority.rsplit('@').next()?;
        if host.len() == 1 {
            return None;
        }
        (RemoteTransport::Ssh, host, path)
    };
    if host.is_empty() {
        return None;
    }
    let path = path.trim_matches('/');
    let path = path
        .strip_suffix(".git")
        .unwrap_or(path)
        .trim_end_matches('/');
    // Exactly two segments. Neither can be empty here: the path is trimmed of
    // `/` at both ends, so an empty segment only arises between two slashes —
    // which makes three or more segments, rejected below.
    let mut segments = path.split('/');
    let (owner, name) = (segments.next()?, segments.next()?);
    if segments.next().is_some() {
        return None;
    }
    Some(RemoteIdentity {
        transport,
        host: host.to_ascii_lowercase(),
        path: format!("{owner}/{name}").to_ascii_lowercase(),
    })
}

/// The host of a URL authority `[user@]host[:port]`.
fn url_host(authority: &str) -> Option<&str> {
    let host_port = authority.rsplit('@').next()?;
    host_port.split(':').next()
}

/// The set of configured remote names (`git remote`). Used to classify ref
/// decorations as local vs remote branches. Empty on any error.
fn remotes(common_dir: &RepoId) -> std::collections::HashSet<String> {
    let output = git_command(GitAnchor::GitDir(&common_dir.0), &["remote"]).output();
    match output {
        Ok(o) if o.status.success() => String::from_utf8(o.stdout)
            .unwrap_or_default()
            .lines()
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .collect(),
        _ => std::collections::HashSet::new(),
    }
}

/// Parse a `%D` decoration string into structured refs. Tokens are
/// comma-space separated, e.g. `HEAD -> master, origin/master, tag: v0.1.0`.
/// Unknown markers (`grafted`, `replaced`) are skipped.
fn parse_decorations(raw: &str, remotes: &std::collections::HashSet<String>) -> Vec<CommitRef> {
    let mut refs = Vec::new();
    for token in raw.split(", ") {
        let token = token.trim();
        if token.is_empty() {
            continue;
        }
        if token == "HEAD" {
            refs.push(CommitRef {
                name: "HEAD".to_string(),
                kind: RefKind::Head,
            });
        } else if let Some(branch) = token.strip_prefix("HEAD -> ") {
            refs.push(CommitRef {
                name: "HEAD".to_string(),
                kind: RefKind::Head,
            });
            refs.push(CommitRef {
                name: branch.to_string(),
                kind: classify_branch(branch, remotes),
            });
        } else if let Some(tag) = token.strip_prefix("tag: ") {
            refs.push(CommitRef {
                name: tag.to_string(),
                kind: RefKind::Tag,
            });
        } else if token == "grafted" || token == "replaced" {
            continue;
        } else {
            refs.push(CommitRef {
                name: token.to_string(),
                kind: classify_branch(token, remotes),
            });
        }
    }
    refs
}

/// A branch ref is remote when its first path segment names a configured
/// remote (`origin/master` with an `origin` remote); otherwise local. Local
/// branches may legitimately contain slashes (`feature/foo`), so the remote
/// set — not the mere presence of a slash — is the discriminator.
fn classify_branch(name: &str, remotes: &std::collections::HashSet<String>) -> RefKind {
    if let Some((first, _)) = name.split_once('/') {
        if remotes.contains(first) {
            return RefKind::RemoteBranch;
        }
    }
    RefKind::LocalBranch
}

/// Read up to `limit` commits across all refs (`git log --all`), newest
/// first by author date. Returns an empty vec on any error (git missing,
/// not a repo, command failed) — callers degrade to "no graph".
pub fn commit_log(common_dir: &RepoId, limit: usize) -> Vec<RawCommit> {
    // Records are NUL-separated (`-z`) so a multi-line trailer value can never
    // be mistaken for a record boundary; fields within a record use the ASCII
    // unit separator (0x1f). The trailers field is itself packed: trailers are
    // joined by the record separator (0x1e) and each trailer's key/value by the
    // group separator (0x1d). All three are distinct C0 control bytes that
    // cannot occur in a hash, name, date, subject, decoration, or trailer text,
    // so splitting is unambiguous at every level and needs no escaping.
    const FMT: &str = "%H\x1f%P\x1f%an\x1f%aI\x1f%D\x1f%s\x1f%(trailers:only,unfold,key_value_separator=%x1d,separator=%x1e)";
    let limit_arg = limit.to_string();
    let pretty = format!("--pretty=format:{FMT}");
    let output = git_command(
        GitAnchor::GitDir(&common_dir.0),
        &[
            "log",
            "--all",
            "--date-order",
            "-z",
            "-n",
            &limit_arg,
            &pretty,
        ],
    )
    .output();
    let raw = match output {
        Ok(o) if o.status.success() => match String::from_utf8(o.stdout) {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        },
        _ => return Vec::new(),
    };

    let remotes = remotes(common_dir);
    let mut commits = Vec::new();
    for record in raw.split('\0') {
        // An empty record, as a log of no commits is, has no id either.
        let mut fields = record.split('\x1f');
        let id = fields.next().unwrap_or("").to_string();
        if id.is_empty() {
            continue;
        }
        let parents = fields
            .next()
            .unwrap_or("")
            .split_whitespace()
            .map(str::to_string)
            .collect();
        let author = fields.next().unwrap_or("").to_string();
        let date = fields.next().unwrap_or("").to_string();
        let decorations = fields.next().unwrap_or("");
        let subject = fields.next().unwrap_or("").to_string();
        let trailers = parse_trailers(fields.next().unwrap_or(""));
        commits.push(RawCommit {
            id,
            parents,
            author,
            date,
            subject,
            refs: parse_decorations(decorations, &remotes),
            trailers,
        });
    }
    commits
}

/// Read up to `limit` commits across all refs (`git log --all`), newest first
/// by author date, with parents and the full author identity (`%an`/`%ae`) —
/// the garden's source. Records are NUL-separated (`-z`); fields use the ASCII
/// unit separator (0x1f).
///
/// Fallible, like [`change_lifecycle_checked`], so the garden's per-repository
/// cache can tell a repository with no commits (`Ok(vec![])`, cacheable) from
/// a failed mine (`Err`, retried on the next fetch rather than pinned as a
/// dormant plot): [`LifecycleError::CommandFailed`] when the `git log` spawn
/// fails or exits non-zero. Output that is not UTF-8 (a commit in another
/// encoding) is decoded lossily, since every field read from it is shown,
/// never matched. The decorations' remote names come from a second, best
/// effort `git remote`.
pub fn commit_log_authored_checked(
    common_dir: &RepoId,
    limit: usize,
) -> Result<Vec<AuthoredCommit>, LifecycleError> {
    const FMT: &str = "%H\x1f%P\x1f%an\x1f%ae\x1f%aI\x1f%D\x1f%s";
    let limit_arg = limit.to_string();
    let pretty = format!("--pretty=format:{FMT}");
    let output = git_command(
        GitAnchor::GitDir(&common_dir.0),
        &[
            "log",
            "--all",
            "--date-order",
            "-z",
            "--no-show-signature",
            "-n",
            &limit_arg,
            &pretty,
        ],
    )
    .output()
    .map_err(|_| LifecycleError::CommandFailed)?;
    if !output.status.success() {
        return Err(LifecycleError::CommandFailed);
    }
    // Lossy rather than refused: these are display strings, and one commit in
    // another encoding must not make the repository uncacheable — re-mined,
    // and failing, on every fetch.
    let raw = String::from_utf8_lossy(&output.stdout);

    let remotes = remotes(common_dir);
    let mut commits = Vec::new();
    for record in raw.split('\0') {
        // An empty record, as a log of no commits is, has no id either.
        let mut fields = record.split('\x1f');
        let id = fields.next().unwrap_or("").to_string();
        if id.is_empty() {
            continue;
        }
        let parents = fields
            .next()
            .unwrap_or("")
            .split_whitespace()
            .map(str::to_string)
            .collect();
        let name = fields.next().map(str::to_string).filter(|s| !s.is_empty());
        let email = fields.next().map(str::to_string).filter(|s| !s.is_empty());
        let date = fields.next().unwrap_or("").to_string();
        let decorations = fields.next().unwrap_or("");
        let subject = fields.next().unwrap_or("").to_string();
        commits.push(AuthoredCommit {
            id,
            parents,
            author: crate::identity::Author { name, email },
            date,
            subject,
            refs: parse_decorations(decorations, &remotes),
        });
    }
    Ok(commits)
}

/// Parse the packed trailers field produced by
/// `%(trailers:…,key_value_separator=%x1d,separator=%x1e)`: trailers are split
/// on the record separator (0x1e) and each trailer's key/value on the group
/// separator (0x1d). Order is preserved and repeated keys are kept. A malformed
/// entry lacking the key/value separator is skipped; key and value are trimmed.
fn parse_trailers(raw: &str) -> Vec<Trailer> {
    raw.split('\x1e')
        .filter(|t| !t.is_empty())
        .filter_map(|t| {
            t.split_once('\x1d').map(|(key, value)| Trailer {
                key: key.trim().to_string(),
                value: value.trim().to_string(),
            })
        })
        .collect()
}

/// True when `s` is a plausible git object id: a hexadecimal string of 4 to
/// 64 characters (`^[0-9a-fA-F]{4,64}$`). Frontends only ever send full
/// commit hashes read from the graph, so this rejects nothing legitimate; it
/// gives an early, clear rejection of option-shaped or symbolic refs
/// (`--output=x`, `HEAD`, `:/msg`) at the boundary. It is defense-in-depth on
/// top of the load-bearing `--end-of-options` terminator applied at the git
/// sink, which protects every caller regardless of this check.
pub fn is_object_id(s: &str) -> bool {
    (4..=64).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_hexdigit())
}

// ---------------------------------------------------------- a commit's diff
//
// Opening a commit costs a fixed number of `git` processes, whatever the
// number of files it changed (`commit-graph`: *Commit Detail View*): the
// parents, the file list, and one patch read as a stream, which stops once
// the budgets need nothing more from it. A withheld file loads alone, later,
// against the same base.

/// Read a commit's parents, the first step of every diff read of it: one
/// `git rev-list --parents` invocation, which also resolves an abbreviated
/// id. The reads that follow take their revisions from the result, never from
/// a caller (see [`CommitBase`]).
pub fn commit_base(common_dir: &RepoId, sha: &str) -> Result<CommitBase, CommitReadError> {
    let output = git_command(
        GitAnchor::GitDir(&common_dir.0),
        &["rev-list", "--parents", "-n", "1", "--end-of-options", sha],
    )
    .output()
    .map_err(|_| CommitReadError::CommandFailed)?;
    if !output.status.success() {
        return Err(CommitReadError::CommandFailed);
    }
    parse_commit_base(&output.stdout).ok_or(CommitReadError::CommandFailed)
}

/// `rev-list --parents` output, `<commit> [<parent>...]`, as the revisions its
/// diff reads pass. `None` unless it names a commit and every id in it is a
/// hex object id: a tree's id, for one, exits successfully with no output.
fn parse_commit_base(stdout: &[u8]) -> Option<CommitBase> {
    let ids: Vec<&str> = std::str::from_utf8(stdout)
        .ok()?
        .split_whitespace()
        .collect();
    let (commit, parents) = ids.split_first()?;
    if !ids.iter().all(|id| is_object_id(id)) {
        return None;
    }
    // A merge is diffed against its first parent alone, as a two-tree diff.
    let revisions = parents
        .first()
        .into_iter()
        .chain([commit])
        .map(|id| id.to_string())
        .collect();
    Some(CommitBase { revisions })
}

impl CommitBase {
    /// A `git diff-tree` invocation of this base in output `format`. It is
    /// plumbing, which honours git's core diff settings (`diff.renameLimit`)
    /// but none of its display settings (`diff.context`, `diff.algorithm`), so
    /// hunks keep three lines of context. It detects renames at git's default
    /// similarity, diffs a root commit against the empty tree, and passes every
    /// revision after `--end-of-options`.
    fn diff_tree<'a>(&'a self, format: &[&'a str]) -> Vec<&'a str> {
        let mut args = vec!["diff-tree", "-r", "-M", "--root", "--no-commit-id"];
        args.extend_from_slice(format);
        args.push("--end-of-options");
        args.extend(self.revisions.iter().map(String::as_str));
        args
    }
}

/// A commit's changed files, from one `git diff-tree -z --raw --numstat`
/// invocation against `base`: each file's status, paths, modes and counts, in
/// git's order. Every file with a patch is `Withheld` until [`commit_patch`]
/// reads its hunks, and a binary file, which numstat counts as `-`, is
/// `Binary` with no counts.
pub fn commit_file_list(
    common_dir: &RepoId,
    base: &CommitBase,
) -> Result<Vec<DiffFile>, CommitReadError> {
    let output = git_command(
        GitAnchor::GitDir(&common_dir.0),
        &base.diff_tree(&["-z", "--raw", "--numstat"]),
    )
    .output()
    .map_err(|_| CommitReadError::CommandFailed)?;
    if !output.status.success() {
        return Err(CommitReadError::CommandFailed);
    }
    parse_file_list(&output.stdout).ok_or(CommitReadError::CommandFailed)
}

/// Parses `git diff-tree -z --raw --numstat` output.
///
/// Every raw record comes first, `:<old mode> <new mode> <old id> <new id>
/// <status>` and then one path, or two for a rename or a copy. The numstat
/// records follow in the same order, `<added>\t<deleted>\t<path>`, or an empty
/// path and then the old and new paths, and pair with the raw records by
/// position. `-z` never C-quotes, so each path is a field of its own, decoded
/// on its own and verbatim with `from_utf8_lossy`: a path that is not valid
/// UTF-8 shows replacement characters and affects no other path. `None` when
/// the output is malformed.
fn parse_file_list(output: &[u8]) -> Option<Vec<DiffFile>> {
    let mut fields = output.split(|&byte| byte == b'\0').peekable();
    let mut files = Vec::new();
    while let Some(record) = fields.next_if(|field| field.starts_with(b":")) {
        files.push(parse_raw_record(record, &mut fields)?);
    }
    let count = |field: &[u8]| std::str::from_utf8(field).ok().and_then(parse_stat);
    for file in &mut files {
        let mut numstat = fields.next()?.splitn(3, |&byte| byte == b'\t');
        let (added, deleted, path) = (numstat.next()?, numstat.next()?, numstat.next()?);
        if path.is_empty() {
            // A rename's two paths, in fields of their own.
            fields.next()?;
            fields.next()?;
        }
        match (count(added), count(deleted)) {
            (Some(added), Some(deleted)) => {
                file.additions = Some(added);
                file.deletions = Some(deleted);
            }
            _ => file.content = DiffContent::Binary,
        }
    }
    Some(files)
}

/// One raw record, `:<old mode> <new mode> <old id> <new id> <status>`, and
/// the path fields that follow it. The file has no counts yet.
fn parse_raw_record<'a>(
    record: &[u8],
    fields: &mut impl Iterator<Item = &'a [u8]>,
) -> Option<DiffFile> {
    let record = std::str::from_utf8(record.strip_prefix(b":")?).ok()?;
    let [old_mode, new_mode, old_id, new_id, status] = record.split(' ').collect::<Vec<_>>()[..]
    else {
        return None;
    };
    let (&letter, score) = status.as_bytes().split_first()?;
    let similarity = std::str::from_utf8(score).ok().and_then(|s| s.parse().ok());
    let status = match letter {
        b'A' => FileStatus::Added,
        b'D' => FileStatus::Deleted,
        // Equal object ids: the mode alone changed.
        b'M' if old_id == new_id => FileStatus::ModeChanged,
        b'M' => FileStatus::Modified,
        b'T' => FileStatus::TypeChanged,
        b'R' => FileStatus::Renamed { similarity },
        b'C' => FileStatus::Copied { similarity },
        _ => return None,
    };
    let path = |field: &[u8]| String::from_utf8_lossy(field).into_owned();
    let old_path = path(fields.next()?);
    let new_path = match status {
        FileStatus::Renamed { .. } | FileStatus::Copied { .. } => path(fields.next()?),
        _ => old_path.clone(),
    };
    // An absent side's mode is all zeros.
    let mode = |mode: &str| (mode != "000000").then(|| mode.to_string());
    Some(DiffFile {
        old_path: (status != FileStatus::Added).then_some(old_path),
        new_path: (status != FileStatus::Deleted).then_some(new_path),
        old_mode: mode(old_mode),
        new_mode: mode(new_mode),
        status,
        additions: None,
        deletions: None,
        content: DiffContent::Withheld,
    })
}

/// `git`'s numstat reports `-` for binary files; map that to `None`.
fn parse_stat(value: &str) -> Option<u32> {
    if value == "-" {
        None
    } else {
        value.parse().ok()
    }
}

/// The hunks of a commit's eager files, from one `git diff-tree --patch`
/// invocation against `base`, read as a stream (`diff-view`: *Line and Byte
/// Budgets With On-Request Loading*). `files` is [`commit_file_list`]'s list
/// and `eager` the line rule's decision for it, one entry per file.
///
/// Returns each file's content in the list's order: an eager file the byte
/// limits keep has its hunks, and every other file keeps the content the list
/// gave it, `Withheld` or `Binary`. The read stops as soon as nothing more is
/// needed from it, and a `git` process it stops counts as a successful read.
/// With no eager file it spawns nothing.
pub fn commit_patch(
    common_dir: &RepoId,
    base: &CommitBase,
    files: &[DiffFile],
    eager: &[bool],
) -> Result<Vec<DiffContent>, CommitReadError> {
    if !eager.contains(&true) {
        return Ok(files.iter().map(|file| file.content.clone()).collect());
    }
    read_stream(common_dir, &base.diff_tree(&["--patch"]), |reader| {
        consume_patch(reader, files, eager)
    })
    .map(|read| read.value)
}

/// What a streamed read's consumer read, and whether it stopped before the
/// end of the output.
struct Consumed<T> {
    value: T,
    stopped: bool,
}

/// [`commit_patch`]'s consumer, generic over its reader so it is testable
/// without git.
///
/// It walks git's patch output section by section and pairs each section with
/// its file in order. A type change takes two sections, the deletion and the
/// creation git writes for the list's one `T` record. An eager file's sections
/// are kept and parsed with [`parse_diff`], whose content it keeps and whose
/// names it leaves to the list; every other file's sections are discarded as
/// they pass.
///
/// A file's text is complete at the next `diff --git` line or at the end of
/// the stream, and the byte limits decide it then. The read stops there once
/// no eager file remains or the eager text has reached its limit. It gives up
/// once it has read [`STREAMED_READ_BYTES_LIMIT`] in all, and every file it
/// has not read to its end stays withheld.
fn consume_patch(
    mut reader: impl BufRead,
    files: &[DiffFile],
    eager: &[bool],
) -> Consumed<Vec<DiffContent>> {
    let mut contents: Vec<DiffContent> = files.iter().map(|file| file.content.clone()).collect();
    // Past the last eager file there is nothing left to read.
    let end = eager
        .iter()
        .take(files.len())
        .rposition(|&eager| eager)
        .map_or(0, |last| last + 1);
    let mut budget = ByteBudget::default();
    let mut read = 0;
    let mut reading: Option<Reading> = None;
    let mut line = Vec::new();
    loop {
        line.clear();
        let left = (STREAMED_READ_BYTES_LIMIT - read) as u64;
        match reader.by_ref().take(left).read_until(b'\n', &mut line) {
            Ok(0) | Err(_) => break,
            Ok(n) => read += n,
        }
        if line.starts_with(b"diff --git ") {
            match reading.as_mut() {
                // A type change's creation section.
                Some(file) if file.sections_left > 0 => file.sections_left -= 1,
                _ => {
                    let next = reading.as_ref().map_or(0, |file| file.index + 1);
                    if let Some(file) = reading.take() {
                        file.finish(&mut budget, &mut contents);
                    }
                    if next >= end || budget.is_spent() {
                        return Consumed {
                            value: contents,
                            stopped: true,
                        };
                    }
                    reading = Some(Reading::start(next, &files[next], eager[next]));
                }
            }
        }
        if let Some(text) = reading.as_mut().and_then(|file| file.text.as_mut()) {
            text.extend_from_slice(&line);
        }
        if read >= STREAMED_READ_BYTES_LIMIT {
            return Consumed {
                value: contents,
                stopped: true,
            };
        }
    }
    if let Some(file) = reading {
        file.finish(&mut budget, &mut contents);
    }
    Consumed {
        value: contents,
        stopped: false,
    }
}

/// A file whose sections [`consume_patch`] is reading.
struct Reading {
    index: usize,
    /// Sections of it still to come: one after the first for a type change.
    sections_left: usize,
    /// Its text so far, kept only for an eager file.
    text: Option<Vec<u8>>,
}

impl Reading {
    fn start(index: usize, file: &DiffFile, eager: bool) -> Self {
        Self {
            index,
            sections_left: usize::from(file.status == FileStatus::TypeChanged),
            text: eager.then(Vec::new),
        }
    }

    /// Keeps the hunks of a file read to its end, when it is eager and the
    /// byte limits admit its text.
    fn finish(self, budget: &mut ByteBudget, contents: &mut [DiffContent]) {
        let Some(text) = self.text else {
            return;
        };
        if budget.admit(text.len()) {
            if let Some(file) = parse_diff(&text).into_iter().next() {
                contents[self.index] = file.content;
            }
        }
    }
}

/// One file of a commit, read on request against `base`, the same base as
/// the rest of its diff: one `git diff-tree --patch` invocation limited to
/// the file. `path` is its key path, the new one for a renamed file, which
/// also passes `old_path` so the pair still reads as a rename. Both are
/// literal pathspecs after `--`, so `pages/[id].tsx` reads only itself and no
/// path can act as an option.
///
/// The text is parsed with [`parse_diff`], so a type change folds into one
/// file and the file is named as provider text is. Past
/// [`REQUESTED_FILE_BYTES_LIMIT`] the read stops and the file is `TooLarge`.
/// [`CommitReadError::NoSuchFile`] when the pathspecs match no file at `path`.
pub fn commit_file_diff(
    common_dir: &RepoId,
    base: &CommitBase,
    path: &str,
    old_path: Option<&str>,
) -> Result<DiffFile, CommitReadError> {
    let pathspecs: Vec<String> = old_path
        .into_iter()
        .chain([path])
        .map(|path| format!(":(literal){path}"))
        .collect();
    let mut args = base.diff_tree(&["--patch"]);
    args.push("--");
    args.extend(pathspecs.iter().map(String::as_str));
    let read = read_stream(common_dir, &args, consume_capped)?;
    requested_file(&read.value, read.stopped, path)
}

/// [`commit_file_diff`]'s consumer: the patch text, read to one byte past the
/// ceiling at most, which is enough to know the ceiling was passed.
fn consume_capped(reader: impl Read) -> Consumed<Vec<u8>> {
    let mut text = Vec::new();
    let _ = reader
        .take(REQUESTED_FILE_BYTES_LIMIT as u64 + 1)
        .read_to_end(&mut text);
    let stopped = text.len() > REQUESTED_FILE_BYTES_LIMIT;
    Consumed {
        value: text,
        stopped,
    }
}

/// The file a one-file read asked for: the one whose key path, its new path or
/// else its old one, is `path`, since a literal pathspec also matches the
/// files of a directory by that name. When its text passed the ceiling it is
/// `TooLarge`, with no hunks and no counts.
fn requested_file(text: &[u8], too_large: bool, path: &str) -> Result<DiffFile, CommitReadError> {
    let file = parse_diff(text)
        .into_iter()
        .find(|file| file.new_path.as_deref().or(file.old_path.as_deref()) == Some(path))
        .ok_or(CommitReadError::NoSuchFile)?;
    Ok(if too_large {
        DiffFile {
            additions: None,
            deletions: None,
            content: DiffContent::TooLarge,
            ..file
        }
    } else {
        file
    })
}

/// One version of a file a commit changed, as [`commit_file_blobs`] reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlobSide {
    /// The old side of an added file, or the new side of a deleted one.
    Absent,
    /// Past [`REQUESTED_FILE_BYTES_LIMIT`]: its size was read and none of its
    /// bytes.
    TooLarge {
        size: u64,
    },
    Bytes(Vec<u8>),
}

/// The two versions of one file a commit changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileBlobs {
    pub old: BlobSide,
    pub new: BlobSide,
}

/// The two versions of one file a commit changed, an image file's read
/// (`commit-graph`: *Commit Detail View*), against the same base as the rest
/// of its diff: the first parent for a merge, and for a root commit the empty
/// tree, which leaves the old side absent. `path` is the file's key path, and
/// a renamed file passes `old_path` too, so the pair still reads as a rename.
///
/// It runs at most four `git` processes, whatever the file's size:
/// [`commit_base`] for the parents, one `diff-tree -z --raw` limited to the
/// file's literal pathspecs for its two object ids, one `cat-file
/// --batch-check` for their sizes, and one `cat-file --batch` for the bytes of
/// the sides within the ceiling, which is not run when no side needs reading.
/// Sizes are read before any bytes, so a side past the ceiling costs its size
/// alone. The only values written to `cat-file` are the object ids `git`
/// itself reported, on standard input, never a path.
pub fn commit_file_blobs(
    common_dir: &RepoId,
    sha: &str,
    path: &str,
    old_path: Option<&str>,
) -> Result<FileBlobs, CommitReadError> {
    let [old_id, new_id] = commit_blob_ids(common_dir, sha, path, old_path)?;
    let mut sides = read_blob_sides(common_dir, [old_id, new_id])?.into_iter();
    let mut side = || sides.next().unwrap_or(BlobSide::Absent);
    let old = side();
    let new = side();
    Ok(FileBlobs { old, new })
}

/// One changed file's new version in a commit as text, for context expansion
/// in commit detail (`commit-graph`: *Commit File Text Reads*): its lines as
/// [`text_lines`] splits them, or `None` when it is refused — the file was
/// deleted, or its new version passes [`REQUESTED_FILE_BYTES_LIMIT`], holds a
/// NUL byte or is not valid UTF-8. `path` and `old_path` are as
/// [`commit_file_blobs`] takes them.
///
/// It reads on [`commit_file_blobs`]' recipe, the new side alone, in at most
/// four `git` processes whatever the file's size: [`commit_base`], one
/// `diff-tree -z --raw` limited to the file's literal pathspecs, one
/// `cat-file --batch-check` for the new version's size, and one `cat-file
/// --batch` for its bytes. Neither `cat-file` runs for a deleted file, and
/// the second not for a version past the ceiling.
pub fn commit_file_text(
    common_dir: &RepoId,
    sha: &str,
    path: &str,
    old_path: Option<&str>,
) -> Result<Option<Vec<String>>, CommitReadError> {
    let [_, new_id] = commit_blob_ids(common_dir, sha, path, old_path)?;
    // A deleted file has no new version, so nothing more is read.
    if new_id.is_none() {
        return Ok(None);
    }
    let sides = read_blob_sides(common_dir, [new_id])?;
    Ok(match sides.as_slice() {
        [BlobSide::Bytes(bytes)] => text_lines(bytes),
        _ => None,
    })
}

/// The old and new object ids of the file a commit changed at `path`, the
/// first two steps of [`commit_file_blobs`]' recipe: [`commit_base`] for the
/// parents, then one `diff-tree -z --raw --no-abbrev` limited to the file's
/// literal pathspecs.
fn commit_blob_ids(
    common_dir: &RepoId,
    sha: &str,
    path: &str,
    old_path: Option<&str>,
) -> Result<[Option<String>; 2], CommitReadError> {
    if !is_object_id(sha) {
        return Err(CommitReadError::InvalidReference);
    }
    // As a literal pathspec, an empty path would match every file.
    if path.is_empty() || old_path == Some("") {
        return Err(CommitReadError::NoSuchFile);
    }
    let base = commit_base(common_dir, sha)?;
    let pathspecs: Vec<String> = old_path
        .into_iter()
        .chain([path])
        .map(|path| format!(":(literal){path}"))
        .collect();
    let mut args = base.diff_tree(&["-z", "--raw", "--no-abbrev"]);
    args.push("--");
    args.extend(pathspecs.iter().map(String::as_str));
    let output = git_command(GitAnchor::GitDir(&common_dir.0), &args)
        .output()
        .map_err(|_| CommitReadError::CommandFailed)?;
    if !output.status.success() {
        return Err(CommitReadError::CommandFailed);
    }
    parse_blob_ids(&output.stdout, path)
}

/// The versions named by `ids`, in order, the last two steps of
/// [`commit_file_blobs`]' recipe: one `cat-file --batch-check` for the sizes
/// of the sides present, then one `cat-file --batch` for the bytes of those
/// within the ceiling, not run when none is. A side with no id is absent.
fn read_blob_sides<const N: usize>(
    common_dir: &RepoId,
    ids: [Option<String>; N],
) -> Result<Vec<BlobSide>, CommitReadError> {
    let present: Vec<&str> = ids.iter().flatten().map(String::as_str).collect();
    let checked = cat_file(common_dir, "--batch-check", &present)?;
    let sizes = parse_blob_sizes(&checked, &present).ok_or(CommitReadError::CommandFailed)?;
    let within: Vec<&str> = present
        .iter()
        .zip(&sizes)
        .filter(|(_, size)| **size <= REQUESTED_FILE_BYTES_LIMIT as u64)
        .map(|(id, _)| *id)
        .collect();
    let contents = if within.is_empty() {
        Vec::new()
    } else {
        let read = cat_file(common_dir, "--batch", &within)?;
        parse_blob_contents(&read, &within).ok_or(CommitReadError::CommandFailed)?
    };
    // Both lists follow the present sides in order, and the contents only
    // those within the ceiling.
    let mut sizes = sizes.into_iter();
    let mut contents = contents.into_iter();
    let side = |id: &Option<String>| {
        if id.is_none() {
            return BlobSide::Absent;
        }
        match sizes.next() {
            Some(size) if size > REQUESTED_FILE_BYTES_LIMIT as u64 => BlobSide::TooLarge { size },
            _ => BlobSide::Bytes(contents.next().unwrap_or_default()),
        }
    };
    Ok(ids.iter().map(side).collect())
}

/// The old and new object ids of the file whose key path, its new path or
/// else its old one, is `path`, from `git diff-tree -z --raw --no-abbrev`
/// output: `None` for an absent side, which git writes as all zeros. A
/// literal pathspec also matches the files of a directory by that name, so
/// only that record counts.
fn parse_blob_ids(output: &[u8], path: &str) -> Result<[Option<String>; 2], CommitReadError> {
    let malformed = CommitReadError::CommandFailed;
    let mut fields = output.split(|&byte| byte == b'\0');
    while let Some(record) = fields.next().filter(|field| !field.is_empty()) {
        let record = record
            .strip_prefix(b":")
            .and_then(|record| std::str::from_utf8(record).ok())
            .ok_or(malformed)?;
        let [_, _, old_id, new_id, status] = record.split(' ').collect::<Vec<_>>()[..] else {
            return Err(malformed);
        };
        let mut key = fields.next().ok_or(malformed)?;
        // A rename's or a copy's new path follows its old one.
        if status.starts_with(['R', 'C']) {
            key = fields.next().ok_or(malformed)?;
        }
        if key == path.as_bytes() {
            let side = |id: &str| match id {
                _ if !is_object_id(id) => Err(malformed),
                _ if id.bytes().all(|byte| byte == b'0') => Ok(None),
                _ => Ok(Some(id.to_string())),
            };
            return Ok([side(old_id)?, side(new_id)?]);
        }
    }
    Err(CommitReadError::NoSuchFile)
}

/// Runs `git cat-file <mode>` with `ids` written to its standard input, one
/// per line, and returns what it wrote.
///
/// The ids are written from a thread of their own while this one collects the
/// output. With hundreds of ids (the task-history backfill) git fills its
/// stdout pipe long before it has read all of stdin, so writing every id
/// before reading any output would leave both processes waiting on each other.
fn cat_file(common_dir: &RepoId, mode: &str, ids: &[&str]) -> Result<Vec<u8>, CommitReadError> {
    let mut child = git_command(GitAnchor::GitDir(&common_dir.0), &["cat-file", mode])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| CommitReadError::CommandFailed)?;
    let input: String = ids.iter().map(|id| format!("{id}\n")).collect();
    let stdin = child.stdin.take();
    // Dropping `stdin` when the write ends closes the pipe, which is what
    // tells `cat-file` there are no more ids.
    let writer = std::thread::spawn(move || {
        stdin
            .ok_or(CommitReadError::CommandFailed)
            .and_then(|mut stdin| {
                stdin
                    .write_all(input.as_bytes())
                    .map_err(|_| CommitReadError::CommandFailed)
            })
    });
    let output = child.wait_with_output();
    let written = writer.join().unwrap_or(Err(CommitReadError::CommandFailed));
    let output = output.map_err(|_| CommitReadError::CommandFailed)?;
    written?;
    if !output.status.success() {
        return Err(CommitReadError::CommandFailed);
    }
    Ok(output.stdout)
}

/// One `cat-file` header, `<id> blob <size>`, for the object `id`: its size.
/// `None` for any other object, as a submodule's commit is, or one missing.
fn blob_header_size(header: &[u8], id: &str) -> Option<u64> {
    let header = std::str::from_utf8(header).ok()?;
    match header.split(' ').collect::<Vec<_>>()[..] {
        [named, "blob", size] if named == id => size.parse().ok(),
        _ => None,
    }
}

/// `cat-file --batch-check` output: each of `ids`' sizes, in order.
fn parse_blob_sizes(output: &[u8], ids: &[&str]) -> Option<Vec<u64>> {
    let mut headers = output.split(|&byte| byte == b'\n');
    ids.iter()
        .map(|id| blob_header_size(headers.next()?, id))
        .collect()
}

/// `cat-file --batch` output: each of `ids`' bytes, in order. Each object is
/// its header line, its bytes, and a newline of its own.
fn parse_blob_contents(mut output: &[u8], ids: &[&str]) -> Option<Vec<Vec<u8>>> {
    ids.iter()
        .map(|id| {
            let end = output.iter().position(|&byte| byte == b'\n')?;
            let size = usize::try_from(blob_header_size(&output[..end], id)?).ok()?;
            let rest = &output[end + 1..];
            let (bytes, after) = (rest.get(..size)?, rest.get(size..)?);
            output = after.strip_prefix(b"\n")?;
            Some(bytes.to_vec())
        })
        .collect()
}

/// Runs a diff read whose output is consumed as it streams: `git` through
/// [`git_command`], with stdout piped and stdin and stderr null, since an
/// unread stderr pipe could stall it. `consume` owns the pipe and closes it
/// when it returns.
///
/// A child it stopped early is then killed and reaped, and counts as a
/// successful read, not as the failed exit the `.output()` pattern would
/// report. A child read to its end is only reaped, since killing one that is
/// already exiting would race its exit status, and succeeds when git does.
fn read_stream<T>(
    common_dir: &RepoId,
    args: &[&str],
    consume: impl FnOnce(BufReader<ChildStdout>) -> Consumed<T>,
) -> Result<Consumed<T>, CommitReadError> {
    let mut child = git_command(GitAnchor::GitDir(&common_dir.0), args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| CommitReadError::CommandFailed)?;
    let stdout = child.stdout.take().ok_or(CommitReadError::CommandFailed)?;
    let read = consume(BufReader::new(stdout));
    if read.stopped {
        let _ = child.kill();
    }
    let exited = child.wait().is_ok_and(|status| status.success());
    if read.stopped || exited {
        Ok(read)
    } else {
        Err(CommitReadError::CommandFailed)
    }
}

/// One change's lifecycle dates, recovered from git history: the author date
/// of the earliest commit that ADDED a file under `openspec/changes/<id>/`
/// (its creation) and under `openspec/changes/archive/<YYYY-MM-DD>-<id>/`
/// (its archival). `change_name` is the **bare logical id** in both cases, so
/// one logical change is one row carrying both dates. Dates are Unix epoch
/// seconds (`%at`); either is `None` when the corresponding add-event is not
/// recoverable from history (created but never committed, or moved into the
/// archive in a way history doesn't record as an add under the archive path).
/// `created_by` / `archived_by` are the authors of those earliest commits
/// (`%an`/`%ae`), carried through so backfilled achievements are attributed to
/// whoever performed the work; `None` when the date is `None`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChangeLifecycle {
    pub change_name: String,
    pub created_at: Option<i64>,
    pub archived_at: Option<i64>,
    pub created_by: Option<crate::identity::Author>,
    pub archived_by: Option<crate::identity::Author>,
    /// Each archive DIRECTORY of this logical change, with the instant that
    /// directory was added, newest last.
    ///
    /// `archived_at` above is the logical change's *first* archival, which is
    /// what a time-to-archive figure wants. But one logical id can own several
    /// dated directories — two worktrees archiving it on different days — and a
    /// consumer naming a specific directory (the today's-ships feed, which
    /// reports "archived 2h ago" against the copy it found on disk) needs that
    /// directory's own instant. Folding them together stamps a ship with a
    /// different day's archival.
    pub archived_at_by_dir: std::collections::BTreeMap<String, i64>,
}

/// Why [`change_lifecycle_checked`] failed to mine a repository's lifecycle
/// data. Exists so a cache in front of the miner (`crate::lifecycle_cache::LifecycleCache`)
/// can tell "git ran and legitimately found nothing" (`Ok(vec![])` — a stable,
/// cacheable answer) apart from "git failed" (`Err` — must be retried, never
/// pinned in the cache as though it were an empty lifecycle). The public
/// [`change_lifecycle`] collapses every variant to an empty `Vec`, so no
/// existing caller of it is affected by this type's existence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum LifecycleError {
    /// The `git log` spawn failed, `git` is unavailable, or it exited
    /// non-zero.
    #[error("git log failed or `git` is unavailable")]
    CommandFailed,
    /// `git log` exited successfully but its output was not valid UTF-8.
    #[error("git log produced non-UTF-8 output")]
    InvalidUtf8,
}

/// Recover every change's creation/archival dates in a SINGLE pass over
/// `openspec/changes/`. One `git log --diff-filter=A --name-status` (with
/// rename detection off, so an archive move surfaces as an Add under the
/// archive path rather than a rename) yields every add-event; the added paths
/// are folded into per-change earliest timestamps. O(repos), not O(changes).
///
/// The fallible sibling of [`change_lifecycle`] — returns [`LifecycleError`]
/// instead of silently degrading to an empty `Vec`, so a cache in front of it
/// can distinguish a real empty answer from a failed derivation and retry
/// only the latter. See [`LifecycleError`].
pub fn change_lifecycle_checked(
    common_dir: &RepoId,
) -> Result<Vec<ChangeLifecycle>, LifecycleError> {
    // Record separator prefixes each commit header line so the `%at` is
    // unambiguous against the following `A\t<path>` name-status rows. The
    // header also carries the commit author (`%an`/`%ae`), unit-separated, so
    // each add-event can be attributed.
    const RS: char = LIFECYCLE_RS;
    const US: char = LIFECYCLE_US;
    let pretty = format!("--pretty=format:{RS}%at{US}%an{US}%ae");
    let output = git_command(
        GitAnchor::GitDir(&common_dir.0),
        &[
            "log",
            "--all",
            "--reverse",
            "--no-renames",
            "--diff-filter=A",
            "--name-status",
            &pretty,
            "--",
            "openspec/changes",
        ],
    )
    .output();
    let raw = match output {
        Ok(o) if o.status.success() => {
            String::from_utf8(o.stdout).map_err(|_| LifecycleError::InvalidUtf8)?
        }
        _ => return Err(LifecycleError::CommandFailed),
    };
    Ok(parse_lifecycle(&raw))
}

/// The record separator ahead of each commit header in the lifecycle walk.
const LIFECYCLE_RS: char = '\u{1e}';
/// The unit separator between a lifecycle header's fields.
const LIFECYCLE_US: char = '\u{1f}';

/// The lifecycle walk's output as one row per change: each header line
/// (`RS<at>US<name>US<email>`) dates and attributes the `A\t<path>` rows after
/// it. A header whose timestamp does not parse drops its commit's rows, and a
/// row ahead of any header is ignored.
fn parse_lifecycle(raw: &str) -> Vec<ChangeLifecycle> {
    const RS: char = LIFECYCLE_RS;
    const US: char = LIFECYCLE_US;
    use std::collections::{BTreeSet, HashMap};
    let mut created: HashMap<String, (i64, crate::identity::Author)> = HashMap::new();
    let mut archived: HashMap<String, (i64, crate::identity::Author)> = HashMap::new();
    // Archival instant per archive DIRECTORY name, so a logical id owning two
    // dated directories does not fold them into one instant.
    let mut by_dir: HashMap<String, i64> = HashMap::new();
    let mut current: Option<(i64, crate::identity::Author)> = None;
    for line in raw.lines() {
        if let Some(rest) = line.strip_prefix(RS) {
            // Header: `<at>US<name>US<email>`.
            let mut fields = rest.split(US);
            current = match fields.next().and_then(|s| s.trim().parse::<i64>().ok()) {
                Some(at) => {
                    let name = fields.next().map(str::to_string).filter(|s| !s.is_empty());
                    let email = fields.next().map(str::to_string).filter(|s| !s.is_empty());
                    Some((at, crate::identity::Author { name, email }))
                }
                None => None,
            };
            continue;
        }
        let Some((at, author)) = current.as_ref() else {
            continue;
        };
        // name-status row: "A\t<path>".
        let Some((_status, path)) = line.split_once('\t') else {
            continue;
        };
        // `--reverse` walks oldest→newest, so the first time a path is seen is
        // its earliest add; `or_insert` keeps that earliest timestamp + author.
        if let Some((name, dir)) = archive_change_name(path) {
            // Per DIRECTORY, so two dated directories of one logical id keep
            // their own instants; the per-id entry below still keeps the
            // earliest, which is the logical change's archival.
            by_dir.entry(dir).or_insert(*at);
            archived
                .entry(name)
                .or_insert_with(|| (*at, author.clone()));
        } else if let Some(name) = active_change_name(path) {
            created.entry(name).or_insert_with(|| (*at, author.clone()));
        }
    }

    let mut names: BTreeSet<String> = BTreeSet::new();
    names.extend(created.keys().cloned());
    names.extend(archived.keys().cloned());
    names
        .into_iter()
        .map(|name| {
            // Every archive directory whose bare id is this change's — usually
            // exactly one, more when two worktrees archived it on different
            // days.
            let archived_at_by_dir: std::collections::BTreeMap<String, i64> = by_dir
                .iter()
                .filter(|(dir, _)| crate::parser::archive_dir_logical_id(dir) == name)
                .map(|(dir, at)| (dir.clone(), *at))
                .collect();
            ChangeLifecycle {
                created_at: created.get(&name).map(|(at, _)| *at),
                archived_at: archived.get(&name).map(|(at, _)| *at),
                created_by: created.get(&name).map(|(_, a)| a.clone()),
                archived_by: archived.get(&name).map(|(_, a)| a.clone()),
                archived_at_by_dir,
                change_name: name,
            }
        })
        .collect()
}

/// Empty-on-error wrapper over [`change_lifecycle_checked`] — the stable
/// public signature every existing caller (and the *Graceful Degradation
/// Without Git* contract) depends on. Prefer [`change_lifecycle_checked`] for
/// any new caller that can act on failure differently from "no changes" (e.g.
/// a cache that must not pin a transient failure in as though it were a real
/// empty result).
pub fn change_lifecycle(common_dir: &RepoId) -> Vec<ChangeLifecycle> {
    change_lifecycle_checked(common_dir).unwrap_or_default()
}

/// `openspec/changes/archive/<YYYY-MM-DD>-<id>/…` → `Some("<id>")`.
///
/// The date prefix is stripped so an archived change is named by the same
/// **bare logical id** [`active_change_name`] yields — otherwise `openspec
/// archive`'s move splits one change into two [`ChangeLifecycle`] rows (`foo`
/// with only a creation date, `2026-06-04-foo` with only an archival date),
/// no row ever carries both, and [`crate::dashboard::lifecycle_metrics`]'s
/// time-to-archive can never be computed for the dated form — which is the
/// only form the tooling writes. A legacy un-dated directory passes through
/// unchanged, which is why the defect was invisible to a test fixture that
/// wrote one.
/// `openspec/changes/archive/<dir>/…` → `Some((<bare logical id>, <dir>))`.
///
/// Both halves are returned because they answer different questions: the bare
/// id pairs an archival with the `created_at` of the same logical change, while
/// the directory name is what a consumer naming one archived copy on disk keys
/// on. Returning only the bare id collapses two dated directories of one id.
fn archive_change_name(path: &str) -> Option<(String, String)> {
    let rest = path.strip_prefix("openspec/changes/archive/")?;
    let name = rest.split('/').next().unwrap_or("");
    (!name.is_empty()).then(|| {
        (
            crate::parser::archive_dir_logical_id(name).to_string(),
            name.to_string(),
        )
    })
}

/// `openspec/changes/<id>/…`, excluding the archive subtree → `Some("<id>")`.
fn active_change_name(path: &str) -> Option<String> {
    let rest = path.strip_prefix("openspec/changes/")?;
    if rest.starts_with("archive/") {
        return None;
    }
    let name = rest.split('/').next().unwrap_or("");
    (!name.is_empty()).then(|| name.to_string())
}

/// One `(author-date, author)` pair per commit across all refs more recent than
/// `since`. The ISO-8601 date (`%aI`) drives the scoped heatmap/streak commit
/// days; the [`Author`](crate::identity::Author) (`%an`/`%ae`) is what scopes
/// them to the developer. Bounded by `--since`. Empty vec on any error. Fields
/// are unit-separated so author names containing spaces parse unambiguously.
pub fn commit_activity_with_authors(
    common_dir: &RepoId,
    since: &str,
) -> Vec<(String, crate::identity::Author)> {
    let output = git_command(
        GitAnchor::GitDir(&common_dir.0),
        &[
            "log",
            "--all",
            "--since",
            since,
            "--pretty=format:%aI\u{1f}%an\u{1f}%ae",
        ],
    )
    .output();
    match output {
        Ok(o) if o.status.success() => String::from_utf8(o.stdout)
            .unwrap_or_default()
            .lines()
            .filter_map(parse_commit_activity_line)
            .collect(),
        _ => Vec::new(),
    }
}

/// One line of the commit-activity walk, `<date>US<name>US<email>`: `None`
/// for a line with no date, and an empty name or email reads as absent.
fn parse_commit_activity_line(line: &str) -> Option<(String, crate::identity::Author)> {
    const US: char = '\u{1f}';
    let mut parts = line.split(US);
    let date = parts.next().unwrap_or("").trim().to_string();
    if date.is_empty() {
        return None;
    }
    let name = parts.next().map(str::to_string).filter(|s| !s.is_empty());
    let email = parts.next().map(str::to_string).filter(|s| !s.is_empty());
    Some((date, crate::identity::Author { name, email }))
}

/// A task-history author: the commit's `%an`/`%ae`, `None` when both are empty.
type HistoryAuthor = Option<crate::identity::Author>;

/// One commit of the task-history walk: its author date, its author, and each
/// active `tasks.md` it changed, in git's path order.
#[derive(Debug, Clone, PartialEq, Eq)]
struct TaskHistoryCommit {
    timestamp: i64,
    author: HistoryAuthor,
    touches: Vec<TasksTouch>,
}

/// One active `tasks.md` a commit changed.
#[derive(Debug, Clone, PartialEq, Eq)]
struct TasksTouch {
    path: String,
    change_id: String,
    /// The post-image object id; `None` for an all-zero id, a deletion.
    id: Option<String>,
}

/// Backfill source for task completions. Walks the bounded window of commits
/// (across all refs, oldest first) that touched files under
/// `openspec/changes/`, and reports each positive increase in a change's
/// completed-checkbox count as a `(timestamp, change_id, delta, author)` tuple
/// in chronological order. The author (`%an`/`%ae`) attributes the completion
/// to whoever committed it. Archive-path `tasks.md` files are ignored (the
/// change's completions were already counted on its active path). Bounded by
/// `since`; decreases (unchecks / deletions) yield nothing. Empty vec on any
/// git error.
///
/// Two git processes, however many commits the window holds
/// (`activity-log`: *Fixed-Process Task-History Backfill*):
///
/// 1. One `git log --raw --no-abbrev -z` walk, which names each changed path's
///    post-image object id. `--cc` judges a merge the way `git show` does by
///    default (with `--raw`, it prints no patch; `--diff-merges=dense-combined`
///    is the same but needs git 2.31). `--root` lists the root commit's files
///    even under `log.showRoot=false`, as `git show` always did, and
///    `--no-show-signature` keeps `log.showSignature` from printing
///    verification text into the headers. No rename flag is passed, so the
///    walk follows the user's `diff.renames` as `git show` would, and a
///    rename names its destination.
/// 2. One `git cat-file --batch` fed only the distinct non-zero object ids,
///    never a path. It is not started when no id needs reading.
///
/// A deleted file (an all-zero id) and an object the repository lacks (a
/// partial or shallow clone) both read as zero completed tasks.
pub fn task_completion_history(
    common_dir: &RepoId,
    since: &str,
) -> Vec<(i64, String, u32, HistoryAuthor)> {
    let format = format!(
        "--format={TASK_HISTORY_RS}%H{TASK_HISTORY_US}%at{TASK_HISTORY_US}%an{TASK_HISTORY_US}%ae"
    );
    let log = git_command(
        GitAnchor::GitDir(&common_dir.0),
        &[
            "log",
            "--all",
            "--reverse",
            "--since",
            since,
            "--root",
            "--raw",
            "--no-abbrev",
            "-z",
            "--cc",
            "--no-show-signature",
            &format,
            "--",
            "openspec/changes",
        ],
    )
    .output();
    let Ok(log) = log else {
        return Vec::new();
    };
    if !log.status.success() {
        eprintln!(
            "specforge: the task-history walk failed in {}: {}",
            common_dir.as_path().display(),
            String::from_utf8_lossy(&log.stderr).trim()
        );
        return Vec::new();
    }
    task_history_of(&log.stdout, |ids| cat_file(common_dir, "--batch", ids))
}

/// The history a walk's output holds, its blobs read by `read_blobs`, which
/// is handed the distinct ids and answers as `cat-file --batch` does. A
/// failed read is an empty history. Apart from the walk so a test can fail
/// the blob read of a walk that succeeded.
fn task_history_of(
    walk: &[u8],
    read_blobs: impl FnOnce(&[&str]) -> Result<Vec<u8>, CommitReadError>,
) -> Vec<(i64, String, u32, HistoryAuthor)> {
    let walk = parse_task_history(walk);

    // Each distinct blob is read, and counted, once.
    let ids = distinct_blob_ids(&walk);
    let counts: std::collections::HashMap<&str, usize> = if ids.is_empty() {
        std::collections::HashMap::new()
    } else {
        let Ok(replies) = read_blobs(&ids) else {
            return Vec::new();
        };
        ids.iter()
            .copied()
            .zip(parse_batch_replies(&replies, &ids))
            .map(|(id, bytes)| {
                let completed = bytes.map_or(0, |bytes| {
                    crate::parser::count_completed_in_text(&String::from_utf8_lossy(bytes))
                });
                (id, completed)
            })
            .collect()
    };
    fold_task_history(&walk, |id| counts.get(id).copied().unwrap_or(0))
}

/// Every post-image object id the walk names, each once, in first-seen order.
/// Deletions name none.
fn distinct_blob_ids(walk: &[TaskHistoryCommit]) -> Vec<&str> {
    let mut seen = std::collections::HashSet::new();
    walk.iter()
        .flat_map(|commit| commit.touches.iter())
        .filter_map(|touch| touch.id.as_deref())
        .filter(|id| seen.insert(*id))
        .collect()
}

/// Folds the walk into positive deltas: the last-seen completed count per
/// active `tasks.md` path is the baseline, so only increases are emitted, each
/// attributed to its commit's author. `completed` answers a post-image object
/// id's completed-checkbox count; a deletion reads as zero.
fn fold_task_history(
    walk: &[TaskHistoryCommit],
    completed: impl Fn(&str) -> usize,
) -> Vec<(i64, String, u32, HistoryAuthor)> {
    let mut last_completed: std::collections::HashMap<&str, usize> =
        std::collections::HashMap::new();
    let mut out = Vec::new();
    for commit in walk {
        for touch in &commit.touches {
            let now = touch.id.as_deref().map_or(0, &completed);
            let prev = last_completed
                .get(touch.path.as_str())
                .copied()
                .unwrap_or(0);
            if now > prev {
                out.push((
                    commit.timestamp,
                    touch.change_id.clone(),
                    (now - prev) as u32,
                    commit.author.clone(),
                ));
            }
            last_completed.insert(&touch.path, now);
        }
    }
    out
}

/// Prefixes each commit header of the task-history walk.
const TASK_HISTORY_RS: char = '\u{1e}';
/// Separates a task-history header's fields.
const TASK_HISTORY_US: char = '\u{1f}';

/// Parses the task-history walk's `git log --raw -z` output: a header token
/// `<RS>%H<US>%at<US>%an<US>%ae`, then that commit's raw records. A record is
/// `:<modes> <ids> <status>` and its path, or for a rename or a copy its old
/// path and then its new one; a combined record of a merge starts with one
/// colon per parent and names one path. The post-image id is the record's last
/// object id. Only active `tasks.md` paths are kept. A header whose timestamp
/// does not parse drops its commit's records.
fn parse_task_history(output: &[u8]) -> Vec<TaskHistoryCommit> {
    let mut commits: Vec<TaskHistoryCommit> = Vec::new();
    let mut current: Option<TaskHistoryCommit> = None;
    let mut tokens = output.split(|&byte| byte == b'\0');
    while let Some(token) = tokens.next() {
        // A header is found by its record separator wherever it sits in the
        // token, since anything git prints ahead of the format (a signature
        // check, say) lands in the same token. It is read lossily, so an
        // author in another encoding still starts its own commit rather than
        // leaving its records to the previous one.
        if let Some(rs) = token.iter().position(|&byte| byte == TASK_HISTORY_RS as u8) {
            commits.extend(current.take());
            current = parse_task_history_header(&String::from_utf8_lossy(&token[rs..]));
            continue;
        }
        // After a header git writes a newline, or for a merge an empty token,
        // before the commit's first record.
        let token = token.strip_prefix(b"\n").unwrap_or(token);
        let Some(record) = token
            .strip_prefix(b":")
            .and_then(|record| std::str::from_utf8(record).ok())
        else {
            continue;
        };
        let combined = record.starts_with(':');
        let fields: Vec<&str> = record.trim_start_matches(':').split(' ').collect();
        let (Some(status), Some(id)) = (fields.last(), fields.iter().rev().nth(1)) else {
            continue;
        };
        let mut path = tokens.next().unwrap_or_default();
        if !combined && status.starts_with(['R', 'C']) {
            path = tokens.next().unwrap_or_default();
        }
        let (Some(commit), Ok(path)) = (current.as_mut(), std::str::from_utf8(path)) else {
            continue;
        };
        let Some(change_id) = active_change_id_of_tasks_path(path) else {
            continue;
        };
        commit.touches.push(TasksTouch {
            path: path.to_string(),
            change_id,
            id: (!id.bytes().all(|byte| byte == b'0')).then(|| id.to_string()),
        });
    }
    commits.extend(current);
    commits
}

/// One task-history header from its record separator on: `%H`, `%at`, `%an`,
/// `%ae`, unit-separated. `None` when the timestamp does not parse.
fn parse_task_history_header(header: &str) -> Option<TaskHistoryCommit> {
    let mut fields = header.strip_prefix(TASK_HISTORY_RS)?.split(TASK_HISTORY_US);
    let _sha = fields.next();
    let timestamp = fields.next()?.trim().parse().ok()?;
    let name = fields.next().map(str::to_string).filter(|s| !s.is_empty());
    let email = fields.next().map(str::to_string).filter(|s| !s.is_empty());
    let author =
        (name.is_some() || email.is_some()).then_some(crate::identity::Author { name, email });
    Some(TaskHistoryCommit {
        timestamp,
        author,
        touches: Vec::new(),
    })
}

/// `cat-file --batch` output read object by object: each of `ids`' bytes in
/// order when it is a blob, or `None` for one the repository does not have
/// (`<id> missing`, which carries no body) or one of another type, whose body
/// is skipped. A header naming another id, or framing that matches neither
/// shape, ends the read, and that object and every later one are `None`.
fn parse_batch_replies<'a>(mut output: &'a [u8], ids: &[&str]) -> Vec<Option<&'a [u8]>> {
    let mut replies = Vec::with_capacity(ids.len());
    for id in ids {
        let Some(end) = output.iter().position(|&byte| byte == b'\n') else {
            break;
        };
        let Ok(header) = std::str::from_utf8(&output[..end]) else {
            break;
        };
        let rest = &output[end + 1..];
        let (kind, size) = match header.split(' ').collect::<Vec<_>>()[..] {
            [named, "missing"] if named == *id => {
                replies.push(None);
                output = rest;
                continue;
            }
            [named, kind, size] if named == *id => match size.parse::<usize>() {
                Ok(size) => (kind, size),
                Err(_) => break,
            },
            _ => break,
        };
        let (Some(bytes), Some(after)) = (rest.get(..size), rest.get(size..)) else {
            break;
        };
        let Some(after) = after.strip_prefix(b"\n") else {
            break;
        };
        replies.push((kind == "blob").then_some(bytes));
        output = after;
    }
    replies.resize(ids.len(), None);
    replies
}

/// If `path` is an active (non-archive) `openspec/changes/<id>/tasks.md`,
/// return `<id>`. Archive paths and anything else return `None`.
fn active_change_id_of_tasks_path(path: &str) -> Option<String> {
    let rest = path.strip_prefix("openspec/changes/")?;
    if !rest.ends_with("/tasks.md") {
        return None;
    }
    let id = rest.split('/').next()?;
    if id.is_empty() || id == "archive" {
        return None;
    }
    Some(id.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diff::{
        eager_files, parse_diff_with_spans, withhold_files, LineKind, PatchSize, SpannedFile,
        EAGER_PATCH_BYTES_LIMIT, FILE_PATCH_BYTES_LIMIT,
    };
    use std::fs;
    use std::process::Command;
    use tempfile::TempDir;

    fn ids(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn worktree_porcelain_native_paths_pass_through() {
        // Without a WSL distro, paths are taken as-is (canonicalize falls back
        // to the literal path when it doesn't exist on disk).
        let text = "worktree /tmp/does-not-exist-xyz\nbranch refs/heads/main\n";
        let infos = parse_worktree_porcelain(text, None);
        assert_eq!(infos.len(), 1);
        assert_eq!(infos[0].path, PathBuf::from("/tmp/does-not-exist-xyz"));
        assert_eq!(infos[0].branch.as_deref(), Some("main"));
    }

    #[test]
    fn worktree_porcelain_wsl_paths_translate_to_unc() {
        // With a distro, git's Linux worktree paths become Windows UNC paths.
        let text = "worktree /home/dev/proj\nbranch refs/heads/main\n\n\
                    worktree /home/dev/proj-feature\nbranch refs/heads/feature\n";
        let infos = parse_worktree_porcelain(text, Some("Ubuntu"));
        assert_eq!(infos.len(), 2);
        assert_eq!(
            infos[0].path,
            PathBuf::from(r"\\wsl.localhost\Ubuntu\home\dev\proj")
        );
        assert!(infos[0].is_main);
        assert_eq!(
            infos[1].path,
            PathBuf::from(r"\\wsl.localhost\Ubuntu\home\dev\proj-feature")
        );
        assert_eq!(infos[1].branch.as_deref(), Some("feature"));
    }

    fn git(args: &[&str], cwd: &Path) {
        let output = Command::new("git")
            .args(args)
            .current_dir(cwd)
            .output()
            .expect("git invocation");
        assert!(
            output.status.success(),
            "git {:?} in {} failed: {}",
            args,
            cwd.display(),
            String::from_utf8_lossy(&output.stderr)
        );
    }

    /// Initialise a git repo at `root` with a deterministic config and one
    /// empty commit on a `main` branch. Returns the canonicalised path so
    /// tests can compare against `git_common_dir`.
    fn init_repo(root: &Path) -> PathBuf {
        let root = init_unborn_repo(root);
        git(&["commit", "--allow-empty", "-m", "initial"], &root);
        root
    }

    /// [`init_repo`] without the empty commit, so the first commit a test
    /// makes is a root commit with files.
    fn init_unborn_repo(root: &Path) -> PathBuf {
        fs::create_dir_all(root).unwrap();
        git(&["init", "-b", "main"], root);
        git(&["config", "user.email", "test@example.com"], root);
        git(&["config", "user.name", "Test"], root);
        root.canonicalize().unwrap()
    }

    // -------------------------------------------------------------------
    // `worktree_branch_and_status` (v2) coverage over real git invocations.
    // These scenarios were originally written as v1-vs-v2 equivalence tests
    // while the v1 parser (`worktree_status` / `parse_status_porcelain`)
    // still existed side by side; once equivalence was established (see the
    // v1/v2 format note on `worktree_branch_and_status`) v1 was removed as
    // dead code and these were converted to direct assertions on v2 alone.
    // -------------------------------------------------------------------

    #[test]
    fn worktree_branch_and_status_classifies_untracked_then_committed_then_modified() {
        let tmp = TempDir::new().unwrap();
        let root = init_repo(tmp.path());
        let change_dir = root.join("openspec/changes/foo");
        fs::create_dir_all(&change_dir).unwrap();
        fs::write(change_dir.join("proposal.md"), "v1").unwrap();
        let ids = vec!["foo".to_string()];

        // Brand-new, never added to git: dirty + Untracked.
        let (_branch, st) = worktree_branch_and_status(&root, &ids);
        assert!(st.dirty);
        assert_eq!(st.spec_state("foo"), SpecCommitState::Untracked);

        // Committed: clean + Committed.
        git(&["add", "."], &root);
        git(&["commit", "-m", "add foo"], &root);
        let (_branch, st) = worktree_branch_and_status(&root, &ids);
        assert!(!st.dirty);
        assert_eq!(st.spec_state("foo"), SpecCommitState::Committed);

        // Tracked file edited: dirty + Modified.
        fs::write(change_dir.join("proposal.md"), "v2").unwrap();
        let (_branch, st) = worktree_branch_and_status(&root, &ids);
        assert!(st.dirty);
        assert_eq!(st.spec_state("foo"), SpecCommitState::Modified);
    }

    #[test]
    fn v2_status_clean_worktree() {
        let tmp = TempDir::new().unwrap();
        let root = init_repo(tmp.path());
        let (branch, st) = worktree_branch_and_status(&root, &ids(&["foo"]));
        assert_eq!(branch.head.as_deref(), Some("main"));
        assert!(!st.dirty);
        assert_eq!(st.spec_state("foo"), SpecCommitState::Committed);
    }

    #[test]
    fn v2_status_staged_dirty() {
        let tmp = TempDir::new().unwrap();
        let root = init_repo(tmp.path());
        let change_dir = root.join("openspec/changes/foo");
        fs::create_dir_all(&change_dir).unwrap();
        fs::write(change_dir.join("proposal.md"), "x").unwrap();
        git(&["add", "."], &root);
        let (_branch, st) = worktree_branch_and_status(&root, &ids(&["foo"]));
        assert!(st.dirty);
        assert_eq!(st.spec_state("foo"), SpecCommitState::Modified);
    }

    #[test]
    fn v2_status_unstaged_dirty() {
        let tmp = TempDir::new().unwrap();
        let root = init_repo(tmp.path());
        let change_dir = root.join("openspec/changes/foo");
        fs::create_dir_all(&change_dir).unwrap();
        fs::write(change_dir.join("proposal.md"), "v1").unwrap();
        git(&["add", "."], &root);
        git(&["commit", "-m", "add foo"], &root);
        fs::write(change_dir.join("proposal.md"), "v2").unwrap();
        let (_branch, st) = worktree_branch_and_status(&root, &ids(&["foo"]));
        assert!(st.dirty);
        assert_eq!(st.spec_state("foo"), SpecCommitState::Modified);
    }

    #[test]
    fn v2_status_untracked() {
        let tmp = TempDir::new().unwrap();
        let root = init_repo(tmp.path());
        let change_dir = root.join("openspec/changes/foo");
        fs::create_dir_all(&change_dir).unwrap();
        fs::write(change_dir.join("proposal.md"), "x").unwrap();
        let (_branch, st) = worktree_branch_and_status(&root, &ids(&["foo"]));
        assert!(st.dirty);
        assert_eq!(st.spec_state("foo"), SpecCommitState::Untracked);
    }

    #[test]
    fn v2_status_detached_head_branch_is_none() {
        let tmp = TempDir::new().unwrap();
        let root = init_repo(tmp.path());
        git(&["checkout", "--detach", "HEAD"], &root);
        let (branch, _st) = worktree_branch_and_status(&root, &ids(&["foo"]));
        assert_eq!(branch.head, None);
    }

    #[test]
    fn v2_status_non_ascii_path_is_matched_with_quotepath_false() {
        let tmp = TempDir::new().unwrap();
        let root = init_repo(tmp.path());
        // With `core.quotepath=false` a non-ASCII byte comes through
        // literally rather than octal-escaped, so the prefix match succeeds.
        let change_id = "café";
        let change_dir = root.join("openspec/changes").join(change_id);
        fs::create_dir_all(&change_dir).unwrap();
        fs::write(change_dir.join("proposal.md"), "x").unwrap();
        let (_branch, st) = worktree_branch_and_status(&root, &ids(&[change_id]));
        assert_eq!(st.spec_state(change_id), SpecCommitState::Untracked);
    }

    #[test]
    fn v2_status_correctly_classifies_a_path_containing_a_space() {
        // NOT an equivalence test — verified against real git (2.50.1) that
        // v1's short `--porcelain` format C-quotes a path containing a plain
        // space (`?? "openspec/changes/has space/proposal.md"`) while
        // `--porcelain=v2` does not (`? openspec/changes/has space/proposal.md`),
        // regardless of `core.quotepath`. `parse_status_porcelain` (v1) never
        // unescapes a quoted line, so it silently fails to classify a
        // space-containing change id as anything other than Committed — a
        // narrow, pre-existing gap in production today, not something this
        // change is asked to fix. `parse_status_porcelain_v2` classifies it
        // correctly since v2 never quotes on a plain space, which this test
        // pins down directly (comparing against v1 here would just encode
        // v1's bug as the expected answer).
        let tmp = TempDir::new().unwrap();
        let root = init_repo(tmp.path());
        let change_id = "has space";
        let change_dir = root.join("openspec/changes").join(change_id);
        fs::create_dir_all(&change_dir).unwrap();
        fs::write(change_dir.join("proposal.md"), "x").unwrap();

        let (_branch, v2_status) = worktree_branch_and_status(&root, &ids(&[change_id]));
        assert!(v2_status.dirty);
        assert_eq!(v2_status.spec_state(change_id), SpecCommitState::Untracked);
    }

    #[test]
    fn v2_status_mixed_tracked_and_untracked_resolves_to_modified() {
        let tmp = TempDir::new().unwrap();
        let root = init_repo(tmp.path());
        let change_dir = root.join("openspec/changes/foo");
        fs::create_dir_all(&change_dir).unwrap();
        fs::write(change_dir.join("tasks.md"), "v1").unwrap();
        git(&["add", "."], &root);
        git(&["commit", "-m", "add foo"], &root);
        fs::write(change_dir.join("tasks.md"), "v2").unwrap();
        fs::write(change_dir.join("new.md"), "new").unwrap();
        let (_branch, st) = worktree_branch_and_status(&root, &ids(&["foo"]));
        assert_eq!(st.spec_state("foo"), SpecCommitState::Modified);
    }

    #[test]
    fn v2_status_non_spec_dirt_marks_repo_dirty_but_specs_committed() {
        let tmp = TempDir::new().unwrap();
        let root = init_repo(tmp.path());
        let change_dir = root.join("openspec/changes/foo");
        fs::create_dir_all(&change_dir).unwrap();
        fs::write(change_dir.join("proposal.md"), "x").unwrap();
        git(&["add", "."], &root);
        git(&["commit", "-m", "add foo"], &root);
        // Dirt outside any tracked change directory: repo-dirty, but the
        // change itself must still resolve to Committed.
        fs::write(root.join("build.log"), "noise").unwrap();
        let (_branch, st) = worktree_branch_and_status(&root, &ids(&["foo"]));
        assert!(st.dirty);
        assert_eq!(st.spec_state("foo"), SpecCommitState::Committed);
    }

    #[test]
    fn v2_status_does_not_write_the_index() {
        // Same guard as `worktree_status_does_not_write_the_index`, for the
        // v2 invocation — `--no-optional-locks` must carry over or this
        // reintroduces the status → index-write → status feedback loop.
        let tmp = TempDir::new().unwrap();
        let root = init_repo(tmp.path());
        fs::write(root.join("tracked.txt"), "v1").unwrap();
        git(&["add", "."], &root);
        git(&["commit", "-m", "add tracked"], &root);

        std::thread::sleep(std::time::Duration::from_millis(1100));
        fs::write(root.join("tracked.txt"), "v1").unwrap();

        let index = root.join(".git/index");
        let before = fs::metadata(&index).unwrap().modified().unwrap();
        let _ = worktree_branch_and_status(&root, &[]);
        let after = fs::metadata(&index).unwrap().modified().unwrap();
        assert_eq!(
            before, after,
            "worktree_branch_and_status rewrote .git/index — the --no-optional-locks guard is missing"
        );
    }

    // -------------------------------------------------------------------
    // v2 parser — direct fixture-string tests (no git invocation), mirroring
    // v1's own `status_*` tests above so the parser keeps equivalent
    // unit-level coverage once v1 is removed.
    // -------------------------------------------------------------------

    #[test]
    fn v2_parse_clean_worktree_is_not_dirty_and_all_committed() {
        let (branch, st) = parse_status_porcelain_v2(
            "# branch.oid abc123\n# branch.head main\n",
            &ids(&["foo", "bar"]),
        );
        assert_eq!(branch.head.as_deref(), Some("main"));
        assert!(!st.dirty);
        assert_eq!(st.spec_state("foo"), SpecCommitState::Committed);
        assert_eq!(st.spec_state("bar"), SpecCommitState::Committed);
    }

    #[test]
    fn v2_parse_detached_head_is_none() {
        let (branch, _st) = parse_status_porcelain_v2(
            "# branch.oid abc123\n# branch.head (detached)\n",
            &ids(&["foo"]),
        );
        assert_eq!(branch.head, None);
    }

    #[test]
    fn v2_parse_untracked_only_spec_dir_is_untracked() {
        let (_branch, st) = parse_status_porcelain_v2(
            "# branch.head main\n? openspec/changes/foo/\n",
            &ids(&["foo"]),
        );
        assert!(st.dirty);
        assert_eq!(st.spec_state("foo"), SpecCommitState::Untracked);
    }

    #[test]
    fn v2_parse_modified_tracked_spec_is_modified() {
        let (_branch, st) = parse_status_porcelain_v2(
            "# branch.head main\n1 .M N... 100644 100644 100644 5716ca5 5716ca5 openspec/changes/foo/tasks.md\n",
            &ids(&["foo"]),
        );
        assert!(st.dirty);
        assert_eq!(st.spec_state("foo"), SpecCommitState::Modified);
    }

    #[test]
    fn v2_parse_unmerged_entry_is_modified() {
        let (_branch, st) = parse_status_porcelain_v2(
            "# branch.head main\nu UU N... 100644 100644 100644 100644 5716ca5 5716ca5 5716ca5 openspec/changes/foo/tasks.md\n",
            &ids(&["foo"]),
        );
        assert!(st.dirty);
        assert_eq!(st.spec_state("foo"), SpecCommitState::Modified);
    }

    #[test]
    fn v2_parse_mixed_tracked_and_untracked_resolves_to_modified() {
        let raw = "# branch.head main\n\
                    1 .M N... 100644 100644 100644 5716ca5 5716ca5 openspec/changes/foo/tasks.md\n\
                    ? openspec/changes/foo/new.md\n";
        let (_branch, st) = parse_status_porcelain_v2(raw, &ids(&["foo"]));
        assert_eq!(st.spec_state("foo"), SpecCommitState::Modified);
    }

    #[test]
    fn v2_parse_staged_spec_change_is_modified() {
        let (_branch, st) = parse_status_porcelain_v2(
            "# branch.head main\n1 A. N... 000000 100644 100644 0000000 5716ca5 openspec/changes/foo/proposal.md\n",
            &ids(&["foo"]),
        );
        assert_eq!(st.spec_state("foo"), SpecCommitState::Modified);
    }

    #[test]
    fn v2_parse_non_spec_dirt_marks_repo_dirty_but_specs_committed() {
        let raw = "# branch.head main\n\
                    1 .M N... 100644 100644 100644 5716ca5 5716ca5 src/app.rs\n\
                    ? build.log\n";
        let (_branch, st) = parse_status_porcelain_v2(raw, &ids(&["foo"]));
        assert!(st.dirty);
        assert_eq!(st.spec_state("foo"), SpecCommitState::Committed);
        assert!(st.spec_states.is_empty());
    }

    #[test]
    fn v2_parse_prefix_does_not_leak_across_similar_ids() {
        let (_branch, st) = parse_status_porcelain_v2(
            "# branch.head main\n? openspec/changes/foobar/proposal.md\n",
            &ids(&["foo", "foobar"]),
        );
        assert_eq!(st.spec_state("foo"), SpecCommitState::Committed);
        assert_eq!(st.spec_state("foobar"), SpecCommitState::Untracked);
    }

    #[test]
    fn v2_parse_path_with_embedded_space_is_matched() {
        // The path is the unsplit remainder after the fixed metadata columns,
        // so an embedded space (which git does not C-quote) must not truncate
        // it at the first space.
        let (_branch, st) = parse_status_porcelain_v2(
            "# branch.head main\n? openspec/changes/has space/proposal.md\n",
            &ids(&["has space"]),
        );
        assert_eq!(st.spec_state("has space"), SpecCommitState::Untracked);
    }

    #[test]
    fn git_common_dir_resolves_for_a_repo() {
        let tmp = TempDir::new().unwrap();
        let root = init_repo(tmp.path());
        let common = git_common_dir(&root).expect("common dir");
        assert_eq!(common.0, root.join(".git").canonicalize().unwrap());
    }

    #[test]
    fn git_common_dir_returns_none_outside_repo() {
        let tmp = TempDir::new().unwrap();
        assert!(git_common_dir(tmp.path()).is_none());
    }

    #[test]
    fn default_branch_falls_back_to_main_worktree_branch_without_remote() {
        let tmp = TempDir::new().unwrap();
        let root = init_repo(tmp.path());
        let common = git_common_dir(&root).unwrap();
        let branch = default_branch(&common);
        assert_eq!(branch.as_deref(), Some("main"));
    }

    #[test]
    fn default_branch_uses_init_default_when_no_remote() {
        let tmp = TempDir::new().unwrap();
        let root = init_repo(tmp.path());
        git(&["config", "init.defaultBranch", "trunk"], &root);
        let common = git_common_dir(&root).unwrap();
        let branch = default_branch(&common);
        assert_eq!(branch.as_deref(), Some("trunk"));
    }

    #[test]
    fn worktree_list_single_worktree() {
        let tmp = TempDir::new().unwrap();
        let root = init_repo(tmp.path());
        let common = git_common_dir(&root).unwrap();
        let entries = worktree_list(&common);
        assert_eq!(entries.len(), 1);
        assert!(entries[0].is_main);
        assert!(!entries[0].is_prunable);
        assert_eq!(entries[0].branch.as_deref(), Some("main"));
        assert_eq!(entries[0].path, root);
    }

    #[test]
    fn worktree_list_multiple_worktrees() {
        let tmp = TempDir::new().unwrap();
        let root = init_repo(tmp.path());
        let wt2 = tmp.path().join("wt2");
        git(
            &["worktree", "add", "-b", "feature", wt2.to_str().unwrap()],
            &root,
        );
        let common = git_common_dir(&root).unwrap();
        let entries = worktree_list(&common);
        assert_eq!(entries.len(), 2, "{:?}", entries);
        let main = entries.iter().find(|e| e.is_main).unwrap();
        let secondary = entries.iter().find(|e| !e.is_main).unwrap();
        assert_eq!(main.branch.as_deref(), Some("main"));
        assert_eq!(secondary.branch.as_deref(), Some("feature"));
        assert!(!main.is_prunable);
        assert!(!secondary.is_prunable);
    }

    #[test]
    fn worktree_list_marks_prunable_when_path_is_deleted() {
        let tmp = TempDir::new().unwrap();
        let root = init_repo(tmp.path());
        let wt2 = tmp.path().join("ephemeral");
        git(
            &["worktree", "add", "-b", "ephemeral", wt2.to_str().unwrap()],
            &root,
        );
        // Simulate `rm -rf` on the worktree path without running prune.
        fs::remove_dir_all(&wt2).unwrap();

        let common = git_common_dir(&root).unwrap();
        let entries = worktree_list(&common);
        let ephemeral = entries
            .iter()
            .find(|e| e.branch.as_deref() == Some("ephemeral"))
            .expect("ephemeral worktree entry");
        assert!(ephemeral.is_prunable);
    }

    #[test]
    fn main_worktree_is_the_common_dir_minus_a_trailing_dot_git() {
        // `<work>/.git` — the ordinary layout: strip the `.git` component.
        assert_eq!(
            main_worktree_for_common_dir(Path::new("/proj/.git")),
            Path::new("/proj")
        );
        // Submodule: git reports the module dir itself, not its parent (whose
        // basename is the useless `modules`).
        assert_eq!(
            main_worktree_for_common_dir(Path::new("/sup/.git/modules/kid")),
            Path::new("/sup/.git/modules/kid")
        );
        // `--separate-git-dir` store.
        assert_eq!(
            main_worktree_for_common_dir(Path::new("/sep/store.git")),
            Path::new("/sep/store.git")
        );
        // Bare repository.
        assert_eq!(
            main_worktree_for_common_dir(Path::new("/x/bare.git")),
            Path::new("/x/bare.git")
        );
        // Root edge: `.git` with no meaningful parent component.
        assert_eq!(
            main_worktree_for_common_dir(Path::new("/.git")),
            Path::new("/")
        );
    }

    #[test]
    fn main_worktree_derivation_matches_git_worktree_list() {
        // Pins the rule above against real git — so a future change in git's
        // `get_main_worktree` is caught rather than silently baked in — across
        // every layout the doc comment claims: the ordinary `<work>/.git` one,
        // a `--separate-git-dir` store, a submodule's `.git/modules/<name>`,
        // and a bare repository. The last three are the cases where the rule
        // this replaced (take the parent unconditionally) names the wrong
        // directory, so each has to be exercised against git itself rather than
        // asserted from the shape of its path.
        let tmp = TempDir::new().unwrap();

        // 1. Ordinary `<work>/.git`.
        let plain = init_repo(&tmp.path().join("plain"));

        // 2. `--separate-git-dir`: the store is elsewhere and is not named
        //    `.git`, so nothing may be stripped from it.
        let store = tmp.path().join("store.git");
        let work = tmp.path().join("work");
        fs::create_dir_all(&work).unwrap();
        git(
            &[
                "init",
                "-b",
                "main",
                "--separate-git-dir",
                store.to_str().unwrap(),
                ".",
            ],
            &work,
        );

        // 3. Submodule: the common dir is `<super>/.git/modules/<name>`, whose
        //    parent is the useless `modules` — the failure that made a parked
        //    submodule's row read `modules`. `protocol.file.allow` is set
        //    explicitly because git ≥ 2.38 refuses `file://` submodules by
        //    default.
        let sub = init_repo(&tmp.path().join("sub"));
        let sup = init_repo(&tmp.path().join("sup"));
        git(
            &[
                "-c",
                "protocol.file.allow=always",
                "submodule",
                "add",
                sub.to_str().unwrap(),
                "kid",
            ],
            &sup,
        );
        let submodule = sup.join("kid");

        // 4. Bare: git reports the bare directory itself as the main worktree.
        let bare = tmp.path().join("bare.git");
        git(
            &["init", "-b", "main", "--bare", bare.to_str().unwrap()],
            tmp.path(),
        );

        // Fixture sanity: each layout must really have produced a *distinct*
        // common-dir shape. Without this a git that quietly declined to create
        // the submodule would leave `kid` an ordinary directory of the
        // superproject, and its case would pass vacuously through the `<work>/
        // .git` branch it is here to avoid.
        let commons: Vec<RepoId> = [&plain, &work, &submodule, &bare]
            .iter()
            .map(|root| git_common_dir(root).expect("each fixture is a git repository"))
            .collect();
        assert!(commons[0].as_path().ends_with(".git"));
        assert_eq!(
            commons[1].as_path(),
            crate::paths::canonicalize(&store).unwrap()
        );
        assert!(
            commons[2].as_path().ends_with("modules/kid"),
            "the submodule must own a common dir under .git/modules, got {}",
            commons[2].as_path().display()
        );
        assert_eq!(
            commons[3].as_path(),
            crate::paths::canonicalize(&bare).unwrap()
        );

        for common in &commons {
            let listed = worktree_list(common);
            let from_git = listed
                .iter()
                .find(|wt| wt.is_main)
                .expect("git reports a main worktree")
                .path
                .clone();
            assert_eq!(
                listed.first().map(|wt| &wt.path),
                Some(&from_git),
                "git lists the main worktree first"
            );
            assert_eq!(
                main_worktree_for_common_dir(common.as_path()),
                from_git,
                "the no-subprocess derivation must equal git's own answer for {}",
                common.as_path().display()
            );
            // What the aggregation resolves, warm and cold alike
            // (`workspace-registry`: *Main Worktree Resolved Without a
            // Subprocess*).
            assert_eq!(
                crate::repo_view::resolve_main_worktree(common),
                from_git,
                "the aggregation's main worktree must equal git's for {}",
                common.as_path().display()
            );
        }
    }

    /// A WSL repository's `RepoId` is the canonical UNC common directory, so
    /// the derivation must strip `.git` off a UNC path and keep the prefix:
    /// the result is the UNC worktree `git worktree list` would have
    /// translated to (`workspace-registry`: *Main Worktree Resolved Without a
    /// Subprocess*).
    #[cfg(windows)]
    #[test]
    fn main_worktree_derivation_keeps_a_wsl_unc_prefix() {
        let common = RepoId(PathBuf::from(r"\\wsl$\Ubuntu\home\dev\api\.git"));
        assert_eq!(
            crate::repo_view::resolve_main_worktree(&common),
            PathBuf::from(r"\\wsl$\Ubuntu\home\dev\api")
        );
        let localhost = Path::new(r"\\wsl.localhost\Ubuntu\srv\store.git");
        assert_eq!(
            main_worktree_for_common_dir(localhost),
            localhost,
            "a separate store is its own main worktree"
        );
    }

    #[test]
    fn worktree_list_empty_when_path_not_in_repo() {
        let tmp = TempDir::new().unwrap();
        // tmp is not a git repo; common_dir for it would be None — but we can
        // still feed an invalid RepoId and expect an empty vec.
        let bogus = RepoId(tmp.path().join("nope/.git"));
        let entries = worktree_list(&bogus);
        assert!(entries.is_empty());
    }

    #[test]
    fn git_common_dir_returns_same_id_from_secondary_worktree() {
        let tmp = TempDir::new().unwrap();
        let root = init_repo(tmp.path());
        let wt2 = tmp.path().join("wt2");
        git(
            &["worktree", "add", "-b", "feature", wt2.to_str().unwrap()],
            &root,
        );
        let a = git_common_dir(&root).unwrap();
        let b = git_common_dir(&wt2).unwrap();
        assert_eq!(a, b, "common dir must match across worktrees");
    }

    /// Write `content` to `name` under `root` and commit it with `message`.
    fn commit_file(root: &Path, name: &str, content: &str, message: &str) {
        fs::write(root.join(name), content).unwrap();
        git(&["add", name], root);
        git(&["commit", "-m", message], root);
    }

    #[test]
    fn commit_log_returns_history_newest_first() {
        let tmp = TempDir::new().unwrap();
        let root = init_repo(tmp.path());
        commit_file(&root, "a.txt", "one\n", "second");
        commit_file(&root, "b.txt", "two\n", "third");
        let common = git_common_dir(&root).unwrap();

        let log = commit_log(&common, 50);
        assert_eq!(log.len(), 3, "{log:?}");
        assert_eq!(log[0].subject, "third");
        assert_eq!(log[2].subject, "initial");
        // Each non-root commit has exactly one parent, and that parent is the
        // next commit down.
        assert_eq!(log[0].parents, vec![log[1].id.clone()]);
        assert_eq!(log[1].parents, vec![log[2].id.clone()]);
        assert!(log[2].parents.is_empty(), "root commit has no parent");
    }

    #[test]
    fn commit_log_parses_branch_tag_and_head_decorations() {
        let tmp = TempDir::new().unwrap();
        let root = init_repo(tmp.path());
        commit_file(&root, "a.txt", "one\n", "second");
        // Force a lightweight, unsigned tag so a global `tag.gpgSign` config
        // doesn't turn this into an annotated tag that demands a message.
        git(&["-c", "tag.gpgSign=false", "tag", "v1.0"], &root);
        let common = git_common_dir(&root).unwrap();

        let log = commit_log(&common, 50);
        let head = &log[0];
        assert!(
            head.refs
                .iter()
                .any(|r| r.kind == RefKind::Head && r.name == "HEAD"),
            "HEAD decoration: {:?}",
            head.refs
        );
        assert!(
            head.refs
                .iter()
                .any(|r| r.kind == RefKind::LocalBranch && r.name == "main"),
            "local branch main: {:?}",
            head.refs
        );
        assert!(
            head.refs
                .iter()
                .any(|r| r.kind == RefKind::Tag && r.name == "v1.0"),
            "tag v1.0: {:?}",
            head.refs
        );
    }

    #[test]
    fn authored_commit_log_reads_author_parents_and_decorations() {
        let tmp = TempDir::new().unwrap();
        let root = init_repo(tmp.path());
        commit_file(&root, "a.txt", "one\n", "second");
        git(&["-c", "tag.gpgSign=false", "tag", "v1.0"], &root);
        git(
            &["remote", "add", "origin", "https://example.com/r.git"],
            &root,
        );
        git(&["update-ref", "refs/remotes/origin/main", "HEAD"], &root);
        let common = git_common_dir(&root).unwrap();

        let log = commit_log_authored_checked(&common, 50).unwrap();

        assert_eq!(log.len(), 2);
        let (head, first) = (&log[0], &log[1]);
        assert_eq!(head.subject, "second");
        assert_eq!(head.parents, std::slice::from_ref(&first.id));
        assert!(first.parents.is_empty());
        assert_eq!(
            head.author,
            crate::identity::Author::new(Some("Test".into()), Some("test@example.com".into()))
        );
        let refs: Vec<(&str, RefKind)> = head
            .refs
            .iter()
            .map(|r| (r.name.as_str(), r.kind.clone()))
            .collect();
        for expected in [
            ("HEAD", RefKind::Head),
            ("main", RefKind::LocalBranch),
            ("origin/main", RefKind::RemoteBranch),
            ("v1.0", RefKind::Tag),
        ] {
            assert!(refs.contains(&expected), "{expected:?} in {refs:?}");
        }
        assert_eq!(commit_log_authored_checked(&common, 1).unwrap().len(), 1);
    }

    #[test]
    fn authored_commit_log_fails_only_when_git_does() {
        let tmp = TempDir::new().unwrap();
        let bogus = RepoId(tmp.path().join("nope/.git"));
        assert_eq!(
            commit_log_authored_checked(&bogus, 50),
            Err(LifecycleError::CommandFailed)
        );

        let root = init_repo(tmp.path().join("repo").as_path());
        // A repository whose log output encoding is Latin-1 writes the `ÿ` of
        // this subject as the lone byte 0xff, which is not UTF-8.
        git(&["config", "i18n.logOutputEncoding", "ISO-8859-1"], &root);
        commit_file(&root, "a.txt", "a\n", "not \u{ff} utf-8");
        let common = git_common_dir(&root).unwrap();
        let log = commit_log_authored_checked(&common, 50).expect("read lossily, not refused");
        assert_eq!(log[0].subject, "not \u{fffd} utf-8");
        assert_eq!(log.len(), 2);
    }

    #[test]
    fn commit_log_captures_merge_parents() {
        let tmp = TempDir::new().unwrap();
        let root = init_repo(tmp.path());
        commit_file(&root, "base.txt", "base\n", "base");
        git(&["checkout", "-b", "feature"], &root);
        commit_file(&root, "feat.txt", "feat\n", "feature work");
        git(&["checkout", "main"], &root);
        commit_file(&root, "main.txt", "main\n", "main work");
        // Force a merge commit even if fast-forward were possible.
        git(
            &["merge", "--no-ff", "feature", "-m", "merge feature"],
            &root,
        );
        let common = git_common_dir(&root).unwrap();

        let log = commit_log(&common, 50);
        let merge = log
            .iter()
            .find(|c| c.subject == "merge feature")
            .expect("merge commit present");
        assert_eq!(merge.parents.len(), 2, "merge has two parents: {merge:?}");
    }

    #[test]
    fn is_object_id_accepts_hex_and_rejects_options_and_refs() {
        // Abbreviated (7-char) and full (40-char) sha-1 are accepted, as is the
        // 4-char lower bound and the 64-char sha-256 upper bound.
        assert!(is_object_id("abc1234"));
        assert!(is_object_id("0123456789abcdef0123456789abcdef01234567"));
        assert!(is_object_id("abcd"));
        assert!(is_object_id(&"a".repeat(64)));

        // Option-shaped, symbolic, empty, too-short, over-length, and non-hex
        // refs are all rejected.
        assert!(!is_object_id("--output=x"));
        assert!(!is_object_id("HEAD"));
        assert!(!is_object_id(":/msg"));
        assert!(!is_object_id(""));
        assert!(!is_object_id("abc"));
        assert!(!is_object_id(&"a".repeat(65)));
        assert!(!is_object_id("zzzz"));
    }

    // -------------------------------------------------------------------
    // A commit's diff. The parsers and the stream consumer are covered over
    // byte fixtures; the reads over a few small real repositories, since
    // every mutant reruns them.
    // -------------------------------------------------------------------

    /// `git rev-parse <rev>` in `root`: a full commit id.
    fn rev_parse(root: &Path, rev: &str) -> String {
        let output = Command::new("git")
            .args(["rev-parse", rev])
            .current_dir(root)
            .output()
            .expect("git invocation");
        assert!(output.status.success(), "git rev-parse {rev} failed");
        String::from_utf8(output.stdout).unwrap().trim().to_string()
    }

    /// A text file as the file list gives it: `Withheld` until its patch is
    /// read, with mode `100644` on each side it exists on.
    fn listed(
        old_path: Option<&str>,
        new_path: Option<&str>,
        status: FileStatus,
        (additions, deletions): (u32, u32),
    ) -> DiffFile {
        DiffFile {
            old_path: old_path.map(str::to_string),
            new_path: new_path.map(str::to_string),
            old_mode: old_path.map(|_| "100644".to_string()),
            new_mode: new_path.map(|_| "100644".to_string()),
            status,
            additions: Some(additions),
            deletions: Some(deletions),
            content: DiffContent::Withheld,
        }
    }

    /// A modified text file of the list, named `path`.
    fn modified(path: &str) -> DiffFile {
        listed(Some(path), Some(path), FileStatus::Modified, (1, 1))
    }

    fn mode(file: DiffFile, old_mode: &str, new_mode: &str) -> DiffFile {
        DiffFile {
            old_mode: Some(old_mode.to_string()),
            new_mode: Some(new_mode.to_string()),
            ..file
        }
    }

    /// A content's lines, as each line's kind and text.
    fn lines(content: &DiffContent) -> Vec<(LineKind, &str)> {
        match content {
            DiffContent::Hunks { hunks } => hunks
                .iter()
                .flat_map(|hunk| &hunk.lines)
                .map(|line| (line.kind, line.text.as_str()))
                .collect(),
            other => panic!("expected hunks, got {other:?}"),
        }
    }

    #[test]
    fn commit_base_takes_the_first_parent_and_only_object_ids() {
        // A root commit is diffed alone, which `--root` takes against the
        // empty tree; a merge against its first parent alone.
        assert_eq!(
            parse_commit_base(b"c0ffee1\n").unwrap().revisions,
            ["c0ffee1"]
        );
        assert_eq!(
            parse_commit_base(b"c0ffee1 abc1234\n").unwrap().revisions,
            ["abc1234", "c0ffee1"]
        );
        assert_eq!(
            parse_commit_base(b"c0ffee1 abc1234 def5678\n")
                .unwrap()
                .revisions,
            ["abc1234", "c0ffee1"]
        );
        // `rev-list` prints nothing, and succeeds, for a tree's id.
        assert_eq!(parse_commit_base(b""), None);
        assert_eq!(parse_commit_base(b"HEAD\n"), None);
        assert_eq!(parse_commit_base(b"c0ffee1 --output=x\n"), None);
    }

    #[test]
    fn file_list_pairs_raw_and_numstat_records_by_position() {
        let output = b":000000 100644 0000000 aaaaaaa A\0src/added.rs\0\
                       :100644 100644 bbbbbbb ccccccc M\0src/edited.rs\0\
                       :100644 000000 ddddddd 0000000 D\0src/gone.rs\0\
                       :100644 100644 eeeeeee fffffff R093\0src/old.ts\0src/new.ts\0\
                       :100644 100644 1234567 1234567 C100\0lib/a.rs\0lib/b.rs\0\
                       3\t0\tsrc/added.rs\0\
                       5\t2\tsrc/edited.rs\0\
                       0\t4\tsrc/gone.rs\0\
                       2\t1\t\0src/old.ts\0src/new.ts\0\
                       0\t0\t\0lib/a.rs\0lib/b.rs\0";
        assert_eq!(
            parse_file_list(output),
            Some(vec![
                listed(None, Some("src/added.rs"), FileStatus::Added, (3, 0)),
                listed(
                    Some("src/edited.rs"),
                    Some("src/edited.rs"),
                    FileStatus::Modified,
                    (5, 2)
                ),
                listed(Some("src/gone.rs"), None, FileStatus::Deleted, (0, 4)),
                listed(
                    Some("src/old.ts"),
                    Some("src/new.ts"),
                    FileStatus::Renamed {
                        similarity: Some(93)
                    },
                    (2, 1)
                ),
                listed(
                    Some("lib/a.rs"),
                    Some("lib/b.rs"),
                    FileStatus::Copied {
                        similarity: Some(100)
                    },
                    (0, 0)
                ),
            ])
        );
        assert_eq!(parse_file_list(b""), Some(Vec::new()), "no change");
    }

    #[test]
    fn file_list_reads_type_and_mode_changes_binaries_and_submodules() {
        let output = b":100644 120000 aaaaaaa bbbbbbb T\0bin/tool\0\
                       :100644 100755 ccccccc ccccccc M\0run.sh\0\
                       :100644 100755 ddddddd eeeeeee M\0build.sh\0\
                       :100644 100644 fffffff 1234567 M\0logo.png\0\
                       :160000 160000 abcdef0 0fedcba M\0vendor/lib\0\
                       1\t1\tbin/tool\0\
                       0\t0\trun.sh\0\
                       1\t1\tbuild.sh\0\
                       -\t-\tlogo.png\0\
                       1\t1\tvendor/lib\0";
        assert_eq!(
            parse_file_list(output),
            Some(vec![
                mode(
                    listed(
                        Some("bin/tool"),
                        Some("bin/tool"),
                        FileStatus::TypeChanged,
                        (1, 1)
                    ),
                    "100644",
                    "120000"
                ),
                // Equal object ids: the mode alone changed.
                mode(
                    listed(
                        Some("run.sh"),
                        Some("run.sh"),
                        FileStatus::ModeChanged,
                        (0, 0)
                    ),
                    "100644",
                    "100755"
                ),
                mode(
                    listed(
                        Some("build.sh"),
                        Some("build.sh"),
                        FileStatus::Modified,
                        (1, 1)
                    ),
                    "100644",
                    "100755"
                ),
                DiffFile {
                    additions: None,
                    deletions: None,
                    content: DiffContent::Binary,
                    ..modified("logo.png")
                },
                mode(modified("vendor/lib"), "160000", "160000"),
            ])
        );
    }

    #[test]
    fn file_list_reads_every_path_verbatim() {
        // `-z` quotes nothing, so spaces, tabs and newlines are the path's
        // own, and a field that starts with `:` after a record is a path.
        let output = b":000000 100644 0000000 aaaaaaa A\0my notes.md\0\
                       :000000 100644 0000000 bbbbbbb A\0a\tb.txt\0\
                       :000000 100644 0000000 ccccccc A\0n\nl.txt\0\
                       :000000 100644 0000000 ddddddd A\0docs/caf\xc3\xa9.md\0\
                       :000000 100644 0000000 eeeeeee A\0:colon.txt\0\
                       :100644 100644 fffffff 1234567 R090\0old name.txt\0new\tname.txt\0\
                       1\t0\tmy notes.md\0\
                       1\t0\ta\tb.txt\0\
                       1\t0\tn\nl.txt\0\
                       1\t0\tdocs/caf\xc3\xa9.md\0\
                       1\t0\t:colon.txt\0\
                       1\t1\t\0old name.txt\0new\tname.txt\0";
        let files = parse_file_list(output).unwrap();
        let paths: Vec<(Option<&str>, Option<&str>)> = files
            .iter()
            .map(|file| (file.old_path.as_deref(), file.new_path.as_deref()))
            .collect();
        assert_eq!(
            paths,
            [
                (None, Some("my notes.md")),
                (None, Some("a\tb.txt")),
                (None, Some("n\nl.txt")),
                (None, Some("docs/caf\u{e9}.md")),
                (None, Some(":colon.txt")),
                (Some("old name.txt"), Some("new\tname.txt")),
            ]
        );
    }

    /// `diff-view`: *A non-UTF-8 path affects only itself*.
    #[test]
    fn file_list_decodes_a_non_utf8_path_on_its_own() {
        let output = b":000000 100644 0000000 aaaaaaa A\0a.txt\0\
                       :000000 100644 0000000 bbbbbbb A\0caf\xe9.txt\0\
                       :000000 100644 0000000 ccccccc A\0z.txt\0\
                       1\t0\ta.txt\0\
                       1\t0\tcaf\xe9.txt\0\
                       1\t0\tz.txt\0";
        let paths: Vec<Option<String>> = parse_file_list(output)
            .unwrap()
            .into_iter()
            .map(|file| file.new_path)
            .collect();
        assert_eq!(
            paths,
            [
                Some("a.txt".to_string()),
                Some("caf\u{fffd}.txt".to_string()),
                Some("z.txt".to_string()),
            ]
        );
    }

    #[test]
    fn file_list_is_none_when_malformed() {
        // A status git does not write for a two-tree diff.
        assert_eq!(
            parse_file_list(
                b":100644 100644 aaaaaaa bbbbbbb X\0a.txt\0\
                              1\t1\ta.txt\0"
            ),
            None
        );
        // A raw record whose numstat record is missing.
        assert_eq!(
            parse_file_list(b":100644 100644 aaaaaaa bbbbbbb M\0a.txt\0"),
            None
        );
    }

    // ------------------------------------------- the streamed patch consumer

    /// One modified file's section of `diff-tree --patch` output, changing its
    /// one line.
    fn modified_section(path: &str) -> Vec<u8> {
        format!(
            "diff --git a/{path} b/{path}\nindex 1111111..2222222 100644\n\
             --- a/{path}\n+++ b/{path}\n@@ -1 +1 @@\n-old {path}\n+new {path}\n"
        )
        .into_bytes()
    }

    /// A deleted file's section, its one removed line padded so the section
    /// is exactly `bytes` long.
    fn section_of_size(path: &str, bytes: usize) -> Vec<u8> {
        let mut section = format!(
            "diff --git a/{path} b/{path}\ndeleted file mode 100644\n\
             index 1111111..0000000\n--- a/{path}\n+++ /dev/null\n@@ -1 +0,0 @@\n-"
        )
        .into_bytes();
        assert!(section.len() < bytes, "{bytes} bytes cannot hold a section");
        section.resize(bytes - 1, b'x');
        section.push(b'\n');
        section
    }

    /// The content a section keeps when it is read alone.
    fn parsed(section: &[u8]) -> DiffContent {
        parse_diff(section).remove(0).content
    }

    /// Runs [`consume_patch`] over `stream`, through a reader that advances by
    /// exactly what it hands out: also returns how many bytes it took.
    fn consume(
        stream: &[u8],
        files: &[DiffFile],
        eager: &[bool],
    ) -> (Consumed<Vec<DiffContent>>, usize) {
        let mut rest = stream;
        let read = consume_patch(&mut rest, files, eager);
        (read, stream.len() - rest.len())
    }

    #[test]
    fn patch_read_keeps_eager_sections_and_discards_withheld_ones() {
        let binary = b"diff --git a/logo.png b/logo.png\n\
                       index 1111111..2222222 100644\n\
                       Binary files a/logo.png and b/logo.png differ\n";
        let sections = [
            modified_section("a.txt"),
            modified_section("b.txt"),
            binary.to_vec(),
            modified_section("c.txt"),
        ];
        let files = [
            modified("a.txt"),
            modified("b.txt"),
            DiffFile {
                additions: None,
                deletions: None,
                content: DiffContent::Binary,
                ..modified("logo.png")
            },
            modified("c.txt"),
        ];
        let stream = sections.concat();

        let (read, taken) = consume(&stream, &files, &[true, false, false, true]);
        assert_eq!(
            read.value,
            [
                parsed(&sections[0]),
                DiffContent::Withheld,
                DiffContent::Binary,
                parsed(&sections[3]),
            ]
        );
        // The last eager file is the last file: it is complete at the end.
        assert!(!read.stopped);
        assert_eq!(taken, stream.len());
    }

    #[test]
    fn patch_read_stops_after_the_last_eager_file() {
        let sections = [
            modified_section("a.txt"),
            modified_section("b.txt"),
            modified_section("c.txt"),
        ];
        let files = [modified("a.txt"), modified("b.txt"), modified("c.txt")];

        let (read, taken) = consume(&sections.concat(), &files, &[true, false, false]);
        assert_eq!(
            read.value,
            [
                parsed(&sections[0]),
                DiffContent::Withheld,
                DiffContent::Withheld,
            ]
        );
        assert!(read.stopped);
        // The next file's `diff --git` line completes the last eager one, and
        // nothing after it is read.
        assert_eq!(
            taken,
            sections[0].len() + "diff --git a/b.txt b/b.txt\n".len()
        );
    }

    #[test]
    fn patch_read_withholds_a_file_past_64_kib_and_reads_on() {
        let sections = [
            section_of_size("over.txt", FILE_PATCH_BYTES_LIMIT + 1),
            section_of_size("at.txt", FILE_PATCH_BYTES_LIMIT),
            modified_section("small.txt"),
        ];
        let files = [
            modified("over.txt"),
            modified("at.txt"),
            modified("small.txt"),
        ];

        let (read, _) = consume(&sections.concat(), &files, &[true; 3]);
        assert_eq!(
            read.value,
            [
                DiffContent::Withheld,
                parsed(&sections[1]),
                parsed(&sections[2]),
            ]
        );
        assert!(!read.stopped);
    }

    /// `diff-view`: *The eager files' text stops at 1 MiB*.
    #[test]
    fn patch_read_stops_once_the_eager_text_reaches_1_mib() {
        // Sixteen files of 64 KiB each reach exactly 1 MiB.
        let mut sections: Vec<Vec<u8>> = (0..16)
            .map(|n| section_of_size(&format!("f{n:02}"), FILE_PATCH_BYTES_LIMIT))
            .collect();
        sections.push(modified_section("f16"));
        sections.push(modified_section("f17"));
        let files: Vec<DiffFile> = (0..18).map(|n| modified(&format!("f{n:02}"))).collect();

        let (read, taken) = consume(&sections.concat(), &files, &[true; 18]);
        let mut expected: Vec<DiffContent> = sections[..16].iter().map(|s| parsed(s)).collect();
        expected.extend([DiffContent::Withheld, DiffContent::Withheld]);
        assert_eq!(read.value, expected);
        assert!(read.stopped);
        assert_eq!(
            taken,
            16 * FILE_PATCH_BYTES_LIMIT + "diff --git a/f16 b/f16\n".len()
        );
        assert_eq!(16 * FILE_PATCH_BYTES_LIMIT, EAGER_PATCH_BYTES_LIMIT);
    }

    /// `diff-view`: *A read gives up at 8 MiB*.
    #[test]
    fn patch_read_gives_up_at_8_mib() {
        // A file the line rule withheld still streams past, and counts.
        let sections = [
            section_of_size("huge.txt", STREAMED_READ_BYTES_LIMIT + 1024),
            modified_section("after.txt"),
        ];
        let files = [modified("huge.txt"), modified("after.txt")];

        let (read, taken) = consume(&sections.concat(), &files, &[false, true]);
        assert_eq!(read.value, [DiffContent::Withheld, DiffContent::Withheld]);
        assert!(read.stopped);
        // The limit falls inside the huge file's one long line.
        assert_eq!(taken, STREAMED_READ_BYTES_LIMIT);
    }

    /// git writes a type change as a deletion section followed by a creation
    /// section, where the file list has one `T` record.
    const TYPE_CHANGE: &[u8] = br#"diff --git a/tool b/tool
deleted file mode 100755
index 1111111..0000000
--- a/tool
+++ /dev/null
@@ -1 +0,0 @@
-#!/bin/sh
diff --git a/tool b/tool
new file mode 120000
index 0000000..2222222
--- /dev/null
+++ b/tool
@@ -0,0 +1 @@
+target
\ No newline at end of file
"#;

    #[test]
    fn patch_read_pairs_files_after_a_type_change_with_their_own_records() {
        let after = modified_section("z.txt");
        let stream = [TYPE_CHANGE, &after].concat();
        let files = [
            mode(
                listed(Some("tool"), Some("tool"), FileStatus::TypeChanged, (1, 1)),
                "100755",
                "120000",
            ),
            modified("z.txt"),
        ];

        let (read, _) = consume(&stream, &files, &[true, true]);
        assert_eq!(
            lines(&read.value[0]),
            [
                (LineKind::Removed, "#!/bin/sh"),
                (LineKind::Added, "target")
            ]
        );
        assert_eq!(read.value[1], parsed(&after));

        let (read, _) = consume(&stream, &files, &[false, true]);
        assert_eq!(read.value, [DiffContent::Withheld, parsed(&after)]);
    }

    /// The spans `parse_diff_with_spans` reports are the text this reader
    /// measures: over the same sections, a caller budgeting files already in
    /// memory by their spans decides as the streamed read does, a type
    /// change's two sections included.
    #[test]
    fn patch_read_and_the_spans_measure_files_alike() {
        let sections = [
            section_of_size("over.txt", FILE_PATCH_BYTES_LIMIT + 1),
            section_of_size("at.txt", FILE_PATCH_BYTES_LIMIT),
            TYPE_CHANGE.to_vec(),
        ];
        let stream = sections.concat();
        let parsed = parse_diff_with_spans(&stream);
        assert_eq!(
            parsed
                .iter()
                .map(SpannedFile::patch_bytes)
                .collect::<Vec<_>>(),
            sections.iter().map(Vec::len).collect::<Vec<_>>()
        );

        // The list a streamed read pairs its sections with: the same files,
        // their content not yet read.
        let listed: Vec<DiffFile> = parsed
            .iter()
            .map(|parsed| DiffFile {
                content: DiffContent::Withheld,
                ..parsed.file.clone()
            })
            .collect();
        let (read, _) = consume(&stream, &listed, &[true; 3]);

        let eager = eager_files(parsed.iter().map(|parsed| {
            Some(PatchSize {
                changed_lines: parsed.file.additions.unwrap() + parsed.file.deletions.unwrap(),
                bytes: parsed.patch_bytes(),
            })
        }));
        let in_memory: Vec<DiffContent> = withhold_files(
            parsed.into_iter().map(|parsed| parsed.file).collect(),
            &eager,
        )
        .into_iter()
        .map(|file| file.content)
        .collect();
        assert_eq!(read.value, in_memory);
        assert_eq!(read.value[0], DiffContent::Withheld);
        assert_eq!(lines(&read.value[2]).len(), 2, "both sections' hunks");
    }

    // ------------------------------------------------------ the one-file read

    #[test]
    fn one_file_read_stops_one_byte_past_the_ceiling() {
        let at = vec![b'x'; REQUESTED_FILE_BYTES_LIMIT];
        let read = consume_capped(&at[..]);
        assert!(!read.stopped);
        assert_eq!(read.value.len(), REQUESTED_FILE_BYTES_LIMIT);

        let past = vec![b'x'; REQUESTED_FILE_BYTES_LIMIT + 100];
        let mut rest = &past[..];
        let read = consume_capped(&mut rest);
        assert!(read.stopped);
        assert_eq!(past.len() - rest.len(), REQUESTED_FILE_BYTES_LIMIT + 1);
    }

    #[test]
    fn one_file_read_returns_the_file_at_its_key_path() {
        // A literal pathspec for `x` also matches the files of a directory
        // `x/` that replaced it.
        let text = [
            section_of_size("x", 1_000),
            b"diff --git a/x/a b/x/a\nnew file mode 100644\n\
              index 0000000..1111111\n--- /dev/null\n+++ b/x/a\n@@ -0,0 +1 @@\n+a\n"
                .to_vec(),
        ]
        .concat();

        let deleted = requested_file(&text, false, "x").unwrap();
        assert_eq!(deleted.status, FileStatus::Deleted);
        assert_eq!(deleted.content, parsed(&text[..1_000]));
        let added = requested_file(&text, false, "x/a").unwrap();
        assert_eq!(lines(&added.content), [(LineKind::Added, "a")]);
        assert_eq!(
            requested_file(&text, false, "y"),
            Err(CommitReadError::NoSuchFile)
        );

        // Past the ceiling the file keeps its header's status, paths and
        // modes, and nothing the cut-off text says about its lines.
        assert_eq!(
            requested_file(&text, true, "x"),
            Ok(DiffFile {
                additions: None,
                deletions: None,
                content: DiffContent::TooLarge,
                ..deleted
            })
        );
    }

    // --------------------------------------------- over real repositories

    #[test]
    fn commit_reads_list_a_root_commit_and_follow_a_rename() {
        let tmp = TempDir::new().unwrap();
        let root = init_unborn_repo(tmp.path());
        // The plumbing ignores both, so hunks keep three lines of context.
        git(&["config", "diff.context", "10"], &root);
        git(&["config", "diff.algorithm", "patience"], &root);
        let forty: String = (1..=40).map(|n| format!("line {n}\n")).collect();
        fs::create_dir_all(root.join("src")).unwrap();
        fs::create_dir_all(root.join("pages")).unwrap();
        fs::write(root.join("README.md"), "# readme\n").unwrap();
        fs::write(root.join("src/old.ts"), &forty).unwrap();
        fs::write(root.join("pages/[id].tsx"), "id\n").unwrap();
        fs::write(root.join("pages/i.tsx"), "i\n").unwrap();
        git(&["add", "-A"], &root);
        git(&["commit", "-m", "root"], &root);
        let first = rev_parse(&root, "HEAD");
        git(&["mv", "src/old.ts", "src/new.ts"], &root);
        let edited = forty
            .replace("line 10\n", "line ten\n")
            .replace("line 30\n", "line thirty\n");
        fs::write(root.join("src/new.ts"), edited).unwrap();
        fs::write(root.join("pages/[id].tsx"), "ID\n").unwrap();
        fs::write(root.join("pages/i.tsx"), "I\n").unwrap();
        git(&["add", "-A"], &root);
        git(&["commit", "-m", "rename"], &root);
        let second = rev_parse(&root, "HEAD");
        let common = git_common_dir(&root).unwrap();

        // A root commit is diffed against the empty tree.
        let base = commit_base(&common, &first).unwrap();
        assert_eq!(base.revisions, [first.as_str()]);
        assert_eq!(
            commit_file_list(&common, &base).unwrap(),
            [
                listed(None, Some("README.md"), FileStatus::Added, (1, 0)),
                listed(None, Some("pages/[id].tsx"), FileStatus::Added, (1, 0)),
                listed(None, Some("pages/i.tsx"), FileStatus::Added, (1, 0)),
                listed(None, Some("src/old.ts"), FileStatus::Added, (40, 0)),
            ]
        );

        // A forty-line file renamed with two lines changed is one record.
        let base = commit_base(&common, &second).unwrap();
        assert_eq!(base.revisions, [first, second]);
        let files = commit_file_list(&common, &base).unwrap();
        let rename = listed(
            Some("src/old.ts"),
            Some("src/new.ts"),
            FileStatus::Renamed {
                similarity: Some(93),
            },
            (2, 2),
        );
        assert_eq!(
            files,
            [
                modified("pages/[id].tsx"),
                modified("pages/i.tsx"),
                rename.clone()
            ]
        );
        let contents = commit_patch(&common, &base, &files, &[true; 3]).unwrap();
        let DiffContent::Hunks { hunks } = &contents[2] else {
            panic!("the rename has hunks: {:?}", contents[2]);
        };
        let ranges: Vec<(u32, u32, u32, u32)> = hunks
            .iter()
            .map(|hunk| {
                (
                    hunk.old_start,
                    hunk.old_lines,
                    hunk.new_start,
                    hunk.new_lines,
                )
            })
            .collect();
        assert_eq!(ranges, [(7, 7, 7, 7), (27, 7, 27, 7)]);
        let changed: Vec<(LineKind, &str)> = lines(&contents[2])
            .into_iter()
            .filter(|(kind, _)| *kind != LineKind::Context)
            .collect();
        assert_eq!(
            changed,
            [
                (LineKind::Removed, "line 10"),
                (LineKind::Added, "line ten"),
                (LineKind::Removed, "line 30"),
                (LineKind::Added, "line thirty"),
            ]
        );

        // Loaded alone by both of its paths, it is still one renamed file.
        assert_eq!(
            commit_file_diff(&common, &base, "src/new.ts", Some("src/old.ts")),
            Ok(DiffFile {
                content: contents[2].clone(),
                ..rename
            })
        );

        // As a literal pathspec, `pages/[id].tsx` does not also match
        // `pages/i.tsx`.
        invocation_log::enable();
        let mark = invocation_log::mark();
        let loaded = commit_file_diff(&common, &base, "pages/[id].tsx", None).unwrap();
        assert_eq!(loaded.new_path.as_deref(), Some("pages/[id].tsx"));
        assert_eq!(loaded.content, contents[0]);
        let reads: Vec<Vec<String>> = invocation_log::recorded_since(mark)
            .into_iter()
            .filter(|invocation| invocation.anchor == common.0)
            .map(|invocation| invocation.args)
            .collect();
        assert_eq!(reads.len(), 1, "{reads:?}");
        assert!(
            reads[0].ends_with(&["--".to_string(), ":(literal)pages/[id].tsx".to_string()]),
            "{reads:?}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn commit_reads_fold_a_type_change_into_one_file() {
        let tmp = TempDir::new().unwrap();
        let root = init_repo(tmp.path());
        commit_file(&root, "config", "hello\n", "add config");
        fs::remove_file(root.join("config")).unwrap();
        std::os::unix::fs::symlink("target", root.join("config")).unwrap();
        git(&["add", "-A"], &root);
        git(&["commit", "-m", "link config"], &root);
        let common = git_common_dir(&root).unwrap();
        let base = commit_base(&common, &rev_parse(&root, "HEAD")).unwrap();

        let files = commit_file_list(&common, &base).unwrap();
        let type_change = mode(
            listed(
                Some("config"),
                Some("config"),
                FileStatus::TypeChanged,
                (1, 1),
            ),
            "100644",
            "120000",
        );
        assert_eq!(files, std::slice::from_ref(&type_change));
        let contents = commit_patch(&common, &base, &files, &[true]).unwrap();
        assert_eq!(
            lines(&contents[0]),
            [(LineKind::Removed, "hello"), (LineKind::Added, "target")]
        );
        assert_eq!(
            commit_file_diff(&common, &base, "config", None),
            Ok(DiffFile {
                content: contents[0].clone(),
                ..type_change
            })
        );
    }

    #[test]
    fn commit_reads_diff_a_merge_against_its_first_parent() {
        let tmp = TempDir::new().unwrap();
        let root = init_repo(tmp.path());
        commit_file(&root, "shared.txt", "base\n", "base");
        git(&["checkout", "-b", "feature"], &root);
        commit_file(&root, "feature.txt", "feature\n", "feature work");
        git(&["checkout", "main"], &root);
        commit_file(&root, "main.txt", "main\n", "main work");
        git(&["merge", "--no-ff", "--no-commit", "feature"], &root);
        // A change made in the merge itself, as resolving a conflict is.
        fs::write(root.join("shared.txt"), "resolved\n").unwrap();
        git(&["commit", "-am", "merge feature"], &root);
        let first_parent = rev_parse(&root, "HEAD^1");
        let merge = rev_parse(&root, "HEAD");
        let common = git_common_dir(&root).unwrap();

        let base = commit_base(&common, &merge).unwrap();
        assert_eq!(base.revisions, [first_parent, merge]);
        // Every file that differs from the first parent, not only the one a
        // combined diff would show; `main.txt` is the first parent's own.
        assert_eq!(
            commit_file_list(&common, &base).unwrap(),
            [
                listed(None, Some("feature.txt"), FileStatus::Added, (1, 0)),
                modified("shared.txt"),
            ]
        );
        let loaded = commit_file_diff(&common, &base, "shared.txt", None).unwrap();
        assert_eq!(
            lines(&loaded.content),
            [(LineKind::Removed, "base"), (LineKind::Added, "resolved")]
        );
    }

    /// `commit-graph`: *A file in another encoding does not blank the commit*.
    #[test]
    fn commit_reads_decode_another_encoding_in_its_own_file_only() {
        let tmp = TempDir::new().unwrap();
        let root = init_repo(tmp.path());
        fs::create_dir_all(root.join("docs")).unwrap();
        fs::write(root.join("docs/caf\u{e9}.md"), "caf\u{e9}\n").unwrap();
        fs::write(root.join("docs/latin1.txt"), b"caf\xe9\n").unwrap();
        fs::write(root.join("docs/zed.md"), "z\u{e9}d\n").unwrap();
        git(&["add", "-A"], &root);
        git(&["commit", "-m", "encodings"], &root);
        let common = git_common_dir(&root).unwrap();
        let base = commit_base(&common, &rev_parse(&root, "HEAD")).unwrap();

        let files = commit_file_list(&common, &base).unwrap();
        let paths: Vec<Option<&str>> = files.iter().map(|f| f.new_path.as_deref()).collect();
        assert_eq!(
            paths,
            [
                Some("docs/caf\u{e9}.md"),
                Some("docs/latin1.txt"),
                Some("docs/zed.md")
            ]
        );
        let contents = commit_patch(&common, &base, &files, &[true; 3]).unwrap();
        let texts: Vec<Vec<(LineKind, &str)>> = contents.iter().map(lines).collect();
        assert_eq!(
            texts,
            [
                [(LineKind::Added, "caf\u{e9}")],
                [(LineKind::Added, "caf\u{fffd}")],
                [(LineKind::Added, "z\u{e9}d")],
            ]
        );
        // Loaded alone, the file is named from its patch header, which git
        // C-quotes, and still answers to the path the list gave verbatim.
        assert_eq!(
            commit_file_diff(&common, &base, "docs/caf\u{e9}.md", None).map(|file| file.content),
            Ok(contents[0].clone())
        );
    }

    #[test]
    fn commit_reads_of_an_option_shaped_reference_write_no_file_and_are_inert() {
        let tmp = TempDir::new().unwrap();
        let root = init_repo(tmp.path());
        commit_file(&root, "a.txt", "hello world\n", "add a");
        let common = git_common_dir(&root).unwrap();

        // Without `--end-of-options` a reference of `--output=<path>` makes git
        // write the diff to that path (arbitrary file create/overwrite). The
        // terminator forces git to parse it as a (bogus) revision instead.
        let evil = tmp.path().join("pwned.txt");
        let reference = format!("--output={}", evil.display());
        assert_eq!(
            commit_base(&common, &reference),
            Err(CommitReadError::CommandFailed)
        );
        // Only `commit_base` makes a base; built here, it reaches every read.
        let base = CommitBase {
            revisions: vec![reference],
        };
        let files = [listed(None, Some("a.txt"), FileStatus::Added, (1, 0))];
        assert_eq!(
            commit_file_list(&common, &base),
            Err(CommitReadError::CommandFailed)
        );
        assert_eq!(
            commit_patch(&common, &base, &files, &[true]),
            Err(CommitReadError::CommandFailed)
        );
        assert_eq!(
            commit_file_diff(&common, &base, "a.txt", None),
            Err(CommitReadError::CommandFailed)
        );
        assert!(
            !evil.exists(),
            "option injection wrote a file: {}",
            evil.display()
        );
        // With no eager file the patch read spawns nothing, so not even this
        // base fails it.
        assert_eq!(
            commit_patch(&common, &base, &files, &[false]),
            Ok(vec![DiffContent::Withheld])
        );
    }

    #[test]
    fn commit_reads_resolve_a_full_and_an_abbreviated_sha() {
        let tmp = TempDir::new().unwrap();
        let root = init_repo(tmp.path());
        commit_file(&root, "a.txt", "hello world\n", "add a");
        let common = git_common_dir(&root).unwrap();
        let head = rev_parse(&root, "HEAD");

        // An abbreviated sha resolves past `--end-of-options` to the same
        // base, of full ids, so every later read is the same.
        let base = commit_base(&common, &head).unwrap();
        assert_eq!(commit_base(&common, &head[..7]), Ok(base.clone()));
        let files = commit_file_list(&common, &base).unwrap();
        assert_eq!(
            files,
            [listed(None, Some("a.txt"), FileStatus::Added, (1, 0))]
        );
        let contents = commit_patch(&common, &base, &files, &[true]).unwrap();
        assert_eq!(lines(&contents[0]), [(LineKind::Added, "hello world")]);
        assert_eq!(
            commit_file_diff(&common, &base, "a.txt", None).map(|file| file.content),
            Ok(contents[0].clone())
        );
        // A path that matches nothing, as one decoded lossily from bytes that
        // were not UTF-8 does, is an error rather than an empty file.
        assert_eq!(
            commit_file_diff(&common, &base, "caf\u{fffd}.txt", None),
            Err(CommitReadError::NoSuchFile)
        );
    }

    /// The arguments of every `git` invocation against `common` since `mark`.
    fn reads_since(mark: usize, common: &RepoId) -> Vec<Vec<String>> {
        invocation_log::recorded_since(mark)
            .into_iter()
            .filter(|invocation| invocation.anchor == common.0)
            .map(|invocation| invocation.args)
            .collect()
    }

    /// `len` bytes that git calls binary, varied by `seed`.
    fn binary(len: usize, seed: u8) -> Vec<u8> {
        (0..len)
            .map(|n| {
                if n % 97 == 0 {
                    0
                } else {
                    (n as u8).wrapping_mul(31) ^ seed
                }
            })
            .collect()
    }

    fn commit_bytes(root: &Path, name: &str, bytes: &[u8], message: &str) -> String {
        if let Some(parent) = Path::new(name).parent() {
            fs::create_dir_all(root.join(parent)).unwrap();
        }
        fs::write(root.join(name), bytes).unwrap();
        git(&["add", "-A"], root);
        git(&["commit", "-m", message], root);
        rev_parse(root, "HEAD")
    }

    fn blobs(old: BlobSide, new: BlobSide) -> Result<FileBlobs, CommitReadError> {
        Ok(FileBlobs { old, new })
    }

    /// `commit-graph`: *An image file reads its versions near the view*, *A
    /// root commit's image has no old side*, *A renamed image is read by both
    /// paths*.
    #[test]
    fn image_reads_take_both_versions_by_object_id() {
        let tmp = TempDir::new().unwrap();
        let root = init_unborn_repo(tmp.path());
        let (a, b, c) = (binary(2_000, 1), binary(2_000, 2), binary(900, 3));
        let first = commit_bytes(&root, "icons/app.png", &a, "root");
        let common = git_common_dir(&root).unwrap();

        // A root commit's image has no old side.
        assert_eq!(
            commit_file_blobs(&common, &first, "icons/app.png", None),
            blobs(BlobSide::Absent, BlobSide::Bytes(a.clone()))
        );

        fs::write(root.join("icons/app.png"), &b).unwrap();
        let second = commit_bytes(&root, "icons/new.png", &c, "modify and add");

        // A modified image: four processes, and none of them names a path
        // but the diff-tree's literal pathspecs.
        invocation_log::enable();
        let mark = invocation_log::mark();
        assert_eq!(
            commit_file_blobs(&common, &second, "icons/app.png", None),
            blobs(BlobSide::Bytes(a.clone()), BlobSide::Bytes(b.clone()))
        );
        let reads = reads_since(mark, &common);
        assert_eq!(reads.len(), 4, "{reads:?}");
        assert_eq!(reads[0][..2], ["rev-list", "--parents"]);
        assert_eq!(reads[1][0], "diff-tree");
        assert!(
            reads[1].ends_with(&["--".to_string(), ":(literal)icons/app.png".to_string()]),
            "{reads:?}"
        );
        assert_eq!(reads[2], ["cat-file", "--batch-check"]);
        assert_eq!(reads[3], ["cat-file", "--batch"]);

        // An image added in a later commit.
        assert_eq!(
            commit_file_blobs(&common, &second, "icons/new.png", None),
            blobs(BlobSide::Absent, BlobSide::Bytes(c.clone()))
        );

        // A deleted image, and a renamed one whose pixels changed.
        fs::remove_file(root.join("icons/new.png")).unwrap();
        fs::create_dir_all(root.join("img")).unwrap();
        git(&["mv", "icons/app.png", "img/b.png"], &root);
        let mut d = b.clone();
        d[500] ^= 0xff;
        let third = commit_bytes(&root, "img/b.png", &d, "delete and rename");
        assert_eq!(
            commit_file_blobs(&common, &third, "icons/new.png", None),
            blobs(BlobSide::Bytes(c), BlobSide::Absent)
        );
        assert_eq!(
            commit_file_blobs(&common, &third, "img/b.png", Some("icons/app.png")),
            blobs(BlobSide::Bytes(b), BlobSide::Bytes(d))
        );

        // A path the commit did not change.
        assert_eq!(
            commit_file_blobs(&common, &third, "icons/other.png", None),
            Err(CommitReadError::NoSuchFile)
        );
    }

    #[test]
    fn image_reads_diff_a_merge_against_its_first_parent() {
        let tmp = TempDir::new().unwrap();
        let root = init_repo(tmp.path());
        let (base, side, resolved) = (binary(300, 1), binary(300, 2), binary(300, 3));
        commit_bytes(&root, "shared.png", &base, "base");
        git(&["checkout", "-b", "feature"], &root);
        commit_bytes(&root, "feature.png", &side, "feature work");
        git(&["checkout", "main"], &root);
        commit_bytes(&root, "main.png", &side, "main work");
        git(&["merge", "--no-ff", "--no-commit", "feature"], &root);
        let merge = commit_bytes(&root, "shared.png", &resolved, "merge feature");
        let common = git_common_dir(&root).unwrap();

        assert_eq!(
            commit_file_blobs(&common, &merge, "shared.png", None),
            blobs(BlobSide::Bytes(base), BlobSide::Bytes(resolved))
        );
        // The first parent lacks the feature's image.
        assert_eq!(
            commit_file_blobs(&common, &merge, "feature.png", None),
            blobs(BlobSide::Absent, BlobSide::Bytes(side))
        );
    }

    #[test]
    fn an_image_read_of_a_pattern_path_reads_only_itself() {
        let tmp = TempDir::new().unwrap();
        let root = init_repo(tmp.path());
        fs::create_dir_all(root.join("pages")).unwrap();
        fs::write(root.join("pages/i.png"), binary(64, 1)).unwrap();
        let sha = commit_bytes(&root, "pages/[id].png", &binary(64, 2), "two pages");
        let common = git_common_dir(&root).unwrap();

        invocation_log::enable();
        let mark = invocation_log::mark();
        assert_eq!(
            commit_file_blobs(&common, &sha, "pages/[id].png", None),
            blobs(BlobSide::Absent, BlobSide::Bytes(binary(64, 2)))
        );
        let reads = reads_since(mark, &common);
        assert!(
            reads[1].ends_with(&["--".to_string(), ":(literal)pages/[id].png".to_string()]),
            "{reads:?}"
        );
    }

    /// `commit-graph`: *An oversized image is refused unread*.
    #[test]
    fn an_image_side_past_the_ceiling_is_read_by_its_size_alone() {
        let tmp = TempDir::new().unwrap();
        let root = init_repo(tmp.path());
        let limit = REQUESTED_FILE_BYTES_LIMIT;
        let at = commit_bytes(&root, "assets/huge.png", &vec![7; limit], "at the ceiling");
        let past = commit_bytes(&root, "assets/huge.png", &vec![8; limit + 1], "past it");
        let further = commit_bytes(&root, "assets/huge.png", &vec![9; limit + 2], "further");
        let common = git_common_dir(&root).unwrap();
        let summary = |read: Result<FileBlobs, CommitReadError>| {
            let side = |side: BlobSide| match side {
                BlobSide::Absent => "absent".to_string(),
                BlobSide::TooLarge { size } => format!("too large: {size}"),
                BlobSide::Bytes(bytes) => format!("{} bytes of {}", bytes.len(), bytes[0]),
            };
            let read = read.unwrap();
            (side(read.old), side(read.new))
        };

        assert_eq!(
            summary(commit_file_blobs(&common, &at, "assets/huge.png", None)),
            ("absent".to_string(), format!("{limit} bytes of 7"))
        );
        assert_eq!(
            summary(commit_file_blobs(&common, &past, "assets/huge.png", None)),
            (
                format!("{limit} bytes of 7"),
                format!("too large: {}", limit + 1)
            )
        );

        // With no side within the ceiling, no bytes are read at all.
        invocation_log::enable();
        let mark = invocation_log::mark();
        assert_eq!(
            summary(commit_file_blobs(
                &common,
                &further,
                "assets/huge.png",
                None
            )),
            (
                format!("too large: {}", limit + 1),
                format!("too large: {}", limit + 2)
            )
        );
        let reads = reads_since(mark, &common);
        assert_eq!(reads.len(), 3, "{reads:?}");
        assert_eq!(reads[2], ["cat-file", "--batch-check"]);
    }

    #[test]
    fn an_image_read_refuses_a_malformed_reference_before_git_runs() {
        let tmp = TempDir::new().unwrap();
        let root = init_repo(tmp.path());
        let sha = commit_bytes(&root, "a.png", &binary(64, 1), "add a");
        let common = git_common_dir(&root).unwrap();

        invocation_log::enable();
        let mark = invocation_log::mark();
        for reference in ["HEAD", "--output=x", ":/msg", ""] {
            assert_eq!(
                commit_file_blobs(&common, reference, "a.png", None),
                Err(CommitReadError::InvalidReference),
                "{reference:?}"
            );
        }
        // An empty path would match every file as a pathspec.
        assert_eq!(
            commit_file_blobs(&common, &sha, "", None),
            Err(CommitReadError::NoSuchFile)
        );
        assert_eq!(
            commit_file_blobs(&common, &sha, "a.png", Some("")),
            Err(CommitReadError::NoSuchFile)
        );
        assert_eq!(reads_since(mark, &common), Vec::<Vec<String>>::new());
    }

    fn text_of(text: &[&str]) -> Result<Option<Vec<String>>, CommitReadError> {
        Ok(Some(text.iter().map(|line| line.to_string()).collect()))
    }

    /// `commit-graph`: *Commit File Text Reads*, *Expanding a commit's file*.
    #[test]
    fn a_text_read_takes_the_new_version_by_object_id() {
        let tmp = TempDir::new().unwrap();
        let root = init_unborn_repo(tmp.path());
        let first = commit_bytes(&root, "src/a.rs", b"one\ntwo\n", "root");
        let common = git_common_dir(&root).unwrap();
        assert_eq!(
            commit_file_text(&common, &first, "src/a.rs", None),
            text_of(&["one", "two"])
        );

        // A modified file: four processes, and none of them names a path but
        // the diff-tree's literal pathspecs; only the new version is read.
        let second = commit_bytes(&root, "src/a.rs", b"one\r\n2\r\nthree", "modify");
        invocation_log::enable();
        let mark = invocation_log::mark();
        assert_eq!(
            commit_file_text(&common, &second, "src/a.rs", None),
            text_of(&["one\r", "2\r", "three"])
        );
        let reads = reads_since(mark, &common);
        assert_eq!(reads.len(), 4, "{reads:?}");
        assert_eq!(reads[0][..2], ["rev-list", "--parents"]);
        assert_eq!(reads[1][0], "diff-tree");
        assert!(
            reads[1].ends_with(&["--".to_string(), ":(literal)src/a.rs".to_string()]),
            "{reads:?}"
        );
        assert_eq!(reads[2], ["cat-file", "--batch-check"]);
        assert_eq!(reads[3], ["cat-file", "--batch"]);

        // A renamed file reads its new path's version.
        fs::create_dir_all(root.join("lib")).unwrap();
        git(&["mv", "src/a.rs", "lib/b.rs"], &root);
        let third = commit_bytes(&root, "lib/b.rs", b"one\r\n2\r\nthree\n", "rename");
        assert_eq!(
            commit_file_text(&common, &third, "lib/b.rs", Some("src/a.rs")),
            text_of(&["one\r", "2\r", "three"])
        );

        // A path the commit did not change.
        assert_eq!(
            commit_file_text(&common, &third, "src/other.rs", None),
            Err(CommitReadError::NoSuchFile)
        );
    }

    /// `pull-request-viewer`: *A deleted file has no context to read*, as
    /// commit detail reads one: refused once the ids are known, with no
    /// `cat-file` run.
    #[test]
    fn a_deleted_files_text_is_refused_unread() {
        let tmp = TempDir::new().unwrap();
        let root = init_repo(tmp.path());
        commit_bytes(&root, "gone.txt", b"a\n", "add");
        fs::remove_file(root.join("gone.txt")).unwrap();
        git(&["add", "-A"], &root);
        git(&["commit", "-m", "delete"], &root);
        let sha = rev_parse(&root, "HEAD");
        let common = git_common_dir(&root).unwrap();

        invocation_log::enable();
        let mark = invocation_log::mark();
        assert_eq!(commit_file_text(&common, &sha, "gone.txt", None), Ok(None));
        let reads = reads_since(mark, &common);
        assert_eq!(reads.len(), 2, "{reads:?}");
    }

    /// `commit-graph`: *A binary file is refused*; past the ceiling, read by
    /// its size alone.
    #[test]
    fn a_text_read_refuses_a_version_that_is_not_text_or_too_large() {
        let tmp = TempDir::new().unwrap();
        let root = init_repo(tmp.path());
        let nul = commit_bytes(&root, "a.bin", b"a\0b\n", "nul");
        let latin = commit_bytes(&root, "b.txt", b"caf\xe9\n", "latin-1");
        let limit = REQUESTED_FILE_BYTES_LIMIT;
        let at = commit_bytes(&root, "huge.txt", &vec![b'x'; limit], "at the ceiling");
        let past = commit_bytes(&root, "huge.txt", &vec![b'y'; limit + 1], "past it");
        let common = git_common_dir(&root).unwrap();

        assert_eq!(commit_file_text(&common, &nul, "a.bin", None), Ok(None));
        assert_eq!(commit_file_text(&common, &latin, "b.txt", None), Ok(None));
        let read = commit_file_text(&common, &at, "huge.txt", None).unwrap();
        assert_eq!(read.map(|lines| lines[0].len()), Some(limit));

        invocation_log::enable();
        let mark = invocation_log::mark();
        assert_eq!(commit_file_text(&common, &past, "huge.txt", None), Ok(None));
        let reads = reads_since(mark, &common);
        assert_eq!(reads.len(), 3, "{reads:?}");
        assert_eq!(reads[2], ["cat-file", "--batch-check"]);
    }

    #[test]
    fn a_text_read_refuses_a_malformed_reference_before_git_runs() {
        let tmp = TempDir::new().unwrap();
        let root = init_repo(tmp.path());
        let sha = commit_bytes(&root, "a.txt", b"a\n", "add a");
        let common = git_common_dir(&root).unwrap();

        invocation_log::enable();
        let mark = invocation_log::mark();
        for reference in ["HEAD", "--output=x", ":/msg", ""] {
            assert_eq!(
                commit_file_text(&common, reference, "a.txt", None),
                Err(CommitReadError::InvalidReference),
                "{reference:?}"
            );
        }
        assert_eq!(
            commit_file_text(&common, &sha, "", None),
            Err(CommitReadError::NoSuchFile)
        );
        assert_eq!(
            commit_file_text(&common, &sha, "a.txt", Some("")),
            Err(CommitReadError::NoSuchFile)
        );
        assert_eq!(reads_since(mark, &common), Vec::<Vec<String>>::new());
    }

    #[test]
    fn cat_file_output_is_read_by_object_id() {
        let id = "1234567890abcdef1234567890abcdef12345678";
        let other = "abcdefabcdefabcdefabcdefabcdefabcdefabcd";
        assert_eq!(
            parse_blob_sizes(
                format!("{id} blob 12\n{other} blob 0\n").as_bytes(),
                &[id, other]
            ),
            Some(vec![12, 0])
        );
        // A missing object, a submodule's commit, and another id are no blob.
        for output in [
            format!("{id} missing\n"),
            format!("{id} commit 240\n"),
            format!("{other} blob 12\n"),
            String::new(),
        ] {
            assert_eq!(
                parse_blob_sizes(output.as_bytes(), &[id]),
                None,
                "{output:?}"
            );
        }

        let mut batch = format!("{id} blob 3\n").into_bytes();
        batch.extend_from_slice(b"a\nb\n");
        batch.extend_from_slice(format!("{other} blob 2\n").as_bytes());
        batch.extend_from_slice(b"\0\n\n");
        assert_eq!(
            parse_blob_contents(&batch, &[id, other]),
            Some(vec![b"a\nb".to_vec(), b"\0\n".to_vec()])
        );
        // Each object ends with a newline of its own, and is whole.
        assert_eq!(
            parse_blob_contents(&batch[..batch.len() - 1], &[id, other]),
            None
        );
        assert_eq!(parse_blob_contents(&batch[..18], &[id]), None);
        let mut joined = format!("{id} blob 3\n").into_bytes();
        joined.extend_from_slice(b"abcd");
        assert_eq!(parse_blob_contents(&joined, &[id]), None);
    }

    #[test]
    fn raw_records_name_each_sides_object_id() {
        let old = "1111111111111111111111111111111111111111";
        let new = "2222222222222222222222222222222222222222";
        let zero = "0000000000000000000000000000000000000000";
        let raw = format!(
            ":100644 100644 {old} {new} M\0dir/a.png/x.png\0\
             :000000 100644 {zero} {new} A\0dir/a.png\0\
             :100644 100644 {old} {new} R087\0old.png\0new.png\0"
        );
        assert_eq!(
            parse_blob_ids(raw.as_bytes(), "dir/a.png"),
            Ok([None, Some(new.to_string())])
        );
        assert_eq!(
            parse_blob_ids(raw.as_bytes(), "new.png"),
            Ok([Some(old.to_string()), Some(new.to_string())])
        );
        assert_eq!(
            parse_blob_ids(raw.as_bytes(), "old.png"),
            Err(CommitReadError::NoSuchFile)
        );
        assert_eq!(
            parse_blob_ids(b"", "a.png"),
            Err(CommitReadError::NoSuchFile)
        );
        for malformed in [
            format!("100644 100644 {old} {new} M\0a.png\0"),
            format!(":100644 {old} {new} M\0a.png\0"),
            format!(":100644 100644 {old} --output M\0a.png\0"),
            format!(":100644 100644 {old} {new} M"),
        ] {
            assert_eq!(
                parse_blob_ids(malformed.as_bytes(), "a.png"),
                Err(CommitReadError::CommandFailed),
                "{malformed:?}"
            );
        }
    }

    #[test]
    fn a_patch_read_stopped_after_its_last_eager_file_reports_success() {
        let tmp = TempDir::new().unwrap();
        let root = init_repo(tmp.path());
        fs::write(root.join("a.txt"), "small\n").unwrap();
        // Far more patch text than a pipe holds, so git is still writing it
        // when the read stops, and exits by the kill rather than successfully.
        let big: String = (0..16_000).map(|n| format!("{n:063}\n")).collect();
        fs::write(root.join("big.txt"), big).unwrap();
        git(&["add", "-A"], &root);
        git(&["commit", "-m", "add both"], &root);
        let common = git_common_dir(&root).unwrap();
        let base = commit_base(&common, &rev_parse(&root, "HEAD")).unwrap();
        let files = commit_file_list(&common, &base).unwrap();

        // `big.txt` is past the line rule, so `a.txt` is the last eager file.
        let contents = commit_patch(&common, &base, &files, &[true, false]).unwrap();
        assert_eq!(lines(&contents[0]), [(LineKind::Added, "small")]);
        assert_eq!(contents[1], DiffContent::Withheld);
    }

    #[test]
    fn commit_log_empty_outside_repo() {
        let tmp = TempDir::new().unwrap();
        let bogus = RepoId(tmp.path().join("nope/.git"));
        assert!(commit_log(&bogus, 50).is_empty());
    }

    fn trailer(key: &str, value: &str) -> Trailer {
        Trailer {
            key: key.to_string(),
            value: value.to_string(),
        }
    }

    #[test]
    fn commit_log_captures_trailers_in_order() {
        let tmp = TempDir::new().unwrap();
        let root = init_repo(tmp.path());
        commit_file(
            &root,
            "a.txt",
            "x\n",
            "Add a feature\n\nOpenSpec-Id: add-feature\nCo-Authored-By: Bot <bot@example.com>",
        );
        let common = git_common_dir(&root).unwrap();

        let head = &commit_log(&common, 1)[0];
        assert_eq!(
            head.trailers,
            vec![
                trailer("OpenSpec-Id", "add-feature"),
                trailer("Co-Authored-By", "Bot <bot@example.com>"),
            ],
            "trailers captured in git's order: {:?}",
            head.trailers
        );
    }

    #[test]
    fn commit_log_does_not_treat_body_prose_as_trailers() {
        let tmp = TempDir::new().unwrap();
        let root = init_repo(tmp.path());
        // A multi-paragraph body whose prose contains a colon line and bullets;
        // only the final paragraph is a real trailer block.
        commit_file(
            &root,
            "a.txt",
            "x\n",
            "Bump deps\n\nUpgraded several actions:\n- foo v1 -> v2\n- bar v3 -> v4\n\nOpenSpec-Id: bump-deps",
        );
        let common = git_common_dir(&root).unwrap();

        let head = &commit_log(&common, 1)[0];
        assert_eq!(
            head.trailers,
            vec![trailer("OpenSpec-Id", "bump-deps")],
            "only the last-paragraph trailer is captured, not body prose: {:?}",
            head.trailers
        );
    }

    #[test]
    fn commit_log_keeps_repeated_trailer_keys() {
        let tmp = TempDir::new().unwrap();
        let root = init_repo(tmp.path());
        commit_file(
            &root,
            "a.txt",
            "x\n",
            "Pair work\n\nCo-Authored-By: A <a@example.com>\nCo-Authored-By: B <b@example.com>",
        );
        let common = git_common_dir(&root).unwrap();

        let head = &commit_log(&common, 1)[0];
        assert_eq!(
            head.trailers,
            vec![
                trailer("Co-Authored-By", "A <a@example.com>"),
                trailer("Co-Authored-By", "B <b@example.com>"),
            ],
            "both occurrences kept, not collapsed: {:?}",
            head.trailers
        );
    }

    #[test]
    fn commit_log_has_no_trailers_when_message_has_none() {
        let tmp = TempDir::new().unwrap();
        let root = init_repo(tmp.path());
        commit_file(&root, "a.txt", "x\n", "Just a subject");
        let common = git_common_dir(&root).unwrap();

        let head = &commit_log(&common, 1)[0];
        assert!(
            head.trailers.is_empty(),
            "no trailers expected: {:?}",
            head.trailers
        );
    }

    /// Commit the staged tree with a fixed author + committer date so
    /// time-window assertions are deterministic.
    fn commit_with_date(root: &Path, message: &str, date: &str) {
        let output = Command::new("git")
            .args(["commit", "-m", message])
            .env("GIT_AUTHOR_DATE", date)
            .env("GIT_COMMITTER_DATE", date)
            .current_dir(root)
            .output()
            .expect("git commit");
        assert!(
            output.status.success(),
            "commit failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    #[test]
    fn change_lifecycle_recovers_create_and_archive_dates() {
        let tmp = TempDir::new().unwrap();
        let root = init_repo(tmp.path());
        // Create change "foo".
        fs::create_dir_all(root.join("openspec/changes/foo")).unwrap();
        fs::write(root.join("openspec/changes/foo/proposal.md"), "x\n").unwrap();
        git(&["add", "."], &root);
        commit_with_date(&root, "create foo", "2026-01-01T12:00:00");
        // Archive it exactly as the tooling does: into a DATED directory. An
        // un-dated `archive/foo` fixture would key the archival under the same
        // name as the creation by accident, hiding the split this asserts
        // against.
        fs::create_dir_all(root.join("openspec/changes/archive")).unwrap();
        git(
            &[
                "mv",
                "openspec/changes/foo",
                "openspec/changes/archive/2026-01-04-foo",
            ],
            &root,
        );
        commit_with_date(&root, "archive foo", "2026-01-04T12:00:00");

        let common = git_common_dir(&root).unwrap();
        let lifecycles = change_lifecycle(&common);
        assert_eq!(
            lifecycles.len(),
            1,
            "one logical change is ONE row, not a creation row plus a \
             separately-named archival row: {lifecycles:?}"
        );
        let foo = lifecycles
            .iter()
            .find(|l| l.change_name == "foo")
            .expect("foo lifecycle present under its bare logical id");
        assert!(foo.created_at.is_some(), "created date: {foo:?}");
        assert!(foo.archived_at.is_some(), "archived date: {foo:?}");
        assert!(
            foo.archived_at.unwrap() > foo.created_at.unwrap(),
            "archive must be later than creation: {foo:?}"
        );
    }

    /// `archived_at_by_dir` exists so a consumer naming ONE archive directory
    /// (the today's-ships feed) reads that directory's own instant rather than
    /// the logical change's first archival. Two properties have to hold: a row
    /// collects every directory whose bare id is its own, and it collects no
    /// other change's. Asserting only the first would leave a row that swept up
    /// the whole repository's archive indistinguishable from a correct one.
    #[test]
    fn lifecycle_rows_carry_their_own_archive_directories_and_no_others() {
        let tmp = TempDir::new().unwrap();
        let root = init_repo(tmp.path());
        fs::create_dir_all(root.join("openspec/changes/archive")).unwrap();

        // `foo`, archived twice under different dates — the two-worktrees-on-
        // different-days shape, replayed here as two commits.
        for (dir, date) in [
            ("2026-01-04-foo", "2026-01-04T12:00:00"),
            ("2026-01-09-foo", "2026-01-09T12:00:00"),
        ] {
            let path = root.join("openspec/changes/archive").join(dir);
            fs::create_dir_all(&path).unwrap();
            fs::write(path.join("proposal.md"), "x\n").unwrap();
            git(&["add", "."], &root);
            commit_with_date(&root, &format!("archive {dir}"), date);
        }
        // A wholly separate change, so a row that ignored the id filter would
        // pick this up too.
        let other = root.join("openspec/changes/archive/2026-01-05-bar");
        fs::create_dir_all(&other).unwrap();
        fs::write(other.join("proposal.md"), "x\n").unwrap();
        git(&["add", "."], &root);
        commit_with_date(&root, "archive bar", "2026-01-05T12:00:00");

        let common = git_common_dir(&root).unwrap();
        let lifecycles = change_lifecycle(&common);

        let foo = lifecycles
            .iter()
            .find(|l| l.change_name == "foo")
            .expect("foo lifecycle present");
        let foo_dirs: Vec<&str> = foo.archived_at_by_dir.keys().map(|s| s.as_str()).collect();
        assert_eq!(
            foo_dirs,
            vec!["2026-01-04-foo", "2026-01-09-foo"],
            "a row carries every archive directory of its own logical id, and \
             nothing belonging to another change: {foo:?}"
        );

        let bar = lifecycles
            .iter()
            .find(|l| l.change_name == "bar")
            .expect("bar lifecycle present");
        let bar_dirs: Vec<&str> = bar.archived_at_by_dir.keys().map(|s| s.as_str()).collect();
        assert_eq!(bar_dirs, vec!["2026-01-05-bar"]);

        // Each directory keeps its OWN instant, and the row's `archived_at` is
        // the logical change's first archival — the distinction the ships feed
        // depends on.
        let first = foo.archived_at_by_dir["2026-01-04-foo"];
        let second = foo.archived_at_by_dir["2026-01-09-foo"];
        assert!(
            second > first,
            "each directory keeps its own instant: {foo:?}"
        );
        assert_eq!(
            foo.archived_at,
            Some(first),
            "the row reports the change's FIRST archival"
        );
    }

    #[test]
    fn change_lifecycle_create_without_archive_has_no_archive_date() {
        let tmp = TempDir::new().unwrap();
        let root = init_repo(tmp.path());
        fs::create_dir_all(root.join("openspec/changes/bar")).unwrap();
        fs::write(root.join("openspec/changes/bar/proposal.md"), "x\n").unwrap();
        git(&["add", "."], &root);
        commit_with_date(&root, "create bar", "2026-02-01T12:00:00");

        let common = git_common_dir(&root).unwrap();
        let lifecycles = change_lifecycle(&common);
        let bar = lifecycles
            .iter()
            .find(|l| l.change_name == "bar")
            .expect("bar lifecycle present");
        assert!(bar.created_at.is_some());
        assert_eq!(bar.archived_at, None);
    }

    #[test]
    fn change_lifecycle_empty_outside_repo() {
        let tmp = TempDir::new().unwrap();
        let bogus = RepoId(tmp.path().join("nope/.git"));
        assert!(change_lifecycle(&bogus).is_empty());
    }

    #[test]
    fn commit_activity_respects_since_window() {
        // `git log --since` prunes traversal once it hits a commit older than
        // the cutoff (it assumes parents are older), so the OLD commit must be
        // the ancestor and the RECENT commit its descendant — otherwise the
        // recent ancestor would be pruned behind the old child.
        let tmp = TempDir::new().unwrap();
        let root = tmp.path().to_path_buf();
        fs::create_dir_all(&root).unwrap();
        git(&["init", "-b", "main"], &root);
        git(&["config", "user.email", "test@example.com"], &root);
        git(&["config", "user.name", "Test"], &root);
        // Ancestor commit dated well outside any small window.
        let old = Command::new("git")
            .args(["commit", "--allow-empty", "-m", "old"])
            .env("GIT_AUTHOR_DATE", "2024-01-01T00:00:00")
            .env("GIT_COMMITTER_DATE", "2024-01-01T00:00:00")
            .current_dir(&root)
            .output()
            .expect("git commit");
        assert!(old.status.success());
        // Recent descendant (default date ~now).
        fs::write(root.join("recent.txt"), "r\n").unwrap();
        git(&["add", "."], &root);
        git(&["commit", "-m", "recent"], &root);

        let common = git_common_dir(&root).unwrap();
        let recent = commit_activity_with_authors(&common, "30 days ago");
        // The 2024 ancestor is outside the 30-day window.
        assert!(
            recent.iter().all(|(d, _)| !d.starts_with("2024")),
            "2024 commit must be excluded by --since: {recent:?}"
        );
        // The recent descendant is inside the window.
        assert!(!recent.is_empty(), "recent window should include 'recent'");
    }

    #[test]
    fn commit_activity_empty_outside_repo() {
        let tmp = TempDir::new().unwrap();
        let bogus = RepoId(tmp.path().join("nope/.git"));
        assert!(commit_activity_with_authors(&bogus, "30 days ago").is_empty());
    }

    #[test]
    fn task_completion_history_reports_positive_deltas_only() {
        let tmp = TempDir::new().unwrap();
        let root = init_repo(tmp.path());
        let tasks_dir = root.join("openspec/changes/foo");
        fs::create_dir_all(&tasks_dir).unwrap();

        // Commit 1: 1 of 3 tasks done.
        fs::write(
            tasks_dir.join("tasks.md"),
            "## A\n- [x] one\n- [ ] two\n- [ ] three\n",
        )
        .unwrap();
        git(&["add", "."], &root);
        git(&["commit", "-m", "foo tasks: 1 done"], &root);

        // Commit 2: 3 of 3 done (+2).
        fs::write(
            tasks_dir.join("tasks.md"),
            "## A\n- [x] one\n- [x] two\n- [x] three\n",
        )
        .unwrap();
        git(&["add", "."], &root);
        git(&["commit", "-m", "foo tasks: all done"], &root);

        // Commit 3: an unchecked regression (-1) must emit nothing.
        fs::write(
            tasks_dir.join("tasks.md"),
            "## A\n- [x] one\n- [x] two\n- [ ] three\n",
        )
        .unwrap();
        git(&["add", "."], &root);
        git(&["commit", "-m", "foo tasks: regressed"], &root);

        let common = git_common_dir(&root).unwrap();
        let history = task_completion_history(&common, "30 days ago");
        let deltas: Vec<u32> = history
            .iter()
            .filter(|(_, id, _, _)| id == "foo")
            .map(|(_, _, d, _)| *d)
            .collect();
        // +1 (first appearance), then +2; the -1 regression is dropped.
        assert_eq!(deltas, vec![1, 2], "history: {history:?}");
    }

    /// Commit everything staged as `name <email>` at the fixed instant `date`
    /// (author and committer), so the parity fixture's order and timestamps
    /// are deterministic.
    fn commit_as(root: &Path, message: &str, date: &str, name: &str, email: &str) {
        let output = Command::new("git")
            .args(["commit", "-q", "--allow-empty", "-m", message])
            .env("GIT_AUTHOR_DATE", date)
            .env("GIT_COMMITTER_DATE", date)
            .env("GIT_AUTHOR_NAME", name)
            .env("GIT_AUTHOR_EMAIL", email)
            .current_dir(root)
            .output()
            .expect("git commit");
        assert!(
            output.status.success(),
            "commit failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    /// The task-history parity fixture (task 3.1): a check-off, a further
    /// check-off, an uncheck, a deletion and re-creation, a conflicting merge
    /// that touches `tasks.md` on both sides and resolves to neither, a clean
    /// merge whose result equals one side, an archive move, and two authors.
    /// Returns the repository root.
    fn task_history_fixture(tmp: &Path) -> PathBuf {
        const ALICE: (&str, &str) = ("Alice", "alice@example.com");
        const BOB: (&str, &str) = ("Bob", "bob@example.com");
        let root = init_unborn_repo(tmp);
        let foo = root.join("openspec/changes/foo");
        let bar = root.join("openspec/changes/bar");
        fs::create_dir_all(&foo).unwrap();
        fs::create_dir_all(&bar).unwrap();
        let step = |path: &Path, body: Option<&str>, msg: &str, at: &str, who: (&str, &str)| {
            match body {
                Some(body) => fs::write(path, body).unwrap(),
                None => fs::remove_file(path).unwrap(),
            }
            git(&["add", "-A"], &root);
            commit_as(&root, msg, at, who.0, who.1);
        };
        let foo_tasks = foo.join("tasks.md");
        let bar_tasks = bar.join("tasks.md");
        step(
            &foo_tasks,
            Some("- [x] a\n- [ ] b\n- [ ] c\n"),
            "check one",
            "2025-03-01T10:00:00+00:00",
            ALICE,
        );
        step(
            &foo_tasks,
            Some("- [x] a\n- [x] b\n- [ ] c\n"),
            "check another",
            "2025-03-02T10:00:00+00:00",
            BOB,
        );
        step(
            &foo_tasks,
            Some("- [x] a\n- [ ] b\n- [ ] c\n"),
            "uncheck",
            "2025-03-03T10:00:00+00:00",
            ALICE,
        );
        step(&foo_tasks, None, "delete", "2025-03-04T10:00:00+00:00", BOB);
        step(
            &foo_tasks,
            Some("- [x] a\n- [x] b\n- [ ] c\n- [ ] d\n"),
            "re-create",
            "2025-03-05T10:00:00+00:00",
            ALICE,
        );
        step(
            &bar_tasks,
            Some("- [x] one\n"),
            "bar",
            "2025-03-06T10:00:00+00:00",
            BOB,
        );

        // A conflicting merge: both sides check a different box, and the
        // resolution checks both, so the result differs from each parent.
        git(&["checkout", "-q", "-b", "side"], &root);
        step(
            &foo_tasks,
            Some("- [x] a\n- [x] b\n- [x] c\n- [ ] d\n"),
            "side checks c",
            "2025-03-07T10:00:00+00:00",
            BOB,
        );
        git(&["checkout", "-q", "main"], &root);
        step(
            &foo_tasks,
            Some("- [x] a\n- [x] b\n- [ ] c\n- [x] d\n"),
            "main checks d",
            "2025-03-08T10:00:00+00:00",
            ALICE,
        );
        let merge = Command::new("git")
            .args(["merge", "-q", "--no-ff", "--no-commit", "side"])
            .current_dir(&root)
            .output()
            .unwrap();
        assert!(!merge.status.success(), "the fixture merge must conflict");
        step(
            &foo_tasks,
            Some("- [x] a\n- [x] b\n- [x] c\n- [x] d\n- [ ] e\n"),
            "merge side",
            "2025-03-09T10:00:00+00:00",
            BOB,
        );

        // A clean merge whose `bar` result equals the side branch's.
        git(&["checkout", "-q", "-b", "side2"], &root);
        step(
            &bar_tasks,
            Some("- [x] one\n- [x] two\n"),
            "side2 checks two",
            "2025-03-10T10:00:00+00:00",
            ALICE,
        );
        git(&["checkout", "-q", "main"], &root);
        step(
            &foo_tasks,
            Some("- [x] a\n- [x] b\n- [x] c\n- [x] d\n- [x] e\n"),
            "main checks e",
            "2025-03-11T10:00:00+00:00",
            BOB,
        );
        let merge = Command::new("git")
            .args(["merge", "-q", "--no-ff", "--no-commit", "side2"])
            .current_dir(&root)
            .output()
            .unwrap();
        assert!(merge.status.success(), "the second merge is clean");
        commit_as(
            &root,
            "merge side2",
            "2025-03-12T10:00:00+00:00",
            ALICE.0,
            ALICE.1,
        );

        // The archive move: content unchanged, so it pairs as a rename.
        fs::create_dir_all(root.join("openspec/changes/archive")).unwrap();
        git(
            &[
                "mv",
                "openspec/changes/foo",
                "openspec/changes/archive/2025-03-13-foo",
            ],
            &root,
        );
        commit_as(
            &root,
            "archive foo",
            "2025-03-13T10:00:00+00:00",
            BOB.0,
            BOB.1,
        );
        step(
            &bar_tasks,
            Some("- [x] one\n- [x] two\n- [x] three\n"),
            "bar three",
            "2025-03-14T10:00:00+00:00",
            ALICE,
        );
        // An active change re-created under the archived one's id: the archive
        // move named only its destination, so the active path's baseline is
        // still five and one checked box is no increase.
        fs::create_dir_all(&foo).unwrap();
        step(
            &foo_tasks,
            Some("- [x] again\n"),
            "foo again",
            "2025-03-15T10:00:00+00:00",
            BOB,
        );
        root
    }

    /// The fixture's history as the per-commit derivation (one `git show
    /// --name-only` per commit and one `git show <sha>:<path>` per touch)
    /// reported it, captured from that code before it was replaced.
    #[test]
    fn task_history_matches_the_captured_per_commit_result() {
        let tmp = TempDir::new().unwrap();
        let root = task_history_fixture(tmp.path());
        let common = git_common_dir(&root).unwrap();
        let who = |name: &str, email: &str| {
            Some(crate::identity::Author::new(
                Some(name.into()),
                Some(email.into()),
            ))
        };
        let alice = who("Alice", "alice@example.com");
        let bob = who("Bob", "bob@example.com");
        let expected = vec![
            (1_740_823_200, "foo".to_string(), 1, alice.clone()),
            (1_740_909_600, "foo".to_string(), 1, bob.clone()),
            (1_741_168_800, "foo".to_string(), 2, alice.clone()),
            (1_741_255_200, "bar".to_string(), 1, bob.clone()),
            (1_741_341_600, "foo".to_string(), 1, bob.clone()),
            (1_741_514_400, "foo".to_string(), 1, bob.clone()),
            (1_741_600_800, "bar".to_string(), 1, alice.clone()),
            (1_741_687_200, "foo".to_string(), 1, bob.clone()),
            (1_741_946_400, "bar".to_string(), 1, alice),
        ];
        assert_eq!(task_completion_history(&common, "2025-01-01"), expected);
    }

    #[test]
    fn task_history_runs_two_git_processes_however_many_commits() {
        invocation_log::enable();
        let tmp = TempDir::new().unwrap();
        let root = init_unborn_repo(tmp.path());
        let tasks = root.join("openspec/changes/many/tasks.md");
        fs::create_dir_all(tasks.parent().unwrap()).unwrap();
        for n in 1..=60 {
            let body: String = (0..n).map(|i| format!("- [x] task {i}\n")).collect();
            fs::write(&tasks, body).unwrap();
            git(&["add", "-A"], &root);
            git(&["commit", "-q", "-m", &format!("check {n}")], &root);
        }
        let common = git_common_dir(&root).unwrap();

        let mark = invocation_log::mark();
        let history = task_completion_history(&common, "30 days ago");
        let runs = reads_since(mark, &common);

        assert_eq!(history.len(), 60);
        assert!(history
            .iter()
            .all(|(_, id, delta, _)| id == "many" && *delta == 1));
        assert_eq!(runs.len(), 2, "{runs:?}");
        assert_eq!(runs[0][0], "log");
        assert_eq!(runs[1], ["cat-file", "--batch"]);
    }

    #[test]
    fn task_history_counts_a_deletion_as_zero_and_a_re_creation_in_full() {
        let tmp = TempDir::new().unwrap();
        let root = init_unborn_repo(tmp.path());
        // The first commit below is the root commit, whose files `git log`
        // would leave out under this setting without `--root`.
        git(&["config", "log.showRoot", "false"], &root);
        let tasks = root.join("openspec/changes/foo/tasks.md");
        fs::create_dir_all(tasks.parent().unwrap()).unwrap();
        fs::write(&tasks, "- [x] a\n- [x] b\n- [x] c\n").unwrap();
        git(&["add", "-A"], &root);
        commit_with_date(&root, "three", "2025-04-01T10:00:00+00:00");
        fs::remove_file(&tasks).unwrap();
        git(&["add", "-A"], &root);
        commit_with_date(&root, "delete", "2025-04-02T10:00:00+00:00");
        fs::write(&tasks, "- [x] a\n- [x] b\n").unwrap();
        git(&["add", "-A"], &root);
        commit_with_date(&root, "re-create", "2025-04-03T10:00:00+00:00");
        let common = git_common_dir(&root).unwrap();

        let deltas: Vec<(i64, u32)> = task_completion_history(&common, "2025-01-01")
            .into_iter()
            .map(|(ts, _, delta, _)| (ts, delta))
            .collect();
        assert_eq!(deltas, [(1_743_501_600, 3), (1_743_674_400, 2)]);
    }

    #[test]
    fn task_history_of_an_empty_window_reads_no_blob() {
        invocation_log::enable();
        let tmp = TempDir::new().unwrap();
        let root = init_unborn_repo(tmp.path());
        let tasks = root.join("openspec/changes/foo/tasks.md");
        fs::create_dir_all(tasks.parent().unwrap()).unwrap();
        fs::write(&tasks, "- [x] a\n").unwrap();
        git(&["add", "-A"], &root);
        commit_with_date(&root, "old", "2020-01-01T10:00:00+00:00");
        let common = git_common_dir(&root).unwrap();

        let mark = invocation_log::mark();
        assert!(task_completion_history(&common, "2025-01-01").is_empty());
        let runs = reads_since(mark, &common);
        assert_eq!(runs.len(), 1, "no cat-file without an id: {runs:?}");
        assert_eq!(runs[0][0], "log");
    }

    #[test]
    fn task_history_parses_raw_records_by_their_post_image() {
        let old = "1111111111111111111111111111111111111111";
        let new = "2222222222222222222222222222222222222222";
        let other = "3333333333333333333333333333333333333333";
        let zero = "0000000000000000000000000000000000000000";
        let raw = format!(
            "\u{1e}aaaa\u{1f}100\u{1f}Alice\u{1f}alice@x\0\n\
             :100644 100644 {old} {new} M\0openspec/changes/foo/tasks.md\0\
             :100644 100644 {old} {new} M\0openspec/changes/foo/proposal.md\0\
             :100644 100644 {old} {new} R100\0openspec/changes/bar/tasks.md\0openspec/changes/archive/2025-01-01-bar/tasks.md\0\
             :100644 100644 {old} {other} R090\0openspec/changes/old/tasks.md\0openspec/changes/renamed/tasks.md\0\
             :100644 000000 {old} {zero} D\0openspec/changes/gone/tasks.md\0\
             \u{1e}bbbb\u{1f}200\u{1f}\u{1f}\0\0\
             ::100644 100644 100644 {old} {other} {new} MM\0openspec/changes/foo/tasks.md\0\
             \u{1e}cccc\u{1f}not-a-time\u{1f}A\u{1f}a@x\0\n\
             :100644 100644 {old} {new} M\0openspec/changes/skipped/tasks.md\0\
             \u{1e}dddd\u{1f}300\u{1f}\u{1f}bob@x\0\
             gpg: Good signature from \"Bob\"\n\u{1e}eeee\u{1f}400\u{1f}Bob\u{1f}bob@x\0\n\
             :100644 100644 {old} {other} M\0openspec/changes/signed/tasks.md\0"
        );
        let touch = |path: &str, change_id: &str, id: Option<&str>| TasksTouch {
            path: path.to_string(),
            change_id: change_id.to_string(),
            id: id.map(str::to_string),
        };
        assert_eq!(
            parse_task_history(raw.as_bytes()),
            [
                TaskHistoryCommit {
                    timestamp: 100,
                    author: Some(crate::identity::Author::new(
                        Some("Alice".into()),
                        Some("alice@x".into())
                    )),
                    touches: vec![
                        touch("openspec/changes/foo/tasks.md", "foo", Some(new)),
                        touch("openspec/changes/renamed/tasks.md", "renamed", Some(other)),
                        touch("openspec/changes/gone/tasks.md", "gone", None),
                    ],
                },
                TaskHistoryCommit {
                    timestamp: 200,
                    author: None,
                    touches: vec![touch("openspec/changes/foo/tasks.md", "foo", Some(new))],
                },
                TaskHistoryCommit {
                    timestamp: 300,
                    author: Some(crate::identity::Author::new(None, Some("bob@x".into()))),
                    touches: vec![],
                },
                TaskHistoryCommit {
                    timestamp: 400,
                    author: Some(crate::identity::Author::new(
                        Some("Bob".into()),
                        Some("bob@x".into())
                    )),
                    touches: vec![touch(
                        "openspec/changes/signed/tasks.md",
                        "signed",
                        Some(other)
                    )],
                },
            ]
        );
        assert_eq!(parse_task_history(b""), []);

        // A header in another encoding still starts its own commit, so its
        // record is not handed to the commit before it.
        let mut latin1 = format!(
            "\u{1e}aaaa\u{1f}100\u{1f}A\u{1f}a@x\0\n:100644 100644 {old} {new} M\0openspec/changes/a/tasks.md\0"
        )
        .into_bytes();
        latin1.extend_from_slice(b"\x1ebbbb\x1f200\x1fJos\xe9\x1fj@x\0\n");
        latin1.extend_from_slice(
            format!(":100644 100644 {old} {other} M\0openspec/changes/b/tasks.md\0").as_bytes(),
        );
        let walk = parse_task_history(&latin1);
        assert_eq!(walk.len(), 2, "{walk:?}");
        assert_eq!(
            walk[0].touches,
            [touch("openspec/changes/a/tasks.md", "a", Some(new))]
        );
        assert_eq!(walk[1].timestamp, 200);
        assert_eq!(
            walk[1].author.as_ref().and_then(|a| a.name.as_deref()),
            Some("Jos\u{fffd}")
        );
        assert_eq!(
            walk[1].touches,
            [touch("openspec/changes/b/tasks.md", "b", Some(other))]
        );
    }

    #[test]
    fn task_history_reads_each_distinct_blob_once() {
        let commit = |ids: &[Option<&str>]| TaskHistoryCommit {
            timestamp: 0,
            author: None,
            touches: ids
                .iter()
                .map(|id| TasksTouch {
                    path: "openspec/changes/a/tasks.md".into(),
                    change_id: "a".into(),
                    id: id.map(str::to_string),
                })
                .collect(),
        };
        let walk = [
            commit(&[Some("bbbb"), None, Some("aaaa")]),
            commit(&[Some("aaaa"), Some("cccc"), Some("bbbb")]),
        ];
        assert_eq!(distinct_blob_ids(&walk), ["bbbb", "aaaa", "cccc"]);
    }

    #[test]
    fn task_history_folds_only_increases_against_each_paths_baseline() {
        let touch = |path: &str, id: Option<&str>| TasksTouch {
            path: format!("openspec/changes/{path}/tasks.md"),
            change_id: path.to_string(),
            id: id.map(str::to_string),
        };
        let walk = [
            TaskHistoryCommit {
                timestamp: 1,
                author: None,
                touches: vec![touch("a", Some("two")), touch("b", Some("one"))],
            },
            TaskHistoryCommit {
                timestamp: 2,
                author: None,
                touches: vec![touch("a", Some("three")), touch("b", Some("one"))],
            },
            TaskHistoryCommit {
                timestamp: 3,
                author: None,
                touches: vec![touch("a", None)],
            },
            TaskHistoryCommit {
                timestamp: 4,
                author: None,
                touches: vec![touch("a", Some("two"))],
            },
        ];
        let counts = |id: &str| match id {
            "one" => 1,
            "two" => 2,
            "three" => 3,
            _ => 0,
        };
        assert_eq!(
            fold_task_history(&walk, counts),
            [
                (1, "a".to_string(), 2, None),
                (1, "b".to_string(), 1, None),
                (2, "a".to_string(), 1, None),
                (4, "a".to_string(), 2, None),
            ]
        );
    }

    #[test]
    fn batch_replies_read_a_missing_object_as_none_between_its_neighbours() {
        let first = "1111111111111111111111111111111111111111";
        let missing = "2222222222222222222222222222222222222222";
        let last = "3333333333333333333333333333333333333333";
        let tree = "4444444444444444444444444444444444444444";
        let mut out = format!("{first} blob 8\n- [x] a\n\n{missing} missing\n").into_bytes();
        out.extend_from_slice(format!("{tree} tree 5\nx\ny\nz\n").as_bytes());
        out.extend_from_slice(format!("{last} blob 16\n- [x] b\n- [x] c\n\n").as_bytes());
        let replies = parse_batch_replies(&out, &[first, missing, tree, last]);
        assert_eq!(
            replies,
            [
                Some(&b"- [x] a\n"[..]),
                None,
                None,
                Some(&b"- [x] b\n- [x] c\n"[..])
            ]
        );
        let counts: Vec<usize> = replies
            .iter()
            .map(|r| {
                r.map_or(0, |b| {
                    crate::parser::count_completed_in_text(&String::from_utf8_lossy(b))
                })
            })
            .collect();
        assert_eq!(counts, [1, 0, 0, 2]);

        // Broken framing ends the read; the objects from there on are `None`.
        for broken in [
            format!("{first} blob 8\n- [x] a\n"),
            format!("{first} blob 8\n- [x] a\nX"),
            format!("{first} blob 9\n- [x] a\n\n"),
            format!("{last} blob 8\n- [x] a\n\n"),
            format!("{last} missing\n{missing} blob 8\n- [x] a\n\n"),
            format!("{first} blob eight\n- [x] a\n\n"),
            format!("{first} blob\n- [x] a\n\n"),
            format!("{first} blob 8"),
        ] {
            assert_eq!(
                parse_batch_replies(broken.as_bytes(), &[first, missing]),
                [None, None],
                "{broken:?}"
            );
        }
        assert_eq!(parse_batch_replies(b"", &[]), Vec::<Option<&[u8]>>::new());
    }

    #[test]
    fn cat_file_takes_more_ids_than_a_pipe_holds() {
        // Writing every id before reading any output deadlocks only once git
        // has filled its stdout pipe AND the ids it has not read yet overflow
        // the stdin pipe: git reads stdin ahead in large chunks, so 2,000 ids
        // (82 KB in, ~120 KB out) still squeezed through that pattern and only
        // ~4,000 hung. 20,000 ids (~820 KB each way) are far past both pipes on
        // every platform, so a regression to that pattern always hangs.
        const IDS: usize = 20_000;
        let tmp = TempDir::new().unwrap();
        let root = init_repo(tmp.path());
        commit_file(&root, "a.md", "- [x] a\n", "a");
        let common = git_common_dir(&root).unwrap();
        let id = rev_parse(&root, "HEAD:a.md");

        // A hang must fail the test, not stall the suite: the read runs on its
        // own thread under a deadline far beyond its real cost (milliseconds).
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let ids = vec![id.as_str(); IDS];
            let out = cat_file(&common, "--batch", &ids).unwrap();
            let blobs = parse_batch_replies(&out, &ids)
                .iter()
                .filter(|r| **r == Some(&b"- [x] a\n"[..]))
                .count();
            let _ = tx.send(blobs);
        });
        let blobs = rx
            .recv_timeout(std::time::Duration::from_secs(60))
            .expect("cat_file deadlocked on a full pipe");
        assert_eq!(blobs, IDS);
    }

    #[test]
    fn task_completion_history_empty_outside_repo() {
        let tmp = TempDir::new().unwrap();
        let bogus = RepoId(tmp.path().join("nope/.git"));
        assert!(task_completion_history(&bogus, "30 days ago").is_empty());
    }

    #[test]
    fn git_identity_reads_repo_local_name_and_email() {
        let tmp = TempDir::new().unwrap();
        let root = init_repo(tmp.path());
        let id = git_identity(&root).expect("identity from configured repo");
        assert_eq!(id.name.as_deref(), Some("Test"));
        assert_eq!(id.email.as_deref(), Some("test@example.com"));
    }

    #[test]
    fn change_lifecycle_captures_the_commit_author() {
        let tmp = TempDir::new().unwrap();
        let root = init_repo(tmp.path());
        fs::create_dir_all(root.join("openspec/changes/foo")).unwrap();
        fs::write(root.join("openspec/changes/foo/proposal.md"), "x\n").unwrap();
        git(&["add", "."], &root);
        commit_with_date(&root, "create foo", "2026-01-01T12:00:00");

        let common = git_common_dir(&root).unwrap();
        let lifecycles = change_lifecycle(&common);
        let foo = lifecycles
            .iter()
            .find(|l| l.change_name == "foo")
            .expect("foo lifecycle");
        let created_by = foo.created_by.as_ref().expect("created_by author");
        assert_eq!(created_by.email.as_deref(), Some("test@example.com"));
        assert_eq!(created_by.name.as_deref(), Some("Test"));
    }

    // -------------------------------------------------------------------
    // Upstreams, remotes and remote identities
    // (`pull-request-worktree-links`)
    // -------------------------------------------------------------------

    #[test]
    fn v2_parse_records_the_upstream() {
        let (branch, _st) = parse_status_porcelain_v2(
            "# branch.oid abc\n# branch.head feature\n# branch.upstream origin/feature\n# branch.ab +1 -0\n",
            &ids(&["foo"]),
        );
        assert_eq!(
            branch,
            BranchState {
                head: Some("feature".to_string()),
                upstream: Some("origin/feature".to_string()),
            }
        );
    }

    #[test]
    fn v2_parse_without_an_upstream_line_has_none() {
        let (branch, _st) =
            parse_status_porcelain_v2("# branch.oid abc\n# branch.head main\n", &ids(&["foo"]));
        assert_eq!(branch.head.as_deref(), Some("main"));
        assert_eq!(branch.upstream, None);
    }

    #[test]
    fn v2_parse_detached_head_keeps_no_head_but_reads_the_upstream_line() {
        let (branch, _st) = parse_status_porcelain_v2(
            "# branch.oid abc\n# branch.head (detached)\n# branch.upstream origin/main\n",
            &ids(&["foo"]),
        );
        assert_eq!(branch.head, None);
        assert_eq!(branch.upstream.as_deref(), Some("origin/main"));
    }

    #[test]
    fn remote_v_keeps_one_fetch_url_per_remote_in_order() {
        let raw = "origin\tgit@github.com:acme/api.git (fetch)\n\
                   origin\tgit@github.com:acme/api.git (push)\n\
                   ada\thttps://github.com/ada/api.git (fetch)\n\
                   ada\thttps://github.com/ada/api.git (push)\n\
                   \n\
                   garbage line\n";
        assert_eq!(
            parse_remote_v(raw),
            vec![
                Remote {
                    name: "origin".to_string(),
                    url: "git@github.com:acme/api.git".to_string(),
                },
                Remote {
                    name: "ada".to_string(),
                    url: "https://github.com/ada/api.git".to_string(),
                },
            ]
        );
        assert!(parse_remote_v("").is_empty());
    }

    /// A partial clone's fetch line carries its object filter after the
    /// marker; the remote must still be read, and junk after the marker must
    /// not be taken for a filter.
    #[test]
    fn remote_v_reads_a_partial_clones_filtered_fetch_line() {
        let raw = "origin\tgit@github.com:acme/api.git (fetch) [blob:none]\n\
                   origin\tgit@github.com:acme/api.git (push)\n\
                   ada\thttps://github.com/ada/api.git (fetch) [tree:0]\n\
                   odd\thttps://github.com/odd/api.git (fetch) trailing\n\
                   open\thttps://github.com/open/api.git (fetch) [blob:none\n\
                   shut\thttps://github.com/shut/api.git (fetch) blob:none]\n";
        assert_eq!(
            parse_remote_v(raw),
            vec![
                Remote {
                    name: "origin".to_string(),
                    url: "git@github.com:acme/api.git".to_string(),
                },
                Remote {
                    name: "ada".to_string(),
                    url: "https://github.com/ada/api.git".to_string(),
                },
            ]
        );
    }

    /// Each skip condition on its own: an empty URL, an empty name, and a
    /// second `(fetch)` line for a name already listed (the first one wins).
    #[test]
    fn remote_v_skips_empty_fields_and_repeated_names() {
        assert!(
            parse_remote_v("origin\t  (fetch)\n").is_empty(),
            "empty url"
        );
        assert!(
            parse_remote_v("\tgit@github.com:acme/api.git (fetch)\n").is_empty(),
            "empty name"
        );
        assert_eq!(
            parse_remote_v(
                "origin\tgit@github.com:acme/api.git (fetch)\norigin\tgit@github.com:acme/other.git (fetch)\n"
            ),
            vec![Remote {
                name: "origin".to_string(),
                url: "git@github.com:acme/api.git".to_string(),
            }],
            "the first fetch line per name wins"
        );
    }

    fn identity(transport: RemoteTransport, host: &str, path: &str) -> Option<RemoteIdentity> {
        Some(RemoteIdentity {
            transport,
            host: host.to_string(),
            path: path.to_string(),
        })
    }

    #[test]
    fn remote_urls_parse_to_identities() {
        use RemoteTransport::{Https, Ssh};
        let cases: &[(&str, Option<RemoteIdentity>)] = &[
            (
                "git@github.com:Acme/Api.git",
                identity(Ssh, "github.com", "acme/api"),
            ),
            (
                "ssh://git@github.com:22/acme/api",
                identity(Ssh, "github.com", "acme/api"),
            ),
            (
                "ssh://github.com/acme/api.git",
                identity(Ssh, "github.com", "acme/api"),
            ),
            (
                "https://user@bitbucket.org/acme/api/",
                identity(Https, "bitbucket.org", "acme/api"),
            ),
            (
                "https://github.com/acme/api",
                identity(Https, "github.com", "acme/api"),
            ),
            (
                "https://GitHub.com:443/Acme/API.git/",
                identity(Https, "github.com", "acme/api"),
            ),
            (
                "git@github-work:acme/api.git",
                identity(Ssh, "github-work", "acme/api"),
            ),
            (
                "github.com:/acme/api.git",
                identity(Ssh, "github.com", "acme/api"),
            ),
            // No identity: local paths, file://, other schemes, wrong segment counts.
            ("/srv/git/api.git", None),
            ("./relative/api", None),
            ("file:///srv/git/api.git", None),
            ("git://github.com/acme/api.git", None),
            ("http://github.com/acme/api.git", None),
            ("C:/repos/api", None),
            ("https://github.com/acme/api/extra", None),
            ("https://github.com/acme", None),
            ("git@github.com:acme.git", None),
            ("https:///acme/api", None),
            ("", None),
            // A `/` or a `\` before the first `:` makes a local path, each on
            // its own — neither needs the other.
            ("local/dir:acme/api", None),
            ("local\\dir:acme/api", None),
            // An empty segment between slashes is a third segment.
            ("https://github.com/acme//api", None),
            ("https://github.com/acme/.git", None),
            ("https://github.com/", None),
        ];
        for (url, expected) in cases {
            assert_eq!(&parse_remote_url(url), expected, "{url:?}");
        }
    }

    /// Over a real repository: two remotes, their fetch URLs, one spawn.
    #[test]
    fn remote_urls_reads_every_remote_of_a_real_repository() {
        let tmp = TempDir::new().unwrap();
        let root = init_repo(tmp.path());
        git(
            &["remote", "add", "origin", "git@github.com:acme/api.git"],
            &root,
        );
        git(
            &["remote", "add", "ada", "https://github.com/ada/api.git"],
            &root,
        );
        let common = git_common_dir(&root).expect("a repository");
        let remotes = remote_urls(&common);
        let names: Vec<&str> = remotes.iter().map(|r| r.name.as_str()).collect();
        assert!(
            names.contains(&"origin") && names.contains(&"ada"),
            "{names:?}"
        );
        let origin = remotes.iter().find(|r| r.name == "origin").unwrap();
        assert_eq!(origin.url, "git@github.com:acme/api.git");
    }

    // ---------------------------------------------------------------
    // The arms a healthy repository never takes: unreadable output, a git
    // that cannot be started, values set to nothing.
    // ---------------------------------------------------------------

    /// A git directory no process can be started against: an argument holding
    /// a NUL byte is refused before `git` is spawned.
    fn unspawnable() -> RepoId {
        RepoId(PathBuf::from("no\0where"))
    }

    /// Breaks a repository's own configuration, so every git command in it
    /// exits non-zero whatever the system and user configuration say.
    fn break_config(root: &Path) {
        fs::write(root.join(".git/config"), "[broken\n").unwrap();
    }

    #[test]
    fn printed_value_is_trimmed_and_none_when_blank_or_not_utf8() {
        assert_eq!(printed_value(b"main\n".to_vec()).as_deref(), Some("main"));
        assert_eq!(printed_value(b"  a b \n".to_vec()).as_deref(), Some("a b"));
        assert_eq!(printed_value(Vec::new()), None);
        assert_eq!(printed_value(b" \n".to_vec()), None);
        assert_eq!(printed_value(vec![b'm', 0xff, b'\n']), None);
    }

    #[test]
    fn default_branch_prefers_the_remote_head_stripped_of_its_remote() {
        let tmp = TempDir::new().unwrap();
        let root = init_repo(tmp.path());
        git(&["config", "init.defaultBranch", "configured"], &root);
        git(
            &[
                "symbolic-ref",
                "refs/remotes/origin/HEAD",
                "refs/remotes/origin/trunk",
            ],
            &root,
        );
        let common = git_common_dir(&root).unwrap();
        assert_eq!(default_branch(&common).as_deref(), Some("trunk"));
        assert_eq!(
            symbolic_ref(&common, "refs/remotes/origin/HEAD").as_deref(),
            Some("origin/trunk")
        );
        // HEAD is symbolic too, and has no `origin/` to strip.
        assert_eq!(symbolic_ref(&common, "HEAD").as_deref(), Some("main"));
    }

    /// The system configuration may name a default branch (Apple's git does),
    /// so the fallback past it is only reached deterministically by setting
    /// the repository's own value to nothing.
    #[test]
    fn default_branch_reads_the_checked_out_branch_when_the_configured_one_is_empty() {
        let tmp = TempDir::new().unwrap();
        let root = init_repo(tmp.path());
        git(&["config", "init.defaultBranch", ""], &root);
        let common = git_common_dir(&root).unwrap();
        assert_eq!(config_get(&common, "init.defaultBranch"), None);
        assert_eq!(default_branch(&common).as_deref(), Some("main"));

        // A detached HEAD names no branch, so nothing is left to answer with.
        git(&["checkout", "--detach"], &root);
        assert_eq!(current_branch(&root), None);
        assert_eq!(default_branch(&common), None);
    }

    #[test]
    fn current_branch_is_none_where_git_fails_or_cannot_start() {
        let tmp = TempDir::new().unwrap();
        let root = init_repo(&tmp.path().join("repo"));
        assert_eq!(current_branch(&root).as_deref(), Some("main"));
        break_config(&root);
        assert_eq!(current_branch(&root), None);
        assert_eq!(current_branch(&tmp.path().join("missing")), None);
    }

    #[test]
    fn default_branch_is_none_when_the_repository_cannot_be_read() {
        let tmp = TempDir::new().unwrap();
        let root = init_repo(tmp.path());
        let common = git_common_dir(&root).unwrap();
        break_config(&root);
        assert_eq!(config_get(&common, "init.defaultBranch"), None);
        assert_eq!(symbolic_ref(&common, "HEAD"), None);
        assert_eq!(default_branch(&common), None);
    }

    #[test]
    fn git_identity_is_none_when_both_values_are_empty_or_unreadable() {
        let tmp = TempDir::new().unwrap();
        let root = init_repo(tmp.path());
        git(&["config", "user.name", ""], &root);
        assert_eq!(
            git_identity(&root),
            Some(crate::identity::Author {
                name: None,
                email: Some("test@example.com".to_string()),
            })
        );
        git(&["config", "user.email", ""], &root);
        assert_eq!(git_identity(&root), None);

        break_config(&root);
        assert_eq!(git_config_value(&root, "user.name"), None);
        assert_eq!(git_identity(&root), None);
    }

    #[test]
    fn main_worktree_is_the_parent_of_a_dot_git_directory_only() {
        let of = |path: &str| main_worktree_for_common_dir(Path::new(path));
        assert_eq!(of("/repo/.git"), PathBuf::from("/repo"));
        assert_eq!(of(".git"), PathBuf::from(""));
        assert_eq!(
            of("/repo/.git/modules/sub"),
            PathBuf::from("/repo/.git/modules/sub")
        );
        assert_eq!(of("/repo/bare.git"), PathBuf::from("/repo/bare.git"));
        assert_eq!(of("/"), PathBuf::from("/"));
    }

    #[test]
    fn markdown_files_is_none_outside_a_repository() {
        let tmp = TempDir::new().unwrap();
        assert_eq!(markdown_files(tmp.path()), None);
    }

    #[test]
    fn v2_parse_rename_entry_marks_only_its_new_path() {
        let (_branch, st) = parse_status_porcelain_v2(
            "# branch.head main\n\
             2 R. N... 100644 100644 100644 aaaa bbbb R100 \
             openspec/changes/foo/b.md\topenspec/changes/bar/a.md\n",
            &ids(&["foo", "bar"]),
        );
        assert!(st.dirty);
        assert_eq!(st.spec_state("foo"), SpecCommitState::Modified);
        assert_eq!(st.spec_state("bar"), SpecCommitState::Committed);
    }

    #[test]
    fn worktree_porcelain_branch_with_no_name_reads_as_no_branch() {
        let infos = parse_worktree_porcelain("worktree /tmp/x\nbranch refs/heads/\n", None);
        assert_eq!(infos.len(), 1);
        assert_eq!(infos[0].branch, None);
    }

    /// A branch name need not be UTF-8. It is written straight into `HEAD`
    /// here, since a filesystem may refuse such a name for a loose ref.
    #[test]
    fn worktree_list_is_empty_when_git_prints_a_branch_that_is_not_utf8() {
        let tmp = TempDir::new().unwrap();
        let root = init_repo(tmp.path());
        let common = git_common_dir(&root).unwrap();
        assert_eq!(worktree_list(&common).len(), 1);
        fs::write(root.join(".git/HEAD"), b"ref: refs/heads/caf\xe9\n").unwrap();
        assert!(worktree_list(&common).is_empty());
    }

    #[test]
    fn remotes_are_empty_where_git_fails() {
        let tmp = TempDir::new().unwrap();
        let bogus = RepoId(tmp.path().join("nope/.git"));
        assert!(remote_urls(&bogus).is_empty());
        assert!(remotes(&bogus).is_empty());

        let root = init_repo(&tmp.path().join("repo"));
        git(
            &["remote", "add", "origin", "git@example.com:a/b.git"],
            &root,
        );
        let common = git_common_dir(&root).unwrap();
        assert_eq!(
            remotes(&common),
            std::collections::HashSet::from(["origin".to_string()])
        );
    }

    /// The graph log names its remotes only to classify the decorations of
    /// commits it read: where the log itself fails there are none, and the
    /// second git process is never started.
    #[test]
    fn a_graph_log_that_fails_reads_no_remotes() {
        invocation_log::enable();
        let tmp = TempDir::new().unwrap();
        let bogus = RepoId(tmp.path().join("nope/.git"));
        let mark = invocation_log::mark();

        assert!(commit_log(&bogus, 10).is_empty());

        let spawned: Vec<String> = invocation_log::recorded_since(mark)
            .into_iter()
            .filter(|invocation| invocation.anchor == bogus.0)
            .map(|invocation| invocation.args[0].clone())
            .collect();
        assert_eq!(spawned, ["log"]);
    }

    /// A lifecycle walk git could not answer is a failure to retry, never the
    /// empty answer a repository with no changes gives.
    #[test]
    fn a_lifecycle_walk_that_fails_is_an_error_and_not_an_empty_answer() {
        let tmp = TempDir::new().unwrap();
        let bogus = RepoId(tmp.path().join("nope/.git"));
        assert_eq!(
            change_lifecycle_checked(&bogus),
            Err(LifecycleError::CommandFailed)
        );

        let root = init_repo(&tmp.path().join("repo"));
        let common = git_common_dir(&root).unwrap();
        assert_eq!(change_lifecycle_checked(&common), Ok(Vec::new()));
        break_config(&root);
        assert_eq!(
            change_lifecycle_checked(&common),
            Err(LifecycleError::CommandFailed)
        );
    }

    #[test]
    fn a_repo_id_gives_up_the_path_it_wraps() {
        let id = RepoId(PathBuf::from("/repo/.git"));
        assert_eq!(id.into_path_buf(), PathBuf::from("/repo/.git"));
    }

    #[test]
    fn the_toplevel_is_the_worktree_root_from_any_folder_inside_it_and_none_outside() {
        let tmp = TempDir::new().unwrap();
        let root = init_repo(&tmp.path().join("repo"));
        fs::create_dir_all(root.join("a/b")).unwrap();
        assert_eq!(worktree_toplevel(&root.join("a/b")), Some(root.clone()));
        assert_eq!(worktree_toplevel(&root), Some(root));

        let outside = tmp.path().join("plain");
        fs::create_dir_all(&outside).unwrap();
        assert_eq!(worktree_toplevel(&outside), None);
    }

    /// A status git could not give is no answer at all, where the degrading
    /// read reports a clean, branchless worktree.
    #[test]
    fn a_status_read_that_fails_is_none_and_degrades_to_clean() {
        let tmp = TempDir::new().unwrap();
        let outside = tmp.path().join("plain");
        fs::create_dir_all(&outside).unwrap();
        assert_eq!(try_worktree_branch_and_status(&outside, &[]), None);
        assert_eq!(
            worktree_branch_and_status(&outside, &[]),
            (BranchState::default(), WorktreeStatus::default())
        );

        let root = init_repo(&tmp.path().join("repo"));
        let (branch, status) =
            try_worktree_branch_and_status(&root, &[]).expect("a repository answers");
        assert_eq!(branch.head.as_deref(), Some("main"));
        assert_eq!(status, WorktreeStatus::clean());
    }

    #[test]
    fn markdown_files_are_the_tracked_and_unignored_ones_sorted_whatever_their_case() {
        let tmp = TempDir::new().unwrap();
        let root = init_repo(tmp.path());
        fs::create_dir_all(root.join("docs")).unwrap();
        fs::write(root.join(".gitignore"), "ignored.md\n").unwrap();
        fs::write(root.join("tracked.md"), "t").unwrap();
        fs::write(root.join("code.rs"), "c").unwrap();
        git(&["add", "."], &root);
        git(&["commit", "-m", "files"], &root);
        fs::write(root.join("docs/UNTRACKED.MD"), "u").unwrap();
        fs::write(root.join("ignored.md"), "i").unwrap();

        assert_eq!(
            markdown_files(&root),
            Some(vec![
                "docs/UNTRACKED.MD".to_string(),
                "tracked.md".to_string()
            ])
        );
    }

    #[test]
    fn parse_remote_v_skips_a_line_with_no_url() {
        assert!(parse_remote_v("origin (fetch)\n").is_empty());
    }

    #[test]
    fn decorations_classify_a_bare_head_remote_and_slashed_local_branches() {
        let remotes = std::collections::HashSet::from(["origin".to_string()]);
        let named = |name: &str, kind: RefKind| CommitRef {
            name: name.to_string(),
            kind,
        };
        assert_eq!(
            parse_decorations(
                "HEAD, grafted, tag: v1, replaced, origin/main, feature/foo, main",
                &remotes
            ),
            [
                named("HEAD", RefKind::Head),
                named("v1", RefKind::Tag),
                named("origin/main", RefKind::RemoteBranch),
                named("feature/foo", RefKind::LocalBranch),
                named("main", RefKind::LocalBranch),
            ]
        );
    }

    #[test]
    fn commit_logs_of_a_repository_with_no_commits_are_empty() {
        let tmp = TempDir::new().unwrap();
        let root = init_unborn_repo(tmp.path());
        let common = git_common_dir(&root).unwrap();
        assert!(commit_log(&common, 10).is_empty());
        assert_eq!(commit_log_authored_checked(&common, 10), Ok(Vec::new()));
    }

    /// A subject in another encoding, with no encoding header to convert it
    /// by, reaches the log as it was written.
    #[test]
    fn a_subject_that_is_not_utf8_empties_the_graph_log_but_not_the_authored_one() {
        let tmp = TempDir::new().unwrap();
        let root = init_repo(tmp.path());
        // Written as an object, since `git commit` may re-encode a message.
        let tree = rev_parse(&root, "HEAD^{tree}");
        let who = "Test <test@example.com> 1700000000 +0000";
        let mut object = format!("tree {tree}\nauthor {who}\ncommitter {who}\n\n").into_bytes();
        object.extend_from_slice(b"caf\xe9\n");
        let source = tmp.path().join("commit-object");
        fs::write(&source, object).unwrap();
        let written = Command::new("git")
            .args(["hash-object", "-t", "commit", "-w"])
            .arg(&source)
            .current_dir(&root)
            .output()
            .expect("git hash-object");
        assert!(written.status.success());
        let id = String::from_utf8(written.stdout).unwrap();
        git(&["branch", "latin1", id.trim()], &root);
        let common = git_common_dir(&root).unwrap();
        assert!(commit_log(&common, 10).is_empty());
        let authored = commit_log_authored_checked(&common, 10).unwrap();
        let subjects: Vec<&str> = authored.iter().map(|c| c.subject.as_str()).collect();
        assert_eq!(subjects.len(), 2);
        assert!(subjects.contains(&"caf\u{fffd}"), "{subjects:?}");
    }

    #[test]
    fn reads_fail_when_git_cannot_be_started() {
        let nowhere = unspawnable();
        let sha = "0123456789abcdef0123456789abcdef01234567";
        assert_eq!(
            commit_log_authored_checked(&nowhere, 10),
            Err(LifecycleError::CommandFailed)
        );
        assert_eq!(
            commit_base(&nowhere, sha),
            Err(CommitReadError::CommandFailed)
        );
        let base = CommitBase {
            revisions: vec![sha.to_string()],
        };
        assert_eq!(
            commit_file_list(&nowhere, &base),
            Err(CommitReadError::CommandFailed)
        );
        assert_eq!(
            cat_file(&nowhere, "--batch", &[]),
            Err(CommitReadError::CommandFailed)
        );
        let stream = read_stream(&nowhere, &["log"], |_| Consumed {
            value: (),
            stopped: false,
        });
        assert_eq!(stream.err(), Some(CommitReadError::CommandFailed));
        assert!(task_completion_history(&nowhere, "30 days ago").is_empty());
    }

    #[test]
    fn cat_file_fails_when_git_exits_non_zero() {
        let tmp = TempDir::new().unwrap();
        let bogus = RepoId(tmp.path().join("nope/.git"));
        // No ids, so the write cannot fail first: the exit status decides.
        assert_eq!(
            cat_file(&bogus, "--batch", &[]),
            Err(CommitReadError::CommandFailed)
        );
    }

    #[test]
    fn file_blobs_fail_when_the_id_read_cannot_start_or_exits_non_zero() {
        let tmp = TempDir::new().unwrap();
        let root = init_repo(tmp.path());
        commit_file(&root, "a.md", "a\n", "a");
        let common = git_common_dir(&root).unwrap();
        let sha = rev_parse(&root, "HEAD");
        // The commit itself reads, so each failure is the id read's own: a
        // path git cannot be handed, then one it refuses as outside the
        // repository.
        assert_eq!(
            commit_file_blobs(&common, &sha, "a\0.md", None).err(),
            Some(CommitReadError::CommandFailed)
        );
        assert_eq!(
            commit_file_blobs(&common, &sha, "../outside.md", None).err(),
            Some(CommitReadError::CommandFailed)
        );
        assert!(commit_file_blobs(&common, &sha, "a.md", None).is_ok());
    }

    #[test]
    fn a_raw_record_without_its_five_fields_is_refused() {
        let mut none = std::iter::empty();
        assert_eq!(parse_raw_record(b":100644 100644 aaaa M", &mut none), None);
        assert_eq!(
            parse_raw_record(b":100644 100644 aaaa bbbb M extra", &mut none),
            None
        );
    }

    #[test]
    fn an_eager_file_whose_text_holds_no_diff_keeps_its_content() {
        let reading = Reading {
            index: 0,
            sections_left: 0,
            text: Some(b"not a diff\n".to_vec()),
        };
        let mut contents = [DiffContent::Withheld];
        reading.finish(&mut ByteBudget::default(), &mut contents);
        assert_eq!(contents, [DiffContent::Withheld]);
    }

    #[test]
    fn lifecycle_rows_need_a_header_whose_timestamp_parses() {
        let raw = "A\topenspec/changes/orphan/proposal.md\n\
                   \u{1e}not-a-time\u{1f}Ann\u{1f}ann@x\n\
                   A\topenspec/changes/undated/proposal.md\n\
                   \u{1e}100\u{1f}Bob\u{1f}\n\
                   no tab here\n\
                   A\topenspec/changes\n\
                   A\topenspec/changes/dated/proposal.md\n";
        let rows = parse_lifecycle(raw);
        assert_eq!(rows.len(), 1, "{rows:?}");
        assert_eq!(rows[0].change_name, "dated");
        assert_eq!(rows[0].created_at, Some(100));
        assert_eq!(
            rows[0].created_by,
            Some(crate::identity::Author {
                name: Some("Bob".to_string()),
                email: None,
            })
        );
        assert_eq!(rows[0].archived_at, None);
    }

    #[test]
    fn nothing_under_the_archive_directory_names_an_active_change() {
        assert_eq!(active_change_name("openspec/changes/archive/x"), None);
        assert_eq!(
            active_change_name("openspec/changes/archive/x/tasks.md"),
            None
        );
        assert_eq!(active_change_name("openspec/changes"), None);
        assert_eq!(
            active_change_name("openspec/changes/foo/tasks.md").as_deref(),
            Some("foo")
        );
    }

    #[test]
    fn a_commit_activity_line_needs_a_date() {
        assert_eq!(parse_commit_activity_line(""), None);
        assert_eq!(parse_commit_activity_line(" \u{1f}Ann\u{1f}ann@x"), None);
        assert_eq!(
            parse_commit_activity_line("2025-03-01T10:00:00+00:00\u{1f}\u{1f}ann@x"),
            Some((
                "2025-03-01T10:00:00+00:00".to_string(),
                crate::identity::Author {
                    name: None,
                    email: Some("ann@x".to_string()),
                }
            ))
        );
    }

    #[test]
    fn a_task_history_record_with_no_object_id_is_skipped() {
        let raw = "\u{1e}aaaa\u{1f}100\u{1f}Ann\u{1f}ann@x\0\n:M\0openspec/changes/foo/tasks.md\0";
        let walk = parse_task_history(raw.as_bytes());
        assert_eq!(walk.len(), 1);
        assert_eq!(walk[0].timestamp, 100);
        assert_eq!(walk[0].touches, []);
    }

    #[test]
    fn batch_replies_stop_at_a_header_that_is_not_utf8_or_a_body_cut_short() {
        let id = "aaaa";
        // An id with no reply read for it reads as a missing object.
        assert_eq!(parse_batch_replies(b"aaaa blob \xff\nxx\n", &[id]), [None]);
        assert_eq!(parse_batch_replies(b"aaaa blob 5\nxx\n", &[id]), [None]);
        assert_eq!(
            parse_batch_replies(b"aaaa blob 2\nxx\n", &[id]),
            [Some(&b"xx"[..])]
        );
    }

    /// A walk that names a blob, over a blob read that fails or answers.
    #[test]
    fn task_history_is_empty_when_the_blob_read_fails() {
        let id = "a".repeat(40);
        let walk = format!(
            "{TASK_HISTORY_RS}{}{TASK_HISTORY_US}1700000000{TASK_HISTORY_US}Ann{TASK_HISTORY_US}ann@example.com\0\n:000000 100644 {} {id} A\0openspec/changes/foo/tasks.md\0",
            "c".repeat(40),
            "0".repeat(40),
        );

        let read = task_history_of(walk.as_bytes(), |ids| {
            assert_eq!(ids, [id.as_str()]);
            Ok(format!("{id} blob 8\n- [x] a\n\n").into_bytes())
        });
        assert_eq!(read.len(), 1, "{read:?}");
        assert_eq!(
            (read[0].0, read[0].1.as_str(), read[0].2),
            (1_700_000_000, "foo", 1)
        );

        let failed = task_history_of(walk.as_bytes(), |_| Err(CommitReadError::CommandFailed));
        assert!(failed.is_empty());
    }

    /// A reader that panics while it holds the log poisons its lock; every
    /// access recovers the log rather than passing the panic on.
    #[test]
    fn the_invocation_log_survives_a_panic_that_poisoned_it() {
        invocation_log::enable();
        let poisoned = std::panic::catch_unwind(|| invocation_log::recorded_since(usize::MAX));
        assert!(poisoned.is_err());

        let tmp = TempDir::new().unwrap();
        let mark = invocation_log::mark();
        assert_eq!(git_common_dir(tmp.path()), None);
        let recorded = invocation_log::recorded_since(mark)
            .into_iter()
            .filter(|i| i.anchor == tmp.path())
            .map(|i| i.args)
            .collect::<Vec<_>>();
        assert_eq!(recorded, [["rev-parse", "--git-common-dir"]]);
    }
}
