import { afterAll, beforeAll, describe, expect, test } from "bun:test"
import { act } from "react"
import type { PullRequestOps } from "../components/PullRequestStateActions"
import { MAX_BODY_BYTES } from "../reviewActions"
import { installFakeDom, type FakeDocument } from "../testing/fakeDom"
import type { PullRequestAction, ReviewActionState, ReviewCapabilityName, ReviewThread } from "../types"
import {
    NEW_COMMENT_KEY,
    replyKey,
    sendable,
    useReviewComments,
    type ReviewComments,
} from "./useReviewComments"

// `pull-request-actions`: *Review Comments Post at Once*. The view's comment
// controls over a fake runner: what is offered, the one open editor, and the
// one action each comment or reply sends.

function state(withheld: ReviewCapabilityName[] = [], blocked = false): ReviewActionState {
    const names: ReviewCapabilityName[] = ["comment", "approve", "requestChanges", "inlineComment", "reply"]
    return {
        reference: { provider: "github", owner: "acme", repo: "api", number: 7 },
        capabilities: names.map((name) => ({
            name,
            available: !withheld.includes(name),
            reason: withheld.includes(name) ? "no" : null,
        })),
        blockedReason: blocked ? "staleCommits" : null,
    }
}

function thread(overrides: Partial<ReviewThread> = {}): ReviewThread {
    return {
        id: "T1", path: "src/a.ts", side: "new", line: 3, startSide: null, startLine: null,
        originalLine: null, originalStartLine: null, resolved: false, outdated: false,
        replyable: true, comments: [], ...overrides,
    }
}

let dom: { document: FakeDocument; uninstall: () => void }
let createRoot: typeof import("react-dom/client").createRoot
const g = globalThis as unknown as Record<string, unknown>
beforeAll(async () => {
    dom = installFakeDom()
    g.IS_REACT_ACT_ENVIRONMENT = true
    createRoot = (await import("react-dom/client")).createRoot
})
afterAll(() => {
    delete g.IS_REACT_ACT_ENVIRONMENT
    dom.uninstall()
})

async function mount(first: ReviewActionState | null, overrides: Partial<PullRequestOps> = {}) {
    const sent: { key: string; action: PullRequestAction }[] = []
    let answer = true
    const run: PullRequestOps["run"] = async (key, action) => {
        sent.push({ key, action })
        return answer
    }
    const seen: ReviewComments[] = []
    function Probe({ actionState, ops }: { actionState: ReviewActionState | null; ops: PullRequestOps }) {
        seen.push(useReviewComments(actionState, ops))
        return null
    }
    const ops = (extra: Partial<PullRequestOps>): PullRequestOps => ({
        reference: { provider: "github", owner: "acme", repo: "api", number: 7 },
        available: true, busy: null, failure: null, run, ...overrides, ...extra,
    })
    const root = createRoot(dom.document.createElement("div") as unknown as Element)
    await act(async () => root.render(<Probe actionState={first} ops={ops({})} />))
    return {
        sent,
        last: () => seen[seen.length - 1]!,
        refuse() { answer = false },
        async rerender(next: ReviewActionState | null, extra: Partial<PullRequestOps> = {}) {
            await act(async () => root.render(<Probe actionState={next} ops={ops(extra)} />))
        },
        async unmount() {
            await act(async () => root.unmount())
        },
    }
}

describe("sendable", () => {
    test("a body is sent only with words in it and within the bound", () => {
        expect(sendable("Why?")).toBe(true)
        expect(sendable(" \n")).toBe(false)
        expect(sendable("a".repeat(MAX_BODY_BYTES))).toBe(true)
        expect(sendable("a".repeat(MAX_BODY_BYTES + 1))).toBe(false)
    })
})

