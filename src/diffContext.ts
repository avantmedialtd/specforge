/// Hidden context around a file's hunks, and what expanding it shows
/// (`diff-view`: *Hidden Context Can Be Expanded*; design D4).
///
/// A file's hunks leave gaps of unchanged lines: above the first hunk, between
/// two hunks, and below the last one. Gap `k` lies above hunk `k`; gap
/// `hunks.length` lies below the last hunk. A gap is counted in new-side lines,
/// and its size is known from the hunk headers alone, except the gap below the
/// last hunk, whose end is the file's end: known only once the file's text is
/// read, or when the last hunk itself shows the end.
///
/// The view keeps, per gap, how many lines it revealed from each edge: `top`
/// from the gap's upper edge, just below the hunk above it, and `bottom` from
/// its lower edge, just above the hunk below it. Revealed lines join the hunk
/// they touch, so a hunk keeps its index (the host's slots and marks are keyed
/// by it) and its own lines keep their places after the lines revealed above
/// it. Every revealed line is a context line, unchanged, so its old number is
/// its new number less the difference the hunk next to it carries.
///
/// Like `diffLayout.ts`, these are the decisions' only automated coverage
/// besides the view's mounted tests: total functions of their arguments, with
/// one memo per file's hunks array.

import type { Hunk, Line } from "./types"

/// The lines one step reveals, unless fewer than this are hidden.
export const EXPAND_STEP = 20

/// Which way a control reveals: `up` reveals lines just above a hunk, `down`
/// lines just below one, and `all` every line a gap still hides.
export type ExpandEdge = "up" | "down" | "all"

/// What one gap has revealed from each of its edges.
export interface GapReveal {
    readonly top: number
    readonly bottom: number
}

/// A file's revealed lines, by gap index. A gap with none has no entry.
export type Expansion = ReadonlyMap<number, GapReveal>

export const NO_EXPANSION: Expansion = new Map()

const NOTHING_REVEALED: GapReveal = { top: 0, bottom: 0 }

/// The new-side lines before a hunk. Git numbers an empty side by the line
/// before it (`@@ -5,0 +6,2 @@` adds two lines after old line 5), and a side
/// with lines by its first line.
function newBefore(hunk: Hunk): number {
    return hunk.newLines > 0 ? hunk.newStart - 1 : hunk.newStart
}

function oldBefore(hunk: Hunk): number {
    return hunk.oldLines > 0 ? hunk.oldStart - 1 : hunk.oldStart
}

/// The last new-side line a hunk covers, or the line before it when it
/// covers none.
function newEnd(hunk: Hunk): number {
    return newBefore(hunk) + hunk.newLines
}

function oldEnd(hunk: Hunk): number {
    return oldBefore(hunk) + hunk.oldLines
}

/// Whether the last hunk shows the file's end, so nothing lies below it: a
/// line marked as having no newline is its version's last, and an unchanged
/// line below it would be in both versions, so a removed line so marked ends
/// the file as surely as an added or context one; and a file that is added
/// or deleted has no unchanged line anywhere.
export function endReached(hunks: readonly Hunk[]): boolean {
    const last = hunks.at(-1)
    if (last === undefined) { return true }
    if (last.oldStart === 0 && last.oldLines === 0) { return true }
    if (last.newStart === 0 && last.newLines === 0) { return true }
    return last.lines.some((line) => line.noNewline === true)
}

/// The new-side line number a gap starts at.
function gapStart(hunks: readonly Hunk[], gap: number): number {
    return gap === 0 ? 1 : newEnd(hunks[gap - 1]) + 1
}

/// How many lines gap `gap` holds: null for the gap below the last hunk while
/// the file's length (`total`, its text's line count) is unknown and the last
/// hunk does not show the end.
export function gapSize(hunks: readonly Hunk[], gap: number, total: number | null): number | null {
    if (gap < hunks.length) {
        return Math.max(0, newBefore(hunks[gap]) - gapStart(hunks, gap) + 1)
    }
    if (endReached(hunks)) { return 0 }
    if (total === null) { return null }
    return Math.max(0, total - gapStart(hunks, gap) + 1)
}

function revealOf(expansion: Expansion, gap: number): GapReveal {
    return expansion.get(gap) ?? NOTHING_REVEALED
}

