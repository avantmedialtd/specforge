// Mirrors the public structs in `openspec-core`.
// Field names use camelCase per the serde rename_all on each struct.

export interface WorkspaceFolder {
    uri: string
    name: string
}

/// Curated tint palette for top-level workspace/repo rows. Mirrors the
/// `PaletteColor` enum in `crates/openspec-core/src/types.rs`.
export type PaletteColor =
    | "indigo"
    | "blue"
    | "teal"
    | "green"
    | "amber"
    | "orange"
    | "rose"
    | "purple"

export const PALETTE_COLORS: PaletteColor[] = [
    "indigo",
    "blue",
    "teal",
    "green",
    "amber",
    "orange",
    "rose",
    "purple",
]

export interface RegisteredWorkspace {
    uri: string
    name: string
    isMissing: boolean
    /// Configured display-name override from the presentation store, if any.
    displayName: string | null
    /// Configured tint colour from the presentation store, if any.
    color: PaletteColor | null
    /// Canonical path to the workspace's git common directory if it lives
    /// inside a repository; null for flat workspaces. The frontend uses this
    /// to decide whether to address the per-workspace or per-repo
    /// presentation key when editing this row.
    repoId: string | null
    /// True when the user has parked this row. Disabled workspaces are omitted
    /// from the tree pane's aggregated view but kept here, flagged, because
    /// Settings is where the toggle that brings them back lives.
    disabled: boolean
}

export interface Task {
    text: string
    completed: boolean
    indent: number
    lineNumber: number
}

export interface Section {
    title: string
    tasks: Task[]
}

export interface ArtifactStatus {
    proposal: boolean
    specs: string[]
    design: boolean
    tasks: boolean
}

export interface ChangeData {
    changeId: string
    title: string | null
    sections: Section[]
    totalTasks: number
    completedTasks: number
    artifacts: ArtifactStatus
    workspace: WorkspaceFolder
}

// -------------------------------------------------------------------------
// Repo / logical-change / instance shapes (mirrors crates/openspec-core/src/repo_view.rs)
// -------------------------------------------------------------------------

export type DivergenceLabel = "diverged" | "staleVsArchived"

/// Git commit state of one worktree's copy of a change's
/// `openspec/changes/<id>/` directory. `untracked` means the directory exists
/// on disk but git has never seen it (a brand-new spec living only in a
/// worktree); `modified` means tracked files have uncommitted edits.
/// Mirrors `SpecCommitState` in `crates/openspec-core/src/git.rs`.
export type SpecCommitState = "committed" | "modified" | "untracked"

export interface ChangeInstance {
    worktreePath: string
    branch: string | null
    isMainWorktree: boolean
    isDefaultBranch: boolean
    isArchivedHere: boolean
    change: ChangeData
    modifiedAt: number
    divergence: DivergenceLabel | null
    /// Commit state of this instance's spec directory in its worktree.
    specCommitState: SpecCommitState
}

export interface LogicalChange {
    name: string
    instances: ChangeInstance[]
}

export interface RepoView {
    repoId: string
    mainWorktree: string
    name: string
    defaultBranch: string | null
    active: LogicalChange[]
    // Archived changes are not carried here — they are browsed in the Archive
    // view, loaded lazily per top-level row via `listArchivedRows` (see
    // `ArchivedChangeRow`). The core keeps an in-memory archived set for
    // its event diff but does not serialize it.
    /// Configured display-name override; null falls back to `name`.
    displayName: string | null
    /// Configured tint colour for the top-level row.
    color: PaletteColor | null
    /// True when any worktree of the repository has an uncommitted change
    /// (staged, unstaged, or untracked) — the whole-repo dirty rollup.
    dirty: boolean
    /// Worktree paths that are individually dirty; powers the rollup tooltip.
    dirtyWorktrees: string[]
    /// True when any change instance in the repository has a spec commit state
    /// other than `committed`.
    hasUncommittedSpecs: boolean
    /// Every tracked worktree of the repository — user-registered *and*
    /// registry-discovered — in the order the aggregator saw them.
    ///
    /// The frontend's only sight of a discovered worktree. `active` carries
    /// only worktrees hosting an ACTIVE change, and `list_workspaces` returns
    /// only user-registered folders, so neither pool contains the worktree a
    /// change was archived from once its branch stops hosting active work —
    /// which is exactly the worktree a today's-ships link names.
    worktrees: string[]
    /// True when any tracked worktree holds an `openspec/` folder. False for a
    /// git repository registered without OpenSpec: its row shows the
    /// "no OpenSpec" marker in place of a change count. Read from disk on
    /// every aggregation, never stored.
    hasOpenSpec: boolean
}

export type WorkspaceView =
    | ({ kind: "repo" } & RepoView)
    | {
          kind: "flat"
          workspace: WorkspaceFolder
          changes: ChangeData[]
          displayName: string | null
          color: PaletteColor | null
          /// Whether this folder holds `openspec/`; see `RepoView.hasOpenSpec`.
          hasOpenSpec: boolean
      }

/// Lightweight summary of one archived change for the Archive browser.
/// Mirrors `ArchivedChangeSummary` in `crates/openspec-core/src/types.rs`.
/// Built from the archive directory name plus a heading-only read of
/// `proposal.md` — never a full change parse.
export interface ArchivedChangeSummary {
    /// Logical change id (the directory name with any `YYYY-MM-DD-` prefix stripped).
    id: string
    /// Archive date `YYYY-MM-DD` from the directory-name prefix; null for a
    /// legacy archive directory with no date prefix.
    date: string | null
    /// Title from the change's `proposal.md` heading, if present.
    title: string | null
    /// The directory's own name under `openspec/changes/archive/`, verbatim.
    /// Carried rather than reassembled from `id` + `date`: the date strip is a
    /// single anchored match, so an id that itself begins with a date-shaped
    /// prefix only round-trips when stripped exactly once.
    dirName: string
}

/// Which top-level row an archive listing is scoped to. Mirrors `ArchiveScope`
/// in `crates/openspec-core/src/types.rs`.
export type ArchiveScope =
    | { kind: "repo"; repoId: string }
    | { kind: "flat"; workspace: string }

/// One worktree's copy of an archived change. Mirrors `ArchivedChangeCopy` in
/// `crates/openspec-core/src/types.rs`. The `(worktreePath, archiveDir)` pair —
/// not the logical id — is what addresses a read.
export interface ArchivedChangeCopy {
    /// Canonical path of the tracked worktree holding this copy.
    worktreePath: string
    /// This copy's archive directory name within that worktree.
    archiveDir: string
    /// This copy's own archive date; two worktrees can archive one change on
    /// different days, so a copy's date need not be the row's.
    date: string | null
}

/// One logical archived change, pooled across a top-level row's tracked
/// worktrees. Mirrors `ArchivedChangeRow` in `crates/openspec-core/src/types.rs`.
export interface ArchivedChangeRow {
    /// The bare logical change id every copy shares.
    id: string
    /// Display/ordering date — the NEWEST across the row's copies; null only
    /// when every copy is an un-dated legacy directory.
    date: string | null
    /// Title from the first copy (in `copies` order) that has one.
    title: string | null
    /// Every copy this row collapsed, in a deterministic total order.
    copies: ArchivedChangeCopy[]
}

/// Which top-level row a workspace-file listing is scoped to. Mirrors
/// `FileScope` in `crates/openspec-core/src/types.rs` — the file browser's
/// counterpart to `ArchiveScope`, and shaped identically so both surfaces send
/// one discriminated union.
export type FileScope =
    | { kind: "repo"; repoId: string }
    | { kind: "flat"; workspace: string }

/// One worktree's copy of a workspace markdown file. Mirrors
/// `WorkspaceFileCopy` in `crates/openspec-core/src/types.rs`. The
/// `(worktreePath, row path)` pair — not the path alone — is what addresses a
/// read.
export interface WorkspaceFileCopy {
    /// Canonical path of the tracked worktree holding this copy.
    worktreePath: string
}

/// One markdown file of a repository, pooled across its tracked worktrees and
/// de-duplicated on the root-relative path. Mirrors `WorkspaceFileRow` in
/// `crates/openspec-core/src/types.rs`.
export interface WorkspaceFileRow {
    /// Root-relative, forward-slash path every copy shares.
    path: string
    /// Every copy this row collapsed, in a deterministic total order.
    copies: WorkspaceFileCopy[]
    /// True when the row has more than one copy and their on-disk contents are
    /// not all identical. States only *that* they differ — never which is newer
    /// or authoritative.
    differs: boolean
}

// -------------------------------------------------------------------------
// Commit-graph shapes (mirrors crates/openspec-core/src/git.rs + graph.rs)
// -------------------------------------------------------------------------

/// Kind of a ref decoration on a commit. Mirrors the `RefKind` enum
/// (serialised camelCase as a bare string).
export type RefKind = "localBranch" | "remoteBranch" | "tag" | "head"

