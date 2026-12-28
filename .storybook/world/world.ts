// The world behind every whole-screen story: one made-up developer's
// machine, answered command by command (`../transport.ts`).
//
// A story takes the whole world, or the world with something replaced:
//
//     parameters: { commands: worldCommands() }
//     parameters: { commands: worldCommands({ list_workspaces: () => [] }) }
//
// Everything is typed against `src/types.ts`, so a wire shape that changes
// there fails `tsc` here. Nothing in it names a real person, repository or
// path. Times are taken from the moment the story opens, so "today", "3 hours
// ago" and a quota countdown read the same on any day.

import { emitServerEvent, type StoryCommands } from "../transport"
import {
    EVENT_APPEARANCE_CHANGED,
    EVENT_COMMIT_HISTORY_ENABLED_CHANGED,
    EVENT_DEFAULT_FILE_FILTER_CHANGED,
    EVENT_DOCUMENT_WIDTH_CHANGED,
    EVENT_PR_CONTENT_LOADING_CHANGED,
    EVENT_PULL_REQUEST_PROVIDER_CHANGED,
    EVENT_PULL_REQUEST_SEEN_CHANGED,
    EVENT_REVIEW_PROGRESS_CHANGED,
} from "../../src/types"
import type {
    Appearance,
    ArchivedChangeRow,
    ArtifactRead,
    ArtifactStatus,
    BitbucketConfigView,
    BitbucketPullRequestsState,
    ChangeData,
    ChangeInstance,
    ChatGptQuotaState,
    ClaudeQuotaState,
    CommitGraph,
    DashboardData,
    DiffFile,
    DocumentWidth,
    EdgeSegment,
    FileFilter,
    FileTextOutcome,
    FileReviewProgress,
    GithubConfigView,
    GithubPullRequestsState,
    HeatmapCell,
    IdentityInfo,
    LaidOutCommit,
    PrContentLoading,
    ProxyConfigView,
    PullRequestDetail,
    PullRequestDetailOutcome,
    PullRequestFileOutcome,
    PullRequestFileTextOutcome,
    PullRequestCommit,
    PullRequestCommitsOutcome,
    PullRequestLinks,
    PullRequestReference,
    PullRequestSeenUpdate,
    PullRequestSummary,
    RegisteredWorkspace,
    ReviewActionState,
    ReviewFileGroups,
    ReviewProgress,
    ReviewSkipPatterns,
    SeenPair,
    Section,
    WebServerConfig,
    WorkspaceFileRow,
    WorkspacePreview,
    WorkspaceGarden,
    WorkspaceView,
} from "../../src/types"
import { updateKey, updateSignals } from "../../src/pullRequestUpdates"
import { syncFiles, versionText } from "./diff"
import * as documents from "./documents"

// ---------------------------------------------------------------- time ----

const NOW_MS = Date.now()
export const NOW = Math.floor(NOW_MS / 1000)
export const HOUR = 3600
export const DAY = 86400

function isoAgo(seconds: number): string {
    return new Date(NOW_MS - seconds * 1000).toISOString()
}

function localDay(daysAgo: number): string {
    const d = new Date(NOW_MS - daysAgo * DAY * 1000)
    const month = String(d.getMonth() + 1).padStart(2, "0")
    const day = String(d.getDate()).padStart(2, "0")
    return `${d.getFullYear()}-${month}-${day}`
}

// --------------------------------------------------------- workspaces ----

export const ATLAS = "/Users/dev/Code/atlas"
export const ATLAS_REPO = `${ATLAS}/.git`
export const ATLAS_SYNC = `${ATLAS}/.claude/worktrees/offline-sync`
export const ATLAS_LIMITS = `${ATLAS}/.claude/worktrees/rate-limits`
export const BEACON = "/Users/dev/Code/beacon"
export const BEACON_REPO = `${BEACON}/.git`
export const HANDBOOK = "/Users/dev/Documents/handbook"

function registered(
    uri: string,
    name: string,
    repoId: string | null,
    more: Partial<RegisteredWorkspace> = {},
): RegisteredWorkspace {
    return {
        uri,
        name,
        isMissing: false,
        displayName: null,
        color: null,
        repoId,
        disabled: false,
        ...more,
    }
}

export const workspaces: RegisteredWorkspace[] = [
    registered(ATLAS, "atlas", ATLAS_REPO, { color: "orange" }),
    registered(ATLAS_SYNC, "offline-sync", ATLAS_REPO, { color: "orange" }),
    registered(ATLAS_LIMITS, "rate-limits", ATLAS_REPO, { color: "orange" }),
    registered(BEACON, "beacon", BEACON_REPO, { displayName: "Beacon API", color: "teal" }),
    registered(HANDBOOK, "handbook", null),
    registered("/Volumes/Archive/ledger", "ledger", null, { isMissing: true }),
]

/// A tasks artifact as the backend parses it: `done` of each section's tasks
/// are ticked, in order.
function sections(plan: [title: string, done: number, texts: string[]][]): Section[] {
    let lineNumber = 2
    return plan.map(([title, done, texts]) => {
        lineNumber += 2
        return {
            title,
            tasks: texts.map((text, index) => ({
                text,
                completed: index < done,
                indent: 0,
                lineNumber: lineNumber++,
            })),
        }
    })
}

