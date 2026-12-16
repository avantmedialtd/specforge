import { afterAll, beforeAll, beforeEach, describe, expect, test } from "bun:test"
import { act, useEffect } from "react"
import { installFakeDom, type FakeDocument } from "../testing/fakeDom"
import { installFakeTransport, settle } from "../testing/fakeTransport"
import type { PullRequestActions } from "./usePullRequestActions"
import {
    useDraftItemsEditor,
    useReviewDraftEditor,
    type DraftItemsEditor,
    type ReviewDraftEditor,
} from "./useReviewDraftEditor"
import { MAX_BODY_BYTES, MAX_DRAFT_ITEMS } from "../reviewActions"
import type {
    DraftItem,
    DraftItemInput,
    OperationPhase,
    PlacedInlineItem,
    PlacedReplyItem,
    PullRequestReference,
    ReviewActionState,
    ReviewCapability,
    ReviewDecision,
    ReviewDraft,
    ReviewOperationState,
    ReviewThread,
    UnplacedInlineItem,
    UnplacedReplyItem,
} from "../types"

// `pull-request-actions`: *Draft Items and Decisions Are Explicit and Valid*,
// *Stale Commit Recovery Never Remaps an Inline Comment*. One draft editor's
// whole-list writes: create, add, edit, move/convert, delete, bounds and
// conflicts. The native shell is faked at Tauri's `invoke` boundary, so the
// real API wrappers and the real hook take part.

const REFERENCE: PullRequestReference = {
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

function draft(items: DraftItem[] = [], overrides: Partial<ReviewDraft> = {}): ReviewDraft {
    return {
        id: "draft-1",
        reference: REFERENCE,
        revision: 1,
        basis: { head: "head1", base: "base1" },
        decision: "comment",
        summary: "",
        items,
        ...overrides,
    }
}

function state(
    current: ReviewDraft | null,
    overrides: Partial<ReviewActionState> = {},
): ReviewActionState {
    return {
        reference: REFERENCE,
        draft: current,
        capabilities: CAPABILITIES,
        blockedReason: null,
        operation: null,
        staleBasis: false,
        ...overrides,
    }
}

function actions(
    current: ReviewActionState | null,
    overrides: Partial<PullRequestActions> = {},
): PullRequestActions {
    return {
        state: current,
        error: null,
        reload: () => Promise.resolve(current),
        resolveConflict: () => Promise.resolve(current),
        ...overrides,
    }
}

function placedInline(
    id: string,
    body: string,
    path = "src/a.ts",
    side: "old" | "new" = "new",
    line = 22,
): PlacedInlineItem {
    return { kind: "placedInline", id, body, path, side, line }
}

function unplacedInline(
    id: string,
    body: string,
    path = "src/old.ts",
    side: "old" | "new" = "new",
    line = 22,
): UnplacedInlineItem {
    return {
        kind: "unplacedInline",
        id,
        body,
        path,
        side,
        line,
        basis: { head: "old-head", base: "old-base" },
    }
}

function placedReply(id: string, body: string, target: string): PlacedReplyItem {
    return { kind: "placedReply", id, body, target }
}

function unplacedReply(id: string, body: string, target: string): UnplacedReplyItem {
    return { kind: "unplacedReply", id, body, target }
}

function thread(overrides: Partial<ReviewThread> = {}): ReviewThread {
    return {
        id: "t1",
        path: "src/a.ts",
        side: "new",
        line: 22,
        startSide: null,
        startLine: null,
        originalLine: null,
        originalStartLine: null,
        resolved: false,
        outdated: false,
        replyable: true,
        comments: [],
        ...overrides,
    }
}

/// The operation a state read shows after a submission's run.
function operation(phase: OperationPhase): ReviewOperationState {
    return {
        id: "operation-1",
        phase,
        ledger: [],
        partial: phase === "submitted" ? null : { succeeded: [], unresolved: [], failed: [] },
        receipt: phase === "submitted"
            ? { reviewId: null, decision: "approve", remainingPendingReview: null }
            : null,
    }
}

// -------------------------------------------------------------------------
// The native shell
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
})

interface Sent {
    command: string
    args: Record<string, unknown>
}

interface Desktop {
    sent: Sent[]
    calls: (command: string) => Sent[]
    uninstall: () => void
}

function installDesktop(
    answers: Record<string, (args: Record<string, unknown>) => unknown>,
): Desktop {
    const host = g.window as Record<string, unknown>
    const sent: Sent[] = []
    host.__TAURI_INTERNALS__ = {
        invoke: (command: string, args?: Record<string, unknown>) => {
            sent.push({ command, args: args ?? {} })
            const answer = answers[command]
            if (!answer) { return Promise.resolve(undefined) }
            try {
                return Promise.resolve(answer(args ?? {}))
            } catch (err) {
                return Promise.reject(err)
            }
        },
    }
    return {
        sent,
        calls: (command) => sent.filter((call) => call.command === command),
        uninstall() {
            delete host.__TAURI_INTERNALS__
        },
    }
}