export interface CommitRef {
    name: string
    kind: RefKind
}

/// A git trailer — a `Key: value` line from a commit message's last paragraph.
export interface Trailer {
    key: string
    value: string
}

export interface LaidOutCommit {
    id: string
    parents: string[]
    author: string
    /// Author date, ISO-8601.
    date: string
    subject: string
    refs: CommitRef[]
    /// Git trailers from the message's last paragraph, in git's order.
    trailers: Trailer[]
    /// Index in display order (0 = newest).
    row: number
    /// Lane the commit occupies.
    column: number
}

/// A line segment in the band between rows `band` and `band + 1`, running
/// from `fromColumn` (top) to `toColumn` (bottom).
export interface EdgeSegment {
    band: number
    fromColumn: number
    toColumn: number
}

export interface CommitGraph {
    commits: LaidOutCommit[]
    edges: EdgeSegment[]
    /// Columns the renderer must size for.
    laneCount: number
    /// True when the window was capped — older history exists below.
    truncated: boolean
}

// -------------------------------------------------------------------------
// Diff model (mirrors crates/openspec-core/src/diff.rs)
// -------------------------------------------------------------------------

/// What a diff did to one file. `similarity` is git's percentage for a rename
/// or a copy, null when the source gives none.
export type FileStatus =
    | { kind: "added" }
    | { kind: "modified" }
    | { kind: "deleted" }
    | { kind: "renamed"; similarity: number | null }
    | { kind: "copied"; similarity: number | null }
    | { kind: "modeChanged" }
    | { kind: "typeChanged" }

/// A file's content. `hunks` may be empty (no textual change); `withheld` was
/// held back by the budgets and loads on request; `tooLarge` lies past a
/// ceiling or had its patch omitted by a provider; `binary` has no text.
export type DiffContent =
    | { kind: "hunks"; hunks: Hunk[] }
    | { kind: "withheld" }
    | { kind: "tooLarge" }
    | { kind: "binary" }

export type LineKind = "context" | "added" | "removed"

/// One diff line, numbered from its hunk's ranges: a context line carries both
/// numbers, a removed line only `oldNo`, an added line only `newNo`.
/// `noNewline` is present, and true, only on a line that ends its file without
/// a newline.
export interface Line {
    kind: LineKind
    oldNo: number | null
    newNo: number | null
    text: string
    noNewline?: true
}

export interface Hunk {
    oldStart: number
    oldLines: number
    newStart: number
    newLines: number
    /// The heading after the second `@@`, null when the header has none.
    section: string | null
    lines: Line[]
}

/// One file of a diff. `oldPath` is null for an added file and `newPath` for a
/// deleted one; modes are git's octal strings, null when the source gives
/// none; counts are null when the source gives none (a binary file).
export interface DiffFile {
    oldPath: string | null
    newPath: string | null
    oldMode: string | null
    newMode: string | null
    status: FileStatus
    additions: number | null
    deletions: number | null
    content: DiffContent
}

// -------------------------------------------------------------------------
// Dashboard shapes (mirrors crates/openspec-core/src/dashboard.rs)
// -------------------------------------------------------------------------

export interface SummaryMetrics {
    activeChanges: number
    completedTasks: number
    totalTasks: number
    /// 0..=100; 0 when totalTasks is 0.
    taskPercent: number
    specsTouching: number
    repoCount: number
    worktreeCount: number
    flatCount: number
}

/// One top-level entry's counts. Unordered: nothing renders these as a list any
/// more, so the payload carries no ordering to depend on.
export interface RepoBreakdown {
    label: string
    activeCount: number
    archivedCount: number
}

export interface ShipEntry {
    /// Bare logical change id (date prefix stripped) — for display and to
    /// address the change in navigation.
    changeId: string
    title: string | null
    workspaceLabel: string
    /// Git common dir of the owning repository — the identity of the top-level
    /// row this ship belongs to, matching `RepoView.repoId` and
    /// `RegisteredWorkspace.repoId`. Ships come only from repositories (a flat
    /// workspace has no archive section), so this is never null.
    repoId: string
    /// Registered workspace (worktree) path whose openspec/changes/archive/
    /// holds the change — the Archive browser opens scoped to it.
    worktreePath: string
    /// The dated `YYYY-MM-DD-<id>` archive directory name, addressing the
    /// archive entry for the Archive reader.
    archiveDir: string
    /// Git-recovered archival instant (epoch seconds); null when git could not
    /// supply it (then no relative time is shown).
    archivedAt: number | null
}

export interface DashboardData {
    summary: SummaryMetrics
    /// Every top-level entry's counts, in full. Pure data with no presentation
    /// of its own — no surface renders it as a breakdown; the Dashboard's
    /// footnote reduces it for the registry-wide archived total.
    repos: RepoBreakdown[]
    todaysShips: ShipEntry[]
    progress: ProgressData
}

// -------------------------------------------------------------------------
// Commit garden (mirrors crates/openspec-core/src/garden.rs)
// -------------------------------------------------------------------------

/// One commit, laid out as a node in a workspace's today-graph and attributed
/// to an author (mirrors the rail's laid-out commit plus attribution fields).
export interface GardenCommit {
    /// Commit sha — stable node identity / React key. Never displayed as text.
    id: string
    /// Row in display order (0 = newest).
    row: number
    /// Lane (column) the node occupies.
    column: number
    subject: string
    /// Branch/tag/HEAD decorations on this commit.
    refs: CommitRef[]
    /// Author date, ISO-8601; the frontend formats the local time on hover.
    date: string
    /// Raw author display, surfaced on hover.
    author: string
    /// Stable attribution key seeding the node's colour.
    authorKey: string
    /// Whether this commit resolves to "me" (rendered in the app accent).
    isMe: boolean
}

/// One workspace's plot in the garden: a faithful today-scoped commit graph.
export interface WorkspaceGarden {
    /// Display label for the entry (matches the tree label).
    label: string
    /// Stable identity for the entry — a repository id, or a flat workspace's
    /// URI. Labels are display names and are not unique, so this is what the
    /// backend's third sort key and this list's React `key` are built on.
    entryKey: string
    /// The entry's registry-wide count of active (non-archived) changes, shown
    /// as the caption's last segment when non-zero. A live state count, not a
    /// today-scoped one — and not the hero's developer-scoped in-flight tile.
    activeCount: number
    /// True when there is nothing to draw today (no commits, non-git, or git
    /// unavailable) — the plot renders a dormant placeholder.
    dormant: boolean
    /// Today's commits, laid out newest-first into lanes.
    commits: GardenCommit[]
    /// Edge segments connecting commits to their parents.
    edges: EdgeSegment[]
    /// Lanes the renderer must size for.
    laneCount: number
}

// -------------------------------------------------------------------------
// Progress layer — mirrors ProgressData in dashboard.rs
// -------------------------------------------------------------------------

/// What was achieved today, with trailing-30-active-day averages. The `*Centi`
/// fields are the average ×100 (integer on the wire so the Rust type stays
/// `Eq`); divide by 100 for display. Change creation is intentionally absent:
/// the hero's second tile shows the live in-flight (active-change) count from
/// the summary metrics, not a today-flow created count. Mirrors
/// `TodayProgress` in `crates/openspec-core/src/dashboard.rs`.
export interface TodayProgress {
    tasksCompleted: number
    changesArchived: number
    commitsLanded: number
    tasksAvgCenti: number
    changesArchivedAvgCenti: number
    commitsAvgCenti: number
}

export interface StreakInfo {
    /// Consecutive active days ending today.
    current: number
    /// Longest run anywhere in the heatmap window.
    longest: number
}

export interface HeatmapCell {
    /// `YYYY-MM-DD` local calendar day.
    day: string
    /// Combined achievements + commits on that day (drives cell intensity).
    count: number
    /// Per-kind breakdown for the drill-down detail strip.
    tasks: number
    ships: number
    commits: number
    created: number
}

export interface ProgressData {
    today: TodayProgress
    streak: StreakInfo
    /// Ascending — oldest day first, today last.
    heatmap: HeatmapCell[]
    /// Scope-aware in-flight (active, non-archived) change count for the hero's
    /// second tile. Everyone → all active changes; Me → changes you created.
    inFlight: number
}

// -------------------------------------------------------------------------
// Developer identity (mirrors crates/openspec-core/src/identity.rs)
// -------------------------------------------------------------------------

/// A raw git identity. Either field may be absent (serde omits `None`).
export interface Author {
    name?: string
    email?: string
}

/// The developer's identity configuration: the canonical display name and every
/// alias identity that resolves to "me" (the first is primary / avatar source).
export interface IdentityConfig {
    displayName: string | null
    aliases: Author[]
}

/// Payload of `get_identity` — the saved config plus the git identities detected
/// across registered workspaces (offered as alias suggestions in Settings).
export interface IdentityInfo {
    config: IdentityConfig
    candidates: Author[]
}

