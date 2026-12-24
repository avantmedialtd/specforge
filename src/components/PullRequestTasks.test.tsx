import { describe, expect, test } from "bun:test"
import { renderToStaticMarkup } from "react-dom/server"
import type { ArtifactRead, ArtifactReads } from "../hooks/useArtifactReads"
import { touchedChanges } from "../pullRequestChange"
import type { DiffFile } from "../types"
import {
    changeTasksEntries, knownTaskProgress, PullRequestTasksSection, TasksStatusItem, taskStatusText,
} from "./PullRequestTasks"

const at = (id: string) => `openspec/changes/${id}/tasks.md`

function modified(path: string, status: DiffFile["status"] = { kind: "modified" }): DiffFile {
    return {
        oldPath: path, newPath: status.kind === "deleted" ? null : path, oldMode: "100644", newMode: "100644",
        status, additions: 1, deletions: 1, content: { kind: "hunks", hunks: [] },
    }
}

/// Reads holding `texts` by path and `states` for the rest.
function readsOf(texts: Record<string, string>, states: Record<string, ArtifactRead> = {}): ArtifactReads {
    return {
        stateOf: (path) => states[path] ?? null,
        textOf: (artifact) => texts[artifact.path] ?? null,
        held: (path) => path in texts,
        request: () => {},
        retry: () => {},
    }
}

const nothing = () => {}
const render = (entries: ReturnType<typeof changeTasksEntries>) => renderToStaticMarkup(
    <PullRequestTasksSection entries={entries} onShow={nothing} onRead={nothing} onRetry={nothing} />)

// `pr-review-workspace`: *The Tasks Tab*.
describe("the tasks files Overview shows", () => {
    test("one per change that lists a tasks file, less a deleted one and one with no task", () => {
        const changes = touchedChanges([
            modified(at("a")), modified(at("b"), { kind: "deleted" }), modified(at("c")),
            modified("openspec/changes/d/design.md"), modified(at("e")),
        ])
        const entries = changeTasksEntries(changes, readsOf({ [at("a")]: "- [x] 1.1 A\n- [ ] 1.2 B", [at("c")]: "No task here." }))
        expect(entries.map((entry) => [entry.change.id, entry.text === null])).toEqual([["a", false], ["e", true]])
        // Only what is known is counted.
        expect(knownTaskProgress(entries)).toEqual({ completed: 1, total: 2 })
        expect(knownTaskProgress(entries.slice(1))).toBeNull()
        expect(taskStatusText({ completed: 1, total: 2 })).toBe("1 of 2 done")
    })
})

describe("the Tasks tab", () => {
    const one = (text: string) => changeTasksEntries(touchedChanges([modified(at("a"))]), readsOf({ [at("a")]: text }))

    test("every task shows under its group in the file's order, finished ones marked, and one change is not named", () => {
        const html = render(one("## 1. Build\n- [x] 1.1 Done\n- [ ] 1.2 Add `serde`\n## 2. Check\n- [x] 2.1 Ran"))
        expect(html).toContain("2 of 3 tasks done")
        expect(html).not.toContain("pr-tasks-change")
        expect(html).not.toContain("<details")
        const order = ["1. Build", "Done: </span>", "1.1 Done", "Open: </span>", "<code>serde</code>", "2. Check", "2.1 Ran"]
            .map((part) => html.indexOf(part))
        expect(order.every((at) => at >= 0)).toBe(true)
        expect([...order].sort((a, b) => a - b)).toEqual(order)
        expect(html.match(/pr-task--done/g)).toHaveLength(2)
        expect(html).toContain("Show tasks.md in Change")
    })

    test("every task done says so, with no meter", () => {
        const html = render(one("- [x] 1.1 A\n- [X] 1.2 B"))
        expect(html).toContain("All 2 tasks done")
        expect(html).not.toContain("progressbar")
        expect(html.match(/pr-task--done/g)).toHaveLength(2)
        expect(render(one("- [x] 1.1 A"))).toContain("1 of 1 task done")
        expect(render([])).toContain("holds no task")
    })

    test("a task's text is text: no markup, no link, hidden characters escaped", () => {
        const html = render(one("- [ ] 1.1 <img src=x> [a](https://example.com) \u202e"))
        expect(html).not.toContain("<img")
        expect(html).not.toContain("<a ")
        expect(html).toContain("&lt;img src=x&gt; [a](https://example.com)")
        expect(html).not.toContain("\u202e")
    })

    test("several changes are named, and each unread one says where its read stands", () => {
        const changes = touchedChanges(["a", "b", "c", "d"].map((id) => modified(at(id))))
        const html = render(changeTasksEntries(changes, readsOf({ [at("a")]: "- [ ] 1.1 Open" }, {
            [at("b")]: { status: "reading" },
            [at("c")]: { status: "failed", text: "GitHub did not answer. Try again.", retry: true },
        })))
        expect(html.match(/pr-tasks-change/g)).toHaveLength(4)
        expect(html).toContain("Loading…")
        expect(html).toContain("GitHub did not answer. Try again.")
        expect(html.match(/>Try again</g)).toHaveLength(1)
        // The fourth was not read by the view: the reader asks.
        expect(html.match(/>Read tasks</g)).toHaveLength(1)
        const fixed = render(changeTasksEntries(changes.slice(2, 3), readsOf({}, {
            [at("c")]: { status: "failed", text: "Gone.", retry: false },
        })))
        expect(fixed).toContain("Gone.")
        expect(fixed).not.toContain("Try again")
    })
})

describe("the header's Tasks item", () => {
    test("shows a meter while work is left and none once done", () => {
        const under = renderToStaticMarkup(<TasksStatusItem progress={{ completed: 12, total: 20 }} onOpen={nothing} />)
        expect(under).toContain("Tasks")
        expect(under).toContain("12 of 20 done")
        expect(under).toContain("progressbar")
        const done = renderToStaticMarkup(<TasksStatusItem progress={{ completed: 20, total: 20 }} onOpen={nothing} />)
        expect(done).toContain("20 of 20 done")
        expect(done).not.toContain("progressbar")
    })
})
