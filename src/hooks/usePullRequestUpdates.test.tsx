import { expect, test } from "bun:test"
import { act, useEffect, useMemo, type ReactNode } from "react"
import type { PullRequestSnapshot } from "../pullRequestSnapshot"
import { pullRequestTreeModel } from "../pullRequestTree"
import { applySeenChange, updateKey, updateReason, updateSignals } from "../pullRequestUpdates"
import { installFakeDom } from "../testing/fakeDom"
import { FakeEventSource, FakeFailure, installFakeTransport, settle } from "../testing/fakeTransport"
import { EVENT_PULL_REQUEST_SEEN_CHANGED } from "../types"
import type { PullRequestSeenChange, PullRequestSeenUpdate, PullRequestSummary, SeenPair } from "../types"
import {
    __resetPullRequestSeenForTests, usePullRequestUpdates, useSeenPullRequest,
} from "./usePullRequestUpdates"

const row: PullRequestSummary = {
    id: 7, title: "Queue writes", url: "https://github.com/Acme/api/pull/7",
    repoFullName: "Acme/api", sourceRepoFullName: "Acme/api",
    sourceBranch: "queue", destinationBranch: "main", draft: false, conflicting: false,
    updatedAtUnix: 100, checks: "pending", author: null, review: null,
    openTasks: 0, unresolvedThreads: 0, headCommit: "aaa111", commits: 3, comments: 4,
}

test("only build and feedback differences count, including disappearing signals", () => {
    const baseline = updateSignals(row)
    const review = { approvals: 0, changesRequested: 0, pending: 0 }
    expect(updateReason(undefined, row)).toBeNull()
    expect(updateReason(baseline, { ...row, title: "Edited", updatedAtUnix: 200, review })).toBeNull()
    for (const change of [
        { review: { ...review, approvals: 1 } },
        { review: { ...review, changesRequested: 1 } },
        { review: { ...review, pending: 1 } },
        { openTasks: 1 }, { unresolvedThreads: 1 },
    ]) {
        expect(updateReason(baseline, { ...row, ...change })).toBe("Feedback updated")
        expect(updateReason(updateSignals({ ...row, ...change }), row)).toBe("Feedback updated")
        expect(updateReason(baseline, { ...row, ...change, checks: "passing" }))
            .toBe("Build updated · Feedback updated")
    }
    expect(updateKey("github", { ...row, url: "" })).toBeNull()
})

const KEY = updateKey("github", row)!
const REFERENCE = { provider: "github", owner: "acme", repo: "API", number: 7 } as const
const failed = { ...row, checks: "failing" } as const

/// The service's side of the baselines (`pull_request_seen.rs`): the list,
/// the two commands, and the notice of what a write changed.
function seenService(initial: SeenPair[] = []) {
    const service = {
        pairs: initial,
        /// Every update asked for, in order.
        writes: [] as PullRequestSeenUpdate[],
        reads: 0,
        /// While false a write is stored and its notice goes missing.
        announces: true,
        /// While true a write is refused.
        failing: false,
        /// How many of the next writes are refused, the ones after them
        /// stored.
        refusing: 0,
        /// While set, a read answers only once it settles, with what it
        /// settles to.
        gate: null as Promise<SeenPair[]> | null,
        handler(command: string, args: Record<string, unknown>): unknown {
            if (command === "get_pull_request_seen") {
                service.reads += 1
                return service.gate ?? service.pairs
            }
            if (command !== "update_pull_request_seen") { return null }
            if (service.failing) { throw new FakeFailure(500, { error: "the disk is full" }) }
            if (service.refusing > 0) {
                service.refusing -= 1
                throw new FakeFailure(500, { error: "the disk is full" })
            }
            const update = args.update as PullRequestSeenUpdate
            service.writes.push(update)
            service.store(update)
            return null
        },
        /// Applies an update as the service does, and announces what changed:
        /// the removals, the seeds of keys it holds nothing for, the
        /// adoptions over the baseline they were made from, then the sets.
        store({ seed = [], adopt = [], set = [], remove = [] }: Partial<PullRequestSeenUpdate>) {
            const before = new Map(service.pairs)
            const next = new Map([...before].filter(([key]) => !remove.includes(key)))
            for (const [key, baseline] of seed) {
                if (!next.has(key)) { next.set(key, baseline) }
            }
            for (const [key, from, to] of adopt) {
                if (next.get(key) !== from) { continue }
                next.delete(key)
                next.set(key, to)
            }
            const after = applySeenChange(next, { set, remove: [] })
            service.pairs = [...after]
            const done: PullRequestSeenChange = {
                set: [...after].filter(([key, value]) => before.get(key) !== value),
                remove: [...before.keys()].filter((key) => !after.has(key)),
            }
            if (service.announces && done.set.length + done.remove.length > 0) {
                setTimeout(() => FakeEventSource.current?.emit(EVENT_PULL_REQUEST_SEEN_CHANGED, done), 0)
            }
        },
    }
    return service
}

