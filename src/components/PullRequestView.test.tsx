import { afterAll, afterEach, beforeAll, beforeEach, describe, expect, test } from "bun:test"
import { act, useRef } from "react"
import { renderToStaticMarkup } from "react-dom/server"
import { FakeElement, FakeNode, installFakeDom, type FakeDocument } from "../testing/fakeDom"
import { minimisedText } from "../pullRequestView"
import { publishShownPullRequest, shownPullRequest } from "../pullRequestShown"
import { installFakeTransport, settle } from "../testing/fakeTransport"
import { prProgressReconciler } from "../prContentLoading"
import { readWorkspace, workspaceKey, workspaceTabs, writeWorkspace, type ReviewJump } from "../pullRequestWorkspace"
import { usePullRequestWorkspace } from "../hooks/usePullRequestWorkspace"
import { MAX_BODY_BYTES } from "../reviewActions"
import {
    DraftItemsEditorContext,
    type DraftAnchor,
    type ReviewDraftEditor,
} from "../hooks/useReviewDraftEditor"
import { DIFF_LAYOUT_STORAGE_KEY } from "../diffLayout"
import type { PullRequestAddress } from "../routing/address"
import type { PullRequestResolution } from "../routing/resolve"
import type {
    ArtifactStatus,
    ChangeData,
    ChangeInstance,
    DiffFile,
    DraftItem,
    FileFilter,
    FileReviewProgress,
    Hunk,
    Line,
    PlacedInlineItem,
    PlacedReplyItem,
    PullRequestComment,
    PullRequestDetail,
    PullRequestLinks,
    PullRequestReference,
    PullRequestSummary,
    ReviewDraft,
    ReviewProgress,
    ReviewThread,
    UnplacedInlineItem,
    UnplacedReplyItem,
    WorkspaceView,
} from "../types"
import { PullRequestAtAddress, PullRequestFiles, type PaneNavigation } from "./PullRequestView"
import { PullRequestDiscussion } from "./PullRequestDiscussion"
import { type PullRequestOps, PullRequestOpsContext } from "./PullRequestStateActions"

// The view's presentations, server-rendered. Effects do not run on the server,
// so nothing here sends a command: what is pinned is what each outcome renders
// in the center pane and in the pull-request window before any read has
// answered (`pull-request-viewer`: *Pull-Request View*, *Pull-Request Window*,
// *Linked Change in the Pull-Request View*; `view-routing`: *Pull-Request
// Addresses*). The decisions themselves are tested in `pullRequestView.test.ts`.
// The browser skin is the host here, as `isWeb()` reads it without a window.

const ADDRESS: PullRequestAddress = {
    kind: "pullRequest",
    provider: "github",
    owner: "acme",
    repo: "api",
    number: 42,
}

const URL_42 = "https://github.com/acme/api/pull/42"

test("concurrent automatic file loads reconcile progress once more after the final hunks, and stop on close", async () => {
    const pending: (() => void)[] = []
    let reads = 0
    const reconciler = prProgressReconciler(() => {
        reads++
        return new Promise<void>(resolve => { pending.push(resolve) })
    })
    reconciler.request()
    reconciler.request()
    reconciler.request()
    expect(reads).toBe(1)
    pending.shift()!()
    for (let i = 0; i < 8; i++) { await Promise.resolve() }
    expect(reads).toBe(2)
    reconciler.request()
    reconciler.dispose()
    pending.shift()!()
    for (let i = 0; i < 8; i++) { await Promise.resolve() }
    reconciler.request()
    expect(reads).toBe(2)
})

test("the discussion list shows every comment of a thread, replies included", () => {
    const conversation = thread("talk", {
        comments: [
            comment("first", { body: "Why a mutex here?", author: "ada" }),
            comment("second", { body: "Contention is low.", author: "grace" }),
            comment("third", { body: "Fair, resolving.", author: "ada" }),
        ],
    })
    const html = renderToStaticMarkup(<PullRequestDiscussion threads={[conversation]}
        files={[]} reference={REFERENCE} filter="all" onFilter={() => {}} onJump={() => {}}>
        <p>General conversation</p>
    </PullRequestDiscussion>)
    expect(html).toContain("Why a mutex here?")
    expect(html).toContain("Contention is low.")
    expect(html).toContain("Fair, resolving.")
    expect(html).toContain("grace")
    expect(html).toContain("2 replies")
    expect(html).toContain("Jump to thread")
    // Above the conversation, the way to the threads names what is open.
    expect(html).toMatch(/<nav class="pr-discussion-nav"[^>]*><button[^>]*>1 unresolved review thread ↓<\/button><\/nav><p>General conversation/)
    expect(html).toContain('<span class="pr-thread-state pr-thread-state--unresolved">Unresolved</span>')
})

test("a recent reply moves its thread up in Discussion but stays after the root", () => {
    const threads = [
        thread("newer", { comments: [comment("newer", { postedAtUnix: 200 })] }),
        thread("older", { comments: [
            comment("root", { postedAtUnix: 100 }),
            comment("reply", { postedAtUnix: 300 }),
        ] }),
    ]
    for (const filter of ["all", "unresolved"] as const) {
        const html = renderToStaticMarkup(<PullRequestDiscussion threads={threads}
            files={[]} reference={REFERENCE} filter={filter} onFilter={() => {}} onJump={() => {}}>
            <p>General conversation</p>
        </PullRequestDiscussion>)
        expect(html.match(/Body of \w+/g)).toEqual(["Body of root", "Body of reply", "Body of newer"])
    }
    expect(threads.map((item) => item.id)).toEqual(["newer", "older"])
})

test("the way to the threads counts them when none is unresolved, and is absent without threads", () => {
    const render = (threads: ReviewThread[]) => renderToStaticMarkup(<PullRequestDiscussion threads={threads}
        files={[]} reference={REFERENCE} filter="all" onFilter={() => {}} onJump={() => {}}>
        <p>General conversation</p>
    </PullRequestDiscussion>)
    const settled = render([thread("a", { resolved: true }), thread("b", { resolved: true })])
    expect(settled).toContain(">Review threads (2) ↓<")
    expect(render([thread("a"), thread("b")])).toContain(">2 unresolved review threads ↓<")
    expect(render([])).not.toContain("pr-discussion-nav")
})

test("the discussion list offers Resolve conversation after a thread's last comment", () => {
    const conversation = thread("talk", {
        comments: [
            comment("first", { body: "Why a mutex here?", author: "ada" }),
            comment("second", { body: "Contention is low.", author: "grace" }),
        ],
    })
    const ops: PullRequestOps = {
        reference: REFERENCE, available: true, busy: null, failure: null, run: async () => true,
    }
    const render = (value: PullRequestOps | null) => renderToStaticMarkup(
        <PullRequestOpsContext.Provider value={value}>
            <PullRequestDiscussion threads={[conversation]}
                files={[]} reference={REFERENCE} filter="all" onFilter={() => {}} onJump={() => {}}>
                <p>General conversation</p>
            </PullRequestDiscussion>
        </PullRequestOpsContext.Provider>)
    const html = render(ops)
    const resolve = html.indexOf("Resolve conversation")
    expect(resolve).toBeGreaterThan(html.indexOf("Contention is low."))
    expect(resolve).toBeGreaterThan(html.indexOf("Jump to thread"))
    // An unresolved thread has nothing that hides it.
    expect(html).not.toContain("pr-thread-toggle")
    expect(html).not.toContain(' hidden=""')
    // Without the actions the row is still drawn, empty, and CSS hides it.
    expect(render(null)).toContain('<div class="pull-request-thread-actions"></div>')
})

test("the discussion list folds a resolved thread to its heading", () => {
    const html = renderToStaticMarkup(<PullRequestDiscussion
        threads={[thread("done", { resolved: true, comments: [comment("only", { body: "Settled." })] })]}
        files={[]} reference={REFERENCE} filter="all" onFilter={() => {}} onJump={() => {}}>
        <p>General conversation</p>
    </PullRequestDiscussion>)
    expect(html).toContain("Resolved")
    expect(html).toContain('aria-expanded="false"')
    expect(html).toContain(">Show conversation</button>")
    expect(html).toContain("Jump to thread")
    expect(html).toMatch(/<div class="pr-thread-body" id="[^"]+" hidden="">/)
})

/// The thread index under a draft editor, as the view renders it.
function discussionWith(threads: ReviewThread[], editor: ReviewDraftEditor): string {
    return renderToStaticMarkup(<DraftItemsEditorContext.Provider value={editor}>
        <PullRequestDiscussion threads={threads} files={[changedFile("src/a.ts")]}
            reference={REFERENCE} filter="all" onFilter={() => {}} onJump={() => {}}>
            <p>General conversation</p>
        </PullRequestDiscussion>
    </DraftItemsEditorContext.Provider>)
}

test("the discussion list offers Reply and the reader's draft replies as Files does", () => {
    const html = discussionWith(
        [thread("t1", { comments: [comment("c1", { body: "Why a mutex here?" })] }),
            thread("t2", { replyable: false })],
        fakeEditor({ draft: draftWith([placedReplyItem("r1", "t1")]) }),
    )
    const draft = html.indexOf("Reply r1")
    expect(draft).toBeGreaterThan(html.indexOf("Why a mutex here?"))
    expect(html).toContain("Your reply")
    for (const control of [">Edit</button>", ">Delete</button>", ">Move</button>"]) {
        expect(html).toContain(control)
    }
    // Reply follows the thread's draft replies; a thread the detail does not
    // report as replyable offers none.
    const replies = html.match(/aria-label="Reply to thread on src\/a\.ts, new line 22"/g) ?? []
    expect(replies).toHaveLength(1)
    expect(html.indexOf('aria-label="Reply to thread on')).toBeGreaterThan(draft)
})

test("the discussion list withholds Reply where Files does", () => {
    const threads = [thread("t1")]
    for (const editor of [fakeEditor({ canReply: false }), fakeEditor({ atItemLimit: true })]) {
        expect(discussionWith(threads, editor)).not.toContain('aria-label="Reply to thread on')
    }
})

test("the discussion list offers Place reply here while a reply is placed", () => {
    const html = discussionWith([thread("t1"), thread("t2", { replyable: false })], fakeEditor({
        draft: draftWith([unplacedReplyItem("u1", "gone")]),
        placing: { kind: "reply", itemId: "u1" },
    }))
    expect(html.match(/>Place reply here</g) ?? []).toHaveLength(1)
    expect(html).not.toContain('aria-label="Reply to thread on')
})

test("the discussion list shows a resolved thread holding a draft reply, and thread-less replies after it", () => {
    const html = discussionWith(
        [thread("t1", { resolved: true, comments: [comment("c1", { body: "Settled." })] })],
        fakeEditor({ draft: draftWith([placedReplyItem("r1", "t1"), unplacedReplyItem("u1", "gone")]) }),
    )
    expect(html).toContain(">Hide conversation</button>")
    expect(html).not.toMatch(/<div class="pr-thread-body" id="[^"]+" hidden="">/)
    expect(html).toContain("Draft replies without a thread")
    expect(html.indexOf("Former reply u1")).toBeGreaterThan(html.indexOf("Reply r1"))
    expect(html).toContain("Choose a replyable thread")
})

test("the discussion list keeps minimized bodies collapsed and deleted bodies out", () => {
    const minimized = thread("minimized", {
        comments: [comment("hidden", { body: "SECRET BODY", minimizedReason: "outdated" })],
    })
    const deleted = thread("deleted", {
        comments: [comment("gone", { body: "DELETED BODY", deleted: true })],
    })
    const html = renderToStaticMarkup(<PullRequestDiscussion threads={[minimized, deleted]}
        files={[]} reference={REFERENCE} filter="all" onFilter={() => {}} onJump={() => {}}>
        <p>General conversation</p>
    </PullRequestDiscussion>)
    expect(html).toContain(`<details class="pull-request-view-minimised"><summary>${minimisedText("outdated")}</summary>`)
    expect(html).not.toContain("DELETED BODY")
    expect(html).toContain("This comment was deleted.")
    expect(html).toContain("General conversation")
})