function change(
    changeId: string,
    title: string,
    workspace: string,
    plan: [title: string, done: number, texts: string[]][],
    artifacts: Partial<ArtifactStatus> = {},
): ChangeData {
    const parsed = sections(plan)
    const all = parsed.flatMap((section) => section.tasks)
    return {
        changeId,
        title,
        sections: parsed,
        totalTasks: all.length,
        completedTasks: all.filter((task) => task.completed).length,
        artifacts: { proposal: true, specs: [], design: true, tasks: true, ...artifacts },
        workspace: { uri: workspace, name: workspace.split("/").at(-1) ?? workspace },
    }
}

const offlineSyncPlan: [string, number, string[]][] = [
    ["1. Queue", 3, ["1.1 Add SyncQueue", "1.2 Persist the queue", "1.3 Cap the queue"]],
    [
        "2. Client",
        2,
        [
            "2.1 Route send through the queue",
            "2.2 Replay on reconnect",
            "2.3 Record a refused mutation as a conflict",
            "2.4 Expose the waiting count",
        ],
    ],
    ["3. Interface", 2, ["3.1 Count waiting mutations", "3.2 Announce the count", "3.3 Build the conflict sheet"]],
    ["4. Verification", 0, ["4.1 Walk every scenario offline", "4.2 bun test and bun run build"]],
]

function instance(
    worktreePath: string,
    branch: string,
    data: ChangeData,
    more: Partial<ChangeInstance> = {},
): ChangeInstance {
    return {
        worktreePath,
        branch,
        isMainWorktree: false,
        isDefaultBranch: false,
        isArchivedHere: false,
        change: data,
        modifiedAt: NOW - 40 * 60,
        divergence: null,
        specCommitState: "committed",
        ...more,
    }
}

export const views: WorkspaceView[] = [
    {
        kind: "repo",
        repoId: ATLAS_REPO,
        mainWorktree: ATLAS,
        name: "atlas",
        defaultBranch: "main",
        displayName: null,
        color: "orange",
        dirty: true,
        dirtyWorktrees: [ATLAS_SYNC],
        hasUncommittedSpecs: true,
        worktrees: [ATLAS, ATLAS_SYNC, ATLAS_LIMITS],
        hasOpenSpec: true,
        active: [
            {
                name: "offline-sync",
                instances: [
                    instance(
                        ATLAS_SYNC,
                        "offline-sync",
                        change("offline-sync", "Offline Sync", ATLAS_SYNC, offlineSyncPlan, {
                            specs: ["offline-queue", "sync-status"],
                        }),
                        { specCommitState: "modified" },
                    ),
                    instance(
                        ATLAS,
                        "main",
                        change(
                            "offline-sync",
                            "Offline Sync",
                            ATLAS,
                            offlineSyncPlan.map(([title, , texts]) => [title, 0, texts]),
                            { specs: ["offline-queue"] },
                        ),
                        {
                            isMainWorktree: true,
                            isDefaultBranch: true,
                            modifiedAt: NOW - 3 * DAY,
                            divergence: "diverged",
                        },
                    ),
                ],
            },
            {
                name: "rate-limits",
                instances: [
                    instance(
                        ATLAS_LIMITS,
                        "rate-limits",
                        change(
                            "rate-limits",
                            "Rate Limits per Organisation",
                            ATLAS_LIMITS,
                            [
                                ["1. Limiter", 2, ["1.1 Token bucket", "1.2 Per-organisation keys", "1.3 Burst allowance"]],
                                ["2. Responses", 0, ["2.1 429 with Retry-After", "2.2 Document the headers"]],
                            ],
                            { design: false, specs: ["rate-limiting"] },
                        ),
                        { modifiedAt: NOW - 5 * HOUR, specCommitState: "untracked" },
                    ),
                ],
            },
            {
                name: "export-csv",
                instances: [
                    instance(
                        ATLAS,
                        "main",
                        change(
                            "export-csv",
                            "Export Records as CSV",
                            ATLAS,
                            [
                                ["1. Export", 3, ["1.1 Streamed writer", "1.2 Column order", "1.3 Quote rules"]],
                                ["2. Interface", 2, ["2.1 Export button", "2.2 Progress"]],
                            ],
                            { specs: ["record-export"] },
                        ),
                        { isMainWorktree: true, isDefaultBranch: true, modifiedAt: NOW - 26 * HOUR },
                    ),
                ],
            },
        ],
    },
    {
        kind: "repo",
        repoId: BEACON_REPO,
        mainWorktree: BEACON,
        name: "beacon",
        defaultBranch: "main",
        displayName: "Beacon API",
        color: "teal",
        dirty: false,
        dirtyWorktrees: [],
        hasUncommittedSpecs: false,
        worktrees: [BEACON],
        hasOpenSpec: true,
        active: [
            {
                name: "webhook-retries",
                instances: [
                    instance(
                        BEACON,
                        "main",
                        change(
                            "webhook-retries",
                            "Retry Failed Webhooks",
                            BEACON,
                            [
                                ["1. Schedule", 1, ["1.1 Backoff table", "1.2 Jitter", "1.3 Give up after a day"]],
                                ["2. Visibility", 0, ["2.1 Delivery log", "2.2 Manual redelivery"]],
                            ],
                            { specs: ["webhooks"] },
                        ),
                        { isMainWorktree: true, isDefaultBranch: true, modifiedAt: NOW - 2 * DAY },
                    ),
                ],
            },
        ],
    },
    {
        kind: "flat",
        workspace: { uri: HANDBOOK, name: "handbook" },
        displayName: null,
        color: null,
        hasOpenSpec: true,
        changes: [
            change(
                "onboarding-week",
                "Rewrite the Onboarding Week",
                HANDBOOK,
                [["1. Draft", 1, ["1.1 Day one", "1.2 Day two to five", "1.3 Checklist"]]],
                { design: false },
            ),
        ],
    },
]

