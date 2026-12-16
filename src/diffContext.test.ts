import { describe, expect, test } from "bun:test"
import {
    EXPAND_STEP,
    NO_EXPANSION,
    TEXT_MISMATCH,
    TEXT_REFUSED_TEXT,
    endReached,
    TextRefusal,
    expandControls,
    expandGap,
    expandLabel,
    expandText,
    gapSize,
    hiddenLines,
    isRevealed,
    joined,
    revealedLineLabel,
    shownHunks,
    textMatches,
    type Expansion,
} from "./diffContext"
import { modelCopyText } from "./diffLayout"
import type { Hunk, Line } from "./types"

// `diff-view`: *Hidden Context Can Be Expanded*.

/// A file of `count` lines, line n reading `line n`.
function fileText(count: number): string[] {
    return Array.from({ length: count }, (_, index) => `line ${index + 1}`)
}

/// A hunk replacing new line `at` (old line `at - shift`) with one added and
/// one removed line, between a context line above and one below.
function changeAt(at: number, shift = 0, text = fileText(200)): Hunk {
    const old = at - shift
    return {
        oldStart: old - 1,
        oldLines: 3,
        newStart: at - 1,
        newLines: 3,
        section: null,
        lines: [
            { kind: "context", oldNo: old - 1, newNo: at - 1, text: text[at - 2] },
            { kind: "removed", oldNo: old, newNo: null, text: "was" },
            { kind: "added", oldNo: null, newNo: at, text: text[at - 1] },
            { kind: "context", oldNo: old + 1, newNo: at + 1, text: text[at] },
        ],
    }
}

/// Two hunks: new 40-42 and new 100-102, so the first gap holds new 1-39 and
/// the second new 43-99.
function twoHunks(): Hunk[] {
    return [changeAt(41), changeAt(101)]
}

function expandSteps(hunks: Hunk[], total: number | null, steps: [number, "up" | "down" | "all"][]): Expansion {
    return steps.reduce<Expansion>((expansion, [gap, edge]) => expandGap(hunks, gap, total, expansion, edge), NO_EXPANSION)
}