let nextId = 0

function materialize(input: DraftItemInput): DraftItem {
    if (input.kind === "carried") { return input.item }
    nextId += 1
    if (input.kind === "newInline") {
        return {
            kind: "placedInline",
            id: `new-${nextId}`,
            body: input.body,
            path: input.path,
            side: input.side,
            line: input.line,
        }
    }
    return {
        kind: "placedReply",
        id: `new-${nextId}`,
        body: input.body,
        target: input.target,
    }
}

/// What the service stores for one whole-list edit, built from the request.
function stored(args: Record<string, unknown>): ReviewDraft {
    return draft((args.items as DraftItemInput[]).map(materialize), {
        revision: Number(args.expectedRevision) + 1,
        decision: args.decision as ReviewDecision,
        summary: typeof args.summary === "string" ? args.summary : "",
    })
}

function Harness({
    current,
    onEditor,
}: {
    current: PullRequestActions
    onEditor: (editor: ReviewDraftEditor) => void
}) {
    const editor = useReviewDraftEditor(REFERENCE, current)
    useEffect(() => onEditor(editor))
    return null
}

/// Mounts the editor; `onEach` sees it after every render that commits.
async function mount(current: PullRequestActions, onEach?: (editor: ReviewDraftEditor) => void) {
    let latest: ReviewDraftEditor | null = null
    const onEditor = (editor: ReviewDraftEditor) => {
        latest = editor
        onEach?.(editor)
    }
    const container = dom.document.createElement("div")
    const root = createRoot(container as unknown as Element)
    await act(async () => root.render(<Harness current={current} onEditor={onEditor} />))
    return {
        get(): ReviewDraftEditor {
            if (!latest) { throw new Error("the editor did not mount") }
            return latest
        },
        async unmount() {
            await act(async () => root.unmount())
        },
    }
}

async function run<T>(work: () => Promise<T>): Promise<T> {
    let result!: T
    await act(async () => {
        result = await work()
    })
    return result
}

