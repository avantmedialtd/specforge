import type {
    DiffFile, FileFilter, FileReviewState, PullRequestCheck, PullRequestDetail, PullRequestReference,
    ReviewProgress, ReviewThread,
} from "./types"
import { fileKey, type NavigatorReviewBadge } from "./diffFiles"
import { fileCounts, GENERATED_LABEL, progressWords, referenceKey, splitThreads } from "./pullRequestView"

/// Every tab the workspace has, in order. Change shows only while the pull
/// request touches an OpenSpec change, and Tasks only while one of those
/// changes lists a tasks file (`workspaceTabs`); a record may save any of
/// them.
export const WORKSPACE_TABS = ["overview", "change", "discussion", "files", "tasks"] as const
export type WorkspaceTab = (typeof WORKSPACE_TABS)[number]
export type WorkspaceSurface = "main" | "detached"

/// The tabs a pull request shows, in order: Change between Overview and
/// Discussion only while it touches an OpenSpec change (`pr-review-workspace`:
/// *The Change Tab*), and Tasks after Files only while a touched change
/// lists a tasks file it does not delete (*The Tasks Tab*).
export function workspaceTabs(touchesChange: boolean, hasTasks = false): readonly WorkspaceTab[] {
    return WORKSPACE_TABS.filter((tab) =>
        (tab !== "change" || touchesChange) && (tab !== "tasks" || hasTasks))
}

/// The tab shown for the chosen one: itself while it is offered, else
/// Overview, so a saved Change tab of a pull request that no longer touches
/// a change reopens at Overview. The choice itself is kept.
export function shownTab(chosen: WorkspaceTab, tabs: readonly WorkspaceTab[]): WorkspaceTab {
    return tabs.includes(chosen) ? chosen : "overview"
}

/// The tab a key on a tab moves to, among the tabs shown: the arrows step
/// and wrap, Home and End go to either end; `null` for any other key.
export function tabByKey(tabs: readonly WorkspaceTab[], current: WorkspaceTab, key: string): WorkspaceTab | null {
    const count = tabs.length
    const index = Math.max(0, tabs.indexOf(current))
    if (key === "ArrowRight") { return tabs[(index + 1) % count]! }
    if (key === "ArrowLeft") { return tabs[(index + count - 1) % count]! }
    if (key === "Home") { return tabs[0]! }
    if (key === "End") { return tabs[count - 1]! }
    return null
}

/// How much of a tab past either edge of a scrolled strip still shows, so
/// the fade over it reads as more tabs rather than as nothing.
export const TAB_PEEK = 16

/// Where a strip of tabs too wide for its bar rests once a tab is chosen,
/// in order of what matters: the chosen tab whole; the tab after it showing
/// `peek` pixels; the tab before it showing `peek`; and, within those, as far
/// toward the end as it goes, so the tabs past the chosen one, Files last,
/// show rather than the ones before it. `tabs` are the tabs' starts and
/// widths within the strip's content, in order; a tab wider than the view
/// shows its start.
export function restingScroll(
    tabs: readonly { left: number; width: number }[],
    chosen: number,
    clientWidth: number,
    scrollWidth: number,
    peek: number = TAB_PEEK,
): number {
    const end = Math.max(0, scrollWidth - clientWidth)
    const tab = tabs[chosen]
    if (!tab) { return 0 }
    const clamp = (value: number) => Math.max(0, Math.min(end, value))
    // The chosen tab's start and its end bound where the strip may rest.
    const latest = clamp(tab.left)
    const earliest = clamp(Math.min(tab.left, tab.left + tab.width - clientWidth))
    let at = latest
    const before = tabs[chosen - 1]
    if (before) { at = Math.min(at, before.left + before.width - peek) }
    const after = tabs[chosen + 1]
    if (after) { at = Math.max(at, after.left + peek - clientWidth) }
    return Math.max(earliest, Math.min(latest, clamp(at)))
}