describe("the gaps a file's hunks leave", () => {
    test("above, between and below, below known once the text is read", () => {
        const hunks = twoHunks()
        expect(gapSize(hunks, 0, null)).toBe(39)
        expect(gapSize(hunks, 1, null)).toBe(57)
        expect(gapSize(hunks, 2, null)).toBeNull()
        expect(gapSize(hunks, 2, 200)).toBe(98)
        // A text shorter than the hunks reach leaves nothing below, never a
        // negative count.
        expect(gapSize(hunks, 2, 50)).toBe(0)
    })

    test("a hunk at the file's first line leaves nothing above it", () => {
        expect(gapSize([changeAt(2)], 0, null)).toBe(0)
    })

    test("an empty side is numbered by the line before it", () => {
        // `@@ -5,0 +6,2 @@`: two lines added after old line 5, which is new
        // line 5, so five lines lie above.
        const added: Hunk = {
            oldStart: 5,
            oldLines: 0,
            newStart: 6,
            newLines: 2,
            section: null,
            lines: [
                { kind: "added", oldNo: null, newNo: 6, text: "line 6" },
                { kind: "added", oldNo: null, newNo: 7, text: "line 7" },
            ],
        }
        expect(gapSize([added], 0, null)).toBe(5)
        const shown = shownHunks([added], fileText(9), expandSteps([added], 9, [[0, "all"], [1, "all"]]))
        expect(shown[0].hunk.lines.map((line) => [line.oldNo, line.newNo])).toEqual([
            [1, 1], [2, 2], [3, 3], [4, 4], [5, 5],
            [null, 6], [null, 7],
            [6, 8], [7, 9],
        ])
        // `@@ -3,2 +2,0 @@`: old lines 3-4 removed after new line 2.
        const removed: Hunk = {
            oldStart: 3,
            oldLines: 2,
            newStart: 2,
            newLines: 0,
            section: null,
            lines: [
                { kind: "removed", oldNo: 3, newNo: null, text: "a" },
                { kind: "removed", oldNo: 4, newNo: null, text: "b" },
            ],
        }
        expect(gapSize([removed], 0, null)).toBe(2)
        expect(gapSize([removed], 1, 5)).toBe(3)
        const around = shownHunks([removed], fileText(5), expandSteps([removed], 5, [[0, "all"], [1, "all"]]))
        expect(around[0].hunk.lines.map((line) => [line.oldNo, line.newNo])).toEqual([
            [1, 1], [2, 2], [3, null], [4, null], [5, 3], [6, 4], [7, 5],
        ])
        expect(around[0].hunk).toMatchObject({ oldStart: 1, oldLines: 7, newStart: 1, newLines: 5 })
    })

    test("old numbers follow the hunk beside them, from either edge", () => {
        // Two lines added after old line 5, then a change at new 31 (old 29):
        // the gap between holds new 8-29, old 6-27.
        const added: Hunk = {
            oldStart: 5, oldLines: 0, newStart: 6, newLines: 2, section: null,
            lines: [
                { kind: "added", oldNo: null, newNo: 6, text: "line 6" },
                { kind: "added", oldNo: null, newNo: 7, text: "line 7" },
            ],
        }
        const hunks = [added, changeAt(31, 2, fileText(40))]
        expect(gapSize(hunks, 1, null)).toBe(22)
        const text = fileText(40)
        const fromTop = shownHunks(hunks, text, expandGap(hunks, 1, null, NO_EXPANSION, "down"))
        const fromBottom = shownHunks(hunks, text, expandGap(hunks, 1, null, NO_EXPANSION, "up"))
        expect(fromTop[0].hunk.lines.slice(2).map((line) => [line.oldNo, line.newNo])).toEqual(
            Array.from({ length: 20 }, (_, index) => [6 + index, 8 + index]),
        )
        expect(fromBottom[1].hunk.lines.slice(0, 20).map((line) => [line.oldNo, line.newNo])).toEqual(
            Array.from({ length: 20 }, (_, index) => [8 + index, 10 + index]),
        )
    })

    test("the end is known without a read when the last hunk shows it", () => {
        expect(endReached([])).toBe(true)
        expect(endReached(twoHunks())).toBe(false)
        const last = changeAt(10)
        const ending = (noNewline: Line) => ({ ...last, lines: [...last.lines.slice(0, 3), noNewline] })
        expect(endReached([ending({ ...last.lines[3], noNewline: true })])).toBe(true)
        // A removed line without a newline ends the old version, and an
        // unchanged line below it would be in both.
        expect(endReached([ending({ kind: "removed", oldNo: 11, newNo: null, text: "x", noNewline: true })])).toBe(true)
        expect(endReached([ending({ kind: "removed", oldNo: 11, newNo: null, text: "x" })])).toBe(false)
        expect(endReached([{ ...last, oldStart: 0, oldLines: 0 }])).toBe(true)
        expect(endReached([{ ...last, newStart: 0, newLines: 0 }])).toBe(true)
        // Only the old side empty, or only the new: not the end.
        expect(endReached([{ ...last, oldStart: 0 }])).toBe(false)
        expect(endReached([{ ...last, oldLines: 0 }])).toBe(false)
        expect(endReached([{ ...last, newStart: 0 }])).toBe(false)
        expect(endReached([{ ...last, newLines: 0 }])).toBe(false)
        expect(gapSize([ending({ ...last.lines[3], noNewline: true })], 1, null)).toBe(0)
    })
})

