import type { MouseEvent as ReactMouseEvent } from "react"
import {
    createContext,
    forwardRef,
    memo,
    useCallback,
    useContext,
    useEffect,
    useId,
    useImperativeHandle,
    useLayoutEffect,
    useMemo,
    useRef,
    useState,
    useSyncExternalStore,
    type ReactNode,
} from "react"
import type {
    ChangeData,
    LogicalChange,
    PaletteColor,
    PullRequestLinks,
    RepoView,
    ChangeInstance,
    DivergenceLabel,
    SpecCommitState,
    TreeSelection,
    WorkspaceFolder,
    WorkspaceView,
} from "../types"
import { identChipClass } from "../changeIdentity"
import { defaultInstanceFor } from "../changeNavigation"
import { stripInlineMarkdown } from "../markdown"
import { isNewWindowModifier } from "../platform"
import { handlePullRequestClick, pullRequestAddressFor } from "../pullRequestOpen"
import {
    checksLabel,
    checksWash,
    conversationsLabel,
    reviewCellTitle,
    type PullRequestSnapshot,
} from "../pullRequestSnapshot"
import {
    authorLabel,
    branchGroupName,
    branchGroups,
    mergedRowTitle,
    pullRequestCountLabel,
    pullRequestRowId,
    pullRequestRowTitle,
    showsTargetBranch,
    pullRequestTreeModel,
    UNKNOWN_REPOSITORY,
    type BranchGroup,
    type OtherRepository,
    type TreeNotice,
    type TreePullRequest,
} from "../pullRequestTree"
import { PROVIDER_NAMES } from "../pullRequestView"
import type { PullRequestAddress } from "../routing/address"
import { encodeAddress } from "../routing/codec"
import { shareStructure } from "../structuralShare"
import { changeMatches, filterGroups, filterTree, normalizeQuery } from "../treeFilter"
import { changeRowId, flatWorkspaceId, logicalChangeId, repoId } from "../treeNodeIds"
import { EmptyState } from "./EmptyState"
import {
    ChecksMark,
    marksBuild,
    PullRequestMarkers,
    PullRequestSignalCells,
} from "./PullRequestSignals"
import { PullRequestUpdateBadge } from "./PullRequestUpdateBadge"
import { useRelativeTime } from "../hooks/useRelativeTime"
import {
    BitbucketMark,
    ChangeDocument,
    GitHubMark,
    PullRequest as PullRequestGlyph,
    Star,
} from "./icons"
import { partitionFavorites, type RowFavorite } from "./favorites"
import { DivergenceChip, TaskProgress } from "./changeMarks"
import {
    getFavoriteChangeIds,
    isWeb,
    openPullRequestWindow,
    setPullRequestRepositoryVisibility,
    updateFavoriteChangeIds,
    updateFavoriteChangeIdsOnPageHide,
} from "../api"

/// How a row was activated. `reader` means the user asked for the row's
/// document in its own window rather than in the detail pane — a Cmd/Ctrl-click
/// — so the selection is NOT published and the tree, the pane and the history
/// are all left exactly as they were (`reader-window`: *Launching a Reader
/// Window*).
export interface SelectOptions {
    reader?: boolean
}

interface WorkspaceTreeProps {
    views: WorkspaceView[]
    selectedNodeId: string | null
    onSelect: (nodeId: string, selection: TreeSelection, options?: SelectOptions) => void
    /// Each provider's pull-request snapshot, as `App` reads it
    /// (`usePullRequestSnapshot`); `null` until read. The tree lists their
    /// rows under the repositories they belong to, and says beneath itself
    /// what a provider could not list.
    bitbucket: PullRequestSnapshot | null
    github: PullRequestSnapshot | null
    seen: ReadonlyMap<string, string>
    /// The pull-request links snapshot, which says which repository and which
    /// worktree a pull request belongs to. `null` until the views and the
    /// links have both been read: no pull request is listed before then.
    links: PullRequestLinks | null
    /// App's `openPullRequest`: a pull-request row's click, Enter or Space
    /// shows it in the center pane, at its address. Rows add no
    /// `TreeSelection` variant; their highlight comes back from that address
    /// through `selectedNodeId`.
    onOpenPullRequest: (address: PullRequestAddress) => void
    /// Opens Settings › Integrations, from a credentials notice.
    onOpenSettings: () => void
}

/// Imperative surface for reveal — a navigation to an addressed change or
/// pull request focuses its row and scrolls it into view; the row is marked
/// selected via the existing `selectedNodeId` prop, which the caller already
/// updates in the same pass. Every top-level row always shows its rows, so
/// there is nothing to open. One entry point rather than an effect that reacts
/// to view/selection changes (`view-routing`: *Navigation Reveal Is
/// Transient*).
export interface WorkspaceTreeHandle {
    /// Reveal the last id in `path` — `[containerId, changeRowId]` for an
    /// artifact address, `[containerId, pullRequestRowId]` for a pull
    /// request's, `[containerId]` for a files address (see
    /// `src/routing/nodeId.ts`'s `addressToNodePath`, the only intended
    /// producer of this array). The row is focused and scrolled into view via
    /// the same `focusRow` keyboard nav already uses. `null`/empty reveals
    /// nothing.
    reveal: (path: string[] | null) => void
}

// Node ids — stable React keys and the rows' keyboard identity — are
// `src/treeNodeIds.ts`'s for workspaces and changes and `pullRequestTree.ts`'s
// for pull requests and unregistered repositories: pure modules, so
// `src/routing/nodeId.ts` builds a reveal path from the very helpers this file
// renders with.

// -------------------------------------------------------------------------
// Selection store — selection identity reaches rows through a tiny external
// store instead of a `selectedNodeId` prop threaded through every node
// component. Each Row subscribes for its own boolean, so a selection change
// re-renders exactly the two rows whose bit flipped while the memoized node
// components above them are skipped entirely (*Keyboard focus movement does
// not re-render the whole tree* in the spec-browser spec).
// -------------------------------------------------------------------------

interface SelectionStore {
    getSelected: () => string | null
    subscribe: (cb: () => void) => () => void
    set: (id: string | null) => void
}

function createSelectionStore(): SelectionStore {
    let selected: string | null = null
    const listeners = new Set<() => void>()
    return {
        getSelected: () => selected,
        subscribe: (cb) => {
            listeners.add(cb)
            return () => listeners.delete(cb)
        },
        set: (id) => {
            if (id === selected) { return }
            selected = id
            listeners.forEach((cb) => cb())
        },
    }
}

const SelectionContext = createContext<SelectionStore | null>(null)

// -------------------------------------------------------------------------
// Keyboard navigation — WAI-ARIA tree pattern with a roving tabindex over the
// tree's TWO levels. The "visible row list" is the DOM itself:
// `[role="treeitem"]` elements in document order, which equals visual order
// for this nested rendering (a future CSS reordering would break that
// invariant — keep them aligned). Focus is held by the DOM; React state never
// tracks the current row, so arrowing produces zero React renders.
// -------------------------------------------------------------------------

/// Settle delay before resting keyboard focus on a change row opens it in
/// the detail pane — long enough that a held arrow key skims rows without
/// loading any of them, short enough to feel immediate on release.
const FOLLOW_FOCUS_DELAY_MS = 150

function visibleRows(tree: HTMLElement): HTMLElement[] {
    return Array.from(tree.querySelectorAll<HTMLElement>('[role="treeitem"]'))
}

/// Node IDs embed filesystem paths, so they are matched by dataset compare
/// rather than interpolated into a CSS selector.
function rowById(rows: HTMLElement[], id: string): HTMLElement | undefined {
    // A merged row also answers to the id of the change it stands for
    // (`Row`'s `aliasId`), so a reveal of that change, or roving focus that
    // rested on its row before a pull request joined it, still finds a row.
    return (
        rows.find((r) => r.dataset.nodeId === id) ??
        rows.find((r) => r.dataset.aliasId === id)
    )
}

function rowLevel(row: HTMLElement): number {
    return parseInt(row.getAttribute("aria-level") ?? "1", 10)
}

function focusRow(row: HTMLElement | undefined) {
    if (!row) { return }
    row.focus()
    row.scrollIntoView({ block: "nearest" })
}

/// True iff every parsed task in the change is complete (and at least one
/// task exists). Drives the trailing completion glyph on both change-row
/// shapes; centralised so the rule can't drift between the two paths.
function allTasksDone(change: ChangeData): boolean {
    return (
        change.artifacts.tasks &&
        change.totalTasks > 0 &&
        change.completedTasks === change.totalTasks
    )
}


// -------------------------------------------------------------------------
// Tree root
// -------------------------------------------------------------------------

/// `value`, or the value held before it when the two are deeply equal: the
/// tree's pull-request model is rebuilt whenever a snapshot is re-read, and
/// handing the memoized nodes the previous model's parts keeps an unchanged
/// refresh from rendering anything.
function useStructurallyShared<T>(value: T): T {
    const held = useRef(value)
    held.current = shareStructure(held.current, value)
    return held.current
}

/// No pull request: one array for every repository that lists none, so the
/// memoized node of a repository missing from the model keeps its props.
const NO_PULL_REQUESTS: TreePullRequest[] = []

