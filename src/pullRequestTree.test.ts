import { describe, expect, test } from "bun:test"
import { CERTIFICATE_HINT, PROVIDER_MESSAGES, type PullRequestSnapshot } from "./pullRequestSnapshot"
import {
    branchGroupName,
    branchGroups,
    headBranchLabel,
    mergedRowTitle,
    otherRepositories,
    otherRepositoryId,
    placePullRequests,
    pullRequestCountLabel,
    pullRequestNodePath,
    pullRequestRowId,
    pullRequestRowTitle,
    showsTargetBranch,
    pullRequestTreeModel,
    treeNotices,
    treePullRequests,
    UNKNOWN_REPOSITORY,
    WITHHELD_HINT,
    type BranchGroup,
    type TreePullRequest,
} from "./pullRequestTree"
import type { PullRequestAddress } from "./routing/address"
import { shareStructure } from "./structuralShare"
import { repoId as repositoryRowId } from "./treeNodeIds"
import type {
    BitbucketPullRequestsState,
    ChangeInstance,
    GithubPullRequestsState,
    LinkedWorktree,
    LogicalChange,
    PullRequestLinks,
    PullRequestProvider,
    PullRequestRole,
    PullRequestSummary,
    WorkspaceView,
} from "./types"

// ---- Fixtures ------------------------------------------------------------

const API = "/code/api/.git"
const API_MAIN = "/code/api"
const API_WT = "/code/api-wt"
const WEB = "/code/web/.git"

function summary(overrides: Partial<PullRequestSummary> = {}): PullRequestSummary {
    const id = overrides.id ?? 1
    const repoFullName = overrides.repoFullName ?? "acme/api"
    return {
        id,
        title: `Pull request ${id}`,
        repoFullName,
        sourceRepoFullName: repoFullName,
        sourceBranch: "feature",
        destinationBranch: "main",
        url: `https://github.com/${repoFullName}/pull/${id}`,
        draft: false,
        updatedAtUnix: 1_700_000_000,
        review: null,
        openTasks: 0,
        author: null,
        checks: null,
        conflicting: false,
        unresolvedThreads: 0,
        ...overrides,
    }
}

function listed(
    provider: PullRequestProvider,
    id: number,
    overrides: Partial<PullRequestSummary> = {},
    role: PullRequestRole = "authored",
): TreePullRequest {
    return { provider, role, stale: false, row: summary({ id, ...overrides }) }
}

function bitbucket(overrides: Partial<BitbucketPullRequestsState> = {}): PullRequestSnapshot {
    return {
        provider: "bitbucket",
        snapshot: {
            status: "ok",
            stale: false,
            fetchedAtUnix: 1_700_000_000,
            pullRequests: [],
            skippedWorkspaces: [],
            reason: null,
            ...overrides,
        },
    }
}

function github(overrides: Partial<GithubPullRequestsState> = {}): PullRequestSnapshot {
    return {
        provider: "github",
        snapshot: {
            status: "ok",
            stale: false,
            fetchedAtUnix: 1_700_000_000,
            authored: [],
            reviewRequested: [],
            withheld: 0,
            ...overrides,
        },
    }
}

function instance(
    worktreePath: string,
    branch: string | null,
    isMainWorktree = false,
): ChangeInstance {
    return {
        worktreePath,
        branch,
        isMainWorktree,
        isDefaultBranch: false,
        isArchivedHere: false,
        change: {
            changeId: "c",
            title: null,
            sections: [],
            totalTasks: 0,
            completedTasks: 0,
            artifacts: { proposal: true, design: false, tasks: false, specs: [] },
            workspace: { uri: worktreePath, name: "c" },
        },
        modifiedAt: 0,
        divergence: null,
        specCommitState: "committed",
    }
}

function change(name: string, ...instances: ChangeInstance[]): LogicalChange {
    return { name, instances }
}

function repoView(repoId: string, active: LogicalChange[] = []): WorkspaceView {
    return {
        kind: "repo",
        repoId,
        mainWorktree: repoId.replace("/.git", ""),
        name: "repo",
        defaultBranch: "main",
        active,
        displayName: null,
        color: null,
        dirty: false,
        dirtyWorktrees: [],
        hasUncommittedSpecs: false,
        worktrees: [],
        hasOpenSpec: true,
    }
}

function flatView(uri: string): WorkspaceView {
    return {
        kind: "flat",
        workspace: { uri, name: "flat" },
        changes: [],
        displayName: null,
        color: null,
        hasOpenSpec: true,
    }
}

function worktree(repoId: string, worktreePath: string, branch: string | null): LinkedWorktree {
    return { repoId, worktreePath, branch }
}

/// A links snapshot: which repositories each pull request belongs to, and
/// which worktrees it is linked to.
function links(
    repositories: [TreePullRequest, string[]][],
    linkedTo: [TreePullRequest, LinkedWorktree[]][] = [],
): PullRequestLinks {
    return {
        worktrees: [],
        pullRequests: linkedTo.map(([pr, worktrees]) => ({ url: pr.row.url, worktrees })),
        repositories: repositories.map(([pr, repoIds]) => ({ url: pr.row.url, repoIds })),
    }
}

const NO_LINKS = links([])
const REPO = { repoId: API, defaultBranch: "main" }

/// A group as the tests read it: its key, its heading, and its rows by name.
function shape(groups: BranchGroup[]) {
    return groups.map((group) => ({
        key: group.key,
        label: group.label,
        heading: group.heading,
        changes: group.changes.map((c) => c.name),
        pullRequests: group.pullRequests.map((pr) => `${pr.provider}#${pr.row.id}`),
    }))
}

// ---- treePullRequests ----------------------------------------------------

