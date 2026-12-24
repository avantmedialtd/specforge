import { describe, expect, test } from "bun:test"
import {
    reviewShortcut, REVIEW_KEYS, focusFollowsSelection, checkSummary, groupedChecks, nextCandidate, openingFile, orderedReviewThreads, progressFilter,
    fileTabStatus, readWorkspace, restoredOffset, reviewFileList, workspaceKey, workspaceScrollPort, writeWorkspace, WORKSPACE_TABS,
    FILE_FILTERS, normalizeFileFilter, firstChangedSinceViewed, workspaceTabs, shownTab, tabByKey, restingScroll,
} from "./pullRequestWorkspace"

test("a filter read off the wire is one this build offers, else All", () => {
    for (const { value } of FILE_FILTERS) { expect(normalizeFileFilter(value)).toBe(value) }
    for (const other of ["flagged", "", "ALL", 3, null, undefined, { value: "unreviewed" }]) {
        expect(normalizeFileFilter(other)).toBe("all")
    }
    expect(FILE_FILTERS.map((filter) => filter.value))
        .toEqual(["all", "unreviewed", "changed", "discussion", "skipped"])
})
import type {
    DiffFile, FileReviewState, PullRequestCheck, PullRequestReference, ReviewProgress, ReviewThread,
} from "./types"

const reference: PullRequestReference = { provider: "github", owner: "ACME", repo: "App", number: 7 }
const file = (path: string): DiffFile => ({
    oldPath: path, newPath: path, oldMode: "100644", newMode: "100644",
    status: { kind: "modified" }, additions: 1, deletions: 0,
    content: { kind: "hunks", hunks: [] },
})
const files = ["src/a.ts", "src/b.ts", "docs/c.md", "bun.lock"].map(file)
const progress: ReviewProgress = {
    headCommit: "head", baseCommit: "base", lastMarkedHead: "before", groups: [],
    viewed: 1, skipped: 1, total: 4, changedSinceViewed: 1,
    files: files.map((file, i) => ({
        path: file.newPath!, state: (["viewed", "changedSinceViewed", "unviewed", "skipped"] as const)[i],
        keyedByHead: false, hunks: null, matched: null, reason: null, generated: false, included: false, group: null,
    })),
}
const thread: ReviewThread = {
    id: "t1", path: "src/b.ts", side: "new", line: 1, startSide: null, startLine: null,
    originalLine: null, originalStartLine: null, resolved: false, outdated: false,
    replyable: true, comments: [],
}
function store() {
    const values = new Map<string, string>()
    return { getItem: (key: string) => values.get(key) ?? null, setItem: (key: string, value: string) => { values.set(key, value) } }
}