describe("the shared draft editor writes one whole list at a time", () => {
    test("adding an inline comment carries the draft and appends one newInline item", async () => {
        const existing = placedInline("i1", "Kept")
        const desktop = installDesktop({ edit_review_draft: stored })
        const mounted = await mount(
            actions(state(draft([existing], { revision: 3, summary: "Summary" }))),
        )
        try {
            const added = await run(() =>
                mounted.get().addInline(
                    { path: "src/a.ts", side: "new", line: 22 },
                    "New comment",
                ),
            )
            expect(added).toBe(true)
            expect(desktop.calls("create_review_draft")).toHaveLength(0)
            expect(desktop.calls("edit_review_draft")[0]?.args).toEqual({
                reference: REFERENCE,
                expectedRevision: 3,
                decision: "comment",
                summary: "Summary",
                items: [
                    { kind: "carried", item: existing },
                    {
                        kind: "newInline",
                        body: "New comment",
                        path: "src/a.ts",
                        side: "new",
                        line: 22,
                    },
                ],
            })
        } finally {
            await mounted.unmount()
            desktop.uninstall()
        }
    })

    test("adding an inline comment creates the draft first when none exists", async () => {
        const created = draft([], { revision: 1 })
        const desktop = installDesktop({
            create_review_draft: () => created,
            edit_review_draft: stored,
        })
        const mounted = await mount(actions(state(null)))
        try {
            const added = await run(() =>
                mounted.get().addInline(
                    { path: "src/a.ts", side: "old", line: 21 },
                    "On the removed line",
                ),
            )
            expect(added).toBe(true)
            expect(desktop.calls("create_review_draft")).toHaveLength(1)
            expect(desktop.calls("edit_review_draft")[0]?.args).toEqual({
                reference: REFERENCE,
                expectedRevision: 1,
                decision: "comment",
                summary: null,
                items: [
                    {
                        kind: "newInline",
                        body: "On the removed line",
                        path: "src/a.ts",
                        side: "old",
                        line: 21,
                    },
                ],
            })
        } finally {
            await mounted.unmount()
            desktop.uninstall()
        }
    })

    test("a reply requires a replyable thread and writes a newReply target", async () => {
        const target = thread({ id: "t1", replyable: true })
        const desktop = installDesktop({ edit_review_draft: stored })
        const mounted = await mount(actions(state(draft())))
        try {
            const added = await run(() => mounted.get().addReply(target, "A reply"))
            expect(added).toBe(true)
            expect(desktop.calls("edit_review_draft")[0]?.args.items).toEqual([
                { kind: "newReply", body: "A reply", target: "t1" },
            ])

            desktop.sent.length = 0
            const refused = await run(() =>
                mounted.get().addReply(thread({ id: "t2", replyable: false }), "No"),
            )
            expect(refused).toBe(false)
            expect(desktop.sent).toEqual([])
        } finally {
            await mounted.unmount()
            desktop.uninstall()
        }
    })

    test("moving an unplaced comment converts it by id to the chosen current line", async () => {
        const former = unplacedInline("u1", "Former prose")
        const desktop = installDesktop({ edit_review_draft: stored })
        const mounted = await mount(actions(state(draft([former]))))
        try {
            const moved = await run(() =>
                mounted.get().moveInline(former, {
                    path: "src/a.ts",
                    side: "old",
                    line: 21,
                }),
            )
            expect(moved).toBe(true)
            expect(desktop.calls("edit_review_draft")[0]?.args.items).toEqual([
                {
                    kind: "carried",
                    item: {
                        kind: "placedInline",
                        id: "u1",
                        body: "Former prose",
                        path: "src/a.ts",
                        side: "old",
                        line: 21,
                    },
                },
            ])
        } finally {
            await mounted.unmount()
            desktop.uninstall()
        }
    })

    test("moving a placed comment keeps its id and body and changes only its anchor", async () => {
        const placed = placedInline("p1", "Placed prose", "src/a.ts", "new", 22)
        const desktop = installDesktop({ edit_review_draft: stored })
        const mounted = await mount(actions(state(draft([placed]))))
        try {
            await run(() =>
                mounted.get().moveInline(placed, {
                    path: "src/a.ts",
                    side: "new",
                    line: 20,
                }),
            )
            expect(desktop.calls("edit_review_draft")[0]?.args.items).toEqual([
                {
                    kind: "carried",
                    item: {
                        kind: "placedInline",
                        id: "p1",
                        body: "Placed prose",
                        path: "src/a.ts",
                        side: "new",
                        line: 20,
                    },
                },
            ])
        } finally {
            await mounted.unmount()
            desktop.uninstall()
        }
    })

    test("moving an unplaced reply converts it by id to a replyable thread", async () => {
        const former = unplacedReply("u2", "Former reply", "gone-thread")
        const desktop = installDesktop({ edit_review_draft: stored })
        const mounted = await mount(actions(state(draft([former]))))
        try {
            const moved = await run(() =>
                mounted.get().moveReply(former, thread({ id: "t1", replyable: true })),
            )
            expect(moved).toBe(true)
            expect(desktop.calls("edit_review_draft")[0]?.args.items).toEqual([
                {
                    kind: "carried",
                    item: {
                        kind: "placedReply",
                        id: "u2",
                        body: "Former reply",
                        target: "t1",
                    },
                },
            ])

            desktop.sent.length = 0
            const refused = await run(() =>
                mounted.get().moveReply(former, thread({ id: "t2", replyable: false })),
            )
            expect(refused).toBe(false)
            expect(desktop.sent).toEqual([])
        } finally {
            await mounted.unmount()
            desktop.uninstall()
        }
    })

    test("editing and deleting write the whole remaining list", async () => {
        const first = placedInline("i1", "One")
        const second = placedReply("i2", "Two", "t1")
        const desktop = installDesktop({ edit_review_draft: stored })
        const mounted = await mount(actions(state(draft([first, second]))))
        try {
            const edited = await run(() => mounted.get().editItem(first, "Changed"))
            expect(edited).toBe(true)
            expect(desktop.calls("edit_review_draft")[0]?.args.items).toEqual([
                { kind: "carried", item: placedInline("i1", "Changed") },
                { kind: "carried", item: second },
            ])

            const removed = await run(() => mounted.get().removeItem(second))
            expect(removed).toBe(true)
            expect(desktop.calls("edit_review_draft")[1]?.args.items).toEqual([
                { kind: "carried", item: placedInline("i1", "Changed") },
            ])
        } finally {
            await mounted.unmount()
            desktop.uninstall()
        }
    })

    test("empty, whitespace-only and over-30-KiB bodies never reach the service", async () => {
        const desktop = installDesktop({ edit_review_draft: stored })
        const mounted = await mount(actions(state(draft())))
        try {
            expect(await run(() => mounted.get().addInline({ path: "src/a.ts", side: "new", line: 22 }, ""))).toBe(false)
            expect(await run(() => mounted.get().addInline({ path: "src/a.ts", side: "new", line: 22 }, "   \n"))).toBe(false)
            expect(
                await run(() =>
                    mounted.get().addInline(
                        { path: "src/a.ts", side: "new", line: 22 },
                        "x".repeat(MAX_BODY_BYTES + 1),
                    ),
                ),
            ).toBe(false)
            // Two bytes per character: under 30 Ki characters, over 30 KiB.
            const multibyte = "é".repeat(Math.floor(MAX_BODY_BYTES / 2) + 1)
            expect(
                await run(() =>
                    mounted.get().addInline(
                        { path: "src/a.ts", side: "new", line: 22 },
                        multibyte,
                    ),
                ),
            ).toBe(false)
            expect(desktop.sent).toEqual([])
        } finally {
            await mounted.unmount()
            desktop.uninstall()
        }
    })

    test("a draft holding 100 items refuses a 101st comment or reply without a write", async () => {
        const items = Array.from({ length: MAX_DRAFT_ITEMS }, (_, index) =>
            placedInline(`i${index}`, `Body ${index}`),
        )
        const desktop = installDesktop({ edit_review_draft: stored })
        const mounted = await mount(actions(state(draft(items))))
        try {
            expect(mounted.get().atItemLimit).toBe(true)
            expect(
                await run(() =>
                    mounted.get().addInline(
                        { path: "src/a.ts", side: "new", line: 22 },
                        "One more",
                    ),
                ),
            ).toBe(false)
            expect(
                await run(() => mounted.get().addReply(thread(), "One more")),
            ).toBe(false)
            expect(desktop.sent).toEqual([])
        } finally {
            await mounted.unmount()
            desktop.uninstall()
        }
    })

    test("a blocked or capability-less state refuses item writes without a command", async () => {
        const desktop = installDesktop({ edit_review_draft: stored })
        const blocked = await mount(
            actions(state(draft(), { blockedReason: "credentialChanged" })),
        )
        try {
            expect(blocked.get().editable).toBe(false)
            expect(blocked.get().canInline).toBe(false)
            expect(blocked.get().canReply).toBe(false)
            expect(
                await run(() =>
                    blocked.get().addInline({ path: "src/a.ts", side: "new", line: 22 }, "No"),
                ),
            ).toBe(false)
            expect(await run(() => blocked.get().addReply(thread(), "No"))).toBe(false)
            expect(desktop.sent).toEqual([])
        } finally {
            await blocked.unmount()
        }

        const unavailable = CAPABILITIES.map((capability) =>
            capability.name === "inlineComment" || capability.name === "reply"
                ? { ...capability, available: false, reason: "not offered" }
                : capability,
        )
        const limited = await mount(
            actions(state(draft(), { capabilities: unavailable })),
        )
        try {
            expect(limited.get().canInline).toBe(false)
            expect(limited.get().canReply).toBe(false)
            expect(
                await run(() =>
                    limited.get().addInline({ path: "src/a.ts", side: "new", line: 22 }, "No"),
                ),
            ).toBe(false)
            expect(await run(() => limited.get().addReply(thread(), "No"))).toBe(false)
            expect(desktop.sent).toEqual([])
        } finally {
            await limited.unmount()
            desktop.uninstall()
        }
    })

    test("placing starts only for an item the draft still holds", async () => {
        const former = unplacedInline("u1", "Former")
        const mounted = await mount(actions(state(draft([former]))))
        try {
            await act(async () => {
                mounted.get().beginPlacing({ kind: "inline", itemId: "missing" })
            })
            expect(mounted.get().placing).toBeNull()

            await act(async () => {
                mounted.get().beginPlacing({ kind: "inline", itemId: "u1" })
            })
            expect(mounted.get().placing).toEqual({ kind: "inline", itemId: "u1" })

            await act(async () => {
                mounted.get().cancelPlacing()
            })
            expect(mounted.get().placing).toBeNull()
        } finally {
            await mounted.unmount()
        }
    })

    test("a revision conflict adopts the authoritative draft and asks for the rest of the state", async () => {
        const mine = draft([placedInline("i1", "Mine")], { revision: 1, summary: "mine" })
        const theirs = draft([], { revision: 2, summary: "theirs" })
        const resolved: ReviewDraft[] = []
        const desktop = installDesktop({
            edit_review_draft: () => {
                throw { kind: "staleRevision", current: theirs }
            },
        })
        const mounted = await mount(
            actions(state(mine), {
                resolveConflict: (current) => {
                    resolved.push(current)
                    return Promise.resolve(state(theirs))
                },
            }),
        )
        try {
            const item = mine.items[0]!
            const edited = await run(() => mounted.get().editItem(item, "Changed"))
            expect(edited).toBe(false)
            expect(resolved).toEqual([theirs])
            expect(mounted.get().summary).toBe("theirs")
            expect(mounted.get().notice?.text).toContain(
                "Another window changed this review.",
            )
            expect(mounted.get().itemError?.text).toBe("Another window changed this review.")
        } finally {
            await mounted.unmount()
            desktop.uninstall()
        }
    })
})