/// What local storage holds, and whether the entry was removed.
function legacyStorage(pairs: SeenPair[] | null) {
    const storage = {
        value: pairs && JSON.stringify(pairs),
        getItem: () => storage.value,
        removeItem: () => { storage.value = null },
    }
    return storage
}

/// A page that has just loaded, against `service`.
async function page(service: ReturnType<typeof seenService>, storage?: ReturnType<typeof legacyStorage>) {
    const dom = installFakeDom()
    const transport = installFakeTransport((command, args) => service.handler(command, args))
    __resetPullRequestSeenForTests()
    if (storage) { Object.assign(window, { localStorage: storage }) }
    const { createRoot } = await import("react-dom/client")
    const container = document.createElement("div")
    const root = createRoot(container)
    return {
        dom,
        container,
        /// Renders, and lets the reads, the writes and their notices land.
        show: async (node: ReactNode) => {
            await act(async () => root.render(node))
            await settle()
        },
        close: async () => {
            await act(async () => root.unmount())
            transport.uninstall()
            dom.uninstall()
            __resetPullRequestSeenForTests()
        },
    }
}

/// The tree's badge for the one listed pull request, with the view open or
/// not.
function Probe({ current, open = false, viewedHead = null, onActed }: {
    current: PullRequestSummary
    open?: boolean
    viewedHead?: string | null
    onActed?: (acted: () => void) => void
}) {
    // As the app holds it: a new snapshot only when the list is refreshed.
    const github: PullRequestSnapshot = useMemo(() => ({
        provider: "github",
        snapshot: {
            status: "ok", stale: false, fetchedAtUnix: 123,
            authored: [], reviewRequested: [current], withheld: 0,
        },
    }), [current])
    const seen = usePullRequestUpdates(null, github)
    const actedHere = useSeenPullRequest(REFERENCE, open ? current : null, viewedHead)
    useEffect(() => { onActed?.(actedHere) }, [actedHere, onActed])
    const model = pullRequestTreeModel([], null, github, {
        worktrees: [], pullRequests: [], repositories: [{ url: current.url, repoIds: [] }],
    }, seen)
    return <span>{model.other[0]!.groups[0]!.pullRequests[0]!.update}</span>
}

test("a hidden reader leaves news pending across remounts until visible", async () => {
    const service = seenService()
    const { dom, container, show, close } = await page(service)
    try {
        await show(<Probe current={row} />)
        expect(container.textContent).toBe("")
        expect(service.pairs).toEqual([[KEY, updateSignals(row)]])
        await show(<Probe current={{ ...row, updatedAtUnix: 123 }} />)
        await show(<Probe current={failed} />)
        expect(container.textContent).toBe("Build updated")
        await show(null)
        dom.document.visibilityState = "hidden"
        await show(<Probe current={failed} open />)
        expect(container.textContent).toBe("Build updated")
        // The first observation, and nothing since.
        expect(service.writes).toEqual([{ seed: [[KEY, updateSignals(row)]], adopt: [], set: [], remove: [] }])
        dom.document.visibilityState = "visible"
        await act(async () => dom.document.dispatch("visibilitychange", {}))
        await settle()
        expect(container.textContent).toBe("")
        expect(service.pairs).toEqual([[KEY, updateSignals(failed)]])
        await show(<Probe current={row} open />)
        expect(container.textContent).toBe("")
        await show(<Probe current={{ ...failed, repoFullName: "other/api" }} />)
        expect(container.textContent).toBe("")
        await show(<Probe current={{ ...row, unresolvedThreads: 1 }} />)
        expect(container.textContent).toBe("Feedback updated")
    } finally {
        await close()
    }
})