/// How many lines gap `gap` still hides; null while its size is unknown.
export function hiddenLines(
    hunks: readonly Hunk[],
    gap: number,
    total: number | null,
    expansion: Expansion,
): number | null {
    const size = gapSize(hunks, gap, total)
    if (size === null) { return null }
    const { top, bottom } = revealOf(expansion, gap)
    return Math.max(0, size - top - bottom)
}

/// The controls gap `gap` offers, in reading order. None once it hides
/// nothing; one that shows the rest once it hides `EXPAND_STEP` lines or
/// fewer; otherwise a step from each edge a hunk touches: up only above the
/// first hunk, down only below the last, and both between two hunks. A step
/// reveals into the hunk it touches, so a folded hunk takes none: `folded`
/// says which hunks are folded now.
export function expandControls(
    hunks: readonly Hunk[],
    gap: number,
    total: number | null,
    expansion: Expansion,
    folded: (hunk: number) => boolean = () => false,
): readonly ExpandEdge[] {
    if (hunks.length === 0) { return [] }
    const hidden = hiddenLines(hunks, gap, total, expansion)
    if (hidden === 0) { return [] }
    const below = gap === hunks.length
    // `up` and `all` reveal into the hunk below the gap; `down`, and `all`
    // below the last hunk, into the hunk above it.
    const upOpen = !below && !folded(gap)
    const downOpen = gap > 0 && !folded(gap - 1)
    if (hidden !== null && hidden <= EXPAND_STEP) {
        return (below ? downOpen : upOpen) ? ["all"] : []
    }
    const edges: ExpandEdge[] = []
    if (downOpen) { edges.push("down") }
    if (upOpen) { edges.push("up") }
    return edges
}

/// The expansion after one step at gap `gap`: `down` reveals up to
/// `EXPAND_STEP` more lines from the gap's upper edge, `up` from its lower
/// edge, and `all` every line it still hides, into the hunk below it, or into
/// the last hunk for the gap below it. A gap of unknown size, or one that
/// hides nothing, is left as it was.
export function expandGap(
    hunks: readonly Hunk[],
    gap: number,
    total: number | null,
    expansion: Expansion,
    edge: ExpandEdge,
): Expansion {
    const hidden = hiddenLines(hunks, gap, total, expansion)
    if (hidden === null || hidden === 0) { return expansion }
    const step = edge === "all" ? hidden : Math.min(EXPAND_STEP, hidden)
    const current = revealOf(expansion, gap)
    const fromTop = edge === "down" || (edge === "all" && gap === hunks.length)
    const next = fromTop
        ? { top: current.top + step, bottom: current.bottom }
        : { top: current.top, bottom: current.bottom + step }
    return new Map(expansion).set(gap, next)
}

/// Whether gap `gap`, between two hunks, is fully shown, so the two hunks
/// read as one. A gap that held no lines never joins: the hunks were apart
/// as the diff gave them.
export function joined(hunks: readonly Hunk[], gap: number, expansion: Expansion): boolean {
    if (gap <= 0 || gap >= hunks.length) { return false }
    const size = gapSize(hunks, gap, null) ?? 0
    return size > 0 && hiddenLines(hunks, gap, null, expansion) === 0
}

/// Whether a file's text is the new version its hunks show: long enough to
/// hold every hunk, and every line the hunks show on the new side is the
/// text's line at that number. A text that is not would put the wrong lines
/// beside the hunks, so the view refuses it.
export function textMatches(hunks: readonly Hunk[], text: readonly string[]): boolean {
    for (const hunk of hunks) {
        if (newEnd(hunk) > text.length) { return false }
        for (const line of hunk.lines) {
            if (line.kind === "removed") { continue }
            if (line.newNo === null || text[line.newNo - 1] !== line.text) { return false }
        }
    }
    return true
}

/// One hunk as the view shows it: the hunk with the lines revealed above it
/// first (`before` of them), then its own lines (`own`), then the lines
/// revealed below it. `joined` when the gap above it is fully shown.
export interface ShownHunk {
    readonly hunk: Hunk
    readonly before: number
    readonly own: number
    readonly joined: boolean
}

/// Whether line `index` of a shown hunk is one the view revealed.
export function isRevealed(shown: ShownHunk, index: number): boolean {
    return index < shown.before || index >= shown.before + shown.own
}

const shownByHunks = new WeakMap<
    readonly Hunk[],
    { expansion: Expansion; text: readonly string[]; shown: readonly ShownHunk[] }
