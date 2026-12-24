import { describe, expect, test } from "bun:test"
import {
    artifactOf, artifactReadFailureText, artifactReadKey, artifactsToRead, changeOfPath, changeTasks, eagerTaskPaths,
    EAGER_TASK_READS, escapedPlain, keepArtifactText, readArtifactText, readRetryable, sumProgress, taskProgress,
    taskProgressText, tasksArtifact, taskTextSpans, textOfLines, touchedChanges, wholeAddedText,
} from "./pullRequestChange"
import type { DiffFile, FileStatus, Line, PullRequestReference } from "./types"

const reference: PullRequestReference = { provider: "github", owner: "acme", repo: "app", number: 7 }

function added(path: string, texts: string[], noNewline = false): DiffFile {
    const lines: Line[] = texts.map((text, index) => ({
        kind: "added", oldNo: null, newNo: index + 1, text,
        ...(noNewline && index === texts.length - 1 ? { noNewline: true as const } : {}),
    }))
    return {
        oldPath: null, newPath: path, oldMode: null, newMode: "100644", status: { kind: "added" },
        additions: texts.length, deletions: 0,
        content: { kind: "hunks", hunks: texts.length === 0 ? [] : [
            { oldStart: 0, oldLines: 0, newStart: 1, newLines: texts.length, section: null, lines },
        ] },
    }
}

function changed(path: string, status: FileStatus = { kind: "modified" }, oldPath: string | null = path): DiffFile {
    return {
        oldPath: status.kind === "added" ? null : oldPath,
        newPath: status.kind === "deleted" ? null : path,
        oldMode: "100644", newMode: "100644", status, additions: 1, deletions: 1,
        content: { kind: "hunks", hunks: [] },
    }
}

/// A file with one changed line, so a move of it is not a move alone.
function edited(file: DiffFile): DiffFile {
    return { ...file, content: { kind: "hunks", hunks: [{ oldStart: 1, oldLines: 1, newStart: 1, newLines: 1, section: null, lines: [
        { kind: "removed", oldNo: 1, newNo: null, text: "a" }, { kind: "added", oldNo: null, newNo: 1, text: "b" },
    ] }] } }
}

describe("which changes a path belongs to", () => {
    test("an active change's file, at any depth", () => {
        expect(changeOfPath("openspec/changes/add-rate-limits/proposal.md"))
            .toEqual({ id: "add-rate-limits", archived: false, rest: "proposal.md" })
        expect(changeOfPath("openspec/changes/add-rate-limits/specs/api/spec.md"))
            .toEqual({ id: "add-rate-limits", archived: false, rest: "specs/api/spec.md" })
    })

    test("an archived change's file, named without its date", () => {
        expect(changeOfPath("openspec/changes/archive/2026-12-16-add-rate-limits/tasks.md"))
            .toEqual({ id: "add-rate-limits", archived: true, rest: "tasks.md" })
    })

    test("anything else is no change's", () => {
        for (const path of [
            "openspec/specs/api/spec.md",
            "openspec/changes/README.md",
            "openspec/changes/archive/README.md",
            "openspec/changes/archive/add-rate-limits/tasks.md",
            "openspec/changes/archive/2026-12-16/tasks.md",
            "openspec/changes/archive/2026-12-16-x",
            "openspec/changes//proposal.md",
            "openspec/changes/add-rate-limits/",
            "pkg/openspec/changes/add-rate-limits/proposal.md",
            "src/openspec/changes.ts",
        ]) {
            expect(changeOfPath(path)).toBeNull()
        }
    })
})

test("artifacts are the four kinds, a spec by its capability", () => {
    expect(artifactOf("proposal.md")).toEqual({ kind: "proposal", capability: null })
    expect(artifactOf("design.md")).toEqual({ kind: "design", capability: null })
    expect(artifactOf("tasks.md")).toEqual({ kind: "tasks", capability: null })
    expect(artifactOf("specs/api/spec.md")).toEqual({ kind: "spec", capability: "api" })
    for (const rest of [".openspec.yaml", "notes.md", "specs/api/notes.md", "specs/api/deep/spec.md", "specs/spec.md", "Proposal.md"]) {
        expect(artifactOf(rest)).toBeNull()
    }
})