describe("workspace presentation records", () => {
    test("a detached pane can be its own scroll port while the main pane uses an ancestor", () => {
        const original = Object.getOwnPropertyDescriptor(globalThis, "getComputedStyle")
        const outer = { parentElement: null, overflow: "auto" }
        const inner = { parentElement: outer, overflow: "visible" }
        const outerElement = outer as unknown as HTMLElement
        const innerElement = inner as unknown as HTMLElement
        Object.defineProperty(globalThis, "getComputedStyle", {
            configurable: true, writable: true,
            value: (element: typeof outer) => ({ overflowY: element.overflow }),
        })
        try {
            expect(workspaceScrollPort(outerElement)).toBe(outerElement)
            expect(workspaceScrollPort(innerElement)).toBe(outerElement)
            expect(workspaceScrollPort(null)).toBeNull()
        } finally {
            if (original) { Object.defineProperty(globalThis, "getComputedStyle", original) }
            else { Reflect.deleteProperty(globalThis, "getComputedStyle") }
        }
    })
    test("canonical identity is independent of casing but separates surfaces and providers", () => {
        expect(workspaceKey(reference, "main")).toBe(workspaceKey({ ...reference, owner: "acme", repo: "app" }, "main"))
        expect(workspaceKey(reference, "main")).not.toBe(workspaceKey(reference, "detached"))
        expect(workspaceKey(reference, "main")).not.toBe(workspaceKey({ ...reference, provider: "bitbucket" }, "main"))
    })
    test("keeps 50 recently written records, preserving tab and file place", () => {
        const storage = store()
        for (let i = 0; i < 51; i++) { writeWorkspace(`bounded-${i}`, { tab: "files", place: null }, storage) }
        expect(readWorkspace("bounded-0", storage).tab).toBe("overview")
        expect(readWorkspace("bounded-1", storage).tab).toBe("files")
        const place = { path: "src/a.ts", offset: 42, head: "h", base: "b" }
        writeWorkspace("bounded-1", { tab: "files", place }, storage)
        writeWorkspace("bounded-51", { tab: "files", place: null }, storage)
        expect(readWorkspace("bounded-2", storage).tab).toBe("overview")
        expect(readWorkspace("bounded-1", storage)).toEqual({ tab: "files", place })
    })
    test("saved Discussion and Overview selections retain their file place", () => {
        const place = { path: "src/a.ts", offset: 42, head: "h", base: "b" }
        const storage = store()
        storage.setItem("specforge.prWorkspace.v1", JSON.stringify([
            ["summary", { tab: "overview", place }],
            ["old", { tab: "discussion", place }],
            ["bare", { tab: "discussion", place: null }],
            ["torn", { tab: "discussion", place: { path: "src/a.ts" } }],
        ]))
        expect(readWorkspace("summary", storage)).toEqual({ tab: "overview", place })
        expect(readWorkspace("old", storage)).toEqual({ tab: "discussion", place })
        expect(readWorkspace("bare", storage)).toEqual({ tab: "discussion", place: null })
        expect(readWorkspace("torn", storage)).toEqual({ tab: "overview", place: null })
        expect(WORKSPACE_TABS).toEqual(["overview", "change", "discussion", "files", "tasks"])
    })
    test("a saved Change tab is kept as saved", () => {
        const storage = store()
        writeWorkspace("change", { tab: "change", place: null }, storage)
        expect(readWorkspace("change", storage).tab).toBe("change")
    })
    test("storage failure retains in-memory presentation", () => {
        const blocked = { getItem() { throw Error("blocked") }, setItem() { throw Error("blocked") } }
        writeWorkspace("fallback", { tab: "files", place: null }, blocked)
        expect(readWorkspace("fallback", blocked).tab).toBe("files")
    })
    test("invalid records are ignored, and changed commits discard old offsets", () => {
        const storage = { getItem: () => '[["bad", {"tab":"oops","place":null}]]', setItem() {} }
        expect(readWorkspace("bad", storage).tab).toBe("overview")
        const place = { path: "a", offset: 99, head: "h", base: "b" }
        expect(restoredOffset(place, "h", "b")).toBe(99)
        expect(restoredOffset(place, "new", "b")).toBe(0)
        expect(restoredOffset(place, "h", "new")).toBe(0)
    })
})