// `pull-request-actions`: a browser tab confirms a submission in the page.
// The same hook against the fake web transport: no Tauri shell, so the
// submission goes through prepare, the editor's `confirmation` and the answer.
describe("the editor's confirmation, in a browser tab", () => {
    const REQUEST = { id: "freeze-1", text: "Submit this review?\nDecision: Approve" }

    function installBrowser(answers: Record<string, (args: Record<string, unknown>) => unknown> = {}) {
        const sent: Sent[] = []
        const transport = installFakeTransport((command, args) => {
            sent.push({ command, args })
            if (command === "prepare_review_submission") { return REQUEST }
            return answers[command]?.(args) ?? null
        })
        return { sent, commands: () => sent.map((call) => call.command), uninstall: transport.uninstall }
    }

    test("publishes the words without the freeze's id, and holds submitting until answered", async () => {
        const browser = installBrowser()
        const mounted = await mount(actions(state(draft([], { revision: 4, decision: "approve" }))))
        try {
            expect(mounted.get().confirmation).toBeNull()
            // With no question open an answer answers nothing.
            await act(async () => mounted.get().answerConfirmation(true))
            await settle()
            expect(browser.sent).toEqual([])

            await act(async () => { void mounted.get().submit() })
            await settle()
            expect(browser.sent).toEqual([
                {
                    command: "prepare_review_submission",
                    args: { reference: REFERENCE, expectedRevision: 4 },
                },
            ])
            expect(mounted.get().confirmation).toEqual({ text: REQUEST.text })
            expect(mounted.get().submitting).toBe(true)

            await act(async () => mounted.get().answerConfirmation(true))
            await settle()
            expect(browser.sent[1]).toEqual({
                command: "confirm_review_submission",
                args: { id: REQUEST.id },
            })
            expect(mounted.get().confirmation).toBeNull()
            expect(mounted.get().submitting).toBe(false)
        } finally {
            await mounted.unmount()
            browser.uninstall()
        }
    })

    test("while the question is open, a second Submit and every status action do nothing", async () => {
        const browser = installBrowser({
            start_review_draft_over: () => draft([], { id: "draft-2" }),
        })
        const mounted = await mount(
            actions(state(draft([], { revision: 4, decision: "approve" }), { staleBasis: true })),
        )
        try {
            await act(async () => { void mounted.get().submit() })
            await settle()
            await act(async () => { void mounted.get().submit() })
            expect(await run(() => mounted.get().startOver())).toBe(false)
            expect(await run(() => mounted.get().recover())).toBe(false)
            await settle()
            expect(browser.commands()).toEqual(["prepare_review_submission"])

            // Two answers in one turn: the first is the answer.
            await act(async () => {
                mounted.get().answerConfirmation(false)
                mounted.get().answerConfirmation(true)
            })
            await settle()
            expect(browser.commands()).toEqual([
                "prepare_review_submission",
                "cancel_review_submission",
            ])
            expect(mounted.get().submitting).toBe(false)

            // The queue is free again: the next action runs.
            expect(await run(() => mounted.get().startOver())).toBe(true)
            expect(browser.commands().at(-1)).toBe("start_review_draft_over")
        } finally {
            await mounted.unmount()
            browser.uninstall()
        }
    })

    // The sheet declines on closing. Closed while the submission is still
    // saving or preparing, there is no question yet to decline: the
    // submission is withdrawn instead, so none opens behind the closed sheet.
    test("a decline during the save freezes nothing, asks nothing, and frees the queue", async () => {
        let finishSave!: (saved: ReviewDraft) => void
        const sent: Sent[] = []
        const transport = installFakeTransport((command, args) => {
            sent.push({ command, args })
            if (command !== "edit_review_draft") { return null }
            if (sent.filter((call) => call.command === command).length > 1) { return stored(args) }
            return new Promise<ReviewDraft>((resolve) => {
                finishSave = resolve
            })
        })
        const commands = () => sent.map((call) => call.command)
        const asked: unknown[] = []
        const mounted = await mount(
            actions(state(draft([], { revision: 4, decision: "approve" }))),
            (editor) => {
                if (editor.confirmation) { asked.push(editor.confirmation) }
            },
        )
        try {
            await act(async () => mounted.get().setSummary("Typed"))
            await act(async () => { void mounted.get().submit() })
            await settle()
            expect(commands()).toEqual(["edit_review_draft"])
            expect(mounted.get().submitting).toBe(true)
            expect(mounted.get().formLocked).toBe(true)

            await act(async () => mounted.get().answerConfirmation(false))
            await act(async () =>
                finishSave(draft([], { revision: 5, decision: "approve", summary: "Typed" })),
            )
            await settle()
            // The save landed, and that is all: no freeze was made, so there
            // is none to cancel.
            expect(commands()).toEqual(["edit_review_draft"])
            expect(asked).toEqual([])
            expect(mounted.get().confirmation).toBeNull()
            expect(mounted.get().submitting).toBe(false)
            expect(mounted.get().formLocked).toBe(false)

            // A later edit is not stuck behind the withdrawn submission.
            const added = await run(() =>
                mounted.get().addInline({ path: "src/a.ts", side: "new", line: 22 }, "After"),
            )
            expect(added).toBe(true)
            expect(commands()).toEqual(["edit_review_draft", "edit_review_draft"])
            expect(sent[1]!.args.expectedRevision).toBe(5)
        } finally {
            await mounted.unmount()
            transport.uninstall()
        }
    })

    test("a decline during the prepare drops the freeze it made, asks nothing, and frees the queue", async () => {
        let answerPrepare!: (request: typeof REQUEST) => void
        const sent: Sent[] = []
        const transport = installFakeTransport((command, args) => {
            sent.push({ command, args })
            if (command === "edit_review_draft") { return stored(args) }
            if (command !== "prepare_review_submission") { return null }
            if (sent.filter((call) => call.command === command).length > 1) { return REQUEST }
            return new Promise<typeof REQUEST>((resolve) => {
                answerPrepare = resolve
            })
        })
        const commands = () => sent.map((call) => call.command)
        const asked: unknown[] = []
        const mounted = await mount(
            actions(state(draft([], { revision: 4, decision: "approve" }))),
            (editor) => {
                if (editor.confirmation) { asked.push(editor.confirmation) }
            },
        )
        try {
            await act(async () => { void mounted.get().submit() })
            await settle()
            expect(commands()).toEqual(["prepare_review_submission"])

            await act(async () => mounted.get().answerConfirmation(false))
            // Still withdrawn, not answered: an accept now accepts nothing.
            await act(async () => mounted.get().answerConfirmation(true))
            expect(mounted.get().submitting).toBe(true)
            await act(async () => answerPrepare(REQUEST))
            await settle()
            expect(sent.slice(1)).toEqual([
                { command: "cancel_review_submission", args: { id: REQUEST.id } },
            ])
            expect(asked).toEqual([])
            expect(mounted.get().submitting).toBe(false)

            const added = await run(() =>
                mounted.get().addInline({ path: "src/a.ts", side: "new", line: 22 }, "After"),
            )
            expect(added).toBe(true)
            expect(commands().at(-1)).toBe("edit_review_draft")

            // The decline was that submission's alone: the next one asks.
            await act(async () => { void mounted.get().submit() })
            await settle()
            expect(commands().at(-1)).toBe("prepare_review_submission")
            expect(mounted.get().confirmation).toEqual({ text: REQUEST.text })
            await act(async () => mounted.get().answerConfirmation(false))
            await settle()
            expect(commands().at(-1)).toBe("cancel_review_submission")
            expect(mounted.get().submitting).toBe(false)
        } finally {
            await mounted.unmount()
            transport.uninstall()
        }
    })

    test("a view that unmounts during the save freezes nothing", async () => {
        let finishSave!: (saved: ReviewDraft) => void
        const sent: string[] = []
        const transport = installFakeTransport((command) => {
            sent.push(command)
            if (command !== "edit_review_draft") { return null }
            return new Promise<ReviewDraft>((resolve) => {
                finishSave = resolve
            })
        })
        const mounted = await mount(actions(state(draft([], { revision: 4, decision: "approve" }))))
        try {
            await act(async () => mounted.get().setSummary("Typed"))
            await act(async () => { void mounted.get().submit() })
            await settle()
            expect(sent).toEqual(["edit_review_draft"])
        } finally {
            await mounted.unmount()
        }
        try {
            await act(async () =>
                finishSave(draft([], { revision: 5, decision: "approve", summary: "Typed" })),
            )
            await settle()
            expect(sent).toEqual(["edit_review_draft"])
        } finally {
            transport.uninstall()
        }
    })

    test("answers false when the question is cancelled, and true once accepted and read submitted", async () => {
        const browser = installBrowser()
        const after = state(null, { operation: operation("submitted") })
        const mounted = await mount(
            actions(state(draft([], { revision: 4, decision: "approve" })), {
                reload: () => Promise.resolve(after),
            }),
        )
        try {
            let answer!: Promise<boolean>
            await act(async () => { answer = mounted.get().submit() })
            await settle()
            await act(async () => mounted.get().answerConfirmation(false))
            await settle()
            expect(await answer).toBe(false)

            await act(async () => { answer = mounted.get().submit() })
            await settle()
            await act(async () => mounted.get().answerConfirmation(true))
            await settle()
            expect(await answer).toBe(true)
            expect(browser.commands()).toEqual([
                "prepare_review_submission",
                "cancel_review_submission",
                "prepare_review_submission",
                "confirm_review_submission",
            ])
        } finally {
            await mounted.unmount()
            browser.uninstall()
        }
    })

    test("a view that unmounts before prepare answers shows no question and drops the freeze", async () => {
        let answer!: (request: typeof REQUEST) => void
        const sent: string[] = []
        const transport = installFakeTransport((command) => {
            sent.push(command)
            if (command !== "prepare_review_submission") { return null }
            return new Promise<typeof REQUEST>((resolve) => {
                answer = resolve
            })
        })
        const mounted = await mount(actions(state(draft([], { revision: 4, decision: "approve" }))))
        try {
            await act(async () => { void mounted.get().submit() })
            await settle()
            expect(sent).toEqual(["prepare_review_submission"])
        } finally {
            await mounted.unmount()
        }
        try {
            await act(async () => answer(REQUEST))
            await settle()
            expect(sent).toEqual(["prepare_review_submission", "cancel_review_submission"])
        } finally {
            transport.uninstall()
        }
    })
})

