import { afterAll, beforeAll, beforeEach, describe, expect, test } from "bun:test"
import { act } from "react"
import { renderToStaticMarkup } from "react-dom/server"
import { FakeElement, FakeNode, installFakeDom, type FakeDocument } from "../testing/fakeDom"
import {
    FakeEventSource,
    FakeFailure,
    installFakeTransport,
    settle,
} from "../testing/fakeTransport"
import type { PullRequestActions } from "../hooks/usePullRequestActions"
import { PullRequestActionsContext } from "../hooks/usePullRequestActions"
import { ReviewDraftEditorProvider } from "../hooks/useReviewDraftEditor"
import type { PullRequestAddress } from "../routing/address"
import type {
    PlacedInlineItem,
    PullRequestDetail,
    PullRequestReference,
    PullRequestSummary,
    ReviewActionState,
    ReviewCapability,
    ReviewDraft,
    ReviewProgress,
} from "../types"
import { PullRequestReviewComposer } from "./PullRequestReviewComposer"
import { PullRequestAtAddress, type PaneNavigation } from "./PullRequestView"

// `pull-request-actions`: *Draft Items and Decisions Are Explicit and Valid*.
// The composer's rendered states, and the commands it sends when a reviewer
// edits or submits. The native shell is faked at Tauri's `invoke` boundary and
// a browser tab at `fetch`, so the real API wrappers, the real composer and
// the real provider take part on either host.

const REFERENCE: PullRequestReference = {
    provider: "github",
    owner: "acme",
    repo: "api",
    number: 42,
}

const ADDRESS: PullRequestAddress = {
    kind: "pullRequest",
    provider: "github",
    owner: "acme",
    repo: "api",
    number: 42,
}

const CAPABILITIES: ReviewCapability[] = [
    { name: "comment", available: true, reason: null },
    { name: "approve", available: true, reason: null },
    { name: "requestChanges", available: true, reason: null },
    { name: "inlineComment", available: true, reason: null },
    { name: "reply", available: true, reason: null },
]

function draft(overrides: Partial<ReviewDraft> = {}): ReviewDraft {
    return {
        id: "draft-1",
        reference: REFERENCE,
        revision: 1,
        basis: { head: "head1", base: "base1" },
        decision: "comment",
        summary: "",
        items: [],
        ...overrides,
    }
}

function actionState(overrides: Partial<ReviewActionState> = {}): ReviewActionState {
    return {
        reference: REFERENCE,
        draft: draft(),
        capabilities: CAPABILITIES,
        blockedReason: null,
        operation: null,
        staleBasis: false,
        ...overrides,
    }
}

function row(overrides: Partial<PullRequestSummary> = {}): PullRequestSummary {
    return {
        id: 42,
        title: "Add rate limits",
        repoFullName: "acme/api",
        sourceRepoFullName: "acme/api",
        sourceBranch: "rate-limits",
        destinationBranch: "main",
        url: "https://github.com/acme/api/pull/42",
        draft: false,
        updatedAtUnix: 1_000,
        review: null,
        openTasks: 0,
        author: "ada",
        checks: null,
        conflicting: false,
        unresolvedThreads: 0,
        headCommit: null,
        commits: null,
        comments: null,
        ...overrides,
    }
}

function detail(overrides: Partial<PullRequestDetail> = {}): PullRequestDetail {
    return {
        reference: REFERENCE,
        row: row(),
        headBranch: "rate-limits",
        baseBranch: "main",
        headCommit: "head1",
        baseCommit: "base1",
        author: "ada",
        description: "Adds rate limits.",
        conversation: [],
        checks: [],
        threads: [],
        files: [],
        unlistedFiles: 0,
        readAtUnix: 1_000,
        noLongerListed: false,
        state: "open",
        reviewers: [],
        awaitedReviewers: [],
        awaitedTeams: 0,
        omittedComments: 0,
        omittedThreads: 0,
        providerViewed: [],
        ...overrides,
    }
}

function progress(): ReviewProgress {
    return {
        files: [],
        viewed: 0,
        changedSinceViewed: 0,
        skipped: 0,
        total: 0,
        lastMarkedHead: null,
        headCommit: "head1",
        baseCommit: "base1",
        groups: [],
    }
}

function actions(
    state: ReviewActionState | null,
    overrides: Partial<PullRequestActions> = {},
): PullRequestActions {
    return {
        state,
        error: null,
        reload: () => Promise.resolve(state),
        resolveConflict: () => Promise.resolve(state),
        ...overrides,
    }
}

function renderComposer(state: ReviewActionState | null, overrides: Partial<PullRequestActions> = {}): string {
    const next = actions(state, overrides)
    return renderToStaticMarkup(
        <PullRequestActionsContext.Provider value={next}>
            <ReviewDraftEditorProvider reference={REFERENCE} actions={next}>
                <PullRequestReviewComposer reference={REFERENCE} />
            </ReviewDraftEditorProvider>
        </PullRequestActionsContext.Provider>,
    )
}

describe("the review composer's states", () => {
    test("says it is reading before the first state answers", () => {
        const html = renderComposer(null)
        expect(html).toContain("Reading review state…")
        expect(html).not.toContain("Submit review")
        expect(html).not.toContain("<textarea")
    })

    test("reports a failed read with a way to try again", () => {
        const html = renderComposer(null, { error: "action store unavailable" })
        expect(html).toContain("Couldn&#x27;t read the review state — action store unavailable")
        expect(html).toContain("Try again")
    })

    test("shows a blocked draft read-only, with the service's reason", () => {
        const html = renderComposer(
            actionState({
                draft: draft({ summary: "Kept exactly", decision: "approve" }),
                blockedReason: "credentialChanged",
            }),
        )
        expect(html).toContain("The credential changed since this review was started.")
        expect(html).toContain("Kept exactly")
        expect(html).toContain("<textarea")
        expect(html).toContain("disabled")
        expect(html).toContain("Approve")
        expect(html).not.toContain('role="radio"')
        expect(html).toContain("Submit review")
    })

    test("a blocked state names its reason once, not once per capability", () => {
        const reason = "the pull request's detail has not been read under the current credential yet"
        const refused = (
            ["comment", "approve", "requestChanges", "inlineComment", "reply"] as const
        ).map((name) => ({ name, available: false, reason }))
        const html = renderComposer(
            actionState({ blockedReason: "detailRequired", capabilities: refused }),
        )
        expect(html).toContain("A current read of this pull request is required before reviewing.")
        expect(html).not.toContain(reason)
        expect(html).not.toContain("is unavailable:")
        expect(html).not.toContain("are unavailable:")
        expect(html).not.toContain("No decision is available")
    })

    test("lists an unavailable decision with its capability reason and offers only the rest", () => {
        const html = renderComposer(
            actionState({
                capabilities: [
                    { name: "comment", available: true, reason: null },
                    {
                        name: "approve",
                        available: false,
                        reason: "you authored this pull request",
                    },
                    {
                        name: "requestChanges",
                        available: false,
                        reason: "you authored this pull request",
                    },
                ],
            }),
        )
        expect(html).toContain("Approve is unavailable: you authored this pull request")
        expect(html).toContain("Request changes is unavailable: you authored this pull request")
        expect(html).toContain('role="radio"')
        expect(html).toContain("Comment")
        expect(html).not.toContain(">Approve</button>")
        expect(html).not.toContain(">Request changes</button>")
    })

    test("an empty approval may submit; an empty comment may not", () => {
        const approve = renderComposer(
            actionState({ draft: draft({ decision: "approve" }) }),
        )
        expect(approve).toContain("Submit review")
        expect(approve).not.toContain("Write a summary")
        expect(approve).not.toContain('disabled=""')

        const comment = renderComposer(actionState())
        expect(comment).toContain(
            "Write a summary or add an inline comment or reply before submitting a comment.",
        )
        expect(comment).toContain('disabled=""')
    })

    test("Request changes needs an explanation", () => {
        const html = renderComposer(
            actionState({ draft: draft({ decision: "requestChanges" }) }),
        )
        expect(html).toContain("Explain what needs to change before requesting changes.")
    })

    test("shows UTF-8 bytes only near the limit", () => {
        expect(renderComposer(actionState({ draft: draft({ summary: "é" }) })))
            .not.toContain("pull-request-composer-count")
        const html = renderComposer(actionState({ draft: draft({ summary: "é".repeat(14_000) }) }))
        expect(html).toContain("28000 / 30720 bytes")
    })

    test("says when no decision is available at all", () => {
        const html = renderComposer(actionState({ capabilities: [] }))
        expect(html).toContain("No decision is available for this pull request.")
        expect(html).not.toContain('role="radio"')
    })

    test("words unavailable inline comments and replies with their reasons", () => {
        const html = renderComposer(
            actionState({
                capabilities: [
                    { name: "comment", available: true, reason: null },
                    {
                        name: "inlineComment",
                        available: false,
                        reason: "the pull request is too old",
                    },
                    { name: "reply", available: false, reason: "replies are closed" },
                ],
            }),
        )
        expect(html).toContain("Inline comments are unavailable: the pull request is too old")
        expect(html).toContain("Replies are unavailable: replies are closed")
    })

    test("at 100 items it says the review holds the maximum", () => {
        const items: PlacedInlineItem[] = Array.from({ length: 100 }, (_, index) => ({
            kind: "placedInline",
            id: `item-${index}`,
            body: `Comment ${index}`,
            path: "src/a.ts",
            side: "new",
            line: 22,
        }))
        const html = renderComposer(actionState({ draft: draft({ items }) }))
        expect(html).toContain(
            "This review holds the maximum of 100 comments and replies.",
        )
    })
})