export const WorkspaceTree = forwardRef<WorkspaceTreeHandle, WorkspaceTreeProps>(
    function WorkspaceTree(
        { views, selectedNodeId, onSelect, bitbucket, github, seen, links, onOpenPullRequest, onOpenSettings },
        ref,
    ) {
    // Top-level rows always show their rows: the tree has no disclosure state
    // (`spec-browser`: *Workspace Tree Hierarchy*). The
    // `collapsedTreeNodeIds`/`expandedTreeNodeIds` settings fields are left in
    // place, unread, so an older settings file still parses.
    // Favorited changes, keyed by position-independent change identity
    // (`logicalChangeId` for repo-group changes, the flat change-row id for
    // flat-workspace changes), so a favorite survives a change gaining or
    // losing a worktree (*Favorite Identity and Persistence*).
    const [favorites, setFavorites] = useState<Set<string>>(new Set())
    // Mirror for reads outside render.
    const favoritesRef = useRef(favorites)
    favoritesRef.current = favorites
    // Un-flushed favorite toggles, id → desired state. Persistence sends
    // these as a DELTA (`update_favorite_change_ids`), never the whole set:
    // a failed hydration can't echo-write an empty list over stored
    // favorites, a stale client can't erase favorites another client
    // persisted since this one hydrated, and a toggle made before hydration
    // lands is preserved. `favoriteOpsVersion` only triggers the debounced
    // flush effect.
    const pendingFavoriteOpsRef = useRef<Map<string, boolean>>(new Map())
    const [favoriteOpsVersion, setFavoriteOpsVersion] = useState(0)

    // The leaf id from the most recent `reveal()` call, to focus + scroll
    // into view after the render that follows — cleared once used.
    // `revealTick` only triggers that effect.
    const revealTargetRef = useRef<string | null>(null)
    const [revealTick, setRevealTick] = useState(0)
    useImperativeHandle(
        ref,
        () => ({
            reveal: (path) => {
                revealTargetRef.current = path && path.length > 0 ? path[path.length - 1]! : null
                if (revealTargetRef.current !== null) { setRevealTick((tick) => tick + 1) }
            },
        }),
        [],
    )

    // Selection store (see header above) — synced from the prop pre-paint so
    // the highlight never lags a render behind.
    const storeRef = useRef<SelectionStore | null>(null)
    if (storeRef.current === null) { storeRef.current = createSelectionStore() }
    useLayoutEffect(() => {
        storeRef.current!.set(selectedNodeId)
    }, [selectedNodeId])

    // `onSelect` comes from App as a fresh closure every render; the nodes
    // receive this stable wrapper instead so React.memo can hold.
    const onSelectRef = useRef(onSelect)
    onSelectRef.current = onSelect
    const stableOnSelect = useCallback(
        (nodeId: string, selection: TreeSelection, options?: SelectOptions) =>
            onSelectRef.current(nodeId, selection, options),
        [],
    )
    // The same for a pull-request row's opener.
    const onOpenPullRequestRef = useRef(onOpenPullRequest)
    onOpenPullRequestRef.current = onOpenPullRequest
    const stableOnOpenPullRequest = useCallback(
        (address: PullRequestAddress) => onOpenPullRequestRef.current(address),
        [],
    )

    // The pull-request model (`src/pullRequestTree.ts`): which repository each
    // pull request is listed under, the unregistered repositories, and the
    // provider notices. Built once per input change and structurally shared
    // with the model before it, so a provider refresh that changes nothing
    // hands every memoized node the props it had, and one that changes a row
    // re-renders that row's repository alone.
    const pullRequestModel = useStructurallyShared(
        useMemo(
            () => pullRequestTreeModel(views, bitbucket, github, links, seen),
            [views, bitbucket, github, links, seen],
        ),
    )
    const pullRequestsByRepo = useMemo(
        () =>
            new Map(
                pullRequestModel.repositories.map((entry) => [entry.repoId, entry.pullRequests]),
            ),
        [pullRequestModel.repositories],
    )

    // Roving-focus bookkeeping. All DOM, no state: the current row's id, its
    // ancestor-id chain (root → self, captured while the elements still
    // exist, for fallback when a refresh removes the row), whether focus is
    // inside the tree, and the pending follow-focus timer.
    const treeRef = useRef<HTMLDivElement>(null)
    const focusedIdRef = useRef<string | null>(null)
    // Where the current row stood among the rows, for the fallback when it
    // and its whole chain are gone: the row that took its place.
    const focusedIndexRef = useRef(0)
    const chainRef = useRef<string[]>([])
    const focusInsideRef = useRef(false)
    const followTimerRef = useRef<number | null>(null)
    // Input-modality gates for follow-focus: the spec scopes it to KEYBOARD
    // focus, but rows are click-focusable too (tabIndex=-1), so a
    // click would otherwise arm the timer and hijack the detail pane 150ms
    // later. Pointer-induced and programmatic-restore focus skip the timer.
    const pointerDownRef = useRef(false)
    const restoringRef = useRef(false)

    const clearFollowTimer = () => {
        if (followTimerRef.current !== null) {
            window.clearTimeout(followTimerRef.current)
            followTimerRef.current = null
        }
    }
    useEffect(() => clearFollowTimer, [])

    // Focus + scroll the revealed row into view. Reuses `focusRow` (the same
    // function keyboard nav already calls) rather than adding a second
    // `scrollIntoView` path.
    useEffect(() => {
        const targetId = revealTargetRef.current
        if (!targetId) { return }
        revealTargetRef.current = null
        const tree = treeRef.current
        if (!tree) { return }
        focusRow(rowById(visibleRows(tree), targetId))
    }, [revealTick])

    const handleFocusIn = (e: React.FocusEvent<HTMLDivElement>) => {
        const row = (e.target as HTMLElement).closest<HTMLElement>(
            '[role="treeitem"]',
        )
        if (!row) { return }
        focusInsideRef.current = true
        const id = row.dataset.nodeId ?? null
        if (id !== focusedIdRef.current) {
            const tree = treeRef.current
            if (tree) {
                for (const prev of tree.querySelectorAll<HTMLElement>(
                    '[role="treeitem"][tabindex="0"]',
                )) {
                    if (prev !== row) { prev.tabIndex = -1 }
                }
            }
            row.tabIndex = 0
            focusedIdRef.current = id
            // Arrowing renders nothing, so the index is kept here.
            if (tree) { focusedIndexRef.current = visibleRows(tree).indexOf(row) }
            // Capture the ancestor chain by scanning back through document
            // order for strictly decreasing levels — over two levels that is
            // the row's own top-level row, which is where focus falls back to
            // when a refresh removes a focused change row.
            if (tree && id !== null) {
                const rows = visibleRows(tree)
                const chain: string[] = []
                let need = rowLevel(row)
                for (let i = rows.indexOf(row); i >= 0 && need > 0; i--) {
                    if (rowLevel(rows[i]!) === need) {
                        const rid = rows[i]!.dataset.nodeId
                        if (rid) { chain.unshift(rid) }
                        need--
                    }
                }
                chainRef.current = chain
            }
        }
        // Debounced follow-focus: resting KEYBOARD focus on a change row
        // opens it as a click would. Top-level rows
        // never start the timer, and neither does a pull-request row, whose
        // opening is a budgeted provider read (`Row`'s `followFocus`);
        // pointer-induced focus (mousedown precedes focusin) and the roving
        // effect's programmatic restore are excluded so a click or a
        // watcher refresh can't navigate the detail pane; the activeElement
        // and selection re-checks at expiry guard against focus having moved
        // on and against re-selecting.
        clearFollowTimer()
        const viaPointer = pointerDownRef.current
        pointerDownRef.current = false
        if (
            !viaPointer &&
            !restoringRef.current &&
            row.dataset.grouping !== "true" &&
            row.dataset.followFocus !== "false"
        ) {
            followTimerRef.current = window.setTimeout(() => {
                followTimerRef.current = null
                if (
                    document.activeElement === row &&
                    storeRef.current!.getSelected() !== row.dataset.nodeId
                ) {
                    row.click()
                }
            }, FOLLOW_FOCUS_DELAY_MS)
        }
    }

    const handleFocusOut = (e: React.FocusEvent<HTMLDivElement>) => {
        const next = e.relatedTarget as HTMLElement | null
        if (!next || !treeRef.current?.contains(next)) {
            focusInsideRef.current = false
            clearFollowTimer()
        }
    }

    const handleKeyDown = (e: React.KeyboardEvent<HTMLDivElement>) => {
        // Keyboard activity ends any pointer gesture (covers a mousedown
        // whose focusin never fired, e.g. on an already-focused row).
        pointerDownRef.current = false
        const tree = treeRef.current
        const row = (e.target as HTMLElement).closest<HTMLElement>(
            '[role="treeitem"]',
        )
        if (!tree || !row) { return }
        // Cmd/Ctrl+D toggles the focused row's favorite state — checked
        // before the visibleRows() scan, which this branch never needs.
        // Matched on e.code (the physical key) so the chord works on layouts
        // where that key types a different character, and gated on !e.repeat
        // so OS auto-repeat can't flip-flop the state while the chord is
        // held. preventDefault unconditionally so the browser's bookmark
        // shortcut never fires while the tree has focus in the served web
        // UI; only favoritable rows render the button, so the chord is inert
        // elsewhere. Re-dispatching through the button's own click handler
        // keeps the keyboard path on the pointer contract.
        if (
            (e.metaKey || e.ctrlKey) &&
            !e.altKey &&
            !e.shiftKey &&
            e.code === "KeyD"
        ) {
            e.preventDefault()
            if (!e.repeat) {
                row.querySelector<HTMLElement>(".row-favorite")?.click()
            }
            return
        }

        const rows = visibleRows(tree)
        const index = rows.indexOf(row)

        switch (e.key) {
            case "Backspace":
            case "Delete": {
                const hide = row.querySelector<HTMLButtonElement>(".row-hide-repository")
                if (hide && !e.metaKey && !e.ctrlKey && !e.altKey && !e.shiftKey) {
                    e.preventDefault()
                    if (!e.repeat) { hide.click() }
                }
                break
            }
            case "ArrowDown":
                e.preventDefault()
                focusRow(rows[index + 1])
                break
            case "ArrowUp":
                e.preventDefault()
                focusRow(rows[index - 1])
                break
            case "Home":
                e.preventDefault()
                focusRow(rows[0])
                break
            case "End":
                e.preventDefault()
                focusRow(rows[rows.length - 1])
                break
            case "ArrowRight": {
                // A top-level row with rows beneath it: step into the first.
                e.preventDefault()
                const next = rows[index + 1]
                if (next && rowLevel(next) === rowLevel(row) + 1) {
                    focusRow(next)
                }
                break
            }
            case "ArrowLeft": {
                // A change or pull-request row: jump to its top-level row. A
                // top-level row has none above it and does not move.
                e.preventDefault()
                for (let i = index - 1; i >= 0; i--) {
                    if (rowLevel(rows[i]!) < rowLevel(row)) {
                        focusRow(rows[i])
                        break
                    }
                }
                break
            }
            case "Enter":
            case " ": {
                // Exactly a click: a top-level row selects and opens the
                // workspace file browser (an other-repository row does
                // nothing), a change row navigates, and a pull-request row
                // opens its pull request.
                e.preventDefault()
                clearFollowTimer()
                row.click()
                break
            }
            default: {
                // First-letter typeahead over the visible rows after the
                // current one, wrapping past the end.
                if (
                    e.key.length !== 1 ||
                    e.metaKey ||
                    e.ctrlKey ||
                    e.altKey ||
                    !/\S/.test(e.key)
                ) {
                    break
                }
                const needle = e.key.toLowerCase()
                for (let step = 1; step <= rows.length; step++) {
                    const candidate = rows[(index + step) % rows.length]!
                    const label = candidate
                        .querySelector(".row-label")
                        ?.textContent?.trim()
                        .toLowerCase()
                    if (label?.startsWith(needle)) {
                        e.preventDefault()
                        focusRow(candidate)
                        break
                    }
                }
            }
        }
    }

    // Keep the roving tabindex coherent after every render: exactly one row
    // carries tabIndex=0. When a refresh removed the current row, fall back
    // along the captured ancestor chain — for a change row that is its own
    // top-level row, for a top-level row the row that took its place — and if
    // focus was lost to the body because the focused element vanished,
    // restore it.
    useEffect(() => {
        const tree = treeRef.current
        if (!tree) { return }
        const rows = visibleRows(tree)
        if (rows.length === 0) {
            focusedIdRef.current = null
            chainRef.current = []
            return
        }
        let current = focusedIdRef.current
            ? rowById(rows, focusedIdRef.current)
            : undefined
        const fellBack = !current
        if (!current) {
            for (let i = chainRef.current.length - 1; i >= 0 && !current; i--) {
                current = rowById(rows, chainRef.current[i]!)
            }
            // The row and its chain are gone (a hidden repository's row):
            // the row now where it stood, else the last one.
            current ??= rows[Math.min(focusedIndexRef.current, rows.length - 1)]!
        }
        // Focus was lost to the body because the focused element was removed
        // or remounted (a remount keeps the node ID, so `current` resolves
        // above — the restore must still happen). The restoring gate keeps
        // this programmatic focus from arming the follow-focus timer.
        if (
            focusInsideRef.current &&
            document.activeElement === document.body
        ) {
            restoringRef.current = true
            focusRow(current)
            restoringRef.current = false
        }
        for (const prev of tree.querySelectorAll<HTMLElement>(
            '[role="treeitem"][tabindex="0"]',
        )) {
            if (prev !== current) { prev.tabIndex = -1 }
        }
        current.tabIndex = 0
        // While focus is elsewhere (in the filter, whose query took the row
        // away) the stand-in only borrows the Tab stop: the row the reader
        // left takes it back when it is listed again.
        if (!fellBack || focusInsideRef.current) {
            focusedIdRef.current = current.dataset.nodeId ?? null
            focusedIndexRef.current = rows.indexOf(current)
        }
    })

    // Hydrate the favorites. The tree is interactive from its first paint.
    useEffect(() => {
        let cancelled = false
        getFavoriteChangeIds()
            .then((favoriteIds) => {
                if (cancelled) { return }
                // Fold toggles made before hydration landed over the fetched
                // list, so a pre-hydration star doesn't visibly revert.
                setFavorites(() => {
                    const next = new Set(favoriteIds)
                    for (const [id, active] of pendingFavoriteOpsRef.current) {
                        if (active) { next.add(id) }
                        else { next.delete(id) }
                    }
                    return next
                })
            })
            .catch(() => {
                // An unreadable settings file costs the session its stars,
                // never its tree.
            })
        return () => {
            cancelled = true
        }
    }, [])

    // Favorites persist as a delta: pending toggles are drained and sent, and
    // the backend merges them under its settings lock. Draining and
    // marshalling live in one helper because the debounced flush and the
    // page-dismissal flush must never disagree about what "taking the pending
    // ops" means.
    const takePendingFavoriteOps = useCallback(() => {
        const pending = pendingFavoriteOpsRef.current
        if (pending.size === 0) { return null }
        pendingFavoriteOpsRef.current = new Map()
        const add: string[] = []
        const remove: string[] = []
        for (const [id, active] of pending) {
            if (active) { add.push(id) }
            else { remove.push(id) }
        }
        return { pending, add, remove }
    }, [])

    const flushFavoriteOps = useCallback(() => {
        const taken = takePendingFavoriteOps()
        if (!taken) { return }
        updateFavoriteChangeIds(taken.add, taken.remove)
            .then((merged) => {
                // The backend's merged list is authoritative; fold any ops
                // recorded while the update was in flight over it.
                setFavorites(() => {
                    const next = new Set(merged)
                    for (const [id, active] of pendingFavoriteOpsRef.current) {
                        if (active) { next.add(id) }
                        else { next.delete(id) }
                    }
                    return next
                })
            })
            .catch(() => {
                // Restore the unsent ops (newer ops win) so the next toggle's
                // flush retries them instead of silently dropping the delta.
                const current = pendingFavoriteOpsRef.current
                for (const [id, active] of taken.pending) {
                    if (!current.has(id)) { current.set(id, active) }
                }
            })
    }, [takePendingFavoriteOps])

    useEffect(() => {
        if (favoriteOpsVersion === 0) { return }
        const timer = setTimeout(flushFavoriteOps, 150)
        return () => clearTimeout(timer)
    }, [favoriteOpsVersion, flushFavoriteOps])

    // The debounce alone would drop a toggle made within 150ms of the page
    // going away or the tree unmounting — flush on both paths through the
    // page-dismissal variant (sendBeacon on the web, which survives page
    // teardown; fire-and-forget invoke in the native shell).
    useEffect(() => {
        const flushOnDismiss = () => {
            const taken = takePendingFavoriteOps()
            if (taken) { updateFavoriteChangeIdsOnPageHide(taken.add, taken.remove) }
        }
        window.addEventListener("pagehide", flushOnDismiss)
        return () => {
            window.removeEventListener("pagehide", flushOnDismiss)
            flushOnDismiss()
        }
    }, [takePendingFavoriteOps])

    const toggleFavorite = useCallback((id: string) => {
        const nextActive = !favoritesRef.current.has(id)
        setFavorites((prev) => {
            const next = new Set(prev)
            if (nextActive) { next.add(id) }
            else { next.delete(id) }
            return next
        })
        pendingFavoriteOpsRef.current.set(id, nextActive)
        setFavoriteOpsVersion((v) => v + 1)
    }, [])

    // The last hide of an unregistered repository: said beneath the tree,
    // with the control that undoes it, since its row is gone.
    const [hideResult, setHideResult] = useState<HideResult | null>(null)
    // The line's controls are about to go with the line: focus returns to the
    // tree's Tab stop first, so the keyboard is not left on the body.
    const focusTabStop = useCallback(() => {
        treeRef.current?.querySelector<HTMLElement>('[role="treeitem"][tabindex="0"]')?.focus()
    }, [])
    const undoHide = useCallback(
        (result: HideResult) => {
            focusTabStop()
            // A reply about this repository must not touch a line that has
            // since come to be about another.
            setPullRequestRepositoryVisibility(result.key, true)
                .then(() => setHideResult((held) => (held?.key === result.key ? null : held)))
                .catch(() =>
                    setHideResult((held) =>
                        held?.key === result.key ? { ...result, outcome: "restoreFailed" } : held,
                    ),
                )
        },
        [focusTabStop],
    )

    // The filter: session state, and a narrowing of what is rendered alone
    // (`src/treeFilter.ts`). The model above is built from everything, so a
    // query changes no placement and no order.
    const [filter, setFilter] = useState("")
    const needle = normalizeQuery(filter)
    const shown = useMemo(
        () =>
            needle
                ? filterTree(views, pullRequestsByRepo, pullRequestModel.other, needle)
                : {
                      views: views.map((view) => ({ view, needle: null })),
                      other: pullRequestModel.other,
                  },
        [views, pullRequestsByRepo, pullRequestModel.other, needle],
    )
    // Shared with the list before it, so a refresh that changes nothing
    // renders nothing under a query either.
    const otherRepositories = useStructurallyShared(shown.other)
    // Whether there is anything to filter, whatever the query now leaves.
    const hasAnyRow = views.length > 0 || pullRequestModel.other.length > 0
    // The tree element exists only while it has a row: an empty `role="tree"`
    // is a widget with nothing to focus. With no workspace registered the
    // empty state still says so, and the unregistered repositories' pull
    // requests follow it when there are any.
    const hasRows = shown.views.length > 0 || otherRepositories.length > 0

    return (
        <SelectionContext.Provider value={storeRef.current}>
            {views.length === 0 && (
                <EmptyState
                    title="No workspaces registered"
                    body="Add an OpenSpec workspace or a git repository from settings."
                />
            )}
            {hasAnyRow && (
                <div className="tree-filter">
                    <input
                        type="search"
                        className="tree-filter-input"
                        placeholder="Filter"
                        aria-label="Filter the tree"
                        value={filter}
                        onChange={(e) => setFilter(e.target.value)}
                        onKeyDown={(e) => {
                            if (e.key === "Escape" && filter !== "") {
                                e.preventDefault()
                                setFilter("")
                            } else if (e.key === "ArrowDown") {
                                // Into the tree, at the row that holds its Tab stop.
                                const tree = treeRef.current
                                const rows = tree ? visibleRows(tree) : []
                                const target = rows.find((row) => row.tabIndex === 0) ?? rows[0]
                                if (target) {
                                    e.preventDefault()
                                    focusRow(target)
                                }
                            }
                        }}
                    />
                </div>
            )}
            {/* Mounted while there is a filter, empty until it has something
                to say: a status region that arrives with its words already in
                it is often not announced. */}
            {hasAnyRow && (
                <p className="tree-filter-empty" role="status">
                    {!hasRows && `Nothing matches “${filter.trim()}”.`}
                </p>
            )}
            {hasRows && (
                <div
                    className="tree"
                    role="tree"
                    aria-label="Workspaces"
                    ref={treeRef}
                    onKeyDown={handleKeyDown}
                    onFocus={handleFocusIn}
                    onBlur={handleFocusOut}
                    // Capture-phase so the flag is set before the browser
                    // focuses the row (mousedown → focus → focusin → click).
                    onMouseDownCapture={() => {
                        pointerDownRef.current = true
                    }}
                    onMouseUp={() => {
                        pointerDownRef.current = false
                    }}
                >
                    {shown.views.map(({ view, needle: rowFilter }) =>
                        view.kind === "repo" ? (
                            <RepoNode
                                key={repoId(view.repoId)}
                                repo={view}
                                pullRequests={
                                    pullRequestsByRepo.get(view.repoId) ?? NO_PULL_REQUESTS
                                }
                                filter={rowFilter}
                                links={links}
                                favorites={favorites}
                                toggleFavorite={toggleFavorite}
                                onSelect={stableOnSelect}
                                onOpenPullRequest={stableOnOpenPullRequest}
                            />
                        ) : (
                            <FlatWorkspaceNode
                                key={flatWorkspaceId(view.workspace.uri)}
                                workspace={view.workspace}
                                changes={view.changes}
                                displayName={view.displayName}
                                color={view.color}
                                hasOpenSpec={view.hasOpenSpec}
                                filter={rowFilter}
                                favorites={favorites}
                                toggleFavorite={toggleFavorite}
                                onSelect={stableOnSelect}
                            />
                        ),
                    )}
                    {otherRepositories.length > 0 && (
                        // Pull requests of repositories that are not
                        // registered: a labelled group of top-level rows,
                        // inside the tree so the keyboard walks them as it
                        // walks the workspaces. The visible label is hidden
                        // from assistive technology, which reads the group's
                        // name instead.
                        <div
                            className="tree-section"
                            role="group"
                            aria-label={OTHER_REPOSITORIES_LABEL}
                        >
                            <div className="tree-section-label" aria-hidden="true">
                                {OTHER_REPOSITORIES_LABEL}
                            </div>
                            {otherRepositories.map((repository) => (
                                <OtherRepositoryNode
                                    key={repository.id}
                                    repository={repository}
                                    onOpenPullRequest={stableOnOpenPullRequest}
                                    onHideResult={setHideResult}
                                />
                            ))}
                        </div>
                    )}
                </div>
            )}
            {hasAnyRow && (
                <HideNotice
                    result={hideResult}
                    onUndo={() => hideResult && undoHide(hideResult)}
                    onDismiss={() => {
                        focusTabStop()
                        setHideResult(null)
                    }}
                />
            )}
            <TreeNotices notices={pullRequestModel.notices} onOpenSettings={onOpenSettings} />
        </SelectionContext.Provider>
    )
    },
)

