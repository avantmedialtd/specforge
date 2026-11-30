import { describe, expect, test } from "bun:test"
import {
    COMMIT_HISTORY_STORAGE_KEY,
    readMirroredCommitHistory,
    writeMirroredCommitHistory,
    type CommitHistoryStore,
} from "./commitHistory"

function fakeStore(initial?: string): CommitHistoryStore & { data: Map<string, string> } {
    const data = new Map<string, string>()
    if (initial !== undefined) { data.set(COMMIT_HISTORY_STORAGE_KEY, initial) }
    return {
        data,
        getItem: (key) => data.get(key) ?? null,
        setItem: (key, value) => {
            data.set(key, value)
        },
    }
}

const throwingStore: CommitHistoryStore = {
    getItem: () => {
        throw new Error("blocked")
    },
    setItem: () => {
        throw new Error("blocked")
    },
}

describe("the first-paint mirror", () => {
    test("round-trips both values under the documented key", () => {
        const store = fakeStore()
        writeMirroredCommitHistory(false, store)
        expect(store.data.get(COMMIT_HISTORY_STORAGE_KEY)).toBe("false")
        expect(readMirroredCommitHistory(store)).toBe(false)

        writeMirroredCommitHistory(true, store)
        expect(store.data.get(COMMIT_HISTORY_STORAGE_KEY)).toBe("true")
        expect(readMirroredCommitHistory(store)).toBe(true)
    })

    test("the key sits beside the rail's own view state", () => {
        expect(COMMIT_HISTORY_STORAGE_KEY).toBe("specforge.commitHistoryEnabled")
    })

    test("an empty store reads as on — a first run keeps the graph", () => {
        expect(readMirroredCommitHistory(fakeStore())).toBe(true)
    })

    test("only the exact value this module writes reads as off", () => {
        for (const value of ["true", "", "0", "no", "FALSE", " false"]) {
            expect(readMirroredCommitHistory(fakeStore(value))).toBe(true)
        }
        expect(readMirroredCommitHistory(fakeStore("false"))).toBe(false)
    })

    test("a store that throws reads as on and swallows writes", () => {
        expect(readMirroredCommitHistory(throwingStore)).toBe(true)
        expect(() => writeMirroredCommitHistory(false, throwingStore)).not.toThrow()
    })

    test("no store at all reads as on and ignores writes", () => {
        expect(readMirroredCommitHistory(null)).toBe(true)
        expect(() => writeMirroredCommitHistory(false, null)).not.toThrow()
    })
})