// `pr-review-workspace`: *A Submitted Review Closes Its Sheet*. What a
// desktop submission answers: whether the review ended submitted, read from
// the state after its run, since acceptance only means the run began.
describe("what a desktop submission answers", () => {
    const ready = draft([], { revision: 4, decision: "approve" })
    const submittedState = state(null, { operation: operation("submitted") })

    test("true once the state read after the run shows the review submitted", async () => {
        const desktop = installDesktop({ submit_review: () => "accepted" })
        const mounted = await mount(
            actions(state(ready), { reload: () => Promise.resolve(submittedState) }),
        )
        try {
            expect(await run(() => mounted.get().submit())).toBe(true)
            expect(desktop.sent).toEqual([
                { command: "submit_review", args: { reference: REFERENCE, expectedRevision: 4 } },
            ])
            expect(mounted.get().submitting).toBe(false)
        } finally {
            await mounted.unmount()
            desktop.uninstall()
        }
    })

    test("false for a run that stops paused, a refusal, and a draft that cannot be submitted", async () => {
        const desktop = installDesktop({ submit_review: () => "accepted" })
        const paused = await mount(
            actions(state(ready), {
                reload: () => Promise.resolve(state(ready, { operation: operation("paused") })),
            }),
        )
        try {
            expect(await run(() => paused.get().submit())).toBe(false)
        } finally {
            await paused.unmount()
            desktop.uninstall()
        }

        const refusing = installDesktop({
            submit_review: () => {
                throw { kind: "blocked", reason: "notListed" }
            },
        })
        const refused = await mount(
            actions(state(ready), { reload: () => Promise.resolve(submittedState) }),
        )
        try {
            expect(await run(() => refused.get().submit())).toBe(false)
            expect(refused.get().notice?.failed).toBe(true)
        } finally {
            await refused.unmount()
            refusing.uninstall()
        }

        const idle = installDesktop({ submit_review: () => "accepted" })
        const unplaced = await mount(
            actions(state(draft([unplacedInline("u1", "Where?")], { decision: "approve" }))),
        )
        try {
            expect(await run(() => unplaced.get().submit())).toBe(false)
            expect(idle.sent).toEqual([])
        } finally {
            await unplaced.unmount()
            idle.uninstall()
        }
    })

    test("a read another read supersedes asks the service once more, and a failed one answers false", async () => {
        const desktop = installDesktop({
            submit_review: () => "accepted",
            get_review_action_state: () => submittedState,
        })
        const superseded = await mount(
            actions(state(ready), { reload: () => Promise.resolve(null) }),
        )
        try {
            expect(await run(() => superseded.get().submit())).toBe(true)
            expect(desktop.calls("get_review_action_state")).toHaveLength(1)
        } finally {
            await superseded.unmount()
            desktop.uninstall()
        }

        const failing = installDesktop({
            submit_review: () => "accepted",
            get_review_action_state: () => {
                throw new Error("offline")
            },
        })
        const unread = await mount(actions(state(ready), { reload: () => Promise.resolve(null) }))
        try {
            expect(await run(() => unread.get().submit())).toBe(false)
            expect(failing.calls("get_review_action_state")).toHaveLength(1)
        } finally {
            await unread.unmount()
            failing.uninstall()
        }
    })
})