/// An explicit move into Files: to a review thread, or to a
/// file itself, which the Change tab's Diff control asks for.
export type ReviewJump =
    | { kind: "thread"; id: string; path: string }
    | { kind: "file"; path: string }
export interface WorkspacePlace {
    path: string
    offset: number
    head: string
    base: string
}
export interface WorkspacePresentation {
    tab: WorkspaceTab
    place: WorkspacePlace | null
}
const STORAGE_KEY = "specforge.prWorkspace.v1"
const LIMIT = 50
const memory = new Map<string, WorkspacePresentation>()
type StorageLike = Pick<Storage, "getItem" | "setItem">

export function workspaceKey(reference: PullRequestReference, surface: WorkspaceSurface): string {
    return `${surface}:${referenceKey(reference)}`
}

function storage(): StorageLike | null {
    try {
        return globalThis.localStorage ?? null
    } catch {
        return null
    }
}

function storedPresentation(value: unknown): WorkspacePresentation | null {
    if (!value || typeof value !== "object") { return null }
    const item = value as { tab?: unknown; place?: Partial<WorkspacePlace> | null }
    const tab = WORKSPACE_TABS.find((known) => known === item.tab)
    if (!tab) { return null }
    const place = item.place
    if (place === null) { return { tab, place: null } }
    return typeof place === "object" && place !== undefined &&
        typeof place.path === "string" && typeof place.head === "string" &&
        typeof place.base === "string" && typeof place.offset === "number" &&
        Number.isFinite(place.offset)
        ? { tab, place: { path: place.path, offset: place.offset, head: place.head, base: place.base } }
        : null
}

function records(store: StorageLike | null): Map<string, WorkspacePresentation> {
    try {
        const raw: unknown = JSON.parse(store?.getItem(STORAGE_KEY) ?? "null")
        if (!Array.isArray(raw)) { return new Map(memory) }
        const kept: [string, WorkspacePresentation][] = []
        for (const entry of raw as unknown[]) {
            if (!Array.isArray(entry) || entry.length !== 2 || typeof entry[0] !== "string") { continue }
            const presentation = storedPresentation(entry[1])
            if (presentation) { kept.push([entry[0], presentation]) }
        }
        return new Map(kept.slice(-LIMIT))
    } catch {
        return new Map(memory)
    }
}

export function readWorkspace(key: string, store: StorageLike | null = storage()): WorkspacePresentation {
    return records(store).get(key) ?? { tab: "overview", place: null }
}

export function writeWorkspace(
    key: string,
    value: WorkspacePresentation,
    store: StorageLike | null = storage(),
): void {
    const next = records(store)
    next.delete(key)
    next.set(key, value)
    while (next.size > LIMIT) { next.delete(next.keys().next().value!) }
    memory.clear()
    for (const [id, item] of next) { memory.set(id, item) }
    try {
        store?.setItem(STORAGE_KEY, JSON.stringify([...next]))
    } catch {
        // The current window retains its presentation when storage is blocked.
    }
}

export function restoredOffset(place: WorkspacePlace, head: string, base: string): number {
    return place.head === head && place.base === base ? place.offset : 0
}

export function workspaceScrollPort(element: HTMLElement | null): HTMLElement | null {
    // A detached PR's detail pane is itself the scroll port; the main view
    // instead scrolls inside its enclosing split-pane-right.
    for (let parent = element; parent; parent = parent.parentElement) {
        const { overflowY } = getComputedStyle(parent)
        if (overflowY === "auto" || overflowY === "scroll") { return parent }
    }
    return null
}