// ------------------------------------------------------------ commits ----

const AUTHORS = ["Robin Vale", "Sam Okoro", "Priya Raman"]

/// Lays out a history given newest first as `[lane, subject, parents…]`,
/// where a parent is the row it sits on. Edges run straight down a lane and
/// bend in the band above the parent, which is all a small fixture needs.
function layOut(
    prefix: string,
    rows: [column: number, subject: string, parents: number[], refs?: LaidOutCommit["refs"]][],
): { commits: LaidOutCommit[]; edges: EdgeSegment[]; laneCount: number } {
    const id = (row: number) => `${prefix}${String(row).padStart(2, "0")}`.padEnd(40, "c0ffee")
    const commits = rows.map(([column, subject, parents, refs], row) => ({
        id: id(row),
        parents: parents.map(id),
        author: AUTHORS[row % AUTHORS.length]!,
        date: isoAgo(row * 7 * HOUR + 50 * 60),
        subject,
        refs: refs ?? [],
        trailers: row === 0 ? [{ key: "OpenSpec-Id", value: "offline-sync" }] : [],
        row,
        column,
    }))
    const edges: EdgeSegment[] = []
    rows.forEach(([column, , parents], row) => {
        for (const parent of parents) {
            const target = rows[parent]![0]
            for (let band = row; band < parent; band++) {
                const last = band === parent - 1
                edges.push({ band, fromColumn: column, toColumn: last ? target : column })
            }
        }
    })
    return { commits, edges, laneCount: Math.max(...rows.map(([column]) => column)) + 1 }
}

const atlasHistory = layOut("a1", [
    [1, "Replay the queue on reconnect", [2], [{ name: "offline-sync", kind: "localBranch" }]],
    [0, "Merge export-csv", [3, 4], [{ name: "main", kind: "head" }, { name: "origin/main", kind: "remoteBranch" }]],
    [1, "Route send through the queue when offline", [5]],
    [0, "Count exported rows in the progress line", [6]],
    [2, "Quote fields that contain the delimiter", [7]],
    [1, "Add SyncQueue", [6]],
    [0, "Bump the transport timeout to 30 s", [8], [{ name: "v2.4.0", kind: "tag" }]],
    [2, "Stream the CSV writer", [8]],
    [0, "Document the sync protocol", [9]],
    [0, "Initial commit", []],
])

export const commitGraph: CommitGraph = { ...atlasHistory, truncated: false }

const beaconHistory = layOut("b2", [
    [0, "Add the backoff table", [1], [{ name: "main", kind: "head" }]],
    [0, "Log every delivery attempt", [2]],
    [0, "Sign webhook payloads", [3]],
    [0, "Initial commit", []],
])

function garden(
    label: string,
    entryKey: string,
    activeCount: number,
    history: ReturnType<typeof layOut>,
): WorkspaceGarden {
    return {
        label,
        entryKey,
        activeCount,
        dormant: false,
        laneCount: history.laneCount,
        edges: history.edges,
        commits: history.commits.map((commit) => ({
            id: commit.id,
            row: commit.row,
            column: commit.column,
            subject: commit.subject,
            refs: commit.refs,
            date: commit.date,
            author: commit.author,
            authorKey: commit.author.toLowerCase(),
            isMe: commit.author === AUTHORS[0],
        })),
    }
}

export const commitGarden: WorkspaceGarden[] = [
    garden("atlas", ATLAS_REPO, 3, atlasHistory),
    garden("Beacon API", BEACON_REPO, 1, beaconHistory),
    { label: "handbook", entryKey: HANDBOOK, activeCount: 1, dormant: true, commits: [], edges: [], laneCount: 0 },
]

// ---------------------------------------------------------- dashboard ----

/// Sixteen weeks of activity from a fixed recurrence, so the heatmap has the
/// texture of real work — quiet weekends, the odd big day — and is the same
/// picture every time.
function heatmap(): HeatmapCell[] {
    const cells: HeatmapCell[] = []
    let seed = 7
    for (let daysAgo = 16 * 7 - 1; daysAgo >= 0; daysAgo--) {
        seed = (seed * 1103515245 + 12345) % 2147483648
        const weekday = new Date(NOW_MS - daysAgo * DAY * 1000).getDay()
        const weekend = weekday === 0 || weekday === 6
        const roll = seed % 100
        const busy = weekend ? roll > 85 : roll > 22
        const tasks = busy ? 1 + (seed % 9) : 0
        const commits = busy ? 1 + ((seed >> 4) % 6) : 0
        const ships = busy && roll > 80 ? 1 : 0
        const created = busy && roll > 90 ? 1 : 0
        cells.push({ day: localDay(daysAgo), count: tasks + commits + ships, tasks, ships, commits, created })
    }
    return cells
}

