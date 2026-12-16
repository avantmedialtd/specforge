import { afterAll, beforeAll, beforeEach, expect, test } from "bun:test"
import { act, useState } from "react"
import {
    ReviewDraftEditorContext, type ReviewDraftEditor,
} from "../hooks/useReviewDraftEditor"
import { FakeElement, installFakeDom, type FakeDocument } from "../testing/fakeDom"
import type { DiffFile, PullRequestDetail, ReviewDraft, ReviewActionState, ReviewThread } from "../types"
import { PullRequestReviewSheet, sheetReplacedLines } from "./PullRequestReviewSheet"

const reference = { provider: "github" as const, owner: "acme", repo: "app", number: 7 }
const draft: ReviewDraft = {
    id: "draft-1", reference, revision: 1, basis: { head: "h", base: "b" },
    decision: "comment", summary: "Existing summary",
    items: [{ kind: "unplacedInline", id: "item-1", path: "removed.ts", side: "new",
        line: 2, body: "Keep this thought", basis: { head: "old", base: "b" } }],
}
const state: ReviewActionState = {
    reference, draft, blockedReason: null, operation: null, staleBasis: false,
    capabilities: [{ name: "comment", available: true, reason: null }],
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
beforeEach(() => {
    delete (g.window as Record<string, unknown>).__TAURI_INTERNALS__
})
function props(element: FakeElement): Record<string, unknown> {
    const key = Object.keys(element).find((key) => key.startsWith("__reactProps$"))!
    return (element as unknown as Record<string, Record<string, unknown>>)[key]
}
async function fire(element: FakeElement, name: string, event: unknown = {}) {
    await act(async () => {
        (props(element)[name] as (event: unknown) => void)(event)
    })
}
function button(root: FakeElement, label: string) {
    const found = root.findAll("button").find((element) => element.textContent.includes(label))
    if (!found) { throw Error(`Missing button: ${label}`) }
    return found
}
function baseEditor(): ReviewDraftEditor {
    return {
        state, draft, error: null, reload: async () => state,
        summary: draft.summary, decision: "comment", setSummary() {}, setDecision() {}, saveForm() {},
        notice: null, saving: false, submitting: false, submit: async () => false,
        confirmation: null, answerConfirmation() {}, formLocked: false, editable: true,
        canInline: true, canReply: true, inlineUnavailable: null, replyUnavailable: null, atItemLimit: false,
        placing: null, beginPlacing() {}, cancelPlacing() {}, composing: null,
        beginComposing() {}, rangeComposing() {}, composingBody: { current: "" }, cancelComposing() {}, itemBusy: null, itemError: null,
        addInline: async () => true, addReply: async () => true, editItem: async () => true,
        removeItem: async () => true, moveInline: async () => true, moveReply: async () => true,
        actionBusy: null, recover: async () => true, startOver: async () => true,
        resume: async () => true, abandon: async () => true,
    }
}

test("the browser skin renders the review sheet control and opens the same sheet", async () => {
    // No Tauri internals: this is a browser tab.
    const container = dom.document.createElement("div")
    const root = createRoot(container as unknown as Element)
    try {
        await act(async () => root.render(
            <ReviewDraftEditorContext.Provider value={baseEditor()}>
                <PullRequestReviewSheet reference={reference} detail={null} progress={null} onJump={() => {}} />
            </ReviewDraftEditorContext.Provider>,
        ))
        expect(dom.document.body.findAll("dialog")).toHaveLength(0)
        await fire(button(container, "Finish review (1)"), "onClick")
        const dialog = dom.document.body.findAll("dialog")[0]!
        expect(dialog.open).toBe(true)
        expect(dialog.findAll("textarea")[0]!.value).toBe(draft.summary)
        expect(button(dialog, "Submit review")).toBeDefined()
        expect(dialog.textContent).toContain("Needs placement")
    } finally {
        await act(async () => root.unmount())
    }
})

test("a view with no draft editor above it renders no review sheet control", async () => {
    const container = dom.document.createElement("div")
    const root = createRoot(container as unknown as Element)
    try {
        await act(async () => root.render(
            <PullRequestReviewSheet reference={reference} detail={null} progress={null} onJump={() => {}} />,
        ))
        expect(container.findAll("button")).toHaveLength(0)
        expect(dom.document.body.findAll("dialog")).toHaveLength(0)
    } finally {
        await act(async () => root.unmount())
    }
})

test("the sheet shows an open confirmation in place of Submit, and closing it declines", async () => {
    const answers: boolean[] = []
    const clean = { ...draft, items: [] }
    const container = dom.document.createElement("div")
    const root = createRoot(container as unknown as Element)
    try {
        const editor: ReviewDraftEditor = {
            ...baseEditor(), draft: clean, state: { ...state, draft: clean }, submitting: true,
            formLocked: true,
            confirmation: { text: "Submit this review to GitHub?\nDecision: Comment" },
            answerConfirmation: (accept) => { answers.push(accept) },
        }
        await act(async () => root.render(
            <ReviewDraftEditorContext.Provider value={editor}>
                <PullRequestReviewSheet reference={reference} detail={null} progress={null} onJump={() => {}} />
            </ReviewDraftEditorContext.Provider>,
        ))
        await fire(button(container, "Finish review"), "onClick")
        const dialog = dom.document.body.findAll("dialog")[0]!
        const question = dialog.findAll("div").find((element) => element.getAttribute("role") === "alertdialog")!
        expect(question.getAttribute("aria-label")).toBe("Submit review")
        expect(question.textContent).toContain("Submit this review to GitHub?\nDecision: Comment")
        expect(dialog.findAll("button").filter((element) => element.textContent === "Submit review")).toHaveLength(1)
        expect(dom.document.activeElement).toBe(button(question, "Cancel"))
        await fire(button(dialog, "Close"), "onClick")
        expect(answers).toEqual([false])
        expect(dom.document.body.findAll("dialog")).toHaveLength(0)
    } finally {
        await act(async () => root.unmount())
    }
})

test("dismissal saves the shared editor and retains failed edits", async () => {
    ;(g.window as Record<string, unknown>).__TAURI_INTERNALS__ = {}
    let saves = 0
    let submissions = 0
    const container = dom.document.createElement("div")
    const root = createRoot(container as unknown as Element)
    function Host() {
        const [summary, setSummary] = useState(draft.summary)
        const [notice, setNotice] = useState<ReviewDraftEditor["notice"]>(null)
        const editor = {
            ...baseEditor(), summary, setSummary, notice,
            saveForm: () => { saves++; setNotice({ text: "Couldn't save — offline", failed: true }) },
            submit: async () => { submissions++; return false },
        }
        return <ReviewDraftEditorContext.Provider value={editor}>
            <PullRequestReviewSheet reference={reference} detail={null} progress={null} onJump={() => {}} />
        </ReviewDraftEditorContext.Provider>
    }
    try {
        await act(async () => root.render(<Host />))
        expect(dom.document.body.findAll("dialog")).toHaveLength(0)
        await fire(button(container, "Finish review (1)"), "onClick")
        const dialog = dom.document.body.findAll("dialog")[0]!
        expect(dialog.open).toBe(true)
        expect(dialog.getAttribute("aria-labelledby")).toBe("pr-review-sheet-title")
        expect(dialog.findAll("textarea")[0]!.value).toBe(draft.summary)
        await fire(dialog.findAll("textarea")[0]!, "onChange", { currentTarget: { value: "Unsaved thought" } })
        await fire(button(dialog, "Close"), "onClick")
        expect(saves).toBe(1)
        expect(dom.document.body.findAll("dialog")).toHaveLength(0)
        expect(container.textContent).toContain("Save needs attention")
        await fire(button(container, "Finish review"), "onClick")
        const reopened = dom.document.body.findAll("dialog")[0]!
        expect(reopened.findAll("textarea")[0]!.value).toBe("Unsaved thought")
        expect(submissions).toBe(0) // An unplaced item still blocks eligibility.
        expect(button(reopened, "Submit review").hasAttribute("disabled")).toBe(true)
        await fire(reopened, "onKeyDown", { key: "Escape", preventDefault() {}, stopPropagation() {} })
        expect(saves).toBe(2)
    } finally {
        await act(async () => root.unmount())
        delete (g.window as Record<string, unknown>).__TAURI_INTERNALS__
    }
})

test("eligible submission delegates to the existing editor confirmation path", async () => {
    ;(g.window as Record<string, unknown>).__TAURI_INTERNALS__ = {}
    const container = dom.document.createElement("div")
    const root = createRoot(container as unknown as Element)
    const clean = { ...draft, items: [] }
    let submissions = 0
    try {
        const editor = { ...baseEditor(), draft: clean, state: { ...state, draft: clean },
            submit: async () => { submissions++; return false } }
        await act(async () => root.render(
            <ReviewDraftEditorContext.Provider value={editor}>
                <PullRequestReviewSheet reference={reference} detail={null} progress={null} onJump={() => {}} />
            </ReviewDraftEditorContext.Provider>,
        ))
        await fire(button(container, "Finish review"), "onClick")
        const dialog = dom.document.body.findAll("dialog")[0]!
        expect(button(dialog, "Submit review").hasAttribute("disabled")).toBe(false)
        await fire(button(dialog, "Submit review"), "onClick")
        expect(submissions).toBe(1)
    } finally {
        await act(async () => root.unmount())
        delete (g.window as Record<string, unknown>).__TAURI_INTERNALS__
    }
})

// `pr-review-workspace`: *A Submitted Review Closes Its Sheet*.
function status(root: FakeElement) {
    const found = root.findAll("span").find((element) => element.getAttribute("role") === "status")
    if (!found) { throw Error("Missing status region") }
    return found
}

test("a submitted review closes the sheet, returns focus to Finish review and announces the review", async () => {
    ;(g.window as Record<string, unknown>).__TAURI_INTERNALS__ = {}
    const container = dom.document.createElement("div")
    const root = createRoot(container as unknown as Element)
    const clean = { ...draft, items: [] }
    let saves = 0
    let declines = 0
    try {
        const editor: ReviewDraftEditor = {
            ...baseEditor(), draft: clean,
            state: {
                ...state, draft: clean,
                operation: { id: "operation-1", phase: "submitted", ledger: [], partial: null,
                    receipt: { reviewId: null, decision: "approve", remainingPendingReview: null } },
            },
            submit: async () => true,
            saveForm: () => { saves++ },
            answerConfirmation: () => { declines++ },
        }
        await act(async () => root.render(
            <ReviewDraftEditorContext.Provider value={editor}>
                <PullRequestReviewSheet reference={reference} detail={null} progress={null} onJump={() => {}} />
            </ReviewDraftEditorContext.Provider>,
        ))
        const trigger = button(container, "Finish review")
        await fire(trigger, "onClick")
        expect(status(container).textContent).toBe("")
        await fire(button(dom.document.body.findAll("dialog")[0]!, "Submit review"), "onClick")
        await act(async () => { await Promise.resolve() })
        expect(dom.document.body.findAll("dialog")).toHaveLength(0)
        expect(dom.document.activeElement).toBe(trigger)
        expect(status(container).textContent).toBe("Review submitted: Approve.")
        // The submission saved the draft and asked its question already.
        expect(saves).toBe(0)
        expect(declines).toBe(0)

        // Opening again ends the announcement, and a plain close says nothing.
        await fire(trigger, "onClick")
        expect(status(container).textContent).toBe("")
        await fire(button(dom.document.body.findAll("dialog")[0]!, "Close"), "onClick")
        expect(status(container).textContent).toBe("")
    } finally {
        await act(async () => root.unmount())
        delete (g.window as Record<string, unknown>).__TAURI_INTERNALS__
    }
})

test("a submission that does not end submitted keeps the sheet open", async () => {
    ;(g.window as Record<string, unknown>).__TAURI_INTERNALS__ = {}
    const container = dom.document.createElement("div")
    const root = createRoot(container as unknown as Element)
    const clean = { ...draft, items: [] }
    let submissions = 0
    try {
        const editor = { ...baseEditor(), draft: clean, state: { ...state, draft: clean },
            submit: async () => { submissions++; return false } }
        await act(async () => root.render(
            <ReviewDraftEditorContext.Provider value={editor}>
                <PullRequestReviewSheet reference={reference} detail={null} progress={null} onJump={() => {}} />
            </ReviewDraftEditorContext.Provider>,
        ))
        await fire(button(container, "Finish review"), "onClick")
        await fire(button(dom.document.body.findAll("dialog")[0]!, "Submit review"), "onClick")
        await act(async () => { await Promise.resolve() })
        expect(submissions).toBe(1)
        expect(dom.document.body.findAll("dialog")).toHaveLength(1)
        expect(dom.document.body.findAll("dialog")[0]!.open).toBe(true)
        expect(status(container).textContent).toBe("")
    } finally {
        await act(async () => root.unmount())
        delete (g.window as Record<string, unknown>).__TAURI_INTERNALS__
    }
})

test("unplaced item navigation closes the sheet and preserves the explicit placement destination", async () => {
    ;(g.window as Record<string, unknown>).__TAURI_INTERNALS__ = {}
    const jumps: unknown[] = []
    const container = dom.document.createElement("div")
    const root = createRoot(container as unknown as Element)
    let saves = 0
    try {
        await act(async () => root.render(
            <ReviewDraftEditorContext.Provider value={{ ...baseEditor(), saveForm: () => { saves++ } }}>
                <PullRequestReviewSheet reference={reference} detail={null} progress={null} onJump={(jump) => jumps.push(jump)} />
            </ReviewDraftEditorContext.Provider>,
        ))
        await fire(button(container, "Finish review"), "onClick")
        await fire(button(dom.document.body, "Choose placement"), "onClick")
        expect(jumps).toEqual([{ kind: "draft", id: "item-1", path: "removed.ts" }])
        expect(saves).toBe(1)
        expect(dom.document.body.findAll("dialog")).toHaveLength(0)
    } finally {
        await act(async () => root.unmount())
        delete (g.window as Record<string, unknown>).__TAURI_INTERNALS__
    }
})

test("Tab wraps between actual tab stops, excluding unselected roving radio choices", async () => {
    ;(g.window as Record<string, unknown>).__TAURI_INTERNALS__ = {}
    const container = dom.document.createElement("div")
    const root = createRoot(container as unknown as Element)
    try {
        await act(async () => root.render(
            <ReviewDraftEditorContext.Provider value={baseEditor()}>
                <PullRequestReviewSheet reference={reference} detail={null} progress={null} onJump={() => {}} />
            </ReviewDraftEditorContext.Provider>,
        ))
        await fire(button(container, "Finish review"), "onClick")
        const dialog = dom.document.body.findAll("dialog")[0]!
        const first = Object.assign(dom.document.createElement("button"), { tabIndex: 0, getClientRects: () => [1] })
        const last = Object.assign(dom.document.createElement("button"), { tabIndex: 0, getClientRects: () => [1] })
        const radio = Object.assign(dom.document.createElement("button"), { tabIndex: -1, getClientRects: () => [1] })
        const currentTarget = { querySelectorAll: () => [first, last, radio] }
        let prevented = 0
        last.focus()
        await fire(dialog, "onKeyDown", {
            key: "Tab", currentTarget, preventDefault() { prevented++ },
        })
        expect(dom.document.activeElement).toBe(first)
        await fire(dialog, "onKeyDown", {
            key: "Tab", shiftKey: true, currentTarget, preventDefault() { prevented++ },
        })
        expect(dom.document.activeElement).toBe(last)
        expect(prevented).toBe(2)
    } finally {
        await act(async () => root.unmount())
        delete (g.window as Record<string, unknown>).__TAURI_INTERNALS__
    }
})

// `pull-request-viewer`: *Suggested Changes Render as Changes*, *A draft's
// suggestion*.
const suggestedFile: DiffFile = {
    oldPath: "src/api.ts", newPath: "src/api.ts", oldMode: "100644", newMode: "100644",
    status: { kind: "modified" }, additions: 0, deletions: 0,
    content: { kind: "hunks", hunks: [{
        oldStart: 24, oldLines: 4, newStart: 24, newLines: 4, section: null,
        lines: [24, 25, 26, 27].map((number) => ({
            kind: "context" as const, oldNo: number, newNo: number, text: `line ${number}`,
        })),
    }] },
}
const suggestedThread: ReviewThread = {
    id: "thread-1", path: "src/api.ts", side: "new", line: 25, startSide: null, startLine: null,
    originalLine: null, originalStartLine: null, resolved: false, outdated: false, replyable: true,
    comments: [],
}
/// Only what the sheet reads of a detail: its reference, files and threads.
const suggestedDetail = {
    reference, files: [suggestedFile], threads: [suggestedThread],
} as unknown as PullRequestDetail

test("a draft's suggestion is shown against the lines its comment, or its reply's thread, is on", () => {
    expect(sheetReplacedLines({ kind: "placedInline", id: "i", body: "", path: "src/api.ts", side: "new",
        line: 27, startLine: 24 }, suggestedDetail)).toEqual(["line 24", "line 25", "line 26", "line 27"])
    expect(sheetReplacedLines({ kind: "placedReply", id: "r", body: "", target: "thread-1" }, suggestedDetail))
        .toEqual(["line 25"])
    expect(sheetReplacedLines({ kind: "placedReply", id: "r", body: "", target: "gone" }, suggestedDetail))
        .toBeNull()
    expect(sheetReplacedLines(draft.items[0]!, suggestedDetail)).toBeNull()
    expect(sheetReplacedLines({ kind: "placedInline", id: "i", body: "", path: "src/api.ts", side: "new",
        line: 27 }, null)).toBeNull()
    // BitBucket never reports a thread outdated, so a reply there gets none.
    const bitbucket = { ...suggestedDetail, reference: { ...reference, provider: "bitbucket" } } as PullRequestDetail
    expect(sheetReplacedLines({ kind: "placedReply", id: "r", body: "", target: "thread-1" }, bitbucket))
        .toBeNull()
})

test("the sheet shows a draft's suggestion as a change, and its excerpt leaves the fence out", async () => {
    const container = dom.document.createElement("div")
    const root = createRoot(container as unknown as Element)
    const suggesting: ReviewDraft = { ...draft, items: [{ kind: "placedInline", id: "item-2", path: "src/api.ts",
        side: "new", line: 27, startLine: 24, body: "Simpler:\n```suggestion\nreturn 1\n```" }] }
    try {
        await act(async () => root.render(
            <ReviewDraftEditorContext.Provider value={{ ...baseEditor(), draft: suggesting }}>
                <PullRequestReviewSheet reference={reference} detail={suggestedDetail} progress={null}
                    onJump={() => {}} />
            </ReviewDraftEditorContext.Provider>,
        ))
        await fire(button(container, "Finish review"), "onClick")
        const sheet = dom.document.body.findAll("dialog")[0]!
        const text = (name: string) => sheet.findAll("span")
            .filter((element) => (element.getAttribute("class") ?? "").split(" ").includes(name))
            .map((element) => element.textContent)
        expect(text("pr-thread-excerpt")).toEqual(["Simpler:"])
        expect(text("pr-suggestion-line--removed")).toHaveLength(4)
        expect(text("pr-suggestion-line--added")).toEqual(["+Added: return 1"])
        expect(sheet.textContent).toContain("Suggested change")
        // One item is counted in the singular.
        expect(sheet.textContent).toContain("1 pending comment or reply")
        expect(sheet.textContent).not.toContain("pending comments")
    } finally {
        await act(async () => root.unmount())
    }
})