describe("treePullRequests", () => {
    test("lists BitBucket's rows, then GitHub's own, then those awaiting review", () => {
        const rows = treePullRequests(
            bitbucket({ pullRequests: [summary({ id: 30 }), summary({ id: 31 })] }),
            github({
                authored: [summary({ id: 7 })],
                reviewRequested: [summary({ id: 9 }), summary({ id: 8 })],
            }),
        )
        expect(rows.map((pr) => [pr.provider, pr.role, pr.row.id])).toEqual([
            ["bitbucket", "authored", 30],
            ["bitbucket", "authored", 31],
            ["github", "authored", 7],
            ["github", "reviewRequested", 9],
            ["github", "reviewRequested", 8],
        ])
        expect(rows.every((pr) => !pr.stale)).toBe(true)
    })

    test("each row is the snapshot's own row", () => {
        const row = summary({ id: 7 })
        expect(treePullRequests(null, github({ authored: [row] }))[0]?.row).toBe(row)
    })

    test("a snapshot not read yet contributes nothing", () => {
        expect(treePullRequests(null, null)).toEqual([])
        expect(
            treePullRequests(null, github({ authored: [summary()] })).map((pr) => pr.provider),
        ).toEqual(["github"])
        expect(
            treePullRequests(bitbucket({ pullRequests: [summary()] }), null).map((pr) => pr.provider),
        ).toEqual(["bitbucket"])
    })

    test("a disabled provider, and one with no list, contribute nothing", () => {
        for (const status of ["disabled", "unauthenticated", "unavailable"] as const) {
            expect(
                treePullRequests(
                    bitbucket({ status, pullRequests: [summary()] }),
                    github({ status, authored: [summary()], reviewRequested: [summary({ id: 2 })] }),
                ),
            ).toEqual([])
        }
    })

    test("a stale list keeps its rows, marked, per provider", () => {
        const rows = treePullRequests(
            bitbucket({ stale: true, pullRequests: [summary({ id: 30 })] }),
            github({ authored: [summary({ id: 7 })] }),
        )
        expect(rows.map((pr) => [pr.provider, pr.stale])).toEqual([
            ["bitbucket", true],
            ["github", false],
        ])
        expect(
            treePullRequests(
                null,
                github({ stale: true, authored: [summary()], reviewRequested: [summary({ id: 2 })] }),
            ).map((pr) => pr.stale),
        ).toEqual([true, true])
    })
})

// ---- placePullRequests ---------------------------------------------------

describe("placePullRequests", () => {
    const a = listed("github", 1)
    const b = listed("github", 2)
    const c = listed("bitbucket", 3, { repoFullName: "acme/docs" })
    const views = [repoView(API), flatView("/flat"), repoView(WEB)]

    test("a pull request goes under the repository it belongs to", () => {
        const placement = placePullRequests(views, [a, b], links([[a, [API]], [b, [WEB]]]))
        expect(placement.repositories).toEqual([
            { repoId: API, pullRequests: [a] },
            { repoId: WEB, pullRequests: [b] },
        ])
        expect(placement.other).toEqual([])
    })

    test("one that belongs to several repositories is listed under every one", () => {
        const placement = placePullRequests(views, [a], links([[a, [API, WEB]]]))
        expect(placement.repositories.map((r) => r.pullRequests)).toEqual([[a], [a]])
        expect(placement.other).toEqual([])
    })

    test("one that belongs to none goes to the other repositories", () => {
        const placement = placePullRequests(views, [a, c], links([[a, [API]], [c, []]]))
        expect(placement.repositories.map((r) => r.pullRequests)).toEqual([[a], []])
        expect(placement.other).toEqual([c])
    })

    test("one the links do not name yet is held, placed nowhere", () => {
        // A newer snapshot lists `b` and `c`; the links were joined before it.
        const stale = links([[a, [API]]])
        const placement = placePullRequests(views, [a, b, c], stale)
        expect(placement.repositories.map((r) => r.pullRequests)).toEqual([[a], []])
        expect(placement.other).toEqual([])
        // Once they catch up, each takes its place.
        const caughtUp = placePullRequests(views, [a, b, c], links([[a, [API]], [b, [WEB]], [c, []]]))
        expect(caughtUp.repositories.map((r) => r.pullRequests)).toEqual([[a], [b]])
        expect(caughtUp.other).toEqual([c])
    })

    test("every repository view has an entry, in views order, and a flat workspace none", () => {
        const placement = placePullRequests(views, [], NO_LINKS)
        expect(placement.repositories).toEqual([
            { repoId: API, pullRequests: [] },
            { repoId: WEB, pullRequests: [] },
        ])
        expect(placePullRequests([repoView(WEB), repoView(API)], [], NO_LINKS).repositories.map((r) => r.repoId))
            .toEqual([WEB, API])
    })

    test("a flat workspace takes no pull request, even one named for its path", () => {
        const placement = placePullRequests([flatView("/flat")], [a], links([[a, ["/flat"]]]))
        expect(placement.repositories).toEqual([])
        expect(placement.other).toEqual([a])
    })

    test("with no workspace registered every pull request is in the other repositories", () => {
        // BitBucket's before GitHub's: the placement's own order.
        expect(placePullRequests([], [a, c], links([[a, [API]], [c, []]]))).toEqual({
            repositories: [],
            other: [c, a],
        })
    })

    test("a repository that is not among the views (disabled, removed) takes none", () => {
        const placement = placePullRequests([repoView(API)], [a, b], links([[a, [WEB]], [b, [WEB, API]]]))
        expect(placement.repositories).toEqual([{ repoId: API, pullRequests: [b] }])
        expect(placement.other).toEqual([a])
    })

    test("a repository's pull requests are in an order no refresh changes", () => {
        // A snapshot lists newest first, so activity reorders it; the
        // placement is by provider, repository and number whatever came in.
        const bb = listed("bitbucket", 9)
        const elsewhere = listed("github", 1, { repoFullName: "Acme/Aardvark", url: "https://github.com/acme/aardvark/pull/1" })
        const all = links([[a, [API]], [b, [API]], [bb, [API]], [elsewhere, [API]]])
        const expected = [bb, elsewhere, a, b]
        expect(placePullRequests([repoView(API)], [b, a, elsewhere, bb], all).repositories[0]?.pullRequests).toEqual(expected)
        expect(placePullRequests([repoView(API)], [a, bb, b, elsewhere], all).repositories[0]?.pullRequests).toEqual(expected)
    })

    test("a row without a web URL belongs nowhere, even when an entry is keyed by the empty URL", () => {
        const urlLess = listed("github", 5, { url: "" })
        const placement = placePullRequests(
            [repoView(API)],
            [urlLess],
            { worktrees: [], pullRequests: [], repositories: [{ url: "", repoIds: [API] }] },
        )
        expect(placement.repositories[0]?.pullRequests).toEqual([])
        expect(placement.other).toEqual([urlLess])
    })

    test("a repository named twice lists the pull request once", () => {
        const placement = placePullRequests([repoView(API)], [a], links([[a, [API, API]]]))
        expect(placement.repositories[0]?.pullRequests).toEqual([a])
        expect(placement.other).toEqual([])
    })

    test("before the links are read nothing is placed anywhere", () => {
        expect(placePullRequests(views, [a, c], null)).toEqual({
            repositories: [
                { repoId: API, pullRequests: [] },
                { repoId: WEB, pullRequests: [] },
            ],
            other: [],
        })
    })
})

