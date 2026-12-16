import { afterAll, beforeAll, describe, expect, test } from "bun:test"
import { act } from "react"
import { renderToStaticMarkup } from "react-dom/server"
import { FakeElement, FakeNode, installFakeDom, type FakeDocument } from "../testing/fakeDom"
import type {
    ConversationEntry,
    PullRequestAction,
    PullRequestComment,
    PullRequestProvider,
    PullRequestReference,
} from "../types"
import { PullRequestConversation } from "./PullRequestConversation"
import { type PullRequestOps, PullRequestOpsContext } from "./PullRequestStateActions"

// `pr-review-workspace`: *The Conversation Takes Comments*.

function reference(provider: PullRequestProvider): PullRequestReference {
    return { provider, owner: "acme", repo: "api", number: 7 }
}

function entry(id: string, overrides: Partial<PullRequestComment> = {}): ConversationEntry {
    return {
        review: null,
        comment: {
            id,
            author: "ada",
            body: `Body of ${id}`,
            postedAtUnix: 1_000,
            url: null,
            minimizedReason: null,
            deleted: false,
            viewerCanEdit: false,
            viewerCanDelete: false,
            ...overrides,
        },
        resolved: null,
    }
}

/// Its body opens with a line of its own, the one a folded heading keeps, so
/// `Body of <id>` is on the page only while the comment is shown.
function resolvable(id: string, resolved: boolean): ConversationEntry {
    return { ...entry(id, { body: `First line of ${id}\n\nBody of ${id}` }), resolved }
}

/// Ops that record every action and answer `answer` to each.
function recordingOps(
    provider: PullRequestProvider,
    answer = true,
    failure: PullRequestOps["failure"] = null,
): PullRequestOps & { ran: [string, PullRequestAction][] } {
    const ran: [string, PullRequestAction][] = []
    return {
        reference: reference(provider),
        available: true,
        busy: null,
        failure,
        ran,
        run: async (key, action) => {
            ran.push([key, action])
            return answer
        },
    }
}

function markup(entries: ConversationEntry[], ops: PullRequestOps | null, provider: PullRequestProvider = "github") {
    return renderToStaticMarkup(
        <PullRequestOpsContext.Provider value={ops}>
            <PullRequestConversation entries={entries} reference={reference(provider)} />
        </PullRequestOpsContext.Provider>,
    )
}

test("Discussion shows comments and review summaries newest first without reordering the detail", () => {
    const entries: ConversationEntry[] = [
        entry("first", { postedAtUnix: 100 }),
        { ...entry("summary", { postedAtUnix: 200 }), review: "approved" },
        entry("last", { postedAtUnix: 300 }),
    ]
    expect(markup(entries, null).match(/Body of \w+/g)).toEqual(["Body of last", "Body of summary", "Body of first"])
    expect(entries.map((item) => item.comment.id)).toEqual(["first", "summary", "last"])
})

// `pull-request-viewer`: *A bare approval names its reviewer*.
test("a review without a body is one line: reviewer, decision and time, with no control", () => {
    const bare: ConversationEntry = {
        ...entry("bare", { author: "priya-raman", body: "", postedAtUnix: 400, viewerCanEdit: true }),
        review: "approved",
    }
    const html = markup([bare, entry("c1", { postedAtUnix: 100 })], recordingOps("github"))
    const start = html.indexOf("pr-review-event")
    const line = html.slice(start, html.indexOf("</article>", start))
    expect(line).toContain("priya-raman")
    expect(line).toContain("approved these changes")
    expect(line).toContain("pull-request-view-comment-time")
    for (const control of [">Reply<", ">Edit<", ">Delete<", "markdown-view"]) {
        expect(line).not.toContain(control)
    }
    // The comment beside it keeps its own controls.
    expect(html.match(/>Reply</g)).toHaveLength(1)
})

test("unavailable actions offer no box, Reply, Edit or Delete", () => {
    const entries = [entry("c1", { viewerCanEdit: true, viewerCanDelete: true })]
    for (const ops of [null, { ...recordingOps("github"), available: false }]) {
        const html = markup(entries, ops)
        expect(html).toContain("Body of c1")
        for (const control of [">Reply<", ">Edit<", ">Delete<", "Add a comment"]) {
            expect(html).not.toContain(control)
        }
    }
})

// `pr-review-workspace`: *The Conversation Resolves General Comments*.
test("a comment that carries a resolution offers Resolve; a resolved one starts folded", () => {
    const html = markup([resolvable("41", false), resolvable("43", true), entry("42")],
        recordingOps("bitbucket"), "bitbucket")
    expect(html.match(/>Resolve</g) ?? []).toHaveLength(1)
    expect(html).not.toContain(">Unresolve<")
    expect(html).toContain("Body of 41")
    expect(html).toContain("Body of 42")
    // Folded to its heading: Resolved and Show comment, no body, no controls.
    expect(html).not.toContain("Body of 43")
    expect(html).toContain(">Resolved<")
    expect(html).toContain('aria-expanded="false">Show comment<')
    expect(html.match(/>Reply</g) ?? []).toHaveLength(2)
})