export const dashboard: DashboardData = {
    summary: {
        activeChanges: 5,
        completedTasks: 21,
        totalTasks: 37,
        taskPercent: 57,
        specsTouching: 5,
        repoCount: 2,
        worktreeCount: 4,
        flatCount: 1,
    },
    repos: [
        { label: "atlas", activeCount: 3, archivedCount: 14 },
        { label: "Beacon API", activeCount: 1, archivedCount: 6 },
        { label: "handbook", activeCount: 1, archivedCount: 0 },
    ],
    todaysShips: [
        {
            changeId: "status-bar-count",
            title: "Count Waiting Mutations in the Status Bar",
            workspaceLabel: "atlas",
            repoId: ATLAS_REPO,
            worktreePath: ATLAS,
            archiveDir: `${localDay(0)}-status-bar-count`,
            archivedAt: NOW - 2 * HOUR,
        },
        {
            changeId: "signed-payloads",
            title: "Sign Webhook Payloads",
            workspaceLabel: "Beacon API",
            repoId: BEACON_REPO,
            worktreePath: BEACON,
            archiveDir: `${localDay(0)}-signed-payloads`,
            archivedAt: NOW - 6 * HOUR,
        },
    ],
    progress: {
        today: {
            tasksCompleted: 7,
            changesArchived: 2,
            commitsLanded: 5,
            tasksAvgCenti: 480,
            changesArchivedAvgCenti: 60,
            commitsAvgCenti: 610,
        },
        streak: { current: 6, longest: 19 },
        heatmap: heatmap(),
        inFlight: 5,
    },
}

/// The dashboard of an installation that has done nothing yet.
export const emptyDashboard: DashboardData = {
    summary: {
        activeChanges: 0,
        completedTasks: 0,
        totalTasks: 0,
        taskPercent: 0,
        specsTouching: 0,
        repoCount: 0,
        worktreeCount: 0,
        flatCount: 0,
    },
    repos: [],
    todaysShips: [],
    progress: {
        today: {
            tasksCompleted: 0,
            changesArchived: 0,
            commitsLanded: 0,
            tasksAvgCenti: 0,
            changesArchivedAvgCenti: 0,
            commitsAvgCenti: 0,
        },
        streak: { current: 0, longest: 0 },
        heatmap: heatmap().map((cell) => ({ ...cell, count: 0, tasks: 0, ships: 0, commits: 0, created: 0 })),
        inFlight: 0,
    },
}

// ------------------------------------------------------ pull requests ----

export const HEAD = "4f1d2c3b".padEnd(40, "a")
export const BASE = "9e8d7c6b".padEnd(40, "b")

export const PULL_REQUEST: PullRequestReference = {
    provider: "github",
    owner: "northwind",
    repo: "atlas",
    number: 212,
}

export function summary(
    id: number,
    title: string,
    repoFullName: string,
    branch: string,
    more: Partial<PullRequestSummary> = {},
): PullRequestSummary {
    const host = more.url ?? `https://github.com/${repoFullName}/pull/${id}`
    return {
        id,
        title,
        repoFullName,
        sourceRepoFullName: repoFullName,
        sourceBranch: branch,
        destinationBranch: "main",
        url: host,
        draft: false,
        updatedAtUnix: NOW - 3 * HOUR,
        review: { approvals: 0, changesRequested: 0, pending: 1 },
        openTasks: 0,
        author: "robin-vale",
        checks: "passing",
        conflicting: false,
        unresolvedThreads: 0,
        headCommit: null,
        commits: null,
        comments: null,
        ...more,
    }
}

export const offlineSyncRow = summary(212, "Queue mutations made offline", "northwind/atlas", "offline-sync", {
    review: { approvals: 1, changesRequested: 0, pending: 1 },
    unresolvedThreads: 1,
    updatedAtUnix: NOW - 50 * 60,
    headCommit: HEAD,
    commits: 5,
    comments: 9,
})

const webhookRetriesRow = summary(88, "Retry failed webhooks with backoff", "northwind/beacon", "webhook-retries", {
    author: "sam-okoro",
    checks: "failing",
    review: { approvals: 0, changesRequested: 1, pending: 1 },
    unresolvedThreads: 3,
    updatedAtUnix: NOW - 26 * HOUR,
})

export const githubPullRequests: GithubPullRequestsState = {
    status: "ok",
    stale: false,
    fetchedAtUnix: NOW - 90,
    authored: [
        offlineSyncRow,
        summary(215, "Rate limits per organisation", "northwind/atlas", "rate-limits", {
            draft: true,
            checks: "pending",
            review: null,
            updatedAtUnix: NOW - 5 * HOUR,
        }),
        // Back from review with changes requested, its checks failing too: the
        // Dashboard's "Waiting on you" lists it once, under Changes requested.
        summary(219, "Drop the legacy sync endpoint", "northwind/atlas", "drop-legacy-sync", {
            checks: "failing",
            review: { approvals: 0, changesRequested: 1, pending: 0 },
            unresolvedThreads: 2,
            updatedAtUnix: NOW - 7 * HOUR,
        }),
        // Failing checks alone: listed under Failing checks.
        summary(221, "Batch queue flushes on reconnect", "northwind/atlas", "batch-flush", {
            checks: "failing",
            updatedAtUnix: NOW - 30 * HOUR,
        }),
    ],
    reviewRequested: [
        webhookRetriesRow,
        summary(90, "Give up on a webhook after a day", "northwind/beacon", "webhook-give-up", {
            author: "priya-raman",
            conflicting: true,
            updatedAtUnix: NOW - 3 * DAY,
        }),
    ],
    withheld: 0,
}

const onboardingRow = summary(41, "Rewrite the onboarding week", "northwind/handbook", "onboarding-week", {
    url: "https://bitbucket.org/northwind/handbook/pull-requests/41",
    author: "Priya Raman",
    openTasks: 2,
    checks: null,
    updatedAtUnix: NOW - 8 * HOUR,
    headCommit: "c0ffee0b1e55",
    comments: 4,
})