/// The embedded web-server configuration (the desktop "Web UI" toggle).
/// Mirrors `WebServerConfig` in `crates/openspec-app/src/settings.rs`.
export interface WebServerConfig {
    enabled: boolean
    port: number
    tailscale: TailscaleConfig
}

/// Tailscale Serve access settings. Mirrors `TailscaleConfig` in
/// `crates/openspec-app/src/settings.rs`.
export interface TailscaleConfig {
    enabled: boolean
    name: string | null
    allowedLogins: string[]
}

// -------------------------------------------------------------------------
// Tauri event payloads (mirrors crates/specforge/src/events.rs)
// -------------------------------------------------------------------------

export interface CacheUpdatedPayload {
    workspace: string
}

export interface ChangeAddedPayload {
    workspace: string
    changeId: string
}

export interface ChangeArchivedPayload {
    workspace: string
    changeId: string
}

export interface WorkspaceRemovedPayload {
    workspace: string
}

export interface LogicalChangePayload {
    repoId: string
    changeName: string
}

export interface InstancePayload {
    repoId: string
    changeName: string
    worktreePath: string
}

export interface GraphChangedPayload {
    repoId: string
}

// Opt-in Claude usage-quota status line (mirrors `openspec_app::quota`).

export type QuotaStatus = "disabled" | "unauthenticated" | "unavailable" | "ok"

export interface QuotaWindow {
    /** Utilization percent, 0..=100. */
    utilization: number
    /** When the window resets, Unix epoch seconds (for a live countdown). */
    resetsAtUnix: number | null
}

/** A per-model scoped weekly window (e.g. Fable), labeled by model display name. */
export interface ScopedQuotaWindow {
    /** The model this weekly limit is scoped to, by display name. */
    model: string
    /** Utilization percent, 0..=100. */
    utilization: number
    /** When the window resets, Unix epoch seconds (for a live countdown). */
    resetsAtUnix: number | null
}

export interface ClaudeQuotaState {
    status: QuotaStatus
    /** A cached snapshot served after a transient failure (de-emphasize it). */
    stale: boolean
    fiveHour: QuotaWindow | null
    sevenDay: QuotaWindow | null
    /** Per-model scoped weekly windows; empty when the response has none. */
    scoped: ScopedQuotaWindow[]
}

// Opt-in ChatGPT usage-quota status line (mirrors
// `openspec_app::chatgpt_quota`). A twin of the Claude mirror above: it
// reuses the same `QuotaStatus` union and the same `quota-updated` event —
// the ChatGPT poller emits the identical `CacheEvent::QuotaUpdated` variant,
// so no new event name was introduced for this provider.

/** One ChatGPT usage window. Unlike Claude's fixed 5h/7d windows, the server
 *  reports each window's actual length, so `windowSecs` drives the gauge's
 *  time axis instead of a hardcoded duration. */
export interface ChatGptQuotaWindow {
    /** Utilization percent, 0..=100. */
    utilization: number
    /** When the window resets, Unix epoch seconds (for a live countdown). */
    resetsAtUnix: number | null
    /** The window's length in seconds (`limit_window_seconds`). `null` when
     *  the response omits it — frontends fall back to 5h (primary) / 7d
     *  (secondary). */
    windowSecs: number | null
}

export interface ChatGptQuotaState {
    status: QuotaStatus
    /** A cached snapshot served after a transient failure (de-emphasize it). */
    stale: boolean
    primary: ChatGptQuotaWindow | null
    secondary: ChatGptQuotaWindow | null
}

export const EVENT_CACHE_UPDATED = "cache-updated"
export const EVENT_CHANGE_ADDED = "change-added"
export const EVENT_CHANGE_ARCHIVED = "change-archived"
export const EVENT_WORKSPACE_REMOVED = "workspace-removed"
export const EVENT_LOGICAL_CHANGE_ADDED = "logical-change-added"
export const EVENT_LOGICAL_CHANGE_ARCHIVED = "logical-change-archived"
export const EVENT_INSTANCE_ADDED = "instance-added"
export const EVENT_INSTANCE_REMOVED = "instance-removed"
export const EVENT_WORKSPACE_PRESENTATION_UPDATED = "workspace-presentation-updated"
export const EVENT_GRAPH_CHANGED = "graph-changed"
export const EVENT_QUOTA_UPDATED = "quota-updated"
export const EVENT_DOCUMENT_CHANGED = "document-changed"
export const EVENT_TOGGLE_SIDEBAR = "toggle-sidebar"
export const EVENT_TOGGLE_COMMIT_RAIL = "toggle-commit-rail"
/// The macOS application menu's Settings… item (Cmd+,) asked the main window
/// to show Settings. Desktop-only and payload-less, like the pane toggles.
export const EVENT_OPEN_SETTINGS = "open-settings"
export const EVENT_DOCUMENT_WIDTH_CHANGED = "document-width-changed"
/// The BitBucket pull-request snapshot changed; re-read it with
/// `get_bitbucket_pull_requests`. Payload-less, like `quota-updated`.
export const EVENT_BITBUCKET_PULL_REQUESTS_UPDATED = "bitbucket-pull-requests-updated"
/// The GitHub pull-request snapshot changed; re-read it with
/// `get_github_pull_requests`. Payload-less, like `quota-updated`.
export const EVENT_GITHUB_PULL_REQUESTS_UPDATED = "github-pull-requests-updated"
/// The Commit history switch changed; carries the new value as a bare
/// boolean, so a listener applies it directly. A direct emit on both
/// transports, like `document-width-changed` — never a cache event.
export const EVENT_COMMIT_HISTORY_ENABLED_CHANGED = "commit-history-enabled-changed"
/// A pull request's review progress changed in this service; carries its
/// `PullRequestReference`, and a view showing that pull request re-reads its
/// progress with `get_review_progress`. A service notice: raised on the
/// service's own broadcast, so it reaches every window and every served tab,
/// and never a cache event or a direct emit.
export const EVENT_REVIEW_PROGRESS_CHANGED = "review-progress-changed"
/// A provider's enabled flag was set; carries
/// `PullRequestProviderChangedPayload`. A service notice, like
/// `review-progress-changed`.
export const EVENT_PULL_REQUEST_PROVIDER_CHANGED = "pull-request-provider-changed"
/// The appearance was stored; carries the whole `Appearance`, so a listener
/// re-stamps theme and scheme in one repaint. A service notice, like
/// `review-progress-changed`: a theme chosen in a served tab reaches every
/// desktop window, and one chosen on the desktop reaches every tab.
export const EVENT_APPEARANCE_CHANGED = "appearance-changed"
/// Service notice carrying only the effective `PrContentLoading` pair.
export const EVENT_PR_CONTENT_LOADING_CHANGED = "pr-content-loading-changed"
/// Service notice carrying the bare `FileFilter` just stored as the default.
export const EVENT_DEFAULT_FILE_FILTER_CHANGED = "default-file-filter-changed"
/// The review skip patterns were stored, the empty list included; carries
/// `ReviewSkipPatternsChangedPayload`. Every pull-request view reads its review
/// progress again, and an open Settings view shows the list. A direct emit on
/// both transports, like `commit-history-enabled-changed` — never a cache
/// event, and not a service notice.
export const EVENT_REVIEW_SKIP_PATTERNS_CHANGED = "review-skip-patterns-changed"
/// The review file groups were stored, the empty list included; carries
/// `ReviewFileGroupsChangedPayload`. Every pull-request view reads its review
/// progress again, which names each file's group, and an open Settings view
/// shows the list. A direct emit on both transports, like the skip patterns'.
export const EVENT_REVIEW_FILE_GROUPS_CHANGED = "review-file-groups-changed"
/// A pull request's review-action state moved: a draft revision or an
/// operation phase. Carries `ActionInvalidation` and reaches the desktop's
/// main and detached pull-request windows and, as an SSE frame, every browser
/// tab — the action broadcast, never a service notice or cache event, and the
/// terminal never hears it. A receiver re-reads `get_review_action_state`; the
/// event itself never carries draft prose or provider content.
export const EVENT_REVIEW_ACTION_CHANGED = "review-action-changed"

/// Which provider a pull request, its snapshot or its notice belongs to.
/// Mirrors `PullRequestProvider` in `crates/openspec-app/src/events.rs`.
export type PullRequestProvider = "bitbucket" | "github"

/// A pull request as every pull-request command and address names it, and
/// never by its URL. Mirrors `PullRequestReference` in
/// `crates/openspec-app/src/pull_request_detail.rs`. Two references are equal
/// when their providers and numbers are equal and their owners and
/// repositories are equal ignoring ASCII case.
export interface PullRequestReference {
    provider: PullRequestProvider
    /// A GitHub owner, or a BitBucket workspace.
    owner: string
    repo: string
    number: number
}

/// The `pull-request-provider-changed` payload.
export interface PullRequestProviderChangedPayload {
    provider: PullRequestProvider
    enabled: boolean
}