describe("a step reveals 20 lines, or the whole gap", () => {
    test("expanding above a hunk starting at new line 41 shows new 21 to 40", () => {
        const hunks = [changeAt(42)]
        expect(hunks[0].newStart).toBe(41)
        const once = expandGap(hunks, 0, null, NO_EXPANSION, "up")
        const shown = shownHunks(hunks, fileText(200), once)[0]
        expect(shown.before).toBe(20)
        expect(shown.hunk.lines.slice(0, 20).map((line) => line.newNo)).toEqual(
            Array.from({ length: 20 }, (_, index) => 21 + index),
        )
        // Context lines with their old numbers: old = new − (41 − 41).
        expect(shown.hunk.lines[0]).toEqual({ kind: "context", oldNo: 21, newNo: 21, text: "line 21" })
        // The control remains while lines before 21 are hidden.
        expect(hiddenLines(hunks, 0, null, once)).toBe(20)
        expect(expandControls(hunks, 0, null, once)).toEqual(["all"])
        const twice = expandGap(hunks, 0, null, once, "up")
        expect(hiddenLines(hunks, 0, null, twice)).toBe(0)
        expect(expandControls(hunks, 0, null, twice)).toEqual([])
    })

    test("a gap of more than 20 steps 20 at a time, then shows the rest", () => {
        const hunks = twoHunks()
        expect(expandControls(hunks, 0, null, NO_EXPANSION)).toEqual(["up"])
        const first = expandGap(hunks, 0, null, NO_EXPANSION, "up")
        expect(first.get(0)).toEqual({ top: 0, bottom: 20 })
        // 19 hidden: one control for all of them.
        expect(expandControls(hunks, 0, null, first)).toEqual(["all"])
        expect(expandGap(hunks, 0, null, first, "up").get(0)).toEqual({ top: 0, bottom: 39 })
        expect(expandGap(hunks, 0, null, first, "all").get(0)).toEqual({ top: 0, bottom: 39 })
    })

    test("exactly 20 hidden lines are one step", () => {
        const hunks = [changeAt(22)]
        expect(gapSize(hunks, 0, null)).toBe(20)
        expect(expandControls(hunks, 0, null, NO_EXPANSION)).toEqual(["all"])
        const hunks21 = [changeAt(23)]
        expect(expandControls(hunks21, 0, null, NO_EXPANSION)).toEqual(["up"])
    })

    test("a gap between two hunks expands from either edge", () => {
        const hunks = twoHunks()
        expect(expandControls(hunks, 1, null, NO_EXPANSION)).toEqual(["down", "up"])
        const down = expandGap(hunks, 1, null, NO_EXPANSION, "down")
        expect(down.get(1)).toEqual({ top: 20, bottom: 0 })
        const both = expandGap(hunks, 1, null, down, "up")
        expect(both.get(1)).toEqual({ top: 20, bottom: 20 })
        expect(hiddenLines(hunks, 1, null, both)).toBe(17)
        expect(joined(hunks, 1, both)).toBe(false)
        const shown = shownHunks(hunks, fileText(200), both)
        // The lines below the first hunk follow its own lines; those above
        // the second precede its own.
        expect(shown[0].before).toBe(0)
        expect(shown[0].hunk.lines.slice(4).map((line) => line.newNo)).toEqual(
            Array.from({ length: 20 }, (_, index) => 43 + index),
        )
        expect(shown[0].hunk.lines[4]).toEqual({ kind: "context", oldNo: 43, newNo: 43, text: "line 43" })
        expect(shown[1].before).toBe(20)
        expect(shown[1].hunk.lines[0].newNo).toBe(80)
        expect(shown[1].hunk.lines[19].newNo).toBe(99)
        // The rest goes into the hunk below the gap.
        const all = expandGap(hunks, 1, null, both, "all")
        expect(all.get(1)).toEqual({ top: 20, bottom: 37 })
        expect(joined(hunks, 1, all)).toBe(true)
    })

    test("a small gap closes in one step and the two hunks read as one", () => {
        // 12 lines separate the hunks: new 13-24.
        const hunks = [changeAt(11), changeAt(26)]
        expect(gapSize(hunks, 1, null)).toBe(12)
        expect(expandControls(hunks, 1, null, NO_EXPANSION)).toEqual(["all"])
        expect(joined(hunks, 1, NO_EXPANSION)).toBe(false)
        const all = expandGap(hunks, 1, null, NO_EXPANSION, "all")
        expect(joined(hunks, 1, all)).toBe(true)
        const shown = shownHunks(hunks, fileText(200), all)
        expect(shown[1].joined).toBe(true)
        expect(shown[0].joined).toBe(false)
        expect(shown[1].hunk.lines.slice(0, 12).map((line) => line.newNo)).toEqual(
            Array.from({ length: 12 }, (_, index) => 13 + index),
        )
    })

    test("a step from one edge also stops at the other edge's lines", () => {
        const hunks = [changeAt(11), changeAt(46)]
        // 32 lines: new 13-44. Down 20, then up shows the 12 left.
        const down = expandGap(hunks, 1, null, NO_EXPANSION, "down")
        expect(expandControls(hunks, 1, null, down)).toEqual(["all"])
        expect(expandGap(hunks, 1, null, down, "up").get(1)).toEqual({ top: 20, bottom: 12 })
    })

    test("below the last hunk is offered until the file's end is known", () => {
        const hunks = twoHunks()
        expect(expandControls(hunks, 2, null, NO_EXPANSION)).toEqual(["down"])
        // Unknown size: nothing to step yet.
        expect(expandGap(hunks, 2, null, NO_EXPANSION, "down")).toBe(NO_EXPANSION)
        // A text of 110 lines leaves eight below new line 102.
        expect(expandControls(hunks, 2, 110, NO_EXPANSION)).toEqual(["all"])
        const all = expandGap(hunks, 2, 110, NO_EXPANSION, "all")
        expect(all.get(2)).toEqual({ top: 8, bottom: 0 })
        expect(expandControls(hunks, 2, 110, all)).toEqual([])
        const shown = shownHunks(hunks, fileText(110), all)[1]
        expect(shown.hunk.lines.slice(4).map((line) => [line.oldNo, line.newNo])).toEqual(
            Array.from({ length: 8 }, (_, index) => [103 + index, 103 + index]),
        )
        // A text that ends with the last hunk offers nothing below.
        expect(expandControls(hunks, 2, 102, NO_EXPANSION)).toEqual([])
        expect(expandGap(hunks, 2, 102, NO_EXPANSION, "down")).toBe(NO_EXPANSION)
    })

    test("a file with no hunks offers nothing", () => {
        expect(expandControls([], 0, null, NO_EXPANSION)).toEqual([])
    })

    test("a folded hunk takes no step", () => {
        const hunks = twoHunks()
        const second = (index: number) => index === 1
        const first = (index: number) => index === 0
        expect(expandControls(hunks, 1, null, NO_EXPANSION, second)).toEqual(["down"])
        expect(expandControls(hunks, 1, null, NO_EXPANSION, first)).toEqual(["up"])
        expect(expandControls(hunks, 0, null, NO_EXPANSION, first)).toEqual([])
        expect(expandControls(hunks, 2, null, NO_EXPANSION, second)).toEqual([])
        expect(expandControls(hunks, 2, null, NO_EXPANSION, first)).toEqual(["down"])
        // The rest of a small gap goes into the hunk below it, or the last.
        const small = [changeAt(11), changeAt(26)]
        expect(expandControls(small, 1, null, NO_EXPANSION, (index) => index === 1)).toEqual([])
        expect(expandControls(small, 1, null, NO_EXPANSION, (index) => index === 0)).toEqual(["all"])
        expect(expandControls(hunks, 2, 110, NO_EXPANSION, second)).toEqual([])
        expect(expandControls(hunks, 2, 110, NO_EXPANSION, first)).toEqual(["all"])
    })

    test("a gap that held nothing never joins", () => {
        const hunks = [changeAt(11), changeAt(14)]
        expect(gapSize(hunks, 1, null)).toBe(0)
        expect(joined(hunks, 1, NO_EXPANSION)).toBe(false)
        expect(expandGap(hunks, 1, null, NO_EXPANSION, "all")).toBe(NO_EXPANSION)
        // Neither the first gap nor the last is between two hunks.
        const all = expandSteps(hunks, 200, [[0, "up"], [0, "all"], [2, "down"]])
        expect(joined(hunks, 0, all)).toBe(false)
        expect(joined(hunks, 2, all)).toBe(false)
    })
})