test("a folded comment keeps its first line in its heading; a shown one does not repeat it", () => {
    const folded = resolvable("43", true)
    folded.comment.body = "**Settled** in `4b357ef`.\n\nThe long account follows."
    const html = markup([folded, entry("42")], null, "bitbucket")
    expect(html).toContain('<span class="pr-comment-excerpt">Settled in 4b357ef.</span>')
    expect(html).not.toContain("The long account follows.")
    expect(html.match(/pr-comment-excerpt/g) ?? []).toHaveLength(1)
    expect(html.match(/pull-request-view-comment--folded/g) ?? []).toHaveLength(1)
})

test("each comment carries its author's initials, hidden from assistive technology", () => {
    const html = markup([entry("42")], null, "github")
    expect(html).toMatch(/<span class="pr-comment-avatar" aria-hidden="true" style="--avatar-hue:\d+">[A-Z?]{1,2}<\/span>/)
})

test("unavailable actions still fold a resolved comment but offer no Resolve", () => {
    const html = markup([resolvable("41", false), resolvable("43", true)], null, "bitbucket")
    expect(html).not.toContain(">Resolve<")
    expect(html).not.toContain("Body of 43")
    expect(html).toContain(">Show comment<")
})

test("each comment offers Reply, and Edit and Delete only where it allows them", () => {
    const html = markup([
        entry("mine", { viewerCanEdit: true, viewerCanDelete: true }),
        entry("summary", { viewerCanEdit: true }),
        entry("theirs"),
        entry("gone", { deleted: true, viewerCanEdit: true, viewerCanDelete: true }),
    ], recordingOps("github"))
    expect(html.match(/>Reply</g) ?? []).toHaveLength(3)
    expect(html.match(/>Edit</g) ?? []).toHaveLength(2)
    expect(html.match(/>Delete</g) ?? []).toHaveLength(1)
    // The comment box follows the last entry.
    expect(html.indexOf('aria-label="Add a comment"')).toBeGreaterThan(html.indexOf("This comment was deleted."))
    expect(html).toContain(">Comment</button>")
})

test("an empty conversation still takes a comment", () => {
    const html = markup([], recordingOps("bitbucket"), "bitbucket")
    expect(html).toContain("No conversation yet.")
    expect(html).toContain('aria-label="Add a comment"')
})

test("a failed post shows its refusal beside the box", () => {
    const html = markup([], recordingOps("github", false, { key: "comment:new", text: "GitHub refused: no." }))
    expect(html).toContain('role="alert">GitHub refused: no.</p>')
})

// ---- interaction, on the fake DOM ----

const g = globalThis as Record<string, unknown>
let dom: { document: FakeDocument; uninstall: () => void }
let createRoot: typeof import("react-dom/client").createRoot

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

function reactProps(element: FakeElement): Record<string, unknown> {
    const holder = element as unknown as Record<string, unknown>
    for (const key of Reflect.ownKeys(element)) {
        if (typeof key === "string" && key.startsWith("__reactProps$")) {
            return holder[key] as Record<string, unknown>
        }
    }
    throw new Error("the element carries no React props")
}

function button(root: FakeElement, text: string, index = 0): FakeElement {
    const found = allElements(root).filter((element) => element.localName === "button" && element.textContent === text)
    const chosen = found[index]
    if (!chosen) { throw new Error(`no button ${text}`) }
    return chosen
}

function field(root: FakeElement, label: string): FakeElement {
    const found = allElements(root).find((element) => element.localName === "textarea" &&
        element.getAttribute("aria-label") === label)
    if (!found) { throw new Error(`no field ${label}`) }
    return found
}

async function press(element: FakeElement) {
    await act(async () => { (reactProps(element).onClick as () => void)() })
}

async function type(element: FakeElement, value: string) {
    await act(async () => {
        (reactProps(element).onChange as (event: unknown) => void)({ currentTarget: { value } })
    })
}

async function mount(entries: ConversationEntry[], ops: PullRequestOps, provider: PullRequestProvider) {
    const container = dom.document.createElement("div")
    const root = createRoot(container as unknown as Element)
    const render = (shown: ConversationEntry[]) => act(async () => root.render(
        <PullRequestOpsContext.Provider value={ops}>
            <PullRequestConversation entries={shown} reference={reference(provider)} />
        </PullRequestOpsContext.Provider>,
    ))
    await render(entries)
    return { container, rerender: render, unmount: () => act(async () => root.unmount()) }
}