describe("review-aware file candidates", () => {
    const detail = { files, unlistedFiles: 0, headCommit: "head", baseCommit: "base" }

    test("the Files tab keeps its total count for its name and measures viewed non-skipped files", () => {
        const status = fileTabStatus(detail, progress)!
        expect(status.count).toBe(4)
        expect(status.review).toEqual({ completed: 1, total: 3, complete: false })
        expect(status.label).toContain("4 changed files")
        expect(status.label).toContain("1 of 3 files viewed")
        expect(status.label).toContain("1 skipped")
        expect(status.label).toContain("1 changed since viewed")
    })

    test("unknown, stale or mismatched progress never becomes a zero-progress meter", () => {
        expect(fileTabStatus(null, progress)).toBeNull()
        for (const unavailable of [
            null,
            { ...progress, headCommit: "old-head" },
            { ...progress, baseCommit: "old-base" },
            { ...progress, total: 3 },
        ]) {
            const status = fileTabStatus(detail, unavailable)!
            expect(status.count).toBe(4)
            expect(status.review).toBeNull()
            expect(status.label).toContain("Review progress unavailable")
        }
    })

    test("completion means every included file is viewed, not skipped", () => {
        const complete = fileTabStatus(detail, { ...progress, viewed: 3, changedSinceViewed: 0 })!
        expect(complete.review).toEqual({ completed: 3, total: 3, complete: true })
        const skipped = fileTabStatus(detail, { ...progress, viewed: 0, skipped: 4, changedSinceViewed: 0 })!
        expect(skipped.review).toBeNull()
        expect(skipped.label).toContain("4 skipped")
        expect(fileTabStatus(
            { ...detail, files: [] },
            { ...progress, files: [], total: 0, skipped: 0, viewed: 0, changedSinceViewed: 0 },
        )!.review).toBeNull()
    })

    test("unlisted files remain counted and prevent a misleading completion check", () => {
        const status = fileTabStatus(
            { ...detail, unlistedFiles: 2 },
            { ...progress, viewed: 3, changedSinceViewed: 0 },
        )!
        expect(status.count).toBe(6)
        expect(status.review).toEqual({ completed: 3, total: 3, complete: false })
        expect(status.label).toContain("6 changed files")
        expect(status.label).toContain("2 files not listed")
    })

    test("intersects path search and review state without filtering the source model", () => {
        const list = reviewFileList(files, progress, [thread], "SRC/", "unreviewed")
        expect([...list.candidates]).toEqual(["src/b.ts"])
        expect([...list.remaining]).toEqual(["src/b.ts"])
        expect(files).toHaveLength(4)
        expect(list.badges.get("src/b.ts")).toEqual({
            reviewState: "changedSinceViewed", discussionCount: 1, label: "Changed since review · 1 discussion",
        })
        expect([...reviewFileList(files, progress, [], "", "skipped").candidates]).toEqual(["bun.lock"])
        expect([...reviewFileList(files, progress, [], "", "changed").candidates]).toEqual(["src/b.ts"])
    })
    test("a mark in flight shows the state it asks for, only where the progress gives one", () => {
        const marks = new Map([["src/b.ts", true], ["bun.lock", false]])
        const list = reviewFileList(files, progress, [thread], "", "unreviewed", marks)
        expect(list.badges.get("src/b.ts")).toEqual({
            reviewState: "viewed", discussionCount: 1, label: "Viewed · 1 discussion",
        })
        expect(list.badges.get("bun.lock")?.reviewState).toBe("unviewed")
        expect(list.candidates.has("src/b.ts")).toBe(false)
        expect(list.remaining.has("src/b.ts")).toBe(false)
        expect(list.remaining.has("bun.lock")).toBe(true)
        // Without progress a mark asserts nothing.
        expect(reviewFileList(files, null, [thread], "", "all", marks).badges.get("src/b.ts")?.reviewState)
            .toBeNull()
    })
    test("unknown progress is never interpreted as unviewed or skipped", () => {
        const all = reviewFileList(files, null, [thread], "", "all")
        expect(all.candidates.size).toBe(4)
        expect(all.remaining.size).toBe(0)
        expect(reviewFileList(files, null, [thread], "", "unreviewed").candidates.size).toBe(0)
        expect([...reviewFileList(files, null, [thread], "", "discussion").candidates]).toEqual(["src/b.ts"])
        expect(all.badges.get("src/a.ts")).toEqual({
            reviewState: null, discussionCount: 0, label: "Review progress unknown",
        })
        expect(progressFilter("discussion")).toBe(false)
        expect(progressFilter("changed")).toBe(true)
    })
    test("renamed-file threads follow their current file before unlisted threads", () => {
        const renamed = file("src/new.ts")
        renamed.oldPath = "src/old.ts"
        const old = { ...thread, id: "old-side", path: "src/old.ts" }
        const unlisted = { ...thread, id: "unlisted", path: "removed.ts" }
        expect(orderedReviewThreads([unlisted, old], [renamed]).map((thread) => thread.id))
            .toEqual(["old-side", "unlisted"])
        expect([...reviewFileList([renamed], null, [old], "", "discussion").candidates])
            .toEqual(["src/new.ts"])
    })
    test("threads on a renamed file's old path still belong to its new navigator row", () => {
        const renamed = file("src/new.ts")
        renamed.oldPath = "src/old.ts"
        renamed.status = { kind: "renamed", similarity: 90 }
        const list = reviewFileList([renamed], null, [{ ...thread, path: "src/old.ts" }], "", "discussion")
        expect([...list.candidates]).toEqual(["src/new.ts"])
        expect(list.badges.get("src/new.ts")).toEqual({
            reviewState: null, discussionCount: 1, label: "Review progress unknown · 1 discussion",
        })
    })
    test("badges carry every review state separately from their complete wording", () => {
        const states = ["unviewed", "viewed", "partlyViewed", "changedSinceViewed", "skipped"] as const
        const candidates = [...states, null].map((_, index) => file(`src/${index}.ts`))
        const snapshot: ReviewProgress = {
            ...progress,
            total: candidates.length,
            files: states.map((state, index) => ({
                ...progress.files[0]!, path: candidates[index].newPath!, state,
            })),
        }
        const list = reviewFileList(candidates, snapshot, [], "", "all")
        expect([...list.badges.values()]).toEqual([
            { reviewState: "unviewed", discussionCount: 0, label: "Unreviewed" },
            { reviewState: "viewed", discussionCount: 0, label: "Viewed" },
            { reviewState: "partlyViewed", discussionCount: 0, label: "Partly viewed" },
            { reviewState: "changedSinceViewed", discussionCount: 0, label: "Changed since review" },
            { reviewState: "skipped", discussionCount: 0, label: "Skipped" },
            { reviewState: null, discussionCount: 0, label: "Review progress unknown" },
        ])
        expect([...list.remaining]).toEqual(["src/0.ts", "src/2.ts", "src/3.ts"])
    })
    // *Generated Files Are Collapsed*: a generated file carries the marker and
    // says so in its row's name and tooltip, whatever its state, and stays a
    // file to review: a candidate, and remaining while unreviewed.
    test("a generated file says so in its badge and stays a file to review", () => {
        const rows = [
            ["unviewed", null, true], ["viewed", null, true], ["skipped", "*.lock", true], ["unviewed", null, false],
        ] as const
        const candidates = rows.map((_, index) => file(`dist/${index}.js`))
        const snapshot: ReviewProgress = {
            ...progress,
            files: rows.map(([state, matched, generated], index) => ({
                ...progress.files[0]!, path: candidates[index].newPath!, state, matched,
                reason: matched === null ? null : "pattern" as const, generated,
            })),
        }
        const list = reviewFileList(candidates, snapshot, [thread], "", "all")
        expect([...list.badges.values()].map((badge) => [badge.label, badge.generated ?? false])).toEqual([
            ["Unreviewed · Generated (.gitattributes)", true],
            ["Viewed · Generated (.gitattributes)", true],
            ["Skipped · Generated (.gitattributes)", true],
            ["Unreviewed", false],
        ])
        expect([...list.remaining]).toEqual(["dist/0.js", "dist/3.js"])
        const unreviewed = reviewFileList(candidates, snapshot, [], "", "unreviewed")
        expect([...unreviewed.candidates]).toEqual(["dist/0.js", "dist/3.js"])
    })
    test("a badge names its file's group, and only where it has one", () => {
        const grouped = {
            ...progress,
            groups: ["Docs"],
            files: progress.files.map((entry) => entry.path === "docs/c.md" ? { ...entry, group: "Docs" } : entry),
        }
        const list = reviewFileList(files, grouped, [], "", "all")
        expect(list.badges.get("docs/c.md")?.group).toBe("Docs")
        expect("group" in list.badges.get("src/a.ts")!).toBe(false)
    })
    test("discussion counts remain exact without changing review state or candidates", () => {
        const list = reviewFileList(files, progress, [thread, { ...thread, id: "t2" }], "", "discussion")
        expect([...list.candidates]).toEqual(["src/b.ts"])
        expect(list.badges.get("src/b.ts")).toEqual({
            reviewState: "changedSinceViewed", discussionCount: 2, label: "Changed since review · 2 discussions",
        })
    })
    test("next target follows file order, wraps once, and excludes the current item", () => {
        const order = ["a", "b", "c"]
        expect(nextCandidate(order, new Set(["b", "c"]), null)).toBe("b")
        expect(nextCandidate(order, new Set(["b", "c"]), "c")).toBe("b")
        expect(nextCandidate(order, new Set(["c"]), "c")).toBeNull()
        expect(nextCandidate([], new Set(), null)).toBeNull()
    })
    test("previous follows reverse order, wraps once and excludes the current item", () => {
        const order = ["a", "b", "c", "d"]
        const candidates = new Set(["a", "c", "d"])
        expect(nextCandidate(order, candidates, "d", -1)).toBe("c")
        expect(nextCandidate(order, candidates, "c", -1)).toBe("a")
        expect(nextCandidate(order, candidates, "a", -1)).toBe("d")
        expect(nextCandidate(order, candidates, null, -1)).toBe("d")
        expect(nextCandidate(order, candidates, "removed", -1)).toBe("d")
        expect(nextCandidate(order, new Set(["c"]), "c", -1)).toBeNull()
        expect(nextCandidate([], new Set(), null, -1)).toBeNull()
    })
    test("Show them selects the first file in the order that changed since viewed", () => {
        const states: Record<string, FileReviewState> = {
            "a.ts": "viewed", "b.ts": "partlyViewed", "c.ts": "changedSinceViewed", "d.ts": "changedSinceViewed",
        }
        const state = (key: string) => states[key]
        expect(firstChangedSinceViewed(["a.ts", "b.ts", "c.ts", "d.ts"], state)).toBe("c.ts")
        expect(firstChangedSinceViewed(["d.ts", "c.ts"], state)).toBe("d.ts")
        expect(firstChangedSinceViewed(["a.ts", "b.ts", "gone.ts"], state)).toBeNull()
        expect(firstChangedSinceViewed([], state)).toBeNull()
    })
    test("a view opens on the first file that is not skipped", () => {
        const skipped = (key: string) => key.endsWith(".lock")
        expect(openingFile(["bun.lock", "a.ts", "b.ts"], skipped)).toBe("a.ts")
        expect(openingFile(["a.ts", "bun.lock"], skipped)).toBe("a.ts")
        // Every file skipped: the first of them, never nothing.
        expect(openingFile(["bun.lock", "Cargo.lock"], skipped)).toBe("bun.lock")
        expect(openingFile([], skipped)).toBe("")
    })
    test("both directions use matching unreviewed files, never viewed or skipped files", () => {
        const order = files.map((file) => file.newPath!)
        const remaining = reviewFileList(files, progress, [], "", "all").remaining
        expect(nextCandidate(order, remaining, "src/b.ts")).toBe("docs/c.md")
        expect(nextCandidate(order, remaining, "docs/c.md")).toBe("src/b.ts")
        expect(nextCandidate(order, remaining, "docs/c.md", -1)).toBe("src/b.ts")
        expect(nextCandidate(order, remaining, "src/b.ts", -1)).toBe("docs/c.md")
        const filtered = reviewFileList(files, progress, [], "src/", "all").remaining
        expect(nextCandidate(order, filtered, "src/b.ts")).toBeNull()
        expect(nextCandidate(order, filtered, "src/b.ts", -1)).toBeNull()
        const unknown = reviewFileList(files, null, [], "", "all").remaining
        expect(nextCandidate(order, unknown, null)).toBeNull()
        expect(nextCandidate(order, unknown, null, -1)).toBeNull()
    })
})

