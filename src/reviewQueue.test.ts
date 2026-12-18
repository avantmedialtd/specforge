import { describe, expect, test } from "bun:test"
import { PROVIDER_MESSAGES, type PullRequestSnapshot } from "./pullRequestSnapshot"
import { pullRequestTreeModel, treeNotices, WITHHELD_HINT } from "./pullRequestTree"
import { updateKey, updateSignals } from "./pullRequestUpdates"
import {
    GROUP_HEADINGS,
    NOTHING_WAITING,
    REVIEW_QUEUE_TITLE,
    checkingText,
    nothingWaitingOn,
    queueRowKey,
    reviewQueue,
    type ReviewQueue,
} from "./reviewQueue"
import type { PullRequestProviderFlags } from "./routing/resolve"
import type {
    BitbucketPullRequestsState,
    GithubPullRequestsState,
    PullRequestsStatus,
    PullRequestSummary,
} from "./types"

function summary(id: number, overrides: Partial<PullRequestSummary> = {}): PullRequestSummary {
    const repoFullName = overrides.repoFullName ?? "acme/api"
    return {
        id,
        title: `Pull request ${id}`,
        repoFullName,
        sourceRepoFullName: repoFullName,
        sourceBranch: `feature-${id}`,
        destinationBranch: "main",
        url: `https://github.com/${repoFullName}/pull/${id}`,
        draft: false,
        updatedAtUnix: 1_700_000_000 - id,
        review: null,
        openTasks: 0,
        author: null,
        checks: null,
        conflicting: false,
        unresolvedThreads: 0,
        headCommit: null,
        commits: null,
        comments: null,
        ...overrides,
    }
}

function github(
    authored: PullRequestSummary[] = [],
    reviewRequested: PullRequestSummary[] = [],
    more: Partial<GithubPullRequestsState> = {},
): PullRequestSnapshot {
    return {
        provider: "github",
        snapshot: { status: "ok", stale: false, fetchedAtUnix: 1, authored, reviewRequested, withheld: 0, ...more },
    }
}

function bitbucket(
    pullRequests: PullRequestSummary[] = [],
    reviewRequested: PullRequestSummary[] = [],
    more: Partial<BitbucketPullRequestsState> = {},
): PullRequestSnapshot {
    return {
        provider: "bitbucket",
        snapshot: {
            status: "ok",
            stale: false,
            fetchedAtUnix: 1,
            pullRequests,
            reviewRequested,
            skippedWorkspaces: [],
            reason: null,
            ...more,
        },
    }
}

const ON: PullRequestProviderFlags = { github: true, bitbucket: true }
const GITHUB_ONLY: PullRequestProviderFlags = { github: true, bitbucket: false }
const BITBUCKET_ONLY: PullRequestProviderFlags = { github: false, bitbucket: true }

/// The snapshot each provider starts with, before its first poll lands.
const githubAt = (status: PullRequestsStatus) => github([], [], { status })
const bitbucketAt = (status: PullRequestsStatus) => bitbucket([], [], { status })

/// Each group as `kind: provider#id …`, for reading a whole card at once.
function shape(queue: ReviewQueue | null): string[] | null {
    return queue?.groups.map(
        (group) => `${group.kind}: ${group.pullRequests.map((pr) => `${pr.provider}#${pr.row.id}`).join(" ")}`,
    ) ?? null
}

/// What the card says besides its groups: the quiet note, then each line.
function says(queue: ReviewQueue | null): string[] | null {
    if (!queue) { return null }
    return [...(queue.empty ? [queue.empty] : []), ...queue.lines.map((line) => line.text)]
}

function states(queue: ReviewQueue | null) {
    return queue?.providers.map(({ provider, state, stale, partial }) =>
        `${provider}:${state}${stale ? "+stale" : ""}${partial ? "+partial" : ""}`,
    )
}

const changes = { review: { approvals: 0, changesRequested: 1, pending: 0 } }