describe("the hunks as shown", () => {
    test("a hunk with nothing revealed beside it is the model's own", () => {
        const hunks = twoHunks()
        const expansion = expandGap(hunks, 0, null, NO_EXPANSION, "up")
        const shown = shownHunks(hunks, fileText(200), expansion)
        expect(shown[1].hunk).toBe(hunks[1])
        expect(shown[1]).toEqual({ hunk: hunks[1], before: 0, own: 4, joined: false })
        expect(shown[0].hunk).not.toBe(hunks[0])
        expect(shown[0].own).toBe(4)
        // The shown hunk keeps its own lines and its heading's section.
        expect(shown[0].hunk.lines.slice(20)).toEqual(hunks[0].lines)
        expect(shown[0].hunk).toMatchObject({ oldStart: 20, oldLines: 23, newStart: 20, newLines: 23 })
    })

    test("revealed lines are told apart from the hunk's own", () => {
        const hunks = [changeAt(30)]
        const expansion = expandSteps(hunks, 40, [[0, "up"], [1, "all"]])
        const shown = shownHunks(hunks, fileText(40), expansion)[0]
        expect(shown.before).toBe(20)
        expect(shown.own).toBe(4)
        expect(shown.hunk.lines).toHaveLength(20 + 4 + 9)
        const revealedAt = shown.hunk.lines.map((_, index) => isRevealed(shown, index))
        expect(revealedAt.indexOf(false)).toBe(20)
        expect(revealedAt.lastIndexOf(false)).toBe(23)
        expect(revealedAt.filter(Boolean)).toHaveLength(29)
    })

    test("memoised per model, and recomputed for another expansion or text", () => {
        const hunks = twoHunks()
        const text = fileText(200)
        const expansion = expandGap(hunks, 1, null, NO_EXPANSION, "up")
        const shown = shownHunks(hunks, text, expansion)
        expect(shownHunks(hunks, text, expansion)).toBe(shown)
        expect(shownHunks(twoHunks(), text, expansion)).not.toBe(shown)
        expect(shownHunks(hunks, fileText(200), expansion)).not.toBe(shown)
        expect(shownHunks(hunks, text, new Map(expansion))).not.toBe(shown)
    })

    test("files that reveal nothing keep their own answers", () => {
        const [first, second] = [twoHunks(), twoHunks()]
        const text = fileText(200)
        const firstShown = shownHunks(first, text, NO_EXPANSION)
        const secondShown = shownHunks(second, text, NO_EXPANSION)
        expect(shownHunks(first, text, NO_EXPANSION)).toBe(firstShown)
        expect(shownHunks(second, text, NO_EXPANSION)).toBe(secondShown)
        expect(firstShown.map((entry) => entry.hunk)).toEqual(first)
        expect(firstShown[0].hunk).toBe(first[0])
    })

    test("a refusal reads as its words", () => {
        const refusal = new TextRefusal("no")
        expect(refusal.message).toBe("no")
        expect(String(refusal)).toBe("no")
    })

    test("a carriage return stays with the line, as the hunks carry it", () => {
        const text = ["a\r", "b\r", "c\r", "d\r"]
        const hunk: Hunk = {
            oldStart: 3, oldLines: 2, newStart: 3, newLines: 2, section: null,
            lines: [
                { kind: "context", oldNo: 3, newNo: 3, text: "c\r" },
                { kind: "removed", oldNo: 4, newNo: null, text: "x\r" },
                { kind: "added", oldNo: null, newNo: 4, text: "d\r" },
            ],
        }
        expect(textMatches([hunk], text)).toBe(true)
        const shown = shownHunks([hunk], text, expandGap([hunk], 0, null, NO_EXPANSION, "all"))[0]
        expect(shown.hunk.lines.slice(0, 2).map((line) => line.text)).toEqual(["a\r", "b\r"])
    })

    test("revealed lines are copied as shown, with the hunk's own", () => {
        const hunks = [changeAt(11), changeAt(26)]
        const expansion = expandGap(hunks, 1, null, NO_EXPANSION, "all")
        const shown = shownHunks(hunks, fileText(40), expansion).map((entry) => entry.hunk)
        const text = modelCopyText({
            start: { file: "a", hunk: 0, line: 3, offset: 0 },
            end: { file: "a", hunk: 1, line: 12, offset: 4 },
            inEffect: "unified",
            namedSide: null,
            hunksOf: () => shown,
        })
        expect(text).toBe(["line 12", ...fileText(24).slice(12), "line"].join("\n"))
    })
})