/// The tree's update baselines, as the service keeps them and
/// `usePullRequestUpdates` reads them, as the reader last saw three pull
/// requests: #212
/// two commits and three comments ago, BitBucket's #41 before a push, which
/// its listing cannot count, and #88 while its checks still passed. Their
/// rows read Updated, named "2 new commits · 3 new comments", "New commits"
/// and "Build updated" (`spec-browser`: *Pull-Request Update Badges*); #88's
/// badge shows on the Dashboard's "Waiting on you" card too.
export const seenBeforeAPush: SeenPair[] = [
    [
        updateKey("github", offlineSyncRow)!,
        updateSignals({ ...offlineSyncRow, headCommit: "1b2a3c4d".padEnd(40, "e"), commits: 3, comments: 6 }),
    ],
    [updateKey("bitbucket", onboardingRow)!, updateSignals({ ...onboardingRow, headCommit: "5eed5eed5eed" })],
    [updateKey("github", webhookRetriesRow)!, updateSignals({ ...webhookRetriesRow, checks: "passing" })],
]

/// The service's side of the update badges' baselines (`spec-browser`:
/// *Update Baselines Are Kept by the Service*), starting from `initial`: the
/// list, and an update applied as `pull_request_seen.rs` applies it, the
/// removals, the seeds of keys that hold nothing, the adoptions over the
/// baseline they were made from, then the sets, announced with what it
/// changed.
export function pullRequestSeenCommands(initial: SeenPair[] = []): StoryCommands {
    let pairs = initial
    return {
        get_pull_request_seen: () => pairs,
        update_pull_request_seen: ({ update }) => {
            const { seed = [], adopt = [], set = [], remove = [] } = update as Partial<PullRequestSeenUpdate>
            const before = new Map(pairs)
            const after = new Map(pairs.filter(([key]) => !remove.includes(key)))
            for (const [key, baseline] of seed) {
                if (!after.has(key)) { after.set(key, baseline) }
            }
            for (const [key, baseline] of [...adopt.filter(([key, from]) => after.get(key) === from)
                .map(([key, , to]): SeenPair => [key, to]), ...set]) {
                after.delete(key)
                after.set(key, baseline)
            }
            pairs = [...after]
            const change = {
                set: pairs.filter(([key, baseline]) => before.get(key) !== baseline),
                remove: [...before.keys()].filter((key) => !after.has(key)),
            }
            if (change.set.length + change.remove.length > 0) {
                emitServerEvent(EVENT_PULL_REQUEST_SEEN_CHANGED, change)
            }
            return null
        },
    }
}

export const bitbucketPullRequests: BitbucketPullRequestsState = {
    status: "ok",
    stale: false,
    fetchedAtUnix: NOW - 4 * 60,
    pullRequests: [
        onboardingRow,
        summary(46, "Publish the 2027 holiday calendar", "northwind/handbook", "holidays-2027", {
            url: "https://bitbucket.org/northwind/handbook/pull-requests/46",
            author: null,
            checks: null,
            review: { approvals: 1, changesRequested: 1, pending: 0 },
            updatedAtUnix: NOW - 2 * DAY,
        }),
    ],
    reviewRequested: [
        summary(44, "Tighten the expense policy wording", "northwind/handbook", "expense-wording", {
            url: "https://bitbucket.org/northwind/handbook/pull-requests/44",
            author: "Dana Reyes",
            checks: null,
            updatedAtUnix: NOW - 2 * HOUR,
        }),
    ],
    skippedWorkspaces: [],
    reason: null,
}

export const pullRequestLinks: PullRequestLinks = {
    worktrees: [
        {
            worktreePath: ATLAS_SYNC,
            pullRequests: [
                {
                    provider: "github",
                    role: "authored",
                    id: 212,
                    title: offlineSyncRow.title,
                    url: offlineSyncRow.url,
                    repoFullName: "northwind/atlas",
                    draft: false,
                    checks: "passing",
                    conflicting: false,
                    review: offlineSyncRow.review,
                },
            ],
        },
    ],
    pullRequests: [
        {
            url: offlineSyncRow.url,
            worktrees: [{ repoId: ATLAS_REPO, worktreePath: ATLAS_SYNC, branch: "offline-sync" }],
        },
    ],
    repositories: [
        { url: offlineSyncRow.url, repoIds: [ATLAS_REPO] },
        { url: "https://github.com/northwind/atlas/pull/215", repoIds: [ATLAS_REPO] },
        { url: "https://github.com/northwind/atlas/pull/219", repoIds: [ATLAS_REPO] },
        { url: "https://github.com/northwind/atlas/pull/221", repoIds: [ATLAS_REPO] },
        { url: "https://github.com/northwind/beacon/pull/88", repoIds: [BEACON_REPO] },
        { url: "https://github.com/northwind/beacon/pull/90", repoIds: [BEACON_REPO] },
        { url: "https://bitbucket.org/northwind/handbook/pull-requests/41", repoIds: [] },
        { url: "https://bitbucket.org/northwind/handbook/pull-requests/44", repoIds: [] },
        { url: "https://bitbucket.org/northwind/handbook/pull-requests/46", repoIds: [] },
    ],
}


export function comment(id: string, author: string, body: string, secondsAgo: number) {
    return {
        id,
        author,
        body,
        postedAtUnix: NOW - secondsAgo,
        url: `https://github.com/northwind/atlas/pull/212#${id}`,
        minimizedReason: null,
        deleted: false,
        viewerCanEdit: author === "robin-vale",
        viewerCanDelete: author === "robin-vale",
    }
}

