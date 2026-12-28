import { expect, test } from "bun:test"
import {
    acknowledgedBaseline, adoptBaseline, applySeenChange, baselinesOf, MAX_BASELINES, readBaselines,
    sameBaselines, sameCommit, seedUpdate, unreadBaselines, updateKey, updateReason, updateSignals,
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

test("the service's list is read as local storage's was, and anything that is no list is none", () => {
    const pairs = [["a", "pending:0,0,0,0,0"], ["b", baseline], ["c", "junk"], ["d"], "loose", [1, baseline]]
    expect([...baselinesOf(pairs)]).toEqual([["a", "pending:0,0,0,0,0"], ["b", baseline]])
    expect(readBaselines(JSON.stringify(pairs))).toEqual(baselinesOf(pairs))
    for (const none of [null, undefined, "text", 7, {}, { a: baseline }]) {
        expect(baselinesOf(none).size).toBe(0)
    }
})

test("an announced change is applied as the service applied it", () => {
    const seen = new Map([["a", "none:"], ["b", "none:"], ["c", "none:"]])
    const next = applySeenChange(seen, { set: [["a", "passing:"], ["d", "failing:"]], remove: ["b", "z"] })
    // Removed first, then each set key at the end, in the order set.
    expect([...next]).toEqual([["c", "none:"], ["a", "passing:"], ["d", "failing:"]])
    expect([...seen.keys()]).toEqual(["a", "b", "c"])
    // A set that changes nothing still moves its key, as the service's does.
    expect([...applySeenChange(seen, { set: [["a", "none:"]], remove: [] }).keys()]).toEqual(["b", "c", "a"])
    // A removal and a set of one key leave it set.
    expect([...applySeenChange(seen, { set: [["b", "pending:"]], remove: ["b"] })])
        .toEqual([["a", "none:"], ["c", "none:"], ["b", "pending:"]])
    // What is no baseline is not held.
    expect(applySeenChange(seen, { set: [["e", "junk"]], remove: [] }).has("e")).toBe(false)
    expect(applySeenChange(seen, { set: [], remove: [] })).toEqual(seen)
})

const listed = (...rows: PullRequestSummary[]) => rows.map((row) => ({ provider: "github" as const, row }))
const never = () => false
const second = { ...row, id: 8, url: "https://github.com/Acme/api/pull/8" }
const KEY = updateKey("github", row)!
const SECOND = updateKey("github", second)!
const OLD = "pending:0,0,0,0,0"

test("a first observation is a seed with its signals, and a poll of what is held stores nothing", () => {
    expect(seedUpdate(new Map(), listed(row, second), never))
        .toEqual({ seed: [[KEY, baseline], [SECOND, updateSignals(second)]], adopt: [], set: [], remove: [] })
    const held = new Map([[KEY, baseline], [SECOND, updateSignals(second)]])
    expect(seedUpdate(held, listed(row, second), never)).toBeNull()
    // News is never seeded over: the baseline stays what the reader last saw.
    expect(seedUpdate(held, listed({ ...row, checks: "failing", comments: 9 }, second), never)).toBeNull()
    expect(seedUpdate(held, [], never)).toBeNull()
    // A row with no address has no key, and no baseline.
    expect(seedUpdate(new Map(), listed({ ...row, url: "" }), never)).toBeNull()
})

test("a pull request whose earlier baseline is still owed to the service is not seeded", () => {
    const owed = new Set([KEY])
    // Its row's signals would stand where the owed baseline belongs.
    expect(seedUpdate(new Map(), listed(row, second), never, new Map(), owed))
        .toEqual({ seed: [[SECOND, updateSignals(second)]], adopt: [], set: [], remove: [] })
    expect(seedUpdate(new Map(), listed(row), never, new Map(), owed)).toBeNull()
    // What the service does hold for it is filled in and replaced as ever.
    expect(seedUpdate(new Map([[KEY, OLD]]), listed(row), never, new Map(), owed))
        .toEqual({ seed: [], adopt: [[KEY, OLD, baseline]], set: [], remove: [] })
    expect(seedUpdate(new Map(), listed(row), never, new Map([[KEY, "junk"]]), owed))
        .toEqual({ seed: [], adopt: [[KEY, "junk", baseline]], set: [], remove: [] })
})

test("a baseline that lacks signals adopts them, from the baseline it holds, once for a pull request listed twice", () => {
    const old = new Map([[KEY, OLD]])
    expect(seedUpdate(old, listed(row, row), never))
        .toEqual({ seed: [], adopt: [[KEY, OLD, baseline]], set: [], remove: [] })
    // The second row fills in what the first lacked, still from what is held.
    const headless = { ...row, headCommit: null, commits: null }
    expect(seedUpdate(old, listed(headless, row), never))
        .toEqual({ seed: [], adopt: [[KEY, OLD, baseline]], set: [], remove: [] })
    // Listed twice and seen for the first time: one seed, the first row's.
    expect(seedUpdate(new Map(), listed(row, { ...row, comments: 9 }), never))
        .toEqual({ seed: [[KEY, baseline]], adopt: [], set: [], remove: [] })
    // One held and one not: an adoption and a seed.
    expect(seedUpdate(old, listed(row, second), never))
        .toEqual({ seed: [[SECOND, updateSignals(second)]], adopt: [[KEY, OLD, baseline]], set: [], remove: [] })
})

test("a stored value that is no baseline is replaced by the row's signals, over that value", () => {
    const unread = new Map([[KEY, "v2;passing"]])
    expect(seedUpdate(new Map(), listed(row, second, { ...row, comments: 9 }), never, unread)).toEqual({
        seed: [[SECOND, updateSignals(second)]],
        adopt: [[KEY, "v2;passing", baseline]],
        set: [],
        remove: [],
    })
    // Only for a pull request that is listed.
    expect(seedUpdate(new Map(), listed(second), never, unread))
        .toEqual({ seed: [[SECOND, updateSignals(second)]], adopt: [], set: [], remove: [] })
})

test("the pairs that are no baseline are told from those that are", () => {
    const pairs = [["a", OLD], ["b", "junk"], ["c", ""], ["d"], "loose", [1, "junk"], ["e", 7], ["f", "v2;passing"]]
    expect([...unreadBaselines(pairs)]).toEqual([["b", "junk"], ["c", ""], ["f", "v2;passing"]])
    expect([...baselinesOf(pairs).keys()]).toEqual(["a"])
    for (const none of [null, undefined, "text", 7, {}]) {
        expect(unreadBaselines(none).size).toBe(0)
    }
})

test("a row the open view knows to be behind adopts nothing, and is only asked about when held", () => {
    const old = new Map([[KEY, OLD]])
    const asked: [string, string][] = []
    const behind = (key: string, signals: string) => {
        asked.push([key, signals])
        return key === KEY
    }
    expect(seedUpdate(old, listed(row, second), behind))
        .toEqual({ seed: [[SECOND, updateSignals(second)]], adopt: [], set: [], remove: [] })
    expect(asked).toEqual([[KEY, baseline]])
    expect(seedUpdate(old, listed(row), behind)).toBeNull()
})

test("past the bound the oldest baselines no longer listed are dropped, and only when something is stored", () => {
    const keys = Array.from({ length: MAX_BASELINES }, (_, index) => `github/acme/old/${index + 1}`)
    const full = new Map<string, string>(keys.map((key) => [key, "none:0,0,0,0,0"]))
    // Exactly full: room for nothing more, so the oldest goes for each new one.
    expect(seedUpdate(full, listed(row), never))
        .toEqual({ seed: [[KEY, baseline]], adopt: [], set: [], remove: [keys[0]!] })
    expect(seedUpdate(full, listed(row, second), never)!.remove).toEqual([keys[0]!, keys[1]!])
    // One below the bound takes one more without dropping any.
    const room = new Map([...full].slice(1))
    expect(seedUpdate(room, listed(row), never)).toEqual({ seed: [[KEY, baseline]], adopt: [], set: [], remove: [] })
    // A baseline that only adopts signals adds no pair.
    const adopting = new Map([...room, [KEY, OLD]])
    expect(seedUpdate(adopting, listed(row), never))
        .toEqual({ seed: [], adopt: [[KEY, OLD, baseline]], set: [], remove: [] })
    // A still-listed pull request is never the one dropped.
    const oldest = { ...row, repoFullName: "acme/old", id: 1, url: "https://github.com/acme/old/pull/1" }
    expect(updateKey("github", oldest)).toBe(keys[0]!)
    expect(seedUpdate(full, listed(oldest, row), never)!.remove).toEqual([keys[1]!])
    // Over the bound already, with nothing to store: left alone.
    const over = new Map([...full, ["github/acme/old/x", "none:0,0,0,0,0"]])
    expect(seedUpdate(over, [], never)).toBeNull()
    expect(seedUpdate(over, listed(row), never)!.remove).toEqual([keys[0]!, keys[1]!])
})

test("two lists are the same only with the same baselines in the same order", () => {
    const list = new Map([["a", "none:"], ["b", "passing:"]])
    expect(sameBaselines(list, new Map(list))).toBe(true)
    expect(sameBaselines(new Map(), new Map())).toBe(true)
    expect(sameBaselines(list, new Map([["b", "passing:"], ["a", "none:"]]))).toBe(false)
    expect(sameBaselines(list, new Map([["a", "none:"], ["b", "failing:"]]))).toBe(false)
    expect(sameBaselines(list, new Map([["a", "none:"], ["c", "passing:"]]))).toBe(false)
    expect(sameBaselines(list, new Map([["a", "none:"]]))).toBe(false)
    expect(sameBaselines(new Map([["a", "none:"]]), list)).toBe(false)
})