// ---- branchGroups --------------------------------------------------------

describe("branchGroups: merged groups", () => {
    const linkedPr = (id: number) => listed("github", id)
    const toWorktree = (...prs: TreePullRequest[]) =>
        links([], prs.map((pr) => [pr, [worktree(API, API_WT, "feature")]]))
    const feature = change("on-feature", instance(API_WT, "feature"))
    const main = change("on-main", instance(API_MAIN, "main", true))

    test("one change and its one pull request merge, and the group loses its heading", () => {
        const pr = linkedPr(42)
        const groups = branchGroups(REPO, [main, feature], [pr], toWorktree(pr))
        expect(groups.map((g) => [g.label, g.merged, g.heading])).toEqual([
            ["main", false, true],
            ["feature", true, false],
        ])
        // The pair is still the group's change and pull request.
        expect(shape(groups)[1]).toMatchObject({ changes: ["on-feature"], pullRequests: ["github#42"] })
    })

    test("a group with no pull request, or with no change, is not merged", () => {
        const pr = linkedPr(42)
        expect(branchGroups(REPO, [main, feature], [], NO_LINKS).map((g) => g.merged)).toEqual([false, false])
        expect(branchGroups(REPO, [main], [pr], toWorktree(pr)).map((g) => [g.label, g.merged, g.heading])).toEqual([
            ["main", false, true],
            ["feature", false, true],
        ])
    })

    test("two pull requests, or two changes, keep a row each", () => {
        const first = linkedPr(42)
        const second = linkedPr(43)
        expect(
            branchGroups(REPO, [feature], [first, second], toWorktree(first, second)).map((g) => [g.merged, g.heading]),
        ).toEqual([[false, true]])
        const also = change("also-on-feature", instance(API_WT, "feature"))
        expect(
            branchGroups(REPO, [feature, also], [first], toWorktree(first)).map((g) => [g.merged, g.heading]),
        ).toEqual([[false, true]])
    })

    test("a change living in several worktrees is not merged", () => {
        const pr = linkedPr(42)
        const twice = change("twice", instance(API_WT, "feature"), instance("/code/api-2", "other"))
        expect(branchGroups(REPO, [twice], [pr], toWorktree(pr)).map((g) => [g.merged, g.heading])).toEqual([
            [false, true],
        ])
    })

    test("a pull request whose branch is not checked out never merges", () => {
        const pr = linkedPr(42)
        const groups = branchGroups(REPO, [feature], [pr], NO_LINKS)
        expect(groups.map((g) => [g.checkedOut, g.merged])).toEqual([
            [true, false],
            [false, false],
        ])
    })

    test("a lone default-branch group that merges stays without a heading", () => {
        const pr = linkedPr(42)
        const onMain = links([], [[pr, [worktree(API, API_MAIN, "main")]]])
        expect(branchGroups(REPO, [main], [pr], onMain).map((g) => [g.merged, g.heading])).toEqual([[true, false]])
    })
})

describe("mergedRowTitle", () => {
    test("adds the branch and the change to the pull request's tooltip", () => {
        const pr = treePullRequests(null, github({ authored: [summary({ id: 42, title: "Add rate limits" })] }))[0]!
        expect(mergedRowTitle(pr, "feature", "add-rate-limits").split("\n").slice(-2)).toEqual([
            "Branch feature",
            "Change add-rate-limits",
        ])
        expect(mergedRowTitle(pr, "feature", "add-rate-limits").startsWith(pullRequestRowTitle(pr))).toBe(true)
    })
})