/// The navigator's filters in the order they are offered, the Files tab's and
/// the Settings default's alike. The values are the stored default's wire
/// names (`FileFilter` in `src/types.ts`).
export const FILE_FILTERS: readonly { readonly value: FileFilter; readonly label: string }[] = [
    { value: "all", label: "All" },
    { value: "unreviewed", label: "Unreviewed" },
    { value: "changed", label: "Changed since review" },
    { value: "discussion", label: "Has discussion" },
    { value: "skipped", label: "Skipped" },
]
export type { FileFilter }
/// A filter read off the wire: anything this build does not offer is All,
/// as the service reads an unknown stored value.
export function normalizeFileFilter(value: unknown): FileFilter {
    return FILE_FILTERS.find((filter) => filter.value === value)?.value ?? "all"
}
export const REVIEW_LABELS: Record<FileReviewState, string> = {
    viewed: "Viewed", changedSinceViewed: "Changed since review",
    partlyViewed: "Partly viewed", skipped: "Skipped", unviewed: "Unreviewed",
}

/// The Files tab (`pr-review-workspace`: *PR Working Views and Resumption*):
/// its total of changed files, the unlisted included, shown only while it
/// shows no figures; the figures, the files viewed of the files to view, or
/// the completion mark, while the displayed detail's progress is known and
/// there is a file to view; and the accessible name and tooltip, which keep
/// the total, the unlisted and the exact counts whatever shows.
export function fileTabStatus(
    detail: Pick<PullRequestDetail, "files" | "unlistedFiles" | "headCommit" | "baseCommit"> | null,
    progress: ReviewProgress | null,
) {
    if (!detail) {
        return null
    }
    const counts = fileCounts(detail, progress)
    const count = counts.total
    const context = [`${count} changed ${count === 1 ? "file" : "files"}`]
    if (counts.unlisted > 0) {
        context.push(`${counts.unlisted} ${counts.unlisted === 1 ? "file" : "files"} not listed`)
    }
    const review = counts.review
    if (!review) {
        return { count, label: [...context, "Review progress unavailable"].join("; "), review: null }
    }
    const words = progressWords(counts)
    return {
        count,
        label: [...context, words?.viewed, words?.skipped, words?.changed, words?.since].filter(Boolean).join("; "),
        review: review.toView > 0 ? {
            completed: review.viewed,
            total: review.toView,
            complete: review.left === 0 && counts.unlisted === 0,
        } : null,
    }
}

export function progressFilter(filter: FileFilter): boolean {
    return filter !== "all" && filter !== "discussion"
}
/// The navigator's files under a search and a filter: the matches, those of
/// them still to review, and each file's badge. `marks` are the file marks
/// in flight, by path: a file whose state the progress gives shows the state
/// its mark asks for until the progress after it lands, as its header does.
export function reviewFileList(
    files: readonly DiffFile[],
    progress: ReviewProgress | null,
    threads: readonly ReviewThread[],
    query: string,
    filter: FileFilter,
    marks: ReadonlyMap<string, boolean> = new Map(),
) {
    const states = new Map(progress?.files.map((file) => {
        const mark = marks.get(file.path)
        let state = file.state
        if (mark !== undefined) { state = mark ? "viewed" : "unviewed" }
        return [file.path, state]
    }))
    const groups = new Map(progress?.files.map((file) => [file.path, file.group]))
    // Generated files carry a quiet marker in their row and say so in its
    // name and tooltip, as their header does, whatever their state
    // (`pull-request-viewer`: *Generated Files Are Collapsed*).
    const generated = new Set(progress?.files.filter((file) => file.generated).map((file) => file.path))
    const byFile = splitThreads(threads, files).byFile
    const candidates = new Set<string>()
    const remaining = new Set<string>()
    const badges = new Map<string, NavigatorReviewBadge>()
    for (const file of files) {
        const key = fileKey(file)
        const state = states.get(key)
        const count = byFile.get(key)?.length ?? 0
        const isGenerated = generated.has(key)
        const label = [
            state ? REVIEW_LABELS[state] : "Review progress unknown",
            isGenerated ? GENERATED_LABEL : null,
            count ? `${count} discussion${count === 1 ? "" : "s"}` : null,
        ].filter((part) => part !== null).join(" · ")
        badges.set(key, {
            reviewState: state ?? null,
            discussionCount: count,
            label,
            ...(isGenerated ? { generated: true } : {}),
            // Named only on a file that has one, for the navigator's sections.
            ...(groups.get(key) ? { group: groups.get(key) } : {}),
        })
        const unreviewed = state !== undefined && state !== "viewed" && state !== "skipped"
        const matches = filter === "all" ||
            (filter === "discussion" && count > 0) ||
            (filter === "unreviewed" && unreviewed) ||
            (filter === "changed" && state === "changedSinceViewed") ||
            (filter === "skipped" && state === "skipped")
        if (matches && key.toLowerCase().includes(query.trim().toLowerCase())) {
            candidates.add(key)
            if (unreviewed) { remaining.add(key) }
        }
    }
    return { candidates, remaining, badges }
}