// -------------------------------------------------------------------------
// The composer's commands, through the real API wrappers
// -------------------------------------------------------------------------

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

beforeEach(() => {
    delete (g.window as Record<string, unknown>).__TAURI_INTERNALS__
    delete (g.window as Record<string, unknown>).__TAURI_EVENT_PLUGIN_INTERNALS__
})

interface Sent {
    command: string
    args: Record<string, unknown>
}

interface Desktop {
    sent: Sent[]
    calls: (command: string) => Sent[]
    /// Delivers `payload` to every listener of `event`, as the shell's
    /// event plugin does.
    emit: (event: string, payload: unknown) => Promise<void>
    uninstall: () => void
}

/// The native shell: Tauri's `invoke`, answering each command from `answers`
/// and recording what was sent. A handler that throws rejects with that value,
/// as a structured refusal crosses the real boundary.
function installDesktop(
    answers: Record<string, (args: Record<string, unknown>) => unknown>,
): Desktop {
    const host = g.window as Record<string, unknown>
    const sent: Sent[] = []
    let callbackId = 0
    const callbacks = new Map<number, (message: unknown) => void>()
    // Tauri's event plugin unregisters listeners through this global.
    host.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener: () => {} }
    host.__TAURI_INTERNALS__ = {
        invoke: (command: string, args?: Record<string, unknown>) => {
            sent.push({ command, args: args ?? {} })
            const answer = answers[command]
            if (!answer) { return Promise.resolve(command === "plugin:event|listen" ? 1 : undefined) }
            try {
                return Promise.resolve(answer(args ?? {}))
            } catch (err) {
                return Promise.reject(err)
            }
        },
        transformCallback: (callback: (message: unknown) => void) => {
            callbackId += 1
            callbacks.set(callbackId, callback)
            return callbackId
        },
    }
    return {
        sent,
        calls: (command) => sent.filter((call) => call.command === command),
        async emit(event, payload) {
            const handlers = sent
                .filter((call) => call.command === "plugin:event|listen" && call.args.event === event)
                .map((call) => callbacks.get(call.args.handler as number))
            await act(async () => {
                for (const handler of handlers) { handler?.({ event, id: 0, payload }) }
            })
            await settle()
        },
        uninstall() {
            delete host.__TAURI_INTERNALS__
            delete host.__TAURI_EVENT_PLUGIN_INTERNALS__
        },
    }
}

function allElements(root: FakeElement): FakeElement[] {
    const found: FakeElement[] = []
    const walk = (node: FakeNode) => {
        for (const child of node.childNodes) {
            if (child instanceof FakeElement) {
                found.push(child)
                walk(child)
            }
        }
    }
    walk(root)
    return found
}

function byClass(root: FakeElement, className: string): FakeElement[] {
    return allElements(root).filter((element) =>
        (element.getAttribute("class") ?? "").split(/\s+/).includes(className),
    )
}

function reactProps(element: FakeElement): Record<string, unknown> {
    const holder = element as unknown as Record<string, unknown>
    for (const key of Reflect.ownKeys(element)) {
        if (typeof key === "string" && key.startsWith("__reactProps$")) {
            return holder[key] as Record<string, unknown>
        }
    }
    for (const key of Reflect.ownKeys(element)) {
        if (typeof key !== "string" || !key.startsWith("__reactFiber$")) { continue }
        const fiber = holder[key] as { memoizedProps?: Record<string, unknown> }
        if (fiber.memoizedProps !== undefined) { return fiber.memoizedProps }
    }
    throw new Error("the element carries no React props")
}

async function fire(element: FakeElement, prop: string, event: unknown): Promise<void> {
    const handler = reactProps(element)[prop]
    if (typeof handler !== "function") { throw new Error(`the element has no ${prop} handler`) }
    await act(async () => {
        ;(handler as (event: unknown) => void)(event)
    })
}

function textareaOf(container: FakeElement): FakeElement {
    const found = container.findAll("textarea")
    if (found.length !== 1) { throw new Error(`expected one textarea, found ${found.length}`) }
    return found[0]!
}

function valueOf(element: FakeElement): string {
    return (element as unknown as { value?: string }).value ?? ""
}

function radioNamed(container: FakeElement, name: string): FakeElement | undefined {
    return allElements(container).find(
        (element) =>
            element.getAttribute("role") === "radio" && element.textContent === name,
    )
}

function submitButton(container: FakeElement): FakeElement {
    const found = byClass(container, "pull-request-composer-submit")
    if (found.length !== 1) { throw new Error(`expected one submit button, found ${found.length}`) }
    return found[0]!
}

async function mountComposer(initial: PullRequestActions) {
    const container = dom.document.createElement("div") as unknown as FakeElement
    const root = createRoot(container as unknown as Element)
    const view = (next: PullRequestActions) => (
        <PullRequestActionsContext.Provider value={next}>
            <ReviewDraftEditorProvider reference={REFERENCE} actions={next}>
                <PullRequestReviewComposer reference={REFERENCE} />
            </ReviewDraftEditorProvider>
        </PullRequestActionsContext.Provider>
    )
    await act(async () => root.render(view(initial)))
    return {
        container,
        async rerender(next: PullRequestActions) {
            await act(async () => root.render(view(next)))
        },
        async unmount() {
            await act(async () => root.unmount())
        },
    }
}