describe("branchGroups: membership and labels", () => {
    test("a change goes to the group of its default instance's worktree", () => {
        const groups = branchGroups(
            REPO,
            [
                change("on-main", instance(API_MAIN, "main", true)),
                change("on-feature", instance(API_WT, "feature")),
            ],
            [],
            NO_LINKS,
        )
        expect(shape(groups)).toEqual([
            { key: `wt:${API_MAIN}`, label: "main", heading: true, changes: ["on-main"], pullRequests: [] },
            { key: `wt:${API_WT}`, label: "feature", heading: true, changes: ["on-feature"], pullRequests: [] },
        ])
        expect(groups.every((group) => group.checkedOut)).toBe(true)
    })

    test("a change in several worktrees sits in its default instance's group only", () => {
        // The main worktree's instance is the default, wherever it is listed.
        const groups = branchGroups(
            REPO,
            [change("both", instance(API_WT, "feature"), instance(API_MAIN, "main", true))],
            [],
            NO_LINKS,
        )
        expect(shape(groups)).toEqual([
            { key: `wt:${API_MAIN}`, label: "main", heading: false, changes: ["both"], pullRequests: [] },
        ])
        // With no main-worktree instance the first one is the default.
        expect(
            branchGroups(
                REPO,
                [change("both", instance(API_WT, "feature"), instance("/code/api-2", "other"))],
                [],
                NO_LINKS,
            ).map((group) => group.label),
        ).toEqual(["feature"])
    })

    test("a detached worktree's group is labelled by its folder", () => {
        const groups = branchGroups(REPO, [change("spike", instance("/code/api-spike/", null))], [], NO_LINKS)
        expect(groups.map((group) => [group.label, group.branch])).toEqual([["api-spike", null]])
    })

    test("a change with no instance has no row, so it has no group", () => {
        expect(branchGroups(REPO, [change("ghost")], [], NO_LINKS)).toEqual([])
    })

    test("a linked pull request joins its worktree's group, beside that worktree's change", () => {
        const pr = listed("github", 42)
        const groups = branchGroups(
            REPO,
            [change("feature-change", instance(API_WT, "feature"))],
            [pr],
            links([], [[pr, [worktree(API, API_WT, "feature")]]]),
        )
        expect(shape(groups)).toEqual([
            {
                key: `wt:${API_WT}`,
                label: "feature",
                // The pair is one merged row, which has no heading.
                heading: false,
                changes: ["feature-change"],
                pullRequests: ["github#42"],
            },
        ])
    })

    test("a pull request linked to a worktree that hosts no change gets that worktree's group", () => {
        const pr = listed("github", 42)
        const groups = branchGroups(REPO, [], [pr], links([], [[pr, [worktree(API, API_WT, "feature")]]]))
        expect(groups.map((g) => [g.key, g.label, g.checkedOut, g.branch])).toEqual([
            [`wt:${API_WT}`, "feature", true, "feature"],
        ])
        // A linked detached worktree is named by its folder.
        expect(
            branchGroups(REPO, [], [pr], links([], [[pr, [worktree(API, API_WT, null)]]])).map(
                (g) => [g.label, g.branch],
            ),
        ).toEqual([["api-wt", null]])
    })

    test("only a worktree of THIS repository counts, and the first of them wins", () => {
        const pr = listed("github", 42)
        const linkedTo = links(
            [],
            [[pr, [worktree(WEB, "/code/web", "web-main"), worktree(API, API_WT, "feature"), worktree(API, API_MAIN, "main")]]],
        )
        expect(branchGroups(REPO, [], [pr], linkedTo).map((g) => g.key)).toEqual([`wt:${API_WT}`])
        // Under another repository the same pull request joins that one's worktree.
        expect(
            branchGroups({ repoId: WEB, defaultBranch: "main" }, [], [pr], linkedTo).map((g) => g.key),
        ).toEqual(["wt:/code/web"])
    })

    test("a pull request linked to no worktree here goes to a not-checked-out group for its head branch", () => {
        const pr = listed("github", 42, { sourceBranch: "spike" })
        const elsewhere = links([], [[pr, [worktree(WEB, "/code/web", "spike")]]])
        for (const snapshot of [NO_LINKS, elsewhere, null]) {
            const groups = branchGroups(REPO, [], [pr], snapshot)
            expect(groups.map((g) => [g.key, g.label, g.checkedOut, g.branch])).toEqual([
                ["head:spike", "spike", false, null],
            ])
        }
    })

    test("a fork's branch is labelled owner:branch, so it never joins the local branch", () => {
        const fork = listed("github", 42, { sourceRepoFullName: "ada/api", sourceBranch: "main" })
        const local = listed("github", 43, { sourceBranch: "main" })
        const groups = branchGroups(
            REPO,
            [change("on-main", instance(API_MAIN, "main", true))],
            [fork, local],
            NO_LINKS,
        )
        expect(shape(groups)).toEqual([
            { key: `wt:${API_MAIN}`, label: "main", heading: true, changes: ["on-main"], pullRequests: [] },
            { key: "head:ada:main", label: "ada:main", heading: true, changes: [], pullRequests: ["github#42"] },
            { key: "head:main", label: "main", heading: true, changes: [], pullRequests: ["github#43"] },
        ])
    })

    test("a worktree's group and a not-checked-out group of one label stay apart", () => {
        const unlinked = listed("github", 43, { sourceBranch: "main" })
        const groups = branchGroups(REPO, [change("on-main", instance(API_MAIN, "main", true))], [unlinked], NO_LINKS)
        expect(groups.map((g) => [g.key, g.checkedOut])).toEqual([
            [`wt:${API_MAIN}`, true],
            ["head:main", false],
        ])
    })

    test("two worktrees never share a group, even on one branch name", () => {
        const groups = branchGroups(
            REPO,
            [change("a", instance(API_MAIN, "main", true)), change("b", instance(API_WT, "main"))],
            [],
            NO_LINKS,
        )
        expect(groups.map((g) => g.key)).toEqual([`wt:${API_MAIN}`, `wt:${API_WT}`])
    })

    test("pull requests of one head branch share one not-checked-out group", () => {
        const groups = branchGroups(
            REPO,
            [],
            [listed("github", 2, { sourceBranch: "spike" }), listed("bitbucket", 1, { sourceBranch: "spike" })],
            NO_LINKS,
        )
        expect(shape(groups)).toEqual([
            { key: "head:spike", label: "spike", heading: true, changes: [], pullRequests: ["bitbucket#1", "github#2"] },
        ])
    })
})

describe("headBranchLabel", () => {
    test("the branch alone when the head repository is the destination", () => {
        expect(headBranchLabel(summary({ sourceBranch: "fix/login" }))).toBe("fix/login")
    })

    test("head and destination compare ignoring ASCII case", () => {
        expect(
            headBranchLabel(summary({ repoFullName: "acme/api", sourceRepoFullName: "Acme/API", sourceBranch: "x" })),
        ).toBe("x")
    })

    test("owner:branch for a fork, the owner being the head repository's", () => {
        expect(
            headBranchLabel(summary({ repoFullName: "acme/api", sourceRepoFullName: "ada/api", sourceBranch: "main" })),
        ).toBe("ada:main")
        // Same owner, another repository: still not the destination.
        expect(
            headBranchLabel(summary({ repoFullName: "acme/api", sourceRepoFullName: "acme/api-fork", sourceBranch: "x" })),
        ).toBe("acme:x")
    })

    test("the branch alone when the provider reports no head repository", () => {
        expect(headBranchLabel(summary({ sourceRepoFullName: "", sourceBranch: "gone" }))).toBe("gone")
    })
})

