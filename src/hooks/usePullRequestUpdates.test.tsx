import { expect, test } from "bun:test"
import { act, useEffect } from "react"
import type { PullRequestSnapshot } from "../pullRequestSnapshot"
import { pullRequestTreeModel } from "../pullRequestTree"
import { updateKey, updateReason, updateSignals } from "../pullRequestUpdates"
import { installFakeDom } from "../testing/fakeDom"
import { installFakeTransport } from "../testing/fakeTransport"
import type { PullRequestSummary } from "../types"
import { usePullRequestUpdates, useSeenPullRequest } from "./usePullRequestUpdates"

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

test("a hidden reader leaves news pending across remounts until visible", async () => {
    const dom = installFakeDom()
    const transport = installFakeTransport(() => null)
    const { createRoot } = await import("react-dom/client")
    const container = document.createElement("div")
    const root = createRoot(container)
    let stored = "damaged"
    let writes = 0
    Object.assign(window, { localStorage: {
        getItem: () => stored,
        setItem: (_: string, value: string) => { stored = value; writes++ },
    } })
    function Probe({ current, open }: { current: PullRequestSummary; open: boolean }) {
        const github: PullRequestSnapshot = {
            provider: "github",
            snapshot: {
                status: "ok", stale: false, fetchedAtUnix: 123,
                authored: [], reviewRequested: [current], withheld: 0,
            },
        }
        const seen = usePullRequestUpdates(null, github)
        useSeenPullRequest({ provider: "github", owner: "acme", repo: "API", number: 7 }, open ? current : null)
        const model = pullRequestTreeModel([], null, github, {
            worktrees: [], pullRequests: [], repositories: [{ url: current.url, repoIds: [] }],
        }, seen)
        return <span>{model.other[0]!.groups[0]!.pullRequests[0]!.update}</span>
    }
    const show = (current: PullRequestSummary, open = false) =>
        act(async () => root.render(<Probe current={current} open={open} />))
    try {
        await show(row)
        expect(container.textContent).toBe("")
        await show({ ...row, updatedAtUnix: 123 })
        const failed = { ...row, checks: "failing" } as const
        await show(failed)
        expect(container.textContent).toBe("Build updated")
        await act(async () => root.render(null))
        dom.document.visibilityState = "hidden"
        await show(failed, true)
        expect(container.textContent).toBe("Build updated")
        expect(writes).toBe(1)
        dom.document.visibilityState = "visible"
        await act(async () => dom.document.dispatch("visibilitychange", {}))
        expect(container.textContent).toBe("")
        await show(row, true)
        expect(container.textContent).toBe("")
        await show({ ...failed, repoFullName: "other/api" })
        expect(container.textContent).toBe("")
        await show({ ...row, unresolvedThreads: 1 })
        expect(container.textContent).toBe("Feedback updated")
        expect(transport.calls).toEqual([])
    } finally {
        await act(async () => root.unmount())
        transport.uninstall()
        dom.uninstall()
    }
})

test("an older baseline adopts the head and counts quietly, then a push is news", async () => {
    const dom = installFakeDom()
    const transport = installFakeTransport(() => null)
    const { createRoot } = await import("react-dom/client")
    const container = document.createElement("div")
    const root = createRoot(container)
    const key = updateKey("github", row)!
    // As stored before commits and comments were compared.
    let stored = JSON.stringify([[key, "pending:0,0,0,0,0"]])
    Object.assign(window, { localStorage: {
        getItem: () => stored,
        setItem: (_: string, value: string) => { stored = value },
    } })
    function Probe({ current }: { current: PullRequestSummary }) {
        const github: PullRequestSnapshot = {
            provider: "github",
            snapshot: {
                status: "ok", stale: false, fetchedAtUnix: 123,
                authored: [current], reviewRequested: [], withheld: 0,
            },
        }
        const seen = usePullRequestUpdates(null, github)
        const model = pullRequestTreeModel([], null, github, {
            worktrees: [], pullRequests: [], repositories: [{ url: current.url, repoIds: [] }],
        }, seen)
        return <span>{model.other[0]!.groups[0]!.pullRequests[0]!.update}</span>
    }
    const show = (current: PullRequestSummary) => act(async () => root.render(<Probe current={current} />))
    try {
        await show(row)
        expect(container.textContent).toBe("")
        expect(JSON.parse(stored)).toEqual([[key, "pending:0,0,0,0,0:aaa111:3:4"]])
        await show({ ...row, headCommit: "bbb222", commits: 5, comments: 7, checks: "failing" })
        expect(container.textContent).toBe("2 new commits · 3 new comments · Build updated")
        // A poll never replaces what the reader last saw.
        expect(JSON.parse(stored)).toEqual([[key, "pending:0,0,0,0,0:aaa111:3:4"]])
        expect(transport.calls).toEqual([])
    } finally {
        await act(async () => root.unmount())
        transport.uninstall()
        dom.uninstall()
    }
})