describe("the changes a pull request touches", () => {
    test("none when no path is under openspec/changes", () => {
        expect(touchedChanges([changed("src/a.ts"), changed("openspec/specs/api/spec.md")])).toEqual([])
    })

    test("each change by name, its artifacts in order, with their status", () => {
        const files = [
            changed("openspec/changes/zeta/tasks.md"),
            changed("openspec/changes/add-rate-limits/specs/web/spec.md"),
            added("openspec/changes/add-rate-limits/tasks.md", ["- [ ] 1.1 Do"]),
            changed("openspec/changes/add-rate-limits/design.md", { kind: "deleted" }),
            changed("openspec/changes/add-rate-limits/specs/api/spec.md"),
            added("openspec/changes/add-rate-limits/proposal.md", ["# Rate limits"]),
            changed("openspec/changes/add-rate-limits/.openspec.yaml"),
            changed("src/a.ts"),
        ]
        const changes = touchedChanges(files)
        expect(changes.map((change) => change.id)).toEqual(["add-rate-limits", "zeta"])
        expect(changes[0]!.archived).toBe(false)
        expect(changes[0]!.artifacts.map((artifact) => [artifact.name, artifact.kind, artifact.capability, artifact.status]))
            .toEqual([
                ["proposal.md", "proposal", null, "added"],
                ["design.md", "design", null, "deleted"],
                ["tasks.md", "tasks", null, "added"],
                ["specs/api/spec.md", "spec", "api", "modified"],
                ["specs/web/spec.md", "spec", "web", "modified"],
            ])
        // A deleted file is keyed by its old path, the one its diff names.
        expect(changes[0]!.artifacts[1]!.path).toBe("openspec/changes/add-rate-limits/design.md")
        expect(changes[1]!.artifacts.map((artifact) => artifact.path)).toEqual(["openspec/changes/zeta/tasks.md"])
    })

    test("a change touched by other files alone has no artifacts", () => {
        expect(touchedChanges([changed("openspec/changes/tidy/.openspec.yaml")]))
            .toEqual([{ id: "tidy", archived: false, archivedHere: false, artifacts: [] }])
    })

    test("archiving moves the artifacts: one change, archived here, its files at their new paths", () => {
        const archive = "openspec/changes/archive/2026-12-16-add-rate-limits"
        const changes = touchedChanges([
            changed(`${archive}/proposal.md`, { kind: "renamed", similarity: 100 }, "openspec/changes/add-rate-limits/proposal.md"),
            edited(changed(`${archive}/tasks.md`, { kind: "renamed", similarity: 90 }, "openspec/changes/add-rate-limits/tasks.md")),
            // A spec renamed on its way into the archive is still the move.
            changed(`${archive}/specs/web/spec.md`, { kind: "renamed", similarity: 100 }, "openspec/changes/add-rate-limits/specs/api/spec.md"),
        ])
        expect(changes).toHaveLength(1)
        expect(changes[0]!.archived).toBe(true)
        expect(changes[0]!.archivedHere).toBe(true)
        expect(changes[0]!.artifacts.map((artifact) => [artifact.path, artifact.status])).toEqual([
            [`${archive}/proposal.md`, "moved"],
            [`${archive}/tasks.md`, "modified"],
            [`${archive}/specs/web/spec.md`, "moved"],
        ])
    })

    test("an edit to a change archived before says archived, not archived here", () => {
        const [change] = touchedChanges([changed("openspec/changes/archive/2026-01-02-old/tasks.md")])
        expect([change!.archived, change!.archivedHere]).toEqual([true, false])
        const [active] = touchedChanges([changed("openspec/changes/new/tasks.md")])
        expect([active!.archived, active!.archivedHere]).toEqual([false, false])
    })

    test("a spec renamed within its change leaves the old one deleted", () => {
        const [change] = touchedChanges([
            changed("openspec/changes/x/specs/sync/spec.md", { kind: "renamed", similarity: 100 }, "openspec/changes/x/specs/queue/spec.md"),
        ])
        expect(change!.artifacts.map((artifact) => [artifact.name, artifact.status])).toEqual([
            ["specs/queue/spec.md", "deleted"],
            ["specs/sync/spec.md", "moved"],
        ])
        expect(change!.archivedHere).toBe(false)
    })

    test("an archive seen as a delete and an add shows the artifact that stands", () => {
        const archive = "openspec/changes/archive/2026-12-16-x/proposal.md"
        for (const files of [
            [changed("openspec/changes/x/proposal.md", { kind: "deleted" }), added(archive, ["# X"])],
            [added(archive, ["# X"]), changed("openspec/changes/x/proposal.md", { kind: "deleted" })],
        ]) {
            const [change] = touchedChanges(files)
            expect(change!.artifacts.map((artifact) => [artifact.path, artifact.status])).toEqual([[archive, "added"]])
            expect(change!.archivedHere).toBe(true)
        }
    })

    test("an artifact in both folders shows the archived one", () => {
        const archive = "openspec/changes/archive/2026-12-16-x/tasks.md"
        for (const files of [
            [changed("openspec/changes/x/tasks.md"), changed(archive)],
            [changed(archive), changed("openspec/changes/x/tasks.md")],
        ]) {
            const [change] = touchedChanges(files)
            expect(change!.artifacts.map((artifact) => artifact.path)).toEqual([archive])
            expect([change!.archived, change!.archivedHere]).toEqual([true, false])
        }
    })

    test("a file moved out of a change leaves it deleted there", () => {
        const changes = touchedChanges([
            changed("openspec/changes/b/proposal.md", { kind: "renamed", similarity: 100 }, "openspec/changes/a/proposal.md"),
            changed("docs/design.md", { kind: "renamed", similarity: 100 }, "openspec/changes/a/design.md"),
        ])
        expect(changes.map((change) => [change.id, change.artifacts.map((artifact) => [artifact.name, artifact.status, artifact.path])]))
            .toEqual([
                ["a", [["proposal.md", "deleted", "openspec/changes/b/proposal.md"], ["design.md", "deleted", "docs/design.md"]]],
                ["b", [["proposal.md", "moved", "openspec/changes/b/proposal.md"]]],
            ])
    })

    test("a change's other states count as modified, a move with no changed line as moved", () => {
        const status = (file: DiffFile) => touchedChanges([file])[0]!.artifacts[0]!.status
        for (const kind of [{ kind: "modeChanged" }, { kind: "typeChanged" }] as FileStatus[]) {
            expect(status(changed("openspec/changes/x/tasks.md", kind))).toBe("modified")
        }
        const copied = changed("openspec/changes/x/tasks.md", { kind: "copied", similarity: 80 }, "openspec/changes/y/tasks.md")
        expect(status(copied)).toBe("moved")
        expect(status(edited(copied))).toBe("modified")
        expect(status({ ...copied, content: { kind: "withheld" } })).toBe("modified")
    })
})