describe("useReviewComments", () => {
    test("offers what current state offers, and nothing unread or blocked", async () => {
        const mounted = await mount(state())
        try {
            expect([mounted.last().canInline, mounted.last().canReply]).toEqual([true, true])
            await mounted.rerender(state(["reply"]))
            expect([mounted.last().canInline, mounted.last().canReply]).toEqual([true, false])
            await mounted.rerender(state([], true))
            expect([mounted.last().canInline, mounted.last().canReply]).toEqual([false, false])
            await mounted.rerender(null)
            expect([mounted.last().canInline, mounted.last().canReply]).toEqual([false, false])
        } finally {
            await mounted.unmount()
        }
    })

    test("a comment on lines is one action, its range included, and empties the editor's text", async () => {
        const mounted = await mount(state())
        try {
            mounted.last().composingBody.current = "typed"
            let posted = false
            await act(async () => {
                posted = await mounted.last().addInline({ path: "src/a.ts", side: "new", line: 22, startLine: 20 }, "Why?")
            })
            expect(posted).toBe(true)
            expect(mounted.sent).toEqual([{
                key: NEW_COMMENT_KEY,
                action: { kind: "addInlineComment", path: "src/a.ts", side: "new", line: 22, startLine: 20, body: "Why?" },
            }])
            expect(mounted.last().composingBody.current).toBe("")
            await act(async () => {
                await mounted.last().addInline({ path: "src/a.ts", side: "old", line: 9, startLine: null }, "One line")
            })
            expect(mounted.sent[1]!.action).toEqual(
                { kind: "addInlineComment", path: "src/a.ts", side: "old", line: 9, body: "One line" },
            )
        } finally {
            await mounted.unmount()
        }
    })

    test("a refused comment keeps what was typed", async () => {
        const mounted = await mount(state())
        try {
            mounted.refuse()
            mounted.last().composingBody.current = "typed"
            let posted = true
            await act(async () => {
                posted = await mounted.last().addInline({ path: "src/a.ts", side: "new", line: 22 }, "typed")
            })
            expect(posted).toBe(false)
            expect(mounted.last().composingBody.current).toBe("typed")
        } finally {
            await mounted.unmount()
        }
    })

    test("a reply is one action on its thread", async () => {
        const mounted = await mount(state())
        try {
            await act(async () => { await mounted.last().addReply(thread(), "Agreed.") })
            expect(mounted.sent).toEqual([
                { key: replyKey("T1"), action: { kind: "replyToThread", threadId: "T1", body: "Agreed." } },
            ])
        } finally {
            await mounted.unmount()
        }
    })

    test("nothing is sent that is not offered, is empty, or is too long", async () => {
        const mounted = await mount(state(["inlineComment"]))
        try {
            const anchor = { path: "src/a.ts", side: "new" as const, line: 22 }
            const results: boolean[] = []
            await act(async () => {
                results.push(await mounted.last().addInline(anchor, "Why?"))
                results.push(await mounted.last().addReply(thread({ replyable: false }), "Agreed."))
                results.push(await mounted.last().addReply(thread(), "  "))
                results.push(await mounted.last().addReply(thread(), "a".repeat(MAX_BODY_BYTES + 1)))
            })
            await mounted.rerender(state(["reply"]))
            await act(async () => {
                results.push(await mounted.last().addReply(thread(), "Agreed."))
                results.push(await mounted.last().addInline(anchor, ""))
            })
            expect(results).toEqual([false, false, false, false, false, false])
            expect(mounted.sent).toEqual([])
        } finally {
            await mounted.unmount()
        }
    })

    test("one editor is open at a time; another line starts empty, the same line keeps its text", async () => {
        const mounted = await mount(state())
        try {
            const first = { path: "src/a.ts", side: "new" as const, line: 22 }
            await act(async () => mounted.last().beginComposing(first))
            expect(mounted.last().composing).toEqual(first)
            mounted.last().composingBody.current = "typed"
            // The same line again, and the same line over a range, keep it.
            await act(async () => mounted.last().beginComposing({ ...first }))
            expect(mounted.last().composing).toBe(first)
            await act(async () => mounted.last().beginComposing({ ...first, startLine: 20 }))
            expect(mounted.last().composing).toEqual({ ...first, startLine: 20 })
            expect(mounted.last().composingBody.current).toBe("typed")
            await act(async () => mounted.last().beginComposing({ path: "src/a.ts", side: "new", line: 30 }))
            expect(mounted.last().composing?.line).toBe(30)
            expect(mounted.last().composingBody.current).toBe("")
        } finally {
            await mounted.unmount()
        }
    })

    test("re-ranging moves the open comment within its file and keeps its text", async () => {
        const mounted = await mount(state())
        try {
            const ranged = { path: "src/a.ts", side: "new" as const, line: 24, startLine: 22 }
            // Nothing open: nothing to range.
            await act(async () => mounted.last().rangeComposing(ranged))
            expect(mounted.last().composing).toBeNull()
            await act(async () => mounted.last().beginComposing({ path: "src/a.ts", side: "new", line: 22 }))
            mounted.last().composingBody.current = "typed"
            await act(async () => mounted.last().rangeComposing({ ...ranged, path: "src/b.ts" }))
            expect(mounted.last().composing?.line).toBe(22)
            await act(async () => mounted.last().rangeComposing(ranged))
            expect(mounted.last().composing).toEqual(ranged)
            const held = mounted.last().composing
            await act(async () => mounted.last().rangeComposing({ ...ranged }))
            expect(mounted.last().composing).toBe(held)
            expect(mounted.last().composingBody.current).toBe("typed")
            await act(async () => mounted.last().cancelComposing())
            expect(mounted.last().composing).toBeNull()
            expect(mounted.last().composingBody.current).toBe("")
        } finally {
            await mounted.unmount()
        }
    })

    test("a state that stops offering comments closes the open editor's slot", async () => {
        const mounted = await mount(state())
        try {
            await act(async () => mounted.last().beginComposing({ path: "src/a.ts", side: "new", line: 22 }))
            await mounted.rerender(state([], true))
            expect(mounted.last().composing).toBeNull()
            await mounted.rerender(state())
            expect(mounted.last().composing?.line).toBe(22)
        } finally {
            await mounted.unmount()
        }
    })

    test("busy while any action is in flight, and a failure is told to its own control", async () => {
        const mounted = await mount(state())
        try {
            expect(mounted.last().busy).toBe(false)
            await mounted.rerender(state(), { busy: "merge", failure: { key: replyKey("T1"), text: "GitHub refused: no." } })
            expect(mounted.last().busy).toBe(true)
            expect(mounted.last().errorFor(replyKey("T1"))).toBe("GitHub refused: no.")
            expect(mounted.last().errorFor(NEW_COMMENT_KEY)).toBeNull()
        } finally {
            await mounted.unmount()
        }
    })
})