test("what the open view read first is never reported again by the next poll", async () => {
    const dom = installFakeDom()
    const transport = installFakeTransport(() => null)
    const { createRoot } = await import("react-dom/client")
    const container = document.createElement("div")
    const root = createRoot(container)
    let stored: string | null = null
    Object.assign(window, { localStorage: {
        getItem: () => stored,
        setItem: (_: string, value: string) => { stored = value },
    } })
    const held = { acted: () => {} }
    const acted = () => held.acted()
    function Probe({ current, open, viewedHead }: {
        current: PullRequestSummary
        open: boolean
        viewedHead: string | null
    }) {
        const github: PullRequestSnapshot = {
            provider: "github",
            snapshot: {
                status: "ok", stale: false, fetchedAtUnix: 123,
                authored: [current], reviewRequested: [], withheld: 0,
            },
        }
        const seen = usePullRequestUpdates(null, github)
        const actedHere = useSeenPullRequest(
            { provider: "github", owner: "acme", repo: "API", number: 7 }, open ? current : null, viewedHead)
        useEffect(() => { held.acted = actedHere }, [actedHere])
        const model = pullRequestTreeModel([], null, github, {
            worktrees: [], pullRequests: [], repositories: [{ url: current.url, repoIds: [] }],
        }, seen)
        return <span>{model.other[0]!.groups[0]!.pullRequests[0]!.update}</span>
    }
    const show = (current: PullRequestSummary, open: boolean, viewedHead: string | null = null) =>
        act(async () => root.render(<Probe current={current} open={open} viewedHead={viewedHead} />))
    try {
        // A push between polls: the view's detail shows bbb222 while the row
        // still lists aaa111. Closed before the next poll, nothing badges.
        await show(row, true, "bbb222")
        await show(row, false)
        await show({ ...row, headCommit: "bbb222", commits: 4 }, false)
        expect(container.textContent).toBe("")
        const pushed = { ...row, headCommit: "bbb222", commits: 4 }

        // The reader's own reply and resolution, then the view closes: the
        // next poll's extra comment and feedback are theirs.
        await show(pushed, true, "bbb222")
        await act(async () => acted())
        await show(pushed, false)
        const replied = { ...pushed, comments: 5, unresolvedThreads: 1 }
        await show(replied, false)
        expect(container.textContent).toBe("")

        // Someone else's later comment is news again.
        await show({ ...replied, comments: 6 }, false)
        expect(container.textContent).toBe("1 new comment")

        // An action leaves a visible view's later acknowledgement of the same
        // row unknown too, until a poll states its result.
        await show({ ...replied, comments: 6 }, true, "bbb222")
        expect(container.textContent).toBe("")
        await act(async () => acted())
        await act(async () => dom.document.dispatch("visibilitychange", {}))
        await show({ ...replied, comments: 6 }, false)
        await show({ ...replied, comments: 7, unresolvedThreads: 0 }, false)
        expect(container.textContent).toBe("")
        expect(transport.calls).toEqual([])
    } finally {
        await act(async () => root.unmount())
        transport.uninstall()
        dom.uninstall()
    }
})