/// The `review-skip-patterns-changed` payload: the skip patterns now stored.
/// A list just stored was accepted, so none of its patterns is in error.
/// Mirrors `ReviewSkipPatternsChangedPayload` in
/// `crates/openspec-app/src/events.rs`.
export interface ReviewSkipPatternsChangedPayload {
    patterns: string[]
}

/// One review file group: its name and the patterns that put a file in it.
/// Mirrors `ReviewFileGroup` in `crates/openspec-app/src/review_groups.rs`.
export interface ReviewFileGroup {
    name: string
    patterns: string[]
}

/// The `review-file-groups-changed` payload: a repository, as
/// `provider/owner/repo` in lower case, and the groups now stored for it,
/// none once its last is removed. Mirrors `ReviewFileGroupsChangedPayload` in
/// `crates/openspec-app/src/events.rs`.
export interface ReviewFileGroupsChangedPayload {
    repository: string
    groups: ReviewFileGroup[]
}

/// What a list of groups would not be accepted with, and why: a group's name
/// (`pattern` null) or one of its patterns, each by its place counted from
/// zero. Mirrors `GroupError` in `crates/openspec-app/src/review_groups.rs`.
export interface GroupError {
    group: number
    pattern: number | null
    reason: string
}

/// One repository's groups: its name as the settings file holds it, its
/// stored list, and everything of that list in error. Mirrors
/// `RepositoryFileGroups` in `crates/openspec-app/src/review_groups.rs`.
export interface RepositoryFileGroups {
    repository: string
    groups: ReviewFileGroup[]
    errors: GroupError[]
}

/// What `get_review_file_groups` answers: every repository with stored
/// groups, none until the reader stores some. Mirrors `ReviewFileGroups` in
/// `crates/openspec-app/src/review_groups.rs`.
export interface ReviewFileGroups {
    repositories: RepositoryFileGroups[]
}

/// What `set_review_file_groups` answers: the list now stored once it is
/// accepted, or everything refused, in which case nothing was stored. Mirrors
/// `FileGroupsOutcome` in `crates/openspec-app/src/review_groups.rs`.
export type FileGroupsOutcome =
    | ({ kind: "stored" } & ReviewFileGroupsChangedPayload)
    | { kind: "refused"; refused: GroupError[] }

/// A pattern a list of skip patterns would not be accepted with, and why: one
/// `set_review_skip_patterns` refused, or one a hand-edited settings file
/// holds, which matching leaves out. Mirrors `PatternError` in
/// `crates/openspec-app/src/review_skip.rs`.
export interface PatternError {
    /// Its place in the list, counted from zero.
    index: number
    /// The pattern as the list holds it.
    pattern: string
    /// Why, in words to show on its field.
    reason: string
}

/// What `get_review_skip_patterns` answers: the stored list, empty until the
/// reader stores one, and each of its patterns in error. Mirrors
/// `ReviewSkipPatterns` in `crates/openspec-app/src/review_skip.rs`.
export interface ReviewSkipPatterns {
    patterns: string[]
    errors: PatternError[]
}

/// What `set_review_skip_patterns` answers: the list now stored once it is
/// accepted, the empty one included, or every refused pattern when it is not,
/// in which case nothing was stored. Mirrors `SkipPatternsOutcome` in
/// `crates/openspec-app/src/review_skip.rs`.
export type SkipPatternsOutcome =
    | ({ kind: "stored" } & ReviewSkipPatternsChangedPayload)
    | { kind: "refused"; refused: PatternError[] }

/// The reading width of the markdown content column — a rung on a fixed ladder,
/// mirroring `DocumentWidth` in `crates/openspec-app/src/settings.rs`. There is
/// no codegen, so these four strings and that enum's `rename_all` output are
/// kept matched by hand; the widths themselves live in `src/docWidth.ts`.
export type DocumentWidth = "compact" | "default" | "wide" | "full"

/// The visual identity every window renders in, mirroring `Theme` in
/// `crates/openspec-app/src/settings.rs` (`theme-system`: *The Theme Is a
/// Selectable Preference*). Forge is the default. No codegen: these four
/// strings and that enum's `rename_all` output are kept matched by hand, and
/// pinned there by `crates/openspec-app/tests/wire_shape.rs`.
export type Theme = "forge" | "blueprint" | "folio" | "mycelium" | "avant" | "caribbean"

/// Which of a theme's schemes renders, mirroring `ColorScheme` in the same
/// file: the operating system's (`"system"`, the default) or an explicit
/// override. The page resolves `"system"` itself (`src/appearance.ts`).
export type ColorScheme = "system" | "light" | "dark"

/// The theme and scheme together — what `get_appearance` answers,
/// `set_appearance` stores and `appearance-changed` carries. Mirrors
/// `Appearance` in `crates/openspec-app/src/settings.rs`.
export interface Appearance {
    theme: Theme
    scheme: ColorScheme
}

/// Shared opt-in PR loading preferences (`openspec_app::settings`).
export interface PrContentLoading {
    autoShowImages: boolean
    autoLoadLargeDiffs: boolean
}

/// A transaction changes one preference without replacing its neighbour.
export type PrContentPreference = "autoShowImages" | "autoLoadLargeDiffs"

/// A pull request's Files navigator filter, and the stored default it starts
/// on (`FileFilter` in `crates/openspec-app/src/settings.rs`; `wire_shape.rs`
/// pins each value).
export type FileFilter = "all" | "unreviewed" | "changed" | "discussion" | "skipped"

// Opt-in BitBucket and GitHub pull requests (mirrors
// `openspec_app::settings`'s `BitbucketConfigView` / `GithubConfigView`,
// `openspec_app::pull_requests`'s shared row types, and the per-provider
// snapshots in `openspec_app::bitbucket` / `::github`). No codegen: the
// camelCase keys and the status strings below are kept matched with the Rust
// side by hand, and pinned there by `crates/openspec-app/tests/wire_shape.rs`.

/// The proxy setting as Settings shows it (`openspec_app::proxy`'s
/// `ProxyConfigView`): whether provider requests may go through the proxy
/// SpecForge's environment names, and what that environment offers.
export interface ProxyConfigView {
    enabled: boolean
    /** The proxy variables set in SpecForge's environment, upper-case names. Never a value. */
    variables: string[]
    /** Whether the environment names a proxy the provider transport can use. */
    usable: boolean
}

/** Non-secret source of the credential currently selected by precedence. */
export type CredentialSource = "environment" | "secure" | "legacy" | "none"

/** Independently clearable credential persisted by SpecForge. */
export type StoredCredentialSource = "secure" | "legacy" | "none"

/// The BitBucket configuration as the frontend may see it. The token is
/// write-only: no command returns it, only whether one is set.
export interface BitbucketConfigView {
    enabled: boolean
    credentialAvailable: boolean
    activeSource: CredentialSource
    storedSource: StoredCredentialSource
    /** The poll cadence in seconds, edited on the integration's card. */
    refreshSecs: number
}

/// The GitHub configuration as the frontend may see it. The token is
/// write-only: no command returns it, only whether one is set.
export interface GithubConfigView {
    enabled: boolean
    credentialAvailable: boolean
    activeSource: CredentialSource
    storedSource: StoredCredentialSource
    /** The poll cadence in seconds, edited on the integration's card. */
    refreshSecs: number
}

/** Status of the latest pull-request refresh. `disabled` lists nothing. */
export type PullRequestsStatus = "disabled" | "unauthenticated" | "unavailable" | "ok"

/** A pull request's review state. Absent (`null` on a row) when the response
 *  carried no participants, so "unknown" stays distinct from "no activity". */
export interface ReviewSummary {
    /** Participants who approved, excluding the author. */
    approvals: number
    /** Participants who requested changes, excluding the author. */
    changesRequested: number
    /** Reviewers who have neither approved nor requested changes. */
    pending: number
    /** Only BitBucket reviewer rows: whether the signed-in account approved. */
    viewerApproved?: boolean
}

/** The latest commit's check rollup, reduced to three states. Absent (`null`
 *  on a row) when no checks ran, or when the provider reports none at all. */
export type ChecksState = "passing" | "failing" | "pending"

/** Whether drafts are visible, keyed by provider/owner/repo. */
export type DraftVisibility = Record<string, boolean>

/** Provider/owner/repo keys excluded from pull-request discovery. */
export type HiddenPullRequestRepositories = string[]

/** One open pull request, shared by both providers' snapshots. A field a
 *  provider cannot know carries its "nothing to show" value: BitBucket rows
 *  have `author: null`, `checks: null`, `conflicting: false` and
 *  `unresolvedThreads: 0`; GitHub rows have `openTasks: 0`. */
