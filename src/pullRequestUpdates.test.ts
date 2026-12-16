import { expect, test } from "bun:test"
import {
    acknowledgedBaseline, adoptBaseline, readBaselines, sameCommit, updateReason, updateSignals,
} from "./pullRequestUpdates"
import type { PullRequestSummary } from "./types"

const row: PullRequestSummary = {
    id: 7, title: "Queue writes", url: "https://github.com/Acme/api/pull/7",
    repoFullName: "Acme/api", sourceRepoFullName: "Acme/api",
    sourceBranch: "queue", destinationBranch: "main", draft: false, conflicting: false,
    updatedAtUnix: 100, checks: "pending", author: null, review: null,
    openTasks: 0, unresolvedThreads: 0,
    headCommit: "4b825dc642cb6eb9a060e54bf8d69288fbee4904", commits: 3, comments: 4,
}
const PUSHED = "8d2ae6c0f2b9b8d1f2fb5c0f3e4a5b6c7d8e9f00"
const baseline = updateSignals(row)

test("the signals carry the head and both counts, absent ones empty", () => {
    expect(baseline).toBe("pending:0,0,0,0,0:4b825dc642cb6eb9a060e54bf8d69288fbee4904:3:4")
    expect(updateSignals({ ...row, checks: null, headCommit: null, commits: null, comments: null }))
        .toBe("none:0,0,0,0,0:::")
    expect(updateSignals({ ...row, commits: 0, comments: 0 })).toMatch(/:0:0$/)
    // A head that is not a commit id, or a count that is not one, is absent.
    for (const odd of [
        { headCommit: "abc:123" }, { headCommit: "" }, { headCommit: "not-hex" },
    ]) {
        expect(updateSignals({ ...row, ...odd })).toBe("pending:0,0,0,0,0::3:4")
    }
    for (const commits of [-1, 1.5, Number.NaN, Number.MAX_SAFE_INTEGER + 2]) {
        expect(updateSignals({ ...row, commits })).toBe(
            "pending:0,0,0,0,0:4b825dc642cb6eb9a060e54bf8d69288fbee4904::4")
    }
})

test("a push and replies are named, counted, in order", () => {
    // `spec-browser`: *A push is news*.
    expect(updateReason(baseline, { ...row, headCommit: PUSHED, commits: 5, comments: 7 }))
        .toBe("2 new commits · 3 new comments")
    expect(updateReason(baseline, { ...row, headCommit: PUSHED, commits: 4 })).toBe("1 new commit")
    expect(updateReason(baseline, { ...row, comments: 5 })).toBe("1 new comment")
    expect(updateReason(baseline, {
        ...row, headCommit: PUSHED, commits: 4, comments: 5, checks: "failing", unresolvedThreads: 1,
    })).toBe("1 new commit · 1 new comment · Build updated · Feedback updated")
    expect(updateReason(baseline, { ...row, checks: "passing" })).toBe("Build updated")
    expect(updateReason(baseline, { ...row, unresolvedThreads: 1 })).toBe("Feedback updated")
    expect(updateReason(baseline, { ...row, checks: "passing", openTasks: 2 }))
        .toBe("Build updated · Feedback updated")
})

test("any other head is New commits, counted only when the count rose", () => {
    // BitBucket rows carry no commit count.
    const bitbucket = { ...row, commits: null }
    expect(updateReason(updateSignals(bitbucket), { ...bitbucket, headCommit: PUSHED })).toBe("New commits")
    expect(updateReason(baseline, { ...row, headCommit: PUSHED, commits: null })).toBe("New commits")
    // A force-push of as many commits.
    expect(updateReason(baseline, { ...row, headCommit: PUSHED })).toBe("New commits")
    // A force-push to fewer commits.
    expect(updateReason(baseline, { ...row, headCommit: PUSHED, commits: 1 })).toBe("New commits")
    // A count that moves while the head stays is no push.
    expect(updateReason(baseline, { ...row, commits: 9 })).toBeNull()
})