function ItemsHarness({
    current,
    onRender,
}: {
    current: PullRequestActions
    onRender: (editor: ReviewDraftEditor, items: DraftItemsEditor) => void
}) {
    const editor = useReviewDraftEditor(REFERENCE, current)
    const items = useDraftItemsEditor(editor)
    useEffect(() => onRender(editor, items))
    return null
}

describe("the diff's item half of the editor", () => {
    test("keeps its identity across a summary keystroke and still writes through", async () => {
        const existing = placedInline("i1", "Kept")
        const desktop = installDesktop({ edit_review_draft: stored })
        const renders: { editor: ReviewDraftEditor; items: DraftItemsEditor }[] = []
        const container = dom.document.createElement("div")
        const root = createRoot(container as unknown as Element)
        const current = actions(state(draft([existing], { revision: 3, summary: "Summary" })))
        await act(async () =>
            root.render(
                <ItemsHarness
                    current={current}
                    onRender={(editor, items) => {
                        renders.push({ editor, items })
                    }}
                />,
            ),
        )
        try {
            const before = renders.at(-1)!
            await act(async () => before.editor.setSummary("Summary, typed further"))
            const typed = renders.at(-1)!
            expect(typed.editor.summary).toBe("Summary, typed further")
            expect(typed.editor).not.toBe(before.editor)
            // Every line slot, item card and reply affordance reads this half,
            // so a keystroke must leave it as it was.
            expect(typed.items).toBe(before.items)

            // Item state still reaches it.
            await act(async () => typed.items.beginPlacing({ kind: "inline", itemId: "i1" }))
            const placing = renders.at(-1)!
            expect(placing.items).not.toBe(typed.items)
            expect(placing.items.placing).toEqual({ kind: "inline", itemId: "i1" })
            await act(async () => placing.items.cancelPlacing())

            // A callback held from the first render calls the latest editor.
            const added = await run(() =>
                before.items.addInline({ path: "src/a.ts", side: "new", line: 22 }, "New"),
            )
            expect(added).toBe(true)
            expect(desktop.calls("edit_review_draft")).toHaveLength(1)
        } finally {
            await act(async () => root.unmount())
            desktop.uninstall()
        }
    })
})