export interface PullRequestSummary {
    /** Unique within its repository only (on GitHub, the PR number). */
    id: number
    title: string
    /** The destination repository's `owner/repo` name. */
    repoFullName: string
    /** The head repository's `owner/repo` name — the fork a fork's pull
     *  request comes from; empty when the provider reports none (a deleted
     *  fork). Used only to link rows to worktrees. */
    sourceRepoFullName: string
    sourceBranch: string
    destinationBranch: string
    /** The pull request's web page; empty when the provider gave no https
     *  link on its own host. */
    url: string
    draft: boolean
    /** Updated time, Unix epoch seconds. */
    updatedAtUnix: number
    review: ReviewSummary | null
    /** Open (unresolved) BitBucket tasks. */
    openTasks: number
    /** The author's login, when the provider reports one. */
    author: string | null
    /** The latest commit's check rollup; `null` when no checks ran. */
    checks: ChecksState | null
    /** True only when the provider reports the PR as conflicting: a
     *  mergeability not yet computed is not a conflict. */
    conflicting: boolean
    /** Unresolved GitHub review conversations. */
    unresolvedThreads: number
    /** The head commit's id; `null` when the listing carries none. */
    headCommit: string | null
    /** The number of commits (GitHub); `null` on BitBucket rows, whose
     *  listing carries no count, and whenever the provider reports none. */
    commits: number | null
    /** The number of comments, conversation and review alike; `null` when
     *  the provider reports none, never `0`. */
    comments: number | null
}

/** Why a refresh left a snapshot unavailable or stale: a closed set matched on
 *  `kind`, never text from a reply or an error (`UnavailableReason` in
 *  `crates/openspec-app/src/usage_http.rs`). `certificateUntrusted` is a
 *  rejected certificate chain, `tls` any other TLS failure, `connect` a
 *  connection refused, reset or unreachable, `httpStatus` a non-success reply
 *  that is neither unauthenticated nor rate limited, `unexpectedResponse` a
 *  reply that could not be read, and `rateLimited` a 429 or the shared
 *  deadline holding the poller. */
export type UnavailableReason =
    | { kind: "certificateUntrusted" }
    | { kind: "tls" }
    | { kind: "dns" }
    | { kind: "connect" }
    | { kind: "timeout" }
    | { kind: "httpStatus"; status: number }
    | { kind: "unexpectedResponse" }
    | { kind: "rateLimited" }

/** The BitBucket snapshot (`get_bitbucket_pull_requests`). */
export interface BitbucketPullRequestsState {
    status: PullRequestsStatus
    /** Rows kept from an earlier refresh after a transient failure. */
    stale: boolean
    /** When the list was fetched, Unix epoch seconds (kept while stale);
     *  `null` when there is no list at all. */
    fetchedAtUnix: number | null
    /** The account's own pull requests, newest-updated first, across every
     *  workspace. */
    pullRequests: PullRequestSummary[]
    /** Pull requests on which the account is a reviewer, newest-updated
     *  first, never repeating an authored row. Each carries its author's
     *  display name in `author`. */
    reviewRequested: PullRequestSummary[]
    /** Workspaces that answered 403/404 and were skipped (informational). */
    skippedWorkspaces: string[]
    /** Why the last refresh failed: set exactly while the snapshot is
     *  unavailable or stale, `null` otherwise. */
    reason: UnavailableReason | null
}

/** The GitHub snapshot (`get_github_pull_requests`). */
export interface GithubPullRequestsState {
    status: PullRequestsStatus
    /** Rows kept from an earlier refresh after a transient failure. */
    stale: boolean
    /** When the lists were fetched, Unix epoch seconds (kept while stale);
     *  `null` when there is no list at all. */
    fetchedAtUnix: number | null
    /** The account's own open pull requests, newest-updated first. */
    authored: PullRequestSummary[]
    /** Open pull requests awaiting the account's review, newest-updated
     *  first. Never repeats a URL already in `authored`. */
    reviewRequested: PullRequestSummary[]
    /** Entries GitHub withheld (returned as null): typically an organisation
     *  enforcing single sign-on the token is not authorised for. */
    withheld: number
}

// Pull-request ↔ worktree links (mirrors `openspec_app::pull_request_links`;
// `get_pull_request_links`). A local join of both providers' rows with the
// tracked worktrees; no network. Pull requests are keyed by web URL.

/** Whether a linked pull request is the viewer's own or awaiting their
 *  review. */
export type PullRequestRole = "authored" | "reviewRequested"

/** A pull request as a worktree's header chip needs it. */
export interface LinkedPullRequest {
    provider: PullRequestProvider
    role: PullRequestRole
    id: number
    title: string
    url: string
    /** The destination repository's `owner/repo` name. */
    repoFullName: string
    draft: boolean
    checks: ChecksState | null
    conflicting: boolean
    review: ReviewSummary | null
}

/** One linked worktree and the pull requests linked to it, BitBucket first,
 *  then GitHub authored, then GitHub review-requested. */
export interface WorktreePullRequests {
    worktreePath: string
    pullRequests: LinkedPullRequest[]
}

/** A worktree a pull request is linked to. */
export interface LinkedWorktree {
    repoId: string
    worktreePath: string
    branch: string | null
}

/** One linked pull request (by web URL) and its worktrees, main worktrees
 *  first, then by path. */
export interface PullRequestWorktrees {
    url: string
    worktrees: LinkedWorktree[]
}

/** One pull request (by web URL) and the registered repositories it belongs
 *  to: those with a remote that agrees with its destination repository, or
 *  with its head repository. `repoIds` are `RepoView.repoId`s, sorted by path
 *  and never repeated. Every listed pull request with a web URL has an entry,
 *  an empty one when it belongs to none, so a pull request with no entry is
 *  one the links have not been joined for yet (`placePullRequests` holds it). */
export interface PullRequestRepositories {
    url: string
    repoIds: string[]
}

/** The links snapshot (`get_pull_request_links`): the links seen from both
 *  ends, and each pull request's repositories, which is what lists a pull
 *  request under its repository in the tree whether or not its branch is
 *  checked out. */
export interface PullRequestLinks {
    worktrees: WorktreePullRequests[]
    pullRequests: PullRequestWorktrees[]
    repositories: PullRequestRepositories[]
}

// Pull-request detail (mirrors `openspec_app::pull_request_detail`;
// `get_pull_request_detail`, and a withheld file's `get_pull_request_file`,
// which answers a `DiffFile`). One model whichever provider it came from. No
// codegen: every key, `kind` and string below is pinned by
// `crates/openspec-app/tests/wire_shape.rs`.

/** The side of a diff a review thread is anchored on: GitHub's `LEFT` and
 *  BitBucket's `inline.from` are old, `RIGHT` and `inline.to` new. */
export type DiffSide = "old" | "new"

/** A submitted GitHub review's state. A pending review never arrives. */
export type ReviewState = "approved" | "changesRequested" | "commented" | "dismissed"

/** Where a pull request stands as its last read saw it. BitBucket's declined
 *  and superseded pull requests are `closed`; an unknown value reads `open`. */
export type PullRequestState = "open" | "closed" | "merged"

/** One reviewer and where they stand: their latest approval, request for
 *  changes or dismissal, else that they commented. */
export interface DetailReviewer {
    name: string
    stance: ReviewState
}

/** One check's state, mapped from every value its provider reports;
 *  `unknown` for a value SpecForge does not know. */
export type PullRequestCheckState =
    | "passing"
    | "failing"
    | "pending"
    | "neutral"
    | "skipped"
    | "cancelled"
    | "unknown"

/** One comment, in the conversation or in a review thread. `body` is
 *  untrusted markdown. */
export interface PullRequestComment {
    /** GitHub's node id, or BitBucket's comment id as text. */
    id: string
    /** A GitHub login or a BitBucket display name; null for a deleted
     *  account. */
    author: string | null
    body: string
    /** When it was posted (a review: submitted), Unix epoch seconds; 0 when
     *  unreadable. */
    postedAtUnix: number
    /** Its web page on its provider's own site, else null. */
    url: string | null
    /** Non-null when GitHub reports it minimised: render it collapsed behind
     *  this reason, which is "" when GitHub states none. */
    minimizedReason: string | null
    /** BitBucket reports it deleted. */
    deleted: boolean
    /** Whether the reader may edit it: GitHub's own word, or on BitBucket
     *  that it is the reader's own. Only conversation entries are ever
     *  editable. */
    viewerCanEdit: boolean
    /** Whether the reader may delete it; never a review's summary. */
    viewerCanDelete: boolean
}

/** One conversation entry: a comment, or a submitted review's summary,
 *  which names the review's state. */
export interface ConversationEntry {
    review: ReviewState | null
    comment: PullRequestComment
    /** Whether it is resolved, for a comment its provider can resolve: a
     *  BitBucket top-level comment. Null for a reply, every GitHub entry and
     *  every review summary. */
    resolved: boolean | null
}

/** One check of the head commit. `url` is as its provider gives it, whatever
 *  the scheme: link it only when it is an absolute http(s) URL with a host. */
export interface PullRequestCheck {
    name: string
    state: PullRequestCheckState
    url: string | null
}