test("a comment count that fell is feedback, never counted", () => {
    expect(updateReason(baseline, { ...row, comments: 2 })).toBe("Feedback updated")
    expect(updateReason(baseline, { ...row, comments: 2, unresolvedThreads: 1 })).toBe("Feedback updated")
    expect(updateReason(baseline, { ...row, comments: 2, headCommit: PUSHED, commits: 4 }))
        .toBe("1 new commit · Feedback updated")
})

test("nothing that the tree does not report is news", () => {
    expect(updateReason(undefined, row)).toBeNull()
    expect(updateReason("", row)).toBeNull()
    expect(updateReason("damaged", row)).toBeNull()
    expect(updateReason(baseline, { ...row, title: "Edited", updatedAtUnix: 900 })).toBeNull()
    // A signal the row stops carrying, or never carried, is not compared.
    expect(updateReason(baseline, { ...row, headCommit: null, commits: null, comments: null })).toBeNull()
    expect(updateReason(updateSignals({ ...row, headCommit: null, comments: null }), row)).toBeNull()
})

test("an older baseline is read, compares build and feedback, and adopts the rest quietly", () => {
    // `spec-browser`: *An older baseline stays quiet*.
    const old = "pending:0,0,0,0,0"
    expect(readBaselines(JSON.stringify([["k", old]])).get("k")).toBe(old)
    const pushed = { ...row, headCommit: PUSHED, commits: 9, comments: 20 }
    expect(updateReason(old, pushed)).toBeNull()
    expect(updateReason(old, { ...pushed, checks: "failing" })).toBe("Build updated")
    const adopted = adoptBaseline(old, pushed)
    expect(adopted).toBe(`pending:0,0,0,0,0:${PUSHED}:9:20`)
    expect(updateReason(adopted!, pushed)).toBeNull()
    expect(updateReason(adopted!, { ...pushed, comments: 21 })).toBe("1 new comment")
})

test("adoption fills only what the baseline lacks", () => {
    // Nothing to adopt: a full baseline, or a row that carries nothing more.
    expect(adoptBaseline(baseline, { ...row, headCommit: PUSHED, commits: 9, comments: 9 })).toBeNull()
    expect(adoptBaseline("pending:0,0,0,0,0", { ...row, headCommit: null, commits: null, comments: null }))
        .toBeNull()
    expect(adoptBaseline("damaged", row)).toBeNull()
    // Each missing piece alone, the others kept.
    const lacking = updateSignals({ ...row, headCommit: null, commits: null, comments: null })
    expect(adoptBaseline(lacking, { ...row, headCommit: null, comments: null }))
        .toBe("pending:0,0,0,0,0::3:")
    expect(adoptBaseline(lacking, { ...row, commits: null, comments: null }))
        .toBe("pending:0,0,0,0,0:4b825dc642cb6eb9a060e54bf8d69288fbee4904::")
    expect(adoptBaseline(lacking, { ...row, headCommit: null, commits: null }))
        .toBe("pending:0,0,0,0,0:::4")
    // Build and feedback are never adopted: they stay news.
    expect(adoptBaseline("failing:1,0,0,0,0", row)).toBe(
        "failing:1,0,0,0,0:4b825dc642cb6eb9a060e54bf8d69288fbee4904:3:4")
})