/// The offline-sync pull request's five commits, newest first as the service
/// lists them, its head first.
export const pullRequestCommitList: PullRequestCommit[] = [
    [HEAD, "Retry a queued mutation once the connection returns", "robin-vale", 50 * 60],
    ["7c3e9a1d".padEnd(40, "c"), "Show the queue's length in the status bar", "robin-vale", 3 * HOUR],
    ["2b8f4e6a".padEnd(40, "d"), "Persist the queue across restarts", "robin-vale", 26 * HOUR],
    ["e1d0c9b8".padEnd(40, "e"), "Address review: name the queue's states", "sam-okoro", 2 * 24 * HOUR],
    ["5a4b3c2d".padEnd(40, "f"), "Queue mutations made offline", "robin-vale", 3 * 24 * HOUR],
].map(([id, headline, author, ago]) => ({
    id: id as string,
    headline: headline as string,
    author: author as string,
    committedAtUnix: NOW - (ago as number),
    url: `https://github.com/northwind/atlas/commit/${id as string}`,
}))

export const pullRequestCommits: PullRequestCommitsOutcome = {
    kind: "commits",
    commits: pullRequestCommitList,
    total: pullRequestCommitList.length,
}

export const pullRequestDetail: PullRequestDetail = {
    reference: PULL_REQUEST,
    row: offlineSyncRow,
    headBranch: "offline-sync",
    baseBranch: "main",
    headCommit: HEAD,
    baseCommit: BASE,
    author: "robin-vale",
    description: documents.pullRequestDescription,
    conversation: [
        {
            review: null,
            resolved: false,
            comment: comment(
                "c1",
                "sam-okoro",
                "Does the queue survive a restart? I could not tell from the description.",
                20 * HOUR,
            ),
        },
        {
            review: null,
            resolved: null,
            comment: comment(
                "c2",
                "robin-vale",
                "It does — the queue and its counter are persisted together. `queue.test.ts` covers a restart between two edits.",
                19 * HOUR,
            ),
        },
        {
            review: "approved",
            resolved: null,
            comment: comment("c3", "priya-raman", "Reads well. One question on the replay loop, inline.", 4 * HOUR),
        },
    ],
    checks: [
        { name: "build", state: "passing", url: null },
        { name: "test (node 22)", state: "passing", url: null },
        { name: "test (node 24)", state: "passing", url: null },
        { name: "lint", state: "passing", url: null },
        { name: "soak", state: "skipped", url: null },
    ],
    threads: [
        {
            id: "t1",
            path: "src/sync/client.ts",
            side: "new",
            line: 48,
            startSide: null,
            startLine: null,
            originalLine: 48,
            originalStartLine: null,
            resolved: false,
            outdated: false,
            replyable: true,
            comments: [
                comment(
                    "t1c1",
                    "priya-raman",
                    "If one `post` throws, everything `drain()` already removed is gone. Should this peek, post, then remove?",
                    4 * HOUR,
                ),
                comment("t1c2", "robin-vale", "Good catch. Switching to peek-then-remove.", 50 * 60),
            ],
        },
        {
            id: "t2",
            path: "src/sync/queue.ts",
            side: "new",
            line: 5,
            startSide: null,
            startLine: null,
            originalLine: 5,
            originalStartLine: null,
            resolved: true,
            outdated: false,
            replyable: true,
            comments: [
                comment("t2c1", "sam-okoro", "`readonly`?", 21 * HOUR),
                comment("t2c2", "robin-vale", "It is reassigned on load, so no — but I renamed it to make that clearer.", 20 * HOUR),
            ],
        },
    ],
    files: syncFiles,
    unlistedFiles: 0,
    readAtUnix: NOW - 60,
    noLongerListed: false,
    state: "open",
    // As the row counts them: one approval, one review still awaited.
    reviewers: [{ name: "priya-raman", stance: "approved" }],
    awaitedReviewers: ["sam-okoro"],
    awaitedTeams: 0,
    omittedComments: 0,
    omittedThreads: 0,
    providerViewed: [],
}

export function progressOf(file: DiffFile, state: FileReviewProgress["state"]): FileReviewProgress {
    return {
        path: file.newPath ?? file.oldPath ?? "",
        state,
        keyedByHead: true,
        hunks: null,
        matched: null,
        reason: null,
        generated: false,
        included: true,
        group: null,
    }
}

// ----------------------------------------------------------- settings ----

export const identity: IdentityInfo = {
    config: {
        displayName: "Robin Vale",
        aliases: [{ name: "Robin Vale", email: "robin@northwind.example" }, { name: "rvale" }],
    },
    candidates: [
        { name: "Robin Vale", email: "robin@northwind.example" },
        { name: "rvale", email: "rvale@users.noreply.example" },
        { name: "Sam Okoro", email: "sam@northwind.example" },
        { name: "Priya Raman", email: "priya@northwind.example" },
    ],
}

export const claudeQuota: ClaudeQuotaState = {
    status: "ok",
    stale: false,
    fiveHour: { utilization: 42, resetsAtUnix: NOW + 2 * HOUR },
    sevenDay: { utilization: 71, resetsAtUnix: NOW + 3 * DAY },
    scoped: [],
}

export const chatGptQuota: ChatGptQuotaState = {
    status: "ok",
    stale: false,
    primary: { utilization: 18, resetsAtUnix: NOW + 4 * HOUR, windowSecs: 5 * HOUR },
    secondary: { utilization: 55, resetsAtUnix: NOW + 5 * DAY, windowSecs: 7 * DAY },
}

const provider: GithubConfigView & BitbucketConfigView = {
    enabled: true,
    credentialAvailable: true,
    activeSource: "secure",
    storedSource: "secure",
    refreshSecs: 300,
}

// ------------------------------------------------------------ archive ----