function row(overrides: Partial<PullRequestSummary> = {}): PullRequestSummary {
    return {
        id: 42,
        title: "Add rate limits",
        repoFullName: "acme/api",
        sourceRepoFullName: "acme/api",
        sourceBranch: "rate-limits",
        destinationBranch: "main",
        url: URL_42,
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

function listed(pr: PullRequestSummary = row()): PullRequestResolution {
    return { status: "listed", row: pr, address: ADDRESS }
}

const PANE: PaneNavigation = { openWorktree: () => {}, openSettings: () => {} }

function render(
    resolution: PullRequestResolution,
    options: { pane?: PaneNavigation; views?: WorkspaceView[]; links?: PullRequestLinks } = {},
): string {
    return renderToStaticMarkup(
        <PullRequestAtAddress
            address={ADDRESS}
            resolution={resolution}
            views={options.views ?? []}
            links={options.links ?? null}
            pane={options.pane}
        />,
    )
}

describe("an address that resolves to no pull request", () => {
    test("pending shows Loading… and nothing else", () => {
        expect(render({ status: "pending" })).toBe('<div class="detail-pane-status">Loading…</div>')
    })

    test("the provider-off notice names its provider, with a way to Settings in the center pane", () => {
        const html = render({ status: "providerOff" }, { pane: PANE })
        expect(html).toContain("GitHub is switched off")
        expect(html).toContain("<button")
        expect(html).toContain("Open Settings › Integrations")
    })

    // *The window's notices do not link to Settings*.
    test("the window names Settings › Integrations as text, with no control that navigates", () => {
        for (const resolution of [
            { status: "providerOff" },
            { status: "unavailable", reason: "unauthenticated" },
        ] as PullRequestResolution[]) {
            const html = render(resolution)
            expect(html).toContain("Settings › Integrations")
            expect(html).not.toContain("<button")
            expect(html).not.toContain("<a")
        }
    })

    test("an unavailable list says so, and points nowhere", () => {
        const html = render({ status: "unavailable", reason: "unavailable" }, { pane: PANE })
        expect(html).toContain("GitHub is unavailable")
        expect(html).not.toContain("Settings")
    })
})

describe("a listed pull request, before its first read answers", () => {
    test("the header names it and its branches, and Loading… holds the detail's place", () => {
        const html = render(listed(), { pane: PANE })
        expect(html).toContain('<span class="pull-request-view-number">#42</span>')
        expect(html).toContain("Add rate limits")
        expect(html).toContain("rate-limits")
        expect(html).toContain('<div class="detail-pane-status">Loading…</div>')
    })

    // *The header carries the row's signals*.
    test("the header carries the row's failing checks and conflict marker", () => {
        const html = render(listed(row({ checks: "failing", conflicting: true })), { pane: PANE })
        expect(html).toContain("pull-request-checks--failing")
        expect(html).toContain("Conflicts")
    })

    // *Hidden characters in the header are visible*.
    test("a zero-width space in a branch name shows as a marked escape", () => {
        const html = render(listed(row({ sourceBranch: "rate​limits" })), { pane: PANE })
        expect(html).not.toContain("​")
        expect(html).toContain('data-code-point="200b"')
        expect(html).toContain("U+200B")
    })

    // *Only the center pane offers the pop-out control*.
    test("the center pane offers the pop-out control, and the window does not", () => {
        expect(render(listed(), { pane: PANE })).toContain('aria-label="Open in its own window"')
        expect(render(listed())).not.toContain("Open in its own window")
    })

    // *The provider's page in the browser skin*.
    test("both carry the provider's page, as an opener-isolated link in the browser skin", () => {
        for (const html of [render(listed(), { pane: PANE }), render(listed())]) {
            expect(html).toContain(
                `<a class="pull-request-view-action pull-request-view-action--icon" href="${URL_42}" target="_blank" rel="noopener noreferrer" aria-label="Open on GitHub" title="Open on GitHub">`,
            )
        }
    })

    // *Compact Header Controls*: *The provider control shows its mark*. The
    // mark is the provider's, filled in the control's text colour and hidden
    // from assistive technology, which hears the control's name.
    test("the provider control shows its provider's mark, never the pop-out's", () => {
        const bitbucketAddress: PullRequestAddress = { ...ADDRESS, provider: "bitbucket" }
        const bitbucketUrl = "https://bitbucket.org/acme/api/pull-requests/42"
        const cases = [
            { name: "GitHub", path: "M12 .297c-6.63", html: render(listed(), { pane: PANE }) },
            {
                name: "BitBucket",
                path: "M.778 1.213a.768.768",
                html: renderToStaticMarkup(
                    <PullRequestAtAddress
                        address={bitbucketAddress}
                        resolution={{ status: "listed", row: row({ url: bitbucketUrl }), address: bitbucketAddress }}
                        views={[]}
                        links={null}
                        pane={PANE}
                    />,
                ),
            },
        ]
        for (const { name, path, html } of cases) {
            const start = html.indexOf(`aria-label="Open on ${name}" title="Open on ${name}">`)
            expect(start).toBeGreaterThan(-1)
            const control = html.slice(start, html.indexOf("</a>", start))
            expect(control).toContain(
                '<svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="currentColor" stroke="none" aria-hidden="true">',
            )
            expect(control).toContain(`<path d="${path}`)
            expect(control).not.toContain("<title>")
            // The pop-out control beside it draws something else.
            const popOut = html.slice(html.indexOf('aria-label="Open in its own window"'))
            expect(popOut.slice(0, popOut.indexOf("</button>"))).not.toContain(`<path d="${path}`)
        }
    })

    // *The header posts nothing by itself*: the browser skin's header offers
    // the review sheet's control, as the desktop's does, and every review
    // control lives in that sheet, which is closed. The control ends the tab
    // bar, after its pinned title, and is nowhere in the title row
    // (*Persistent Finish-Review Sheet*, *Pinned Tab Bar*).
    test("the tab bar ends with Finish review, and no control there comments, approves, requests changes or merges", () => {
        const html = render(listed(), { pane: PANE })
        expect(html.replace(/<[^>]*>/g, "")).toContain("Finish review (0)")
        const bar = html.slice(html.indexOf('class="pr-workspace-bar"'))
        expect(bar.indexOf("pr-workspace-bar-title")).toBeGreaterThan(bar.indexOf('role="tablist"'))
        expect(bar.indexOf("pr-finish-review")).toBeGreaterThan(bar.indexOf("pr-workspace-bar-title"))
        expect(html.match(/pr-finish-review"/g)).toHaveLength(1)
        const identity = html.slice(html.indexOf("pull-request-view-identity"), html.indexOf("pull-request-view-meta"))
        expect(identity).not.toContain("pr-finish-review")
        const lower = html.toLowerCase()
        for (const action of ["approve", "merge", "request changes", "reply", "comment"]) {
            expect(lower).not.toContain(`>${action}`)
        }
        expect(html).not.toContain("pull-request-composer")
        expect(html).not.toContain("<textarea")
    })
})

describe("the linked change", () => {
    const REPO = "/code/api/.git"
    const WT = "/code/api-wt"
    const PROPOSAL_ONLY: ArtifactStatus = { proposal: true, design: false, tasks: false, specs: [] }
    const views = [
        {
            kind: "repo",
            repoId: REPO,
            mainWorktree: "/code/api",
            name: "api",
            defaultBranch: "main",
            active: [
                {
                    name: "add-rate-limits",
                    instances: [
                        {
                            worktreePath: WT,
                            branch: "rate-limits",
                            change: {
                                artifacts: PROPOSAL_ONLY,
                                completedTasks: 0,
                                totalTasks: 0,
                            } as unknown as ChangeData,
                            modifiedAt: 100,
                        } as unknown as ChangeInstance,
                    ],
                },
            ],
            displayName: null,
            color: null,
            worktrees: ["/code/api", WT],
        } as unknown as WorkspaceView,
    ]
    const links: PullRequestLinks = {
        worktrees: [],
        pullRequests: [
            { url: URL_42, worktrees: [{ repoId: REPO, worktreePath: WT, branch: "rate-limits" }] },
        ],
        repositories: [{ url: URL_42, repoIds: [REPO] }],
    }

    // *The center pane leads to the linked change*.
    test("is a control in the center pane", () => {
        expect(render(listed(), { pane: PANE, views, links })).toContain(
            '<button type="button" class="pull-request-view-linked-name pull-request-view-linked-name--control">add-rate-limits</button>',
        )
    })

    // *The window names the change passively*.
    test("is passive text in the window", () => {
        const html = render(listed(), { views, links })
        expect(html).toContain('<span class="pull-request-view-linked-name">add-rate-limits</span>')
        expect(html).not.toContain("pull-request-view-linked-name--control")
    })

    test("is named for no unlinked pull request", () => {
        expect(render(listed(), { pane: PANE, views })).not.toContain("pull-request-view-linked")
    })
})

// -------------------------------------------------------------------------
// Review thread placement, rendered
// -------------------------------------------------------------------------

// `pull-request-viewer`: *Changed Files in the Pull-Request View*; design D11.
// The files section is mounted for real, through `react-dom/client` on the
// fake DOM, so the slots `buildFileSlots` builds and `DiffView`'s line slots
// take part.

let dom: { document: FakeDocument; uninstall: () => void }
let createRoot: typeof import("react-dom/client").createRoot
const g = globalThis as unknown as Record<string, unknown>

/// The widths `measure` reads; the `ch` probe is 1000px wide, so one `ch` is
/// ten layout pixels and the sections column is 200ch.
const widths = { sections: 2000 }

class FakeResizeObserver {
    static readonly all: FakeResizeObserver[] = []
    constructor(readonly callback: () => void) {
        FakeResizeObserver.all.push(this)
    }
    observe() {}
    unobserve() {}
    disconnect() {}
    trigger() {
        this.callback()
    }
}

function widthOf(element: FakeElement): number {
    const className = element.getAttribute("class") ?? ""
    if (className.includes("diff-view-probe-ch")) { return 1000 }
    if (className.includes("diff-view-probe-navigator")) { return 300 }
    if (className.includes("diff-sections")) { return widths.sections }
    if (className.includes("diff-view-body")) { return widths.sections + 300 }
    return widths.sections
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

function classesOf(element: FakeElement): string[] {
    return (element.getAttribute("class") ?? "").split(/\s+/).filter(Boolean)
}

function byClass(root: FakeElement, className: string): FakeElement[] {
    return allElements(root).filter((element) => classesOf(element).includes(className))
}

/// The attribute selectors the navigator uses; no tag, class or descendant
/// selector is needed by the view's mount path.
function matchesSelector(element: FakeElement, selector: string): boolean {
    return selector
        .split(/(?=\[)/)
        .filter((part) => part !== "")
        .every((part) => {
            const match = /^\[([^=\]]+)(?:="([^"]*)")?\]$/.exec(part)
            if (!match) { return false }
            const actual = element.getAttribute(match[1])
            return match[2] === undefined ? actual !== null : actual === match[2]
        })
}

const REFERENCE: PullRequestReference = {
    provider: "github",
    owner: "acme",
    repo: "api",
    number: 42,
}

function line(kind: Line["kind"], oldNo: number | null, newNo: number | null): Line {
    return { kind, oldNo, newNo, text: `${kind} line` }
}

/// A modified file: old 20/21 face new 20/22. The context line carries both
/// identities, the removed line only its old one, the added line only its new
/// one.
function hunk(): Hunk {
    return {
        oldStart: 20,
        oldLines: 2,
        newStart: 20,
        newLines: 2,
        section: null,
        lines: [
            line("context", 20, 20),
            line("removed", 21, null),
            line("added", null, 22),
        ],
    }
}

function changedFile(path: string, overrides: Partial<DiffFile> = {}): DiffFile {
    return {
        oldPath: path,
        newPath: path,
        oldMode: "100644",
        newMode: "100644",
        status: { kind: "modified" },
        additions: 1,
        deletions: 1,
        content: { kind: "hunks", hunks: [hunk()] },
        ...overrides,
    }
}

function comment(id: string, overrides: Partial<PullRequestComment> = {}): PullRequestComment {
    return {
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
    }
}

function thread(id: string, overrides: Partial<ReviewThread> = {}): ReviewThread {
    return {
        id,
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
        comments: [comment(`${id}-1`)],
        ...overrides,
    }
}

function draftWith(items: DraftItem[], overrides: Partial<ReviewDraft> = {}): ReviewDraft {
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

function placedInlineItem(
    id: string,
    path: string,
    side: "old" | "new",
    line: number,
): PlacedInlineItem {
    return { kind: "placedInline", id, body: `Draft ${id}`, path, side, line }
}

function unplacedInlineItem(
    id: string,
    path: string,
    side: "old" | "new",
    line: number,
): UnplacedInlineItem {
    return {
        kind: "unplacedInline",
        id,
        body: `Former ${id}`,
        path,
        side,
        line,
        basis: { head: "old-head", base: "old-base" },
    }
}

function placedReplyItem(id: string, target: string): PlacedReplyItem {
    return { kind: "placedReply", id, body: `Reply ${id}`, target }
}

function unplacedReplyItem(id: string, target: string): UnplacedReplyItem {
    return { kind: "unplacedReply", id, body: `Former reply ${id}`, target }
}

function fakeEditor(overrides: Partial<ReviewDraftEditor> = {}): ReviewDraftEditor {
    const refuse = () => Promise.resolve(false)
    return {
        state: null,
        error: null,
        reload: () => Promise.resolve(null),
        draft: null,
        summary: "",
        decision: "comment",
        setSummary: () => {},
        setDecision: () => {},
        saveForm: () => {},
        notice: null,
        saving: false,
        submitting: false,
        submit: async () => false,
        confirmation: null,
        answerConfirmation: () => {},
        formLocked: false,
        editable: true,
        canInline: true,
        canReply: true,
        inlineUnavailable: null,
        replyUnavailable: null,
        atItemLimit: false,
        placing: null,
        beginPlacing: () => {},
        cancelPlacing: () => {},
        composing: null,
        beginComposing: () => {},
        rangeComposing: () => {},
        composingBody: { current: "" },
        cancelComposing: () => {},
        itemBusy: null,
        itemError: null,
        addInline: refuse,
        addReply: refuse,
        editItem: refuse,
        removeItem: refuse,
        moveInline: refuse,
        moveReply: refuse,
        actionBusy: null,
        recover: refuse,
        startOver: refuse,
        resume: refuse,
        abandon: refuse,
        ...overrides,
    }
}

function detailWith(
    threads: ReviewThread[],
    files: DiffFile[] = [changedFile("src/a.ts"), changedFile("src/b.ts")],
): PullRequestDetail {
    return {
        reference: REFERENCE,
        row: row(),
        headBranch: "rate-limits",
        baseBranch: "main",
        headCommit: "head1",
        baseCommit: "base1",
        author: "ada",
        description: "",
        conversation: [],
        checks: [],
        threads,
        files,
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
    }
}

function progressFor(files: FileReviewProgress[]): ReviewProgress {
    return {
        files,
        viewed: 0,
        changedSinceViewed: 0,
        skipped: 0,
        total: files.length,
        lastMarkedHead: null,
        headCommit: "head1",
        baseCommit: "base1",
        groups: [],
    }
}

function viewedHunk(path: string): FileReviewProgress {
    return {
        path,
        state: "partlyViewed",
        keyedByHead: false,
        hunks: [true],
        matched: null,
        reason: null,
        generated: false,
        included: false, group: null,
    }
}

async function mountFiles(
    detail: PullRequestDetail,
    progress: ReviewProgress | null = null,
    editor: ReviewDraftEditor | null = null,
    onFileRefused: () => void = () => {},
    options: {
        initialPath?: string
        jump?: ReviewJump
        onJumpFinished?: (found: boolean) => void
        /// What a progress read after a mark answers, in place of the
        /// progress the view was rendered with.
        reloadProgress?: () => Promise<ReviewProgress | null>
        /// The stored default file filter the view passes down.
        defaultFilter?: FileFilter
        onNextThread?: () => void
        onPreviousThread?: () => void
    } = {},
) {
    const container = dom.document.createElement("div")
    const root = createRoot(container as unknown as Element)
    let currentEditor = editor
    let currentDefault = options.defaultFilter
    let last = { detail, progress }
    const view = (nextDetail: PullRequestDetail, nextProgress: ReviewProgress | null) => {
        last = { detail: nextDetail, progress: nextProgress }
        const files = (
            <PullRequestFiles
                detail={nextDetail}
                reference={REFERENCE}
                progress={nextProgress}
                reloadProgress={options.reloadProgress ?? (() => Promise.resolve(nextProgress))}
                onFileRefused={onFileRefused}
                initialPath={options.initialPath}
                defaultFilter={currentDefault}
                jump={options.jump}
                onJumpFinished={options.onJumpFinished}
                onNextThread={options.onNextThread}
                onPreviousThread={options.onPreviousThread}
            />
        )
        return currentEditor === null ? (
            files
        ) : (
            <DraftItemsEditorContext.Provider value={currentEditor}>
                {files}
            </DraftItemsEditorContext.Provider>
        )
    }
    await act(async () => root.render(view(detail, progress)))
    return {
        container,
        async rerender(nextDetail: PullRequestDetail, nextProgress: ReviewProgress | null) {
            await act(async () => root.render(view(nextDetail, nextProgress)))
        },
        /// Renders the same detail and progress under another editor state,
        /// as another window's edit or a state read would.
        async setEditor(next: ReviewDraftEditor) {
            currentEditor = next
            await act(async () => root.render(view(detail, progress)))
        },
        /// Renders the last detail and progress under another stored default,
        /// as its notice would.
        async setDefault(next: FileFilter) {
            currentDefault = next
            await act(async () => root.render(view(last.detail, last.progress)))
        },
        async unmount() {
            await act(async () => root.unmount())
        },
    }
}

/// Whether the diff has built a section for `key`: a file's section is built
/// the first time it is selected (`diff-view`: *Host-Selected File
/// Visibility*).
function hasSection(container: FakeElement, key: string): boolean {
    return allElements(container).some(
        (element) => classesOf(element).includes("diff-file") && element.getAttribute("data-file-key") === key,
    )
}

function sectionOf(container: FakeElement, key: string): FakeElement {
    const found = allElements(container).find(
        (element) =>
            classesOf(element).includes("diff-file") &&
            element.getAttribute("data-file-key") === key,
    )
    if (found === undefined) { throw new Error(`no section for ${key}`) }
    return found
}

function slotLabels(section: FakeElement): string[] {
    return byClass(section, "diff-line-slot").map(
        (element) => element.getAttribute("aria-label") ?? "",
    )
}

/// The accessible names of the gutter comment actions under `root`.
function commentActionLabels(root: FakeElement): string[] {
    return byClass(root, "pull-request-line-comment").map(
        (button) => button.getAttribute("aria-label") ?? "",
    )
}

/// A fake editor whose gutter action records the line it opens. The test
/// then renders that line's editor through `setEditor`, as the real editor's
/// state would.
function composingEditor(overrides: Partial<ReviewDraftEditor> = {}) {
    const opened: { anchor: DraftAnchor | null } = { anchor: null }
    const editor = fakeEditor({
        ...overrides,
        beginComposing: (anchor) => {
            opened.anchor = anchor
        },
    })
    return { editor, opened }
}

function slotTexts(section: FakeElement): string[] {
    return byClass(section, "diff-line-slot").map((element) => element.textContent)
}

describe("review threads render where their line is", () => {
    beforeAll(async () => {
        dom = installFakeDom()
        g.IS_REACT_ACT_ENVIRONMENT = true
        createRoot = (await import("react-dom/client")).createRoot

        Object.defineProperty(FakeElement.prototype, "offsetWidth", {
            configurable: true,
            get(this: FakeElement) {
                return widthOf(this)
            },
        })
        Object.defineProperty(FakeElement.prototype, "clientWidth", {
            configurable: true,
            get(this: FakeElement) {
                return widthOf(this)
            },
        })
        Object.defineProperty(FakeElement.prototype, "dataset", {
            configurable: true,
            get(this: FakeElement) {
                return new Proxy(
                    {},
                    {
                        get: (_target, property: string) => {
                            const name = `data-${property.replace(
                                /[A-Z]/g,
                                (letter) => `-${letter.toLowerCase()}`,
                            )}`
                            return this.getAttribute(name) ?? undefined
                        },
                    },
                )
            },
        })
        const prototype = FakeElement.prototype as FakeElement & {
            toggleAttribute(name: string, force?: boolean): boolean
            querySelectorAll(selector: string): FakeElement[]
            querySelector(selector: string): FakeElement | null
        }
        prototype.toggleAttribute = function (name, force) {
            const next = force === undefined ? !this.hasAttribute(name) : force
            if (next) { this.setAttribute(name, "") }
            else { this.removeAttribute(name) }
            return next
        }
        prototype.querySelectorAll = function (selector) {
            return allElements(this).filter((element) => matchesSelector(element, selector))
        }
        prototype.querySelector = function (selector) {
            return this.querySelectorAll(selector)[0] ?? null
        }
        g.ResizeObserver = FakeResizeObserver
    })

    afterAll(() => {
        delete g.IS_REACT_ACT_ENVIRONMENT
        delete g.ResizeObserver
        delete g.localStorage
        for (const name of [
            "offsetWidth",
            "clientWidth",
            "dataset",
            "toggleAttribute",
            "querySelectorAll",
            "querySelector",
        ]) {
            Reflect.deleteProperty(FakeElement.prototype, name)
        }
        dom.uninstall()
    })

    beforeEach(() => {
        widths.sections = 2000
        FakeResizeObserver.all.length = 0
        g.localStorage = { getItem: () => null, setItem: () => {} }
    })

    test("Discussion counts thread roots and drops the badge when the final thread is resolved", async () => {
        const conversation = [{ review: null, comment: comment("general") }]
        const open = thread("open", { comments: [comment("root"), comment("reply")] })
        let detail = { ...detailWith([open]), conversation }
        const transport = installFakeTransport(command => {
            if (command === "get_pull_request_detail") { return { kind: "detail", detail } }
            return null
        })
        const container = dom.document.createElement("div")
        const root = createRoot(container as unknown as Element)
        try {
            await act(async () => root.render(<PullRequestAtAddress address={ADDRESS} resolution={listed()}
                views={[]} links={null} pane={PANE} />))
            await settle()
            const tab = container.findAll("button").find(button => button.getAttribute("id") === "pr-tab-discussion")!
            expect(tab.getAttribute("aria-label")).toBe("Discussion; 1 unresolved thread")
            const refresh = container.findAll("button").find(button => button.getAttribute("aria-label") === "Refresh")!
            detail = { ...detail, threads: [{ ...open, resolved: true }] }
            await press(refresh)
            await settle()
            expect(tab.textContent).toBe("Discussion")
            expect(tab.getAttribute("aria-label")).toBeNull()
            expect(container.textContent).toContain("Body of general")
        } finally {
            await act(async () => root.unmount())
            transport.uninstall()
        }
    })

    // `commit-graph`: *Commit-Graph Rail Pane*: the rail follows the view,
    // so a read that drops the detail drops the commits the rail lists, and
    // says why in the notice's words.
    test("a view that loses its detail tells the rail why, and withdraws on unmount", async () => {
        let outcome: unknown = { kind: "detail", detail: detailWith([]) }
        const transport = installFakeTransport(command => command === "get_pull_request_detail" ? outcome : null)
        publishShownPullRequest(null)
        const container = dom.document.createElement("div")
        const root = createRoot(container as unknown as Element)
        try {
            await act(async () => root.render(<PullRequestAtAddress address={ADDRESS} resolution={listed()}
                views={[]} links={null} pane={PANE} />))
            await settle()
            const shown = detailWith([])
            expect(shownPullRequest()?.commits).toEqual({ head: shown.headCommit, base: shown.baseCommit })
            expect(shownPullRequest()?.notice).toBeNull()
            outcome = { kind: "unauthenticated" }
            await press(container.findAll("button").find(button => button.getAttribute("aria-label") === "Refresh")!)
            await settle()
            expect(container.textContent).toContain("GitHub didn't accept the token")
            expect(shownPullRequest()?.commits).toBeNull()
            expect(shownPullRequest()?.notice).toBe("GitHub didn't accept the token")
            outcome = { kind: "detail", detail: detailWith([]) }
            await press(container.findAll("button").find(button => button.textContent.includes("Refresh")
                || button.getAttribute("aria-label") === "Refresh")!)
            await settle()
            expect(shownPullRequest()?.commits).toEqual({ head: shown.headCommit, base: shown.baseCommit })
            expect(shownPullRequest()?.notice).toBeNull()
            await act(async () => root.unmount())
            expect(shownPullRequest()).toBeNull()
        } finally {
            await act(async () => root.unmount())
            transport.uninstall()
        }
    })

    test("status jumps open Overview and a vanished thread returns to Discussion", async () => {
        let detail = detailWith([thread("target")])
        const transport = installFakeTransport(command => command === "get_pull_request_detail" ? { kind: "detail", detail } : null)
        const frames = new Set<FrameRequestCallback>()
        const savedFrame = g.requestAnimationFrame
        const savedCancel = g.cancelAnimationFrame
        g.requestAnimationFrame = (frame: FrameRequestCallback) => { frames.add(frame); return frame }
        g.cancelAnimationFrame = (frame: FrameRequestCallback) => frames.delete(frame)
        const container = dom.document.createElement("div")
        const root = createRoot(container as unknown as Element)
        const tab = (name: string) => container.findAll("button").find(button => button.getAttribute("id") === `pr-tab-${name}`)!
        try {
            await act(async () => root.render(<PullRequestAtAddress address={ADDRESS} resolution={listed()}
                views={[]} links={null} pane={PANE} />))
            await settle()
            for (const status of byClass(container, "pr-status-item")) {
                await press(tab("discussion"))
                await press(status)
                expect(tab("overview").getAttribute("aria-selected")).toBe("true")
            }
            await press(tab("discussion"))
            await press(byClass(container, "pr-thread-jump")[0])
            expect(tab("files").getAttribute("aria-selected")).toBe("true")
            detail = detailWith([])
            await press(container.findAll("button").find(button => button.getAttribute("aria-label") === "Refresh")!)
            await settle()
            await act(async () => { for (const frame of Array.from(frames)) { frame(0) } })
            expect(tab("discussion").getAttribute("aria-selected")).toBe("true")
            expect(container.textContent).toContain("Check the review threads in Discussion.")
        } finally {
            await act(async () => root.unmount())
            g.requestAnimationFrame = savedFrame
            g.cancelAnimationFrame = savedCancel
            transport.uninstall()
        }
    })

    // `pr-review-workspace`: *The Change Tab*.
    test("a pull request touching a change offers Change, renders from the diff and reads a modified artifact once", async () => {
        const change = "openspec/changes/add-rate-limits"
        const proposalLines = ["# Rate limits", "", "<script>window.hit = 1</script>", "", "```mermaid", "graph LR; A-->B", "```"]
        const proposal = changedFile(`${change}/proposal.md`, {
            oldPath: null, status: { kind: "added" }, additions: proposalLines.length, deletions: 0,
            content: { kind: "hunks", hunks: [{ oldStart: 0, oldLines: 0, newStart: 1, newLines: proposalLines.length,
                section: null, lines: proposalLines.map((text, index) => ({ kind: "added" as const, oldNo: null, newNo: index + 1, text })) }] },
        })
        const detail = detailWith([], [changedFile("src/a.ts"), proposal, changedFile(`${change}/tasks.md`)])
        const reads: Record<string, unknown>[] = []
        const transport = installFakeTransport((command, args) => {
            if (command === "get_pull_request_detail") { return { kind: "detail", detail } }
            if (command === "get_pull_request_file_text") {
                reads.push(args)
                return { kind: "text", lines: ["## 1. Work", "- [x] 1.1 Done", "- [ ] 1.2 Open"] }
            }
            return null
        })
        const savedFrame = g.requestAnimationFrame
        const savedCancel = g.cancelAnimationFrame
        g.requestAnimationFrame = () => 0
        g.cancelAnimationFrame = () => {}
        const container = dom.document.createElement("div")
        const root = createRoot(container as unknown as Element)
        const tabs = () => container.findAll("button").filter(button => button.getAttribute("role") === "tab")
        const tab = (name: string) => tabs().find(button => button.getAttribute("id") === `pr-tab-${name}`)!
        try {
            await act(async () => root.render(<PullRequestAtAddress address={ADDRESS} resolution={listed()}
                views={[]} links={null} pane={PANE} />))
            await settle()
            expect(tabs().map(button => button.getAttribute("id")))
                .toEqual(["pr-tab-overview", "pr-tab-change", "pr-tab-discussion", "pr-tab-files"])
            // Nothing is read before the tab shows.
            expect(reads).toEqual([])
            await press(tab("change"))
            await settle()
            expect(tab("change").getAttribute("aria-selected")).toBe("true")
            const panel = container.findAll("div").find(item => item.getAttribute("id") === "pr-panel-change")!
            expect(reads).toEqual([{ reference: REFERENCE, path: `${change}/tasks.md`, head: "head1", base: "base1" }])
            expect(panel.textContent).toContain("Rate limits")
            expect(panel.textContent).toContain("1 of 2 tasks done")
            // The artifact's raw HTML is text, and its diagram its source.
            expect(panel.findAll("script")).toEqual([])
            expect(panel.textContent).toContain("<script>window.hit = 1</script>")
            expect(panel.textContent).toContain("graph LR; A-->B")
            await press(tab("overview"))
            await press(tab("change"))
            await settle()
            expect(reads).toHaveLength(1)
            // Diff opens the file in Files.
            const diff = panel.findAll("button").find(button => button.getAttribute("aria-label") === `Diff: ${change}/tasks.md`)!
            await press(diff)
            await settle()
            expect(tab("files").getAttribute("aria-selected")).toBe("true")
            const shown = byClass(container, "diff-file").filter(section => !section.hidden)
                .map(section => section.getAttribute("data-file-key"))
            expect(shown).toEqual([`${change}/tasks.md`])
        } finally {
            await act(async () => root.unmount())
            g.requestAnimationFrame = savedFrame
            g.cancelAnimationFrame = savedCancel
            transport.uninstall()
        }
    })

    test("every read's text shows, however many the session cache has let go", async () => {
        const change = "openspec/changes/many"
        const specs = Array.from({ length: 70 }, (_, index) => changedFile(`${change}/specs/cap-${String(index).padStart(2, "0")}/spec.md`))
        const detail = { ...detailWith([], specs), headCommit: "many-head" }
        let reads = 0
        const transport = installFakeTransport((command, args) => {
            if (command === "get_pull_request_detail") { return { kind: "detail", detail } }
            if (command === "get_pull_request_file_text") {
                reads++
                return { kind: "text", lines: [`Text of ${String(args.path)}`] }
            }
            return null
        })
        const container = dom.document.createElement("div")
        const root = createRoot(container as unknown as Element)
        try {
            await act(async () => root.render(<PullRequestAtAddress address={ADDRESS} resolution={listed()}
                views={[]} links={null} pane={PANE} />))
            await settle()
            await press(container.findAll("button").find(button => button.getAttribute("id") === "pr-tab-change")!)
            await settle()
            const panel = container.findAll("div").find(item => item.getAttribute("id") === "pr-panel-change")!
            expect(reads).toBe(70)
            expect(panel.textContent).not.toContain("Loading…")
            expect(panel.textContent).toContain(`Text of ${change}/specs/cap-00/spec.md`)
            expect(panel.textContent).toContain(`Text of ${change}/specs/cap-69/spec.md`)
        } finally {
            await act(async () => root.unmount())
            transport.uninstall()
        }
    })

    test("a read the provider did not answer can be tried again; one that cannot be, cannot", async () => {
        const change = "openspec/changes/retry"
        const detail = { ...detailWith([], [changedFile(`${change}/tasks.md`), changedFile(`${change}/design.md`)]), headCommit: "retry-head" }
        const answers = new Map<string, unknown[]>([
            [`${change}/tasks.md`, [{ kind: "failed", reason: "transient", untilUnix: null }, { kind: "text", lines: ["- [x] 1.1 Done"] }]],
            [`${change}/design.md`, [{ kind: "failed", reason: "unavailable", untilUnix: null }]],
        ])
        const reads: string[] = []
        const transport = installFakeTransport((command, args) => {
            if (command === "get_pull_request_detail") { return { kind: "detail", detail } }
            if (command === "get_pull_request_file_text") {
                reads.push(String(args.path))
                return answers.get(String(args.path))!.shift()
            }
            return null
        })
        const container = dom.document.createElement("div")
        const root = createRoot(container as unknown as Element)
        const retries = () => container.findAll("button").filter(button => button.textContent === "Try again")
        try {
            await act(async () => root.render(<PullRequestAtAddress address={ADDRESS} resolution={listed()}
                views={[]} links={null} pane={PANE} />))
            await settle()
            await press(container.findAll("button").find(button => button.getAttribute("id") === "pr-tab-change")!)
            await settle()
            expect(container.textContent).toContain("GitHub did not answer. Try again.")
            expect(container.textContent).toContain("GitHub no longer has this file at these commits.")
            // Only the transient failure offers it.
            expect(retries()).toHaveLength(1)
            await press(retries()[0])
            await settle()
            expect(reads.filter(path => path === `${change}/tasks.md`)).toHaveLength(2)
            expect(reads.filter(path => path === `${change}/design.md`)).toHaveLength(1)
            expect(container.textContent).toContain("1 of 1 task done")
            expect(retries()).toHaveLength(0)
        } finally {
            await act(async () => root.unmount())
            transport.uninstall()
        }
    })

    test("a saved Change tab reopens at Overview when no change is touched, and stays there", async () => {
        const key = workspaceKey(REFERENCE, "main")
        writeWorkspace(key, { tab: "change", place: null })
        const plain = detailWith([])
        let detail = plain
        const transport = installFakeTransport(command =>
            command === "get_pull_request_detail" ? { kind: "detail", detail } : null)
        const container = dom.document.createElement("div")
        const root = createRoot(container as unknown as Element)
        try {
            await act(async () => root.render(<PullRequestAtAddress address={ADDRESS} resolution={listed()}
                views={[]} links={null} pane={PANE} />))
            await settle()
            const tabs = container.findAll("button").filter(button => button.getAttribute("role") === "tab")
            expect(tabs.map(button => button.getAttribute("id"))).toEqual(["pr-tab-overview", "pr-tab-discussion", "pr-tab-files"])
            expect(tabs[0].getAttribute("aria-selected")).toBe("true")
            expect(container.findAll("div").some(item => item.getAttribute("id") === "pr-panel-change")).toBe(false)
            expect(readWorkspace(key).tab).toBe("overview")
            // A push that adds a change back offers the tab without opening it.
            detail = { ...plain, headCommit: "head2", files: [...plain.files, changedFile("openspec/changes/back/tasks.md")] }
            await press(container.findAll("button").find(button => button.getAttribute("aria-label") === "Refresh")!)
            await settle()
            const after = container.findAll("button").filter(button => button.getAttribute("role") === "tab")
            expect(after.map(button => button.getAttribute("id"))).toContain("pr-tab-change")
            expect(after.find(button => button.getAttribute("id") === "pr-tab-overview")!.getAttribute("aria-selected")).toBe("true")
        } finally {
            await act(async () => root.unmount())
            transport.uninstall()
            writeWorkspace(workspaceKey(REFERENCE, "main"), { tab: "overview", place: null })
        }
    })

    test("Previous and Next show one file and skip viewed and skipped files in both directions", async () => {
        const files = ["a.ts", "b.ts", "c.ts", "d.ts", "e.ts"].map(path => changedFile(path))
        const detail = detailWith([], files)
        const states = ["unviewed", "viewed", "skipped", "partlyViewed", "changedSinceViewed"] as const
        const progress = {
            ...progressFor(files.map((file, index) => ({
                ...viewedHunk(file.newPath!), state: states[index], hunks: [states[index] === "viewed"],
            }))),
            viewed: 1, skipped: 1, changedSinceViewed: 1,
        }
        const calls: string[] = []
        const transport = installFakeTransport((command) => { calls.push(command); throw Error(command) })
        const mounted = await mountFiles(detail, progress)
        const current = () => byClass(mounted.container, "diff-file")
            .filter(section => !section.hidden).map(section => section.getAttribute("data-file-key"))
        const navigation = () => byClass(mounted.container, "pr-file-navigation")[0]
        const move = async (label: string) => press(navigation().findAll("button")
            .find(button => button.getAttribute("aria-label") === label)!)
        try {
            expect(current()).toEqual(["a.ts"])
            // How far there is to go, never a position: of the four files
            // not skipped, one is viewed (*Bidirectional Unreviewed File
            // Controls*).
            const left = byClass(navigation(), "pr-files-left")[0]
            expect(left.getAttribute("role")).toBe("status")
            expect(left.textContent).toBe("3 left3 files left to view")
            expect(navigation().textContent).not.toContain(" of 5")
            expect(navigation().parentElement).toBe(byClass(mounted.container, "diff-toolbar")[0])
            await move("Next unreviewed")
            expect(current()).toEqual(["d.ts"])
            expect(left.textContent).toBe("3 left3 files left to view")
            await move("Next unreviewed")
            expect(current()).toEqual(["e.ts"])
            await move("Next unreviewed")
            expect(current()).toEqual(["a.ts"])
            await move("Previous unreviewed")
            expect(current()).toEqual(["e.ts"])
            await move("Previous unreviewed")
            expect(current()).toEqual(["d.ts"])
            await move("Previous unreviewed")
            expect(current()).toEqual(["a.ts"])
            // Direct selection remains available for files the buttons skip.
            await press(byClass(mounted.container, "diff-nav-row--file")[1])
            expect(current()).toEqual(["b.ts"])
            // The skipped file waits in its group, closed until asked for.
            expect(byClass(mounted.container, "diff-nav-row--file")).toHaveLength(4)
            expect(byClass(mounted.container, "diff-nav-row--group")).toHaveLength(1)
            await press(byClass(mounted.container, "diff-nav-row--group")[0])
            await press(byClass(mounted.container, "diff-nav-row--file")[4])
            expect(current()).toEqual(["c.ts"])
            expect(calls).toEqual([])
        } finally { await mounted.unmount(); transport.uninstall() }
    })

    // *Narrow Panes Keep the Diff in View*: the stylesheet shows one copy of
    // the stepping controls, the toolbar's or the bar's, by the pane's width.
    // The bar's copy keeps the names, tooltips and order, comes after the diff
    // in reading order, and carries the selected file's Viewed control.
    test("the Files bar repeats the stepping controls after the diff, with the selected file's Viewed control", async () => {
        const files = ["a.ts", "b.ts", "c.ts"].map(path => changedFile(path))
        const detail = detailWith([], files)
        const progress = {
            ...progressFor(files.map((file) => ({ ...viewedHunk(file.newPath!), state: "unviewed" as const, hunks: [false] }))),
            viewed: 0,
        }
        const marks: unknown[] = []
        const transport = installFakeTransport((command, args) => {
            if (command !== "set_file_viewed") { throw Error(command) }
            marks.push([args.path, args.viewed])
            return null
        })
        const mounted = await mountFiles(detail, progress)
        const current = () => byClass(mounted.container, "diff-file")
            .filter(section => !section.hidden).map(section => section.getAttribute("data-file-key"))
        try {
            const section = byClass(mounted.container, "pull-request-view-files")[0]
            const bar = byClass(section, "pr-files-bar")[0]
            const kids = section.children as unknown as FakeElement[]
            expect(kids.indexOf(bar)).toBeGreaterThan(kids.indexOf(byClass(section, "diff-view")[0]))
            const named = (button: FakeElement) =>
                [button.getAttribute("aria-label"), button.getAttribute("title"), button.textContent]
            const toolbarButtons = byClass(byClass(mounted.container, "diff-toolbar")[0], "pr-file-navigation")[0].findAll("button")
            const barButtons = byClass(bar, "pr-file-navigation")[0].findAll("button")
            expect(barButtons.map(named)).toEqual(toolbarButtons.map(named))
            expect(byClass(bar, "pr-files-left")[0].textContent).toBe("3 left3 files left to view")
            const box = () => bar.findAll("input")[0]
            expect(box().getAttribute("aria-label")).toBe("Viewed: a.ts")
            expect(box().parentElement!.getAttribute("title"))
                .toBe("Marks the file viewed and moves to the next unreviewed file (V)")
            await press(barButtons.find(button => button.getAttribute("aria-label") === "Next unreviewed")!)
            expect(current()).toEqual(["b.ts"])
            expect(box().getAttribute("aria-label")).toBe("Viewed: b.ts")
            // Marking from the bar is the one mark: it moves on, as the box in
            // the file's header does.
            await act(async () => {
                ;(reactProps(box()).onChange as (event: unknown) => void)({ currentTarget: { checked: true } })
            })
            expect(marks).toEqual([["b.ts", true]])
            expect(current()).toEqual(["c.ts"])
        } finally { await mounted.unmount(); transport.uninstall() }
    })

    test("marking the file being read viewed moves on, from its box and from its mark in the tree", async () => {
        const files = ["a.ts", "b.ts", "c.ts"].map(path => changedFile(path))
        const detail = detailWith([], files)
        const progressOf = (viewed: readonly string[]) => ({
            ...progressFor(files.map((file) => ({
                ...viewedHunk(file.newPath!),
                state: viewed.includes(file.newPath!) ? "viewed" as const : "unviewed" as const,
                hunks: [viewed.includes(file.newPath!)],
            }))),
            viewed: viewed.length,
        })
        const marks: unknown[] = []
        const transport = installFakeTransport((command, args) => {
            if (command !== "set_file_viewed") { throw Error(command) }
            marks.push([args.path, args.viewed])
            return null
        })
        const mounted = await mountFiles(detail, progressOf([]))
        const current = () => byClass(mounted.container, "diff-file")
            .filter(section => !section.hidden).map(section => section.getAttribute("data-file-key"))
        const box = (path: string) => allElements(mounted.container)
            .find(element => element.getAttribute("aria-label") === `Viewed: ${path}`)!
        const check = async (path: string, checked: boolean) => act(async () => {
            ;(reactProps(box(path)).onChange as (event: unknown) => void)({ currentTarget: { checked } })
        })
        const treeMark = (path: string) => allElements(mounted.container).find(element =>
            classesOf(element).includes("pr-file-review--action") &&
            element.getAttribute("aria-label")?.endsWith(`: ${path}`))!
        const pressMark = async (path: string) => {
            let stopped = false
            await act(async () => {
                ;(reactProps(treeMark(path)).onClick as (event: unknown) => void)({
                    stopPropagation: () => { stopped = true },
                })
            })
            expect(stopped).toBe(true)
        }
        try {
            expect(current()).toEqual(["a.ts"])
            // The mark in the tree is a control, and no Tab stop.
            expect(treeMark("a.ts").localName).toBe("button")
            expect(treeMark("a.ts").getAttribute("aria-label")).toBe("Mark viewed: a.ts")
            expect(treeMark("a.ts").getAttribute("tabindex")).toBe("-1")

            // Another file's mark stores its mark and leaves the reader here.
            await pressMark("c.ts")
            expect(marks).toEqual([["c.ts", true]])
            expect(current()).toEqual(["a.ts"])
            await mounted.rerender(detail, progressOf(["c.ts"]))
            expect(treeMark("c.ts").getAttribute("aria-label")).toBe("Unmark viewed: c.ts")

            // The current file's box moves on to the next unreviewed file.
            await check("a.ts", true)
            expect(marks.at(-1)).toEqual(["a.ts", true])
            expect(current()).toEqual(["b.ts"])
            await mounted.rerender(detail, progressOf(["a.ts", "c.ts"]))

            // The last one stays where it is: nothing is left to move to.
            await pressMark("b.ts")
            expect(marks.at(-1)).toEqual(["b.ts", true])
            expect(current()).toEqual(["b.ts"])
            await mounted.rerender(detail, progressOf(["a.ts", "b.ts", "c.ts"]))

            // Unmarking never moves, from the tree or from the box.
            await pressMark("b.ts")
            expect(marks.at(-1)).toEqual(["b.ts", false])
            expect(current()).toEqual(["b.ts"])
            await mounted.rerender(detail, progressOf(["a.ts", "c.ts"]))
            await pressMark("c.ts")
            expect(marks.at(-1)).toEqual(["c.ts", false])
            expect(current()).toEqual(["b.ts"])
            await mounted.rerender(detail, progressOf(["a.ts"]))

            // From the tree, the current file's mark moves on as its box does.
            await pressMark("b.ts")
            expect(current()).toEqual(["c.ts"])
        } finally { await mounted.unmount(); transport.uninstall() }
    })

    // *Ticking Viewed keeps the keyboard in place*, *Walking the tree keeps
    // focus in the tree* (`pr-review-workspace`: *Single-File Review
    // Presentation*).
    test("focus lost with the file being left moves to the new file's heading, and stays put elsewhere", async () => {
        const files = ["a.ts", "b.ts", "c.ts"].map(path => changedFile(path))
        const detail = detailWith([], files)
        const progress = progressFor(files.map((file) => ({ ...viewedHunk(file.newPath!), state: "unviewed" as const, hunks: [false] })))
        const transport = installFakeTransport((command) => {
            if (command !== "set_file_viewed") { throw Error(command) }
            return null
        })
        const mounted = await mountFiles(detail, progress)
        const current = () => byClass(mounted.container, "diff-file")
            .filter(section => !section.hidden).map(section => section.getAttribute("data-file-key"))
        const heading = (key: string) => allElements(sectionOf(mounted.container, key))
            .find(element => element.hasAttribute("data-file-heading"))!
        const box = (path: string) => allElements(mounted.container)
            .find(element => element.getAttribute("aria-label") === `Viewed: ${path}`)!
        const control = (label: string) => byClass(mounted.container, "pr-file-navigation")[0].findAll("button")
            .find(button => button.getAttribute("aria-label") === label)!
        try {
            expect(heading("a.ts").localName).toBe("h2")
            expect(heading("a.ts").getAttribute("tabindex")).toBe("-1")
            expect(heading("a.ts").textContent).toBe("a.ts")

            // The Viewed box just ticked leaves with its file: focus goes to
            // the heading of the file the view moved on to.
            box("a.ts").focus()
            await act(async () => {
                ;(reactProps(box("a.ts")).onChange as (event: unknown) => void)({ currentTarget: { checked: true } })
            })
            expect(current()).toEqual(["b.ts"])
            expect(dom.document.activeElement).toBe(heading("b.ts"))

            // Next in the toolbar keeps the focus it has.
            const next = control("Next unreviewed")
            next.focus()
            await press(next)
            expect(current()).toEqual(["c.ts"])
            expect(dom.document.activeElement).toBe(next)

            // With nothing focused, as after a `j`, the heading takes it.
            const focused = () => dom.document.activeElement
            dom.document.activeElement = null
            await press(control("Previous unreviewed"))
            expect(current()).toEqual(["b.ts"])
            expect(focused()).toBe(heading("b.ts"))

            // A row of the tree keeps its focus while the reader walks it.
            const row = byClass(mounted.container, "diff-nav-row--file")[2]
            row.focus()
            await press(row)
            expect(current()).toEqual(["c.ts"])
            expect(focused()).toBe(row)
        } finally { await mounted.unmount(); transport.uninstall(); dom.document.activeElement = null }
    })

    // *Keys stay out of text*: a checkbox or radio takes no text, so the
    // keys act while the Viewed box has focus, and stay silent in a field.
    test("the review keys act from the Viewed box and stay silent in the search field", async () => {
        const files = ["a.ts", "b.ts", "c.ts"].map(path => changedFile(path))
        const detail = detailWith([], files)
        const progress = progressFor(files.map((file) => ({ ...viewedHunk(file.newPath!), state: "unviewed" as const, hunks: [false] })))
        const marks: string[] = []
        const transport = installFakeTransport((command, args) => {
            if (command !== "set_file_viewed") { throw Error(command) }
            marks.push(String((args as { path?: string }).path))
            return null
        })
        const document = dom.document as unknown as Record<string, unknown>
        const prototype = FakeElement.prototype as unknown as Record<string, unknown>
        document.querySelector = () => null
        // React sets an input's `type` as a property, which a browser reflects
        // to the attribute and the fake does not.
        const typeOf = (element: FakeElement) =>
            element.getAttribute("type") ?? (element as unknown as { type?: string }).type ?? null
        // `closest` over the selector grammar the view's handler uses: a
        // class, an attribute, or a tag with `:not([type=…])` exclusions.
        const matches = (element: FakeElement, selector: string) => selector.split(",").some((part) => {
            const one = part.trim()
            if (one.startsWith(".")) { return classesOf(element).includes(one.slice(1)) }
            if (one.startsWith("[")) { return element.hasAttribute(one.slice(1, -1)) }
            const [tag, ...nots] = one.split(":not(")
            return element.localName === tag && nots.every((not) =>
                typeOf(element) !== /\[type=(\w+)\]/.exec(not)![1])
        })
        const closest = (start: FakeElement, selector: string): FakeElement | null => {
            if (start.nodeType === 1 && matches(start, selector)) { return start }
            const parent = start.parentNode as FakeElement | null
            return parent ? closest(parent, selector) : null
        }
        prototype.closest = function (this: FakeElement, selector: string) { return closest(this, selector) }
        const mounted = await mountFiles(detail, progress)
        mounted.container.setAttribute("class", "pull-request-view")
        const current = () => byClass(mounted.container, "diff-file")
            .filter(section => !section.hidden).map(section => section.getAttribute("data-file-key"))
        const key = async (name: string, target: FakeElement) => act(async () => {
            dom.document.dispatch("keydown", {
                key: name, altKey: false, ctrlKey: false, metaKey: false, shiftKey: false,
                target, defaultPrevented: false, preventDefault() {},
            })
        })
        try {
            const box = allElements(mounted.container)
                .find(element => element.getAttribute("aria-label") === "Viewed: a.ts")!
            expect(typeOf(box)).toBe("checkbox")
            await key("j", box)
            expect(current()).toEqual(["b.ts"])
            await key("v", allElements(mounted.container)
                .find(element => element.getAttribute("aria-label") === "Viewed: b.ts")!)
            expect(marks).toEqual(["b.ts"])

            const search = allElements(mounted.container)
                .find(element => element.localName === "input" && typeOf(element) === "search")!
            const before = current()
            await key("j", search)
            await key("v", search)
            expect(current()).toEqual(before)
            expect(marks).toEqual(["b.ts"])
        } finally {
            await mounted.unmount()
            transport.uninstall()
            delete document.querySelector
            delete prototype.closest
            dom.document.activeElement = null
        }
    })

    // *Going back a thread*, *The key sheet* (`pr-review-workspace`:
    // *Single-Key Review*).
    test("p goes to the previous thread, ? and the Keys control open the key sheet, and Escape returns focus", async () => {
        const detail = detailWith([])
        const calls: string[] = []
        const transport = installFakeTransport((command) => { throw Error(command) })
        const document = dom.document as unknown as Record<string, unknown>
        const prototype = FakeElement.prototype as unknown as Record<string, unknown>
        // What the view's key handler asks of the page, which the fake lacks.
        document.querySelector = (selector: string) => selector === "dialog[open]"
            ? dom.document.body.findAll("dialog").find((dialog) => dialog.open) ?? null : null
        prototype.closest = () => null
        const mounted = await mountFiles(detail, null, null, () => {}, {
            onNextThread: () => calls.push("next"),
            onPreviousThread: () => calls.push("previous"),
        })
        const key = async (name: string, shiftKey = false) => act(async () => {
            dom.document.dispatch("keydown", {
                key: name, altKey: false, ctrlKey: false, metaKey: false, shiftKey,
                target: null, defaultPrevented: false, preventDefault() {},
            })
        })
        const sheet = () => dom.document.body.findAll("dialog").find((dialog) => classesOf(dialog).includes("pr-keys-sheet"))
        try {
            await key("p")
            await key("n")
            await key("P", true)
            expect(calls).toEqual(["previous", "next"])

            await key("?", true)
            const dialog = sheet()!
            expect(dialog.open).toBe(true)
            expect(dialog.getAttribute("aria-labelledby")).toBe("pr-keys-sheet-title")
            const text = dialog.textContent
            for (const listed of ["Next unreviewed file", "Previous unreviewed file", "Next unresolved thread",
                "Previous unresolved thread", "Show these keys", "Comment on the line", "Up arrow", "Home"]) {
                expect(text).toContain(listed)
            }
            // Its own Close takes focus; the view's keys are silent meanwhile.
            expect(dom.document.activeElement?.textContent).toBe("Close")
            await key("p")
            expect(calls).toEqual(["previous", "next"])
            await act(async () => {
                ;(reactProps(dialog).onKeyDown as (event: unknown) => void)({
                    key: "Escape", preventDefault() {}, stopPropagation() {},
                })
            })
            expect(sheet()).toBeUndefined()

            // The toolbar's Keys control opens it too, and focus returns there.
            const keys = byClass(mounted.container, "pr-keys-control")[0]
            expect(keys.getAttribute("title")).toBe("Keyboard shortcuts (?)")
            keys.focus()
            await press(keys)
            expect(sheet()!.open).toBe(true)
            await act(async () => {
                ;(reactProps(sheet()!).onKeyDown as (event: unknown) => void)({
                    key: "Escape", preventDefault() {}, stopPropagation() {},
                })
            })
            expect(sheet()).toBeUndefined()
            expect(dom.document.activeElement).toBe(keys)
        } finally {
            await mounted.unmount()
            transport.uninstall()
            delete document.querySelector
            delete prototype.closest
            dom.document.activeElement = null
        }
    })

    // `pr-review-workspace`: *Every count agrees*, *Unknown progress shows
    // the total*.
    test("every count agrees in the tab, the header and the toolbar, and unknown progress shows the total", async () => {
        const files = ["a.ts", "b.ts", "c.ts", "d.ts", "e.ts", "bun.lock", "gen.ts"].map(path => changedFile(path))
        const detail = { ...detailWith([], files), unlistedFiles: 37 }
        const states = ["viewed", "unviewed", "unviewed", "unviewed", "unviewed", "skipped", "skipped"] as const
        let progress: ReviewProgress | null = {
            ...progressFor(files.map((file, index) => ({
                ...viewedHunk(file.newPath!), state: states[index], hunks: [states[index] === "viewed"],
            }))),
            viewed: 1, skipped: 2,
        }
        const transport = installFakeTransport(command => {
            if (command === "get_pull_request_detail") { return { kind: "detail", detail } }
            if (command === "get_review_progress") { return progress }
            return null
        })
        const mount = async () => {
            const container = dom.document.createElement("div")
            const root = createRoot(container as unknown as Element)
            await act(async () => root.render(<PullRequestAtAddress address={ADDRESS} resolution={listed()}
                views={[]} links={null} pane={PANE} />))
            await settle()
            const tab = container.findAll("button").find(button => button.getAttribute("id") === "pr-tab-files")!
            await press(tab)
            return { container, root, tab }
        }
        let view = await mount()
        try {
            expect(view.tab.textContent).toBe("Files1/5")
            expect(view.tab.getAttribute("aria-label"))
                .toBe("Files; 44 changed files; 37 files not listed; 1 of 5 files viewed; 2 skipped")
            expect(view.tab.getAttribute("title")).toContain("44 changed files")
            expect(byClass(view.container, "pull-request-view-progress")[0].textContent)
                .toBe("1 of 5 files viewed · 2 skipped")
            expect(byClass(view.container, "pr-files-left")[0].textContent).toBe("4 left4 files left to view")
            await act(async () => view.root.unmount())

            progress = null
            view = await mount()
            expect(view.tab.textContent).toBe("Files44")
            expect(view.tab.getAttribute("aria-label")).toContain("Review progress unavailable")
            expect(byClass(view.container, "pull-request-view-progress")).toHaveLength(0)
            expect(byClass(view.container, "pr-files-left")[0].textContent).toBe("")
        } finally {
            await act(async () => view.root.unmount())
            transport.uninstall()
        }
    })

    test("a hunk's mark that completes the file being read moves on once its progress lands", async () => {
        const files = ["a.ts", "b.ts"].map(path => changedFile(path))
        const detail = detailWith([], files)
        const progressOf = (viewed: boolean) => progressFor(files.map((file) => ({
            ...viewedHunk(file.newPath!),
            state: viewed && file.newPath === "a.ts" ? "viewed" as const : "unviewed" as const,
            hunks: [viewed && file.newPath === "a.ts"],
        })))
        let stored = false
        const transport = installFakeTransport((command) => {
            if (command !== "set_hunk_viewed") { throw Error(command) }
            stored = true
            return null
        })
        const mounted = await mountFiles(detail, progressOf(false), null, () => {}, {
            reloadProgress: () => Promise.resolve(progressOf(stored)),
        })
        const current = () => byClass(mounted.container, "diff-file")
            .filter(section => !section.hidden).map(section => section.getAttribute("data-file-key"))
        try {
            expect(current()).toEqual(["a.ts"])
            const hunkBox = byClass(sectionOf(mounted.container, "a.ts"), "pull-request-view-hunk-mark")[0]
            await act(async () => {
                ;(reactProps(hunkBox).onChange as (event: unknown) => void)({ currentTarget: { checked: true } })
            })
            expect(stored).toBe(true)
            expect(current()).toEqual(["b.ts"])
        } finally { await mounted.unmount(); transport.uninstall() }
    })

    test("a hunk's mark moves on only once every hunk of the file is viewed", async () => {
        const two = { kind: "hunks" as const, hunks: [hunk(), { ...hunk(), oldStart: 40, newStart: 40 }] }
        const files = [changedFile("a.ts", { content: two }), changedFile("b.ts")]
        const detail = detailWith([], files)
        const stored: boolean[] = [false, false]
        const progressNow = () => progressFor(files.map((file) => {
            const hunks = file.newPath === "a.ts" ? [...stored] : [false]
            let state: "viewed" | "partlyViewed" | "unviewed" = "unviewed"
            if (hunks.every(Boolean)) {
                state = "viewed"
            } else if (hunks.some(Boolean)) {
                state = "partlyViewed"
            }
            return { ...viewedHunk(file.newPath!), state, hunks }
        }))
        const transport = installFakeTransport((command, args) => {
            if (command !== "set_hunk_viewed") { throw Error(command) }
            stored[args.hunk as number] = args.viewed as boolean
            return null
        })
        const mounted = await mountFiles(detail, progressNow(), null, () => {}, {
            reloadProgress: () => Promise.resolve(progressNow()),
        })
        const current = () => byClass(mounted.container, "diff-file")
            .filter(section => !section.hidden).map(section => section.getAttribute("data-file-key"))
        const markHunk = async (index: number) => {
            const box = byClass(sectionOf(mounted.container, "a.ts"), "pull-request-view-hunk-mark")[index]
            await act(async () => {
                ;(reactProps(box).onChange as (event: unknown) => void)({ currentTarget: { checked: true } })
            })
            await mounted.rerender(detail, progressNow())
        }
        try {
            expect(current()).toEqual(["a.ts"])
            // One of two hunks: the file is partly viewed, and stays.
            await markHunk(0)
            expect(stored).toEqual([true, false])
            expect(current()).toEqual(["a.ts"])
            // The last hunk: the file is viewed, and the reader moves on.
            await markHunk(1)
            expect(stored).toEqual([true, true])
            expect(current()).toEqual(["b.ts"])
        } finally { await mounted.unmount(); transport.uninstall() }
    })

    test("a group's files sit in its section and are stepped through after the others", async () => {
        const files = ["a.ts", "a.test.ts", "b.ts"].map((path) => changedFile(path))
        const detail = detailWith([], files)
        const progress = {
            ...progressFor(files.map((entry) => ({
                ...viewedHunk(entry.newPath!), state: "unviewed" as const, hunks: [false],
                group: entry.newPath === "a.test.ts" ? "Tests" : null,
            }))),
            groups: ["Tests"],
        }
        const transport = installFakeTransport((command) => { throw Error(command) })
        const mounted = await mountFiles(detail, progress)
        const current = () => byClass(mounted.container, "diff-file")
            .filter(section => !section.hidden).map(section => section.getAttribute("data-file-key"))
        const next = async () => press(byClass(mounted.container, "pr-file-navigation")[0].findAll("button")
            .find(button => button.getAttribute("aria-label") === "Next unreviewed")!)
        try {
            const group = byClass(mounted.container, "diff-nav-row--group")
            expect(group.map((row) => row.getAttribute("aria-label"))).toEqual(["Tests, 1 file"])
            expect(byClass(mounted.container, "diff-nav-row--file").map((row) => row.getAttribute("aria-label")!.split(";")[0]))
                .toEqual(["a.ts", "b.ts", "a.test.ts"])
            expect(current()).toEqual(["a.ts"])
            await next()
            expect(current()).toEqual(["b.ts"])
            await next()
            expect(current()).toEqual(["a.test.ts"])
            await next()
            expect(current()).toEqual(["a.ts"])
        } finally { await mounted.unmount(); transport.uninstall() }
    })

    test("the view opens on the first file that is not skipped, unless a saved place names one", async () => {
        const files = ["bun.lock", "a.test.ts", "a.ts"].map((path) => changedFile(path))
        const detail = detailWith([], files)
        const progress = {
            ...progressFor(files.map((entry) => ({
                ...viewedHunk(entry.newPath!),
                state: entry.newPath === "bun.lock" ? "skipped" as const : "unviewed" as const,
                hunks: [false],
                group: entry.newPath === "a.test.ts" ? "Tests" : null,
            }))),
            groups: ["Tests"],
        }
        const current = (container: FakeElement) => byClass(container, "diff-file")
            .filter(section => !section.hidden).map(section => section.getAttribute("data-file-key"))
        // The skipped file is first in the model and the grouped one second:
        // the first row the tree lists outside Skipped is the ungrouped one.
        const mounted = await mountFiles(detail, progress)
        try {
            expect(current(mounted.container)).toEqual(["a.ts"])
            // A search lists flat, and moves nothing in an untouched view.
            const controls = byClass(mounted.container, "pr-file-controls")[0]
            await act(async () => {
                ;(reactProps(controls.findAll("input")[0]).onChange as (event: unknown) => void)({
                    currentTarget: { value: "a" },
                })
            })
            expect(current(mounted.container)).toEqual(["a.ts"])
        } finally { await mounted.unmount() }
        // Progress unknown: nothing says which file is skipped.
        const unknown = await mountFiles(detail, null)
        try {
            expect(current(unknown.container)).toEqual(["bun.lock"])
            await unknown.rerender(detail, progress)
            expect(current(unknown.container)).toEqual(["a.ts"])
        } finally { await unknown.unmount() }
        const saved = await mountFiles(detail, progress, null, () => {}, { initialPath: "bun.lock" })
        try {
            expect(current(saved.container)).toEqual(["bun.lock"])
        } finally { await saved.unmount() }
    })

    test("a filter keeps the group sections, and a search lists flat", async () => {
        const files = ["a.ts", "a.test.ts", "b.ts", "b.test.ts"].map((path) => changedFile(path))
        const detail = detailWith([], files)
        const progress = {
            ...progressFor(files.map((entry) => ({
                ...viewedHunk(entry.newPath!),
                state: entry.newPath === "b.ts" ? "viewed" as const : "unviewed" as const,
                hunks: [entry.newPath === "b.ts"],
                group: entry.newPath!.endsWith(".test.ts") ? "Tests" : null,
            }))),
            groups: ["Tests"],
        }
        const mounted = await mountFiles(detail, progress)
        const groups = () => byClass(mounted.container, "diff-nav-row--group").map((row) => row.getAttribute("aria-label"))
        const listed = () => byClass(mounted.container, "diff-nav-row--file")
            .map((row) => row.getAttribute("aria-label")!.split(";")[0])
        const controls = byClass(mounted.container, "pr-file-controls")[0]
        try {
            await act(async () => {
                ;(reactProps(controls.findAll("select")[0]).onChange as (event: unknown) => void)({
                    currentTarget: { value: "unreviewed" },
                })
            })
            expect(groups()).toEqual(["Tests, 2 files"])
            expect(listed()).toEqual(["a.ts", "a.test.ts", "b.test.ts"])
            await act(async () => {
                ;(reactProps(controls.findAll("input")[0]).onChange as (event: unknown) => void)({
                    currentTarget: { value: "test" },
                })
            })
            expect(groups()).toEqual([])
            expect(listed()).toEqual(["a.test.ts", "b.test.ts"])
        } finally { await mounted.unmount() }
    })

    test("filtering and completed progress keep the current file and explain disabled navigation", async () => {
        const detail = detailWith([])
        const progress = progressFor(detail.files.map(file => ({
            ...viewedHunk(file.newPath!), state: "unviewed", hunks: [false],
        })))
        const mounted = await mountFiles(detail, progress)
        const current = () => byClass(mounted.container, "diff-file").filter(section => !section.hidden)
        try {
            const a = current()[0]
            const controls = byClass(mounted.container, "pr-file-controls")[0]
            await act(async () => {
                ;(reactProps(controls.findAll("select")[0]).onChange as (event: unknown) => void)({
                    currentTarget: { value: "unreviewed" },
                })
            })
            await mounted.rerender(detail, {
                ...progress, viewed: 2, files: progress.files.map(file => ({ ...file, state: "viewed", hunks: [true] })),
            })
            expect(current()).toEqual([a])
            expect(controls.textContent).toContain("Current file is outside this filter: src/a.ts")
            // Nothing matches, so nothing is listed: the reviewed current
            // file is named by the note, never put back in the tree.
            expect(controls.textContent).toContain("No matching files.")
            expect(byClass(mounted.container, "diff-nav-row--file")).toEqual([])
            for (const button of byClass(mounted.container, "pr-file-navigation")[0].findAll("button")) {
                expect(reactProps(button).disabled).toBe(true)
                expect(button.getAttribute("title")).toBe("No other matching unreviewed files.")
                const description = allElements(mounted.container)
                    .find(element => element.getAttribute("id") === button.getAttribute("aria-describedby"))
                expect(description?.textContent).toBe("No other matching unreviewed files.")
            }
            await mounted.rerender(detail, null)
            expect(current()).toEqual([a])
            expect(byClass(mounted.container, "pr-file-navigation")[0].textContent)
                .toContain("Review progress unavailable.")
        } finally { await mounted.unmount() }
    })

    test("saved selection restores the file and a removed path falls back without reviving later", async () => {
        const detail = detailWith([])
        const mounted = await mountFiles(detail, null, null, () => {}, { initialPath: "src/b.ts" })
        const current = () => byClass(mounted.container, "diff-file")
            .filter(section => !section.hidden).map(section => section.getAttribute("data-file-key"))
        try {
            expect(current()).toEqual(["src/b.ts"])
            await mounted.rerender({ ...detail, files: [detail.files[0]], headCommit: "new-head" }, null)
            expect(current()).toEqual(["src/a.ts"])
            await mounted.rerender(detail, null)
            expect(current()).toEqual(["src/a.ts"])
        } finally { await mounted.unmount() }
    })

    test("workspace capture persists only the visible file, not a later hidden section", async () => {
        const container = dom.document.createElement("div")
        const root = createRoot(container as unknown as Element)
        const key = workspaceKey(REFERENCE, "main")
        writeWorkspace(key, { tab: "overview", place: null })
        function Workspace() {
            const ref = useRef<HTMLDivElement>(null)
            usePullRequestWorkspace(REFERENCE, "main", ref, detailWith([]), workspaceTabs(false))
            return <div ref={ref} style={{ overflowY: "auto" }}>
                <section data-file-key="src/a.ts" hidden />
                <section data-file-key="src/b.ts" />
                <section data-file-key="src/c.ts" hidden />
            </div>
        }
        // Enter Files before mount without requesting any real provider data.
        writeWorkspace(key, { tab: "files", place: null })
        try {
            await act(async () => root.render(<Workspace />))
            ;(g.window as { dispatch: (type: string, event: unknown) => void }).dispatch("pagehide", {})
            expect(readWorkspace(key).place?.path).toBe("src/b.ts")
        } finally { await act(async () => root.unmount()) }
    })

    test("a thread jump selects and reveals its hidden file before reporting success", async () => {
        const savedFrame = g.requestAnimationFrame
        const savedCancel = g.cancelAnimationFrame
        const frames: Array<(time: number) => void> = []
        g.requestAnimationFrame = (callback: (time: number) => void) => frames.push(callback)
        g.cancelAnimationFrame = () => {}
        const outcomes: boolean[] = []
        const detail = detailWith([thread("target", { path: "src/b.ts" })])
        const mounted = await mountFiles(detail, null, null, () => {}, {
            jump: { kind: "thread", id: "target", path: "src/b.ts" },
            onJumpFinished: found => outcomes.push(found),
        })
        try {
            await act(async () => { for (const frame of frames.splice(0)) { frame(0) } })
            expect(sectionOf(mounted.container, "src/a.ts").hidden).toBe(true)
            expect(sectionOf(mounted.container, "src/b.ts").hidden).toBe(false)
            expect(outcomes).toEqual([true])
        } finally {
            await mounted.unmount()
            if (savedFrame === undefined) { delete g.requestAnimationFrame } else { g.requestAnimationFrame = savedFrame }
            if (savedCancel === undefined) { delete g.cancelAnimationFrame } else { g.cancelAnimationFrame = savedCancel }
        }
    })

    test("stale batches refresh once per current model, and old replies cannot refresh its replacement", async () => {
        const pending: ((value: unknown) => void)[] = []
        const requests: Record<string, unknown>[] = []
        const transport = installFakeTransport((command, args) => {
            if (command !== "get_pull_request_file") { throw new Error(`unexpected ${command}`) }
            requests.push(args)
            return new Promise(resolve => { pending.push(resolve) })
        })
        let refreshes = 0
        const files = () => ["a.ts", "b.ts"].map(path => changedFile(path, { content: { kind: "withheld" } }))
        const detail = detailWith([], files())
        const view = await mountFiles(detail, null, null, () => { refreshes++ })
        const load = async (path: string) => {
            await showFile(view.container, path)
            await press(sectionOf(view.container, path).findAll("button")
                .find(button => button.textContent === "Load diff")!)
        }
        try {
            await load("a.ts")
            await load("b.ts")
            expect(requests).toEqual(["a.ts", "b.ts"].map(path => ({
                reference: REFERENCE, path, head: detail.headCommit, base: detail.baseCommit,
            })))
            await act(async () => pending[0]({ kind: "changed" }))
            await settle(1)
            expect(refreshes).toBe(1)
            const replacement = { ...detail, files: files(), headCommit: "new-head" }
            await view.rerender(replacement, null)
            await load("a.ts")
            expect(requests[2].head).toBe("new-head")
            await act(async () => pending[2]({ kind: "changed" }))
            await settle(1)
            expect(refreshes).toBe(2)
            await act(async () => pending[1]({ kind: "changed" }))
            await settle(1)
            expect(refreshes).toBe(2)
        } finally { await view.unmount(); transport.uninstall() }
    })

    test("compact navigator controls retain labels, exact counts and functional search/filter clearing", async () => {
        const detail = detailWith([thread("one")])
        const progress = progressFor(detail.files.map((file) => ({
            ...viewedHunk(file.newPath!), state: "unviewed", hunks: [false],
        })))
        const mounted = await mountFiles(detail, progress)
        try {
            const controls = byClass(mounted.container, "pr-file-controls")[0]
            const search = controls.findAll("input")[0]
            const filter = controls.findAll("select")[0]
            expect(search.parentElement?.textContent).toBe("Find file")
            expect(filter.parentElement?.textContent).toContain("Show files")
            expect(byClass(search.parentElement!, "sr-only")[0].textContent).toBe("Find file")
            expect(byClass(filter.parentElement!, "sr-only")[0].textContent).toBe("Show files")
            expect(search.getAttribute("placeholder")).toBe("Path or filename…")
            // Next unreviewed lives in the diff toolbar alone.
            expect(controls.findAll("button").some((button) =>
                button.getAttribute("aria-label") === "Next unreviewed")).toBe(false)
            expect(byClass(mounted.container, "pr-file-navigation")[0].findAll("button")
                .map((button) => button.getAttribute("aria-label")))
                .toEqual(["Previous unreviewed", "Next unreviewed"])
            expect(byClass(controls, "pr-file-matches")[0].getAttribute("title")).toBe("2 matching files")
            const change = async (control: FakeElement, value: string) => {
                await act(async () => {
                    ;(reactProps(control).onChange as (event: unknown) => void)({ currentTarget: { value } })
                })
            }
            await change(filter, "discussion")
            expect(byClass(controls, "pr-file-matches")[0].getAttribute("title")).toBe("1 matching file")
            await change(search, "missing")
            expect(controls.textContent).toContain("No matching files.")
            expect(byClass(controls, "pr-file-matches")[0].getAttribute("title")).toBe("0 matching files")
            const clear = controls.findAll("button").find((button) => button.textContent === "Clear filters")!
            expect(clear).toBeDefined()
            await press(clear)
            expect(byClass(controls, "pr-file-matches")[0].getAttribute("title")).toBe("2 matching files")
            expect(controls.textContent).not.toContain("No matching files.")
            expect(controls.findAll("button").some((button) => button.textContent === "Clear filters")).toBe(false)
            expect(reactProps(filter).value).toBe("all")
            expect(reactProps(search).value).toBe("")
        } finally {
            await mounted.unmount()
        }
    })

    describe("the default file filter", () => {
        // src/a.ts is viewed with a thread; src/b.ts is unreviewed.
        const detail = detailWith([thread("one")])
        const progress = progressFor(detail.files.map((file) => file.newPath === "src/a.ts"
            ? { ...viewedHunk(file.newPath), state: "viewed" as const }
            : { ...viewedHunk(file.newPath!), state: "unviewed" as const, hunks: [false] }))
        const shown = (mounted: { container: FakeElement }) => {
            const controls = byClass(mounted.container, "pr-file-controls")[0]
            return {
                filter: reactProps(controls.findAll("select")[0]).value,
                matches: byClass(controls, "pr-file-matches")[0].getAttribute("title"),
                clear: controls.findAll("button").find((button) => button.textContent === "Clear filters"),
            }
        }
        const pick = async (mounted: { container: FakeElement }, value: string) => {
            const select = byClass(mounted.container, "pr-file-controls")[0].findAll("select")[0]
            await act(async () => {
                ;(reactProps(select).onChange as (event: unknown) => void)({ currentTarget: { value } })
            })
        }

        test("Files starts on the default, keeping the saved place selected", async () => {
            const mounted = await mountFiles(detail, progress, null, () => {}, {
                defaultFilter: "unreviewed", initialPath: "src/a.ts",
            })
            try {
                expect(shown(mounted).filter).toBe("unreviewed")
                expect(shown(mounted).matches).toBe("1 matching file")
                expect(shown(mounted).clear).toBeDefined()
                expect(sectionOf(mounted.container, "src/a.ts").getAttribute("hidden")).toBeNull()
                // Never selected, so never built.
                expect(hasSection(mounted.container, "src/b.ts")).toBe(false)
            } finally { await mounted.unmount() }
        })

        test("an untouched view follows a new default without moving the selection", async () => {
            const mounted = await mountFiles(detail, progress, null, () => {}, { initialPath: "src/a.ts" })
            try {
                expect(shown(mounted).filter).toBe("all")
                await mounted.setDefault("discussion")
                expect(shown(mounted).filter).toBe("discussion")
                expect(shown(mounted).matches).toBe("1 matching file")
                expect(sectionOf(mounted.container, "src/a.ts").getAttribute("hidden")).toBeNull()
            } finally { await mounted.unmount() }
        })

        test("the reader's pick holds against a later default, and Clear filters picks All", async () => {
            const mounted = await mountFiles(detail, progress, null, () => {}, { defaultFilter: "unreviewed" })
            try {
                await pick(mounted, "discussion")
                await mounted.setDefault("skipped")
                expect(shown(mounted).filter).toBe("discussion")
                await press(shown(mounted).clear!)
                expect(shown(mounted).filter).toBe("all")
                expect(shown(mounted).matches).toBe("2 matching files")
                await mounted.setDefault("unreviewed")
                expect(shown(mounted).filter).toBe("all")
                expect(shown(mounted).clear).toBeUndefined()
            } finally { await mounted.unmount() }
        })

        test("a progress default lists as All until progress is known, offering nothing to clear", async () => {
            const mounted = await mountFiles(detail, null, null, () => {}, { defaultFilter: "unreviewed" })
            try {
                expect(shown(mounted).filter).toBe("all")
                expect(shown(mounted).matches).toBe("2 matching files")
                expect(shown(mounted).clear).toBeUndefined()
                await mounted.rerender(detail, progress)
                expect(shown(mounted).filter).toBe("unreviewed")
                expect(shown(mounted).matches).toBe("1 matching file")
            } finally { await mounted.unmount() }
        })
    })

    describe("files changed since viewed", () => {
        // src/a.ts and src/b.ts both changed since they were viewed; src/a.ts
        // is in a group, so the navigator lists src/b.ts, of no group, first.
        // A dismissal lasts the session, so each test reads its own commits.
        const at = (head: string) => {
            const detail = { ...detailWith([thread("one")]), headCommit: head }
            const progress: ReviewProgress = {
                ...progressFor(detail.files.map((file) => ({
                    ...viewedHunk(file.newPath!),
                    state: "changedSinceViewed" as const,
                    hunks: [false],
                    group: file.newPath === "src/a.ts" ? "Tests" : null,
                }))),
                changedSinceViewed: 2,
                groups: ["Tests"],
                headCommit: head,
            }
            return { detail, progress }
        }
        const notice = (mounted: { container: FakeElement }) =>
            byClass(mounted.container, "pr-changed-notice")[0] ?? null
        const controls = (mounted: { container: FakeElement }) => byClass(mounted.container, "pr-file-controls")[0]
        const filter = (mounted: { container: FakeElement }) => reactProps(controls(mounted).findAll("select")[0]).value
        const search = (mounted: { container: FakeElement }) => reactProps(controls(mounted).findAll("input")[0]).value
        const shownSection = (mounted: { container: FakeElement }) =>
            byClass(mounted.container, "diff-file").filter((section) => section.getAttribute("hidden") === null)
                .map((section) => section.getAttribute("data-file-key"))
        const control = (mounted: { container: FakeElement }, text: string) =>
            notice(mounted)!.findAll("button").find((button) => button.textContent === text)!
        const heading = (mounted: { container: FakeElement }, key: string) =>
            allElements(sectionOf(mounted.container, key)).find((element) => element.hasAttribute("data-file-heading"))!
        /// The toolbar's first enabled control (every element counts as
        /// shown here; the stylesheet hides the narrow pane's disclosure on
        /// a wide one).
        const firstToolbarControl = (mounted: { container: FakeElement }) =>
            byClass(mounted.container, "diff-toolbar")[0].findAll("button")
                .find((button) => !button.hasAttribute("disabled"))!
        const proto = FakeElement.prototype as FakeElement & { getClientRects?: () => unknown[] }
        beforeEach(() => { proto.getClientRects = () => [{}] })
        afterEach(() => { delete proto.getClientRects; dom.document.activeElement = null })

        test("a notice names them, and opening moves neither the filter nor the selection", async () => {
            const { detail, progress } = at("head-open")
            const mounted = await mountFiles(detail, progress, null, () => {}, { initialPath: "src/a.ts" })
            try {
                expect(notice(mounted)?.textContent).toBe("2 files changed since you viewed them Show them Dismiss")
                expect(control(mounted, "Dismiss").getAttribute("aria-label")).toBe("Dismiss the changed files notice")
                const sentence = notice(mounted)!.findAll("span")[0]
                expect(control(mounted, "Show them").getAttribute("aria-describedby")).toBe(sentence.getAttribute("id"))
                expect(sentence.textContent).toBe("2 files changed since you viewed them")
                expect(filter(mounted)).toBe("all")
                expect(shownSection(mounted)).toEqual(["src/a.ts"])
            } finally { await mounted.unmount() }
        })

        test("Show them clears the search, filters to them, selects and focuses the first", async () => {
            const { detail, progress } = at("head-show")
            const mounted = await mountFiles(detail, progress, null, () => {}, { initialPath: "src/a.ts" })
            try {
                await act(async () => {
                    ;(reactProps(controls(mounted).findAll("input")[0]).onChange as (event: unknown) => void)(
                        { currentTarget: { value: "a.ts" } })
                })
                const show = control(mounted, "Show them")
                show.focus()
                await press(show)
                expect(filter(mounted)).toBe("changed")
                expect(search(mounted)).toBe("")
                expect(shownSection(mounted)).toEqual(["src/b.ts"])
                expect(notice(mounted)).toBeNull()
                expect(dom.document.activeElement).toBe(heading(mounted, "src/b.ts"))
            } finally { await mounted.unmount() }
        })

        test("Show them on the file already shown focuses the toolbar", async () => {
            const { detail, progress } = at("head-same")
            const mounted = await mountFiles(detail, progress, null, () => {}, { initialPath: "src/b.ts" })
            try {
                const show = control(mounted, "Show them")
                show.focus()
                await press(show)
                expect(shownSection(mounted)).toEqual(["src/b.ts"])
                expect(dom.document.activeElement).toBe(firstToolbarControl(mounted))
            } finally { await mounted.unmount() }
        })

        test("Dismiss focuses the toolbar, and the notice stays away on reopening at these commits", async () => {
            const { detail, progress } = at("head-dismiss")
            const mounted = await mountFiles(detail, progress)
            try {
                const dismiss = control(mounted, "Dismiss")
                dismiss.focus()
                await press(dismiss)
                expect(notice(mounted)).toBeNull()
                expect(filter(mounted)).toBe("all")
                expect(dom.document.activeElement).toBe(firstToolbarControl(mounted))
                await mounted.rerender(detail, { ...progress })
                expect(notice(mounted)).toBeNull()
            } finally { await mounted.unmount() }
            // The same pull request opened again at the same commits.
            const reopened = await mountFiles(detail, progress)
            try {
                expect(notice(reopened)).toBeNull()
                // A push brings it back.
                const pushed = at("head-dismiss-pushed")
                await reopened.rerender(pushed.detail, pushed.progress)
                expect(notice(reopened)?.textContent).toContain("2 files changed since you viewed them")
            } finally { await reopened.unmount() }
        })

        test("no notice while progress is unknown, for other commits, or with nothing changed", async () => {
            const { detail, progress } = at("head-none")
            const mounted = await mountFiles(detail, null)
            try {
                expect(notice(mounted)).toBeNull()
                await mounted.rerender(detail, { ...progress, headCommit: "old-head" })
                expect(notice(mounted)).toBeNull()
                await mounted.rerender(detail, { ...progress, changedSinceViewed: 0 })
                expect(notice(mounted)).toBeNull()
            } finally { await mounted.unmount() }
        })
    })

    // `pull-request-viewer`: *A pull request cannot skip its own files*.
    test("Files notes a pull request that changes .gitattributes, above its file list, and no other", async () => {
        const note = (mounted: { container: FakeElement }) =>
            byClass(mounted.container, "pr-gitattributes-note")[0] ?? null
        const changing = detailWith([], [
            changedFile(".gitattributes", { oldPath: null, status: { kind: "added" } }),
            changedFile("src/a.ts"),
        ])
        const mounted = await mountFiles(changing)
        try {
            expect(note(mounted)?.textContent)
                .toBe("This pull request changes .gitattributes; generated files follow the base branch's")
            const files = byClass(mounted.container, "pull-request-view-files")[0]
            const children = files.children as FakeElement[]
            const at = (className: string) =>
                children.findIndex((child) => (child.getAttribute("class") ?? "").split(" ").includes(className))
            expect(at("pr-gitattributes-note")).toBeLessThan(at("diff-view"))
            await mounted.rerender(detailWith([], [changedFile("src/a.ts"), changedFile("docs/.gitattributes")]), null)
            expect(note(mounted)).toBeNull()
        } finally { await mounted.unmount() }
    })

    // `pull-request-viewer`: *A generated file is counted and collapsed*: a generated file
    // is labelled, marked in its row, starts collapsed once and stays a file
    // to view, counted and reached by Next.
    test("a generated file is labelled and starts collapsed once, and stays a file to view", async () => {
        const files = [changedFile("dist/app.js"), changedFile("src/a.ts")]
        const generated = (path: string) => ({ ...viewedHunk(path), state: "unviewed" as const, hunks: [false], generated: true })
        const plain = (path: string) => ({ ...viewedHunk(path), state: "unviewed" as const, hunks: [false] })
        const progress = progressFor([generated("dist/app.js"), plain("src/a.ts")])
        const mounted = await mountFiles(detailWith([], files), progress, null, () => {}, { initialPath: "dist/app.js" })
        const toggle = () => byClass(sectionOf(mounted.container, "dist/app.js"), "diff-file-toggle")[0]
        try {
            const section = sectionOf(mounted.container, "dist/app.js")
            expect(byClass(section, "pull-request-view-generated")[0]?.textContent).toBe("Generated (.gitattributes)")
            expect(byClass(section, "pull-request-view-skip")).toHaveLength(0)
            expect(toggle().getAttribute("aria-expanded")).toBe("false")
            const rows = byClass(mounted.container, "diff-nav-row--file")
            expect(rows.map((row) => byClass(row, "pr-file-generated").length)).toEqual([1, 0])
            expect(rows[0].getAttribute("title")).toContain("Unreviewed · Generated (.gitattributes)")
            expect(byClass(mounted.container, "diff-nav-group")).toHaveLength(0)
            expect(mounted.container.textContent).toContain("2 left")
            await press(toggle())
            expect(toggle().getAttribute("aria-expanded")).toBe("true")
            // A later read, a push included, leaves the reader's expansion.
            await mounted.rerender(detailWith([], files), { ...progressFor([generated("dist/app.js"), plain("src/a.ts")]), headCommit: "head2" })
            expect(toggle().getAttribute("aria-expanded")).toBe("true")
        } finally { await mounted.unmount() }
    })

    // `pull-request-viewer`: *GitHub Viewed Marks Can Be Imported*.
    describe("viewed marks brought over from GitHub", () => {
        // GitHub reports four of five files viewed, and one it does not list;
        // here a.ts is unviewed, b.ts partly viewed, c.ts viewed, d.ts changed
        // since viewed, and e.ts unviewed and not reported. The session set
        // outlives a mount, so each test reads its own commits.
        const PATHS = ["a.ts", "b.ts", "c.ts", "d.ts", "e.ts"]
        const STATES = ["unviewed", "partlyViewed", "viewed", "changedSinceViewed", "unviewed"] as const
        const files = PATHS.map((path) => changedFile(path))
        const progressAt = (head: string, viewed: readonly string[] = []): ReviewProgress => {
            const states = PATHS.map((path, index) => viewed.includes(path) ? "viewed" as const : STATES[index])
            return {
                ...progressFor(files.map((file, index) => ({
                    ...viewedHunk(file.newPath!),
                    state: states[index],
                    hunks: [states[index] === "viewed"],
                }))),
                viewed: states.filter((state) => state === "viewed").length,
                changedSinceViewed: 1,
                headCommit: head,
            }
        }
        const at = (head: string) => ({
            detail: {
                ...detailWith([], files),
                headCommit: head,
                providerViewed: ["a.ts", "b.ts", "c.ts", "d.ts", "../x.ts"],
            },
            progress: progressAt(head),
        })
        const notice = (mounted: { container: FakeElement }) =>
            byClass(mounted.container, "pr-import-notice")[0] ?? null
        const control = (mounted: { container: FakeElement }, text: string) =>
            notice(mounted)!.findAll("button").find((button) => button.textContent === text)!
        const shownSection = (mounted: { container: FakeElement }) =>
            byClass(mounted.container, "diff-file").filter((section) => section.getAttribute("hidden") === null)
                .map((section) => section.getAttribute("data-file-key"))
        const expanded = (mounted: { container: FakeElement }, key: string) =>
            byClass(sectionOf(mounted.container, key), "diff-file-toggle")[0].getAttribute("aria-expanded")
        const firstToolbarControl = (mounted: { container: FakeElement }) =>
            byClass(mounted.container, "diff-toolbar")[0].findAll("button")
                .find((button) => !button.hasAttribute("disabled"))!
        /// Records each command and each progress read in one list, in the
        /// order they happen; a write of a path in `refuse` is refused.
        const recording = (refuse: readonly string[] = []) => {
            const calls: unknown[] = []
            const transport = installFakeTransport((command, args) => {
                calls.push([command, args.path, args.viewed, args.head, args.base])
                if (command !== "set_file_viewed") { throw Error(command) }
                if (refuse.includes(args.path as string)) { throw Error("the store is read-only") }
                return null
            })
            return { calls, transport }
        }
        /// Lets every write and progress read of a sequence of marks land.
        const settled = () => act(async () => {
            for (let turn = 0; turn < 20; turn++) { await new Promise((resolve) => { setTimeout(resolve, 0) }) }
        })
        const proto = FakeElement.prototype as FakeElement & { getClientRects?: () => unknown[] }
        beforeEach(() => { proto.getClientRects = () => [{}] })
        afterEach(() => { delete proto.getClientRects; dom.document.activeElement = null })

        test("a notice counts the files unviewed or partly viewed here, and marks nothing by itself", async () => {
            const { detail, progress } = at("head-import-open")
            const { calls, transport } = recording()
            const mounted = await mountFiles(detail, progress)
            try {
                expect(notice(mounted)?.textContent)
                    .toBe("2 files you marked viewed on GitHub aren't viewed here Mark them viewed Dismiss")
                expect(control(mounted, "Dismiss").getAttribute("aria-label"))
                    .toBe("Dismiss the GitHub viewed marks notice")
                const sentence = notice(mounted)!.findAll("span")[0]
                expect(sentence.textContent).toBe("2 files you marked viewed on GitHub aren't viewed here")
                expect(control(mounted, "Mark them viewed").getAttribute("aria-describedby"))
                    .toBe(sentence.getAttribute("id"))
                await mounted.rerender(detail, { ...progress })
                await settled()
                expect(calls).toEqual([])
            } finally { await mounted.unmount(); transport.uninstall() }
        })

        test("Mark them viewed writes each in turn, quietly: the file shown stays selected and open", async () => {
            const head = "head-import-mark"
            const { detail, progress } = at(head)
            const { calls, transport } = recording()
            const reloads: ReviewProgress[] = [progressAt(head, ["a.ts"]), progressAt(head, ["a.ts", "b.ts"])]
            const mounted = await mountFiles(detail, progress, null, () => {}, {
                initialPath: "a.ts",
                reloadProgress: () => {
                    calls.push("reload")
                    return Promise.resolve(reloads.shift() ?? null)
                },
            })
            try {
                expect(expanded(mounted, "a.ts")).toBe("true")
                const mark = control(mounted, "Mark them viewed")
                mark.focus()
                await press(mark)
                // Every file offered is taken at once: the notice leaves,
                // and focus goes to the toolbar.
                expect(notice(mounted)).toBeNull()
                expect(dom.document.activeElement).toBe(firstToolbarControl(mounted))
                await settled()
                expect(calls).toEqual([
                    ["set_file_viewed", "a.ts", true, head, "base1"],
                    "reload",
                    ["set_file_viewed", "b.ts", true, head, "base1"],
                    "reload",
                ])
                // The progress after the first write shows a.ts viewed, and
                // an import neither moves on nor collapses it.
                expect(shownSection(mounted)).toEqual(["a.ts"])
                expect(expanded(mounted, "a.ts")).toBe("true")
                expect(notice(mounted)).toBeNull()
                expect(byClass(mounted.container, "pr-changed-notice")).toHaveLength(1)
            } finally { await mounted.unmount(); transport.uninstall() }
        })

        test("a file whose write is refused is offered again", async () => {
            const head = "head-import-refused"
            const { detail, progress } = at(head)
            const { calls, transport } = recording(["a.ts"])
            // b.ts's write lands; a.ts's is refused.
            const mounted = await mountFiles(detail, progress, null, () => {}, {
                reloadProgress: () => Promise.resolve(progressAt(head, ["b.ts"])),
            })
            try {
                await press(control(mounted, "Mark them viewed"))
                await settled()
                expect(calls.map((call) => (call as unknown[])[1])).toEqual(["a.ts", "b.ts"])
                // The progress after the writes, as the view's next read brings it.
                await mounted.rerender(detail, progressAt(head, ["b.ts"]))
                expect(notice(mounted)?.textContent)
                    .toBe("1 file you marked viewed on GitHub isn't viewed here Mark it viewed Dismiss")
            } finally { await mounted.unmount(); transport.uninstall() }
        })

        test("a taken file stays taken when unmarked here; a later GitHub mark is offered", async () => {
            const head = "head-import-later"
            const { detail, progress } = at(head)
            const { transport } = recording()
            const mounted = await mountFiles(detail, progress, null, () => {}, {
                reloadProgress: () => Promise.resolve(progressAt(head, ["a.ts", "b.ts"])),
            })
            try {
                await press(control(mounted, "Mark them viewed"))
                await settled()
                // The reader unmarks a.ts here: it is not offered again.
                await mounted.rerender(detail, progressAt(head, ["b.ts"]))
                expect(notice(mounted)).toBeNull()
                // A re-read at the same head reports e.ts viewed on GitHub.
                await mounted.rerender({ ...detail, providerViewed: [...detail.providerViewed, "e.ts"] },
                    progressAt(head, ["b.ts"]))
                expect(notice(mounted)?.textContent)
                    .toBe("1 file you marked viewed on GitHub isn't viewed here Mark it viewed Dismiss")
            } finally { await mounted.unmount(); transport.uninstall() }
        })

        test("Dismiss leaves the other notice, and holds for these commits only", async () => {
            const { detail, progress } = at("head-import-dismiss")
            const { calls, transport } = recording()
            const mounted = await mountFiles(detail, progress)
            try {
                const dismiss = control(mounted, "Dismiss")
                dismiss.focus()
                await press(dismiss)
                expect(notice(mounted)).toBeNull()
                expect(byClass(mounted.container, "pr-changed-notice")).toHaveLength(1)
                expect(dom.document.activeElement).toBe(firstToolbarControl(mounted))
                expect(calls).toEqual([])
            } finally { await mounted.unmount(); transport.uninstall() }
            const reopened = await mountFiles(detail, progress)
            try {
                expect(notice(reopened)).toBeNull()
                const pushed = at("head-import-pushed")
                await reopened.rerender(pushed.detail, pushed.progress)
                expect(notice(reopened)?.textContent).toContain("2 files you marked viewed on GitHub")
            } finally { await reopened.unmount() }
        })

        test("past the first 100 files the notice says its count is of those", async () => {
            const many = Array.from({ length: 101 }, (_, index) => changedFile(`f${index}.ts`))
            const detail = { ...detailWith([], many), headCommit: "head-import-many", providerViewed: ["f3.ts"] }
            const progress = {
                ...progressFor(many.map((file) => ({ ...viewedHunk(file.newPath!), state: "unviewed" as const, hunks: [false] }))),
                headCommit: "head-import-many",
            }
            const mounted = await mountFiles(detail, progress)
            try {
                expect(notice(mounted)?.textContent).toBe(
                    "1 file you marked viewed on GitHub isn't viewed here (of the first 100 files) Mark it viewed Dismiss")
            } finally { await mounted.unmount() }
        })

        test("no notice with nothing reported, nothing left to import, or progress unknown", async () => {
            const { detail, progress } = at("head-import-none")
            const mounted = await mountFiles({ ...detail, providerViewed: [] }, progress)
            try {
                expect(notice(mounted)).toBeNull()
                await mounted.rerender({ ...detail, providerViewed: ["c.ts", "d.ts"] }, progress)
                expect(notice(mounted)).toBeNull()
                await mounted.rerender(detail, null)
                expect(notice(mounted)).toBeNull()
                await mounted.rerender(detail, progress)
                expect(notice(mounted)?.textContent).toContain("2 files")
            } finally { await mounted.unmount() }
        })
    })

    test("missing and stale progress keep honest icons, usable non-progress filters and an explained Next", async () => {
        const detail = detailWith([thread("one")])
        const mounted = await mountFiles(detail)
        try {
            for (const progress of [
                null,
                { ...progressFor(detail.files.map((file) => viewedHunk(file.newPath!))), headCommit: "old-head" },
                { ...progressFor(detail.files.map((file) => viewedHunk(file.newPath!))), baseCommit: "old-base" },
            ]) {
                await mounted.rerender(detail, progress)
                const controls = byClass(mounted.container, "pr-file-controls")[0]
                const filter = controls.findAll("select")[0]
                expect(filter.findAll("option").map((option) => [option.textContent, reactProps(option).disabled]))
                    .toEqual([
                        ["All", false], ["Unreviewed", true], ["Changed since review", true],
                        ["Has discussion", false], ["Skipped", true],
                    ])
                expect(controls.textContent).toContain("Review progress unavailable.")
                for (const button of byClass(mounted.container, "pr-file-navigation")[0].findAll("button")) {
                    expect(reactProps(button).disabled).toBe(true)
                    expect(button.getAttribute("title")).toBe("Review progress unavailable.")
                }
                expect(byClass(mounted.container, "pr-file-review")
                    .every((marker) => marker.getAttribute("data-review-state") === "unknown")).toBe(true)
            }
        } finally {
            await mounted.unmount()
        }
    })

    test("a file leaving Unreviewed stays mounted with its thread context", async () => {
        const detail = detailWith([thread("current")])
        const progress: ReviewProgress = {
            files: detail.files.map((file) => ({
                path: file.newPath ?? file.oldPath ?? "", state: "unviewed",
                keyedByHead: false, hunks: [false], matched: null, reason: null, generated: false, included: false, group: null,
            })),
            viewed: 0, changedSinceViewed: 0, skipped: 0, total: detail.files.length,
            lastMarkedHead: null, headCommit: detail.headCommit, baseCommit: detail.baseCommit,
            groups: [],
        }
        const mounted = await mountFiles(detail, progress)
        try {
            const section = sectionOf(mounted.container, "src/a.ts")
            const filter = mounted.container.findAll("select")[0]!
            await act(async () => {
                const change = reactProps(filter).onChange as (event: unknown) => void
                change({ currentTarget: { value: "unreviewed" } })
            })
            await mounted.rerender(detail, {
                ...progress, viewed: 1, files: progress.files.map((file) =>
                    file.path === "src/a.ts" ? { ...file, state: "viewed", hunks: [true] } : file),
            })
            expect(sectionOf(mounted.container, "src/a.ts")).toBe(section)
            expect(byClass(section, "pull-request-view-thread")).toHaveLength(1)
        } finally {
            await mounted.unmount()
        }
    })

    test("a jump to a thread removed by a refresh reports a missing target without guessing a line", async () => {
        const savedFrame = g.requestAnimationFrame
        const savedCancel = g.cancelAnimationFrame
        const frames: Array<(time: number) => void> = []
        g.requestAnimationFrame = (callback: (time: number) => void) => frames.push(callback)
        g.cancelAnimationFrame = () => {}
        const container = dom.document.createElement("div")
        const root = createRoot(container as unknown as Element)
        const outcomes: boolean[] = []
        try {
            await act(async () => root.render(<PullRequestFiles
                detail={detailWith([])} reference={REFERENCE} progress={null}
                reloadProgress={() => Promise.resolve(null)} onFileRefused={() => {}}
                jump={{ kind: "thread", id: "deleted-thread", path: "removed.ts" }}
                onJumpFinished={(found) => outcomes.push(found)}
            />))
            await act(async () => {
                for (const frame of frames.splice(0)) { frame(0) }
            })
            expect(outcomes).toEqual([false])
            expect(byClass(container, "pull-request-view-thread")).toHaveLength(0)
        } finally {
            await act(async () => root.unmount())
            if (savedFrame === undefined) { delete g.requestAnimationFrame }
            else { g.requestAnimationFrame = savedFrame }
            if (savedCancel === undefined) { delete g.cancelAnimationFrame }
            else { g.cancelAnimationFrame = savedCancel }
        }
    })

    test("a current thread and its reply sit on their line, each side apart", async () => {
        const parent = thread("parent", {
            comments: [comment("parent-1", { body: "This needs a guard." })],
        })
        const reply = thread("reply", {
            comments: [comment("reply-1", { body: "Added one." })],
        })
        const oldSide = thread("old", { side: "old", line: 21 })
        const mounted = await mountFiles(detailWith([parent, reply, oldSide]))
        try {
            const a = sectionOf(mounted.container, "src/a.ts")
            expect(slotLabels(a)).toEqual(["old line 21", "new line 22"])
            expect(byClass(a, "diff-file-preamble")).toHaveLength(0)
            const [oldSlot, newSlot] = slotTexts(a)
            // The file's header names the path; a thread inside the file says
            // only where on it, and keeps the path in its accessible name
            // (`pr-review-workspace`: *A Thread in Its File Names No Path*).
            expect(oldSlot).not.toContain("src/a.ts")
            expect(
                byClass(a, "pull-request-view-thread").every((section) =>
                    (section.getAttribute("aria-label") ?? "").startsWith("Review thread on src/a.ts, "),
                ),
            ).toBe(true)
            expect(oldSlot).toContain("old line 21")
            expect(oldSlot).toContain("Body of old-1")
            expect(newSlot).toContain("new line 22")
            expect(newSlot).toContain("This needs a guard.")
            expect(newSlot).toContain("Added one.")
            expect(byClass(a, "pull-request-view-thread")).toHaveLength(3)
        } finally {
            await mounted.unmount()
        }
    })

    // `pull-request-viewer`: *A ranged thread renders at its last line*.
    test("a current ranged thread sits on its last line, its heading naming the range", async () => {
        const ranged = thread("ranged", { startSide: "new", startLine: 20 })
        const mounted = await mountFiles(detailWith([ranged]))
        try {
            const a = sectionOf(mounted.container, "src/a.ts")
            expect(byClass(a, "diff-file-preamble")).toHaveLength(0)
            expect(slotLabels(a)).toEqual(["new line 22"])
            expect(slotTexts(a)[0]).toContain("new lines 20–22")
        } finally {
            await mounted.unmount()
        }
    })

    // `pull-request-viewer`: *Suggested Changes Render as Changes*.
    test("a suggestion in a thread on current lines shows those lines removed and its own added", async () => {
        const suggesting = thread("suggesting", {
            comments: [comment("suggesting-1", { body: "Rename it:\n\n```suggestion\nconst renamed = 1\n```" })],
        })
        const mounted = await mountFiles(detailWith([suggesting]))
        try {
            const a = sectionOf(mounted.container, "src/a.ts")
            const suggestion = byClass(a, "pr-suggestion")
            expect(suggestion).toHaveLength(1)
            expect(suggestion[0]!.textContent).toContain("Suggested change")
            const removed = byClass(suggestion[0]!, "pr-suggestion-line--removed")
            const added = byClass(suggestion[0]!, "pr-suggestion-line--added")
            expect(removed.map((row) => row.textContent)).toEqual(["-Removed: added line"])
            expect(added.map((row) => row.textContent)).toEqual(["+Added: const renamed = 1"])
        } finally {
            await mounted.unmount()
        }
    })

    test("a suggestion in an outdated thread shows its own lines alone", async () => {
        const outdated = thread("outdated", {
            outdated: true,
            originalLine: 22,
            comments: [comment("outdated-1", { body: "```suggestion\nconst renamed = 1\n```" })],
        })
        const mounted = await mountFiles(detailWith([outdated]))
        try {
            const a = sectionOf(mounted.container, "src/a.ts")
            const suggestion = byClass(a, "pr-suggestion")
            expect(suggestion).toHaveLength(1)
            expect(byClass(suggestion[0]!, "pr-suggestion-line--removed")).toHaveLength(0)
            expect(byClass(suggestion[0]!, "pr-suggestion-line--added")).toHaveLength(1)
        } finally {
            await mounted.unmount()
        }
    })

    test("outdated, missing-line and unrendered ranged threads keep the file's preamble", async () => {
        const ranged = thread("ranged", { startSide: "new", startLine: 90, line: 99 })
        const outdated = thread("outdated", { outdated: true, originalLine: 22 })
        const missing = thread("missing", { line: 99 })
        const mounted = await mountFiles(detailWith([ranged, outdated, missing]))
        try {
            const a = sectionOf(mounted.container, "src/a.ts")
            expect(byClass(a, "diff-line-slot")).toHaveLength(0)
            const preamble = byClass(a, "diff-file-preamble")[0]
            expect(preamble).toBeDefined()
            expect(preamble!.textContent).toContain("new lines 90–99")
            expect(preamble!.textContent).toContain("originally new line 22")
            expect(preamble!.textContent).toContain("new line 99")
            expect(preamble!.textContent).not.toContain("src/a.ts")
            expect(byClass(preamble!, "pull-request-view-thread")).toHaveLength(3)
        } finally {
            await mounted.unmount()
        }
    })

    test("a folded hunk keeps its threads in the preamble", async () => {
        const onLine = thread("folded")
        const mounted = await mountFiles(
            detailWith([onLine]),
            progressFor([viewedHunk("src/a.ts")]),
        )
        try {
            const a = sectionOf(mounted.container, "src/a.ts")
            expect(byClass(a, "diff-hunk-fold")[0]?.textContent).toBe("Show 3 lines")
            expect(byClass(a, "diff-line-slot")).toHaveLength(0)
            expect(byClass(a, "diff-file-preamble")[0]?.textContent).toContain("new line 22")
        } finally {
            await mounted.unmount()
        }
    })

    test("a withheld file's thread waits in its preamble", async () => {
        const withheld = changedFile("src/big.ts", { content: { kind: "withheld" } })
        const waiting = thread("waiting", { path: "src/big.ts", line: 5 })
        const mounted = await mountFiles(detailWith([waiting], [withheld]))
        try {
            const big = sectionOf(mounted.container, "src/big.ts")
            expect(byClass(big, "diff-line-slot")).toHaveLength(0)
            expect(byClass(big, "diff-file-preamble")[0]?.textContent).toContain("new line 5")
        } finally {
            await mounted.unmount()
        }
    })

    test("a minimised comment stays collapsed on its line, in the preamble and after the files", async () => {
        const onLine = thread("line", {
            path: "src/b.ts",
            comments: [comment("line-1", { body: "On the line.", minimizedReason: "spam" })],
        })
        const inPreamble = thread("preamble", {
            outdated: true,
            originalLine: 22,
            comments: [
                comment("pre-1", { body: "In the preamble.", minimizedReason: "outdated" }),
            ],
        })
        const afterFiles = thread("unlisted", {
            path: "src/gone.ts",
            line: 3,
            comments: [comment("un-1", { body: "After the files.", minimizedReason: "" })],
        })
        const mounted = await mountFiles(detailWith([onLine, inPreamble, afterFiles]))
        try {
            await showFile(mounted.container, "src/b.ts")
            const b = sectionOf(mounted.container, "src/b.ts")
            const onLineSlot = byClass(b, "diff-line-slot")[0]!
            const preamble = byClass(sectionOf(mounted.container, "src/a.ts"), "diff-file-preamble")[0]!
            const unlisted = byClass(mounted.container, "pull-request-view-unlisted-threads")[0]!
            const folded = [
                [onLineSlot, minimisedText("spam"), "On the line."],
                [preamble, minimisedText("outdated"), "In the preamble."],
                [unlisted, minimisedText(""), "After the files."],
            ] as const
            for (const [location, summary, body] of folded) {
                const details = byClass(location, "pull-request-view-minimised")
                expect(details).toHaveLength(1)
                expect(details[0]!.textContent).toContain(summary)
                expect(details[0]!.textContent).toContain(body)
                expect(details[0]!.hasAttribute("open")).toBe(false)
            }
        } finally {
            await mounted.unmount()
        }
    })

    test("a thread on a file not listed follows the diff", async () => {
        const unlisted = thread("gone", { path: "src/gone.ts", line: 3 })
        const mounted = await mountFiles(detailWith([unlisted]))
        try {
            const elements = allElements(mounted.container)
            const diff = elements.find((element) => classesOf(element).includes("diff-view"))
            const section = elements.find((element) =>
                classesOf(element).includes("pull-request-view-unlisted-threads"),
            )
            expect(diff).toBeDefined()
            expect(section).toBeDefined()
            expect(elements.indexOf(section!)).toBeGreaterThan(elements.indexOf(diff!))
            expect(section!.textContent).toContain("src/gone.ts")
            expect(section!.textContent).toContain("new line 3")
            expect(section!.textContent).toContain("Body of gone-1")
        } finally {
            await mounted.unmount()
        }
    })


// -------------------------------------------------------------------------
// Draft comments, replies and line affordances
// -------------------------------------------------------------------------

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

/// Selects the file `path` from the navigator, as a reader's click does,
/// which builds its section.
async function showFile(container: FakeElement, path: string): Promise<void> {
    const name = path.slice(path.lastIndexOf("/") + 1)
    const row = byClass(container, "diff-nav-row--file").find((candidate) =>
        candidate.getAttribute("aria-label")?.split(";")[0] === path ||
        (candidate.getAttribute("aria-label") === null && candidate.textContent.includes(name)))
    if (row === undefined) { throw new Error(`no navigator row for ${path}`) }
    await press(row)
}

async function press(element: FakeElement): Promise<void> {
    const onClick = reactProps(element).onClick
    if (typeof onClick !== "function") { throw new Error("the element has no click handler") }
    await act(async () => {
        ;(onClick as (event: unknown) => void)({ currentTarget: element, target: element })
    })
}

async function type(element: FakeElement, value: string): Promise<void> {
    const onChange = reactProps(element).onChange
    if (typeof onChange !== "function") { throw new Error("the element has no change handler") }
    await act(async () => {
        ;(onChange as (event: unknown) => void)({ currentTarget: { value } })
    })
}

function named(root: FakeElement, label: string): FakeElement | undefined {
    return allElements(root).find(
        (element) => element.getAttribute("aria-label") === label,
    )
}

function slotCellIndex(section: FakeElement, label: string): number {
    const slot = byClass(section, "diff-line-slot").find(
        (element) => element.getAttribute("aria-label") === label,
    )
    if (slot === undefined) { throw new Error(`no slot for ${label}`) }
    const cell = slot.parentNode as FakeElement
    const row = cell.parentNode as FakeElement
    const cells = row.childNodes.filter(
        (node): node is FakeElement =>
            node instanceof FakeElement && classesOf(node).includes("diff-line-slot-cell"),
    )
    return cells.indexOf(cell)
}

function useSplitLayout(): void {
    g.localStorage = {
        getItem: (key: string) => (key === DIFF_LAYOUT_STORAGE_KEY ? "split" : null),
        setItem: () => {},
    }
}

describe("draft comments and replies render where their anchor is", () => {
    for (const layout of ["unified", "split"] as const) {
        test(`a loaded large diff offers comments and places its threads and drafts on their lines, ${layout}`, async () => {
            if (layout === "split") { useSplitLayout() }
            const path = "src/big.ts"
            const withheld = changedFile(path, { content: { kind: "withheld" } })
            const loaded = changedFile(path)
            const waiting = thread("waiting", { path })
            const item = placedInlineItem("existing", path, "old", 21)
            const { editor, opened } = composingEditor({ draft: draftWith([item]) })
            const transport = installFakeTransport((command) => {
                if (command !== "get_pull_request_file") { throw new Error(`unexpected ${command}`) }
                return { kind: "file", file: loaded }
            })
            const detail = detailWith([waiting], [withheld, changedFile("src/a.ts")])
            const mounted = await mountFiles(detail, null, editor)
            try {
                const big = sectionOf(mounted.container, path)
                expect(commentActionLabels(big)).toEqual([])
                expect(byClass(big, "diff-file-preamble")[0].textContent).toContain("Draft existing")
                await press(big.findAll("button").find(button => button.textContent === "Load diff")!)
                expect(big.textContent).toContain("added line")
                expect(commentActionLabels(big)).toEqual([
                    `Comment on new line 20 of ${path}`,
                    `Comment on old line 21 of ${path}`,
                    `Comment on new line 22 of ${path}`,
                ])
                expect(slotLabels(big)).toEqual(["old line 21", "new line 22"])
                expect(byClass(big, "diff-file-preamble")).toHaveLength(0)

                const label = `Comment on new line 22 of ${path}`
                await press(named(big, label)!)
                expect(opened.anchor).toEqual({ path, side: "new", line: 22 })
                await mounted.setEditor(fakeEditor({ draft: editor.draft, composing: opened.anchor }))
                const composer = byClass(big, "pull-request-composer-line")[0]
                expect(composer).toBeDefined()
                await type(composer.findAll("textarea")[0], "Check this large diff")
                await mounted.rerender(detail, progressFor([{
                    ...viewedHunk("src/a.ts"), hunks: [false],
                }]))
                expect(byClass(big, "pull-request-composer-line")[0]).toBe(composer)
                expect(composer.findAll("textarea")[0].value).toBe("Check this large diff")
                expect(withheld.content.kind).toBe("withheld")
            } finally {
                await mounted.unmount()
                transport.uninstall()
            }
        })
    }

    test("a placed draft comment sits in its new-side line slot, unified", async () => {
        const item = placedInlineItem("d1", "src/a.ts", "new", 22)
        const editor = fakeEditor({ draft: draftWith([item]), canInline: false })
        const mounted = await mountFiles(
            detailWith([], [changedFile("src/a.ts")]),
            null,
            editor,
        )
        try {
            const a = sectionOf(mounted.container, "src/a.ts")
            expect(slotLabels(a)).toEqual(["new line 22"])
            expect(slotTexts(a)[0]).toContain("Pending")
            expect(slotTexts(a)[0]).toContain("new line 22 of src/a.ts")
            expect(slotTexts(a)[0]).toContain("Draft d1")
            expect(byClass(a, "pull-request-view-draft-item")).toHaveLength(1)
            expect(byClass(a, "diff-file-preamble")).toHaveLength(0)
        } finally {
            await mounted.unmount()
        }
    })

    test("a removed line's draft sits under the old half, a context line's sides each under theirs", async () => {
        useSplitLayout()
        const removed = placedInlineItem("removed", "src/a.ts", "old", 21)
        const oldContext = placedInlineItem("old-context", "src/a.ts", "old", 20)
        const newContext = placedInlineItem("new-context", "src/a.ts", "new", 20)
        const editor = fakeEditor({
            draft: draftWith([removed, oldContext, newContext]),
            canInline: false,
        })
        const mounted = await mountFiles(
            detailWith([], [changedFile("src/a.ts")]),
            null,
            editor,
        )
        try {
            expect(byClass(mounted.container, "diff-split")).toHaveLength(1)
            const a = sectionOf(mounted.container, "src/a.ts")
            expect(slotLabels(a)).toEqual(["old line 20", "new line 20", "old line 21"])
            expect(slotCellIndex(a, "old line 20")).toBe(0)
            expect(slotCellIndex(a, "new line 20")).toBe(1)
            expect(slotCellIndex(a, "old line 21")).toBe(0)
        } finally {
            await mounted.unmount()
        }
    })

    test("every rendered row offers one gutter comment action and no row of its own", async () => {
        // A line offers its comment as a gutter action, shown on hover; it
        // gets no slot until it holds content. A context line is one row in
        // unified layout, so it offers one action, on its new side.
        const editor = fakeEditor()
        const detail = detailWith([], [changedFile("src/a.ts")])
        const unified = await mountFiles(detail, null, editor)
        try {
            const a = sectionOf(unified.container, "src/a.ts")
            expect(commentActionLabels(a)).toEqual([
                "Comment on new line 20 of src/a.ts",
                "Comment on old line 21 of src/a.ts",
                "Comment on new line 22 of src/a.ts",
            ])
            expect(byClass(a, "diff-line-action")).toHaveLength(3)
            expect(slotLabels(a)).toEqual([])
        } finally {
            await unified.unmount()
        }

        useSplitLayout()
        const split = await mountFiles(detail, null, editor)
        try {
            const a = sectionOf(split.container, "src/a.ts")
            expect(commentActionLabels(a)).toHaveLength(3)
            expect(slotLabels(a)).toEqual([])
            // Each half's action sits in that half's own gutter.
            const oldGutter = byClass(a, "diff-cell--old").filter((cell) =>
                classesOf(cell).includes("diff-num"),
            )
            expect(oldGutter.flatMap(commentActionLabels)).toEqual([
                "Comment on old line 21 of src/a.ts",
            ])
        } finally {
            await split.unmount()
        }
    })

    test("a gutter action opens one editor beneath its line, which survives affordances turning off", async () => {
        // Another window's edit reaching the item limit turns inline
        // affordances off; the open editor lives in the draft editor's
        // state, so the text being typed is not thrown away.
        const label = "Comment on new line 22 of src/a.ts"
        const { editor, opened } = composingEditor()
        const mounted = await mountFiles(
            detailWith([thread("t1")], [changedFile("src/a.ts")]),
            null,
            editor,
        )
        try {
            const button = named(sectionOf(mounted.container, "src/a.ts"), label)
            if (!button) { throw new Error("no comment action on new line 22") }
            await press(button)
            expect(opened.anchor).toEqual({ path: "src/a.ts", side: "new", line: 22 })
            const editorOpen = () =>
                allElements(sectionOf(mounted.container, "src/a.ts")).some(
                    (element) =>
                        element.getAttribute("aria-label") === label &&
                        element.getAttribute("role") === "group",
                )

            await mounted.setEditor(fakeEditor({ composing: opened.anchor }))
            expect(editorOpen()).toBe(true)
            expect(slotLabels(sectionOf(mounted.container, "src/a.ts"))).toEqual(["new line 22"])
            // Far from the limit, the editor shows no byte count.
            expect(sectionOf(mounted.container, "src/a.ts").textContent).not.toContain("bytes")

            await mounted.setEditor(fakeEditor({ composing: opened.anchor, atItemLimit: true }))
            expect(editorOpen()).toBe(true)
            expect(commentActionLabels(sectionOf(mounted.container, "src/a.ts"))).toEqual([])
        } finally {
            await mounted.unmount()
        }
    })

    // `pull-request-actions`: *A Range Is Chosen on Its Lines*.
    test("shift-clicking a line of the open comment's side re-ranges it; the other side is ignored", async () => {
        const ranged: DraftAnchor[] = []
        const opened: DraftAnchor[] = []
        const open = { path: "src/a.ts", side: "new" as const, line: 20 }
        const editor = fakeEditor({
            composing: open,
            rangeComposing: (anchor) => { ranged.push(anchor) },
            beginComposing: (anchor) => { opened.push(anchor) },
        })
        const mounted = await mountFiles(detailWith([], [changedFile("src/a.ts")]), null, editor)
        try {
            const a = sectionOf(mounted.container, "src/a.ts")
            const shiftClick = async (label: string) => {
                const button = named(a, label)
                if (!button) { throw new Error(`no ${label}`) }
                await act(async () => {
                    ;(reactProps(button).onClick as (event: unknown) => void)({
                        currentTarget: button, target: button, shiftKey: true,
                    })
                })
            }
            await shiftClick("Comment on new line 22 of src/a.ts")
            expect(ranged).toEqual([{ path: "src/a.ts", side: "new", line: 22, startLine: 20 }])
            await shiftClick("Comment on old line 21 of src/a.ts")
            expect(ranged).toHaveLength(1)
            expect(opened).toEqual([])
        } finally {
            await mounted.unmount()
        }
    })

    // `pull-request-actions`: *A Range Is Chosen on Its Lines*. The pointer
    // handlers are called in order, as a browser would: the fake has no
    // layout, so `elementFromPoint` answers from the pointer's `clientY`.
    describe("a drag across line controls", () => {
        let frames: Map<number, () => void>
        let nextFrame: number
        let under: Map<number, FakeElement>

        beforeAll(() => {
            ;(FakeElement.prototype as unknown as { closest: (selector: string) => FakeElement | null })
                .closest = function (this: FakeElement, selector: string) {
                    const options = selector.split(",").map((part) => part.trim())
                    const matches = (node: FakeNode | null): FakeElement | null => {
                        if (node === null) { return null }
                        if (node instanceof FakeElement && options.some((part) => matchesSelector(node, part))) {
                            return node
                        }
                        return matches(node.parentNode)
                    }
                    return matches(this)
                }
        })

        afterAll(() => {
            Reflect.deleteProperty(FakeElement.prototype, "closest")
        })

        beforeEach(() => {
            frames = new Map()
            nextFrame = 0
            under = new Map()
            g.requestAnimationFrame = (callback: () => void) => {
                nextFrame += 1
                frames.set(nextFrame, callback)
                return nextFrame
            }
            g.cancelAnimationFrame = (id: number) => { frames.delete(id) }
            ;(dom.document as unknown as Record<string, unknown>).elementFromPoint =
                (_x: number, y: number) => under.get(y) ?? null
        })

        afterEach(() => {
            delete g.requestAnimationFrame
            delete g.cancelAnimationFrame
            delete (g.window as Record<string, unknown>).matchMedia
            delete (dom.document as unknown as Record<string, unknown>).elementFromPoint
        })

        async function flushFrames() {
            await act(async () => {
                const pending = [...frames.values()]
                frames.clear()
                for (const callback of pending) { callback() }
            })
        }

        /// A mounted file with its controls, the lines under each `clientY`
        /// (the number cell of new line `y`, or of old line 21 at 21), and
        /// what the editor was asked.
        async function dragging(editorOverrides: Partial<ReviewDraftEditor> = {}) {
            const begun: DraftAnchor[] = []
            const ranged: DraftAnchor[] = []
            const editor = fakeEditor({
                beginComposing: (anchor) => { begun.push(anchor) },
                rangeComposing: (anchor) => { ranged.push(anchor) },
                ...editorOverrides,
            })
            const mounted = await mountFiles(detailWith([], [changedFile("src/a.ts"), changedFile("src/b.ts")]),
                null, editor, () => {}, { initialPath: "src/a.ts" })
            const a = sectionOf(mounted.container, "src/a.ts")
            for (const [y, place] of [[20, "new:20"], [21, "old:21"], [22, "new:22"]] as const) {
                const cell = allElements(a).find((element) => element.getAttribute("data-line-number") === place)
                if (!cell) { throw new Error(`no number cell for ${place}`) }
                under.set(y, cell)
            }
            const control = (line: number) => {
                const button = named(sectionOf(mounted.container, "src/a.ts"), `Comment on new line ${line} of src/a.ts`)
                if (!button) { throw new Error(`no control for new line ${line}`) }
                return button
            }
            const send = async (button: FakeElement, handler: string, event: Record<string, unknown> = {}) => {
                const props = reactProps(button)
                const call = props[handler]
                if (typeof call !== "function") { throw new Error(`no ${handler}`) }
                await act(async () => {
                    ;(call as (event: unknown) => void)({
                        pointerId: 1, button: 0, buttons: 1, pointerType: "mouse", detail: 1,
                        clientX: 0, clientY: 0, shiftKey: false, altKey: false, ctrlKey: false, metaKey: false,
                        currentTarget: button, target: button, preventDefault() {},
                        ...event,
                    })
                })
            }
            const highlighted = () => allElements(sectionOf(mounted.container, "src/a.ts"))
                .filter((element) => element.getAttribute("data-in-range") !== null)
                .map((element) => element.getAttribute("data-new-line") ?? element.getAttribute("data-old-line"))
            return { mounted, editor, begun, ranged, control, send, highlighted }
        }

        test("down, move and up open a comment over the lines; the highlight waits for a frame", async () => {
            const drag = await dragging()
            try {
                const from = drag.control(20)
                await drag.send(from, "onPointerDown")
                // Over the old side, which changes nothing; then out to 22,
                // back to the pressed line alone, and out again.
                await drag.send(from, "onPointerMove", { clientY: 21 })
                await drag.send(from, "onPointerMove", { clientY: 22 })
                await drag.send(from, "onPointerMove", { clientY: 20 })
                await drag.send(from, "onPointerMove", { clientY: 22 })
                // Three changes, one frame asked for, and nothing drawn before it.
                expect(frames.size).toBe(1)
                expect(drag.highlighted()).toEqual([])
                await flushFrames()
                expect(drag.highlighted()).toEqual(["20", "22"])
                // The same range again asks for nothing.
                await drag.send(from, "onPointerMove", { clientY: 22 })
                expect(frames.size).toBe(0)

                await drag.send(from, "onPointerUp", { clientY: 22, buttons: 0 })
                expect(drag.begun).toEqual([{ path: "src/a.ts", side: "new", line: 22, startLine: 20 }])
                expect(drag.highlighted()).toEqual([])
                // The click the drag ends in is the drag's.
                await drag.send(from, "onClick")
                expect(drag.begun).toHaveLength(1)
            } finally {
                await drag.mounted.unmount()
            }
        })

        test("a frame that never comes costs the highlight, not the comment", async () => {
            const drag = await dragging()
            try {
                const from = drag.control(20)
                await drag.send(from, "onPointerDown")
                await drag.send(from, "onPointerMove", { clientY: 22 })
                await drag.send(from, "onPointerUp", { clientY: 22, buttons: 0 })
                expect(drag.begun).toEqual([{ path: "src/a.ts", side: "new", line: 22, startLine: 20 }])
                // The release cancelled the frame, so it draws nothing later.
                expect(frames.size).toBe(0)
                expect(drag.highlighted()).toEqual([])
            } finally {
                await drag.mounted.unmount()
            }
        })

        test("a keyboard's click after a drag, or a click after the next press, is not swallowed", async () => {
            const drag = await dragging()
            try {
                const from = drag.control(20)
                await drag.send(from, "onPointerDown")
                await drag.send(from, "onPointerMove", { clientY: 22 })
                await drag.send(from, "onPointerUp", { clientY: 22, buttons: 0 })
                await drag.send(from, "onClick", { detail: 0 })
                expect(drag.begun).toHaveLength(2)

                await drag.send(from, "onPointerDown")
                await drag.send(from, "onPointerMove", { clientY: 22 })
                await drag.send(from, "onPointerUp", { clientY: 22, buttons: 0 })
                // Its click never came; the next press forgets it.
                await drag.send(from, "onPointerDown")
                await drag.send(from, "onPointerUp", { buttons: 0 })
                await drag.send(from, "onClick")
                expect(drag.begun.at(-1)).toEqual({ path: "src/a.ts", side: "new", line: 20 })
                expect(drag.begun).toHaveLength(4)
            } finally {
                await drag.mounted.unmount()
            }
        })

        for (const ending of ["onPointerCancel", "onLostPointerCapture"] as const) {
            test(`${ending} ends the drag with nothing`, async () => {
                const drag = await dragging()
                try {
                    const from = drag.control(20)
                    await drag.send(from, "onPointerDown")
                    await drag.send(from, "onPointerMove", { clientY: 22 })
                    await flushFrames()
                    expect(drag.highlighted()).toEqual(["20", "22"])
                    await drag.send(from, ending)
                    expect(drag.highlighted()).toEqual([])
                    await drag.send(from, "onPointerUp", { clientY: 22, buttons: 0 })
                    expect(drag.begun).toEqual([])
                } finally {
                    await drag.mounted.unmount()
                }
            })
        }

        test("a move with the button up ends the drag", async () => {
            const drag = await dragging()
            try {
                const from = drag.control(20)
                await drag.send(from, "onPointerDown")
                await drag.send(from, "onPointerMove", { clientY: 22, buttons: 0 })
                await flushFrames()
                expect(drag.highlighted()).toEqual([])
                await drag.send(from, "onPointerUp", { clientY: 22, buttons: 0 })
                expect(drag.begun).toEqual([])
            } finally {
                await drag.mounted.unmount()
            }
        })

        test("Escape ends the drag, clears its highlight and lets go of the window", async () => {
            const drag = await dragging()
            const listeners = () => (Reflect.get(g.window as object, "listeners") as Map<string, Set<unknown>>)
                .get("keydown")?.size ?? 0
            try {
                const from = drag.control(20)
                const before = listeners()
                await drag.send(from, "onPointerDown")
                expect(listeners()).toBe(before + 1)
                await drag.send(from, "onPointerMove", { clientY: 22 })
                await flushFrames()
                expect(drag.highlighted()).toEqual(["20", "22"])
                let prevented = false
                await act(async () => {
                    ;(g.window as unknown as { dispatch: (type: string, event: unknown) => void }).dispatch(
                        "keydown",
                        { key: "Escape", preventDefault() { prevented = true }, stopPropagation() {} },
                    )
                })
                expect(prevented).toBe(true)
                expect(drag.highlighted()).toEqual([])
                expect(listeners()).toBe(before)
                await drag.send(from, "onPointerUp", { clientY: 22, buttons: 0 })
                await drag.send(from, "onClick")
                expect(drag.begun).toEqual([])
            } finally {
                await drag.mounted.unmount()
            }
        })

        test("a touch, or any press under a coarse pointer, chooses no range", async () => {
            const drag = await dragging()
            try {
                const from = drag.control(20)
                await drag.send(from, "onPointerDown", { pointerType: "touch" })
                await drag.send(from, "onPointerMove", { clientY: 22, pointerType: "touch" })
                await flushFrames()
                expect(drag.highlighted()).toEqual([])
                await drag.send(from, "onPointerUp", { clientY: 22, pointerType: "touch" })
                expect(drag.begun).toEqual([])

                ;(g.window as Record<string, unknown>).matchMedia = (query: string) =>
                    ({ matches: query === "(pointer: coarse)" })
                await drag.send(from, "onPointerDown")
                await drag.send(from, "onPointerMove", { clientY: 22 })
                await flushFrames()
                expect(drag.highlighted()).toEqual([])
                await drag.send(from, "onPointerUp", { clientY: 22 })
                expect(drag.begun).toEqual([])
                // A shift-click there opens the one line, the range left to "From line".
                await drag.send(from, "onClick", { shiftKey: true })
                expect(drag.ranged).toEqual([])
                expect(drag.begun).toEqual([{ path: "src/a.ts", side: "new", line: 20 }])
            } finally {
                await drag.mounted.unmount()
            }
        })

        test("a shift-press on a control does not extend a text selection", async () => {
            const drag = await dragging()
            try {
                let prevented = 0
                const prevent = () => { prevented += 1 }
                await drag.send(drag.control(22), "onMouseDown", { shiftKey: true, preventDefault: prevent })
                await drag.send(drag.control(22), "onMouseDown", { preventDefault: prevent })
                expect(prevented).toBe(1)
            } finally {
                await drag.mounted.unmount()
            }
        })

        test("a control withdrawn mid-drag, or unmounted, clears its highlight", async () => {
            const drag = await dragging()
            try {
                const from = drag.control(20)
                await drag.send(from, "onPointerDown")
                await drag.send(from, "onPointerMove", { clientY: 22 })
                await flushFrames()
                expect(drag.highlighted()).toEqual(["20", "22"])
                // Placing a comment keeps the control mounted, drawing the
                // place action (or, with no such item, nothing) in its stead.
                await drag.mounted.setEditor({ ...drag.editor, placing: { kind: "inline", itemId: "gone" } })
                expect(drag.highlighted()).toEqual([])
                await drag.mounted.setEditor(drag.editor)
                expect(drag.highlighted()).toEqual([])
            } finally {
                await drag.mounted.unmount()
            }

            const second = await dragging()
            try {
                const from = second.control(20)
                await second.send(from, "onPointerDown")
                await second.send(from, "onPointerMove", { clientY: 22 })
                await flushFrames()
                expect(second.highlighted()).toEqual(["20", "22"])
                const without = detailWith([], [changedFile("src/b.ts")])
                await second.mounted.rerender(without, null)
                await second.mounted.rerender(detailWith([], [changedFile("src/a.ts"), changedFile("src/b.ts")]), null)
                expect(second.highlighted()).toEqual([])
            } finally {
                await second.mounted.unmount()
            }
        })
    })

    test("the open comment's lines are highlighted and its start-line choice shows the range", async () => {
        const editor = fakeEditor({ composing: { path: "src/a.ts", side: "new", line: 22, startLine: 20 } })
        const mounted = await mountFiles(detailWith([], [changedFile("src/a.ts")]), null, editor)
        try {
            const a = sectionOf(mounted.container, "src/a.ts")
            const highlighted = allElements(a)
                .filter((element) => element.getAttribute("data-in-range") !== null)
                .map((element) => element.getAttribute("data-new-line"))
            expect(highlighted).toEqual(["20", "22"])
            const select = a.findAll("select")[0]
            expect(select).toBeDefined()
            expect(reactProps(select!).value).toBe(20)
            expect(named(a, "Comment on new lines 20–22 of src/a.ts")).toBeDefined()
        } finally {
            await mounted.unmount()
        }
    })

    test("a thread on a context line's old side keeps its slot but adds no second action", async () => {
        const editor = fakeEditor()
        const oldSide = thread("t-old", { side: "old", line: 20 })
        const mounted = await mountFiles(
            detailWith([oldSide], [changedFile("src/a.ts")]),
            null,
            editor,
        )
        try {
            const a = sectionOf(mounted.container, "src/a.ts")
            expect(slotLabels(a)).toEqual(["old line 20"])
            expect(slotTexts(a)[0]).toContain("Body of t-old-1")
            expect(commentActionLabels(a)).toEqual([
                "Comment on new line 20 of src/a.ts",
                "Comment on old line 21 of src/a.ts",
                "Comment on new line 22 of src/a.ts",
            ])
        } finally {
            await mounted.unmount()
        }
    })

    test("a filler half gets no affordance, and neither does an absent line", async () => {
        useSplitLayout()
        const withFiller = changedFile("src/a.ts", {
            additions: 1,
            deletions: 0,
            content: {
                kind: "hunks",
                hunks: [
                    {
                        oldStart: 10,
                        oldLines: 1,
                        newStart: 10,
                        newLines: 2,
                        section: null,
                        lines: [line("context", 10, 10), line("added", null, 11)],
                    },
                ],
            },
        })
        const editor = fakeEditor()
        const mounted = await mountFiles(detailWith([], [withFiller]), null, editor)
        try {
            const a = sectionOf(mounted.container, "src/a.ts")
            expect(commentActionLabels(a)).toEqual([
                "Comment on new line 10 of src/a.ts",
                "Comment on new line 11 of src/a.ts",
            ])
            expect(slotLabels(a)).toEqual([])
        } finally {
            await mounted.unmount()
        }
    })

    test("a reply renders with its target thread and only replyable threads offer one", async () => {
        const replyable = thread("t1")
        const closed = thread("t2", { replyable: false })
        const editor = fakeEditor({
            draft: draftWith([placedReplyItem("r1", "t1"), placedReplyItem("r2", "t2")]),
            canInline: false,
        })
        const mounted = await mountFiles(
            detailWith([replyable, closed], [changedFile("src/a.ts")]),
            null,
            editor,
        )
        try {
            const a = sectionOf(mounted.container, "src/a.ts")
            const text = slotTexts(a)[0]!
            expect(text).toContain("Your reply")
            expect(text).toContain("Reply r1")
            expect(text).toContain("Reply r2")
            const replies = allElements(a).filter(
                (element) =>
                    element.getAttribute("aria-label") ===
                    "Reply to thread on src/a.ts, new line 22",
            )
            expect(replies).toHaveLength(1)
        } finally {
            await mounted.unmount()
        }
    })

    /// A thread's section, its Show/Hide conversation control and the body
    /// that control folds, as `pr-review-workspace`: *Resolved Threads Start
    /// Collapsed* has them.
    function threadParts(container: FakeElement, id: string) {
        const section = allElements(container).find((element) => element.getAttribute("data-review-thread") === id)!
        const toggle = byClass(section, "pr-thread-toggle")[0] ?? null
        const controls = toggle?.getAttribute("aria-controls") ?? null
        const body = allElements(section).find((element) => controls !== null && element.getAttribute("id") === controls) ?? null
        const anyHidden = allElements(section).some((element) => element.hidden)
        return { section, toggle, body, anyHidden }
    }

    async function focusOn(section: FakeElement, target: FakeElement): Promise<void> {
        const onFocus = reactProps(section).onFocus as (event: unknown) => void
        await act(async () => { onFocus({ target, currentTarget: section }) })
    }

    test("a resolved thread folds to its heading, and a read that changes its resolution starts it over", async () => {
        const open = thread("t1")
        const files = [changedFile("src/a.ts")]
        const mounted = await mountFiles(detailWith([open], files))
        const parts = () => threadParts(mounted.container, "t1")
        try {
            expect(parts().toggle).toBeNull()
            expect(parts().anyHidden).toBe(false)
            await mounted.rerender(detailWith([{ ...open, resolved: true }], files), null)
            expect(parts().toggle?.textContent).toBe("Show conversation")
            expect(parts().toggle?.getAttribute("aria-expanded")).toBe("false")
            expect(parts().body?.hidden).toBe(true)
            expect(parts().body?.textContent).toContain("Body of t1-1")
            expect(parts().section.textContent).toContain("1 comment")
            await press(parts().toggle!)
            expect(parts().toggle?.textContent).toBe("Hide conversation")
            expect(parts().toggle?.getAttribute("aria-expanded")).toBe("true")
            expect(parts().body?.hidden).toBe(false)
            await press(parts().toggle!)
            expect(parts().body?.hidden).toBe(true)
            // Focus arriving on the toggle leaves it folded; a jump focuses
            // the section itself, which shows the conversation.
            await focusOn(parts().section, parts().toggle!)
            expect(parts().body?.hidden).toBe(true)
            await focusOn(parts().section, parts().section)
            expect(parts().body?.hidden).toBe(false)
            await mounted.rerender(detailWith([open], files), null)
            expect(parts().toggle).toBeNull()
            expect(parts().anyHidden).toBe(false)
            await mounted.rerender(detailWith([{ ...open, resolved: true }], files), null)
            expect(parts().body?.hidden).toBe(true)
        } finally {
            await mounted.unmount()
        }
    })

    test("a resolved thread holding the reader's draft reply starts shown", async () => {
        const editor = fakeEditor({
            draft: draftWith([placedReplyItem("r1", "t1")]),
            canInline: false,
        })
        const mounted = await mountFiles(
            detailWith([thread("t1", { resolved: true }), thread("t2", { resolved: true })], [changedFile("src/a.ts")]),
            null,
            editor,
        )
        try {
            expect(threadParts(mounted.container, "t1").toggle?.textContent).toBe("Hide conversation")
            expect(threadParts(mounted.container, "t1").body?.hidden).toBe(false)
            expect(threadParts(mounted.container, "t2").toggle?.textContent).toBe("Show conversation")
            expect(threadParts(mounted.container, "t2").body?.hidden).toBe(true)
        } finally {
            await mounted.unmount()
        }
    })

    test("an unplaced comment keeps its old locator in its former renamed file's preamble", async () => {
        const renamed = changedFile("src/new.ts", {
            oldPath: "src/old.ts",
            status: { kind: "renamed", similarity: null },
        })
        const former = unplacedInlineItem("u1", "src/old.ts", "new", 22)
        const editor = fakeEditor({ draft: draftWith([former]), canInline: false })
        const mounted = await mountFiles(detailWith([], [renamed]), null, editor)
        try {
            const file = sectionOf(mounted.container, "src/new.ts")
            expect(byClass(file, "diff-line-slot")).toHaveLength(0)
            const preamble = byClass(file, "diff-file-preamble")[0]!
            expect(preamble.textContent).toContain(
                "Former comment on new line 22 of src/old.ts",
            )
            expect(preamble.textContent).toContain("Former u1")
            expect(preamble.textContent).toContain("old-base…old-head")
            expect(named(preamble, "Former comment on new line 22 of src/old.ts")).toBeDefined()
            expect(preamble.textContent).toContain("Choose a current line")
        } finally {
            await mounted.unmount()
        }
    })

    test("unplaced inline and former reply prose with no listed former file follows the files", async () => {
        const formerComment = unplacedInlineItem("u1", "src/gone.ts", "old", 5)
        const formerReply = unplacedReplyItem("u2", "gone-thread")
        const editor = fakeEditor({
            draft: draftWith([formerComment, formerReply]),
            canInline: false,
        })
        const mounted = await mountFiles(
            detailWith([], [changedFile("src/a.ts")]),
            null,
            editor,
        )
        try {
            expect(byClass(mounted.container, "diff-line-slot")).toHaveLength(0)
            const after = byClass(mounted.container, "pull-request-view-detached-drafts")[0]!
            expect(after.textContent).toContain("Draft comments to place")
            expect(after.textContent).toContain("Former comment on old line 5 of src/gone.ts")
            expect(after.textContent).toContain("Former u1")
            expect(after.textContent).toContain("Draft replies without a thread")
            expect(after.textContent).toContain("Former reply to thread gone-thread")
            expect(after.textContent).toContain("Former reply u2")
            expect(after.textContent).toContain("Choose a replyable thread")
        } finally {
            await mounted.unmount()
        }
    })

    test("a placed reply whose thread has left this detail follows the files", async () => {
        const orphan = placedReplyItem("r1", "gone-thread")
        const editor = fakeEditor({ draft: draftWith([orphan]) })
        const mounted = await mountFiles(
            detailWith([], [changedFile("src/a.ts")]),
            null,
            editor,
        )
        try {
            const after = byClass(mounted.container, "pull-request-view-detached-drafts")[0]!
            expect(after.textContent).toContain("Draft replies whose thread is not here")
            expect(after.textContent).toContain("Reply r1")
            expect(after.textContent).toContain("gone-thread")
        } finally {
            await mounted.unmount()
        }
    })

    test("a placed comment on an absent line waits in the file's preamble", async () => {
        const absent = placedInlineItem("d1", "src/a.ts", "new", 99)
        const editor = fakeEditor({ draft: draftWith([absent]), canInline: false })
        const mounted = await mountFiles(
            detailWith([], [changedFile("src/a.ts")]),
            null,
            editor,
        )
        try {
            const a = sectionOf(mounted.container, "src/a.ts")
            expect(byClass(a, "diff-line-slot")).toHaveLength(0)
            expect(byClass(a, "diff-file-preamble")[0]?.textContent).toContain(
                "new line 99 of src/a.ts",
            )
        } finally {
            await mounted.unmount()
        }
    })

    test("a folded hunk keeps its draft comment in the file's preamble", async () => {
        const folded = placedInlineItem("d1", "src/a.ts", "new", 22)
        const editor = fakeEditor({ draft: draftWith([folded]), canInline: false })
        const mounted = await mountFiles(
            detailWith([], [changedFile("src/a.ts")]),
            progressFor([viewedHunk("src/a.ts")]),
            editor,
        )
        try {
            const a = sectionOf(mounted.container, "src/a.ts")
            expect(byClass(a, "diff-hunk-fold")[0]?.textContent).toBe("Show 3 lines")
            expect(byClass(a, "diff-line-slot")).toHaveLength(0)
            expect(byClass(a, "diff-file-preamble")[0]?.textContent).toContain(
                "new line 22 of src/a.ts",
            )
        } finally {
            await mounted.unmount()
        }
    })

    test("the line editor refuses an empty or over-30-KiB body before asking the service", async () => {
        const added: { anchor: unknown; body: string }[] = []
        const addInline = (anchor: unknown, body: string) => {
            added.push({ anchor, body })
            return Promise.resolve(true)
        }
        const { editor, opened } = composingEditor({ addInline })
        const mounted = await mountFiles(
            detailWith([], [changedFile("src/a.ts")]),
            null,
            editor,
        )
        try {
            const open = named(
                sectionOf(mounted.container, "src/a.ts"),
                "Comment on new line 22 of src/a.ts",
            )
            if (!open) { throw new Error("the line affordance was not offered") }
            await press(open)
            await mounted.setEditor(fakeEditor({ addInline, composing: opened.anchor }))
            const a = sectionOf(mounted.container, "src/a.ts")
            const field = a.findAll("textarea")[0]!
            const save = byClass(a, "pull-request-composer-item-save")[0]!
            expect(save.hasAttribute("disabled")).toBe(true)

            await type(field, "   ")
            expect(save.hasAttribute("disabled")).toBe(true)

            await type(field, "x".repeat(MAX_BODY_BYTES + 1))
            expect(save.hasAttribute("disabled")).toBe(true)
            await press(save)
            expect(added).toEqual([])

            await type(field, "A useful comment")
            expect(save.hasAttribute("disabled")).toBe(false)
            await press(save)
            expect(added).toEqual([
                { anchor: { path: "src/a.ts", side: "new", line: 22 }, body: "A useful comment" },
            ])
        } finally {
            await mounted.unmount()
        }
    })

    test("at the item limit no line or reply affordance renders", async () => {
        const editor = fakeEditor({
            draft: draftWith([placedReplyItem("r1", "t1")]),
            atItemLimit: true,
        })
        const mounted = await mountFiles(
            detailWith([thread("t1")], [changedFile("src/a.ts")]),
            null,
            editor,
        )
        try {
            const a = sectionOf(mounted.container, "src/a.ts")
            expect(commentActionLabels(a)).toEqual([])
            expect(byClass(a, "pull-request-composer-reply")).toHaveLength(0)
            expect(a.textContent).not.toContain("Reply to thread")
        } finally {
            await mounted.unmount()
        }
    })

    test("the draft controls offer no multiline, suggestion, resolution, reopening, merge, close or decline action", async () => {
        const editor = fakeEditor({ draft: draftWith([placedInlineItem("d1", "src/a.ts", "new", 22)]) })
        const mounted = await mountFiles(
            detailWith([thread("t1")], [changedFile("src/a.ts")]),
            null,
            editor,
        )
        try {
            const labels = allElements(mounted.container)
                .filter((element) => element.localName === "button")
                .map((element) => `${element.textContent} ${element.getAttribute("aria-label") ?? ""}`)
                .join(" ")
            expect(labels).not.toMatch(
                /multiline|range|suggest|resolve|reopen|merge|close|decline/i,
            )
        } finally {
            await mounted.unmount()
        }
    })

    // The draft controls come from the editor above the files, whichever host
    // the view runs in; every test above renders them with no Tauri shell.
    test("files with no draft editor above them render the thread but no draft control", async () => {
        const mounted = await mountFiles(detailWith([thread("t1")]))
        try {
            const a = sectionOf(mounted.container, "src/a.ts")
            expect(a.textContent).toContain("Body of t1-1")
            expect(commentActionLabels(a)).toEqual([])
            expect(byClass(a, "pull-request-composer-reply")).toHaveLength(0)
            expect(byClass(a, "pull-request-view-draft-item")).toHaveLength(0)
        } finally {
            await mounted.unmount()
        }
    })
})
})