describe("check triage", () => {
    test("sorts check groups stably and preserves non-passing provider states", () => {
        const checks: PullRequestCheck[] = [
            { name: "success", state: "passing", url: null },
            { name: "neutral", state: "neutral", url: null },
            { name: "fail one", state: "failing", url: null },
            { name: "pending", state: "pending", url: null },
            { name: "fail two", state: "failing", url: null },
            { name: "unknown", state: "unknown", url: null },
        ]
        expect(groupedChecks(checks).other.map((check) => check.name)).toEqual(["fail one", "fail two", "pending", "neutral", "unknown"])
        expect(groupedChecks(checks).passing.map((check) => check.name)).toEqual(["success"])
        expect(checkSummary(checks)).toBe("2 failed · 1 pending · 1 passed · 2 other")
        expect(checkSummary([])).toBe("No checks reported")
    })
})

describe("the Files view's shortcuts", () => {
    const plain = { altKey: false, ctrlKey: false, metaKey: false, shiftKey: false }

    test("each key names its action", () => {
        expect(reviewShortcut({ ...plain, key: "j" }, false)).toBe("nextFile")
        expect(reviewShortcut({ ...plain, key: "k" }, false)).toBe("previousFile")
        expect(reviewShortcut({ ...plain, key: "v" }, false)).toBe("toggleViewed")
        expect(reviewShortcut({ ...plain, key: "n" }, false)).toBe("nextThread")
        expect(reviewShortcut({ ...plain, key: "p" }, false)).toBe("previousThread")
        expect(reviewShortcut({ ...plain, key: "?" }, false)).toBe("keys")
        expect(reviewShortcut({ ...plain, key: "x" }, false)).toBeNull()
    })

    test("typing in a field, or a held modifier, leaves the key alone", () => {
        expect(reviewShortcut({ ...plain, key: "j" }, true)).toBeNull()
        expect(reviewShortcut({ ...plain, key: "?", shiftKey: true }, true)).toBeNull()
        for (const modifier of ["altKey", "ctrlKey", "metaKey", "shiftKey"] as const) {
            expect(reviewShortcut({ ...plain, key: "v", [modifier]: true }, false)).toBeNull()
            expect(reviewShortcut({ ...plain, key: "p", [modifier]: true }, false)).toBeNull()
        }
    })

    // `?` is typed with Shift on most layouts: that Shift is allowed, and no
    // other modifier.
    test("the Shift that types ? opens the key sheet, and no other modifier does", () => {
        expect(reviewShortcut({ ...plain, key: "?", shiftKey: true }, false)).toBe("keys")
        for (const modifier of ["altKey", "ctrlKey", "metaKey"] as const) {
            expect(reviewShortcut({ ...plain, key: "?", shiftKey: true, [modifier]: true }, false)).toBeNull()
        }
        // A capital letter is a shifted key, never a shortcut.
        expect(reviewShortcut({ ...plain, key: "J", shiftKey: true }, false)).toBeNull()
    })

    // *The key sheet*: it lists every key the view answers, and the diff's
    // line keys.
    test("the key sheet lists j, k, v, n, p and ?, then the line keys, each named", () => {
        expect(REVIEW_KEYS.files.map((key) => key.keys.join(""))).toEqual(["j", "k", "v", "n", "p", "?"])
        for (const key of REVIEW_KEYS.files) {
            expect(reviewShortcut({ ...plain, key: key.keys[0]!, shiftKey: key.keys[0] === "?" }, false)).not.toBeNull()
        }
        expect(REVIEW_KEYS.lines.flatMap((key) => key.names)).toEqual([
            "Tab", "Up arrow", "Down arrow", "Home", "End", "Left arrow", "Right arrow", "Enter",
        ])
        for (const key of [...REVIEW_KEYS.files, ...REVIEW_KEYS.lines]) {
            expect(key.names).toHaveLength(key.keys.length)
            expect(key.does).not.toBe("")
        }
    })
})