const OTHER_REPOSITORIES_LABEL = "Other repositories"

WorkspaceTree.displayName = "WorkspaceTree"

// -------------------------------------------------------------------------
// Row primitive
// -------------------------------------------------------------------------

interface RowProps {
    /// Stable hierarchical node ID — React key material AND the row's
    /// keyboard identity (`data-node-id`, selection-store subscription).
    nodeId: string
    /// 0 for a top-level row, 1 for a change or pull-request row. Drives
    /// `aria-level` (1 and 2 — the tree has no other depths) and the top-level
    /// row's own treatment; no row is indented.
    depth: number
    /// A top-level row (a repo group, a non-git workspace or an unregistered
    /// repository): follow-focus never opens it in the detail pane, so
    /// walking the tree by keyboard opens a file browser only on Enter, Space
    /// or a click.
    grouping?: boolean
    label: ReactNode
    meta?: ReactNode
    /// Optional second line rendered beneath the label as part of the same
    /// selectable row. When present the row becomes a two-line row (see the
    /// *Two-Line Change-Row Layout* spec): line 1 is the label, line 2 is
    /// this `detail` node (a change's status, or a pull request's number,
    /// target and signals). The glyph hangs beside both lines;
    /// selection + hover span both lines because both live inside one
    /// `.tree-row`.
    detail?: ReactNode
    /// A glyph leading the row, before the label, so the kind of row is told
    /// at a glance: the repository mark or a folder on a top-level row (a
    /// provider's mark on an unregistered repository), a document on a change
    /// row, the pull-request mark on a pull-request row or a merged row. Line
    /// 2, where there is one, is indented to the label, so the glyph hangs
    /// beside both lines. Decorative: hidden from assistive technology.
    glyph?: ReactNode
    /// A change row: it carries the rail whether it is one line or two, and
    /// its line 2 keeps its cells centred, where a pull-request row's sits on
    /// the baseline.
    change?: boolean
    /// `false` for a row that resting keyboard focus must not open. A
    /// pull-request row opens on a click, Enter or Space only, because
    /// opening one is a budgeted provider read. Defaults to following focus.
    followFocus?: boolean
    /// De-emphasises a row listed from a snapshot kept after a failed refresh.
    stale?: boolean
    /// A row with nothing to activate: a pull request no address can name.
    /// It is listed and focusable, says why in its tooltip, and is the tree's
    /// only `aria-disabled` row.
    inert?: boolean
    /// The owning workspace's palette colour, drawn as the rail down a
    /// second-level row's inline-start edge. A row whose workspace has no
    /// colour takes a neutral rail, so it still reads as a row beneath its
    /// top-level row.
    primarySwatch?: PaletteColor | null
    onSelect?: (event: ReactMouseEvent) => void
    /// The workspace's identity colour, which a top-level row's glyph is
    /// drawn in. Top-level rows only — change rows pass nothing. `null` /
    /// undefined = no colour: the glyph keeps the muted ink every other
    /// glyph has, so the row still leads with a mark.
    swatch?: PaletteColor | null
    /// A registered top-level row: it starts its workspace's rail, with a
    /// thicker head in the workspace's colour (`swatch`).
    head?: boolean
    /// Optional `title` attribute for the row — used to surface the path on
    /// renamed top-level rows so they remain disambiguatable.
    title?: string
    /// Marks a completed change row: its inline-start rail switches from the
    /// workspace-colour rail to the --ok completion rail (mutually exclusive
    /// with the workspace-colour rail). No effect on top-level rows, which carry no
    /// rail. Selection still overrides the rail to --accent.
    complete?: boolean
    /// A pull request whose checks all pass, or are still running: the row
    /// takes the faint wash that stands in for that build mark, done green or
    /// accent (`spec-browser`: *Build Mark*). Selection and its fill still win.
    checksWash?: "passing" | "pending" | null
    /// Favorite-toggle wiring — change rows only. Renders the star button in
    /// a reserved slot on the primary line: at its trailing edge on a two-line
    /// row, before the status on a one-line row (*Change-Row Favorite Toggle*).
    favorite?: RowFavorite
    /// What the row's marks say, in words, for assistive technology: the row
    /// is then named by its label and this, and not by its content, whose
    /// glyphs, meters and nested controls read badly or not at all.
    status?: string
    /// Keys that act on the row beyond the tree's own, announced with it.
    keyShortcuts?: string
    /// A second node id this row is selected under and found by: a merged
    /// row's change id, beside the pull-request id it is keyed on, so the row
    /// is highlighted whichever of the two the address names.
    aliasId?: string
}