describe("an added artifact that arrived whole", () => {
    test("renders from its lines, ending in a newline", () => {
        expect(wholeAddedText(added("p.md", ["# Title", "", "Body"]))).toBe("# Title\n\nBody\n")
    })

    test("honours the no-newline flag", () => {
        expect(wholeAddedText(added("p.md", ["# Title", "Body"], true))).toBe("# Title\nBody")
    })

    test("an added file with no hunk or no line is read instead", () => {
        expect(wholeAddedText(added("p.md", []))).toBeNull()
        const file = added("p.md", ["a"])
        expect(wholeAddedText({ ...file, content: { kind: "hunks", hunks: [
            { oldStart: 0, oldLines: 0, newStart: 0, newLines: 0, section: null, lines: [] },
        ] } })).toBeNull()
        expect(wholeAddedText({ ...file, content: { kind: "binary" } })).toBeNull()
    })

    test("a hunk with an old side, or fewer lines than its header counts, is not whole", () => {
        const file = added("p.md", ["a", "b"])
        const hunk = file.content.kind === "hunks" ? file.content.hunks[0]! : null
        expect(wholeAddedText({ ...file, content: { kind: "hunks", hunks: [{ ...hunk!, oldLines: 1 }] } })).toBeNull()
        expect(wholeAddedText({ ...file, content: { kind: "hunks", hunks: [{ ...hunk!, newLines: 3 }] } })).toBeNull()
        expect(wholeAddedText({ ...file, additions: null, content: { kind: "hunks", hunks: [{ ...hunk!, newLines: 1, lines: hunk!.lines.slice(0, 1) }] } })).toBe("a\n")
    })

    test("is decided once per file", () => {
        const file = added("p.md", ["a"])
        expect(wholeAddedText(file)).toBe("a\n")
        // The answer stays the file's, whatever is done to its arrays after.
        if (file.content.kind === "hunks") { file.content.hunks.length = 0 }
        expect(wholeAddedText(file)).toBe("a\n")
    })

    test("across hunks, as long as no line is missing", () => {
        const file = added("p.md", ["a", "b", "c"])
        const lines = file.content.kind === "hunks" ? file.content.hunks[0]!.lines : []
        const split: DiffFile = { ...file, content: { kind: "hunks", hunks: [
            { oldStart: 0, oldLines: 0, newStart: 1, newLines: 1, section: null, lines: lines.slice(0, 1) },
            { oldStart: 0, oldLines: 0, newStart: 2, newLines: 2, section: null, lines: lines.slice(1) },
        ] } }
        expect(wholeAddedText(split)).toBe("a\nb\nc\n")
        const gap: DiffFile = { ...file, content: { kind: "hunks", hunks: [
            { oldStart: 0, oldLines: 0, newStart: 1, newLines: 1, section: null, lines: lines.slice(0, 1) },
            { oldStart: 0, oldLines: 0, newStart: 3, newLines: 1, section: null, lines: lines.slice(2) },
        ] } }
        expect(wholeAddedText(gap)).toBeNull()
    })

    test("anything else is read", () => {
        const file = added("p.md", ["a", "b"])
        expect(wholeAddedText({ ...file, status: { kind: "modified" } })).toBeNull()
        expect(wholeAddedText({ ...file, content: { kind: "withheld" } })).toBeNull()
        expect(wholeAddedText({ ...file, content: { kind: "tooLarge" } })).toBeNull()
        expect(wholeAddedText({ ...file, additions: 3 })).toBeNull()
        expect(wholeAddedText({ ...file, additions: null })).toBe("a\nb\n")
        const lines = file.content.kind === "hunks" ? file.content.hunks[0]!.lines : []
        const context: DiffFile = { ...file, content: { kind: "hunks", hunks: [
            { oldStart: 1, oldLines: 1, newStart: 1, newLines: 2, section: null,
                lines: [{ kind: "context", oldNo: 1, newNo: 1, text: "a" }, lines[1]!] },
        ] } }
        expect(wholeAddedText(context)).toBeNull()
        const late: DiffFile = { ...file, content: { kind: "hunks", hunks: [
            { oldStart: 0, oldLines: 0, newStart: 2, newLines: 1, section: null,
                lines: [{ kind: "added", oldNo: null, newNo: 2, text: "b" }] },
        ] } }
        expect(wholeAddedText(late)).toBeNull()
    })
})

