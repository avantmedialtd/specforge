import { describe, expect, test } from "bun:test"
import {
    WORD_DIFF_MAX_CHARS,
    WORD_DIFF_MAX_SHARE,
    WORD_DIFF_MAX_TOKENS,
    commonTokens,
    wordEmphasis,
    wordTokens,
    type WordRange,
} from "./wordDiff"

/// The emphasised texts of a line, for reading a test at a glance.
const pieces = (text: string, ranges: readonly WordRange[]) => ranges.map(({ start, end }) => text.slice(start, end))

// `diff-view`: *Changed Words Are Emphasised*.
describe("wordTokens", () => {
    test("a word is a run of letters, digits and underscores", () => {
        expect(wordTokens("const max_len2 = 10;")).toEqual(["const", " ", "max_len2", " ", "=", " ", "10", ";"])
    })

    test("a run of whitespace is one token, and every other character one of its own", () => {
        expect(wordTokens("a  \t b->c")).toEqual(["a", "  \t ", "b", "-", ">", "c"])
    })

    test("letters of any script make words, and a character outside the basic plane is one token", () => {
        expect(wordTokens("größe = 😀😀")).toEqual(["größe", " ", "=", " ", "😀", "😀"])
    })

    test("the tokens re-spell the text exactly", () => {
        const text = "fn main() {\r\n\tprintln!(\"héllo, {}\", x_1);  }"
        expect(wordTokens(text).join("")).toBe(text)
        expect(wordTokens("")).toEqual([])
    })

    test("combining marks belong to their word", () => {
        expect(wordTokens("नमस्ते")).toEqual(["नमस्ते"])
        expect(wordTokens("le cafe\u0301 est")).toEqual(["le", " ", "cafe\u0301", " ", "est"])
    })
})

describe("wordEmphasis", () => {
    test("a one-word edit emphasises that word on each side", () => {
        const old = "const limit = 10;"
        const next = "const limit = 20;"
        const emphasis = wordEmphasis(old, next)!
        expect(pieces(old, emphasis.old)).toEqual(["10"])
        expect(pieces(next, emphasis.new)).toEqual(["20"])
        expect(emphasis.old).toEqual([{ start: 14, end: 16 }])
    })

    test("a word added on one side alone emphasises nothing on the other", () => {
        const old = "return value"
        const next = "return await value"
        const emphasis = wordEmphasis(old, next)!
        expect(emphasis.old).toEqual([])
        expect(pieces(next, emphasis.new)).toEqual(["await "])
    })

    test("neighbouring differing tokens join into one range; common ones between keep them apart", () => {
        const old = "a.b(c, d)"
        const next = "a.x(c, y)"
        const emphasis = wordEmphasis(old, next)!
        expect(pieces(old, emphasis.old)).toEqual(["b", "d"])
        expect(pieces(next, emphasis.new)).toEqual(["x", "y"])
        const joined = wordEmphasis("let total = first + second + third + fourth", "let total = a.b + second + third + fourth")!
        expect(pieces("let total = a.b + second + third + fourth", joined.new)).toEqual(["a.b"])
    })

    test("a word is emphasised whole, never a few of its letters", () => {
        const old = "const height = renderedLine * lineHeight"
        const next = "const height = renderedLines * lineHeight"
        const emphasis = wordEmphasis(old, next)!
        expect(pieces(old, emphasis.old)).toEqual(["renderedLine"])
        expect(pieces(next, emphasis.new)).toEqual(["renderedLines"])
    })

    test("offsets count UTF-16 units, as a line's tokens do", () => {
        const old = "😀 a = 1"
        const next = "😀 a = 2"
        const emphasis = wordEmphasis(old, next)!
        expect(emphasis.old).toEqual([{ start: 7, end: 8 }])
        expect(pieces(next, emphasis.new)).toEqual(["2"])
    })

    test("a whitespace change is a change of its run", () => {
        const emphasis = wordEmphasis("if (a)  {", "if (a) {")!
        expect(pieces("if (a)  {", emphasis.old)).toEqual(["  "])
        expect(pieces("if (a) {", emphasis.new)).toEqual([" "])
    })

    test("identical lines, and two empty ones, carry none", () => {
        expect(wordEmphasis("same text", "same text")).toBeNull()
        expect(wordEmphasis("", "")).toBeNull()
    })

    test("a rewritten line is left alone: more than 60% of the longer line differs", () => {
        expect(WORD_DIFF_MAX_SHARE).toBe(0.6)
        expect(wordEmphasis("const limit = 10;", "return fetchEverything(now);")).toBeNull()
        expect(wordEmphasis("", "something new")).toBeNull()
        expect(wordEmphasis("something old", "")).toBeNull()
    })

    test("60% differing exactly still emphasises; just past it does not", () => {
        // "aaaa bbbbbb" vs "aaaa cccccc": 6 of 11 differ on each side.
        expect(wordEmphasis("aaaa bbbbbb", "aaaa cccccc")).not.toBeNull()
        // 6 differing of 10: exactly 0.6.
        expect(wordEmphasis("aaa bbbbbb", "aaa cccccc")).not.toBeNull()
        // 7 of 11 differ.
        expect(wordEmphasis("aaa bbbbbbb", "aaa ccccccc")).toBeNull()
    })

    test("a line over 500 characters is left alone, at 500 it is compared", () => {
        expect(WORD_DIFF_MAX_CHARS).toBe(500)
        const head = "x".repeat(497)
        expect(wordEmphasis(`${head} a;`, `${head} b;`)).not.toBeNull()
        expect(`${head} a;`.length).toBe(500)
        expect(wordEmphasis(`${head}x a;`, `${head} b;`)).toBeNull()
        expect(wordEmphasis(`${head} b;`, `${head}x a;`)).toBeNull()
    })

    test("a line over 200 tokens is left alone, at 200 it is compared", () => {
        expect(WORD_DIFF_MAX_TOKENS).toBe(200)
        const atLimit = "a ".repeat(99) + "b;"
        expect(wordTokens(atLimit)).toHaveLength(200)
        expect(wordEmphasis(atLimit, "a ".repeat(99) + "c;")).not.toBeNull()
        const over = "a ".repeat(100) + "b;"
        expect(wordTokens(over)).toHaveLength(202)
        expect(wordEmphasis(over, atLimit)).toBeNull()
        expect(wordEmphasis(atLimit, over)).toBeNull()
    })

    test("the common subsequence is a longest one, not the first match greedily taken", () => {
        const old = "x a b c"
        const next = "a b c x"
        const emphasis = wordEmphasis(old, next)!
        // Keeping "a b c" (5 tokens) beats keeping "x" (1 token).
        expect(pieces(old, emphasis.old)).toEqual(["x "])
        expect(pieces(next, emphasis.new)).toEqual([" x"])
    })
    test("an accent written as a mark of its own changes the whole word", () => {
        const old = "le café est"
        const next = "le cafè est"
        const emphasis = wordEmphasis(old, next)!
        expect(pieces(old, emphasis.old)).toEqual(["café"])
        expect(pieces(next, emphasis.new)).toEqual(["cafè"])
        const composed = wordEmphasis("le café est", "le cafè est")!
        expect(pieces("le café est", composed.old)).toEqual(["café"])
        expect(pieces("le cafè est", composed.new)).toEqual(["cafè"])
    })
})