function Row({
    nodeId,
    depth,
    grouping,
    label,
    meta,
    detail,
    glyph,
    change,
    followFocus = true,
    stale,
    inert,
    primarySwatch,
    onSelect,
    swatch,
    head,
    title,
    complete,
    checksWash: wash,
    favorite,
    status,
    keyShortcuts,
    aliasId,
}: RowProps) {
    // Per-row selection subscription — see the SelectionStore header.
    const store = useContext(SelectionContext)!
    const readSelected = () => {
        const selected = store.getSelected()
        return selected === nodeId || (aliasId !== undefined && selected === aliasId)
    }
    // The same read as the server snapshot, so the tree also renders through
    // `react-dom/server`, which is how its markup is tested.
    const isSelected = useSyncExternalStore(store.subscribe, readSelected, readSelected)
    const topLevelClass = depth === 0 ? " tree-row--top-level" : ""
    const twoLineClass = detail != null ? " tree-row--two-line" : ""
    const stateClass =
        (glyph != null ? " tree-row--glyph" : "") +
        (change ? " tree-row--change" : "") +
        (stale ? " tree-row--stale" : "") +
        (inert ? " tree-row--inert" : "") +
        (wash ? ` tree-row--checks-${wash}` : "")
    /// Inline-start rail (every second-level row). A completed change takes
    /// the --ok completion rail; otherwise the row takes its workspace-colour
    /// rail, or the neutral one where the workspace has no colour. Selection
    /// overrides any of them through higher specificity.
    let railClass = ""
    const railed = detail != null || change
    if (railed && complete) {
        railClass = " tree-row--complete"
    } else if (railed) {
        railClass = ` tree-row--rail-${primarySwatch ?? "none"}`
    } else if (head) {
        railClass = ` tree-row--head tree-row--head-${swatch ?? "none"}`
    }
    // The row's accessible name: its label and its status in words.
    const labelId = useId()
    const statusId = useId()
    // A row with a status of no words is named by its label alone.
    let labelledBy: string | undefined
    if (status !== undefined) { labelledBy = status ? `${labelId} ${statusId}` : labelId }
    // Screen-reader-only description target for the treeitem-level favorite
    // state (aria-describedby has universal AT support; the draft
    // aria-description does not). useId because node IDs may contain spaces
    // (they embed filesystem paths) and aria-describedby is space-separated.
    const favoriteDescId = useId()
    // The star is a nested control: stopPropagation keeps a
    // toggle from selecting the row. tabIndex=-1 keeps the tree's single Tab
    // stop, and mousedown-preventDefault keeps a click from moving focus to
    // the (hover-hidden) button — the roving focus stays on the row, per the
    // spec's "the toggle itself is never focusable". The accessible name is
    // invariant ("Favorite"); aria-pressed alone carries the state, per the
    // ARIA toggle-button pattern. The tooltip names the chord, the only way
    // to the toggle from the keyboard.
    const favoriteButton = favorite ? (
        <button
            type="button"
            className={`row-favorite${favorite.active ? " row-favorite--active" : ""}`}
            tabIndex={-1}
            aria-pressed={favorite.active}
            aria-label="Favorite"
            title="Favorite (Cmd/Ctrl+D)"
            onMouseDown={(e) => e.preventDefault()}
            onClick={(e) => {
                e.stopPropagation()
                favorite.onToggle()
            }}
        >
            <Star width={13} height={13} filled={favorite.active} />
        </button>
    ) : null
    return (
        <div
            className={`tree-row${isSelected ? " selected" : ""}${topLevelClass}${twoLineClass}${railClass}${stateClass}`}
            onClick={onSelect}
            title={title}
            role="treeitem"
            data-node-id={nodeId}
            data-alias-id={aliasId}
            data-grouping={grouping ? "true" : undefined}
            data-follow-focus={followFocus ? undefined : "false"}
            // All rows render -1; the roving effect in WorkspaceTree promotes
            // exactly one to 0. React never re-renders -1 over it because the
            // vdom value is unchanged.
            tabIndex={-1}
            // 1 for a top-level row, 2 for a change or pull-request row — the
            // tree's only two levels. Only an `inert` row carries
            // `aria-disabled`: every other rendered row responds to
            // activation, now that absent artifacts have no row.
            aria-level={depth + 1}
            aria-disabled={inert ? true : undefined}
            aria-selected={isSelected}
            // Treeitem-level favorite state: screen readers often flatten a
            // nested button's aria-pressed when reading the row, so the state
            // is also conveyed on the treeitem itself.
            aria-describedby={favorite?.active ? favoriteDescId : undefined}
            aria-labelledby={labelledBy}
            aria-keyshortcuts={keyShortcuts ?? (favorite ? "Meta+D Control+D" : undefined)}
        >
            {detail != null ? (
                <span className="row-stack">
                    <span className="row-line row-line--primary">
                        {glyph != null && (
                            <span className="row-glyph" aria-hidden="true">
                                {glyph}
                            </span>
                        )}
                        <span className="row-label" id={labelId}>{label}</span>
                        {/* Before the meta, so the build mark that ends a
                            pull-request row's line 1 sits on the same edge
                            whether or not the row has a star. */}
                        {favoriteButton}
                        {meta != null && (
                            <span className="row-meta">{meta}</span>
                        )}
                    </span>
                    <span className="row-line row-line--detail">{detail}</span>
                </span>
            ) : (
                <>
                    {glyph != null && (
                        <span className="row-glyph" aria-hidden="true">
                            {glyph}
                        </span>
                    )}
                    <span className="row-label" id={labelId}>{label}</span>
                    {/* Before the status, so a one-line change row's time
                        ends on the edge a two-line row's does. */}
                    {favoriteButton}
                    {meta != null && <span className="row-meta">{meta}</span>}
                </>
            )}
            {status && (
                <span id={statusId} className="sr-only">
                    {status}
                </span>
            )}
            {favorite?.active && (
                <span id={favoriteDescId} className="sr-only">
                    Favorite
                </span>
            )}
        </div>
    )
}

