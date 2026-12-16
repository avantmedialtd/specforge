import { describe, expect, test } from "bun:test"
import { lineActionKey, lineActionMove, revealDelta, lineActionStop, type LineActionPlace } from "./lineActionFocus"

/// Unified: one action per row, in reading order.
const unified: LineActionPlace[] = [
    { key: "new:20", row: 0, side: "new" },
    { key: "old:21", row: 1, side: "old" },
    { key: "new:22", row: 2, side: "new" },
]

/// Side by side: a removed line beside an added one share row 1.
const split: LineActionPlace[] = [
    { key: "old:20", row: 0, side: "old" },
    { key: "new:20", row: 0, side: "new" },
    { key: "old:21", row: 1, side: "old" },
    { key: "new:21", row: 1, side: "new" },
    { key: "new:22", row: 2, side: "new" },
]

const plain = { altKey: false, ctrlKey: false, metaKey: false, shiftKey: false }

const disabled = (places: LineActionPlace[], ...keys: string[]): LineActionPlace[] =>
    places.map((place) => keys.includes(place.key) ? { ...place, disabled: true } : place)

describe("the file's one Tab stop", () => {
    test("is the first action, or the one last focused while it is rendered", () => {
        expect(lineActionStop(unified, null)).toBe(0)
        expect(lineActionStop(unified, { key: "new:22", index: 2 })).toBe(2)
        // The remembered line moved in reading order, as lines above it left.
        expect(lineActionStop(unified, { key: "new:22", index: 0 })).toBe(2)
        expect(lineActionStop([], { key: "new:22", index: 2 })).toBe(-1)
        expect(lineActionStop([], null)).toBe(-1)
    })

    test("falls to the nearest action in reading order when its line goes", () => {
        // *The last focused line is remembered*: gone, its neighbour, not the first.
        expect(lineActionStop(unified, { key: "new:99", index: 2 })).toBe(2)
        expect(lineActionStop(unified, { key: "new:99", index: 1 })).toBe(1)
        // Past the end, the last.
        expect(lineActionStop(unified, { key: "new:99", index: 7 })).toBe(2)
        // A disabled neighbour gives way to the nearest enabled one, the later on a tie.
        expect(lineActionStop(disabled(unified, "old:21"), { key: "new:99", index: 1 })).toBe(2)
        expect(lineActionStop(disabled(unified, "old:21", "new:22"), { key: "new:99", index: 2 })).toBe(0)
    })

    test("skips a disabled action, yet keeps a stop when every action is disabled", () => {
        expect(lineActionStop(disabled(unified, "new:20"), null)).toBe(1)
        expect(lineActionStop(disabled(unified, "new:22"), { key: "new:22", index: 2 })).toBe(1)
        const none = disabled(unified, "new:20", "old:21", "new:22")
        expect(lineActionStop(none, null)).toBe(0)
        expect(lineActionStop(none, { key: "old:21", index: 1 })).toBe(1)
        expect(lineActionStop(none, { key: "new:99", index: 2 })).toBe(2)
    })
})