test("a view acknowledges what it read more recently than the row as unknown", () => {
    // The detail shows a push the row has not caught up with.
    const stale = acknowledgedBaseline(baseline, row, { viewedHead: PUSHED })
    expect(stale).toBe("pending:0,0,0,0,0:::4")
    const pushed = { ...row, headCommit: PUSHED, commits: 5 }
    expect(updateReason(stale, pushed)).toBeNull()
    expect(adoptBaseline(stale, pushed)).toBe(`pending:0,0,0,0,0:${PUSHED}:5:4`)
    // The same head, abbreviated as BitBucket lists it, or in either case.
    for (const viewedHead of [row.headCommit!, row.headCommit!.slice(0, 12), row.headCommit!.toUpperCase()]) {
        expect(acknowledgedBaseline(baseline, row, { viewedHead })).toBe(baseline)
    }
    expect(acknowledgedBaseline(baseline, { ...row, headCommit: "4b825dc642cb" }, { viewedHead: row.headCommit }))
        .toBe("pending:0,0,0,0,0:4b825dc642cb:3:4")
    // No detail yet says nothing about the head.
    expect(acknowledgedBaseline(baseline, row, { viewedHead: null })).toBe(baseline)
    expect(acknowledgedBaseline(baseline, row)).toBe(baseline)
    // The reader's own reply or resolution: comments and feedback unknown.
    const acted = acknowledgedBaseline(baseline, row, { acted: true })
    expect(acted).toBe("pending::4b825dc642cb6eb9a060e54bf8d69288fbee4904:3:")
    const replied = { ...row, comments: 6, unresolvedThreads: 1 }
    expect(updateReason(acted, replied)).toBeNull()
    expect(updateReason(acted, { ...replied, checks: "failing" })).toBe("Build updated")
    const adopted = adoptBaseline(acted, replied)!
    expect(adopted).toBe("pending:0,0,0,1,0:4b825dc642cb6eb9a060e54bf8d69288fbee4904:3:6")
    // A real later comment is news again.
    expect(updateReason(adopted, { ...replied, comments: 7 })).toBe("1 new comment")
})

test("acknowledging never trades a known stored signal for the row's absence", () => {
    const bare = { ...row, headCommit: null, commits: null, comments: null }
    expect(acknowledgedBaseline(baseline, bare)).toBe(baseline)
    expect(acknowledgedBaseline(undefined, bare)).toBe("pending:0,0,0,0,0:::")
    expect(acknowledgedBaseline("damaged", row)).toBe(baseline)
    // The row's own values win over what was stored.
    expect(acknowledgedBaseline(baseline, { ...row, headCommit: PUSHED, commits: 5, comments: 8, checks: "passing" }))
        .toBe(`passing:0,0,0,0,0:${PUSHED}:5:8`)
})

test("commit ids match by prefix, either way round, never when empty", () => {
    expect(sameCommit("4b825dc642cb6eb9", "4b825dc642cb")).toBe(true)
    expect(sameCommit("4B825DC642CB", "4b825dc642cb6eb9")).toBe(true)
    expect(sameCommit("4b825dc642cb", "4b825dc642cc")).toBe(false)
    expect(sameCommit("", "4b825dc642cb")).toBe(false)
    expect(sameCommit("4b825dc642cb", "")).toBe(false)
})

test("stored baselines are read in either shape and anything else is dropped", () => {
    const entries = [
        ["old", "passing:1,2,3,4,5"],
        ["new", "failing:0,0,0,0,0:abc123:2:3"],
        ["empty", "none:0,0,0,0,0:::"],
        ["unknown", "none::abc123:2:"],
        ["upper", "none:0,0,0,0,0:ABC123::"],
        ["state", "PASSING:0,0,0,0,0"],
        ["short", "passing:0,0,0,0"],
        ["partial", "passing:0,0,0,0,0:abc"],
        ["colon", "passing:0,0,0,0,0:ab:c:1:2"],
        ["count", "passing:0,0,0,0,0:abc:x:1"],
        [1, "passing:0,0,0,0,0"],
        ["number", 3],
        "loose",
    ]
    expect([...readBaselines(JSON.stringify(entries)).keys()]).toEqual(["old", "new", "empty", "unknown", "upper"])
    expect(readBaselines(null).size).toBe(0)
    expect(readBaselines("{").size).toBe(0)
    expect(readBaselines("{}").size).toBe(0)
})