/// The whole-table comparison `commonTokens` stood for before it trimmed the
/// ends: its results must be the same.
function untrimmedCommonTokens(a: readonly string[], b: readonly string[]): [boolean[], boolean[]] {
    const width = b.length + 1
    const table = new Uint16Array((a.length + 1) * width)
    for (let i = a.length - 1; i >= 0; i -= 1) {
        for (let j = b.length - 1; j >= 0; j -= 1) {
            table[i * width + j] = a[i] === b[j]
                ? table[(i + 1) * width + j + 1] + 1
                : Math.max(table[(i + 1) * width + j], table[i * width + j + 1])
        }
    }
    const keptA = a.map(() => false)
    const keptB = b.map(() => false)
    let i = 0
    let j = 0
    while (i < a.length && j < b.length) {
        if (a[i] === b[j]) {
            keptA[i] = true
            keptB[j] = true
            i += 1
            j += 1
        } else if (table[(i + 1) * width + j] >= table[i * width + j + 1]) {
            i += 1
        } else {
            j += 1
        }
    }
    return [keptA, keptB]
}

describe("commonTokens", () => {
    test("trimming the shared ends keeps the whole table's choice where the suffix could match earlier", () => {
        // The suffix `a` could be matched at b's start; the whole table does
        // that, and so must the trimmed comparison.
        const a = ["x", "a"]
        const b = ["a", "y", "a"]
        expect(commonTokens(a, b)).toEqual(untrimmedCommonTokens(a, b))
        expect(commonTokens(a, b)).toEqual([[false, true], [true, false, false]])
        expect(commonTokens(b, a)).toEqual(untrimmedCommonTokens(b, a))
    })

    test("every pair of sequences of up to five tokens from three gets the whole table's result", () => {
        const alphabet = ["a", "b", "c"]
        const sequences: string[][] = [[]]
        for (let length = 1; length <= 5; length += 1) {
            for (const sequence of sequences.filter((candidate) => candidate.length === length - 1)) {
                for (const token of alphabet) { sequences.push([...sequence, token]) }
            }
        }
        let mismatches = 0
        for (const a of sequences) {
            for (const b of sequences) {
                if (!Bun.deepEquals(commonTokens(a, b), untrimmedCommonTokens(a, b))) { mismatches += 1 }
            }
        }
        expect(sequences).toHaveLength(364)
        expect(mismatches).toBe(0)
    })

    test("longer random pairs, mostly shared at both ends, get the whole table's result", () => {
        // A fixed linear congruential sequence, so a failure reproduces.
        let seed = 12345
        const next = (bound: number) => {
            seed = (seed * 1103515245 + 12345) % 2147483648
            return seed % bound
        }
        const tokens = (length: number) => Array.from({ length }, () => ["a", "b", " ", "c", "d"][next(5)])
        for (let round = 0; round < 2000; round += 1) {
            const prefix = tokens(next(30))
            const suffix = tokens(next(30))
            const a = [...prefix, ...tokens(next(8)), ...suffix]
            const b = [...prefix, ...tokens(next(8)), ...suffix]
            expect(commonTokens(a, b)).toEqual(untrimmedCommonTokens(a, b))
        }
    })

    test("a one-word edit in a long line keeps every other token", () => {
        const a = wordTokens(`${"word ".repeat(90)}old ${"word ".repeat(90)}`)
        const b = wordTokens(`${"word ".repeat(90)}new ${"word ".repeat(90)}`)
        const [keptA, keptB] = commonTokens(a, b)
        expect(keptA.filter((kept) => !kept)).toHaveLength(1)
        expect(a[keptA.indexOf(false)]).toBe("old")
        expect(b[keptB.indexOf(false)]).toBe("new")
    })
})