describe("branchGroups: order", () => {
    test("groups hosting a change come first, in the order their first change appears", () => {
        const one = instance("/code/one", "one")
        const two = instance("/code/two", "two")
        const zero = listed("github", 1)
        const linkedTo = links([], [[zero, [worktree(API, "/code/zero", "zero")]]])
        const alpha = change("alpha", one)
        const beta = change("beta", two)
        const gamma = change("gamma", one)
        // The tree's order with nothing starred…
        expect(branchGroups(REPO, [alpha, beta, gamma], [zero], linkedTo).map((g) => g.label)).toEqual([
            "one",
            "two",
            "zero",
        ])
        // …and with `beta` a favorite: favorite-first floats its group up.
        const starred = branchGroups(REPO, [beta, alpha, gamma], [zero], linkedTo)
        expect(shape(starred)).toEqual([
            { key: "wt:/code/two", label: "two", heading: true, changes: ["beta"], pullRequests: [] },
            { key: "wt:/code/one", label: "one", heading: true, changes: ["alpha", "gamma"], pullRequests: [] },
            { key: "wt:/code/zero", label: "zero", heading: true, changes: [], pullRequests: ["github#1"] },
        ])
    })

    test("a group hosting a change stays ahead of pull-request-only groups whatever its label", () => {
        const early = listed("github", 1, { sourceBranch: "aaa" })
        const groups = branchGroups(REPO, [change("z", instance("/code/zzz", "zzz"))], [early], NO_LINKS)
        expect(groups.map((g) => g.label)).toEqual(["zzz", "aaa"])
    })

    test("pull-request-only groups: checked out before not, each by label", () => {
        const b = listed("github", 1)
        const a = listed("github", 2)
        const y = listed("github", 3, { sourceBranch: "yak" })
        const x = listed("github", 4, { sourceBranch: "ant" })
        const groups = branchGroups(
            REPO,
            [],
            [y, b, x, a],
            links([], [
                [b, [worktree(API, "/code/b", "bee")]],
                [a, [worktree(API, "/code/a", "asp")]],
            ]),
        )
        expect(groups.map((g) => [g.label, g.checkedOut])).toEqual([
            ["asp", true],
            ["bee", true],
            ["ant", false],
            ["yak", false],
        ])
    })

    test("inside a group: changes in their order, then pull requests by provider and number", () => {
        const wt = worktree(API, API_WT, "feature")
        const g12 = listed("github", 12)
        const g7 = listed("github", 7)
        const b30 = listed("bitbucket", 30)
        const groups = branchGroups(
            REPO,
            [change("second", instance(API_WT, "feature")), change("first", instance(API_WT, "feature"))],
            [g12, b30, g7],
            links([], [[g12, [wt]], [g7, [wt]], [b30, [wt]]]),
        )
        expect(shape(groups)).toEqual([
            {
                key: `wt:${API_WT}`,
                label: "feature",
                heading: true,
                changes: ["second", "first"],
                pullRequests: ["bitbucket#30", "github#7", "github#12"],
            },
        ])
    })

    test("numbers order as numbers, and one number in two repositories by repository", () => {
        const groups = branchGroups(
            REPO,
            [],
            [
                listed("github", 10, { sourceBranch: "s" }),
                listed("github", 9, { sourceBranch: "s", repoFullName: "zeta/api", sourceRepoFullName: "zeta/api" }),
                listed("github", 9, { sourceBranch: "s", repoFullName: "Acme/api", sourceRepoFullName: "Acme/api" }),
                listed("github", 100, { sourceBranch: "s" }),
            ],
            NO_LINKS,
        )
        expect(groups[0]?.pullRequests.map((pr) => `${pr.row.repoFullName}#${pr.row.id}`)).toEqual([
            "Acme/api#9",
            "zeta/api#9",
            "acme/api#10",
            "acme/api#100",
        ])
    })

    test("the order does not depend on the order the provider listed them in, or on updated times", () => {
        const older = listed("github", 7, { sourceBranch: "s", updatedAtUnix: 10 })
        const newer = listed("github", 12, { sourceBranch: "s", updatedAtUnix: 99 })
        const forward = branchGroups(REPO, [], [older, newer], NO_LINKS)
        const backward = branchGroups(REPO, [], [newer, older], NO_LINKS)
        expect(shape(forward)).toEqual(shape(backward))
        expect(forward[0]?.pullRequests).toEqual([older, newer])
    })

    test("the input lists are left as they were", () => {
        const pullRequests = [listed("github", 12, { sourceBranch: "s" }), listed("github", 7, { sourceBranch: "s" })]
        const before = [...pullRequests]
        branchGroups(REPO, [], pullRequests, NO_LINKS)
        expect(pullRequests).toEqual(before)
    })
})

describe("branchGroups: the heading", () => {
    const onMain = change("on-main", instance(API_MAIN, "main", true))

    test("a lone worktree group on the default branch has no heading", () => {
        expect(branchGroups(REPO, [onMain], [], NO_LINKS).map((g) => g.heading)).toEqual([false])
        // The same for a lone group holding only a linked pull request.
        const pr = listed("github", 1)
        expect(
            branchGroups(REPO, [], [pr], links([], [[pr, [worktree(API, API_MAIN, "main")]]])).map(
                (g) => g.heading,
            ),
        ).toEqual([false])
    })

    test("a second group brings every heading back", () => {
        const spike = listed("github", 1, { sourceBranch: "spike" })
        expect(branchGroups(REPO, [onMain], [spike], NO_LINKS).map((g) => [g.label, g.heading])).toEqual([
            ["main", true],
            ["spike", true],
        ])
    })

    test("a lone group off the default branch keeps its heading", () => {
        expect(
            branchGroups(REPO, [change("f", instance(API_WT, "feature"))], [], NO_LINKS).map((g) => g.heading),
        ).toEqual([true])
    })

    test("a lone not-checked-out group keeps its heading, even when it is named for the default branch", () => {
        const pr = listed("github", 1, { sourceBranch: "main" })
        expect(branchGroups(REPO, [], [pr], NO_LINKS).map((g) => [g.label, g.heading])).toEqual([
            ["main", true],
        ])
    })

    test("a lone detached worktree keeps its heading, even when its folder is named for the default branch", () => {
        const groups = branchGroups(REPO, [change("d", instance("/code/main", null))], [], NO_LINKS)
        expect(groups.map((g) => [g.label, g.heading])).toEqual([["main", true]])
    })

    test("a repository whose default branch is unknown always shows its headings", () => {
        const unknown = { repoId: API, defaultBranch: null }
        expect(branchGroups(unknown, [onMain], [], NO_LINKS).map((g) => g.heading)).toEqual([true])
        expect(
            branchGroups(unknown, [change("d", instance("/code/x", null))], [], NO_LINKS).map((g) => g.heading),
        ).toEqual([true])
    })

    test("no rows, no groups", () => {
        expect(branchGroups(REPO, [], [], NO_LINKS)).toEqual([])
    })
})

describe("branchGroupName", () => {
    test("a checked-out group is named by its label", () => {
        expect(branchGroupName({ label: "main", checkedOut: true }, true)).toBe("main")
        expect(branchGroupName({ label: "main", checkedOut: true }, false)).toBe("main")
    })

    test("a group that is not checked out says so, where that is worth saying", () => {
        expect(branchGroupName({ label: "spike", checkedOut: false }, true)).toBe("spike, not checked out")
        // Under "Other repositories" every group is not checked out.
        expect(branchGroupName({ label: "spike", checkedOut: false }, false)).toBe("spike")
    })
})