test("a text read's lines join into its text", () => {
    expect(textOfLines(["# T", "", "- [x] 1.1"])).toBe("# T\n\n- [x] 1.1")
    expect(textOfLines([])).toBe("")
})

describe("tasks progress", () => {
    test("counts task lines as the change browser does", () => {
        const text = [
            "## 1. Decisions",
            "- [x] 1.1 Done",
            "  - [X] 1.2 Nested, done",
            "- [ ] 1.3 Open",
            "\t- [ ] 1.4 Tab-indented",
            "* [ ] not a dash",
            "- [-] not a mark",
            "- [x]no space",
            "- [ ]",
            "Some - [ ] in prose",
            "- [x] 2.1 Windows line\r",
        ].join("\n")
        expect(taskProgress(text)).toEqual({ completed: 3, total: 5 })
    })

    test("trims what Rust's trim_start does: NEL and no-break space, never the byte-order mark", () => {
        expect(taskProgress("\u0085- [x] a\n\u00a0- [ ] b\n\u3000- [ ] c")).toEqual({ completed: 1, total: 3 })
        expect(taskProgress("\ufeff- [x] a")).toEqual({ completed: 0, total: 0 })
    })

    test("is worded as tasks done, and not at all without tasks", () => {
        expect(taskProgressText({ completed: 12, total: 20 })).toBe("12 of 20 tasks done")
        expect(taskProgressText({ completed: 0, total: 1 })).toBe("0 of 1 task done")
        expect(taskProgressText({ completed: 0, total: 0 })).toBeNull()
        expect(taskProgress("# Tasks\n\nNone yet.")).toEqual({ completed: 0, total: 0 })
    })
})