describe("reviewQueue: recently updated", () => {
    test("news crosses providers and includes passing builds and already-approved reviews", () => {
        const own = summary(1, { checks: "passing", updatedAtUnix: 10 })
        const approved = summary(1, {
            review: { approvals: 1, changesRequested: 0, pending: 0 },
            comments: 3,
            updatedAtUnix: 20,
        })
        const seen = new Map([
            [updateKey("github", own)!, updateSignals({ ...own, checks: "pending" })],
            [updateKey("bitbucket", approved)!, updateSignals({ ...approved, comments: 2 })],
        ])
        const bb = bitbucket([], [approved], { stale: true })
        const gh = github([own])
        const queue = reviewQueue(ON, bb, gh, seen)!
        expect(queue.updates.map((pr) => [pr.provider, pr.update, pr.stale])).toEqual([
            ["bitbucket", "1 new comment", true],
            ["github", "Build updated", false],
        ])
        expect(shape(queue)).toEqual(["reviewRequested: bitbucket#1"])
        expect(reviewQueue(GITHUB_ONLY, bb, gh, seen)?.updates.map((pr) => pr.provider)).toEqual(["github"])
    })

    test("one entry per updated PR; reading clears news but leaves review requests in snapshot order", () => {
        const row = summary(7, { headCommit: "abcd", comments: 3 })
        const snapshot = github([], [summary(5), row])
        const key = updateKey("github", row)!
        const seen = new Map([[key, updateSignals({ ...row, headCommit: "0000", comments: 1 })]])
        const queue = () => reviewQueue(GITHUB_ONLY, null, snapshot, seen)!
        expect(queue().updates.map((pr) => pr.update)).toEqual(["New commits · 2 new comments"])
        expect(shape(queue())).toEqual(["reviewRequested: github#5 github#7"])
        seen.set(key, updateSignals(row))
        expect(queue().updates).toEqual([])
        expect(shape(queue())).toEqual(["reviewRequested: github#5 github#7"])
    })
})

describe("reviewQueue: groups", () => {
    test("a morning queue: GitHub's review requests, then BitBucket's, then changes requested", () => {
        const queue = reviewQueue(
            ON,
            bitbucket([], [summary(7, { repoFullName: "acme/handbook" })]),
            github([summary(3, changes), summary(4)], [summary(1), summary(2)]),
        )
        expect(shape(queue)).toEqual([
            "reviewRequested: github#1 github#2 bitbucket#7",
            "changesRequested: github#3",
        ])
        expect(queue?.groups.map((group) => group.heading)).toEqual(["Review requested", "Changes requested"])
        expect(queue?.empty).toBeNull()
        expect(queue?.lines).toEqual([])
    })

    test("the three groups come in their fixed order whatever the snapshots' order", () => {
        const queue = reviewQueue(
            ON,
            // A BitBucket row carries no checks (`checks: null`): only GitHub
            // fills Failing checks.
            bitbucket([summary(21, changes)]),
            github([summary(10, { checks: "failing" }), summary(11, changes)], [summary(12)]),
        )
        expect(shape(queue)).toEqual([
            "reviewRequested: github#12",
            "changesRequested: github#11 bitbucket#21",
            "failingChecks: github#10",
        ])
    })

    test("rows keep their snapshot's order; nothing re-sorts them by time", () => {
        // The snapshot lists newest updated first; a row out of that order in
        // the fixture stays where the snapshot put it.
        const queue = reviewQueue(
            GITHUB_ONLY,
            null,
            github([], [summary(5, { updatedAtUnix: 10 }), summary(6, { updatedAtUnix: 99 })]),
        )
        expect(shape(queue)).toEqual(["reviewRequested: github#5 github#6"])
    })

    test("a pull request with requested changes and failing checks is listed under Changes requested only", () => {
        const queue = reviewQueue(GITHUB_ONLY, null, github([summary(3, { ...changes, checks: "failing" })]))
        expect(shape(queue)).toEqual(["changesRequested: github#3"])
    })

    test("an own pull request with nothing wrong, pending or passing checks, or no review is not listed", () => {
        const queue = reviewQueue(
            ON,
            bitbucket([summary(1)]),
            github([
                summary(2, { checks: "pending" }),
                summary(3, { checks: "passing", review: { approvals: 2, changesRequested: 0, pending: 1 } }),
                summary(4, { review: null, checks: null }),
            ]),
        )
        expect(queue?.groups).toEqual([])
        expect(queue?.empty).toBe(NOTHING_WAITING)
    })

    test("a pull request awaiting review is listed for its role, whatever its checks or review say", () => {
        const queue = reviewQueue(GITHUB_ONLY, null, github([], [summary(8, { ...changes, checks: "failing" })]))
        expect(shape(queue)).toEqual(["reviewRequested: github#8"])
    })

    test("a BitBucket pull request stays listed after its reviewers respond, the account included", () => {
        const approved = summary(7, { review: { approvals: 2, changesRequested: 0, pending: 0 } })
        const refused = summary(8, { review: { approvals: 0, changesRequested: 1, pending: 0 } })
        const queue = reviewQueue(BITBUCKET_ONLY, bitbucket([], [approved, refused]), null)
        expect(shape(queue)).toEqual(["reviewRequested: bitbucket#7 bitbucket#8"])
        const alone = reviewQueue(BITBUCKET_ONLY, bitbucket([], [approved]), null)
        expect(shape(alone)).toEqual(["reviewRequested: bitbucket#7"])
        expect(says(alone)).toEqual([])
    })

    test("rows of a stale snapshot are listed, marked stale; the other provider's are not", () => {
        const queue = reviewQueue(ON, bitbucket([], [summary(7)]), github([], [summary(1)], { stale: true }))
        expect(queue?.groups[0]?.pullRequests.map((pr) => [pr.provider, pr.stale])).toEqual([
            ["github", true],
            ["bitbucket", false],
        ])
    })

    test("a provider switched off contributes no rows, even while its last snapshot still lists some", () => {
        const queue = reviewQueue(GITHUB_ONLY, bitbucket([], [summary(9)]), github([], [summary(1)]))
        expect(shape(queue)).toEqual(["reviewRequested: github#1"])
        expect(states(queue)).toEqual(["github:listed", "bitbucket:off"])
    })

    test("a row with news carries the reason the tree's badge shows, from the same baseline", () => {
        const row = summary(1, { headCommit: "aaaa", commits: 3, comments: 2 })
        const snapshot = github([], [row])
        const seen = new Map([[updateKey("github", row)!, updateSignals({ ...row, headCommit: "bbbb", commits: 1 })]])
        const queue = reviewQueue(GITHUB_ONLY, null, snapshot, seen)
        const links = { worktrees: [], pullRequests: [], repositories: [{ url: row.url, repoIds: [] }] }
        const tree = pullRequestTreeModel([], null, snapshot, links, seen)
        expect(queue?.groups[0]?.pullRequests[0]?.update).toBe("2 new commits")
        expect(tree.other[0]?.groups[0]?.pullRequests[0]?.update).toBe("2 new commits")
    })

    test("without news, or without baselines, a row carries no reason", () => {
        const row = summary(1, { headCommit: "aaaa" })
        const seen = new Map([[updateKey("github", row)!, updateSignals(row)]])
        expect(reviewQueue(GITHUB_ONLY, null, github([], [row]), seen)?.groups[0]?.pullRequests[0]?.update)
            .toBeUndefined()
        expect(reviewQueue(GITHUB_ONLY, null, github([], [row]))?.groups[0]?.pullRequests[0]?.update)
            .toBeUndefined()
    })

    test("the title and group headings", () => {
        expect(REVIEW_QUEUE_TITLE).toBe("Waiting on you")
        expect(GROUP_HEADINGS).toEqual({
            reviewRequested: "Review requested",
            changesRequested: "Changes requested",
            failingChecks: "Failing checks",
        })
    })
})