describe("the review composer's commands", () => {
    test("a summary is saved exactly as typed when the field loses focus", async () => {
        const stored = draft({ revision: 2, summary: "old" })
        const desktop = installDesktop({
            edit_review_draft: (args) =>
                draft({
                    revision: 3,
                    summary: typeof args.summary === "string" ? args.summary : "",
                    decision: args.decision as ReviewDraft["decision"],
                }),
        })
        const mounted = await mountComposer(actions(actionState({ draft: stored })))
        try {
            const field = textareaOf(mounted.container)
            await fire(field, "onChange", { currentTarget: { value: "  exact prose  " } })
            await fire(field, "onBlur", {})
            await settle()
            const [edit] = desktop.calls("edit_review_draft")
            expect(edit?.args).toEqual({
                reference: REFERENCE,
                expectedRevision: 2,
                decision: "comment",
                summary: "  exact prose  ",
                items: [],
            })
            expect(valueOf(textareaOf(mounted.container))).toBe("  exact prose  ")
        } finally {
            await mounted.unmount()
            desktop.uninstall()
        }
    })

    test("a whitespace-only summary is stored as absent, not as spaces", async () => {
        const stored = draft({ revision: 1, summary: "old" })
        const desktop = installDesktop({
            edit_review_draft: (args) =>
                draft({
                    revision: 2,
                    summary: typeof args.summary === "string" ? args.summary : "",
                }),
        })
        const mounted = await mountComposer(actions(actionState({ draft: stored })))
        try {
            const field = textareaOf(mounted.container)
            await fire(field, "onChange", { currentTarget: { value: "   \n " } })
            await fire(field, "onBlur", {})
            await settle()
            expect(desktop.calls("edit_review_draft")[0]?.args.summary).toBeNull()
        } finally {
            await mounted.unmount()
            desktop.uninstall()
        }
    })

    test("choosing a decision saves it, creating the draft first when none exists", async () => {
        const created = draft({ revision: 1, decision: "comment" })
        const desktop = installDesktop({
            create_review_draft: () => created,
            edit_review_draft: (args) =>
                draft({
                    revision: 2,
                    decision: args.decision as ReviewDraft["decision"],
                    summary: typeof args.summary === "string" ? args.summary : "",
                }),
        })
        const mounted = await mountComposer(actions(actionState({ draft: null })))
        try {
            const approve = radioNamed(mounted.container, "Approve")
            if (!approve) { throw new Error("Approve was not offered") }
            await fire(approve, "onClick", {})
            await settle()
            expect(desktop.calls("create_review_draft")).toHaveLength(1)
            const [edit] = desktop.calls("edit_review_draft")
            expect(edit?.args).toEqual({
                reference: REFERENCE,
                expectedRevision: 1,
                decision: "approve",
                summary: null,
                items: [],
            })
            expect(radioNamed(mounted.container, "Approve")?.getAttribute("aria-checked")).toBe(
                "true",
            )
        } finally {
            await mounted.unmount()
            desktop.uninstall()
        }
    })

    test("a revision conflict adopts the authoritative draft and asks for the rest of the state", async () => {
        const mine = draft({ revision: 1, summary: "mine" })
        const theirs = draft({ revision: 2, summary: "theirs" })
        const resolved: ReviewDraft[] = []
        const desktop = installDesktop({
            edit_review_draft: () => {
                throw { kind: "staleRevision", current: theirs }
            },
        })
        const mounted = await mountComposer(
            actions(actionState({ draft: mine }), {
                resolveConflict: (current) => {
                    resolved.push(current)
                    return Promise.resolve(actionState({ draft: theirs }))
                },
            }),
        )
        try {
            const field = textareaOf(mounted.container)
            await fire(field, "onChange", { currentTarget: { value: "my edit" } })
            await fire(field, "onBlur", {})
            await settle()
            expect(resolved).toEqual([theirs])
            expect(valueOf(textareaOf(mounted.container))).toBe("theirs")
            expect(byClass(mounted.container, "pull-request-composer-notice")[0]?.textContent).toContain(
                "Another window changed this review.",
            )
        } finally {
            await mounted.unmount()
            desktop.uninstall()
        }
    })

    test("a draft moved onto new commits while a summary is typed keeps what was typed", async () => {
        // The service moves an empty draft onto a push's commits as a new
        // revision. Nothing the form holds changed, so saving is no conflict.
        const stored = draft({ revision: 1, summary: "" })
        const moved = draft({ revision: 2, summary: "", basis: { head: "head2", base: "base1" } })
        const desktop = installDesktop({
            edit_review_draft: (args) =>
                draft({
                    revision: Number(args.expectedRevision) + 1,
                    summary: String(args.summary),
                    basis: moved.basis,
                }),
        })
        const mounted = await mountComposer(actions(actionState({ draft: stored })))
        try {
            const field = textareaOf(mounted.container)
            await fire(field, "onChange", { currentTarget: { value: "my edit" } })
            await mounted.rerender(actions(actionState({ draft: moved })))
            expect(valueOf(textareaOf(mounted.container))).toBe("my edit")

            await fire(textareaOf(mounted.container), "onBlur", {})
            await settle()
            expect(desktop.calls("edit_review_draft")[0]?.args).toEqual({
                reference: REFERENCE,
                expectedRevision: 2,
                decision: "comment",
                summary: "my edit",
                items: [],
            })
            expect(valueOf(textareaOf(mounted.container))).toBe("my edit")
            expect(byClass(mounted.container, "pull-request-composer-notice")).toHaveLength(0)
        } finally {
            await mounted.unmount()
            desktop.uninstall()
        }
    })

    test("a summary changed elsewhere while one is typed is still a conflict", async () => {
        const stored = draft({ revision: 1, summary: "" })
        const theirs = draft({ revision: 2, summary: "theirs" })
        const desktop = installDesktop({
            edit_review_draft: () => {
                throw { kind: "staleRevision", current: theirs }
            },
        })
        const mounted = await mountComposer(actions(actionState({ draft: stored })))
        try {
            const field = textareaOf(mounted.container)
            await fire(field, "onChange", { currentTarget: { value: "my edit" } })
            await mounted.rerender(actions(actionState({ draft: theirs })))
            await fire(textareaOf(mounted.container), "onBlur", {})
            await settle()
            // The edit still names the revision it started from.
            expect(desktop.calls("edit_review_draft")[0]?.args.expectedRevision).toBe(1)
            expect(valueOf(textareaOf(mounted.container))).toBe("theirs")
        } finally {
            await mounted.unmount()
            desktop.uninstall()
        }
    })

    test("an edit made during a save is saved in a second round against the new revision", async () => {
        const stored = draft({ revision: 1, summary: "one" })
        const pending: {
            args: Record<string, unknown>
            resolve: (next: ReviewDraft) => void
        }[] = []
        const desktop = installDesktop({
            edit_review_draft: (args) =>
                new Promise<ReviewDraft>((resolve) => {
                    pending.push({ args, resolve })
                }),
        })
        const mounted = await mountComposer(actions(actionState({ draft: stored })))
        try {
            const field = textareaOf(mounted.container)
            await fire(field, "onChange", { currentTarget: { value: "first" } })
            await fire(field, "onBlur", {})
            await settle()
            expect(pending).toHaveLength(1)
            expect(pending[0]!.args.expectedRevision).toBe(1)

            // A second edit lands while the first save is still in flight.
            await fire(field, "onChange", { currentTarget: { value: "second" } })
            await act(async () => {
                pending[0]!.resolve(draft({ revision: 2, summary: "first" }))
            })
            await settle()
            expect(pending).toHaveLength(2)
            expect(pending[1]!.args).toEqual({
                reference: REFERENCE,
                expectedRevision: 2,
                decision: "comment",
                summary: "second",
                items: [],
            })

            await act(async () => {
                pending[1]!.resolve(draft({ revision: 3, summary: "second" }))
            })
            await settle()
            expect(valueOf(textareaOf(mounted.container))).toBe("second")
        } finally {
            await mounted.unmount()
            desktop.uninstall()
        }
    })

    test("submitting without leaving the summary field saves the typed summary first", async () => {
        let reloads = 0
        const stored = draft({ revision: 1, summary: "" })
        const desktop = installDesktop({
            edit_review_draft: (args) =>
                draft({
                    revision: 2,
                    summary: typeof args.summary === "string" ? args.summary : "",
                    decision: args.decision as ReviewDraft["decision"],
                }),
            submit_review: () => "cancelled",
        })
        const mounted = await mountComposer(
            actions(actionState({ draft: stored }), {
                reload: () => {
                    reloads += 1
                    return Promise.resolve(actionState({ draft: stored }))
                },
            }),
        )
        try {
            const field = textareaOf(mounted.container)
            await fire(field, "onChange", { currentTarget: { value: "Typed, not blurred" } })
            await fire(submitButton(mounted.container), "onClick", {})
            await settle()
            expect(desktop.calls("edit_review_draft")[0]?.args.summary).toBe(
                "Typed, not blurred",
            )
            expect(desktop.calls("submit_review")[0]?.args.expectedRevision).toBe(2)
            expect(reloads).toBe(1)
        } finally {
            await mounted.unmount()
            desktop.uninstall()
        }
    })

    test("submitting freezes the stored revision; a cancel re-reads nothing", async () => {
        let reloads = 0
        const stored = draft({ revision: 5, summary: "Ready" })
        const desktop = installDesktop({ submit_review: () => "cancelled" })
        const mounted = await mountComposer(
            actions(actionState({ draft: stored }), {
                reload: () => {
                    reloads += 1
                    return Promise.resolve(actionState({ draft: stored }))
                },
            }),
        )
        try {
            await fire(submitButton(mounted.container), "onClick", {})
            await settle()
            expect(desktop.calls("submit_review")[0]?.args).toEqual({
                reference: REFERENCE,
                expectedRevision: 5,
            })
            expect(desktop.calls("edit_review_draft")).toHaveLength(0)
            expect(reloads).toBe(0)
        } finally {
            await mounted.unmount()
            desktop.uninstall()
        }
    })

    test("an accepted submission re-reads the state; an empty approval needs no content", async () => {
        let reloads = 0
        const stored = draft({ revision: 3, decision: "approve" })
        const desktop = installDesktop({ submit_review: () => "accepted" })
        const mounted = await mountComposer(
            actions(actionState({ draft: stored }), {
                reload: () => {
                    reloads += 1
                    return Promise.resolve(actionState({ draft: stored }))
                },
            }),
        )
        try {
            const submit = submitButton(mounted.container)
            expect(submit.hasAttribute("disabled")).toBe(false)
            await fire(submit, "onClick", {})
            await settle()
            expect(desktop.calls("submit_review")[0]?.args.expectedRevision).toBe(3)
            expect(reloads).toBe(1)
        } finally {
            await mounted.unmount()
            desktop.uninstall()
        }
    })

    test("a blocked draft cannot be edited or submitted", async () => {
        const desktop = installDesktop({})
        const mounted = await mountComposer(
            actions(
                actionState({
                    draft: draft({ summary: "Kept" }),
                    blockedReason: "actorChanged",
                }),
            ),
        )
        try {
            expect(textareaOf(mounted.container).hasAttribute("disabled")).toBe(true)
            expect(radioNamed(mounted.container, "Comment")).toBeUndefined()
            expect(submitButton(mounted.container).hasAttribute("disabled")).toBe(true)
            expect(mounted.container.textContent).toContain(
                "A different account is signed in since this review was started.",
            )
            expect(desktop.sent).toEqual([])
        } finally {
            await mounted.unmount()
            desktop.uninstall()
        }
    })
})