test("a failed read says why", () => {
    expect(artifactReadFailureText("github", "refused", null, false))
        .toBe("This file can't be shown as text: it is too large or not text.")
    expect(artifactReadFailureText("bitbucket", "unavailable", null, true))
        .toBe("BitBucket doesn't serve this file's text for a pull request from a fork.")
    expect(artifactReadFailureText("bitbucket", "unavailable", null, false))
        .toBe("BitBucket no longer has this file at these commits.")
    expect(artifactReadFailureText("github", "unavailable", null, true))
        .toBe("GitHub no longer has this file at these commits.")
    expect(artifactReadFailureText("github", "deferred", 100, false, () => "10:00"))
        .toBe("GitHub's rate limit holds until 10:00. Try again after then.")
    expect(artifactReadFailureText("github", "transient", null, false)).toBe("GitHub did not answer. Try again.")
})

test("untrusted text in an attribute or option shows its hidden characters as labels", () => {
    expect(escapedPlain("plain-id")).toBe("plain-id")
    const hidden = escapedPlain("a\u202eb")
    expect(hidden).not.toContain("\u202e")
    expect(hidden.startsWith("a") && hidden.endsWith("b")).toBe(true)
})

test("only a provider that did not answer, a rate limit or the transport is worth trying again", () => {
    for (const reason of ["transient", "deferred", "transport"] as const) { expect(readRetryable(reason)).toBe(true) }
    for (const reason of ["unauthenticated", "unavailable", "refused", "redirected"] as const) { expect(readRetryable(reason)).toBe(false) }
})

describe("reads, once per commits", () => {
    test("a key names the pull request, the commits and the file", () => {
        const key = artifactReadKey(reference, "h1", "b1", "openspec/changes/x/tasks.md")
        expect(key).not.toBe(artifactReadKey(reference, "h2", "b1", "openspec/changes/x/tasks.md"))
        expect(key).not.toBe(artifactReadKey(reference, "h1", "b2", "openspec/changes/x/tasks.md"))
        expect(key).not.toBe(artifactReadKey({ ...reference, number: 8 }, "h1", "b1", "openspec/changes/x/tasks.md"))
        expect(key).not.toBe(artifactReadKey(reference, "h1", "b1", "openspec/changes/x/design.md"))
    })

    test("only what did not arrive whole and was not read is read", () => {
        const change = touchedChanges([
            added("openspec/changes/once/proposal.md", ["# Once"]),
            changed("openspec/changes/once/design.md", { kind: "deleted" }),
            changed("openspec/changes/once/tasks.md"),
            changed("openspec/changes/once/specs/api/spec.md"),
        ])[0]!
        const keyOf = (path: string) => artifactReadKey(reference, "once-head", "base", path)
        expect(artifactsToRead(change, keyOf).map((artifact) => artifact.name)).toEqual(["tasks.md", "specs/api/spec.md"])
        keepArtifactText(keyOf("openspec/changes/once/tasks.md"), "- [x] 1.1")
        expect(readArtifactText(keyOf("openspec/changes/once/tasks.md"))).toBe("- [x] 1.1")
        expect(artifactsToRead(change, keyOf).map((artifact) => artifact.name)).toEqual(["specs/api/spec.md"])
        // A text the tab holds is not read again, though the cache lost it.
        const heldKey = keyOf("openspec/changes/once/specs/api/spec.md")
        expect(artifactsToRead(change, keyOf, (key) => key === heldKey)).toEqual([])
        // Other commits read again.
        const later = (path: string) => artifactReadKey(reference, "once-later", "base", path)
        expect(artifactsToRead(change, later).map((artifact) => artifact.name)).toEqual(["tasks.md", "specs/api/spec.md"])
    })

    test("the latest 64 texts are kept", () => {
        for (let index = 0; index < 65; index++) { keepArtifactText(`bounded-${index}`, `${index}`) }
        expect(readArtifactText("bounded-0")).toBeUndefined()
        expect(readArtifactText("bounded-1")).toBe("1")
        keepArtifactText("bounded-1", "again")
        keepArtifactText("bounded-65", "65")
        expect(readArtifactText("bounded-1")).toBe("again")
        expect(readArtifactText("bounded-2")).toBeUndefined()
    })
})