// ---- otherRepositories ---------------------------------------------------

describe("otherRepositories", () => {
    test("groups by provider and destination repository, ignoring ASCII case", () => {
        const others = otherRepositories([
            listed("github", 9, { repoFullName: "acme/docs", sourceBranch: "b" }),
            listed("github", 3, { repoFullName: "Acme/Docs", sourceBranch: "a" }),
        ])
        expect(others).toHaveLength(1)
        expect(others[0]).toMatchObject({
            id: "other:github:acme/docs",
            provider: "github",
            // As its first pull request spells it.
            name: "acme/docs",
            count: 2,
        })
        expect(shape(others[0]!.groups)).toEqual([
            { key: "head:a", label: "a", heading: true, changes: [], pullRequests: ["github#3"] },
            { key: "head:b", label: "b", heading: true, changes: [], pullRequests: ["github#9"] },
        ])
    })

    test("every group there is not checked out and always shows its heading", () => {
        // A lone group named for a common default branch still has its heading.
        const [only] = otherRepositories([listed("github", 1, { repoFullName: "acme/docs", sourceBranch: "main" })])
        expect(only?.groups.map((g) => [g.label, g.checkedOut, g.heading])).toEqual([["main", false, true]])
    })

    test("inside a group, rows by ascending number; a fork's branch is owner:branch", () => {
        const [docs] = otherRepositories([
            listed("github", 12, { repoFullName: "acme/docs", sourceBranch: "s" }),
            listed("github", 7, { repoFullName: "acme/docs", sourceBranch: "s" }),
            listed("github", 8, { repoFullName: "acme/docs", sourceRepoFullName: "ada/docs", sourceBranch: "s" }),
        ])
        expect(shape(docs!.groups)).toEqual([
            { key: "head:ada:s", label: "ada:s", heading: true, changes: [], pullRequests: ["github#8"] },
            { key: "head:s", label: "s", heading: true, changes: [], pullRequests: ["github#7", "github#12"] },
        ])
    })

    test("repositories are ordered by name, then provider: BitBucket's before GitHub's", () => {
        const others = otherRepositories([
            listed("github", 1, { repoFullName: "zeta/app" }),
            listed("github", 2, { repoFullName: "acme/api" }),
            listed("bitbucket", 3, { repoFullName: "Beta/app" }),
            listed("bitbucket", 4, { repoFullName: "acme/api" }),
        ])
        expect(others.map((r) => [r.name, r.provider, r.count])).toEqual([
            ["acme/api", "bitbucket", 1],
            ["acme/api", "github", 1],
            ["Beta/app", "bitbucket", 1],
            ["zeta/app", "github", 1],
        ])
        expect(new Set(others.map((r) => r.id)).size).toBe(4)
    })

    test("a row naming no repository is still listed, under a stand-in name", () => {
        const [unknown] = otherRepositories([listed("github", 1, { repoFullName: "", url: "" })])
        expect(unknown).toMatchObject({ id: "other:github:", name: UNKNOWN_REPOSITORY, count: 1 })
    })

    test("nothing to list, no section", () => {
        expect(otherRepositories([])).toEqual([])
    })
})

// ---- Node ids and paths --------------------------------------------------

describe("node ids", () => {
    test("an other-repository row lowers the repository's ASCII letters, and nothing else", () => {
        expect(otherRepositoryId("github", "Acme/API")).toBe("other:github:acme/api")
        expect(otherRepositoryId("bitbucket", "Ärger/Repo")).toBe("other:bitbucket:Ärger/repo")
    })

    test("a pull-request row embeds its container, provider, repository and number", () => {
        const pr = listed("github", 42, { repoFullName: "Acme/API" })
        expect(pullRequestRowId("repo:/code/api/.git", pr)).toBe("repo:/code/api/.git/pr:github:acme/api#42")
        expect(pullRequestRowId("other:github:acme/api", pr)).toBe("other:github:acme/api/pr:github:acme/api#42")
    })

    test("two providers' pull requests of one name and number have two ids", () => {
        expect(pullRequestRowId("c", listed("github", 7))).not.toBe(pullRequestRowId("c", listed("bitbucket", 7)))
        expect(pullRequestRowId("c", listed("github", 7))).not.toBe(pullRequestRowId("c", listed("github", 8)))
    })

    test("a row naming no repository is keyed by its URL", () => {
        const pr = listed("github", 5, { repoFullName: "", url: "https://GitHub.com/x/y/pull/5" })
        expect(pullRequestRowId("c", pr)).toBe("c/pr:github:https://github.com/x/y/pull/5#5")
    })
})