// `pr-review-workspace`: *Single-File Review Presentation*, *Focus follows
// the selection*.
describe("focus follows the selection", () => {
    const body = { name: "body" } as unknown as Element
    const inside = { name: "viewed box" } as unknown as Element
    const elsewhere = { name: "tree row" } as unknown as Element
    const leaving = { contains: (node: Node | null) => node === (inside as unknown as Node) }

    test("from nowhere or from the section being hidden, to the new heading", () => {
        expect(focusFollowsSelection(null, body, leaving)).toBe(true)
        expect(focusFollowsSelection(body, body, leaving)).toBe(true)
        expect(focusFollowsSelection(inside, body, leaving)).toBe(true)
        // Nothing hidden, as when the view first shows a file.
        expect(focusFollowsSelection(null, body, null)).toBe(true)
    })

    test("anywhere else, it stays", () => {
        expect(focusFollowsSelection(elsewhere, body, leaving)).toBe(false)
        expect(focusFollowsSelection(inside, body, null)).toBe(false)
    })
})

describe("the Change tab", () => {
    test("sits between Overview and Discussion only while a change is touched", () => {
        expect(workspaceTabs(true)).toEqual(["overview", "change", "discussion", "files"])
        expect(workspaceTabs(false)).toEqual(["overview", "discussion", "files"])
    })
    // `pr-review-workspace`: *The Tasks Tab*.
    test("Tasks follows Files only while a touched change lists a tasks file", () => {
        expect(workspaceTabs(true, true)).toEqual(["overview", "change", "discussion", "files", "tasks"])
        expect(workspaceTabs(true, false)).toEqual(["overview", "change", "discussion", "files"])
        expect(shownTab("tasks", workspaceTabs(true, false))).toBe("overview")
        expect(shownTab("tasks", workspaceTabs(true, true))).toBe("tasks")
        expect(tabByKey(workspaceTabs(true, true), "files", "ArrowRight")).toBe("tasks")
        expect(tabByKey(workspaceTabs(true, true), "overview", "End")).toBe("tasks")
    })
    test("a chosen tab not offered shows Overview", () => {
        expect(shownTab("change", workspaceTabs(false))).toBe("overview")
        expect(shownTab("change", workspaceTabs(true))).toBe("change")
        for (const tab of ["overview", "discussion", "files"] as const) {
            expect(shownTab(tab, workspaceTabs(false))).toBe(tab)
        }
    })
    test("the keys move in the order shown, wrapping", () => {
        const four = workspaceTabs(true)
        expect(tabByKey(four, "overview", "ArrowRight")).toBe("change")
        expect(tabByKey(four, "change", "ArrowRight")).toBe("discussion")
        expect(tabByKey(four, "files", "ArrowRight")).toBe("overview")
        expect(tabByKey(four, "overview", "ArrowLeft")).toBe("files")
        expect(tabByKey(four, "discussion", "ArrowLeft")).toBe("change")
        expect(tabByKey(four, "discussion", "Home")).toBe("overview")
        expect(tabByKey(four, "overview", "End")).toBe("files")
        expect(tabByKey(four, "overview", "Enter")).toBeNull()
        const three = workspaceTabs(false)
        expect(tabByKey(three, "overview", "ArrowRight")).toBe("discussion")
        expect(tabByKey(three, "discussion", "ArrowLeft")).toBe("overview")
        // A tab not shown steps from Overview's place.
        expect(tabByKey(three, "change", "ArrowRight")).toBe("discussion")
    })
})