>()

/// Every hunk as the view shows it under `expansion`, reading revealed lines
/// from `text`, the new version. A hunk with nothing revealed beside it is
/// the model's own object, so its highlighting is reused. Memoised per hunks
/// array, which is one file's own, so files that share an expansion object
/// (every file that reveals nothing shares `NO_EXPANSION`) never evict each
/// other's answer.
export function shownHunks(
    hunks: readonly Hunk[],
    text: readonly string[],
    expansion: Expansion,
): readonly ShownHunk[] {
    const cached = shownByHunks.get(hunks)
    if (cached && cached.expansion === expansion && cached.text === text) { return cached.shown }
    const shown = hunks.map((hunk, index): ShownHunk => {
        const above = revealOf(expansion, index).bottom
        const below = revealOf(expansion, index + 1).top
        const isJoined = joined(hunks, index, expansion)
        if (above === 0 && below === 0) {
            return { hunk, before: 0, own: hunk.lines.length, joined: isJoined }
        }
        const lead = revealed(text, newBefore(hunk) - above + 1, above, newBefore(hunk) - oldBefore(hunk))
        const tail = revealed(text, newEnd(hunk) + 1, below, newEnd(hunk) - oldEnd(hunk))
        const lines = [...lead, ...hunk.lines, ...tail]
        return {
            hunk: {
                oldStart: oldBefore(hunk) - lead.length + 1,
                oldLines: hunk.oldLines + lead.length + tail.length,
                newStart: newBefore(hunk) - lead.length + 1,
                newLines: hunk.newLines + lead.length + tail.length,
                section: hunk.section,
                lines,
            },
            before: lead.length,
            own: hunk.lines.length,
            joined: isJoined,
        }
    })
    shownByHunks.set(hunks, { expansion, text, shown })
    return shown
}

/// `count` context lines from new line `from`, each old number `offset`
/// below its new one: old = new − (newStart − oldStart) of the hunk beside
/// them. Lines past the text's end are not invented.
function revealed(text: readonly string[], from: number, count: number, offset: number): Line[] {
    const lines: Line[] = []
    for (let number = from; number < from + count && number <= text.length; number += 1) {
        lines.push({ kind: "context", oldNo: number - offset, newNo: number, text: text[number - 1] })
    }
    return lines
}

/// A control's visible words: the lines it reveals, or "more lines" below
/// the last hunk while the file's length is unknown.
export function expandText(edge: ExpandEdge, hidden: number | null): string {
    if (edge === "all") {
        return hidden === 1 ? "Show 1 hidden line" : `Show ${hidden ?? 0} hidden lines`
    }
    const count = hidden === null ? null : Math.min(EXPAND_STEP, hidden)
    const where = edge === "up" ? "above" : "below"
    return count === null ? `Show more lines ${where}` : `Show ${count} lines ${where}`
}

/// A control's accessible name: its words, the file, and which gap it
/// reveals, since every hunk of a long file offers the same words.
export function expandLabel(
    edge: ExpandEdge,
    hidden: number | null,
    gap: number,
    hunkCount: number,
    path: string,
): string {
    let where = `between hunks ${gap} and ${gap + 1}`
    if (gap === 0) { where = "before hunk 1" }
    else if (gap >= hunkCount) { where = `after hunk ${hunkCount}` }
    return `${expandText(edge, hidden)}: ${path}, ${where}`
}

/// A revealed line's number, as assistive technology hears it.
export function revealedLineLabel(side: "old" | "new", number: number): string {
    return `${side} line ${number}, expanded context`
}

/// What a host says when the source refuses a file's new version for
/// expansion: the file was deleted, or the version is past 8 MiB or is not
/// text (`commit-graph`: *Commit File Text Reads*; `pull-request-viewer`:
/// *Pull-Request File Text Reads*).
export const TEXT_REFUSED_TEXT = "Can't expand: the new version is deleted, larger than 8 MiB, or not text."

/// A host's answer that the source refuses a file's new version for
/// expansion: final for the file, so the view drops its controls and keeps
/// these words, where a failed read is tried again by the next step.
export class TextRefusal {
    constructor(readonly message: string) {}
    toString(): string {
        return this.message
    }
}

/// What the view says when a file's text is not the version its hunks show.
export const TEXT_MISMATCH = "This file's text does not match its diff."