// -------------------------------------------------------------------------
// Both native presentations, and the browser skin's
// -------------------------------------------------------------------------

const PANE: PaneNavigation = { openWorktree: () => {}, openSettings: () => {} }

function listed() {
    return { status: "listed" as const, row: row(), address: ADDRESS }
}

async function mountView(options: {
    pane?: PaneNavigation
    desktop: Desktop
}): Promise<{ container: FakeElement; unmount: () => Promise<void> }> {
    const container = dom.document.createElement("div") as unknown as FakeElement
    const root = createRoot(container as unknown as Element)
    await act(async () =>
        root.render(
            <PullRequestAtAddress
                address={ADDRESS}
                resolution={listed()}
                views={[]}
                links={null}
                pane={options.pane}
            />,
        ),
    )
    await settle()
    return {
        container,
        async unmount() {
            await act(async () => root.unmount())
        },
    }
}

function nativeAnswers(state: ReviewActionState): Record<string, (args: Record<string, unknown>) => unknown> {
    return {
        get_pull_request_detail: () => ({ kind: "detail", detail: detail() }),
        get_review_progress: () => progress(),
        get_review_action_state: () => state,
    }
}

describe("the composer in each presentation", () => {
    test("the center pane and the detached window show the same review controls", async () => {
        const state = actionState({ draft: draft({ summary: "Draft summary" }) })
        const desktop = installDesktop(nativeAnswers(state))
        const center = await mountView({ pane: PANE, desktop })
        const detached = await mountView({ desktop })
        try {
            for (const container of [center.container, detached.container]) {
                expect(container.textContent).toContain("Adds rate limits.")
                expect(byClass(container, "pull-request-composer")).toHaveLength(0)
                const finish = byClass(container, "pr-finish-review")[0]!
                await fire(finish, "onClick", {})
                const sheet = dom.document.body
                const review = byClass(sheet, "pull-request-composer")
                expect(review).toHaveLength(1)
                expect(review[0]!.textContent).toContain("Review")
                expect(valueOf(textareaOf(sheet))).toBe("Draft summary")
                expect(submitButton(sheet)).toBeDefined()
                const close = sheet.findAll("button").find((button) => button.textContent === "Close")!
                await fire(close, "onClick", {})
                expect(sheet.findAll("dialog")).toHaveLength(0)
            }
            // Each presentation read its own current state, and both heard the
            // action broadcast's event name.
            expect(desktop.calls("get_review_action_state").length).toBeGreaterThanOrEqual(2)
            const listened = desktop
                .calls("plugin:event|listen")
                .map((call) => call.args.event)
            expect(listened.filter((event) => event === "review-action-changed")).toHaveLength(2)
        } finally {
            await center.unmount()
            await detached.unmount()
            desktop.uninstall()
        }
    })

    test("a submission heard while open reads the detail again, and then the action state", async () => {
        // After a submission the service drops the cached detail until a read
        // stores it again on the same commits: until then the action state is
        // blocked for a current read.
        let detailReads = 0
        let submitted = false
        const answers = {
            get_pull_request_detail: (args: Record<string, unknown>) => {
                if (submitted && args.cachedOnly === false) { detailReads += 1 }
                return { kind: "detail", detail: detail() }
            },
            get_review_progress: () => progress(),
            get_review_action_state: () => {
                if (!submitted) { return actionState() }
                const operation = {
                    id: "op-1",
                    phase: "submitted" as const,
                    ledger: [],
                    partial: null,
                    receipt: { reviewId: "PRR_1", decision: "comment" as const, remainingPendingReview: null },
                }
                return detailReads === 0
                    ? actionState({ blockedReason: "detailRequired", operation })
                    : actionState({ operation })
            },
        }
        const desktop = installDesktop(answers)
        const view = await mountView({ desktop })
        try {
            submitted = true
            await desktop.emit("review-action-changed", {
                kind: "operation",
                reference: REFERENCE,
                phase: "submitted",
            })
            expect(detailReads).toBe(1)
            await fire(byClass(view.container, "pr-finish-review")[0]!, "onClick", {})
            expect(dom.document.body.textContent).toContain("Review submitted: Comment.")
            expect(dom.document.body.textContent).not.toContain("A current read of this pull request")
        } finally {
            await view.unmount()
            desktop.uninstall()
        }
    })

    test("a browser tab renders the pull request and offers the same review composer", async () => {
        const state = actionState({ draft: draft({ summary: "Draft summary" }) })
        const transport = installFakeTransport((command) => {
            if (command === "get_pull_request_detail") {
                return { kind: "detail", detail: detail() }
            }
            if (command === "get_review_progress") { return progress() }
            if (command === "get_review_action_state") { return state }
            throw new Error(`a browser sent ${command}`)
        })
        const stateReads = () =>
            transport.calls.filter((command) => command === "get_review_action_state").length
        const container = dom.document.createElement("div") as unknown as FakeElement
        const root = createRoot(container as unknown as Element)
        try {
            await act(async () =>
                root.render(
                    <PullRequestAtAddress
                        address={ADDRESS}
                        resolution={listed()}
                        views={[]}
                        links={null}
                        pane={PANE}
                    />,
                ),
            )
            await settle()
            expect(container.textContent).toContain("Adds rate limits.")
            // The header's control opens the sheet, as on the desktop, and the
            // sheet holds the composer over the state the tab read.
            expect(byClass(container, "pull-request-composer")).toHaveLength(0)
            expect(stateReads()).toBeGreaterThanOrEqual(1)
            await fire(byClass(container, "pr-finish-review")[0]!, "onClick", {})
            const sheet = dom.document.body
            expect(byClass(sheet, "pull-request-composer")).toHaveLength(1)
            expect(valueOf(textareaOf(sheet))).toBe("Draft summary")
            expect(submitButton(sheet).hasAttribute("disabled")).toBe(false)
            expect(radioNamed(sheet, "Approve")).toBeDefined()
            const close = sheet.findAll("button").find((button) => button.textContent === "Close")!
            await fire(close, "onClick", {})
            expect(sheet.findAll("dialog")).toHaveLength(0)

            // An invalidation on the event stream reads the state again.
            const before = stateReads()
            await act(async () => {
                FakeEventSource.current!.emit("review-action-changed", {
                    kind: "draft",
                    reference: REFERENCE,
                    revision: 2,
                })
            })
            await settle()
            expect(stateReads()).toBe(before + 1)

            const reads = transport.calls.filter((command) => command === "get_pull_request_detail").length
            const tabs = allElements(container).filter((element) => element.getAttribute("role") === "tab")
            await fire(tabs[1]!, "onClick", {})
            expect(tabs[1]!.getAttribute("aria-selected")).toBe("true")
            const panels = allElements(container).filter((element) => element.getAttribute("role") === "tabpanel")
            expect(panels.find((panel) => panel.getAttribute("id") === "pr-panel-overview")!.hasAttribute("hidden")).toBe(true)
            expect(panels.find((panel) => panel.getAttribute("id") === "pr-panel-files")!.hasAttribute("hidden")).toBe(true)
            expect(tabs.map((tab) => tab.textContent)).toEqual(["Overview", "Discussion", expect.stringContaining("Files")])
            const overview = panels.find((panel) => panel.getAttribute("id") === "pr-panel-overview")!
            const discussion = panels.find((panel) => panel.getAttribute("id") === "pr-panel-discussion")!
            expect(discussion.hasAttribute("hidden")).toBe(false)
            expect(discussion.textContent).toContain("Conversation")
            expect(discussion.textContent).toContain("Review threads")
            expect(overview.textContent).not.toContain("Conversation")
            await fire(tabs[2]!, "onClick", {})
            expect(discussion.hasAttribute("hidden")).toBe(true)
            await fire(tabs[0]!, "onClick", {})
            expect(tabs[0]!.getAttribute("aria-selected")).toBe("true")
            expect(overview.hasAttribute("hidden")).toBe(false)
            expect(transport.calls.filter((command) => command === "get_pull_request_detail")).toHaveLength(reads)
            // Reading and looking writes nothing, and the desktop's own
            // submission command is never a browser's to send.
            for (const write of [
                "create_review_draft",
                "edit_review_draft",
                "submit_review",
                "prepare_review_submission",
                "confirm_review_submission",
                "recover_review_draft",
                "start_review_draft_over",
            ]) {
                expect(transport.calls).not.toContain(write)
            }
        } finally {
            await act(async () => root.unmount())
            transport.uninstall()
        }
    })
})