test("an older baseline adopts the head and counts quietly, then a push is news", async () => {
    // As stored before commits and comments were compared.
    const service = seenService([[KEY, "pending:0,0,0,0,0"]])
    const { container, show, close } = await page(service)
    try {
        await show(<Probe current={row} />)
        expect(container.textContent).toBe("")
        expect(service.pairs).toEqual([[KEY, "pending:0,0,0,0,0:aaa111:3:4"]])
        await show(<Probe current={{ ...row, headCommit: "bbb222", commits: 5, comments: 7, checks: "failing" }} />)
        expect(container.textContent).toBe("2 new commits · 3 new comments · Build updated")
        // A poll never replaces what the reader last saw.
        expect(service.pairs).toEqual([[KEY, "pending:0,0,0,0,0:aaa111:3:4"]])
        expect(service.writes).toHaveLength(1)
    } finally {
        await close()
    }
})

test("what the open view read first is never reported again by the next poll", async () => {
    const service = seenService()
    const { dom, container, show, close } = await page(service)
    const held = { acted: () => {} }
    const onActed = (acted: () => void) => { held.acted = acted }
    const acted = async () => {
        await act(async () => held.acted())
        await settle()
    }
    const view = (current: PullRequestSummary, open: boolean, viewedHead: string | null = null) =>
        show(<Probe current={current} open={open} viewedHead={viewedHead} onActed={onActed} />)
    try {
        // A push between polls: the view's detail shows bbb222 while the row
        // still lists aaa111. Closed before the next poll, nothing badges.
        await view(row, true, "bbb222")
        await view(row, false)
        await view({ ...row, headCommit: "bbb222", commits: 4 }, false)
        expect(container.textContent).toBe("")
        const pushed = { ...row, headCommit: "bbb222", commits: 4 }

        // The reader's own reply and resolution, then the view closes: the
        // next poll's extra comment and feedback are theirs.
        await view(pushed, true, "bbb222")
        await acted()
        await view(pushed, false)
        const replied = { ...pushed, comments: 5, unresolvedThreads: 1 }
        await view(replied, false)
        expect(container.textContent).toBe("")

        // Someone else's later comment is news again.
        await view({ ...replied, comments: 6 }, false)
        expect(container.textContent).toBe("1 new comment")

        // An action leaves a visible view's later acknowledgement of the same
        // row unknown too, until a poll states its result.
        await view({ ...replied, comments: 6 }, true, "bbb222")
        expect(container.textContent).toBe("")
        await acted()
        await act(async () => dom.document.dispatch("visibilitychange", {}))
        await settle()
        await view({ ...replied, comments: 6 }, false)
        await view({ ...replied, comments: 7, unresolvedThreads: 0 }, false)
        expect(container.textContent).toBe("")
    } finally {
        await close()
    }
})

test("nothing is badged and nothing is stored before the baselines arrive", async () => {
    const service = seenService([[KEY, updateSignals(row)]])
    let arrive: (pairs: SeenPair[]) => void = () => {}
    service.gate = new Promise((resolve) => { arrive = resolve })
    const { container, show, close } = await page(service)
    try {
        // With no list, every pull request would look like a first observation.
        await show(<Probe current={failed} open />)
        expect(container.textContent).toBe("")
        expect(service.writes).toEqual([])

        // Not open: the list arrives, and what changed since it was seen is news.
        await show(<Probe current={failed} />)
        service.gate = null
        await act(async () => arrive(service.pairs))
        await settle()
        expect(container.textContent).toBe("Build updated")
        expect(service.writes).toEqual([])
    } finally {
        await close()
    }
})

test("an open view acknowledges once the baselines have arrived", async () => {
    const service = seenService([[KEY, updateSignals(row)]])
    let arrive: (pairs: SeenPair[]) => void = () => {}
    service.gate = new Promise((resolve) => { arrive = resolve })
    const { container, show, close } = await page(service)
    try {
        await show(<Probe current={failed} open />)
        expect(service.writes).toEqual([])
        service.gate = null
        await act(async () => arrive(service.pairs))
        await settle()
        expect(service.writes).toEqual([{ seed: [], adopt: [], set: [[KEY, updateSignals(failed)]], remove: [] }])
        expect(container.textContent).toBe("")
    } finally {
        await close()
    }
})

test("a first observation never replaces what the view showing it acknowledged", async () => {
    // Both happen at once: the tree lists the pull request for the first time
    // while a view shows it, having read a later head than the row states.
    const service = seenService()
    const { container, show, close } = await page(service)
    try {
        await show(<Probe current={row} open viewedHead="bbb222" />)
        // The head is acknowledged as unknown, whichever write came first.
        expect(service.pairs).toEqual([[KEY, "pending:0,0,0,0,0:::4"]])
        // Another window's seed of the same pull request changes nothing.
        await act(async () => service.store({ seed: [[KEY, updateSignals(row)]] }))
        await settle()
        expect(service.pairs).toEqual([[KEY, "pending:0,0,0,0,0:::4"]])
        await show(<Probe current={{ ...row, headCommit: "bbb222", commits: 4 }} />)
        expect(container.textContent).toBe("")
    } finally {
        await close()
    }
})