describe("pullRequestNodePath", () => {
    const address = (overrides: Partial<PullRequestAddress> = {}): PullRequestAddress => ({
        kind: "pullRequest",
        provider: "github",
        owner: "acme",
        repo: "api",
        number: 42,
        ...overrides,
    })
    const pr = listed("github", 42, { repoFullName: "Acme/API" })
    const placement = {
        repositories: [
            { repoId: API, pullRequests: [listed("github", 41), pr] },
            { repoId: WEB, pullRequests: [pr] },
        ],
        other: [],
    }

    test("is [repository row, pull-request row], matching owner and repository ignoring ASCII case", () => {
        const container = repositoryRowId(API)
        expect(pullRequestNodePath(address(), placement)).toEqual([container, pullRequestRowId(container, pr)])
        expect(pullRequestNodePath(address({ owner: "ACME", repo: "Api" }), placement)).toEqual([
            container,
            pullRequestRowId(container, pr),
        ])
    })

    test("a pull request under several repositories selects its first placement", () => {
        expect(pullRequestNodePath(address(), placement)?.[0]).toBe(repositoryRowId(API))
        const reversed = { ...placement, repositories: [...placement.repositories].reverse() }
        expect(pullRequestNodePath(address(), reversed)?.[0]).toBe(repositoryRowId(WEB))
    })

    test("another number, provider, owner or repository names another pull request", () => {
        expect(pullRequestNodePath(address({ number: 43 }), placement)).toBeNull()
        expect(pullRequestNodePath(address({ provider: "bitbucket" }), placement)).toBeNull()
        expect(pullRequestNodePath(address({ owner: "other" }), placement)).toBeNull()
        expect(pullRequestNodePath(address({ repo: "web" }), placement)).toBeNull()
        // Only ASCII letters fold.
        expect(
            pullRequestNodePath(address({ owner: "ärger" }), {
                repositories: [{ repoId: API, pullRequests: [listed("github", 42, { repoFullName: "Ärger/api" })] }],
                other: [],
            }),
        ).toBeNull()
    })

    test("one under no repository selects its other-repository row", () => {
        const docs = listed("bitbucket", 3, { repoFullName: "Acme/Docs" })
        const container = otherRepositoryId("bitbucket", "Acme/Docs")
        expect(container).toBe("other:bitbucket:acme/docs")
        expect(
            pullRequestNodePath(
                address({ provider: "bitbucket", owner: "acme", repo: "docs", number: 3 }),
                { repositories: [{ repoId: API, pullRequests: [] }], other: [listed("github", 3), docs] },
            ),
        ).toEqual([container, pullRequestRowId(container, docs)])
    })

    test("a registered repository's placement wins over the other repositories", () => {
        expect(pullRequestNodePath(address(), { ...placement, other: [pr] })?.[0]).toBe(repositoryRowId(API))
    })

    test("a row without a web URL has no address, so it is never selected", () => {
        const urlLess = listed("github", 42, { url: "" })
        expect(
            pullRequestNodePath(address(), { repositories: [], other: [urlLess] }),
        ).toBeNull()
    })

    test("nothing listed, nothing selected", () => {
        expect(pullRequestNodePath(address(), { repositories: [], other: [] })).toBeNull()
    })
})

// ---- Wording -------------------------------------------------------------

describe("wording", () => {
    test("a pull-request count reads in words, singular and plural", () => {
        expect(pullRequestCountLabel(1)).toBe("1 pull request")
        expect(pullRequestCountLabel(2)).toBe("2 pull requests")
    })

    test("a row's tooltip names the title, the provider and the full owner/repo#number, never the URL", () => {
        const title = pullRequestRowTitle(listed("github", 42, { title: "Add rate limits" }))
        expect(title).toBe("Add rate limits\nGitHub pull request acme/api#42\nInto main")
        expect(title).not.toContain("https://")
        // No target reported: no line for it.
        expect(pullRequestRowTitle(listed("github", 42, { title: "T", destinationBranch: "" }))).toBe(
            "T\nGitHub pull request acme/api#42",
        )
        expect(pullRequestRowTitle(listed("bitbucket", 3, { title: "T" }))).toContain(
            "BitBucket pull request acme/api#3",
        )
    })

    test("a row names its target branch only when it is not the repository's default", () => {
        const intoMain = { destinationBranch: "main" }
        expect(showsTargetBranch(intoMain, "main")).toBe(false)
        expect(showsTargetBranch({ destinationBranch: "release/2" }, "main")).toBe(true)
        // Branch names are compared exactly, as git compares them.
        expect(showsTargetBranch({ destinationBranch: "Main" }, "main")).toBe(true)
        // An unknown default (an unregistered repository) always names it.
        expect(showsTargetBranch(intoMain, null)).toBe(true)
        // Nothing to name.
        expect(showsTargetBranch({ destinationBranch: "" }, null)).toBe(false)
    })

    test("a row with nothing to open says so in its tooltip", () => {
        expect(pullRequestRowTitle(listed("github", 42, { url: "" }))).toContain(
            "It cannot be opened: its provider gave no web address.",
        )
        // A row no address can name, though it has a URL.
        expect(pullRequestRowTitle(listed("github", 42, { repoFullName: "no-slash" }))).toContain(
            "It cannot be opened here.",
        )
        expect(pullRequestRowTitle(listed("github", 42))).not.toContain("cannot be opened")
    })
})

// ---- treeNotices ---------------------------------------------------------