describe("a narrow tab strip's resting place", () => {
    // Four tabs, 287 wide with 8px gaps, in a 214 view: Files starts at 221.
    const tabs = [{ left: 0, width: 62 }, { left: 70, width: 52 }, { left: 130, width: 83 }, { left: 221, width: 66 }]
    const files = (at: number) => Math.max(0, Math.min(at + 214, 287) - 221)
    const previous = (at: number, index: number) => tabs[index - 1]!.left + tabs[index - 1]!.width - at

    test("keeps the chosen tab whole", () => {
        for (let index = 0; index < tabs.length; index++) {
            const at = restingScroll(tabs, index, 214, 287)
            expect(at).toBeLessThanOrEqual(tabs[index]!.left)
            expect(at + 214).toBeGreaterThanOrEqual(tabs[index]!.left + tabs[index]!.width)
        }
    })

    test("Overview rests at the start, its next tab whole", () => {
        expect(restingScroll(tabs, 0, 214, 287)).toBe(0)
    })

    test("a middle tab leaves the tab before it peeking, and the rest toward the end", () => {
        const at = restingScroll(tabs, 1, 214, 287)
        expect(at).toBe(46)
        expect(previous(at, 1)).toBe(16)
        expect(files(at)).toBe(39)
    })

    test("the last tabs rest at the end", () => {
        expect(restingScroll(tabs, 2, 214, 287)).toBe(73)
        expect(restingScroll(tabs, 3, 214, 287)).toBe(73)
        expect(files(73)).toBe(66)
    })

    test("the next tab peeks before the one before does", () => {
        // Too narrow for both: an 80 view, chosen 70–122; the next starts at 130.
        const at = restingScroll(tabs, 1, 80, 287)
        expect(at + 80 - tabs[2]!.left).toBe(16)
        expect(previous(at, 1)).toBeLessThan(16)
    })

    test("a strip that fits rests at 0, and a tab wider than the view shows its start", () => {
        expect(restingScroll(tabs, 2, 300, 287)).toBe(0)
        expect(restingScroll(tabs, 2, 60, 287)).toBe(130)
        expect(restingScroll([], 0, 214, 287)).toBe(0)
    })
})