/** One review thread: a GitHub review thread, or a BitBucket inline comment
 *  with its replies. Never without a comment. `id` is the stable provider
 *  reply target: GitHub's review-thread node id, or BitBucket's root comment
 *  id, which a reply to its thread names as their parent. */
export interface ReviewThread {
    id: string
    path: string
    /** The new side when the provider names none. */
    side: DiffSide
    /** Null for a comment on the whole file, or a line that no longer
     *  exists. */
    line: number | null
    /** The first line of a range. */
    startSide: DiffSide | null
    startLine: number | null
    /** GitHub's lines when the thread was started, for an outdated thread's
     *  label; null on BitBucket. */
    originalLine: number | null
    originalStartLine: number | null
    resolved: boolean
    outdated: boolean
    /** Whether a reply may still be added to this thread, as the detail
     *  reports it explicitly: GitHub accepts a reply on every thread it
     *  lists, while a BitBucket thread whose root comment is reported
     *  deleted accepts none. */
    replyable: boolean
    comments: PullRequestComment[]
}

/** One pull request as the view renders it. */
export interface PullRequestDetail {
    /** Spelt as the row it was read through spells it. */
    reference: PullRequestReference
    /** The row it was read through: the header's signals once the live row
     *  is gone. */
    row: PullRequestSummary
    headBranch: string
    baseBranch: string
    /** The commits a withheld file's load and a viewed mark name. */
    headCommit: string
    baseCommit: string
    author: string | null
    /** Untrusted markdown. */
    description: string
    /** Comments and submitted reviews, in submission order. An approval,
     *  request for changes or dismissal with an empty body is a one-line
     *  event; GitHub's commented reviews without one are never sent. */
    conversation: ConversationEntry[]
    checks: PullRequestCheck[]
    threads: ReviewThread[]
    /** Under the line and byte budgets; a `withheld` file loads through
     *  `get_pull_request_file`. */
    files: DiffFile[]
    /** Files changed but not listed (GitHub's past the thousandth). */
    unlistedFiles: number
    /** When it was read, Unix epoch seconds. */
    readAtUnix: number
    noLongerListed: boolean
    /** Open, closed or merged, as this read saw it. A pull request that has
     *  left its list is never read again, so this stays what it was. */
    state: PullRequestState
    /** Everyone but the author who has reviewed, with where they stand. */
    reviewers: DetailReviewer[]
    /** The people whose review is still requested, by name. */
    awaitedReviewers: string[]
    /** Teams whose review is still requested: counted, never named. */
    awaitedTeams: number
    /** Conversation entries (comments, reviews and thread comments) the
     *  read could not include. */
    omittedComments: number
    /** Review threads the read could not include. */
    omittedThreads: number
    /** The listed files' paths (`newPath ?? oldPath`) the provider reports
     *  the viewer marked viewed there: on GitHub, among its first 100 files;
     *  always empty on BitBucket. Files offers to mark them viewed here and
     *  never does so by itself (`pull-request-viewer`: *GitHub Viewed Marks
     *  Can Be Imported*). */
    providerViewed: string[]
}

/** What `get_pull_request_detail` answers. Only `detail` and `deferred` carry
 *  a detail; `deferred` names when a read becomes possible. */
/// Why a file read could not complete (`FileReadFailure` in
/// `pull_request_detail.rs`). The view words each (`fileFailureText`).
/// `redirected` comes only from a BitBucket image read or file text read, and
/// a file text read also answers `refused` for a deleted file or a version
/// that is not text or is past 8 MiB.
export type FileReadFailure =
    | "deferred"
    | "unauthenticated"
    | "unavailable"
    | "refused"
    | "transient"
    | "redirected"

/// What `get_pull_request_file` answers (`PullRequestFileOutcome` in
/// `pull_request_detail.rs`): the file; `changed`, after which the view reads
/// the pull request again; or `failed` with its reason, `untilUnix` set only
/// when `deferred`.
export type PullRequestFileOutcome =
    | { kind: "file"; file: DiffFile }
    | { kind: "changed" }
    | { kind: "failed"; reason: FileReadFailure; untilUnix: number | null }

/// Why a version of an image file is not shown as an image (`ImageRefusal`
/// in `openspec-core`'s `image.rs`), the first that applies in this order.
export type ImageRefusal = "lfs" | "tooLarge" | "notImage" | "tooManyPixels"

/// One version of an image file (`ImageSide` in `pull_request_detail.rs`):
/// an image with its sniffed type, its header's dimensions and its bytes as
/// base64; absent; or refused.
export type ImageSide =
    | { kind: "image"; mime: string; width: number; height: number; data: string }
    | { kind: "absent" }
    | { kind: "refused"; reason: ImageRefusal }

/// What `get_commit_file_image` answers (`ImageVersions`).
export interface ImageVersions {
    old: ImageSide
    new: ImageSide
}

/// What `get_pull_request_file_image` answers (`PullRequestImageOutcome`):
/// the versions; `changed`, after which the view reads the pull request
/// again; or `failed` with its reason, `untilUnix` set only when `deferred`.
export type PullRequestImageOutcome =
    | { kind: "images"; old: ImageSide; new: ImageSide }
    | { kind: "changed" }
    | { kind: "failed"; reason: FileReadFailure; untilUnix: number | null }

/// What `get_commit_file_text` answers (`FileTextOutcome` in
/// `pull_request_detail.rs`): a changed file's new version as lines, split
/// on `\n` alone, or a refusal for a deleted file or a version that is not
/// text or is past 8 MiB.
export type FileTextOutcome =
    | { kind: "text"; lines: string[] }
    | { kind: "refused" }

/// What `get_pull_request_file_text` answers (`PullRequestFileTextOutcome`):
/// the new version's lines; `changed`, after which the view reads the pull
/// request again; or `failed` with its reason, `untilUnix` set only when
/// `deferred`.
export type PullRequestFileTextOutcome =
    | { kind: "text"; lines: string[] }
    | { kind: "changed" }
    | { kind: "failed"; reason: FileReadFailure; untilUnix: number | null }

/// One commit of a pull request as the rail lists it (`PullRequestCommit`).
/// `headline` is the first line of its message, untrusted text rendered as
/// text; `author` is a login or display name, never an address; `url` is the
/// commit's page on the provider's own site, or null.
export interface PullRequestCommit {
    id: string
    headline: string
    author: string | null
    committedAtUnix: number
    url: string | null
}

/// What `get_pull_request_commits` answers (`PullRequestCommitsOutcome`):
/// the commits newest first, with the pull request's total (null when the
/// provider named more past the page without counting them); `changed`, when
/// the view's commits are no longer the cached detail's; or `failed` with its
/// reason, `untilUnix` set only when `deferred`.
export type PullRequestCommitsOutcome =
    | { kind: "commits"; commits: PullRequestCommit[]; total: number | null }
    | { kind: "changed" }
    | { kind: "failed"; reason: FileReadFailure; untilUnix: number | null }

/// Credentialless embedded-image reads, separate from provider version reads.
export type ContentImageFailure =
    | "refused" | "unsafeSource" | "unsafeAddress" | "unavailable"
    | "redirected" | "transient" | "deferred"

export type PullRequestContentImageOutcome =
    | { kind: "image"; mime: string; width: number; height: number; data: string; finalHost: string }
    | { kind: "refused"; reason: ImageRefusal }
    | { kind: "stale" }
    | { kind: "failed"; reason: ContentImageFailure; untilUnix: number | null }

export type PullRequestDetailOutcome =
    | { kind: "detail"; detail: PullRequestDetail }
    | { kind: "notListed" }
    | { kind: "notCached" }
    | { kind: "refused" }
    | { kind: "unauthenticated" }
    | { kind: "unavailable" }
    | { kind: "deferred"; untilUnix: number; detail: PullRequestDetail | null }
    | { kind: "transient" }

// -------------------------------------------------------------- review actions
//
// Types for the review-action service the desktop app and the browser skin
// share (`ReviewCapability`, `ReviewDraft` and friends in
// `crates/openspec-app/src/review_actions.rs`). None may carry a credential
// fingerprint, credential or provider response body; only the backend action
// file may hold the fingerprint.

/** The five reviewer actions current state can offer, provider-neutrally. */
export type ReviewCapabilityName =
    | "comment"
    | "approve"
    | "requestChanges"
    | "inlineComment"
    | "reply"

/** One action as the current state offers it: available, or unavailable with
 *  the service's reason. `reason` is null exactly when `available`. */
export interface ReviewCapability {
    name: ReviewCapabilityName
    available: boolean
    reason: string | null
}

/** The decision a draft would submit as. */
export type ReviewDecision = "comment" | "approve" | "requestChanges"

/** The head/base commits a draft's placements are made under: a push makes
 *  the draft stale against them. */
export interface CommitBasis {
    head: string
    base: string
}

/** One ordered item of a draft, placed under the draft's current basis or
 *  unplaced with the anchor and commits it formerly placed at. `id` is a
 *  backend-generated UUID. Every body is opaque, untrusted markdown, and no
 *  item admits a start line, multiline range or structured suggestion. */
