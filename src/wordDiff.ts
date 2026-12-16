/// Which words of a changed line differ from the line it pairs with
/// (`diff-view`: *Changed Words Are Emphasised*; design D1).
///
/// A removed line and an added line are compared only when side by side
/// shows them on one row (`splitRows`); `diffHighlight.ts` does that pairing
/// and memoises the result per hunk. This module only compares two texts.
/// Both are split into tokens: a word is a run of letters, combining marks,
/// digits and underscores, a run of whitespace is one token, and every other
/// character is one token of its own. A longest common subsequence over the
/// tokens leaves the differing ones, which become the emphasis ranges of each
/// side.
///
/// Pure and total, for the reason `diffLayout.ts` gives in its header.

/// One emphasised run of a line: UTF-16 offsets into its text, `start`
/// included and `end` excluded, the units a line's tokens and escape segments
/// count in.
export interface WordRange {
    readonly start: number
    readonly end: number
}

/// The emphasis of one paired removed and added line: the ranges of each.
export interface WordEmphasis {
    readonly old: readonly WordRange[]
    readonly new: readonly WordRange[]
}

/// A pair either line of which is longer than this is left alone.
export const WORD_DIFF_MAX_CHARS = 500
/// A pair either line of which splits into more tokens than this is left
/// alone, which is what bounds the comparison, quadratic in the tokens the
/// two lines do not share at either end.
export const WORD_DIFF_MAX_TOKENS = 200
/// A pair whose differing characters pass this share of the longer line is a
/// rewrite, where emphasis would be noise.
export const WORD_DIFF_MAX_SHARE = 0.6

/// Combining marks belong to their word: a vowel sign or virama in Devanagari,
/// or an accent written as a mark of its own, never splits one.
const TOKEN = /[\p{L}\p{M}\p{N}_]+|\s+|[^]/gu

/// A text's tokens, in order, their texts concatenating to it. A character
/// outside the basic plane is one token, never half of a surrogate pair.
export function wordTokens(text: string): string[] {
    return text.match(TOKEN) ?? []
}

/// The emphasis of a removed line `old` paired with an added line `next`, or
/// null when the pair is left alone: either line is over the character or
/// token limit, more than the limit's share of the longer line differs, or
/// nothing differs at all.
export function wordEmphasis(old: string, next: string): WordEmphasis | null {
    const longest = Math.max(old.length, next.length)
    if (longest === 0 || longest > WORD_DIFF_MAX_CHARS) { return null }
    const a = wordTokens(old)
    const b = wordTokens(next)
    if (a.length > WORD_DIFF_MAX_TOKENS || b.length > WORD_DIFF_MAX_TOKENS) { return null }
    const [keptA, keptB] = commonTokens(a, b)
    const rangesA = differingRanges(a, keptA)
    const rangesB = differingRanges(b, keptB)
    if (rangesA.length === 0 && rangesB.length === 0) { return null }
    // The common characters are the same on both sides, so the longer line
    // is also the one with more differing characters.
    const differing = Math.max(covered(rangesA), covered(rangesB))
    if (differing / longest > WORD_DIFF_MAX_SHARE) { return null }
    return { old: rangesA, new: rangesB }
}

/// Which tokens of each side are in one longest common subsequence of the
/// two. The table is filled from the ends, so the walk from the start picks
/// the earliest match when two are as long.
///
/// Only the middle the two do not share at either end gets a table, so a
/// one-word edit costs time in proportion to its line, not its square, and the
/// result is the one the whole table gives. The walk matches equal heads
/// before it reads the table, which is the common prefix. A common suffix adds
/// its length to every entry of the middle's table, so the walk compares the
/// same there; once one side's middle is spent, the rest of that side is the
/// suffix, which the walk on the whole table matches earliest first into the
/// other side's rest. The tests hold it to the whole table's result.
export function commonTokens(a: readonly string[], b: readonly string[]): [boolean[], boolean[]] {
    const keptA = a.map(() => false)
    const keptB = b.map(() => false)
    let start = 0
    while (start < a.length && start < b.length && a[start] === b[start]) {
        keptA[start] = true
        keptB[start] = true
        start += 1
    }
    let endA = a.length
    let endB = b.length
    while (endA > start && endB > start && a[endA - 1] === b[endB - 1]) {
        endA -= 1
        endB -= 1
    }
    // Entry (i, j) is the common length of a[start + i..endA] and
    // b[start + j..endB].
    const rows = endA - start
    const width = endB - start + 1
    const table = new Uint16Array((rows + 1) * width)
    for (let i = rows - 1; i >= 0; i -= 1) {
        for (let j = width - 2; j >= 0; j -= 1) {
            table[i * width + j] = a[start + i] === b[start + j]
                ? table[(i + 1) * width + j + 1] + 1
                : Math.max(table[(i + 1) * width + j], table[i * width + j + 1])
        }
    }
    let i = start
    let j = start
    while (i < endA && j < endB) {
        if (a[i] === b[j]) {
            keptA[i] = true
            keptB[j] = true
            i += 1
            j += 1
        } else if (table[(i - start + 1) * width + j - start] >= table[(i - start) * width + j - start + 1]) {
            i += 1
        } else {
            j += 1
        }
    }
    // Past the middle, one side's rest is the end of the suffix, and the
    // other's rest holds it as a subsequence, so is the longer: the whole
    // table there says to match equal heads and, on a mismatch, to skip the
    // longer side's token.
    while (i < a.length && j < b.length) {
        if (a[i] === b[j]) {
            keptA[i] = true
            keptB[j] = true
            i += 1
            j += 1
        } else if (a.length - i > b.length - j) {
            i += 1
        } else {
            j += 1
        }
    }
    return [keptA, keptB]
}

/// The runs of tokens not kept, as offsets into their text, neighbouring
/// differing tokens joined into one range.
function differingRanges(tokens: readonly string[], kept: readonly boolean[]): WordRange[] {
    const ranges: WordRange[] = []
    let offset = 0
    tokens.forEach((token, index) => {
        const end = offset + token.length
        if (!kept[index]) {
            const last = ranges[ranges.length - 1]
            if (last !== undefined && last.end === offset) { ranges[ranges.length - 1] = { start: last.start, end } }
            else { ranges.push({ start: offset, end }) }
        }
        offset = end
    })
    return ranges
}

/// How many characters the ranges cover.
function covered(ranges: readonly WordRange[]): number {
    return ranges.reduce((sum, range) => sum + range.end - range.start, 0)
}