// `pr-review-workspace`: *The Tasks Tab*.
describe("a tasks file's tasks", () => {
    const text = [
        "# Tasks", "", "- [x] 0.1 Before any group", "",
        "## 1. Setup  ", "- [x] 1.1 Add `serde`", "  - [ ] 1.2 Nested, open", "Not a task", "",
        "## 2. Nothing here", "",
        "### 3. Verify", "- [X] 3.1 Run tests", "- [ ]no space, no task", "- [ ] 3.2 ",
    ].join("\r\n")

    test("groups follow the nearest heading, and a heading with no task is no group", () => {
        expect(changeTasks(text)).toEqual([
            { title: "Tasks", tasks: [{ done: true, text: "0.1 Before any group" }] },
            { title: "1. Setup", tasks: [{ done: true, text: "1.1 Add `serde`" }, { done: false, text: "1.2 Nested, open" }] },
            { title: "3. Verify", tasks: [{ done: true, text: "3.1 Run tests" }, { done: false, text: "3.2" }] },
        ])
        expect(changeTasks("- [ ] a\n## One\n- [x] b")).toEqual([
            { title: null, tasks: [{ done: false, text: "a" }] },
            { title: "One", tasks: [{ done: true, text: "b" }] },
        ])
        expect(changeTasks("## Only a heading\n\nProse.")).toEqual([])
    })

    test("a heading with a long run of spaces is cut in linear time", () => {
        const run = " ".repeat(200_000)
        // A pattern spanning the title backtracks over the run for minutes,
        // which the test's own time limit fails.
        for (const end of ["\u2028", "\r", "x"]) {
            const [group] = changeTasks(`## Title${run}${end}\n- [ ] a`)
            expect(group!.title!.startsWith("Title")).toBe(true)
            expect(group!.tasks).toEqual([{ done: false, text: "a" }])
        }
        expect(changeTasks(`##${run}\n- [ ] a`)).toEqual([{ title: null, tasks: [{ done: false, text: "a" }] }])
        expect(changeTasks("##NoSpace\n- [ ] a")).toEqual([{ title: null, tasks: [{ done: false, text: "a" }] }])
    })

    test("the list holds exactly the tasks the count counts", () => {
        const groups = changeTasks(text)
        const all = groups.flatMap((group) => group.tasks)
        expect({ completed: all.filter((task) => task.done).length, total: all.length }).toEqual(taskProgress(text))
    })

    test("a pair of backticks is code, an unpaired one is text", () => {
        expect(taskTextSpans("Add `a` and `b` here")).toEqual([
            { code: false, text: "Add " }, { code: true, text: "a" }, { code: false, text: " and " },
            { code: true, text: "b" }, { code: false, text: " here" },
        ])
        expect(taskTextSpans("One ` alone")).toEqual([{ code: false, text: "One ` alone" }])
        expect(taskTextSpans("`a` then ` open")).toEqual([{ code: true, text: "a" }, { code: false, text: " then ` open" }])
        expect(taskTextSpans("plain")).toEqual([{ code: false, text: "plain" }])
        expect(taskTextSpans("")).toEqual([])
    })

    test("counts sum", () => {
        expect(sumProgress([{ completed: 1, total: 2 }, { completed: 3, total: 5 }])).toEqual({ completed: 4, total: 7 })
        expect(sumProgress([])).toEqual({ completed: 0, total: 0 })
    })
})

describe("the tasks files Overview reads", () => {
    const at = (id: string) => `openspec/changes/${id}/tasks.md`

    test("a change's tasks file is the one it lists and does not delete", () => {
        const [listed] = touchedChanges([changed(at("a")), changed("openspec/changes/a/proposal.md")])
        expect(tasksArtifact(listed!)?.path).toBe(at("a"))
        const [deleted] = touchedChanges([changed(at("b"), { kind: "deleted" })])
        expect(tasksArtifact(deleted!)).toBeNull()
        const [none] = touchedChanges([changed("openspec/changes/c/design.md")])
        expect(tasksArtifact(none!)).toBeNull()
    })

    test("the first four changes with one are read, less any that arrived whole", () => {
        const ids = ["a", "b", "c", "d", "e", "f"]
        const changes = touchedChanges([
            changed("openspec/changes/0-none/design.md"),
            added(at("b"), ["- [ ] 1.1 Whole"]),
            ...ids.filter((id) => id !== "b").map((id) => changed(at(id))),
        ])
        expect(EAGER_TASK_READS).toBe(4)
        // `0-none` has no tasks file and takes no place; `b` takes one and needs no read.
        expect(eagerTaskPaths(changes)).toEqual([at("a"), at("c"), at("d")])
        expect(eagerTaskPaths([])).toEqual([])
    })
})