export type DraftItem =
    | PlacedInlineItem
    | UnplacedInlineItem
    | PlacedReplyItem
    | UnplacedReplyItem

/** An inline comment placed on one line of one current diff-file identity
 *  (`path`), on one side, in the draft's basis. */
export interface PlacedInlineItem {
    kind: "placedInline"
    id: string
    body: string
    path: string
    side: DiffSide
    line: number
    /** A range's first line on the same side, absent for one line. */
    startLine?: number
}

/** An inline comment stale recovery turned unplaced: its former path, side
 *  and line, with the commits that placement was made under. Ineligible for
 *  submission until the reviewer explicitly chooses one current line. */
export interface UnplacedInlineItem {
    kind: "unplacedInline"
    id: string
    body: string
    path: string
    side: DiffSide
    line: number
    startLine?: number
    basis: CommitBasis
}

/** A reply to one current thread, by its stable provider target. */
export interface PlacedReplyItem {
    kind: "placedReply"
    id: string
    body: string
    target: string
}

/** A reply whose former target no longer exists or is no longer replyable,
 *  retaining its body and target. Ineligible for submission until the
 *  reviewer explicitly chooses one current replyable thread. */
export interface UnplacedReplyItem {
    kind: "unplacedReply"
    id: string
    body: string
    target: string
}

/** One review draft: the current draft for one canonical pull request, its
 *  monotonically increasing revision, and the basis the service authorised
 *  it under. The credential fingerprint and actor it was authorised with
 *  stay with the action store alone. */
export interface ReviewDraft {
    id: string
    reference: PullRequestReference
    revision: number
    basis: CommitBasis
    decision: ReviewDecision
    /** Untrusted markdown, stored exactly as the reviewer entered it. */
    summary: string
    /** In creation order; the order a provider writes content in. */
    items: DraftItem[]
}

/** One item a draft edit carries: an item as the current draft stores it,
 *  carried back whole — an unplaced one keeping its former anchor and
 *  current basis — or a brand-new one and no id, which the service gives a
 *  fresh backend UUID on acceptance. An edit is a whole-list write: an item
 *  absent from the list is dropped. Every body is opaque markdown, stored
 *  exactly as the reviewer entered it. */
export type DraftItemInput =
    | { kind: "carried"; item: DraftItem }
    | { kind: "newInline"; body: string; path: string; side: DiffSide; line: number; startLine?: number | null }
    | { kind: "newReply"; body: string; target: string }

/** How a merge combines the pull request's commits (`MergeMethod` in
 *  `crates/openspec-app/src/pull_request_actions.rs`). `rebase` is
 *  BitBucket's fast-forward. */
export type MergeMethod = "merge" | "squash" | "rebase"

/** One immediate pull-request action, sent at once (`PullRequestAction`).
 *  `reopen` is GitHub only. */
export type PullRequestAction =
    | { kind: "resolveThread"; threadId: string }
    | { kind: "unresolveThread"; threadId: string }
    | { kind: "merge"; method: MergeMethod }
    | { kind: "close" }
    | { kind: "reopen" }
    /** A conversation comment; `replyTo` threads it under one on BitBucket
     *  and is refused on GitHub, whose conversation has no threads. */
    | { kind: "addComment"; body: string; replyTo?: string }
    | { kind: "editComment"; commentId: string; body: string }
    | { kind: "deleteComment"; commentId: string }

/** Why an immediate action did not take effect, or may not have
 *  (`PullRequestActionRefusal`). `uncertain` means no readable answer
 *  arrived; `provider` carries the provider's own words, rendered as text. */
export type PullRequestActionRefusal =
    | { kind: "blocked"; reason: BlockedReason }
    | { kind: "unknownThread" }
    | { kind: "unknownComment" }
    | { kind: "notPermitted" }
    | { kind: "invalidBody"; reason: string }
    | { kind: "unsupported"; reason: string }
    | { kind: "permission"; reason: string }
    | { kind: "rateLimited"; untilUnix: number | null }
    | { kind: "provider"; message: string }
    | { kind: "uncertain" }

/** Why a draft mutation — create, edit or Start over — refused. Every kind
 *  leaves the persisted draft exactly as it was; the caller decides again
 *  from the refusal. `storeCorrupt` is the damaged action file, `blocked`
 *  the authorisation gate's structured reason, and `staleRevision` carries
 *  the current draft — enough non-secret state to re-read. */
export type DraftMutationRefusal =
    | { kind: "storeCorrupt"; reason: string }
    | { kind: "storeFailure"; reason: string }
    | { kind: "blocked"; reason: BlockedReason }
    | { kind: "noDraft" }
    | { kind: "operationUnfinished" }
    | { kind: "noOperation" }
    | { kind: "operationLive" }
    | { kind: "operationFinished" }
    | { kind: "operationNotEligible"; reason: string }
    | { kind: "staleRevision"; current: ReviewDraft }
    | { kind: "revisionClaimed"; current: ReviewDraft }
    | { kind: "contentTooLarge" }
    | { kind: "staleAnchor"; at: number }
    | { kind: "emptyContent"; at: number | null }
    | { kind: "noContent" }

/** What a submission answers (`ReviewConfirmationOutcome` in
 *  `crates/specforge/src/review_confirmation.rs`): the browser's in-page
 *  question was cancelled — the frozen value was dropped, nothing was
 *  persisted and no provider request was sent — or the submission was
 *  accepted, which durably persisted the operation and began its run (it may
 *  have submitted or paused). The desktop always answers `accepted`. */
export type ReviewConfirmationOutcome = "cancelled" | "accepted"

/** What the web-only `prepare_review_submission` answers: the confirmation
 *  the page must show before a review is submitted from a browser tab. `id`
 *  names the one revision the server froze, for `confirm_review_submission`
 *  or `cancel_review_submission`, and is good once. `text` is the sentence
 *  block the desktop's dialog shows, lines separated by `\n`: plain text,
 *  never markup. The frozen draft itself stays on the server. */
export interface ReviewConfirmationRequest {
    id: string
    text: string
}

/** One review-action invalidation (`ActionInvalidation` in
 *  `crates/openspec-app/src/review_actions.rs`), heard on the action
 *  broadcast: the desktop's event of that name and the web event stream's
 *  frame, never a `ServiceNotice`. It carries only the canonical reference
 *  plus the draft's revision when a draft moved, or the operation's phase
 *  when one did: enough to know that the action state read is stale, and
 *  never draft prose, a receipt body, credential-derived values or claimed
 *  provider effects. */
export type ActionInvalidation =
    | { kind: "draft"; reference: PullRequestReference; revision: number }
    | { kind: "operation"; reference: PullRequestReference; phase: OperationPhase }

/** The confirmation's freeze never crosses IPC or HTTP and so has no type
 *  here: `ReviewFreeze` and the confirmation summary
 *  (`NativeConfirmation`) are non-serialisable Rust values held between
 *  freezing and acceptance, by the submission command on the desktop, which
 *  opens its dialog natively from their fields, and in server memory under
 *  the request's id for a browser tab. Only the refusals above, the request
 *  above and the state below reach this wire. */

/** Why a review-action boundary refused, structured for the caller to word
 *  and the tests to pin (`BlockedReason` in
 *  `crates/openspec-app/src/review_actions.rs`). */
export type BlockedReason =
    | "actionStoreCorrupt"
    | "notListed"
    | "detailRequired"
    | "staleCommits"
    | "legacyCredential"
    | "credentialChanged"
    | "actorChanged"
    | "decisionUnavailable"

/** An operation's persisted phase (`OperationPhase`): the first three are
 *  live under the execution lock, `paused` is unfinished, and only
 *  `submitted` and `abandoned` are terminal. */
export type OperationPhase =
    | "running"
    | "attempting"
    | "reconciling"
    | "paused"
    | "submitted"
    | "abandoned"

/** What one ledger entry's write was (`LedgerStep`). */
export type LedgerStep =
    | { kind: "inlineComment"; item: string }
    | { kind: "reply"; item: string }
    | { kind: "summary" }
    | { kind: "decision" }

/** What one write came to at the provider (`LedgerOutcome`); no outcome
 *  alone grants a retry. */
export type LedgerOutcome =
    | { kind: "confirmed"; providerId: string | null }
    | { kind: "uncertain" }
    | { kind: "failed"; reason: string }

/** One write of an operation's ledger: what was attempted and what came of
 *  it, in the operation's write order. */
export interface LedgerEntry {
    step: LedgerStep
    outcome: LedgerOutcome
}

/** The partial result a non-submitted operation's ledger reports
 *  (`PartialResult`): derived from the ledger, never a phase, and never a
 *  permission to retry. */
export interface PartialResult {
    succeeded: LedgerEntry[]
    unresolved: LedgerEntry[]
    failed: LedgerEntry[]
}

/** A terminal operation's outcome, kept so the reviewer can inspect every
 *  confirmed or uncertain provider effect before anything is re-authored. */