describe("treeNotices", () => {
    test("a provider not read yet, disabled, or with nothing to report has no line", () => {
        expect(treeNotices(null, null)).toEqual([])
        expect(treeNotices(bitbucket({ status: "disabled" }), github({ status: "disabled" }))).toEqual([])
        // Enabled, and listing rows or none: an empty list is not a notice.
        expect(treeNotices(bitbucket(), github())).toEqual([])
        expect(
            treeNotices(bitbucket({ pullRequests: [summary()] }), github({ authored: [summary()] })),
        ).toEqual([])
    })

    test("unauthenticated: the provider's message, with the way to Settings", () => {
        expect(
            treeNotices(bitbucket({ status: "unauthenticated" }), github({ status: "unauthenticated" })),
        ).toEqual([
            {
                key: "bitbucket:unauthenticated",
                provider: "bitbucket",
                kind: "unauthenticated",
                text: PROVIDER_MESSAGES.bitbucket.unauthenticated,
                title: null,
                opensSettings: true,
            },
            {
                key: "github:unauthenticated",
                provider: "github",
                kind: "unauthenticated",
                text: PROVIDER_MESSAGES.github.unauthenticated,
                title: null,
                opensSettings: true,
            },
        ])
    })

    test("unavailable: the provider's message, and BitBucket's reason when it carries one", () => {
        expect(treeNotices(bitbucket({ status: "unavailable" }), github({ status: "unavailable" }))).toEqual([
            {
                key: "bitbucket:unavailable",
                provider: "bitbucket",
                kind: "unavailable",
                text: "BitBucket is unavailable right now.",
                title: null,
                opensSettings: false,
            },
            {
                key: "github:unavailable",
                provider: "github",
                kind: "unavailable",
                text: "GitHub is unavailable right now.",
                title: null,
                opensSettings: false,
            },
        ])
        const [reasoned] = treeNotices(bitbucket({ status: "unavailable", reason: { kind: "timeout" } }), null)
        expect(reasoned?.text).toBe("BitBucket is unavailable: the request timed out.")
        expect(reasoned?.title).toBeNull()
    })

    test("an untrusted certificate adds how a root CA is added, on request", () => {
        const reason = { kind: "certificateUntrusted" } as const
        expect(treeNotices(bitbucket({ status: "unavailable", reason }), null)[0]?.title).toBe(CERTIFICATE_HINT)
        expect(treeNotices(bitbucket({ stale: true, reason }), null)[0]?.title).toBe(CERTIFICATE_HINT)
        expect(treeNotices(bitbucket({ stale: true, reason: { kind: "dns" } }), null)[0]?.title).toBeNull()
    })

    test("stale: says the list shown is the last one read, and why", () => {
        expect(treeNotices(bitbucket({ stale: true }), github({ stale: true }))).toEqual([
            {
                key: "bitbucket:stale",
                provider: "bitbucket",
                kind: "stale",
                text: "Showing the last list — BitBucket could not be reached.",
                title: null,
                opensSettings: false,
            },
            {
                key: "github:stale",
                provider: "github",
                kind: "stale",
                text: "Showing the last lists — GitHub could not be reached.",
                title: null,
                opensSettings: false,
            },
        ])
        expect(treeNotices(bitbucket({ stale: true, reason: { kind: "timeout" } }), null)[0]?.text).toBe(
            "Showing the last list — BitBucket is unavailable: the request timed out.",
        )
    })

    test("GitHub's withheld results are counted, and explained on request", () => {
        const [three] = treeNotices(null, github({ withheld: 3 }))
        expect(three).toEqual({
            key: "github:withheld",
            provider: "github",
            kind: "withheld",
            text: "3 results withheld by GitHub",
            title: WITHHELD_HINT,
            opensSettings: false,
        })
        expect(WITHHELD_HINT).toContain("single sign-on")
        expect(WITHHELD_HINT).toContain("fine-grained token")
        expect(treeNotices(null, github({ withheld: 1 }))[0]?.text).toBe("1 result withheld by GitHub")
    })

    test("BitBucket's skipped workspaces are counted, and named on request", () => {
        const [two] = treeNotices(bitbucket({ skippedWorkspaces: ["locked", "gone"] }), null)
        expect(two).toEqual({
            key: "bitbucket:skipped",
            provider: "bitbucket",
            kind: "skipped",
            text: "2 BitBucket workspaces skipped",
            title: "Skipped (no access): locked, gone",
            opensSettings: false,
        })
        expect(treeNotices(bitbucket({ skippedWorkspaces: ["locked"] }), null)[0]?.text).toBe(
            "1 BitBucket workspace skipped",
        )
    })

    test("one line per condition, BitBucket's before GitHub's, with distinct keys", () => {
        const notices = treeNotices(
            bitbucket({ stale: true, skippedWorkspaces: ["locked"] }),
            github({ stale: true, withheld: 2 }),
        )
        expect(notices.map((notice) => notice.key)).toEqual([
            "bitbucket:stale",
            "bitbucket:skipped",
            "github:stale",
            "github:withheld",
        ])
    })

    test("a provider without a list reports only that", () => {
        // What was withheld or skipped belongs to a list; there is none here.
        expect(
            treeNotices(
                bitbucket({ status: "unavailable", stale: true, skippedWorkspaces: ["locked"] }),
                github({ status: "unauthenticated", stale: true, withheld: 2 }),
            ).map((notice) => notice.key),
        ).toEqual(["bitbucket:unavailable", "github:unauthenticated"])
    })

    test("every line names its provider", () => {
        const notices = [
            ...treeNotices(bitbucket({ status: "unauthenticated" }), github({ status: "unauthenticated" })),
            ...treeNotices(bitbucket({ status: "unavailable" }), github({ status: "unavailable" })),
            ...treeNotices(
                bitbucket({ stale: true, skippedWorkspaces: ["x"] }),
                github({ stale: true, withheld: 1 }),
            ),
        ]
        expect(notices).toHaveLength(8)
        for (const notice of notices) {
            expect(notice.text).toContain(notice.provider === "github" ? "GitHub" : "BitBucket")
        }
    })
})

// ---- The whole model -----------------------------------------------------

describe("pullRequestTreeModel", () => {
    const mine = summary({ id: 42 })
    const docs = summary({ id: 3, repoFullName: "acme/docs", sourceBranch: "spike" })
    const views = [repoView(API), flatView("/flat")]
    const snapshot = () => github({ authored: [{ ...mine }, { ...docs }], withheld: 1 })
    const read: PullRequestLinks = {
        worktrees: [],
        pullRequests: [],
        repositories: [
            { url: mine.url, repoIds: [API] },
            { url: docs.url, repoIds: [] },
        ],
    }

    test("places, groups the unregistered repositories and collects the notices", () => {
        const model = pullRequestTreeModel(views, null, snapshot(), read)
        expect(model.repositories.map((r) => [r.repoId, r.pullRequests.map((pr) => pr.row.id)])).toEqual([
            [API, [42]],
        ])
        expect(model.other.map((r) => [r.name, r.count])).toEqual([["acme/docs", 1]])
        expect(model.notices.map((notice) => notice.key)).toEqual(["github:withheld"])
    })

    test("before the links are read it lists no pull request, and still says what a provider reports", () => {
        const model = pullRequestTreeModel(views, null, snapshot(), null)
        expect(model.repositories).toEqual([{ repoId: API, pullRequests: [] }])
        expect(model.other).toEqual([])
        expect(model.notices.map((notice) => notice.key)).toEqual(["github:withheld"])
    })

    test("an equal refresh shares every part of the model before it", () => {
        const before = pullRequestTreeModel(views, null, snapshot(), read)
        // A refresh: new objects, equal content.
        expect(shareStructure(before, pullRequestTreeModel(views, null, snapshot(), read))).toBe(before)
    })

    test("a refresh that changes one repository's row keeps every other part", () => {
        const two = [repoView(API), repoView(WEB)]
        const other = summary({ id: 7, repoFullName: "acme/web" })
        const both: PullRequestLinks = {
            ...read,
            repositories: [...read.repositories, { url: other.url, repoIds: [WEB] }],
        }
        const refresh = (checks: PullRequestSummary["checks"]) =>
            pullRequestTreeModel(
                two,
                null,
                github({ authored: [{ ...mine }, { ...other, checks }, { ...docs }] }),
                both,
            )
        const before = refresh(null)
        const after = shareStructure(before, refresh("failing"))
        expect(after).not.toBe(before)
        expect(after.repositories[0]).toBe(before.repositories[0])
        expect(after.repositories[1]).not.toBe(before.repositories[1])
        expect(after.repositories[1]?.pullRequests[0]?.row.checks).toBe("failing")
        expect(after.other).toBe(before.other)
        expect(after.notices).toBe(before.notices)
    })
})