// A server bound off loopback refuses every review action (`web-ui`). The
// sheet then says why, in the server's words, and holds nothing to draft with.
// `pull-request-viewer`: *Pull-Request State and Reviewers*, *Detail Lists
// Keep the Newest Entries*: the whole view, as the detail's new fields read.
describe("the detail's state, reviewers and omitted entries", () => {
    test("a merged pull request says so in the header and in Merge, and offers neither action", async () => {
        const desktop = installDesktop({
            ...nativeAnswers(actionState()),
            get_pull_request_detail: () => ({ kind: "detail", detail: detail({ state: "merged" }) }),
        })
        const view = await mountView({ pane: PANE, desktop })
        try {
            const chip = byClass(view.container, "pr-state-chip")
            expect(chip.map((element) => element.textContent)).toEqual(["Merged"])
            const merge = byClass(view.container, "pr-state-actions")[0]!
            expect(merge.textContent).toContain("This pull request was merged.")
            expect(merge.findAll("button")).toHaveLength(0)
        } finally {
            await view.unmount()
            desktop.uninstall()
        }
    })

    // `pr-review-workspace`: *The status says how old it is*.
    test("the checks status says how long ago the detail was read, and a minute on says it again", async () => {
        const realNow = Date.now
        const realSet = globalThis.setInterval
        const realClear = globalThis.clearInterval
        let clock = 2_000_000_000_000
        const minuteTimers = new Map<number, () => void>()
        let nextId = 1_000_000
        Date.now = () => clock
        globalThis.setInterval = ((callback: () => void, delay: number, ...rest: unknown[]) => {
            if (delay !== 60_000) { return realSet(callback, delay, ...rest) }
            nextId += 1
            minuteTimers.set(nextId, callback)
            return nextId
        }) as unknown as typeof setInterval
        globalThis.clearInterval = ((id: number) => {
            if (!minuteTimers.delete(id)) { realClear(id) }
        }) as unknown as typeof clearInterval
        const readAt = clock / 1000 - 4 * 60
        const desktop = installDesktop({
            ...nativeAnswers(actionState()),
            get_pull_request_detail: () => ({ kind: "detail", detail: detail({ readAtUnix: readAt }) }),
        })
        const view = await mountView({ pane: PANE, desktop })
        try {
            const caption = () => byClass(view.container, "pr-status-caption")[0]!
            expect(caption().textContent).toBe("read 4 min ago")
            expect(caption().parentElement!.getAttribute("title"))
                .toBe(`Last read ${new Date(readAt * 1000).toLocaleString()}`)
            expect(minuteTimers.size).toBe(1)
            clock += 60_000
            await act(async () => { for (const tick of minuteTimers.values()) { tick() } })
            expect(caption().textContent).toBe("read 5 min ago")
            // A hidden window's timer may be held back: the window showing
            // again says it at once, and hiding says nothing.
            const page = globalThis.document as unknown as FakeDocument
            clock += 3 * 60_000
            page.visibilityState = "hidden"
            await act(async () => page.dispatch("visibilitychange", {}))
            expect(caption().textContent).toBe("read 5 min ago")
            page.visibilityState = "visible"
            await act(async () => page.dispatch("visibilitychange", {}))
            expect(caption().textContent).toBe("read 8 min ago")
        } finally {
            await view.unmount()
            desktop.uninstall()
            Date.now = realNow
            globalThis.setInterval = realSet
            globalThis.clearInterval = realClear
        }
        // Unmounting stopped the timer.
        expect(minuteTimers.size).toBe(0)
    })

    test("an open pull request carries no state chip", async () => {
        const desktop = installDesktop(nativeAnswers(actionState()))
        const view = await mountView({ pane: PANE, desktop })
        try {
            expect(byClass(view.container, "pr-state-chip")).toHaveLength(0)
            expect(byClass(view.container, "pr-omitted-note")).toHaveLength(0)
        } finally {
            await view.unmount()
            desktop.uninstall()
        }
    })

    test("Overview names the reviewers, then the awaited people and teams", async () => {
        const desktop = installDesktop({
            ...nativeAnswers(actionState()),
            get_pull_request_detail: () => ({
                kind: "detail",
                detail: detail({
                    reviewers: [{ name: "priya-raman", stance: "approved" }],
                    awaitedReviewers: ["sam-okoro"],
                    awaitedTeams: 1,
                }),
            }),
        })
        const view = await mountView({ pane: PANE, desktop })
        try {
            const rows = byClass(view.container, "pr-reviewers")[0]!.findAll("li").map((li) => li.textContent)
            expect(rows).toEqual(["priya-ramanApproved", "sam-okoroAwaited", "and 1 teamAwaited"])
        } finally {
            await view.unmount()
            desktop.uninstall()
        }
    })

    test("Discussion and Files say how many entries the read left out", async () => {
        const desktop = installDesktop({
            ...nativeAnswers(actionState()),
            get_pull_request_detail: () => ({
                kind: "detail",
                detail: detail({ omittedComments: 40, omittedThreads: 3 }),
            }),
        })
        const view = await mountView({ pane: PANE, desktop })
        try {
            const notes = byClass(view.container, "pr-omitted-note").map((note) => note.textContent)
            expect(notes).toContain("40 comments are not shown. See them on GitHub")
            expect(notes).toContain("3 threads are not shown. See them on GitHub")
            // The desktop opens the page through the application, from a
            // button: no link the webview could follow by itself.
            const notices = byClass(view.container, "pr-omitted-note")
            expect(notices.flatMap((note) => note.findAll("a"))).toHaveLength(0)
            const buttons = notices.flatMap((note) => note.findAll("button"))
            expect(buttons.length).toBeGreaterThanOrEqual(2)
            expect(new Set(buttons.map((button) => button.textContent))).toEqual(new Set(["See them on GitHub"]))
            await fire(buttons[0]!, "onClick", {})
            expect(desktop.calls("open_pull_request").map((call) => call.args.url)).toEqual([row().url])
        } finally {
            await view.unmount()
            desktop.uninstall()
        }
    })
})

