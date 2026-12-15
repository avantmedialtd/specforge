import { expect, test } from "bun:test"
import { act } from "react"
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
    openTasks: 0, unresolvedThreads: 0,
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
            .toBe("Build and feedback updated")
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