test("a pull request read elsewhere loses its badge here, and one forgotten elsewhere is seeded again", async () => {
    const service = seenService([[KEY, updateSignals(row)]])
    const { container, show, close } = await page(service)
    try {
        await show(<Probe current={failed} />)
        expect(container.textContent).toBe("Build updated")

        // Another window acknowledges it: the service stores and announces.
        await act(async () => service.store({ set: [[KEY, updateSignals(failed)]] }))
        await settle()
        expect(container.textContent).toBe("")
        expect(service.writes).toEqual([])

        await act(async () => service.store({ remove: [KEY] }))
        await settle()
        expect(container.textContent).toBe("")
        expect(service.pairs).toEqual([])
        // Seeded by the next refresh of the list, as a first observation is.
        await show(<Probe current={{ ...failed }} />)
        expect(service.pairs).toEqual([[KEY, updateSignals(failed)]])
    } finally {
        await close()
    }
})

test("a change whose notice went missing is made up at the next refresh, not seeded over", async () => {
    const service = seenService([[KEY, updateSignals(row)]])
    const { container, show, close } = await page(service)
    try {
        await show(<Probe current={failed} />)
        expect(container.textContent).toBe("Build updated")

        service.announces = false
        service.store({ set: [[KEY, updateSignals(failed)]] })
        await settle()
        expect(container.textContent).toBe("Build updated")

        await show(<Probe current={{ ...failed }} />)
        expect(container.textContent).toBe("")
        expect(service.writes).toEqual([])
    } finally {
        await close()
    }
})

test("a read that a change overtook is repeated", async () => {
    const service = seenService([[KEY, updateSignals(row)]])
    const { container, show, close } = await page(service)
    try {
        await show(<Probe current={failed} />)
        expect(container.textContent).toBe("Build updated")
        const reads = service.reads

        // The next read is answered with the list as it was, after a change
        // was stored and announced.
        const before = service.pairs
        let answer: (pairs: SeenPair[]) => void = () => {}
        service.gate = new Promise((resolve) => { answer = resolve })
        await show(<Probe current={{ ...failed }} />)
        expect(service.reads).toBe(reads + 1)
        service.gate = null
        await act(async () => service.store({ set: [[KEY, updateSignals(failed)]] }))
        await settle()
        await act(async () => answer(before))
        await settle()

        expect(service.reads).toBe(reads + 2)
        expect(container.textContent).toBe("")
        expect(service.writes).toEqual([])
    } finally {
        await close()
    }
})

test("baselines from local storage go to the service once, as seeds", async () => {
    const other = "github/acme/api/8"
    const service = seenService([[other, "failing:0,0,0,0,0"]])
    const storage = legacyStorage([[KEY, updateSignals(row)], [other, "passing:0,0,0,0,0"], ["junk", "junk"]])
    const { container, show, close } = await page(service, storage)
    try {
        await show(<Probe current={failed} />)
        // The baseline local storage held says the build changed.
        expect(container.textContent).toBe("Build updated")
        expect(service.writes).toEqual([{
            seed: [[KEY, updateSignals(row)], [other, "passing:0,0,0,0,0"]], adopt: [], set: [], remove: [],
        }])
        // The service's own baseline stands for the key both held.
        expect(service.pairs).toEqual([[other, "failing:0,0,0,0,0"], [KEY, updateSignals(row)]])
        expect(storage.value).toBeNull()

        // Not again, whatever local storage comes to hold.
        storage.value = JSON.stringify([["github/acme/api/9", "none:0,0,0,0,0"]])
        await show(<Probe current={{ ...failed }} />)
        expect(service.writes).toHaveLength(1)
        expect(storage.value).not.toBeNull()
    } finally {
        await close()
    }
})

test("local storage that holds no baseline is removed without a write", async () => {
    const service = seenService([[KEY, updateSignals(row)]])
    const storage = legacyStorage([["junk", "junk"]])
    const { container, show, close } = await page(service, storage)
    try {
        await show(<Probe current={failed} />)
        expect(container.textContent).toBe("Build updated")
        expect(service.writes).toEqual([])
        // The tree's read, and none again for local storage.
        expect(service.reads).toBe(1)
        expect(storage.value).toBeNull()
    } finally {
        await close()
    }
})