export function orderedReviewThreads(threads: readonly ReviewThread[], files: readonly DiffFile[]): readonly ReviewThread[] {
    const split = splitThreads(threads, files)
    return files.flatMap((file) => split.byFile.get(fileKey(file)) ?? []).concat(split.unlisted)
}

/// The file a view with no chosen file and no saved place shows: the first
/// in `order`, the navigator's, that is not skipped, or the first of all
/// when every file is skipped. Empty when there is no file.
export function openingFile(order: readonly string[], skipped: (key: string) => boolean): string {
    return order.find((key) => !skipped(key)) ?? order[0] ?? ""
}

/// The notices of Files the reader dismissed in this window's session (the
/// changed-since-viewed notice and the viewed-marks import), each by pull
/// request and commits, and the files an import has taken, each by its
/// notice's key and its path: reopening the same pull request at the same
/// commits keeps them away, and a push brings them back. Never stored.
const dismissedNotices = new Set<string>()

export function changedNoticeKey(reference: PullRequestReference, head: string, base: string): string {
    return `${referenceKey(reference)}@${head}..${base}`
}

/// The import notice's key (`pull-request-viewer`: *GitHub Viewed Marks Can
/// Be Imported*): its own, so dismissing one notice leaves the other.
export function importNoticeKey(reference: PullRequestReference, head: string, base: string): string {
    return `${changedNoticeKey(reference, head, base)}#import`
}

/// The key under which an import records that it took `path`: once taken,
/// the notice no longer offers the file at these commits, so a reader who
/// unmarks it here is not asked again, while a file the provider reports
/// viewed later still is. A take whose write fails is withdrawn
/// (`restoreNotice`), and the file is offered again.
export function importTakenKey(importKey: string, path: string): string {
    return `${importKey}\n${path}`
}

export function noticeDismissed(key: string): boolean {
    return dismissedNotices.has(key)
}

export function dismissNotice(key: string): void {
    dismissedNotices.add(key)
}

export function restoreNotice(key: string): void {
    dismissedNotices.delete(key)
}

/// The file Show them selects: the first in `order`, the navigator's, that
/// changed since it was viewed; `null` when none did.
export function firstChangedSinceViewed(
    order: readonly string[],
    state: (key: string) => FileReviewState | null | undefined,
): string | null {
    return order.find((key) => state(key) === "changedSinceViewed") ?? null
}

export function nextCandidate(
    order: readonly string[],
    candidates: ReadonlySet<string>,
    current: string | null,
    direction: 1 | -1 = 1,
): string | null {
    const index = current === null ? -1 : order.indexOf(current)
    let start = index
    if (index < 0) { start = direction === 1 ? -1 : 0 }
    for (let step = 1; step <= order.length; step++) {
        const candidate = order[(start + direction * step + order.length) % order.length]
        if (candidate !== current && candidates.has(candidate)) { return candidate }
    }
    return null
}

export function groupedChecks(checks: readonly PullRequestCheck[]) {
    const rank = (check: PullRequestCheck) => {
        if (check.state === "failing") { return 0 }
        if (check.state === "pending") { return 1 }
        return check.state === "passing" ? 3 : 2
    }
    return {
        other: checks.filter((check) => check.state !== "passing").sort((a, b) => rank(a) - rank(b)),
        passing: checks.filter((check) => check.state === "passing"),
    }
}