// -------------------------------------------------------------------------
// Common props shared by the two top-level node kinds
// -------------------------------------------------------------------------

interface NodeProps {
    favorites: Set<string>
    toggleFavorite: (id: string) => void
    onSelect: (nodeId: string, selection: TreeSelection, options?: SelectOptions) => void
}

// -------------------------------------------------------------------------
// Repo group + its change rows
// -------------------------------------------------------------------------

/// A top-level row's trailing count — or, for a row without OpenSpec, the
/// "no OpenSpec" marker in its place, so a companion repository is never read
/// as an OpenSpec one with nothing active (`spec-browser`: *Workspace Tree
/// Hierarchy*). The marker keeps the badge's footprint, so the row's height
/// does not move when `openspec init` flips it.
function RowCount({ count, hasOpenSpec }: { count: number; hasOpenSpec: boolean }) {
    if (!hasOpenSpec) {
        return (
            <span className="row-count row-count--no-openspec" title="No OpenSpec folder">
                <span aria-hidden="true">no OpenSpec</span>
                <span className="sr-only">No OpenSpec folder</span>
            </span>
        )
    }
    const label = countStatus(count, true)
    return (
        <span
            className={`row-count row-count--changes${count === 0 ? " row-count--zero" : ""}`}
            title={label}
        >
            <span className="row-count-figure" aria-hidden="true">
                <ChangeDocument width={11} height={11} />
                {count}
            </span>
            <span className="sr-only">{label}</span>
        </span>
    )
}

/// A top-level row's change count in words.
function countStatus(count: number, hasOpenSpec: boolean): string {
    return hasOpenSpec ? `${count} active change${count === 1 ? "" : "s"}` : "No OpenSpec folder"
}

/// A top-level row's pull-request count, beside its change count: the glyph
/// and the number to the eye, "n pull requests" to assistive technology and in
/// the tooltip. Nothing for a row with no pull request, so a repository
/// without any reads exactly as it did.
function PullRequestCount({ count }: { count: number }) {
    if (count === 0) { return null }
    const label = pullRequestCountLabel(count)
    return (
        <span className="row-count row-count--pull-requests" title={label}>
            <span className="row-count-figure" aria-hidden="true">
                <PullRequestGlyph width={11} height={11} />
                {count}
            </span>
            <span className="sr-only">{label}</span>
        </span>
    )
}

/// How many of a top-level row's pull requests have a failing build, before
/// its counts: the build mark's cross and the number, in the warn ink, so the
/// repository to look at is found without reading every row. Nothing while
/// none fails; passing and pending builds are not rolled up, since neither
/// asks for anything.
function FailingBuilds({ count }: { count: number }) {
    if (count === 0) { return null }
    const label = failingBuildsLabel(count)
    return (
        <span className="row-count row-count--failing" title={label}>
            <span className="row-count-figure" aria-hidden="true">
                <ChecksMark checks="failing" decorative />
                {count}
            </span>
            <span className="sr-only">{label}</span>
        </span>
    )
}

function failingBuildsLabel(count: number): string {
    return `${count} failing build${count === 1 ? "" : "s"}`
}

interface RepoNodeProps extends NodeProps {
    repo: RepoView & { kind: "repo" }
    /// The pull requests listed under this repository, from the tree's shared
    /// model: the same array until one of them changes.
    pullRequests: TreePullRequest[]
    /// Which worktree each pull request is linked to, for the branch groups.
    links: PullRequestLinks | null
    /// The tree's filter, where it narrows this repository's rows; `null`
    /// with no query, or when the repository's own name matched it.
    filter: string | null
    onOpenPullRequest: (address: PullRequestAddress) => void
}

/// Memoized: `repo` keeps its identity within a views generation, and across a
/// views read that did not change it (structural sharing in `useWorkspaces`);
/// `pullRequests` keeps its own across a provider refresh that did not change
/// this repository's rows, and `links` across an equal links read; `toggle`,
/// `onSelect` and `onOpenPullRequest` are stable. So a selection change in
/// App, or a refresh that changed another repository, skips this whole subtree
/// — the affected Rows re-render through their store subscription.
const RepoNode = memo(function RepoNode({
    repo,
    pullRequests,
    links,
    filter,
    favorites,
    toggleFavorite,
    onSelect,
    onOpenPullRequest,
}: RepoNodeProps) {
    const nodeId = repoId(repo.repoId)
    const label = repo.displayName ?? repo.name
    // Its rows, partitioned by branch (`branchGroups`): the changes in the
    // tree's favorite-first order, then each branch's pull requests.
    // Grouped from every row and narrowed afterwards, so a query removes
    // rows without moving the ones it keeps.
    const groups = useMemo(() => {
        const all = branchGroups(
            repo,
            partitionFavorites(repo.active, favorites, (lc) =>
                logicalChangeId(repo.repoId, lc.name),
            ),
            pullRequests,
            links,
        )
        return filter ? filterGroups(all, filter) : all
    }, [repo, favorites, pullRequests, links, filter])
    // The counts are of the rows listed, which a query narrows.
    const changeCount = filter
        ? groups.reduce((sum, group) => sum + group.changes.length, 0)
        : repo.active.length
    const pullRequestCount = filter
        ? groups.reduce((sum, group) => sum + group.pullRequests.length, 0)
        : pullRequests.length
    const shownPullRequests = filter ? groups.flatMap((group) => group.pullRequests) : pullRequests
    const failingCount = shownPullRequests.filter((pr) => pr.row.checks === "failing").length

    return (
        <div>
            <Row
                nodeId={nodeId}
                depth={0}
                grouping
                label={label}
                swatch={repo.color}
                head
                title={repo.mainWorktree}
                status={[
                    repo.dirty && "uncommitted changes",
                    repo.hasUncommittedSpecs && "uncommitted spec changes",
                    failingCount > 0 && failingBuildsLabel(failingCount),
                    countStatus(changeCount, repo.hasOpenSpec),
                    pullRequestCount > 0 && pullRequestCountLabel(pullRequestCount),
                ]
                    .filter(Boolean)
                    .join(", ")}
                meta={
                    <>
                        <RepoStatusDots
                            dirty={repo.dirty}
                            hasUncommittedSpecs={repo.hasUncommittedSpecs}
                            dirtyWorktrees={repo.dirtyWorktrees}
                        />
                        <FailingBuilds count={failingCount} />
                        <RowCount count={changeCount} hasOpenSpec={repo.hasOpenSpec} />
                        <PullRequestCount count={pullRequestCount} />
                    </>
                }
                onSelect={() =>
                    onSelect(nodeId, { kind: "repo", repoId: repo.repoId })
                }
            />
            {groups.map((group) => (
                    <BranchGroupRows
                        key={group.key}
                        group={group}
                        containerId={nodeId}
                        sayNotCheckedOut
                        defaultBranch={repo.defaultBranch}
                        color={repo.color}
                        onOpenPullRequest={onOpenPullRequest}
                    >
                        {group.merged ? (
                            <MergedRow
                                containerId={nodeId}
                                repoId={repo.repoId}
                                logical={group.changes[0]!}
                                pr={group.pullRequests[0]!}
                                branchLabel={group.label}
                                defaultBranch={repo.defaultBranch}
                                color={repo.color}
                                favorites={favorites}
                                toggleFavorite={toggleFavorite}
                                onOpen={onOpenPullRequest}
                            />
                        ) : (
                            group.changes.map((lc) => (
                                <LogicalChangeRow
                                    key={logicalChangeId(repo.repoId, lc.name)}
                                    repoId={repo.repoId}
                                    logical={lc}
                                    color={repo.color}
                                    favorites={favorites}
                                    toggleFavorite={toggleFavorite}
                                    onSelect={onSelect}
                                />
                            ))
                        )}
                    </BranchGroupRows>
            ))}
        </div>
    )
})