describe("moving between line actions", () => {
    test("up and down step in reading order and stop at either end", () => {
        expect(lineActionMove(unified, 0, "ArrowDown", false)).toBe(1)
        expect(lineActionMove(unified, 1, "ArrowDown", false)).toBe(2)
        expect(lineActionMove(unified, 2, "ArrowDown", false)).toBeNull()
        expect(lineActionMove(unified, 2, "ArrowUp", false)).toBe(1)
        expect(lineActionMove(unified, 0, "ArrowUp", false)).toBeNull()
        // A disabled action is passed over.
        expect(lineActionMove(disabled(unified, "old:21"), 0, "ArrowDown", false)).toBe(2)
        expect(lineActionMove(disabled(unified, "new:22"), 1, "ArrowDown", false)).toBeNull()
    })

    test("side by side, up and down stay on the focused half", () => {
        expect(lineActionMove(split, 0, "ArrowDown", true)).toBe(2)
        expect(lineActionMove(split, 1, "ArrowDown", true)).toBe(3)
        expect(lineActionMove(split, 3, "ArrowDown", true)).toBe(4)
        expect(lineActionMove(split, 4, "ArrowUp", true)).toBe(3)
        expect(lineActionMove(split, 3, "ArrowUp", true)).toBe(1)
        // The old half ends at row 1.
        expect(lineActionMove(split, 2, "ArrowDown", true)).toBeNull()
        expect(lineActionMove(split, 0, "ArrowUp", true)).toBeNull()
        // Unified, the same places read straight down.
        expect(lineActionMove(split, 0, "ArrowDown", false)).toBe(1)
    })

    test("Home and End go to the first and last, and nowhere from there", () => {
        expect(lineActionMove(unified, 1, "Home", false)).toBe(0)
        expect(lineActionMove(unified, 1, "End", false)).toBe(2)
        expect(lineActionMove(unified, 0, "Home", false)).toBeNull()
        expect(lineActionMove(unified, 2, "End", false)).toBeNull()
        expect(lineActionMove(disabled(unified, "new:20"), 2, "Home", false)).toBe(1)
        expect(lineActionMove(disabled(unified, "new:22"), 0, "End", false)).toBe(1)
        // Either half, side by side.
        expect(lineActionMove(split, 4, "Home", true)).toBe(0)
        expect(lineActionMove(split, 0, "End", true)).toBe(4)
    })

    // *Crossing halves side by side*.
    test("side by side, right and left cross to the other half of the same row", () => {
        expect(lineActionMove(split, 2, "ArrowRight", true)).toBe(3)
        expect(lineActionMove(split, 3, "ArrowLeft", true)).toBe(2)
        // Already on the side the key points to.
        expect(lineActionMove(split, 3, "ArrowRight", true)).toBeNull()
        expect(lineActionMove(split, 2, "ArrowLeft", true)).toBeNull()
        // A row with one half has no other to cross to.
        expect(lineActionMove(split, 4, "ArrowLeft", true)).toBeNull()
        // Nor one whose other half is disabled.
        expect(lineActionMove(disabled(split, "new:21"), 2, "ArrowRight", true)).toBeNull()
        // Unified rows hold one action each.
        expect(lineActionMove(unified, 1, "ArrowRight", false)).toBeNull()
        expect(lineActionMove(unified, 0, "ArrowLeft", false)).toBeNull()
    })

    test("from no action there is nowhere to go", () => {
        expect(lineActionMove(unified, 3, "ArrowUp", false)).toBeNull()
        expect(lineActionMove([], 0, "Home", false)).toBeNull()
    })

    test("only the six keys, unmodified, are the line actions'", () => {
        for (const key of ["ArrowUp", "ArrowDown", "Home", "End", "ArrowLeft", "ArrowRight"]) {
            expect(lineActionKey({ ...plain, key })).toBe(key as ReturnType<typeof lineActionKey>)
            for (const modifier of ["altKey", "ctrlKey", "metaKey", "shiftKey"] as const) {
                expect(lineActionKey({ ...plain, key, [modifier]: true })).toBeNull()
            }
        }
        for (const key of ["Enter", " ", "Tab", "j", "PageDown"]) {
            expect(lineActionKey({ ...plain, key })).toBeNull()
        }
    })
})

describe("showing the focused line", () => {
    test("scrolls up under the pinned heading, down to the port's bottom, or not at all", () => {
        expect(revealDelta(150, 170, 100, 500)).toBe(0)
        expect(revealDelta(80, 100, 100, 500)).toBe(-20)
        expect(revealDelta(510, 530, 100, 500)).toBe(30)
        // Exactly at either edge already shows.
        expect(revealDelta(100, 500, 100, 500)).toBe(0)
        // Taller than the room: its top shows.
        expect(revealDelta(300, 900, 100, 500)).toBe(200)
    })
})