describe("a browser tab of a server that refuses review actions", () => {
    test("shows the server's reason and offers no draft control", async () => {
        const transport = installFakeTransport((command) => {
            if (command === "get_pull_request_detail") {
                return { kind: "detail", detail: detail() }
            }
            if (command === "get_review_progress") { return progress() }
            if (command === "get_review_action_state") {
                throw new FakeFailure(403, { error: "review actions are off on this address" })
            }
            throw new Error(`a browser sent ${command}`)
        })
        const container = dom.document.createElement("div") as unknown as FakeElement
        const root = createRoot(container as unknown as Element)
        try {
            await act(async () =>
                root.render(
                    <PullRequestAtAddress
                        address={ADDRESS}
                        resolution={listed()}
                        views={[]}
                        links={null}
                        pane={PANE}
                    />,
                ),
            )
            await settle()
            expect(container.textContent).toContain("Adds rate limits.")
            await fire(byClass(container, "pr-finish-review")[0]!, "onClick", {})
            const sheet = dom.document.body
            const review = byClass(sheet, "pull-request-composer")
            expect(review).toHaveLength(1)
            // The server's reason as it gave it, with no "Error:" in front.
            expect(byClass(sheet, "pull-request-composer-error")[0]!.textContent).toBe(
                "Couldn't read the review state — review actions are off on this address",
            )
            expect(sheet.findAll("textarea")).toHaveLength(0)
            expect(byClass(sheet, "pull-request-composer-submit")).toHaveLength(0)
            expect(
                allElements(sheet).filter((element) => element.getAttribute("role") === "radio"),
            ).toHaveLength(0)
            for (const write of [
                "create_review_draft",
                "edit_review_draft",
                "prepare_review_submission",
                "start_review_draft_over",
            ]) {
                expect(transport.calls).not.toContain(write)
            }
        } finally {
            await act(async () => root.unmount())
            transport.uninstall()
        }
    })
})

// -------------------------------------------------------------------------
// The browser's confirmation, in the page
// -------------------------------------------------------------------------

/// What `prepare_review_submission` answers. The text carries angle brackets
/// to show that it is rendered as text.
const REQUEST = {
    id: "0b0f7a52-5d5f-4c0e-9d53-0c1b0a4f2f11",
    text: "Submit this review to GitHub?\nacme/api #42\nDecision: Comment\nSummary: <b>included</b>",
}

/// What the server answers, with a 422 and no refusal, for a confirmation id
/// it does not hold.
const NO_LONGER_OPEN =
    "this confirmation is no longer open: it was already answered, or it expired. Submit the review again."

interface Browser {
    sent: Sent[]
    commands: () => string[]
    calls: (command: string) => Sent[]
    uninstall: () => void
}

/// A browser tab: the fake web transport, answering each command from
/// `answers` (null when it has none) and recording what was posted. An answer
/// that throws a `FakeFailure` is the server's error envelope.
function installBrowser(
    answers: Record<string, (args: Record<string, unknown>) => unknown>,
): Browser {
    const sent: Sent[] = []
    const transport = installFakeTransport((command, args) => {
        sent.push({ command, args })
        return answers[command]?.(args) ?? null
    })
    return {
        sent,
        commands: () => sent.map((call) => call.command),
        calls: (command) => sent.filter((call) => call.command === command),
        uninstall: transport.uninstall,
    }
}

function confirmationOf(container: FakeElement): FakeElement | undefined {
    return allElements(container).find((element) => element.getAttribute("role") === "alertdialog")
}

function buttonNamed(root: FakeElement, name: string): FakeElement {
    const found = root.findAll("button").filter((element) => element.textContent === name)
    if (found.length !== 1) { throw new Error(`expected one ${name} button, found ${found.length}`) }
    return found[0]!
}

function notices(container: FakeElement): string[] {
    return byClass(container, "pull-request-composer-notice").map((element) => element.textContent)
}

/// A composer over a stored, submittable draft, counting state re-reads.
async function mountReady(overrides: Partial<PullRequestActions> = {}) {
    const stored = draft({ revision: 5, summary: "Ready" })
    const counts = { reloads: 0 }
    const mounted = await mountComposer(
        actions(actionState({ draft: stored }), {
            reload: () => {
                counts.reloads += 1
                return Promise.resolve(actionState({ draft: stored }))
            },
            ...overrides,
        }),
    )
    return { ...mounted, counts }
}

/// Clicks Submit and answers with the question the page then shows.
async function ask(container: FakeElement): Promise<FakeElement> {
    await fire(submitButton(container), "onClick", {})
    await settle()
    const question = confirmationOf(container)
    if (!question) { throw new Error("no confirmation opened") }
    return question
}