/// Keep branch names accessible while presenting rows directly below their repository.
function BranchGroupRows({
    group,
    containerId,
    sayNotCheckedOut,
    defaultBranch,
    color,
    onOpenPullRequest,
    children,
}: {
    group: BranchGroup
    containerId: string
    /// False under "Other repositories", where every group is by definition
    /// not checked out and the phrase would only repeat itself.
    sayNotCheckedOut: boolean
    /// The repository's default branch; null under "Other repositories",
    /// where it is not known.
    defaultBranch: string | null
    color: PaletteColor | null
    onOpenPullRequest: (address: PullRequestAddress) => void
    children?: ReactNode
}) {
    return (
        <div
            className={`tree-branch${group.merged ? " tree-branch--merged" : ""}`}
            role="group"
            aria-label={branchGroupName(group, sayNotCheckedOut)}
        >
            {children}
            {/* A merged group's pull request is in its one row (the child). */}
            {!group.merged && group.pullRequests.map((pr) => (
                <PullRequestRow
                    key={pullRequestRowId(containerId, pr)}
                    containerId={containerId}
                    pr={pr}
                    defaultBranch={defaultBranch}
                    color={color}
                    onOpen={onOpenPullRequest}
                />
            ))}
        </div>
    )
}

/// Line 2's leading edge on a pull-request row and on a merged row: the
/// number, the target when it is not the repository's default, the markers, a
/// "Review" tag on a row awaiting the viewer's review, the signal cells, and
/// last that row's author. `dimmed` de-emphasises them alone, for a merged row listed
/// from a stale snapshot, whose change status is not stale.
function PullRequestRowSignals({
    pr,
    defaultBranch,
    dimmed,
}: {
    pr: TreePullRequest
    defaultBranch: string | null
    dimmed?: boolean
}) {
    const { row } = pr
    const awaitingReview = pr.role === "reviewRequested"
    const author = awaitingReview ? authorLabel(pr) : null
    return (
        <span className={`row-pr-signals${dimmed ? " row-pr-signals--stale" : ""}`}>
            <span className="row-pr-number">#{row.id}</span>
            {showsTargetBranch(row, defaultBranch) && (
                <span className="row-pr-target" title={`Into ${row.destinationBranch}`}>
                    → {row.destinationBranch}
                </span>
            )}
            <PullRequestMarkers pr={row} />
            {awaitingReview && (
                <span className="row-pr-review-tag" title="Awaiting your review">
                    Review
                </span>
            )}
            <span className="row-pr-cells">
                <PullRequestSignalCells pr={row} checks={false} />
            </span>
            {/* Last, and the one cell that gives up width, so the cells
                before it keep their places from row to row. */}
            {author && (
                <span className="row-pr-author" title={`Opened by ${row.author}`}>
                    {author}
                </span>
            )}
        </span>
    )
}

/// A row's time, relative to now. An unknown time is `0`: a dash, and no
/// tooltip. Without that guard a row reading "—" reveals
/// `1970-01-01T00:00:00.000Z` on hover — the application stating a fabricated
/// date in exactly the confident tone it states real ones, which is the
/// failure the service's `Option<u64>` and the header's absent label both
/// exist to avoid.
///
/// A time within the last hour is set in a stronger ink, so what just moved
/// is found without reading every time in the column. The text ticks from
/// minutes to "1h ago" at the hour, which is the render that drops the ink.
function RowTime({ unixSeconds }: { unixSeconds: number }) {
    const text = useRelativeTime(unixSeconds)
    const recent = unixSeconds > 0 && Date.now() / 1000 - unixSeconds < RECENT_SECONDS
    return (
        <span
            className={`row-mtime${recent ? " row-mtime--recent" : ""}`}
            title={unixSeconds > 0 ? new Date(unixSeconds * 1000).toISOString() : undefined}
        >
            {unixSeconds > 0 ? text : NO_MTIME}
        </span>
    )
}

const RECENT_SECONDS = 60 * 60

interface PullRequestRowProps {
    /// The id of the top-level row this pull request is listed under.
    containerId: string
    pr: TreePullRequest
    /// The owning repository's default branch; a pull request into it leaves
    /// the target off line 2 (`showsTargetBranch`).
    defaultBranch: string | null
    /// The owning repository's palette colour, for the row's rail; none under
    /// "Other repositories".
    color: PaletteColor | null
    onOpen: (address: PullRequestAddress) => void
}

/// A pull request's row — a two-line LEAF at level 2, built on the same `Row`
/// as a change row. Line 1 is the pull-request glyph and the title; line 2 the
/// number, the branch it targets when that is not the repository's default,
/// the draft and conflict markers, a "Review" tag and the author on a row
/// awaiting the viewer's review, the signal cells the pull-request view's
/// header shares, and the updated time at the trailing edge. Cells that do not
/// fit wrap beneath the number; none is clipped.
///
/// A click, Enter or Space shows the pull request in the center pane, and the
/// new-window gesture opens its window, through `handlePullRequestClick`, the
/// one decision the header chip uses. Resting keyboard focus on the row opens
/// nothing (`followFocus={false}`). In the browser skin the title is also a
/// link to the pull request's SpecForge address, so middle-click, "Open in new
/// tab" and "Copy link" work; it is outside the Tab order, and it carries no
/// handler of its own, since its click bubbles to the row's, which prevents
/// the navigation it would otherwise make. On the desktop it stays plain text,
/// where the webview's own "Open Link" would reload the main window.
///
/// No star and no `TreeSelection`: the highlight comes back from the address.
///
/// Memoized: `pr` keeps its identity across a provider refresh that did not
/// change it (the tree's model is structurally shared), and every other prop
/// is a primitive or a stable callback.
/// A pull request's line 2 in words, for the row's accessible name.
function pullRequestStatus(pr: TreePullRequest, defaultBranch: string | null): string {
    const { row } = pr
    const parts = [`pull request ${row.id}`]
    if (showsTargetBranch(row, defaultBranch)) { parts.push(`into ${row.destinationBranch}`) }
    if (row.draft) { parts.push("draft") }
    if (row.conflicting) { parts.push("merge conflicts") }
    if (pr.role === "reviewRequested") {
        parts.push("awaiting your review")
        const author = authorLabel(pr)
        if (author) { parts.push(`by ${author}`) }
    }
    parts.push(row.review ? reviewCellTitle(row.review, "compact") : reviewCellTitle(null))
    if (row.checks) { parts.push(checksLabel(row.checks)) }
    if (row.openTasks > 0) { parts.push(`${row.openTasks} open task${row.openTasks === 1 ? "" : "s"}`) }
    if (row.unresolvedThreads > 0) { parts.push(conversationsLabel(row.unresolvedThreads)) }
    if (pr.stale) { parts.push("not refreshed") }
    return parts.filter(Boolean).join(", ")
}

/// A change's marks in words, for the row's accessible name: progress or
/// completion, and what its labels say.
function changeStatus(
    change: ChangeData,
    labels: { divergence?: DivergenceLabel | null; specState?: SpecCommitState; worktrees?: number },
): string {
    const parts: string[] = []
    if (allTasksDone(change)) {
        parts.push("complete")
    } else if (change.artifacts.tasks && change.totalTasks > 0) {
        parts.push(`${change.completedTasks} of ${change.totalTasks} tasks`)
    }
    if (labels.worktrees && labels.worktrees > 1) { parts.push(`${labels.worktrees} worktrees`) }
    if (labels.divergence) { parts.push(DIVERGENCE_TITLES[labels.divergence]) }
    if (labels.specState && labels.specState !== "committed") {
        parts.push(SPEC_STATE_TITLES[labels.specState])
    }
    return parts.join(", ")
}

/// What ends a pull-request row's line 1: the Updated badge, then the build
/// mark, which is last so the builds of a column of rows sit on one edge.
/// Passing and pending checks draw no mark: the row's wash says it
/// (`checksWash`), so a mark on this edge always asks for something. `null`
/// with nothing to show, so the row keeps no empty cell.
function pullRequestLineMeta(pr: TreePullRequest): ReactNode {
    const mark = marksBuild(pr.row.checks) ? pr.row.checks : null
    if (!pr.update && !mark) { return null }
    return (
        <>
            {pr.update && <PullRequestUpdateBadge reason={pr.update} />}
            {mark && <ChecksMark checks={mark} />}
        </>
    )
}

const PullRequestRow = memo(function PullRequestRow({
    containerId,
    pr,
    defaultBranch,
    color,
    onOpen,
}: PullRequestRowProps) {
    const { row } = pr
    const address = pullRequestAddressFor(pr.provider, row)

    const detail = (
        <>
            <PullRequestRowSignals pr={pr} defaultBranch={defaultBranch} />
            <span className="row-meta">
                <RowTime unixSeconds={row.updatedAtUnix} />
            </span>
        </>
    )

    return (
        <Row
            nodeId={pullRequestRowId(containerId, pr)}
            depth={1}
            label={
                address && isWeb() ? (
                    <a className="row-link" href={encodeAddress(address)} tabIndex={-1}>
                        {row.title}
                    </a>
                ) : (
                    row.title
                )
            }
            glyph={<PullRequestGlyph width={13} height={13} />}
            meta={pullRequestLineMeta(pr)}
            checksWash={checksWash(pr.row.checks)}
            title={pullRequestRowTitle(pr)}
            status={pullRequestStatus(pr, defaultBranch)}
            primarySwatch={color}
            detail={detail}
            followFocus={false}
            stale={pr.stale}
            inert={!address}
            onSelect={
                address
                    ? (event) =>
                          handlePullRequestClick(event, address, row.title, {
                              navigate: onOpen,
                              openWindow: openPullRequestWindow,
                          })
                    : undefined
            }
        />
    )
})

interface LogicalChangeRowProps {
    repoId: string
    logical: LogicalChange
    /// The owning repo's palette colour, drawn as the row's rail so a change
    /// reads as belonging to its workspace.
    color: PaletteColor | null
    favorites: Set<string>
    toggleFavorite: (id: string) => void
    onSelect: (nodeId: string, selection: TreeSelection, options?: SelectOptions) => void
}