export interface ReviewReceipt {
    /** The provider's stable id for the submitted review, when it supplied
     *  one; BitBucket posts its content as individual comments. */
    reviewId: string | null
    /** The decision the provider confirmed, when one was applied. */
    decision: ReviewDecision | null
    /** A pending review that may still remain at the provider, for manual
     *  handling there; null when nothing may remain. */
    remainingPendingReview: string | null
}

/** One review operation as the windows see it
 *  (`ReviewOperationState`): its exact phase, its ledger, the partial
 *  result its ledger reports while unfinished, and its receipt once
 *  terminal. */
export interface ReviewOperationState {
    id: string
    phase: OperationPhase
    ledger: LedgerEntry[]
    partial: PartialResult | null
    receipt: ReviewReceipt | null
}

/** What the windows read of one pull request's review actions
 *  (`ReviewActionState`). */
export interface ReviewActionState {
    reference: PullRequestReference
    draft: ReviewDraft | null
    capabilities: ReviewCapability[]
    blockedReason: BlockedReason | null
    operation: ReviewOperationState | null
    /** The draft's basis no longer matches the cached detail's commits: only
     *  explicit recovery moves it, never automatic remapping. */
    staleBasis: boolean
}

/** A file's review state, derived from its keys, its inclusion and the skip
 *  patterns alone: `viewed` when its stored key equals its current one or
 *  every known hunk is viewed, `changedSinceViewed` when a stored key differs
 *  and some hunk is not viewed, `partlyViewed` when no key is stored but some
 *  hunks are viewed (or, its hunks not known, some hunk keys are stored),
 *  `skipped` when no mark holds, a skip pattern matches it and its path is not
 *  included, and `unviewed` otherwise. Mirrors `FileReviewState` in
 *  `crates/openspec-app/src/review_progress.rs`. */
export type FileReviewState =
    | "viewed"
    | "changedSinceViewed"
    | "partlyViewed"
    | "skipped"
    | "unviewed"

/** What would skip a file of a pull request: only ever a skip pattern.
 *  Mirrors `SkipReason` in `crates/openspec-app/src/review_progress.rs`. */
export type SkipReason = "pattern"

/** One file of a pull request's review progress, by its key path
 *  (`newPath ?? oldPath`). */
export interface FileReviewProgress {
    path: string
    state: FileReviewState
    /** True when the file is keyed by the head commit and the base branch, for
     *  want of patch text or a blob id (as every BitBucket file without text
     *  is), so any push or retarget marks it changed since viewed and the view
     *  says why. */
    keyedByHead: boolean
    /** Whether each of its hunks is viewed, in the order the view renders
     *  them; null while its hunks are not known (a file GitHub sent without its
     *  patch, before it is loaded, or a file without hunks). Positional, so it
     *  holds only for the detail `ReviewProgress.headCommit`/`baseCommit`
     *  name. */
    hunks: boolean[] | null
    /** The first skip pattern that matches the file, as the list holds it,
     *  whether or not the file is skipped; null when none does. */
    matched: string | null
    /** What would skip the file, whether or not it is skipped: `pattern`
     *  beside the pattern `matched` names; null when none does. */
    reason: SkipReason | null
    /** The base commit's root `.gitattributes` marks the file
     *  `linguist-generated`: the view labels it and starts it collapsed, but
     *  it stays a file to review and counts as any file does. */
    generated: boolean
    /** The reader included the file's path in the review. */
    included: boolean
    /** The name of the first review file group with a pattern that matches
     *  the file, whatever its state; null when none does. Presentation only. */
    group: string | null
}

/** What `get_review_progress` answers for one pull request, from the cached
 *  detail's files. Mirrors `ReviewProgress` in
 *  `crates/openspec-app/src/review_progress.rs`. */
export interface ReviewProgress {
    files: FileReviewProgress[]
    /** Files whose state is `viewed`. */
    viewed: number
    /** Files whose state is `changedSinceViewed`. A `partlyViewed` file counts
     *  in neither. */
    changedSinceViewed: number
    /** Files whose state is `skipped`, which the header leaves out of the
     *  files it counts. */
    skipped: number
    /** Every file of the cached detail, the skipped ones included. */
    total: number
    /** The head commit at the last mark, which dates the changed count
     *  ("since you last marked, at abc1234"); null before any mark. */
    lastMarkedHead: string | null
    /** The cached detail's head and base commits, which the files' positional
     *  `hunks` belong to: a view applies them only to a detail with both. */
    headCommit: string
    baseCommit: string
    /** The review file groups' names, in the order the reader listed them. */
    groups: string[]
}

// -------------------------------------------------------------------------
// Tree-selection discriminated union.
//
// `workspaceUri` is the path used to read artifacts. For Flat workspaces
// that's the registered workspace path; for git worktrees it's the
// individual worktree path. Either way the detail pane uses it as-is.
// -------------------------------------------------------------------------

/// The top-level row a change row hangs beneath — a repository group or a
/// non-git workspace. A change row names its container rather than a worktree:
/// which INSTANCE is read is chosen in the change header, not in the tree
/// (`spec-browser`: *Instance Switcher in the Change Header*).
export type TreeContainer =
    | { kind: "repo"; repoId: string }
    | { kind: "flat"; workspaceUri: string }

/// What the tree can select, now that it stops at the change row
/// (`spec-browser`: *Workspace Tree Hierarchy*). Three variants, no depth:
/// the two top-level row kinds and the change row. Artifact, spec, section,
/// task, logical-change and instance selections are gone — artifacts and
/// instances are chosen in the detail pane's change header, and there are no
/// section or task rows to select.
export type TreeSelection =
    | { kind: "workspace"; workspaceUri: string }
    | { kind: "repo"; repoId: string }
    | { kind: "change"; container: TreeContainer; changeName: string }

// -------------------------------------------------------------------------
// Center-pane render target.
//
// The detail (center) pane renders either an OpenSpec artifact (driven by the
// tree) or a commit's detail (driven by the graph rail). Whichever was
// selected most recently wins — a single union, last-write-wins.
// -------------------------------------------------------------------------

export type ArtifactReadKind = "proposal" | "design" | "tasks" | "spec"

/// One artifact read: its markdown together with when the file it came from was
/// last written. Mirrors `ArtifactRead` in `crates/openspec-app/src/service.rs`.
///
/// The two arrive together because they must describe the same read — paired
/// from two calls, the body and the time could be taken at different instants
/// and nothing would say they had to match.
///
/// `modifiedAt` is unix **seconds** (not milliseconds — the same encoding
/// `ChangeInstance.modifiedAt` uses), and is `null` when the filesystem reports
/// no usable modification time. Null means "no time to show", never 1970: the
/// header renders no label rather than a date the application invented.
export interface ArtifactRead {
    body: string
    modifiedAt: number | null
}

/// Payload of the `document-changed` event. Mirrors `DocumentChangedPayload`
/// in `crates/openspec-app/src/events.rs` — identifiers only, never content:
/// a surface receiving one re-reads through the guarded read.
export interface DocumentChangedPayload {
    root: string
    relPath: string
}

export interface ArtifactRenderTarget {
    kind: "artifact"
    workspace: string
    changeId: string
    artifactKind: ArtifactReadKind
    capability?: string
}

/// Carries the clicked commit's metadata (it's already loaded in the rail's
/// graph) so the detail view shows the header without a metadata round-trip;
/// `commit.id` is the sha used to fetch files and diffs.
export interface CommitRenderTarget {
    kind: "commit"
    repoId: string
    commit: LaidOutCommit
}

/// The global Dashboard — the default home surface, shown at startup and
/// whenever no artifact or commit is selected.
export interface DashboardRenderTarget {
    kind: "dashboard"
}

/// The workspace file browser — opened by clicking a top-level Repo group or
/// flat workspace row. `root` is the browse root (a repo's main worktree or a
/// flat workspace folder) — identifier-only, so it is routable; the display
/// label is re-derived from `views` where this is rendered (`App.tsx`)
/// rather than carried here (`view-routing`: *Addressable Viewing State*).
export interface FilesRenderTarget {
    kind: "files"
    /// The browse root's identifier: a flat workspace's folder path, or — for a
    /// Repo group — the **repository** identifier, since the listing is pooled
    /// across every tracked worktree of it rather than rooted at one. Which
    /// worktree's copy a selected file is read from is resolved at load time
    /// from that listing and is deliberately not part of the address
    /// (`view-routing`: *A file address carries no worktree segment*).
    root: string
    /// The file the browser should have selected, root-relative and
    /// forward-slash separated — present when the address named one (a `file`
    /// address), absent when it named only the browse root (a `files`
    /// address). Identifier-only, like `root`, so it stays routable.
    selectedPath?: string
}

export type RenderTarget =
    | ArtifactRenderTarget
    | CommitRenderTarget
    | DashboardRenderTarget
    | FilesRenderTarget