describe("a file's text against its hunks", () => {
    test("the text must hold every hunk's new lines as they are", () => {
        const hunks = twoHunks()
        expect(textMatches(hunks, fileText(200))).toBe(true)
        expect(textMatches(hunks, fileText(102))).toBe(true)
        // Too short to hold the last hunk.
        expect(textMatches(hunks, fileText(101))).toBe(false)
        // A line that differs, on the new side only: the removed line's text
        // is never in the new version.
        const changed = fileText(200)
        changed[100] = "other"
        expect(textMatches(hunks, changed)).toBe(false)
        const contextChanged = fileText(200)
        contextChanged[39] = "other"
        expect(textMatches(hunks, contextChanged)).toBe(false)
        // A new-side line with no number cannot be placed.
        const broken = twoHunks()
        broken[0].lines[2] = { ...broken[0].lines[2], newNo: null }
        expect(textMatches(broken, fileText(200))).toBe(false)
        expect(TEXT_MISMATCH).toBe("This file's text does not match its diff.")
        expect(TEXT_REFUSED_TEXT).toBe("Can't expand: the new version is deleted, larger than 8 MiB, or not text.")
    })
})

describe("the wording", () => {
    test("a control names the lines it reveals", () => {
        expect(expandText("up", 57)).toBe(`Show ${EXPAND_STEP} lines above`)
        expect(expandText("down", 57)).toBe("Show 20 lines below")
        expect(expandText("down", null)).toBe("Show more lines below")
        expect(expandText("up", null)).toBe("Show more lines above")
        expect(expandText("down", 7)).toBe("Show 7 lines below")
        expect(expandText("all", 12)).toBe("Show 12 hidden lines")
        expect(expandText("all", 1)).toBe("Show 1 hidden line")
        expect(expandText("all", null)).toBe("Show 0 hidden lines")
    })

    test("a control's name says which file and gap it reveals", () => {
        expect(expandLabel("up", 39, 0, 2, "src/api.ts")).toBe("Show 20 lines above: src/api.ts, before hunk 1")
        expect(expandLabel("down", 57, 1, 2, "a.ts")).toBe("Show 20 lines below: a.ts, between hunks 1 and 2")
        expect(expandLabel("all", 3, 2, 2, "a.ts")).toBe("Show 3 hidden lines: a.ts, after hunk 2")
        expect(expandLabel("down", null, 3, 2, "a.ts")).toBe("Show more lines below: a.ts, after hunk 2")
    })

    test("a revealed line is heard as expanded context", () => {
        expect(revealedLineLabel("new", 21)).toBe("new line 21, expanded context")
        expect(revealedLineLabel("old", 1)).toBe("old line 1, expanded context")
    })
})