/// The sole row for a git logical change — a LEAF, whatever its rendered
/// instance count (`spec-browser`: *Workspace Tree Hierarchy*).
///
/// One line or two (*Two-Line Change-Row Layout*): the proposal title, then
/// progress and the time at the trailing edge — of line 1 when the row has
/// nothing to flag, of line 2 when it has. The row names no branch: it
/// sits in the branch group of its default instance's worktree. A change living in several worktrees is
/// not a disclosure parent with a row per instance — it is this same row, in
/// that one group, carrying an instance-count chip on line 2's leading edge,
/// and the instance to read is chosen in the change header (*Instance Switcher
/// in the Change Header*).
///
/// Memoized: `logical` keeps its identity across a views read that did not
/// change it (`useWorkspaces` shares the reply's structure with the views it
/// holds), and every other prop is a primitive, tree state or a stable
/// callback, so a refresh that changed one change renders that change's row
/// alone (`spec-browser`: *Unchanged Workspace Views Keep Their Rows*).
const LogicalChangeRow = memo(function LogicalChangeRow({
    repoId: rid,
    logical,
    color,
    favorites,
    toggleFavorite,
    onSelect,
}: LogicalChangeRowProps) {
    const nodeId = logicalChangeId(rid, logical.name)
    // The favorite keys on the lc-level id, so the star follows the change
    // across a worktree being added or removed.
    const favorite: RowFavorite = {
        active: favorites.has(nodeId),
        onToggle: () => toggleFavorite(nodeId),
    }

    // Everything the row SAYS about the change is the default instance's —
    // the same instance a click on the row opens (`changeNavigation.ts`), so
    // the row cannot describe one copy while opening another.
    const instance = defaultInstanceFor(logical.instances)
    if (!instance) { return null }
    const count = logical.instances.length
    const isMulti = count > 1
    const complete = allTasksDone(instance.change)

    // Trailing status, the same on every change row and in the same order:
    // the task meter, full once the change is complete, then the time, which
    // ends the line.
    const status = <ChangeStatusCells instance={instance} />
    // What is worth a line of its own, on line 2's leading edge: the instance
    // count, or a singleton's divergence label, and an uncommitted spec state.
    // Divergence is a property of an INSTANCE, so a row naming several names
    // none of them: it is shown per instance in the change header's switcher
    // instead (`spec-browser`: *Per-Instance Divergence Label*).
    const divergence = isMulti ? null : instance.divergence
    // A single-instance row with nothing to flag has no line 2: its progress
    // and its time end line 1.
    const twoLine =
        isMulti || divergence != null || instance.specCommitState !== "committed"
    const detail = twoLine ? (
        <>
            {/* The instance-count chip, in the outlined-chip treatment of
                an identifier but UNTINTED and naming no branch: the
                instances' branches are named in the change header's
                switcher. The class list is built by the shared helper, not
                spelled out here, so the detail pane's chip cannot drift
                from this one — see `identChipClass`. */}
            {isMulti && (
                <span className={identChipClass(null, "row-worktree")}>
                    {count} worktrees
                </span>
            )}
            {divergence && <DivergenceChip label={divergence} />}
            <SpecStateChip state={instance.specCommitState} />
            <span className="row-meta">{status}</span>
        </>
    ) : undefined

    return (
        <Row
            nodeId={nodeId}
            depth={1}
            label={stripInlineMarkdown(instance.change.title ?? logical.name)}
            title={instance.change.title ? logical.name : undefined}
            glyph={<ChangeDocument width={13} height={13} />}
            change
            primarySwatch={color}
            complete={complete}
            meta={twoLine ? undefined : status}
            detail={detail}
            favorite={favorite}
            status={changeStatus(instance.change, {
                divergence,
                specState: instance.specCommitState,
                worktrees: count,
            })}
            onSelect={(e) =>
                onSelect(
                    nodeId,
                    {
                        kind: "change",
                        container: { kind: "repo", repoId: rid },
                        changeName: logical.name,
                    },
                    { reader: isNewWindowModifier(e) },
                )
            }
        />
    )
})

interface MergedRowProps {
    /// The id of the repository row the pair is listed under.
    containerId: string
    repoId: string
    logical: LogicalChange
    pr: TreePullRequest
    /// The pair's branch group label, which the row's tooltip names in place
    /// of the heading the group no longer shows.
    branchLabel: string
    defaultBranch: string | null
    color: PaletteColor | null
    favorites: Set<string>
    toggleFavorite: (id: string) => void
    onOpen: (address: PullRequestAddress) => void
}

/// One row for one piece of work: a change and the pull request that carries
/// it, where they are the only rows of their branch group
/// (`BranchGroup.merged`; `spec-browser`: *Merged Change and Pull-Request
/// Row*). It takes the place of the heading, the change row and the
/// pull-request row.
///
/// It is the pull request's row first. Line 1 is the glyph and the pull
/// request's title; a click, Enter or Space opens the pull request, the
/// new-window gesture its window, and resting focus opens nothing — all as on
/// `PullRequestRow`. The change is reached from the pull-request view's
/// header. Line 2 leads with the pull request's signals and trails with the
/// change's status: the divergence label and the spec-state label, then
/// the task meter and, last, the time of whichever of the
/// two moved last.
///
/// From the change it keeps what is the change's alone: the completion rail,
/// the favorite toggle (keyed on the change, so a star survives the pull
/// request coming and going), and its node id as an alias, so the row is the
/// selected one whether the address names the pull request or the change.
const MergedRow = memo(function MergedRow({
    containerId,
    repoId: rid,
    logical,
    pr,
    branchLabel,
    defaultBranch,
    color,
    favorites,
    toggleFavorite,
    onOpen,
}: MergedRowProps) {
    const changeId = logicalChangeId(rid, logical.name)
    const instance = defaultInstanceFor(logical.instances)
    const { row } = pr
    const address = pullRequestAddressFor(pr.provider, row)
    // `branchGroups` merges only a change that has an instance and a pull
    // request that has an address.
    if (!instance || !address) { return null }
    const favorite: RowFavorite = {
        active: favorites.has(changeId),
        onToggle: () => toggleFavorite(changeId),
    }
    const complete = allTasksDone(instance.change)

    const detail = (
        <>
            <PullRequestRowSignals pr={pr} defaultBranch={defaultBranch} dimmed={pr.stale} />
            <span className="row-meta">
                {instance.divergence && <DivergenceChip label={instance.divergence} />}
                <SpecStateChip state={instance.specCommitState} />
                <ChangeStatusCells
                    instance={instance}
                    unixSeconds={Math.max(instance.modifiedAt, row.updatedAtUnix)}
                />
            </span>
        </>
    )

    return (
        <Row
            nodeId={pullRequestRowId(containerId, pr)}
            aliasId={changeId}
            depth={1}
            label={
                isWeb() ? (
                    <a className="row-link" href={encodeAddress(address)} tabIndex={-1}>
                        {row.title}
                    </a>
                ) : (
                    row.title
                )
            }
            glyph={<PullRequestGlyph width={13} height={13} />}
            meta={pullRequestLineMeta(pr)}
            checksWash={checksWash(pr.row.checks)}
            title={mergedRowTitle(pr, branchLabel, logical.name)}
            status={[
                pullRequestStatus(pr, defaultBranch),
                `change ${logical.name}`,
                changeStatus(instance.change, {
                    divergence: instance.divergence,
                    specState: instance.specCommitState,
                }),
            ]
                .filter(Boolean)
                .join(", ")}
            primarySwatch={color}
            complete={complete}
            detail={detail}
            followFocus={false}
            favorite={favorite}
            onSelect={(event) =>
                handlePullRequestClick(event, address, row.title, {
                    navigate: onOpen,
                    openWindow: openPullRequestWindow,
                })
            }
        />
    )
})

/// An instance with no recorded modification time. `ChangeInstance.modifiedAt`
/// uses 0 rather than a null for "unknown", so the em dash is this surface's own
/// answer to that — the Dashboard renders nothing and the identity header omits
/// its label entirely, which is why the shared formatter leaves the unknown case
/// to its callers instead of picking one presentation for all three.
const NO_MTIME = "—"

/// Per-instance commit-state chip. Rendered only when this worktree's copy of
/// the change is uncommitted; a committed instance shows nothing, to keep the
/// row quiet in the common case.
function SpecStateChip({ state }: { state: SpecCommitState }) {
    if (state === "committed") { return null }
    const text = state === "untracked" ? "untracked" : "modified"
    return (
        <span className="row-spec-state" title={SPEC_STATE_TITLES[state]}>
            {text}
        </span>
    )
}

/// What the one-word spec-state label means, for its tooltip and the row's
/// accessible name.
const SPEC_STATE_TITLES: Record<Exclude<SpecCommitState, "committed">, string> = {
    untracked: "spec files not yet committed",
    modified: "uncommitted spec changes",
}

/// The same for the divergence label.
const DIVERGENCE_TITLES: Record<DivergenceLabel, string> = {
    diverged: "differs from the default branch's copy",
    staleVsArchived: "already archived on the default branch",
}

/// A change's trailing status: its task meter, full and in the done green once
/// every task is done, then the time, which is always
/// the last cell so the times of a column of rows end on one edge.
function ChangeStatusCells({
    instance,
    unixSeconds = instance.modifiedAt,
}: {
    instance: ChangeInstance
    unixSeconds?: number
}) {
    const { change } = instance
    return (
        <>
            {change.artifacts.tasks && change.totalTasks > 0 && (
                <TaskProgress completed={change.completedTasks} total={change.totalTasks} />
            )}
            <RowTime unixSeconds={unixSeconds} />
        </>
    )
}

/// Repo-node working-tree rollup. Two distinct signals, told apart by shape as
/// well as ink: a muted ring when any worktree is dirty, and a filled warn dot
/// when that dirt includes uncommitted *specs* — so "a dirty source file"
/// reads differently from "an uncommitted spec". Both are suppressed when the
/// repo is clean.
function RepoStatusDots({
    dirty,
    hasUncommittedSpecs,
    dirtyWorktrees,
}: {
    dirty: boolean
    hasUncommittedSpecs: boolean
    dirtyWorktrees: string[]
}) {
    if (!dirty && !hasUncommittedSpecs) { return null }
    const dirtyTitle =
        dirtyWorktrees.length > 0
            ? `Uncommitted changes in:\n${dirtyWorktrees.join("\n")}`
            : "Uncommitted changes"
    return (
        <>
            {dirty && (
                <span
                    className="row-dirt row-dirt--worktree"
                    title={dirtyTitle}
                    role="img"
                    aria-label="Uncommitted changes"
                />
            )}
            {hasUncommittedSpecs && (
                <span
                    className="row-dirt row-dirt--specs"
                    title="Uncommitted spec changes"
                    role="img"
                    aria-label="Uncommitted spec changes"
                />
            )}
        </>
    )
}

// -------------------------------------------------------------------------
// Unregistered repositories + the provider notices
// -------------------------------------------------------------------------