// `pull-request-actions`: *A Range Is Chosen on Its Lines*. The open comment's
// text lives in the editor while a gesture moves or re-ranges the comment.
describe("the open comment's text", () => {
    const A27 = { path: "src/a.ts", side: "new" as const, line: 27 }

    async function opened() {
        const desktop = installDesktop({ edit_review_draft: stored })
        const mounted = await mount(actions(state(draft([], { revision: 3 }))))
        await act(async () => mounted.get().beginComposing(A27))
        mounted.get().composingBody.current = "rename"
        return { desktop, mounted }
    }

    test("opening the comment already open changes nothing", async () => {
        const { desktop, mounted } = await opened()
        try {
            const before = mounted.get().composing
            await act(async () => mounted.get().beginComposing({ ...A27 }))
            expect(mounted.get().composing).toBe(before)
            expect(mounted.get().composingBody.current).toBe("rename")
        } finally {
            await mounted.unmount()
            desktop.uninstall()
        }
    })

    test("opening it again over a range on the same line re-ranges it and keeps its text", async () => {
        const { desktop, mounted } = await opened()
        try {
            await act(async () => mounted.get().beginComposing({ ...A27, startLine: 24 }))
            expect(mounted.get().composing).toEqual({ ...A27, startLine: 24 })
            expect(mounted.get().composingBody.current).toBe("rename")
        } finally {
            await mounted.unmount()
            desktop.uninstall()
        }
    })

    test("re-ranging it onto another line keeps its text", async () => {
        const { desktop, mounted } = await opened()
        try {
            await act(async () => mounted.get().rangeComposing({ ...A27, line: 30, startLine: 24 }))
            expect(mounted.get().composing).toEqual({ ...A27, line: 30, startLine: 24 })
            expect(mounted.get().composingBody.current).toBe("rename")
            // Another file's anchor is no re-range of this comment.
            await act(async () => mounted.get().rangeComposing({ ...A27, path: "src/b.ts" }))
            expect(mounted.get().composing).toEqual({ ...A27, line: 30, startLine: 24 })
        } finally {
            await mounted.unmount()
            desktop.uninstall()
        }
    })

    test("cancelling it empties its text", async () => {
        const { desktop, mounted } = await opened()
        try {
            await act(async () => mounted.get().cancelComposing())
            expect(mounted.get().composing).toBeNull()
            expect(mounted.get().composingBody.current).toBe("")
        } finally {
            await mounted.unmount()
            desktop.uninstall()
        }
    })

    test("adding it empties its text", async () => {
        const { desktop, mounted } = await opened()
        try {
            expect(await run(() => mounted.get().addInline(A27, "rename"))).toBe(true)
            expect(mounted.get().composingBody.current).toBe("")
        } finally {
            await mounted.unmount()
            desktop.uninstall()
        }
    })

    test("a comment on another line, side or file starts empty", async () => {
        for (const other of [{ ...A27, line: 28 }, { ...A27, side: "old" as const }, { ...A27, path: "src/b.ts" }]) {
            const { desktop, mounted } = await opened()
            try {
                await act(async () => mounted.get().beginComposing(other))
                expect(mounted.get().composing).toEqual(other)
                expect(mounted.get().composingBody.current).toBe("")
            } finally {
                await mounted.unmount()
                desktop.uninstall()
            }
        }
    })
})
