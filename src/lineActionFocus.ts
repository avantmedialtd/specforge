// A file's line actions as one Tab stop (`diff-view`: *Line Actions Are One
// Tab Stop per File*): which action holds the file's one Tab stop, where an
// arrow, Home or End moves the focus from an action, and how far the scroll
// port moves to show the line it lands on. `DiffView` reads the places off
// the page and applies the answers; the decisions are here, tested with bun,
// since a `src/`-only diff skips the mutation gate.

/// The side of the diff a line action belongs to.
export type LineActionSide = "old" | "new"

/// One rendered line action, in reading order: `key` names its line
/// (`side:line`), `row` numbers the row it sits on, so the two halves of a
/// side-by-side row share one, and `disabled` marks a control that cannot
/// take focus now.
export interface LineActionPlace {
    key: string
    row: number
    side: LineActionSide
    disabled?: boolean
}

/// The action last focused: its line, and where it stood in reading order
/// then, so a stop whose line goes falls to its nearest neighbour.
export interface RememberedLineAction {
    key: string
    index: number
}

/// The keys a line action answers. Up, Down, Home and End are always the
/// view's while a line action is focused; Left and Right only when they move
/// the focus, so elsewhere they keep scrolling the code sideways.
export type LineActionKey = "ArrowUp" | "ArrowDown" | "Home" | "End" | "ArrowLeft" | "ArrowRight"
const KEYS: ReadonlySet<string> = new Set<LineActionKey>([
    "ArrowUp", "ArrowDown", "Home", "End", "ArrowLeft", "ArrowRight",
])

export function lineActionKey(event: {
    key: string; altKey: boolean; ctrlKey: boolean; metaKey: boolean; shiftKey: boolean
}): LineActionKey | null {
    if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) { return null }
    return KEYS.has(event.key) ? event.key as LineActionKey : null
}

/// The index of the action that holds the file's one Tab stop: the one
/// last focused, while it is rendered and enabled; else the enabled action
/// nearest to where it stood in reading order (the later one on a tie, the
/// line that took its place), or the first enabled when none was focused.
/// With every action disabled the stop stays on the remembered one, or the
/// one at its place, or the first, so the file never loses its stop. -1 when
/// the file has none.
export function lineActionStop(
    places: readonly LineActionPlace[],
    remembered: RememberedLineAction | null,
): number {
    if (places.length === 0) { return -1 }
    const exact = remembered === null ? -1 : places.findIndex((place) => place.key === remembered.key)
    if (exact >= 0 && !places[exact].disabled) { return exact }
    let anchor = 0
    if (exact >= 0) { anchor = exact } else if (remembered !== null) {
        anchor = Math.min(Math.max(remembered.index, 0), places.length - 1)
    }
    for (let distance = 0; distance < places.length; distance++) {
        for (const index of [anchor + distance, anchor - distance]) {
            if (index >= 0 && index < places.length && !places[index].disabled) { return index }
        }
    }
    return anchor
}

/// Where `key` moves the focus from the action at `current`, over enabled
/// actions only: the previous or next in reading order, stopping at either
/// end, and side by side staying on the focused half, since Left and Right
/// are what cross; the file's first or last; or, side by side, the other
/// half's action on the same row, Right from the old half and Left from the
/// new. `null` when it moves nowhere.
export function lineActionMove(
    places: readonly LineActionPlace[],
    current: number,
    key: LineActionKey,
    sideBySide: boolean,
): number | null {
    const here = places[current]
    if (!here) { return null }
    const usable = (index: number) => !places[index].disabled
    let target = -1
    if (key === "ArrowUp" || key === "ArrowDown") {
        const step = key === "ArrowDown" ? 1 : -1
        for (let index = current + step; index >= 0 && index < places.length; index += step) {
            if (usable(index) && (!sideBySide || places[index].side === here.side)) {
                target = index
                break
            }
        }
    } else if (key === "Home") {
        target = places.findIndex((_, index) => usable(index))
    } else if (key === "End") {
        for (let index = places.length - 1; index >= 0 && target < 0; index--) {
            if (usable(index)) { target = index }
        }
    } else {
        const toward: LineActionSide = key === "ArrowRight" ? "new" : "old"
        if (here.side === toward) { return null }
        target = places.findIndex((place, index) =>
            usable(index) && place.row === here.row && place.side === toward)
    }
    return target >= 0 && target !== current ? target : null
}

/// How far to scroll so a line spanning `top`..`bottom` shows within
/// `visibleTop`..`visibleBottom` (all in one coordinate space; the top is
/// below whatever pins over the port): negative scrolls up, positive down,
/// zero when it already shows. A line taller than the room shows its top.
export function revealDelta(top: number, bottom: number, visibleTop: number, visibleBottom: number): number {
    if (top < visibleTop) { return top - visibleTop }
    if (bottom > visibleBottom) { return Math.min(bottom - visibleBottom, top - visibleTop) }
    return 0
}