export function checkSummary(checks: readonly PullRequestCheck[]): string {
    if (checks.length === 0) { return "No checks reported" }
    const failed = checks.filter((check) => check.state === "failing").length
    const pending = checks.filter((check) => check.state === "pending").length
    const passed = checks.filter((check) => check.state === "passing").length
    const other = checks.length - failed - pending - passed
    return [
        failed ? `${failed} failed` : null, pending ? `${pending} pending` : null,
        passed ? `${passed} passed` : null, other ? `${other} other` : null,
    ].filter(Boolean).join(" · ")
}

/// Whether a change of the selected file moves focus to the new file's
/// heading (`pr-review-workspace`: *Single-File Review Presentation*, *Focus
/// follows the selection*): only when focus would otherwise be lost, being
/// on no element or inside `leaving`, the section the change hides. Focus
/// anywhere else, in the tree, the toolbar or a dialog, stays put.
export function focusFollowsSelection(
    active: Element | null,
    body: Element | null,
    leaving: Pick<Element, "contains"> | null,
): boolean {
    if (active === null || active === body) { return true }
    return leaving?.contains(active) === true
}

/// The Files view's single-key shortcuts (`pr-review-workspace`: *Single-Key
/// Review*): `j` and `k` step to the next and previous unreviewed file, `v`
/// marks the current file viewed (moving on) or unmarks it, `n` and `p` go to
/// the next and previous unresolved thread, and `?` opens the key sheet. None
/// applies with a modifier held, save the Shift that types `?`, or while the
/// reader types in a field.
export type ReviewShortcut =
    | "nextFile" | "previousFile" | "toggleViewed" | "nextThread" | "previousThread" | "keys"
export function reviewShortcut(
    event: { key: string; altKey: boolean; ctrlKey: boolean; metaKey: boolean; shiftKey: boolean },
    typing: boolean,
): ReviewShortcut | null {
    if (typing || event.altKey || event.ctrlKey || event.metaKey) { return null }
    if (event.key === "?") { return "keys" }
    if (event.shiftKey) { return null }
    if (event.key === "j") { return "nextFile" }
    if (event.key === "k") { return "previousFile" }
    if (event.key === "v") { return "toggleViewed" }
    if (event.key === "n") { return "nextThread" }
    if (event.key === "p") { return "previousThread" }
    return null
}

/// What the key sheet lists, in the order it lists them: the view's single
/// keys, then the keys of a diff's line actions (`diff-view`: *Line Actions
/// Are One Tab Stop per File*).
export interface ReviewKey {
    keys: readonly string[]
    /// How each key is named to assistive technology, in the same order.
    names: readonly string[]
    does: string
}
export const REVIEW_KEYS: { readonly files: readonly ReviewKey[]; readonly lines: readonly ReviewKey[] } = {
    files: [
        { keys: ["j"], names: ["J"], does: "Next unreviewed file" },
        { keys: ["k"], names: ["K"], does: "Previous unreviewed file" },
        { keys: ["v"], names: ["V"], does: "Mark the file viewed and move on, or unmark it" },
        { keys: ["n"], names: ["N"], does: "Next unresolved thread" },
        { keys: ["p"], names: ["P"], does: "Previous unresolved thread" },
        { keys: ["?"], names: ["Question mark"], does: "Show these keys" },
    ],
    lines: [
        { keys: ["Tab"], names: ["Tab"], does: "Into a file's lines, one stop per file, and on past them" },
        { keys: ["↑", "↓"], names: ["Up arrow", "Down arrow"], does: "Previous or next line" },
        { keys: ["Home", "End"], names: ["Home", "End"], does: "First or last line of the file" },
        { keys: ["←", "→"], names: ["Left arrow", "Right arrow"], does: "The other side of the row, side by side" },
        { keys: ["Enter"], names: ["Enter"], does: "Comment on the line" },
    ],
}