describe("the browser's confirmation, in the page", () => {
    test("Submit freezes the stored revision and asks in place of the button, focus on Cancel", async () => {
        const browser = installBrowser({ prepare_review_submission: () => REQUEST })
        const mounted = await mountReady()
        try {
            expect(confirmationOf(mounted.container)).toBeUndefined()
            const question = await ask(mounted.container)
            expect(browser.sent).toEqual([
                {
                    command: "prepare_review_submission",
                    args: { reference: REFERENCE, expectedRevision: 5 },
                },
            ])
            expect(question.getAttribute("aria-label")).toBe("Submit review")
            const text = byClass(question, "pull-request-composer-confirm-text")
            expect(text).toHaveLength(1)
            // The words, line breaks and all, as one text: never as markup.
            expect(text[0]!.textContent).toBe(REQUEST.text)
            expect(text[0]!.children).toHaveLength(0)
            expect(question.getAttribute("aria-describedby")).toBe(text[0]!.getAttribute("id"))
            expect(question.findAll("button").map((button) => button.textContent)).toEqual([
                "Submit review",
                "Cancel",
            ])
            expect(dom.document.activeElement).toBe(buttonNamed(question, "Cancel"))
            // The Submit button is gone, and the form the freeze came from
            // holds still.
            expect(byClass(mounted.container, "pull-request-composer-submit")).toHaveLength(0)
            expect(textareaOf(mounted.container).hasAttribute("disabled")).toBe(true)
            expect(radioNamed(mounted.container, "Comment")).toBeUndefined()
            expect(buttonNamed(mounted.container, "Start over").hasAttribute("disabled")).toBe(true)
            expect(mounted.counts.reloads).toBe(0)
        } finally {
            await mounted.unmount()
            browser.uninstall()
        }
    })

    test("accepting confirms that freeze by its id, then re-reads the state", async () => {
        const browser = installBrowser({ prepare_review_submission: () => REQUEST })
        const mounted = await mountReady()
        try {
            const question = await ask(mounted.container)
            await fire(buttonNamed(question, "Submit review"), "onClick", {})
            await settle()
            expect(browser.sent.slice(1)).toEqual([
                { command: "confirm_review_submission", args: { id: REQUEST.id } },
            ])
            expect(mounted.counts.reloads).toBe(1)
            expect(confirmationOf(mounted.container)).toBeUndefined()
            expect(notices(mounted.container)).toEqual([])
            expect(submitButton(mounted.container).textContent).toBe("Submit review")
            expect(textareaOf(mounted.container).hasAttribute("disabled")).toBe(false)
            expect(buttonNamed(mounted.container, "Start over").hasAttribute("disabled")).toBe(false)
        } finally {
            await mounted.unmount()
            browser.uninstall()
        }
    })

    test("a typed summary is saved first, and the freeze names the revision that save stored", async () => {
        const browser = installBrowser({
            edit_review_draft: (args) =>
                draft({
                    revision: 6,
                    summary: typeof args.summary === "string" ? args.summary : "",
                }),
            prepare_review_submission: () => REQUEST,
        })
        const mounted = await mountReady()
        try {
            const field = textareaOf(mounted.container)
            await fire(field, "onChange", { currentTarget: { value: "Typed, not blurred" } })
            await ask(mounted.container)
            expect(browser.commands()).toEqual(["edit_review_draft", "prepare_review_submission"])
            expect(browser.calls("edit_review_draft")[0]?.args.summary).toBe("Typed, not blurred")
            expect(browser.calls("prepare_review_submission")[0]?.args.expectedRevision).toBe(6)
        } finally {
            await mounted.unmount()
            browser.uninstall()
        }
    })

    test("cancelling drops the freeze: nothing is confirmed and the state is not re-read", async () => {
        const browser = installBrowser({ prepare_review_submission: () => REQUEST })
        const mounted = await mountReady()
        try {
            const question = await ask(mounted.container)
            await fire(buttonNamed(question, "Cancel"), "onClick", {})
            await settle()
            expect(browser.sent.slice(1)).toEqual([
                { command: "cancel_review_submission", args: { id: REQUEST.id } },
            ])
            expect(mounted.counts.reloads).toBe(0)
            expect(confirmationOf(mounted.container)).toBeUndefined()
            expect(notices(mounted.container)).toEqual([])
            // The form is as it was, and focus is back on Submit.
            const submit = submitButton(mounted.container)
            expect(submit.hasAttribute("disabled")).toBe(false)
            expect(submit.textContent).toBe("Submit review")
            expect(dom.document.activeElement).toBe(submit)
            expect(valueOf(textareaOf(mounted.container))).toBe("Ready")
            expect(textareaOf(mounted.container).hasAttribute("disabled")).toBe(false)
        } finally {
            await mounted.unmount()
            browser.uninstall()
        }
    })

    test("a cancel the server could not take is not the reviewer's problem", async () => {
        const browser = installBrowser({
            prepare_review_submission: () => REQUEST,
            cancel_review_submission: () => {
                throw new FakeFailure(500, { error: "the server is restarting" })
            },
        })
        const mounted = await mountReady()
        try {
            const question = await ask(mounted.container)
            await fire(buttonNamed(question, "Cancel"), "onClick", {})
            await settle()
            expect(browser.calls("cancel_review_submission")).toHaveLength(1)
            expect(confirmationOf(mounted.container)).toBeUndefined()
            expect(notices(mounted.container)).toEqual([])
            expect(submitButton(mounted.container).hasAttribute("disabled")).toBe(false)
        } finally {
            await mounted.unmount()
            browser.uninstall()
        }
    })

    test("Escape cancels, and keeps the key from the sheet around it", async () => {
        const browser = installBrowser({ prepare_review_submission: () => REQUEST })
        const mounted = await mountReady()
        try {
            const question = await ask(mounted.container)
            const seen = { prevented: 0, stopped: 0 }
            const key = (name: string) => ({
                key: name,
                preventDefault() {
                    seen.prevented += 1
                },
                stopPropagation() {
                    seen.stopped += 1
                },
            })
            await fire(question, "onKeyDown", key("Enter"))
            await settle()
            expect(seen).toEqual({ prevented: 0, stopped: 0 })
            expect(browser.commands()).toEqual(["prepare_review_submission"])

            await fire(question, "onKeyDown", key("Escape"))
            await settle()
            expect(seen).toEqual({ prevented: 1, stopped: 1 })
            expect(browser.commands()).toEqual([
                "prepare_review_submission",
                "cancel_review_submission",
            ])
            expect(confirmationOf(mounted.container)).toBeUndefined()
            expect(mounted.counts.reloads).toBe(0)
        } finally {
            await mounted.unmount()
            browser.uninstall()
        }
    })

    test("the first answer is the only one, and the question stays until it is carried out", async () => {
        let finish!: () => void
        const browser = installBrowser({
            prepare_review_submission: () => REQUEST,
            confirm_review_submission: () =>
                new Promise<null>((resolve) => {
                    finish = () => resolve(null)
                }),
        })
        const mounted = await mountReady()
        try {
            const question = await ask(mounted.container)
            await fire(buttonNamed(question, "Submit review"), "onClick", {})
            await settle()
            const waiting = confirmationOf(mounted.container)
            expect(waiting).toBe(question)
            expect(buttonNamed(question, "Submitting…").getAttribute("aria-busy")).toBe("true")
            await fire(buttonNamed(question, "Cancel"), "onClick", {})
            await fire(buttonNamed(question, "Submitting…"), "onClick", {})
            await fire(question, "onKeyDown", {
                key: "Escape",
                preventDefault() {},
                stopPropagation() {},
            })
            await settle()
            expect(browser.commands()).toEqual([
                "prepare_review_submission",
                "confirm_review_submission",
            ])
            expect(mounted.counts.reloads).toBe(0)

            await act(async () => finish())
            await settle()
            expect(confirmationOf(mounted.container)).toBeUndefined()
            expect(mounted.counts.reloads).toBe(1)
            expect(browser.commands()).toEqual([
                "prepare_review_submission",
                "confirm_review_submission",
            ])
        } finally {
            await mounted.unmount()
            browser.uninstall()
        }
    })

    test("a refusal at prepare is worded and no confirmation opens", async () => {
        const browser = installBrowser({
            prepare_review_submission: () => {
                throw new FakeFailure(422, {
                    error: "an earlier review is unfinished",
                    refusal: { kind: "operationUnfinished" },
                })
            },
        })
        const mounted = await mountReady()
        try {
            await fire(submitButton(mounted.container), "onClick", {})
            await settle()
            expect(confirmationOf(mounted.container)).toBeUndefined()
            expect(notices(mounted.container)).toEqual(["An earlier review is still unfinished."])
            expect(browser.commands()).toEqual(["prepare_review_submission"])
            expect(submitButton(mounted.container).textContent).toBe("Submit review")
        } finally {
            await mounted.unmount()
            browser.uninstall()
        }
    })

    test("a revision conflict at prepare adopts the draft the refusal carries", async () => {
        const theirs = draft({ revision: 6, summary: "theirs" })
        const resolved: ReviewDraft[] = []
        const browser = installBrowser({
            prepare_review_submission: () => {
                throw new FakeFailure(422, {
                    error: "the draft changed since it was read",
                    refusal: { kind: "staleRevision", current: theirs },
                })
            },
        })
        const mounted = await mountReady({
            resolveConflict: (current) => {
                resolved.push(current)
                return Promise.resolve(actionState({ draft: theirs }))
            },
        })
        try {
            await fire(submitButton(mounted.container), "onClick", {})
            await settle()
            expect(confirmationOf(mounted.container)).toBeUndefined()
            expect(resolved).toEqual([theirs])
            expect(valueOf(textareaOf(mounted.container))).toBe("theirs")
            expect(notices(mounted.container)[0]).toContain("Another window changed this review.")
            expect(browser.commands()).toEqual(["prepare_review_submission"])
        } finally {
            await mounted.unmount()
            browser.uninstall()
        }
    })

    test("a refusal at confirm is worded and the confirmation closes", async () => {
        const browser = installBrowser({
            prepare_review_submission: () => REQUEST,
            confirm_review_submission: () => {
                throw new FakeFailure(422, {
                    error: "the credential changed",
                    refusal: { kind: "blocked", reason: "credentialChanged" },
                })
            },
        })
        const mounted = await mountReady()
        try {
            const question = await ask(mounted.container)
            await fire(buttonNamed(question, "Submit review"), "onClick", {})
            await settle()
            expect(confirmationOf(mounted.container)).toBeUndefined()
            expect(notices(mounted.container)).toEqual([
                "The credential changed since this review was started.",
            ])
            // The freeze was taken by the confirm, so there is none to cancel.
            expect(browser.commands()).toEqual([
                "prepare_review_submission",
                "confirm_review_submission",
            ])
            expect(submitButton(mounted.container).textContent).toBe("Submit review")
        } finally {
            await mounted.unmount()
            browser.uninstall()
        }
    })

    test("a confirmation the server no longer holds says so and sends nothing more", async () => {
        const browser = installBrowser({
            prepare_review_submission: () => REQUEST,
            confirm_review_submission: () => {
                throw new FakeFailure(422, { error: NO_LONGER_OPEN })
            },
        })
        const mounted = await mountReady()
        try {
            const question = await ask(mounted.container)
            await fire(buttonNamed(question, "Submit review"), "onClick", {})
            await settle()
            expect(confirmationOf(mounted.container)).toBeUndefined()
            expect(notices(mounted.container)).toHaveLength(1)
            expect(notices(mounted.container)[0]).toContain(NO_LONGER_OPEN)
            expect(mounted.counts.reloads).toBe(0)
            expect(browser.commands()).toEqual([
                "prepare_review_submission",
                "confirm_review_submission",
            ])
        } finally {
            await mounted.unmount()
            browser.uninstall()
        }
    })

    test("a view that goes away with its question open declines it", async () => {
        const browser = installBrowser({ prepare_review_submission: () => REQUEST })
        const mounted = await mountReady()
        try {
            await ask(mounted.container)
        } finally {
            await mounted.unmount()
        }
        try {
            await settle()
            expect(browser.sent.slice(1)).toEqual([
                { command: "cancel_review_submission", args: { id: REQUEST.id } },
            ])
            expect(mounted.counts.reloads).toBe(0)
        } finally {
            browser.uninstall()
        }
    })

    test("the form holds still from the click on Submit, before the question can open", async () => {
        let answer!: (request: typeof REQUEST) => void
        const browser = installBrowser({
            prepare_review_submission: () =>
                new Promise<typeof REQUEST>((resolve) => {
                    answer = resolve
                }),
        })
        const mounted = await mountReady()
        try {
            await fire(submitButton(mounted.container), "onClick", {})
            await settle()
            // The freeze is being made: nothing typed now could be in it.
            expect(browser.commands()).toEqual(["prepare_review_submission"])
            expect(confirmationOf(mounted.container)).toBeUndefined()
            expect(submitButton(mounted.container).textContent).toBe("Submitting…")
            expect(textareaOf(mounted.container).hasAttribute("disabled")).toBe(true)
            expect(radioNamed(mounted.container, "Comment")).toBeUndefined()
            expect(buttonNamed(mounted.container, "Start over").hasAttribute("disabled")).toBe(true)

            await act(async () => answer(REQUEST))
            await settle()
            const question = confirmationOf(mounted.container)!
            await fire(buttonNamed(question, "Cancel"), "onClick", {})
            await settle()
            expect(textareaOf(mounted.container).hasAttribute("disabled")).toBe(false)
            expect(radioNamed(mounted.container, "Comment")).toBeDefined()
            expect(buttonNamed(mounted.container, "Start over").hasAttribute("disabled")).toBe(false)
        } finally {
            await mounted.unmount()
            browser.uninstall()
        }
    })

    // Where focus goes when the question closes. A disabled or absent Submit
    // button cannot hold it, and would drop it on the page.
    const BLOCKED = () =>
        actions(
            actionState({
                draft: draft({ revision: 5, summary: "Ready" }),
                blockedReason: "credentialChanged",
            }),
        )

    function composerOf(container: FakeElement): FakeElement {
        return byClass(container, "pull-request-composer")[0]!
    }

    test("a question that closes on a disabled Submit hands focus to the composer", async () => {
        let finish!: () => void
        const browser = installBrowser({
            prepare_review_submission: () => REQUEST,
            confirm_review_submission: () =>
                new Promise<null>((resolve) => {
                    finish = () => resolve(null)
                }),
        })
        const mounted = await mountReady()
        try {
            expect(composerOf(mounted.container).getAttribute("tabindex")).toBe("-1")
            const question = await ask(mounted.container)
            await fire(buttonNamed(question, "Submit review"), "onClick", {})
            await settle()
            // The submission's own invalidation re-reads the state while the
            // confirm is still in flight: the draft can no longer be edited.
            await mounted.rerender(BLOCKED())
            await act(async () => finish())
            await settle()
            expect(confirmationOf(mounted.container)).toBeUndefined()
            expect(submitButton(mounted.container).hasAttribute("disabled")).toBe(true)
            expect(dom.document.activeElement).toBe(composerOf(mounted.container))
        } finally {
            await mounted.unmount()
            browser.uninstall()
        }
    })

    test("a Submit that took focus back and is then disabled hands it on to the composer", async () => {
        const browser = installBrowser({ prepare_review_submission: () => REQUEST })
        const mounted = await mountReady()
        try {
            const question = await ask(mounted.container)
            await fire(buttonNamed(question, "Cancel"), "onClick", {})
            await settle()
            expect(dom.document.activeElement).toBe(submitButton(mounted.container))
            // A re-read lands a moment later and blocks the draft.
            await mounted.rerender(BLOCKED())
            expect(submitButton(mounted.container).hasAttribute("disabled")).toBe(true)
            expect(dom.document.activeElement).toBe(composerOf(mounted.container))
        } finally {
            await mounted.unmount()
            browser.uninstall()
        }
    })

    test("a reviewer who has moved on from Submit keeps their place when it is disabled", async () => {
        const browser = installBrowser({ prepare_review_submission: () => REQUEST })
        const mounted = await mountReady()
        try {
            const question = await ask(mounted.container)
            await fire(buttonNamed(question, "Cancel"), "onClick", {})
            await settle()
            const submit = submitButton(mounted.container)
            expect(dom.document.activeElement).toBe(submit)
            await fire(submit, "onBlur", {})
            const field = textareaOf(mounted.container)
            field.focus()
            await mounted.rerender(BLOCKED())
            expect(dom.document.activeElement).toBe(field)
        } finally {
            await mounted.unmount()
            browser.uninstall()
        }
    })

    test("the desktop still asks through submit_review, and never in the page", async () => {
        let answer!: (outcome: string) => void
        const desktop = installDesktop({
            submit_review: () =>
                new Promise<string>((resolve) => {
                    answer = resolve
                }),
        })
        const mounted = await mountReady()
        try {
            await fire(submitButton(mounted.container), "onClick", {})
            await settle()
            // The operating system's dialog is open: the page shows no
            // question of its own, only a waiting Submit button. The dialog
            // is modal over the window, so the form is left as it was; only
            // the status actions wait, as they do in a browser tab.
            expect(confirmationOf(mounted.container)).toBeUndefined()
            expect(submitButton(mounted.container).textContent).toBe("Submitting…")
            expect(textareaOf(mounted.container).hasAttribute("disabled")).toBe(false)
            expect(radioNamed(mounted.container, "Comment")).toBeDefined()
            expect(buttonNamed(mounted.container, "Start over").hasAttribute("disabled")).toBe(true)
            await act(async () => answer("accepted"))
            await settle()
            expect(desktop.sent).toEqual([
                { command: "submit_review", args: { reference: REFERENCE, expectedRevision: 5 } },
            ])
            expect(mounted.counts.reloads).toBe(1)
            expect(confirmationOf(mounted.container)).toBeUndefined()
        } finally {
            await mounted.unmount()
            desktop.uninstall()
        }
    })
})