describe("reviewQueue: presence and provider states", () => {
    test("absent when both flags are off", () => {
        expect(reviewQueue({ github: false, bitbucket: false }, bitbucket(), github())).toBeNull()
    })

    test("nothing while the flags are unread, so the card neither flashes nor is taken away", () => {
        expect(reviewQueue({ github: null, bitbucket: null }, bitbucket(), github())).toBeNull()
        expect(reviewQueue({ github: false, bitbucket: null }, null, null)).toBeNull()
    })

    test("present from the moment one flag is on, the other still unread", () => {
        const queue = reviewQueue({ github: true, bitbucket: null }, null, null)
        expect(states(queue)).toEqual(["github:checking", "bitbucket:off"])
        expect(says(queue)).toEqual(["Checking GitHub…"])
    })

    test("each state of a provider that is on", () => {
        const at = (snapshot: PullRequestSnapshot | null) => states(reviewQueue(GITHUB_ONLY, null, snapshot))?.[0]
        expect(at(null)).toBe("github:checking")
        expect(at(githubAt("disabled"))).toBe("github:checking")
        expect(at(githubAt("unauthenticated"))).toBe("github:signedOut")
        expect(at(githubAt("unavailable"))).toBe("github:unavailable")
        expect(at(github())).toBe("github:listed")
        expect(at(github([], [], { stale: true }))).toBe("github:listed+stale")
        expect(at(github([], [], { withheld: 2 }))).toBe("github:listed+partial")
        const skipped = bitbucket([], [], { skippedWorkspaces: ["old"] })
        expect(states(reviewQueue(BITBUCKET_ONLY, skipped, null))?.[1]).toBe("bitbucket:listed+partial")
    })

    test("the cold start: flags on, snapshots still disabled, then listed", () => {
        // Flags unread: nothing.
        expect(reviewQueue({ github: null, bitbucket: null }, bitbucketAt("disabled"), githubAt("disabled")))
            .toBeNull()
        // Flags read, no poll landed: the card, checking both, no quiet note.
        const checking = reviewQueue(ON, bitbucketAt("disabled"), githubAt("disabled"))
        expect(states(checking)).toEqual(["github:checking", "bitbucket:checking"])
        expect(says(checking)).toEqual([checkingText("github"), checkingText("bitbucket")])
        expect(checking?.empty).toBeNull()
        // GitHub landed with nothing for the reader; BitBucket still checking.
        const half = reviewQueue(ON, bitbucketAt("disabled"), github())
        expect(says(half)).toEqual(["Nothing waiting on you on GitHub", "Checking BitBucket…"])
        // Both landed, nothing waiting.
        expect(says(reviewQueue(ON, bitbucket(), github()))).toEqual([NOTHING_WAITING])
        // Both landed with rows: groups, no note, no lines.
        const listed = reviewQueue(ON, bitbucket(), github([], [summary(1)]))
        expect(shape(listed)).toEqual(["reviewRequested: github#1"])
        expect(says(listed)).toEqual([])
    })

    test("signed out: the tree's words and its way to Settings, never 'Nothing waiting on you'", () => {
        const queue = reviewQueue(GITHUB_ONLY, null, githubAt("unauthenticated"))
        expect(queue?.empty).toBeNull()
        expect(queue?.lines).toEqual([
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

    test("unavailable: the tree's words, with BitBucket's reason", () => {
        const down = bitbucket([], [], { status: "unavailable", reason: { kind: "timeout" } })
        const queue = reviewQueue(BITBUCKET_ONLY, down, null)
        expect(queue?.empty).toBeNull()
        expect(queue?.lines).toEqual(treeNotices(down, null))
        expect(queue?.lines[0]?.text).toStartWith("BitBucket is unavailable: ")
    })

    test("one provider listed and one signed out: nothing on the listed one, the other's line", () => {
        const queue = reviewQueue(ON, bitbucketAt("unauthenticated"), github())
        expect(says(queue)).toEqual([
            "Nothing waiting on you on GitHub",
            PROVIDER_MESSAGES.bitbucket.unauthenticated,
        ])
        expect(queue?.lines[0]?.opensSettings).toBe(true)
    })

    test("rows from one provider and the other unavailable: groups, then the other's line", () => {
        const queue = reviewQueue(ON, bitbucketAt("unavailable"), github([], [summary(1)]))
        expect(shape(queue)).toEqual(["reviewRequested: github#1"])
        expect(says(queue)).toEqual([PROVIDER_MESSAGES.bitbucket.unavailable])
    })

    test("no provider listed: the provider lines alone", () => {
        const queue = reviewQueue(ON, bitbucketAt("unavailable"), githubAt("unauthenticated"))
        expect(queue?.groups).toEqual([])
        expect(says(queue)).toEqual([
            PROVIDER_MESSAGES.github.unauthenticated,
            PROVIDER_MESSAGES.bitbucket.unavailable,
        ])
    })

    test("a stale or partial list is not 'nothing waiting', and says why in the tree's words", () => {
        const stale = github([], [], { stale: true })
        expect(says(reviewQueue(GITHUB_ONLY, null, stale))).toEqual([
            "Nothing waiting on you on GitHub",
            ...treeNotices(null, stale).map((notice) => notice.text),
        ])
        const withheld = reviewQueue(GITHUB_ONLY, null, github([], [], { withheld: 1 }))
        expect(says(withheld)).toEqual(["Nothing waiting on you on GitHub", "1 result withheld by GitHub"])
        expect(withheld?.lines[0]?.title).toBe(WITHHELD_HINT)
        const both = reviewQueue(ON, bitbucket([], [], { skippedWorkspaces: ["a", "b"] }), github())
        expect(says(both)).toEqual([
            "Nothing waiting on you on GitHub or BitBucket",
            "2 BitBucket workspaces skipped",
        ])
    })

    test("rows with a stale list keep its line beneath the groups", () => {
        const queue = reviewQueue(GITHUB_ONLY, null, github([], [summary(1)], { stale: true }))
        expect(shape(queue)).toEqual(["reviewRequested: github#1"])
        expect(queue?.empty).toBeNull()
        expect(queue?.lines.map((line) => line.kind)).toEqual(["stale"])
    })

    test("the quiet notes' words", () => {
        expect(NOTHING_WAITING).toBe("Nothing waiting on you")
        expect(nothingWaitingOn(["github"])).toBe("Nothing waiting on you on GitHub")
        expect(checkingText("bitbucket")).toBe("Checking BitBucket…")
    })
})

describe("queueRowKey", () => {
    test("names the provider, repository and number, so equal numbers elsewhere stay apart", () => {
        const queue = reviewQueue(
            ON,
            bitbucket([], [summary(1)]),
            github([], [summary(1), summary(1, { repoFullName: "acme/web" })]),
        )
        const keys = queue!.groups[0]!.pullRequests.map(queueRowKey)
        expect(keys).toEqual(["github:acme/api#1", "github:acme/web#1", "bitbucket:acme/api#1"])
        expect(new Set(keys).size).toBe(3)
    })
})