interface OtherRepositoryNodeProps {
    repository: OtherRepository
    onOpenPullRequest: (address: PullRequestAddress) => void
    /// Reports a hide's outcome to the tree, which says it beneath itself:
    /// this node is gone the moment a hide succeeds.
    onHideResult: (result: HideResult) => void
}

/// The outcome of hiding an unregistered repository, shown beneath the tree
/// until it is undone or dismissed.
export interface HideResult {
    /// The setting's key for the repository: `provider/owner/repo`.
    key: string
    /// `owner/repo on Provider`, as the notice names it.
    name: string
    outcome: "hidden" | "failed" | "restoreFailed"
}

/// One unregistered repository under "Other repositories": a top-level row
/// named `owner/repo`, with its provider and its pull-request count, and
/// beneath it its pull requests grouped by head branch. There is nothing
/// local to open, so a click or Enter does nothing and it is never selected.
///
/// Memoized: `repository` keeps its identity across a provider refresh that
/// did not change it (the tree's model is structurally shared).
const OtherRepositoryNode = memo(function OtherRepositoryNode({
    repository,
    onOpenPullRequest,
    onHideResult,
}: OtherRepositoryNodeProps) {
    const nodeId = repository.id
    const provider = PROVIDER_NAMES[repository.provider]
    const hideable = repository.name !== UNKNOWN_REPOSITORY
    const [saving, setSaving] = useState(false)
    async function hide() {
        const key = `${repository.provider}/${repository.name}`
        const name = `${repository.name} on ${provider}`
        setSaving(true)
        try {
            await setPullRequestRepositoryVisibility(key, false)
            onHideResult({ key, name, outcome: "hidden" })
        } catch {
            onHideResult({ key, name, outcome: "failed" })
        } finally {
            setSaving(false)
        }
    }

    return (
        <div>
            <Row
                nodeId={nodeId}
                depth={0}
                grouping
                label={repository.name}
                glyph={
                    repository.provider === "github" ? (
                        <GitHubMark width={14} height={14} />
                    ) : (
                        <BitbucketMark width={14} height={14} />
                    )
                }
                title={`${repository.name} on ${provider}, not a registered repository`}
                status={[provider, pullRequestCountLabel(repository.count)].join(", ")}
                keyShortcuts={hideable ? "Delete Backspace" : undefined}
                meta={
                    <>
                        <span className="row-provider">{provider}</span>
                        <PullRequestCount count={repository.count} />
                        {hideable && (
                            <button
                                type="button"
                                className="row-hide-repository"
                                tabIndex={-1}
                                disabled={saving}
                                aria-label={`Hide ${repository.name} on ${provider}`}
                                title="Hide and stop fetching pull requests (Delete). Undo beneath the tree, or restore in Settings → Integrations."
                                onMouseDown={event => event.preventDefault()}
                                onClick={event => {
                                    event.stopPropagation()
                                    void hide()
                                }}
                            >
                                Hide
                            </button>
                        )}
                    </>
                }
            />
            {repository.groups.map((group) => (
                    <BranchGroupRows
                        key={group.key}
                        group={group}
                        containerId={nodeId}
                        sayNotCheckedOut={false}
                        defaultBranch={null}
                        color={null}
                        onOpenPullRequest={onOpenPullRequest}
                    />
                ))}
        </div>
    )
})

/// What became of hiding an unregistered repository, beneath the tree and
/// outside it. A hide takes effect on one key press and removes the row it
/// was made from, so this is where it is undone; a failure is reported here
/// for the same reason, as an alert.
function HideNotice({
    result,
    onUndo,
    onDismiss,
}: {
    result: HideResult | null
    onUndo: () => void
    onDismiss: () => void
}) {
    const failed = result != null && result.outcome !== "hidden"
    const controls = result && (
        <>
            {result.outcome !== "failed" && (
                <button type="button" className="tree-notice-action" onClick={onUndo}>
                    {result.outcome === "hidden" ? "Undo" : "Try again"}
                </button>
            )}
            <button type="button" className="tree-notice-action" onClick={onDismiss}>
                Dismiss
            </button>
        </>
    )
    // Both regions stay mounted and empty, and the words are put into one of
    // them: a live region that arrives already holding its text is often not
    // announced, and neither is one whose role changes under it.
    return (
        <div className={`tree-hide-notice${result ? "" : " tree-hide-notice--empty"}`}>
            <div className="tree-hide-line" role="status">
                {result && !failed && (
                    <>
                        <span>{HIDE_NOTICE_TEXT[result.outcome](result.name)}</span>
                        {controls}
                    </>
                )}
            </div>
            <div className="tree-hide-line" role="alert">
                {result && failed && (
                    <>
                        <span>{HIDE_NOTICE_TEXT[result.outcome](result.name)}</span>
                        {controls}
                    </>
                )}
            </div>
        </div>
    )
}

const HIDE_NOTICE_TEXT: Record<HideResult["outcome"], (name: string) => string> = {
    hidden: (name) => `Hid ${name}.`,
    failed: (name) => `Could not hide ${name}.`,
    restoreFailed: (name) => `Could not show ${name} again.`,
}

/// What the providers have to say, beneath the tree and outside it: at most
/// one quiet line per condition, per provider (`treeNotices`), and nothing at
/// all while there is nothing to say. A credentials line carries the control
/// that opens Settings › Integrations, where the credential is entered.
function TreeNotices({
    notices,
    onOpenSettings,
}: {
    notices: TreeNotice[]
    onOpenSettings: () => void
}) {
    if (notices.length === 0) { return null }
    return (
        <ul className="tree-notices" aria-label="Pull requests">
            {notices.map((notice) => (
                <li
                    key={notice.key}
                    // The kind is a hook for tests and themes; no rule
                    // of the base sheet reads it.
                    className={`tree-notice tree-notice--${notice.kind}`}
                    title={notice.title ?? undefined}
                >
                    <span>{notice.text}</span>
                    {notice.opensSettings && (
                        <button
                            type="button"
                            className="tree-notice-action"
                            onClick={onOpenSettings}
                        >
                            Open Settings
                        </button>
                    )}
                </li>
            ))}
        </ul>
    )
}

// -------------------------------------------------------------------------
// Flat (non-git) workspace + its change rows
// -------------------------------------------------------------------------

interface FlatWorkspaceNodeProps extends NodeProps {
    workspace: WorkspaceFolder
    changes: ChangeData[]
    displayName: string | null
    color: PaletteColor | null
    hasOpenSpec: boolean
    /// The tree's filter, where it narrows this workspace's rows.
    filter: string | null
}

/// Memoized for the same reason as RepoNode.
const FlatWorkspaceNode = memo(function FlatWorkspaceNode({
    workspace,
    changes: allChanges,
    displayName,
    color,
    hasOpenSpec,
    filter,
    favorites,
    toggleFavorite,
    onSelect,
}: FlatWorkspaceNodeProps) {
    const nodeId = flatWorkspaceId(workspace.uri)
    const changes = useMemo(
        () =>
            filter
                ? allChanges.filter((change) => changeMatches(change.changeId, change, filter))
                : allChanges,
        [allChanges, filter],
    )
    const isEmpty = changes.length === 0
    const label = displayName ?? workspace.name

    return (
        <div>
            <Row
                nodeId={nodeId}
                depth={0}
                grouping
                label={label}
                swatch={color}
                head
                title={workspace.uri}
                status={countStatus(changes.length, hasOpenSpec)}
                meta={<RowCount count={changes.length} hasOpenSpec={hasOpenSpec} />}
                onSelect={() =>
                    onSelect(nodeId, {
                        kind: "workspace",
                        workspaceUri: workspace.uri,
                    })
                }
            />
            {!isEmpty && (
                <div role="group">
                    {partitionFavorites(changes, favorites, (change) =>
                        changeRowId(nodeId, change.changeId),
                    ).map((change) => (
                        <FlatChangeNode
                            key={changeRowId(nodeId, change.changeId)}
                            containerId={nodeId}
                            workspaceUri={workspace.uri}
                            change={change}
                            color={color}
                            favorites={favorites}
                            toggleFavorite={toggleFavorite}
                            onSelect={onSelect}
                        />
                    ))}
                </div>
            )}
        </div>
    )
})

interface FlatChangeNodeProps {
    containerId: string
    workspaceUri: string
    change: ChangeData
    /// Owning workspace's palette colour — the row's rail, matching the git
    /// change row's treatment.
    color: PaletteColor | null
    favorites: Set<string>
    toggleFavorite: (id: string) => void
    onSelect: (nodeId: string, selection: TreeSelection, options?: SelectOptions) => void
}

/// A flat-workspace change row — a LEAF, like its git counterpart. Line 2
/// carries the change's own identifier where a git row carries worktree
/// identity, and the full task meter, once complete, where a git row carries
/// its status cluster
/// (*Two-Line Change-Row Layout*).
///
/// Memoized for the same reason as `LogicalChangeRow`.
const FlatChangeNode = memo(function FlatChangeNode({
    containerId,
    workspaceUri,
    change,
    color,
    favorites,
    toggleFavorite,
    onSelect,
}: FlatChangeNodeProps) {
    const nodeId = changeRowId(containerId, change.changeId)
    const isCompleted = allTasksDone(change)
    // The flat change-row id doubles as the favorite key — already
    // position-independent (workspace uri + change id).
    const favorite: RowFavorite = {
        active: favorites.has(nodeId),
        onToggle: () => toggleFavorite(nodeId),
    }

    const label = change.title
        ? stripInlineMarkdown(change.title)
        : change.changeId

    return (
        <Row
            nodeId={nodeId}
            depth={1}
            label={label}
            glyph={<ChangeDocument width={13} height={13} />}
            change
            primarySwatch={color}
            complete={isCompleted}
            favorite={favorite}
            status={`change ${change.changeId}${isCompleted ? ", complete" : ""}`}
            detail={
                <>
                    <span className="row-changeid" title={change.changeId}>
                        {change.changeId}
                    </span>
                    {isCompleted && (
                        <span className="row-meta">
                            <TaskProgress completed={change.completedTasks} total={change.totalTasks} />
                        </span>
                    )}
                </>
            }
            onSelect={(e) =>
                onSelect(
                    nodeId,
                    {
                        kind: "change",
                        container: { kind: "flat", workspaceUri },
                        changeName: change.changeId,
                    },
                    { reader: isNewWindowModifier(e) },
                )
            }
        />
    )
})