const archive: ArchivedChangeRow[] = [
    ["status-bar-count", "Count Waiting Mutations in the Status Bar", 0],
    ["transport-timeout", "Bump the Transport Timeout", 3],
    ["sync-protocol-docs", "Document the Sync Protocol", 9],
    ["record-search", "Search Records by Field", 21],
    ["login-with-passkey", "Sign In with a Passkey", 40],
].map(([id, title, daysAgo]) => {
    const date = localDay(daysAgo as number)
    return {
        id: id as string,
        date,
        title: title as string,
        copies: [{ worktreePath: ATLAS, archiveDir: `${date}-${id}`, date }],
    }
})

const fileRows: WorkspaceFileRow[] = [
    { path: "src/sync.ts", copies: [{ worktreePath: ATLAS }], differs: false },
    { path: "README.md", copies: [{ worktreePath: ATLAS }, { worktreePath: ATLAS_SYNC }], differs: false },
    { path: "docs/sync.md", copies: [{ worktreePath: ATLAS }, { worktreePath: ATLAS_SYNC }], differs: true },
    { path: "docs/export.md", copies: [{ worktreePath: ATLAS }], differs: false },
    { path: "docs/operations/runbook.md", copies: [{ worktreePath: ATLAS }], differs: false },
    { path: "CHANGELOG.md", copies: [{ worktreePath: ATLAS }], differs: false },
]

// ----------------------------------------------------------- commands ----

function artifact(kind: unknown): ArtifactRead {
    const body = {
        proposal: documents.proposal,
        design: documents.design,
        tasks: documents.tasks,
        spec: documents.spec,
    }[String(kind)]
    return { body: body ?? documents.proposal, modifiedAt: NOW - 40 * 60 }
}