describe("the conversation's actions", () => {
    beforeAll(async () => {
        dom = installFakeDom()
        g.IS_REACT_ACT_ENVIRONMENT = true
        createRoot = (await import("react-dom/client")).createRoot
        ;(FakeElement.prototype as unknown as { setSelectionRange: () => void }).setSelectionRange = () => {}
    })

    afterAll(() => {
        delete g.IS_REACT_ACT_ENVIRONMENT
        delete (FakeElement.prototype as unknown as { setSelectionRange?: () => void }).setSelectionRange
        dom.uninstall()
    })

    test("posting empties the box; a failed post keeps its text", async () => {
        const ops = recordingOps("github")
        const mounted = await mount([], ops, "github")
        try {
            const box = field(mounted.container, "Add a comment")
            await type(box, "Looks good.")
            await press(button(mounted.container, "Comment"))
            expect(ops.ran).toEqual([["comment:new", { kind: "addComment", body: "Looks good." }]])
            expect(field(mounted.container, "Add a comment").value).toBe("")
        } finally {
            await mounted.unmount()
        }
        const refused = recordingOps("github", false)
        const again = await mount([], refused, "github")
        try {
            await type(field(again.container, "Add a comment"), "Looks good.")
            await press(button(again.container, "Comment"))
            expect(field(again.container, "Add a comment").value).toBe("Looks good.")
        } finally {
            await again.unmount()
        }
    })

    test("Reply on GitHub quotes the comment into the box after what is written", async () => {
        const ops = recordingOps("github")
        const mounted = await mount([entry("c1", { body: "Why a mutex?" })], ops, "github")
        try {
            await type(field(mounted.container, "Add a comment"), "Agreed.")
            await press(button(mounted.container, "Reply"))
            expect(field(mounted.container, "Add a comment").value)
                .toBe("Agreed.\n\nada wrote:\n\n> Why a mutex?\n\n")
            expect(ops.ran).toEqual([])
        } finally {
            await mounted.unmount()
        }
    })

    test("Reply on BitBucket threads a reply under the comment", async () => {
        const ops = recordingOps("bitbucket")
        const mounted = await mount([entry("41")], ops, "bitbucket")
        try {
            await press(button(mounted.container, "Reply"))
            await type(field(mounted.container, "Reply to ada"), "Agreed.")
            await press(button(mounted.container, "Reply"))
            expect(ops.ran).toEqual([["reply:41", { kind: "addComment", body: "Agreed.", replyTo: "41" }]])
            // A posted reply closes its box.
            expect(allElements(mounted.container).some((element) =>
                element.getAttribute("aria-label") === "Reply to ada")).toBe(false)
        } finally {
            await mounted.unmount()
        }
    })

    test("Edit opens an editor holding the body and saves the new one", async () => {
        const ops = recordingOps("github")
        const mounted = await mount([entry("c1", { viewerCanEdit: true })], ops, "github")
        try {
            await press(button(mounted.container, "Edit"))
            const editor = field(mounted.container, "Edit comment")
            expect(editor.value).toBe("Body of c1")
            await type(editor, "Second pass.")
            await press(button(mounted.container, "Save"))
            expect(ops.ran).toEqual([["edit:c1", { kind: "editComment", commentId: "c1", body: "Second pass." }]])
        } finally {
            await mounted.unmount()
        }
    })

    test("Resolve resolves the comment by its number; resolving folds it, focus on Show comment", async () => {
        const ops = recordingOps("bitbucket")
        const mounted = await mount([resolvable("41", false)], ops, "bitbucket")
        try {
            await press(button(mounted.container, "Resolve"))
            expect(ops.ran).toEqual([["resolve:41", { kind: "resolveThread", threadId: "41" }]])
            // The re-read shows it resolved.
            await mounted.rerender([resolvable("41", true)])
            expect(mounted.container.textContent).not.toContain("Body of 41")
            expect(dom.document.activeElement).toBe(button(mounted.container, "Show comment"))
        } finally {
            await mounted.unmount()
        }
    })

    test("Show comment opens a resolved comment, whose Unresolve reopens it", async () => {
        const ops = recordingOps("bitbucket")
        const mounted = await mount([resolvable("41", true)], ops, "bitbucket")
        try {
            expect(mounted.container.textContent).not.toContain("Body of 41")
            await press(button(mounted.container, "Show comment"))
            expect(mounted.container.textContent).toContain("Body of 41")
            await press(button(mounted.container, "Unresolve"))
            expect(ops.ran).toEqual([["resolve:41", { kind: "unresolveThread", threadId: "41" }]])
            await press(button(mounted.container, "Hide comment"))
            expect(mounted.container.textContent).not.toContain("Body of 41")
        } finally {
            await mounted.unmount()
        }
    })

    test("Delete asks first, with focus on Cancel, and sends only on Delete", async () => {
        const ops = recordingOps("github")
        const mounted = await mount([entry("c1", { viewerCanDelete: true })], ops, "github")
        try {
            await press(button(mounted.container, "Delete"))
            expect(mounted.container.textContent).toContain("Delete this comment?")
            expect(dom.document.activeElement).toBe(button(mounted.container, "Cancel"))
            await press(button(mounted.container, "Cancel"))
            expect(ops.ran).toEqual([])
            expect(mounted.container.textContent).not.toContain("Delete this comment?")

            await press(button(mounted.container, "Delete"))
            await press(button(mounted.container, "Delete"))
            expect(ops.ran).toEqual([["delete:c1", { kind: "deleteComment", commentId: "c1" }]])
        } finally {
            await mounted.unmount()
        }
    })
})
