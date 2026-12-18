// Choosing a new comment's range on the diff itself (`pull-request-actions`:
// *A Range Is Chosen on Its Lines*; design D2): a drag from one line's comment
// control over other lines of the same side, or a shift-click on another
// line's control while a comment is open. The pointer handling lives in
// `PullRequestView.tsx`; what each gesture chooses is decided here, pure, so
// it is tested without a DOM.

import { clampRange, rangeLines } from "./reviewAnchors"
import type { DiffFile, DiffSide } from "./types"

/// One side-qualified line, as the diff names it on a line's number cell
/// (`data-line-number`) and its action box (`data-line-action`).
export interface LinePlace {
    side: DiffSide
    line: number
}

/// The lines of one side a diff highlights (`diff-view`: *Host Range
/// Highlight*), from `startLine` to `line`, both included.
export interface LineRange {
    side: DiffSide
    startLine: number
    line: number
}

/// A new comment's anchor, as the comment editor's composing state holds it.
export interface RangeAnchor {
    path: string
    side: DiffSide
    line: number
    startLine?: number | null
}

/// The line a `data-line-number` or `data-line-action` value names
/// (`old:12`, `new:40`), or null for anything else.
export function parseLinePlace(value: string | null | undefined): LinePlace | null {
    const match = /^(old|new):([1-9]\d*)$/.exec(value ?? "")
    if (!match) { return null }
    return { side: match[1] as DiffSide, line: Number(match[2]) }
}

/// What a drag pressed on `pressed` and now over `over` selects: the clamped
/// range from the pressed line, or null while it covers the pressed line
/// alone, which is a plain click. A line of the other side changes nothing,
/// so it answers `held`, the range chosen so far.
export function dragRange(
    file: DiffFile,
    pressed: LinePlace,
    over: LinePlace | null,
    held: LineRange | null,
): LineRange | null {
    if (over === null || over.side !== pressed.side) { return held }
    const range = clampRange(file, pressed.side, pressed.line, over.line)
    if (range === null || range.startLine === null) { return null }
    return { side: pressed.side, startLine: range.startLine, line: range.line }
}

/// What a shift-click on `clicked` of file `path` does while `composing` is
/// open:
///
/// - `null` when no comment is open in that file, so the click opens one as a
///   plain click would;
/// - `"ignore"` for a line of the other side of the open comment's file;
/// - otherwise the open comment's new anchor: from its earlier end to the
///   clicked line, clamped, on the later of the two.
export function shiftClickAnchor(
    file: DiffFile,
    path: string,
    clicked: LinePlace,
    composing: RangeAnchor | null,
): RangeAnchor | "ignore" | null {
    if (composing === null || composing.path !== path) { return null }
    if (composing.side !== clicked.side) { return "ignore" }
    const earlier = composing.startLine ?? composing.line
    const range = clampRange(file, clicked.side, earlier, clicked.line)
    if (range === null) { return "ignore" }
    return { path, side: clicked.side, line: range.line, startLine: range.startLine }
}

/// The range a file's diff highlights: the pending drag's while one is under
/// way, else the open comment's lines, a single line included; null when the
/// file has neither. An open comment's start that its line can no longer reach
/// (a refresh moved the hunks under it) falls back to the line alone, as its
/// editor's "From line" does, so the two never disagree.
export function highlightedRange(
    file: DiffFile,
    path: string,
    selecting: (LineRange & { path: string }) | null,
    composing: RangeAnchor | null,
): LineRange | null {
    if (selecting !== null && selecting.path === path) {
        return { side: selecting.side, startLine: selecting.startLine, line: selecting.line }
    }
    if (composing === null || composing.path !== path) { return null }
    const wanted = composing.startLine ?? composing.line
    const reachable = rangeLines(file, composing.side, composing.line).some((choice) => choice.line === wanted)
    return { side: composing.side, startLine: reachable ? wanted : composing.line, line: composing.line }
}