test("local storage is kept until the service has stored it", async () => {
    const service = seenService()
    const storage = legacyStorage([[KEY, updateSignals(row)]])
    const { container, show, close } = await page(service, storage)
    try {
        service.failing = true
        await show(<Probe current={failed} />)
        expect(container.textContent).toBe("")
        expect(storage.value).not.toBeNull()
        expect(service.pairs).toEqual([])

        service.failing = false
        await show(<Probe current={{ ...failed }} />)
        expect(container.textContent).toBe("Build updated")
        expect(storage.value).toBeNull()
        expect(service.pairs).toEqual([[KEY, updateSignals(row)]])
    } finally {
        await close()
    }
})

test("a baseline local storage could not hand over is not seeded over meanwhile", async () => {
    const service = seenService()
    const storage = legacyStorage([[KEY, updateSignals(row)]])
    const { container, show, close } = await page(service, storage)
    try {
        // The hand-over is refused; the write after it would be stored.
        service.refusing = 1
        await show(<Probe current={failed} />)
        // No first observation stands where the owed baseline belongs.
        expect(service.refusing).toBe(0)
        expect(service.writes).toEqual([])
        expect(service.pairs).toEqual([])
        expect(container.textContent).toBe("")
        expect(storage.value).not.toBeNull()

        // Handed over by the next read, and what it says is still news.
        await show(<Probe current={{ ...failed }} />)
        expect(service.writes).toEqual([{ seed: [[KEY, updateSignals(row)]], adopt: [], set: [], remove: [] }])
        expect(service.pairs).toEqual([[KEY, updateSignals(row)]])
        expect(container.textContent).toBe("Build updated")
        expect(storage.value).toBeNull()
    } finally {
        await close()
    }
})

test("a write the service refuses changes nothing here, and the next look asks again", async () => {
    const service = seenService([[KEY, updateSignals(row)]])
    const { dom, container, show, close } = await page(service)
    try {
        service.failing = true
        await show(<Probe current={failed} open />)
        expect(container.textContent).toBe("Build updated")
        expect(service.pairs).toEqual([[KEY, updateSignals(row)]])

        service.failing = false
        await act(async () => dom.document.dispatch("visibilitychange", {}))
        await settle()
        expect(container.textContent).toBe("")
        expect(service.pairs).toEqual([[KEY, updateSignals(failed)]])
    } finally {
        await close()
    }
})

test("a detached view asks again for baselines it could not read", async () => {
    const service = seenService([[KEY, updateSignals(row)]])
    const { dom, show, close } = await page(service)
    function Detached({ current }: { current: PullRequestSummary }) {
        useSeenPullRequest(REFERENCE, current)
        return null
    }
    try {
        service.gate = Promise.reject(new FakeFailure(500, { error: "unreadable" }))
        await show(<Detached current={failed} />)
        expect(service.reads).toBe(1)
        expect(service.writes).toEqual([])

        // The reader's next look asks again, and then acknowledges.
        service.gate = null
        await act(async () => dom.document.dispatch("visibilitychange", {}))
        await settle()
        expect(service.reads).toBe(2)
        expect(service.writes).toEqual([{ seed: [], adopt: [], set: [[KEY, updateSignals(failed)]], remove: [] }])
    } finally {
        await close()
    }
})

test("a detached view reads the baselines itself and acknowledges the pull request it shows", async () => {
    const service = seenService([[KEY, updateSignals(row)]])
    const { show, close } = await page(service)
    function Detached({ current }: { current: PullRequestSummary }) {
        useSeenPullRequest(REFERENCE, current)
        return null
    }
    try {
        await show(<Detached current={failed} />)
        expect(service.reads).toBe(1)
        expect(service.writes).toEqual([{ seed: [], adopt: [], set: [[KEY, updateSignals(failed)]], remove: [] }])
        // Shown again as it is: nothing more to store.
        await show(<Detached current={{ ...failed }} />)
        expect(service.writes).toHaveLength(1)
    } finally {
        await close()
    }
})

test("an acknowledgement is made from what the service holds, not from a copy a lost notice left behind", async () => {
    const service = seenService([[KEY, updateSignals(row)]])
    const { container, show, close } = await page(service)
    try {
        await show(<Probe current={row} />)
        // Another client acknowledged a failed build, and its notice was
        // lost; then the build was run again, so the row is as held here.
        service.announces = false
        service.store({ set: [[KEY, updateSignals(failed)]] })
        service.announces = true

        await show(<Probe current={{ ...row }} open />)
        expect(service.pairs).toEqual([[KEY, updateSignals(row)]])
        expect(container.textContent).toBe("")
        await show(<Probe current={{ ...row }} open />)
        expect(container.textContent).toBe("")
    } finally {
        await close()
    }
})

