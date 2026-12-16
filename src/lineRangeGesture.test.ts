import { describe, expect, test } from "bun:test"
import { dragRange, highlightedRange, parseLinePlace, shiftClickAnchor } from "./lineRangeGesture"
import type { DiffFile, Hunk, Line } from "./types"

// `pull-request-actions`: *A Range Is Chosen on Its Lines*.

function numbered(start: number, count: number): Hunk {
    const lines = Array.from({ length: count }, (_, index): Line => ({
        kind: "context",
        oldNo: start + index,
        newNo: start + index,
        text: `line ${start + index}`,
    }))
    return { oldStart: start, oldLines: count, newStart: start, newLines: count, section: null, lines }
}

/// New lines 20–30 in one hunk and 40–45 in the next, plus a removed run
/// (old 50–52) in a third.
const FILE: DiffFile = {
    oldPath: "src/api.ts",
    newPath: "src/api.ts",
    oldMode: "100644",
    newMode: "100644",
    status: { kind: "modified" },
    additions: 0,
    deletions: 3,
    content: {
        kind: "hunks",
        hunks: [
            numbered(20, 11),
            numbered(40, 6),
            {
                oldStart: 50, oldLines: 3, newStart: 46, newLines: 0, section: null,
                lines: [50, 51, 52].map((oldNo): Line => ({ kind: "removed", oldNo, newNo: null, text: `old ${oldNo}` })),
            },
        ],
    },
}

describe("parseLinePlace", () => {
    test("reads a side and a line", () => {
        expect(parseLinePlace("new:24")).toEqual({ side: "new", line: 24 })
        expect(parseLinePlace("old:7")).toEqual({ side: "old", line: 7 })
    })

    test("anything else names no line", () => {
        for (const value of [null, undefined, "", "new:", "new:0", "both:3", "new:3x", " new:3", "new:-1"]) {
            expect(parseLinePlace(value)).toBeNull()
        }
    })
})

describe("dragRange", () => {
    const pressed = { side: "new", line: 24 } as const

    test("dragging across lines selects from the pressed line to the one under the pointer", () => {
        expect(dragRange(FILE, pressed, { side: "new", line: 27 }, null))
            .toEqual({ side: "new", startLine: 24, line: 27 })
        expect(dragRange(FILE, pressed, { side: "new", line: 21 }, null))
            .toEqual({ side: "new", startLine: 21, line: 24 })
    })

    test("a drag past the hunk stops at its edge", () => {
        expect(dragRange(FILE, pressed, { side: "new", line: 42 }, null))
            .toEqual({ side: "new", startLine: 24, line: 30 })
    })

    test("back on the pressed line it is a plain click again", () => {
        const held = { side: "new", startLine: 24, line: 27 } as const
        expect(dragRange(FILE, pressed, { side: "new", line: 24 }, held)).toBeNull()
    })

    test("a line of the other side, or no line, keeps the range so far", () => {
        const held = { side: "new", startLine: 24, line: 27 } as const
        expect(dragRange(FILE, pressed, { side: "old", line: 51 }, held)).toBe(held)
        expect(dragRange(FILE, pressed, null, held)).toBe(held)
        expect(dragRange(FILE, pressed, null, null)).toBeNull()
    })

    test("an old-side drag stays in its run of removed lines", () => {
        expect(dragRange(FILE, { side: "old", line: 50 }, { side: "old", line: 60 }, null))
            .toEqual({ side: "old", startLine: 50, line: 52 })
    })
})

describe("shiftClickAnchor", () => {
    const open = { path: "src/api.ts", side: "new", line: 24 } as const

    test("widens an open comment to the clicked line, which it moves to", () => {
        expect(shiftClickAnchor(FILE, "src/api.ts", { side: "new", line: 30 }, open))
            .toEqual({ path: "src/api.ts", side: "new", line: 30, startLine: 24 })
    })

    test("runs from the open range's earlier end, so a click inside it narrows it", () => {
        const ranged = { ...open, line: 28, startLine: 24 }
        expect(shiftClickAnchor(FILE, "src/api.ts", { side: "new", line: 26 }, ranged))
            .toEqual({ path: "src/api.ts", side: "new", line: 26, startLine: 24 })
    })

    test("a click above the earlier end moves the comment to that end", () => {
        expect(shiftClickAnchor(FILE, "src/api.ts", { side: "new", line: 21 }, open))
            .toEqual({ path: "src/api.ts", side: "new", line: 24, startLine: 21 })
    })

    test("a click past the hunk's edge is clamped to it", () => {
        expect(shiftClickAnchor(FILE, "src/api.ts", { side: "new", line: 44 }, open))
            .toEqual({ path: "src/api.ts", side: "new", line: 30, startLine: 24 })
    })

    test("a click on the open line narrows to that line alone", () => {
        expect(shiftClickAnchor(FILE, "src/api.ts", { side: "new", line: 24 }, { ...open, startLine: 22 }))
            .toEqual({ path: "src/api.ts", side: "new", line: 24, startLine: 22 })
        expect(shiftClickAnchor(FILE, "src/api.ts", { side: "new", line: 24 }, open))
            .toEqual({ path: "src/api.ts", side: "new", line: 24, startLine: null })
    })

    test("no open comment in the file means a plain click", () => {
        expect(shiftClickAnchor(FILE, "src/api.ts", { side: "new", line: 30 }, null)).toBeNull()
        expect(shiftClickAnchor(FILE, "src/api.ts", { side: "new", line: 30 }, { ...open, path: "src/b.ts" }))
            .toBeNull()
    })

    test("a line of the other side is ignored", () => {
        expect(shiftClickAnchor(FILE, "src/api.ts", { side: "old", line: 51 }, open)).toBe("ignore")
    })
})

describe("highlightedRange", () => {
    test("a pending drag wins over the open comment", () => {
        const selecting = { path: "a", side: "new", startLine: 3, line: 6 } as const
        expect(highlightedRange(FILE, "a", selecting, { path: "a", side: "new", line: 9 }))
            .toEqual({ side: "new", startLine: 3, line: 6 })
    })

    test("an open comment highlights its range, or its one line", () => {
        expect(highlightedRange(FILE, "a", null, { path: "a", side: "old", line: 52, startLine: 50 }))
            .toEqual({ side: "old", startLine: 50, line: 52 })
        expect(highlightedRange(FILE, "a", null, { path: "a", side: "new", line: 9 }))
            .toEqual({ side: "new", startLine: 9, line: 9 })
    })

    test("an open comment's start its line no longer reaches falls back to the line", () => {
        expect(highlightedRange(FILE, "a", null, { path: "a", side: "new", line: 25, startLine: 22 }))
            .toEqual({ side: "new", startLine: 22, line: 25 })
        // Before its hunk, and in an earlier one.
        expect(highlightedRange(FILE, "a", null, { path: "a", side: "new", line: 25, startLine: 12 }))
            .toEqual({ side: "new", startLine: 25, line: 25 })
        expect(highlightedRange(FILE, "a", null, { path: "a", side: "new", line: 42, startLine: 30 }))
            .toEqual({ side: "new", startLine: 42, line: 42 })
    })

    test("another file's drag or comment highlights nothing here", () => {
        expect(highlightedRange(FILE, "a", { path: "b", side: "new", startLine: 1, line: 2 }, null)).toBeNull()
        expect(highlightedRange(FILE, "a", null, { path: "b", side: "new", line: 9 })).toBeNull()
    })
})
