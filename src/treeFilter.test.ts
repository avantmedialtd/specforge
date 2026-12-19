import { describe, expect, test } from "bun:test"
import type { OtherRepository, TreePullRequest } from "./pullRequestTree"
import { branchGroups } from "./pullRequestTree"
import { filterGroups, filterTree, normalizeQuery, pullRequestMatches } from "./treeFilter"
import type { ChangeData, LogicalChange, PullRequestLinks, PullRequestSummary, WorkspaceView } from "./types"

function change(changeId: string, title: string | null): ChangeData {
    return { changeId, title } as ChangeData
}

function logical(name: string, title: string | null): LogicalChange {
    return {
        name,
        instances: [
            { change: change(name, title), isMainWorktree: true, isArchived: false, worktreePath: `/wt/${name}`, branch: name },
        ],
    } as unknown as LogicalChange
}

function pr(id: number, title: string, extra: Partial<PullRequestSummary> = {}): TreePullRequest {
    return {
        provider: "github",
        role: "authored",
        stale: false,
        row: {
            id,
            title,
            author: "ada",
            sourceBranch: "feature",
            repoFullName: "acme/api",
            sourceRepoFullName: "acme/api",
            url: "",
            ...extra,
        } as PullRequestSummary,
    } as TreePullRequest
}

function repo(repoId: string, name: string, active: LogicalChange[]): WorkspaceView {
    return { kind: "repo", repoId, name, displayName: null, active } as unknown as WorkspaceView
}

const atlas = repo("atlas", "atlas", [logical("offline-sync", "Offline Sync"), logical("csv-export", "Export Records")])
const beacon = repo("beacon", "Beacon API", [logical("retry-webhooks", "Retry Failed Webhooks")])
const handbook: WorkspaceView = {
    kind: "flat",
    workspace: { name: "handbook", uri: "file:///handbook" },
    changes: [change("onboarding-week", "Rewrite the Onboarding Week")],
    displayName: null,
    color: null,
    hasOpenSpec: true,
} as unknown as WorkspaceView
const views = [atlas, beacon, handbook]
const pullRequests = new Map([
    ["atlas", [pr(212, "Queue mutations made offline"), pr(215, "Rate limits", { author: "grace" })]],
    ["beacon", [pr(90, "Give up on a webhook", { sourceBranch: "fix/give-up" })]],
])
const other: OtherRepository[] = [
    {
        id: "other:github:acme/docs",
        provider: "github",
        name: "acme/docs",
        count: 2,
        groups: [
            { key: "head:a", label: "a", checkedOut: false, merged: false, changes: [], pullRequests: [pr(7, "Fix typos")] },
            { key: "head:b", label: "b", checkedOut: false, merged: false, changes: [], pullRequests: [pr(8, "Add offline page")] },
        ],
    },
]

function kept(result: ReturnType<typeof filterTree>) {
    return result.views.map(({ view, needle }) => [
        view.kind === "repo" ? view.name : view.workspace.name,
        needle,
    ])
}

describe("filterTree", () => {
    test("a query is matched trimmed and without regard to case", () => {
        expect(normalizeQuery("  OffLine ")).toBe("offline")
        expect(normalizeQuery("   ")).toBe("")
    })

    test("keeps the top-level rows with a match beneath them, as they came, to be narrowed", () => {
        const result = filterTree(views, pullRequests, other, "offline")
        expect(kept(result)).toEqual([["atlas", "offline"]])
        // The view itself, so a memoized node keeps its props.
        expect(result.views[0]!.view).toBe(atlas)
        // An unregistered repository keeps the groups with a match, and counts them.
        expect(result.other.map((entry) => [entry.name, entry.count, entry.groups.map((g) => g.key)])).toEqual([
            ["acme/docs", 1, ["head:b"]],
        ])
    })

    test("a top-level row whose name matches keeps every row beneath it", () => {
        expect(kept(filterTree(views, pullRequests, other, "beacon"))).toEqual([["Beacon API", null]])
        expect(filterTree(views, pullRequests, other, "acme").other).toEqual(other)
    })

    test("a change matches by name or by its title as shown; a flat workspace's by identifier too", () => {
        expect(kept(filterTree(views, pullRequests, other, "csv-export"))).toEqual([["atlas", "csv-export"]])
        expect(kept(filterTree(views, pullRequests, other, "onboarding-w"))).toEqual([["handbook", "onboarding-w"]])
        expect(kept(filterTree(views, pullRequests, other, "rewrite the"))).toEqual([["handbook", "rewrite the"]])
        // Inline markdown is stripped before matching, as the row strips it.
        const marked = repo("m", "m", [logical("dry-run", "Add `--dry-run` flag")])
        expect(kept(filterTree([marked], new Map(), [], "add --dry"))).toEqual([["m", "add --dry"]])
        expect(kept(filterTree([marked], new Map(), [], "`"))).toEqual([])
    })

    test("a pull request matches by title, number, author or head branch", () => {
        const entry = pr(215, "Rate limits", { author: "grace", sourceBranch: "feat/limits" })
        for (const needle of ["rate", "#215", "215", "grace", "feat/lim"]) {
            expect(pullRequestMatches(entry, needle)).toBe(true)
        }
        expect(pullRequestMatches(entry, "ada")).toBe(false)
        // A repository is kept for a pull request alone.
        expect(kept(filterTree(views, pullRequests, other, "give-up"))).toEqual([["Beacon API", "give-up"]])
    })

    test("nothing matching leaves nothing, and the order of what is kept is the tree's", () => {
        const none = filterTree(views, pullRequests, other, "zzz")
        expect([none.views, none.other]).toEqual([[], []])
        expect(kept(filterTree(views, pullRequests, other, "a")).map(([name]) => name)).toEqual([
            "atlas",
            "Beacon API",
            "handbook",
        ])
    })
})

describe("filterGroups", () => {
    // Two worktree groups: `offline-cache` with pull request 7 linked to its
    // worktree (one merged row), then `sync-ui` alone.
    const first = logical("offline-cache", "Offline cache")
    const second = logical("sync-ui", "Sync UI")
    const seven = pr(7, "Cache sync", { url: "https://github.com/acme/api/pull/7" })
    const groups = branchGroups(
        { repoId: "r" },
        [first, second],
        [seven],
        {
            worktrees: [],
            repositories: [],
            pullRequests: [
                {
                    url: seven.row.url,
                    worktrees: [{ repoId: "r", worktreePath: "/wt/offline-cache", branch: "offline-cache" }],
                },
            ],
        } as unknown as PullRequestLinks,
    )

    test("the fixture is a merged row followed by a change row", () => {
        expect(groups.map((group) => [group.merged, group.changes.length, group.pullRequests.length])).toEqual([
            [true, 1, 1],
            [false, 1, 0],
        ])
    })

    test("a group that loses its change keeps its place, and is no longer merged", () => {
        const narrowed = filterGroups(groups, "sync")
        expect(narrowed.map((group) => group.key)).toEqual(groups.map((group) => group.key))
        expect(narrowed[0]).toMatchObject({ merged: false, changes: [], pullRequests: [seven] })
        expect(narrowed[1]).toMatchObject({ changes: [second] })
    })

    test("a group with no match is dropped, and one kept whole stays merged", () => {
        const narrowed = filterGroups(groups, "cache")
        expect(narrowed).toHaveLength(1)
        expect(narrowed[0]).toMatchObject({ merged: true, changes: [first], pullRequests: [seven] })
    })
})