/// Every command the application sends, answered from the world. What a
/// Settings control writes is kept for the life of the story and announced
/// with the event the service raises, so a switch stays where it was put and
/// every surface that follows it moves too. `overrides` replace commands by
/// name: the way a story shows a state the world is not in.
export function worldCommands(overrides: StoryCommands = {}): StoryCommands {
    const state = {
        documentWidth: "default" as DocumentWidth,
        commitHistory: true,
        favorites: ["offline-sync"],
        prContentLoading: { autoShowImages: true, autoLoadLargeDiffs: false } as PrContentLoading,
        defaultFileFilter: "all" as FileFilter,
        github: { ...provider },
        bitbucket: { ...provider, activeSource: "environment" as const, storedSource: "none" as const },
        proxy: { enabled: false, variables: ["HTTPS_PROXY"], usable: true } as ProxyConfigView,
        claudeQuotaEnabled: true,
        chatGptQuotaEnabled: true,
        web: {
            enabled: true,
            port: 4317,
            tailscale: { enabled: false, name: null, allowedLogins: [] },
        } as WebServerConfig,
        skipPatterns: { patterns: ["*.lock", "dist/**"], errors: [] } as ReviewSkipPatterns,
        fileGroups: {
            repositories: [
                {
                    repository: "github/northwind/atlas",
                    groups: [
                        { name: "Tests", patterns: ["**/*.test.ts"] },
                        { name: "Docs", patterns: ["docs/**"] },
                    ],
                    errors: [],
                },
            ],
        } as ReviewFileGroups,
        viewed: new Set<string>(["src/sync/queue.ts"]),
    }

    const reviewProgress = (): ReviewProgress => {
        const files = syncFiles.map((file) =>
            progressOf(file, state.viewed.has(file.newPath ?? "") ? "viewed" : "unviewed"),
        )
        return {
            files,
            viewed: files.filter((file) => file.state === "viewed").length,
            changedSinceViewed: 0,
            skipped: 0,
            total: files.length,
            lastMarkedHead: HEAD,
            headCommit: HEAD,
            baseCommit: BASE,
            groups: [],
        }
    }

    const actionState: ReviewActionState = {
        reference: PULL_REQUEST,
        capabilities: (["comment", "approve", "requestChanges", "inlineComment", "reply"] as const).map(
            (name) => ({ name, available: true, reason: null }),
        ),
        blockedReason: null,
    }

    const commands: StoryCommands = {
        // Workspaces and what is in them.
        list_workspaces: () => workspaces,
        get_workspace_views: () => views,
        get_active_count: () => dashboard.summary.activeChanges,
        get_dashboard: () => dashboard,
        get_commit_garden: () => commitGarden,
        get_commit_graph: () => commitGraph,
        get_commit_detail: () => syncFiles,
        get_commit_diff: ({ path }) => syncFiles.find((file) => file.newPath === path) ?? syncFiles[0],
        get_commit_file_text: ({ path }): FileTextOutcome => ({
            kind: "text",
            lines: versionText(syncFiles.find((file) => file.newPath === path) ?? syncFiles[0]!),
        }),
        read_artifact: ({ artifactKind }) => artifact(artifactKind),
        archived_artifact_status: (): ArtifactStatus => ({
            proposal: true,
            specs: ["sync-status"],
            design: true,
            tasks: true,
        }),
        list_archived_rows: () => archive,
        list_workspace_file_rows: () => fileRows,
        list_markdown_files: () => fileRows.map((row) => row.path).filter((path) => path.endsWith(".md")),
        read_workspace_file: ({ relPath }): WorkspacePreview =>
            relPath === "src/sync.ts"
                ? { kind: "text", body: "export const syncInterval = 60_000\n" }
                : { kind: "markdown", body: relPath === "docs/sync.md" ? documents.syncDoc : documents.readme },
        get_favorite_change_ids: () => state.favorites,
        update_favorite_change_ids: ({ add, remove }) => {
            const removed = new Set(remove as string[])
            state.favorites = [...state.favorites, ...(add as string[])].filter((id) => !removed.has(id))
            return state.favorites
        },

        // Pull requests.
        get_github_pull_requests: () => githubPullRequests,
        get_bitbucket_pull_requests: () => bitbucketPullRequests,
        get_pull_request_links: () => pullRequestLinks,
        get_pull_request_detail: (): PullRequestDetailOutcome => ({ kind: "detail", detail: pullRequestDetail }),
        get_pull_request_file: ({ path }): PullRequestFileOutcome => ({
            kind: "file",
            file: syncFiles.find((file) => file.newPath === path) ?? syncFiles[0]!,
        }),
        get_pull_request_file_text: ({ path }): PullRequestFileTextOutcome => ({
            kind: "text",
            lines: versionText(syncFiles.find((file) => file.newPath === path) ?? syncFiles[0]!),
        }),
        get_pull_request_commits: (): PullRequestCommitsOutcome => pullRequestCommits,
        ...pullRequestSeenCommands(),
        get_review_progress: reviewProgress,
        set_file_viewed: ({ path, viewed }) => {
            if (viewed) { state.viewed.add(path as string) }
            else { state.viewed.delete(path as string) }
            emitServerEvent(EVENT_REVIEW_PROGRESS_CHANGED, PULL_REQUEST)
            return null
        },
        get_review_action_state: () => actionState,
        get_review_file_groups: () => state.fileGroups,
        get_review_skip_patterns: () => state.skipPatterns,
        get_hidden_pull_request_repositories: () => [],
        get_draft_visibility: () => ({}),
        get_pr_content_loading: () => state.prContentLoading,
        set_pr_content_loading: ({ preference, enabled }) => {
            state.prContentLoading = { ...state.prContentLoading, [preference as string]: enabled }
            emitServerEvent(EVENT_PR_CONTENT_LOADING_CHANGED, state.prContentLoading)
            return state.prContentLoading
        },
        get_default_file_filter: () => state.defaultFileFilter,
        set_default_file_filter: ({ filter }) => {
            state.defaultFileFilter = filter as FileFilter
            emitServerEvent(EVENT_DEFAULT_FILE_FILTER_CHANGED, state.defaultFileFilter)
            return null
        },

        // Settings.
        get_identity: () => identity,
        get_identity_config: () => identity.config,
        get_claude_quota: () => claudeQuota,
        get_claude_quota_enabled: () => state.claudeQuotaEnabled,
        set_claude_quota_enabled: ({ enabled }) => {
            state.claudeQuotaEnabled = enabled as boolean
            return null
        },
        get_chatgpt_quota: () => chatGptQuota,
        get_chatgpt_quota_enabled: () => state.chatGptQuotaEnabled,
        set_chatgpt_quota_enabled: ({ enabled }) => {
            state.chatGptQuotaEnabled = enabled as boolean
            return null
        },
        get_proxy_config: () => state.proxy,
        set_use_env_proxy: ({ enabled }) => {
            state.proxy = { ...state.proxy, enabled: enabled as boolean }
            return null
        },
        get_github_config: () => state.github,
        set_github_enabled: ({ enabled }) => {
            state.github = { ...state.github, enabled: enabled as boolean }
            emitServerEvent(EVENT_PULL_REQUEST_PROVIDER_CHANGED, { provider: "github", enabled })
            return null
        },
        set_github_refresh_secs: ({ secs }) => {
            state.github = { ...state.github, refreshSecs: secs as number }
            return null
        },
        get_bitbucket_config: () => state.bitbucket,
        set_bitbucket_enabled: ({ enabled }) => {
            state.bitbucket = { ...state.bitbucket, enabled: enabled as boolean }
            emitServerEvent(EVENT_PULL_REQUEST_PROVIDER_CHANGED, { provider: "bitbucket", enabled })
            return null
        },
        set_bitbucket_refresh_secs: ({ secs }) => {
            state.bitbucket = { ...state.bitbucket, refreshSecs: secs as number }
            return null
        },
        get_document_width: () => state.documentWidth,
        set_document_width: ({ width }) => {
            state.documentWidth = width as DocumentWidth
            emitServerEvent(EVENT_DOCUMENT_WIDTH_CHANGED, state.documentWidth)
            return null
        },
        set_appearance: ({ appearance }) => {
            // Announced, as the service does; the toolbar keeps answering
            // `get_appearance`, so the next story opens in the toolbar's pair.
            emitServerEvent(EVENT_APPEARANCE_CHANGED, appearance as Appearance)
            return null
        },
        get_commit_history_enabled: () => state.commitHistory,
        set_commit_history_enabled: ({ enabled }) => {
            state.commitHistory = enabled as boolean
            emitServerEvent(EVENT_COMMIT_HISTORY_ENABLED_CHANGED, state.commitHistory)
            return null
        },
        get_web_config: () => state.web,
        get_launch_on_login: () => false,
        get_notifications_enabled: () => true,
        get_wsl_poll_interval_secs: () => null,
        resolve_tailscale_name: () => null,

        // Requests with nothing to say back in a workbench.
        watch_document: () => null,
        unwatch_document: () => null,
        open_artifact_link: () => null,
        open_pull_request: () => null,
        open_pull_request_link: () => null,
        set_workspace_presentation: () => null,
        set_workspace_disabled: () => null,
        set_display_name: () => null,
        set_identity_aliases: () => null,
    }
    return { ...commands, ...overrides }
}