test("an acknowledgement the service refused is made again at the next refresh, though nothing changed", async () => {
    const service = seenService([[KEY, updateSignals(row)]])
    const { container, show, close } = await page(service)
    try {
        service.failing = true
        await show(<Probe current={failed} open />)
        expect(container.textContent).toBe("Build updated")

        service.failing = false
        await show(<Probe current={{ ...failed }} open />)
        expect(service.pairs).toEqual([[KEY, updateSignals(failed)]])
        expect(container.textContent).toBe("")
    } finally {
        await close()
    }
})

test("the tree's fill-in never replaces what another window acknowledged meanwhile", async () => {
    const OLD = "pending:0,0,0,0,0"
    const service = seenService([[KEY, OLD]])
    const { container, show, close } = await page(service)
    try {
        // The tree reads the list; before its write lands, a view in another
        // window acknowledges the failed build, and that notice is not here
        // yet.
        let answer: (pairs: SeenPair[]) => void = () => {}
        service.gate = new Promise((resolve) => { answer = resolve })
        await show(<Probe current={failed} />)
        service.gate = null
        service.announces = false
        service.store({ set: [[KEY, updateSignals(failed)]] })
        service.announces = true
        await act(async () => answer([[KEY, OLD]]))
        await settle()

        // Made from the baseline the tree read, and not stored over another.
        expect(service.writes).toEqual([
            { seed: [], adopt: [[KEY, OLD, "pending:0,0,0,0,0:aaa111:3:4"]], set: [], remove: [] },
        ])
        expect(service.pairs).toEqual([[KEY, updateSignals(failed)]])
        await show(<Probe current={{ ...failed }} />)
        expect(container.textContent).toBe("")
    } finally {
        await close()
    }
})

test("a stored value that is no baseline is replaced by the tree, quietly, and compared from then on", async () => {
    const service = seenService([[KEY, "v2;passing"]])
    const { container, show, close } = await page(service)
    try {
        await show(<Probe current={row} />)
        expect(container.textContent).toBe("")
        expect(service.writes).toEqual([
            { seed: [], adopt: [[KEY, "v2;passing", updateSignals(row)]], set: [], remove: [] },
        ])
        expect(service.pairs).toEqual([[KEY, updateSignals(row)]])

        await show(<Probe current={failed} />)
        expect(container.textContent).toBe("Build updated")
        expect(service.writes).toHaveLength(1)
    } finally {
        await close()
    }
})

test("local storage that cannot be handed over leaves the service's list to badge by", async () => {
    const service = seenService([[KEY, updateSignals(row)]])
    const storage = legacyStorage([["github/acme/api/8", "passing:0,0,0,0,0"]])
    const { container, show, close } = await page(service, storage)
    try {
        service.failing = true
        await show(<Probe current={failed} />)
        expect(container.textContent).toBe("Build updated")
        expect(storage.value).not.toBeNull()

        // Handed over by the next read that can.
        service.failing = false
        await show(<Probe current={{ ...failed }} />)
        expect(storage.value).toBeNull()
        expect(service.pairs).toEqual([[KEY, updateSignals(row)], ["github/acme/api/8", "passing:0,0,0,0,0"]])
    } finally {
        await close()
    }
})

test("a page that is looked at again reads the list again", async () => {
    const service = seenService([[KEY, updateSignals(row)]])
    const { dom, container, show, close } = await page(service)
    try {
        await show(<Probe current={failed} />)
        expect(container.textContent).toBe("Build updated")
        const reads = service.reads

        // Read elsewhere while this page heard nothing.
        service.announces = false
        service.store({ set: [[KEY, updateSignals(failed)]] })
        dom.document.visibilityState = "hidden"
        await act(async () => dom.document.dispatch("visibilitychange", {}))
        await settle()
        expect(service.reads).toBe(reads)
        expect(container.textContent).toBe("Build updated")

        dom.document.visibilityState = "visible"
        await act(async () => dom.document.dispatch("visibilitychange", {}))
        await settle()
        expect(service.reads).toBe(reads + 1)
        expect(container.textContent).toBe("")
        expect(service.writes).toEqual([])
    } finally {
        await close()
    }
})
