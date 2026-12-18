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
import type { PullRequestSnapshot } from "../pullRequestSnapshot"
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
import { changeRowId, flatWorkspaceId, logicalChangeId, repoId } from "../treeNodeIds"
import { EmptyState } from "./EmptyState"
import { PullRequestMarkers, PullRequestSignalCells } from "./PullRequestSignals"
import { PullRequestUpdateBadge } from "./PullRequestUpdateBadge"
import { RelativeTime } from "./RelativeTime"
import {
    ChevronDown,
    ChevronRight,
    CompletionMark,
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
/// pull request opens its top-level row (a TRANSIENT overlay above the
/// session's own disclosure state, and with nothing persisted there is nothing
/// it could write) and marks its row selected via the existing
/// `selectedNodeId` prop, which the caller already updates in the same pass.
/// One entry point rather than an effect that reacts to view/selection changes
/// (`view-routing`: *Navigation Reveal Is Transient*).
export interface WorkspaceTreeHandle {
    /// Open every id in `path` — `[containerId, changeRowId]` for an artifact
    /// address, `[containerId, pullRequestRowId]` for a pull request's,
    /// `[containerId]` for a files address (see
    /// `src/routing/nodeId.ts`'s `addressToNodePath`, the only intended
    /// producer of this array; it is built by construction from the same
    /// compositional id helpers this file renders with, never by splitting a
    /// single leaf id string — A2: those ids embed absolute filesystem
    /// paths, so a "/"-split ancestor can equal an unrelated real node's id
    /// whenever one registered path is a directory prefix of another, e.g.
    /// this very repo's own `.claude/worktrees/<name>` layout). Once the
    /// path's rows exist in the DOM, the leaf is focused and scrolled into
    /// view via the same `focusRow` keyboard nav already uses. `null`/empty
    /// clears the transient reveal — nothing is force-opened, and a row the
    /// reveal had opened falls back to the disclosure state it had.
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

/// Whether a row has a disclosure to drive at all. A change row is a leaf and
/// an empty top-level row renders as one, so neither exposes `aria-expanded`.
function isDisclosure(row: HTMLElement): boolean {
    return row.getAttribute("aria-expanded") !== null
}

/// Expansion toggles reuse the chevron's own click handler so the keyboard
/// path shares the exact pointer contract.
function clickChevron(row: HTMLElement) {
    row.querySelector<HTMLElement>(
        ":scope > .chevron:not(.chevron-spacer)",
    )?.click()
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
    // Top-level rows open by default; a row the user closes stays closed for
    // the rest of the SESSION and is never persisted (design D6 —
    // `spec-browser`: *Workspace Tree Hierarchy*, "no disclosure state of any
    // kind survives a restart, and the tree performs no settings write on a
    // toggle"). The `collapsedTreeNodeIds`/`expandedTreeNodeIds` settings
    // fields are left in place, unread, so an older settings file still parses.
    const [closed, setClosed] = useState<Set<string>>(new Set())
    // Favorited changes, keyed by position-independent change identity
    // (`logicalChangeId` for repo-group changes, the flat change-row id for
    // flat-workspace changes), so a favorite survives a change gaining or
    // losing a worktree (*Favorite Identity and Persistence*).
    const [favorites, setFavorites] = useState<Set<string>>(new Set())
    // Mirror for reads outside render (same pattern as `forcedOpenRef`).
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

    // Transient reveal overlay — see `WorkspaceTreeHandle`. Deliberately its
    // own `useState`, never folded into `closed`: a reveal must be able to
    // open a row the user closed without becoming that user's choice.
    const [forcedOpen, setForcedOpen] = useState<Set<string>>(new Set())
    // Mirrors `forcedOpen` for `toggle` (a `useCallback` with an empty
    // dependency array, so it can't close over the state value itself
    // without going stale) to read synchronously — same "ref updated inline
    // during render" pattern `onSelectRef` already uses below.
    const forcedOpenRef = useRef(forcedOpen)
    forcedOpenRef.current = forcedOpen
    // The leaf id from the most recent `reveal()` call, to focus + scroll
    // into view once its row exists in the DOM (E3) — cleared once used, so
    // a LATER, unrelated `forcedOpen` change (e.g. `toggle` closing a
    // revealed node, see below) doesn't re-trigger it.
    const revealTargetRef = useRef<string | null>(null)
    useImperativeHandle(
        ref,
        () => ({
            reveal: (path) => {
                setForcedOpen(path && path.length > 0 ? new Set(path) : new Set())
                revealTargetRef.current = path && path.length > 0 ? path[path.length - 1]! : null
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
    const chainRef = useRef<string[]>([])
    const focusInsideRef = useRef(false)
    const followTimerRef = useRef<number | null>(null)
    // Input-modality gates for follow-focus: the spec scopes it to KEYBOARD
    // focus, but rows are click-focusable too (tabIndex=-1), so a chevron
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

    // E3: focus + scroll the revealed leaf into view once its row actually
    // exists in the DOM — `forcedOpen` changing is exactly that signal (React
    // commits the newly-open top-level row's DOM before running this effect).
    // Reuses `focusRow` (the same function keyboard nav already calls) rather
    // than adding a second `scrollIntoView` path.
    useEffect(() => {
        const targetId = revealTargetRef.current
        if (!targetId) { return }
        revealTargetRef.current = null
        const tree = treeRef.current
        if (!tree) { return }
        focusRow(rowById(visibleRows(tree), targetId))
    }, [forcedOpen])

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
        // opens it as a click would. Top-level rows are disclosure-first and
        // never start the timer, and neither does a pull-request row, whose
        // opening is a budgeted provider read (`Row`'s `followFocus`);
        // pointer-induced focus (mousedown precedes focusin) and the roving
        // effect's programmatic restore are excluded so a chevron click or a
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
        // mirrors `clickChevron`.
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
                e.preventDefault()
                const state = row.getAttribute("aria-expanded")
                if (state === "false") {
                    clickChevron(row)
                } else if (state === "true") {
                    const next = rows[index + 1]
                    if (next && rowLevel(next) === rowLevel(row) + 1) {
                        focusRow(next)
                    }
                }
                break
            }
            case "ArrowLeft": {
                e.preventDefault()
                if (row.getAttribute("aria-expanded") === "true") {
                    clickChevron(row)
                } else {
                    // A change row, or a closed/leaf top-level row: jump to
                    // the row's top-level row, and do not move when there is
                    // none above it.
                    for (let i = index - 1; i >= 0; i--) {
                        if (rowLevel(rows[i]!) < rowLevel(row)) {
                            focusRow(rows[i])
                            break
                        }
                    }
                }
                break
            }
            case "Enter":
            case " ": {
                e.preventDefault()
                clearFollowTimer()
                // A top-level row WITH rows beneath it toggles, exactly as its
                // chevron click does. An EMPTY top-level row has no
                // disclosure, so it selects and opens the workspace file
                // browser, as a click on it does. A change row navigates, and
                // a pull-request row opens its pull request.
                if (row.dataset.grouping === "true" && isDisclosure(row)) {
                    clickChevron(row)
                } else {
                    row.click()
                }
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
    // top-level row — and if focus was lost to the body because the focused
    // element vanished, restore it.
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
        if (!current) {
            for (let i = chainRef.current.length - 1; i >= 0 && !current; i--) {
                current = rowById(rows, chainRef.current[i]!)
            }
            current ??= rows[0]!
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
        focusedIdRef.current = current.dataset.nodeId ?? null
    })

    // Hydrate the favorites. Disclosure state is deliberately NOT hydrated:
    // it does not survive a restart at all (design D6), so the tree is
    // interactive from its first paint with every top-level row open.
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

    // A1: a forced-open row's chevron must unambiguously mean "close it".
    // The row is rendered open *because* reveal is overriding whatever the
    // session's own `closed` set says (that override is exactly WHY reveal
    // exists: the common case is a row the user had closed), so toggling
    // `closed` alone could leave it computing "open" once the reveal clears —
    // the chevron would look dead. Closing explicitly, and dropping the
    // reveal for just this one id, makes the chevron respond immediately.
    const toggle = useCallback((id: string) => {
        if (forcedOpenRef.current.has(id)) {
            setForcedOpen((prev) => {
                if (!prev.has(id)) { return prev }
                const next = new Set(prev)
                next.delete(id)
                return next
            })
            setClosed((prev) => (prev.has(id) ? prev : new Set(prev).add(id)))
            return
        }
        setClosed((prev) => {
            const next = new Set(prev)
            if (next.has(id)) { next.delete(id) }
            else { next.add(id) }
            return next
        })
    }, [])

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

    const otherRepositories = pullRequestModel.other
    // The tree element exists only while it has a row: an empty `role="tree"`
    // is a widget with nothing to focus. With no workspace registered the
    // empty state still says so, and the unregistered repositories' pull
    // requests follow it when there are any.
    const hasRows = views.length > 0 || otherRepositories.length > 0

    return (
        <SelectionContext.Provider value={storeRef.current}>
            {views.length === 0 && (
                <EmptyState
                    title="No workspaces registered"
                    body="Add an OpenSpec workspace or a git repository from settings."
                />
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
                    {views.map((view) =>
                        view.kind === "repo" ? (
                            <RepoNode
                                key={repoId(view.repoId)}
                                repo={view}
                                pullRequests={
                                    pullRequestsByRepo.get(view.repoId) ?? NO_PULL_REQUESTS
                                }
                                links={links}
                                closed={closed}
                                forcedOpen={forcedOpen}
                                favorites={favorites}
                                toggleFavorite={toggleFavorite}
                                toggle={toggle}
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
                                closed={closed}
                                forcedOpen={forcedOpen}
                                favorites={favorites}
                                toggleFavorite={toggleFavorite}
                                toggle={toggle}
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
                                    closed={closed}
                                    forcedOpen={forcedOpen}
                                    toggle={toggle}
                                    onOpenPullRequest={stableOnOpenPullRequest}
                                />
                            ))}
                        </div>
                    )}
                </div>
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
    /// 0 for a top-level row, 1 for a change or pull-request row. Drives the
    /// indent and `aria-level` (1 and 2 — the tree has no other depths).
    depth: number
    isLeaf?: boolean
    isExpanded?: boolean
    /// Disclosure-first row (a repo group, a non-git workspace or an
    /// unregistered repository): Enter and Space toggle expansion instead of
    /// selecting, and follow-focus never opens it in the detail pane —
    /// mirroring the pointer contract, where clicking it changes no content
    /// beyond opening the file browser.
    grouping?: boolean
    label: ReactNode
    meta?: ReactNode
    /// Optional second line rendered beneath the label as part of the same
    /// selectable row. When present the row becomes a two-line row (see the
    /// *Two-Line Change-Row Layout* spec): line 1 is the label, line 2 is
    /// this `detail` node (a change's status, or a pull request's number,
    /// target and signals). The chevron/swatch stay in the leading gutter;
    /// selection + hover span both lines because both live inside one
    /// `.tree-row`.
    detail?: ReactNode
    /// A glyph leading line 1 of a two-line row, before the label: what tells
    /// a pull-request row from the change rows around it. Line 2 is indented
    /// to the label, so the glyph hangs beside both lines. Decorative: hidden
    /// from assistive technology.
    glyph?: ReactNode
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
    /// Palette colour dot rendered at the start of the primary line (line 1),
    /// only on two-line rows. Ties a change to its workspace's identity colour
    /// so the change name — not the branch chip — anchors the eye.
    primarySwatch?: PaletteColor | null
    onToggle?: () => void
    onSelect?: (event: ReactMouseEvent) => void
    /// Workspace identity glyph rendered as an 8px filled circle between
    /// chevron and label. Top-level rows only — change rows pass nothing.
    /// `null` / undefined = no swatch, label slots in directly after the
    /// chevron.
    swatch?: PaletteColor | null
    /// Optional `title` attribute for the row — used to surface the path on
    /// renamed top-level rows so they remain disambiguatable.
    title?: string
    /// Marks a completed two-line change row: its inline-start rail switches
    /// from the workspace-colour rail to the --ok completion rail (mutually
    /// exclusive with the swatch rail). No effect on single-line rows, which
    /// carry no rail. Selection still overrides the rail to --accent.
    complete?: boolean
    /// Favorite-toggle wiring — change rows only. Renders the star button in
    /// a reserved slot at the primary line's extreme trailing edge, after any
    /// meta (*Change-Row Favorite Toggle*).
    favorite?: RowFavorite
    /// A second node id this row is selected under and found by: a merged
    /// row's change id, beside the pull-request id it is keyed on, so the row
    /// is highlighted whichever of the two the address names.
    aliasId?: string
}

function Row({
    nodeId,
    depth,
    isLeaf,
    isExpanded,
    grouping,
    label,
    meta,
    detail,
    glyph,
    followFocus = true,
    stale,
    inert,
    primarySwatch,
    onToggle,
    onSelect,
    swatch,
    title,
    complete,
    favorite,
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
        (stale ? " tree-row--stale" : "") +
        (inert ? " tree-row--inert" : "")
    /// Inline-start rail (only on two-line change rows). A completed change
    /// takes the --ok completion rail; otherwise it takes its workspace-colour
    /// rail. Selection overrides either to --accent via higher specificity.
    let railClass = ""
    if (detail != null && complete) {
        railClass = " tree-row--complete"
    } else if (detail != null && primarySwatch) {
        railClass = ` tree-row--rail-${primarySwatch}`
    }
    const swatchClass = swatch ? `row-swatch row-swatch--${swatch}` : ""
    // Screen-reader-only description target for the treeitem-level favorite
    // state (aria-describedby has universal AT support; the draft
    // aria-description does not). useId because node IDs may contain spaces
    // (they embed filesystem paths) and aria-describedby is space-separated.
    const favoriteDescId = useId()
    // The star is a nested control like the chevron: stopPropagation keeps a
    // toggle from selecting the row. tabIndex=-1 keeps the tree's single Tab
    // stop, and mousedown-preventDefault keeps a click from moving focus to
    // the (hover-hidden) button — the roving focus stays on the row, per the
    // spec's "the toggle itself is never focusable". The accessible name is
    // invariant ("Favorite"); aria-pressed alone carries the state, per the
    // ARIA toggle-button pattern.
    const favoriteButton = favorite ? (
        <button
            type="button"
            className={`row-favorite${favorite.active ? " row-favorite--active" : ""}`}
            tabIndex={-1}
            aria-pressed={favorite.active}
            aria-label="Favorite"
            title="Favorite"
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
            style={{ paddingLeft: depth * 12 + 4 }}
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
            aria-expanded={isLeaf ? undefined : isExpanded}
            // Treeitem-level favorite state: screen readers often flatten a
            // nested button's aria-pressed when reading the row, so the state
            // is also conveyed on the treeitem itself.
            aria-describedby={favorite?.active ? favoriteDescId : undefined}
        >
            {isLeaf ? (
                <span className="chevron chevron-spacer" />
            ) : (
                <span
                    className={`chevron${isExpanded ? " open" : ""}`}
                    aria-hidden="true"
                    onClick={(e) => {
                        e.stopPropagation()
                        onToggle?.()
                    }}
                >
                    {isExpanded ? <ChevronDown /> : <ChevronRight />}
                </span>
            )}
            {swatch && <span className={swatchClass} aria-hidden="true" />}
            {detail != null ? (
                <span className="row-stack">
                    <span className="row-line row-line--primary">
                        {glyph != null && (
                            <span className="row-glyph" aria-hidden="true">
                                {glyph}
                            </span>
                        )}
                        <span className="row-label">{label}</span>
                        {meta != null && (
                            <span className="row-meta">{meta}</span>
                        )}
                        {favoriteButton}
                    </span>
                    <span className="row-line row-line--detail">{detail}</span>
                </span>
            ) : (
                <>
                    <span className="row-label">{label}</span>
                    {meta != null && <span className="row-meta">{meta}</span>}
                    {favoriteButton}
                </>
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
    /// Top-level rows the user closed this session. Open by default, never
    /// persisted (design D6).
    closed: Set<string>
    /// Transient reveal overlay (see `WorkspaceTreeHandle.reveal`) — a row
    /// whose id is in this set renders open regardless of `closed`.
    forcedOpen: Set<string>
    toggle: (id: string) => void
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
    return <span className="row-count">{count}</span>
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

interface RepoNodeProps extends NodeProps {
    repo: RepoView & { kind: "repo" }
    /// The pull requests listed under this repository, from the tree's shared
    /// model: the same array until one of them changes.
    pullRequests: TreePullRequest[]
    /// Which worktree each pull request is linked to, for the branch groups.
    links: PullRequestLinks | null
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
    closed,
    forcedOpen,
    favorites,
    toggleFavorite,
    toggle,
    onSelect,
    onOpenPullRequest,
}: RepoNodeProps) {
    const nodeId = repoId(repo.repoId)
    // A repository with pull requests and no change still has rows beneath
    // it, so it is a disclosure row, open by default, not a leaf.
    const isEmpty = repo.active.length === 0 && pullRequests.length === 0
    const isOpen = forcedOpen.has(nodeId) || !closed.has(nodeId)
    const label = repo.displayName ?? repo.name
    // Its rows, partitioned by branch (`branchGroups`): the changes in the
    // tree's favorite-first order, then each branch's pull requests.
    const groups = useMemo(
        () =>
            branchGroups(
                repo,
                partitionFavorites(repo.active, favorites, (lc) =>
                    logicalChangeId(repo.repoId, lc.name),
                ),
                pullRequests,
                links,
            ),
        [repo, favorites, pullRequests, links],
    )

    return (
        <div>
            <Row
                nodeId={nodeId}
                depth={0}
                isLeaf={isEmpty}
                isExpanded={!isEmpty && isOpen}
                grouping
                label={label}
                swatch={repo.color}
                title={repo.mainWorktree}
                meta={
                    <>
                        {repo.defaultBranch && (
                            <span className="row-branch">
                                {repo.defaultBranch}
                            </span>
                        )}
                        <RepoStatusDots
                            dirty={repo.dirty}
                            hasUncommittedSpecs={repo.hasUncommittedSpecs}
                            dirtyWorktrees={repo.dirtyWorktrees}
                        />
                        <RowCount count={repo.active.length} hasOpenSpec={repo.hasOpenSpec} />
                        <PullRequestCount count={pullRequests.length} />
                    </>
                }
                onToggle={isEmpty ? undefined : () => toggle(nodeId)}
                onSelect={() =>
                    onSelect(nodeId, { kind: "repo", repoId: repo.repoId })
                }
            />
            {!isEmpty &&
                isOpen &&
                groups.map((group) => (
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
    /// The repository's default branch, which its top-level row names; null
    /// under "Other repositories", where it is not known.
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
/// "Review" tag and the author on a row awaiting the viewer's review, and the
/// signal cells. `dimmed` de-emphasises them alone, for a merged row listed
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
            {author && (
                <span className="row-pr-author" title={`Opened by ${row.author}`}>
                    {author}
                </span>
            )}
            <span className="row-pr-cells">
                <PullRequestSignalCells pr={row} />
            </span>
        </span>
    )
}

/// A row's time, relative to now. An unknown time is `0`: a dash, and no
/// tooltip. Without that guard a row reading "—" reveals
/// `1970-01-01T00:00:00.000Z` on hover — the application stating a fabricated
/// date in exactly the confident tone it states real ones, which is the
/// failure the service's `Option<u64>` and the header's absent label both
/// exist to avoid.
function RowTime({ unixSeconds }: { unixSeconds: number }) {
    return (
        <span
            className="row-mtime"
            title={unixSeconds > 0 ? new Date(unixSeconds * 1000).toISOString() : undefined}
        >
            {unixSeconds > 0 ? <RelativeTime unixSeconds={unixSeconds} /> : NO_MTIME}
        </span>
    )
}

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
            isLeaf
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
            meta={pr.update && <PullRequestUpdateBadge reason={pr.update} />}
            title={pullRequestRowTitle(pr)}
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
    /// The owning repo's palette colour, surfaced as a dot on the change-name
    /// line so a change reads as belonging to its workspace.
    color: PaletteColor | null
    favorites: Set<string>
    toggleFavorite: (id: string) => void
    onSelect: (nodeId: string, selection: TreeSelection, options?: SelectOptions) => void
}

/// The sole row for a git logical change — a LEAF, whatever its rendered
/// instance count (`spec-browser`: *Workspace Tree Hierarchy*).
///
/// Two lines: the proposal title on line 1 (full width), status on line 2's
/// trailing edge (*Two-Line Change-Row Layout*). The row names no branch: it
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

    // Line 2 keeps its status on the trailing edge. Its leading edge is empty
    // on a single-instance row, which carries no branch chip.
    const detail = (
        <>
            {isMulti && (
                // The instance-count chip, in the outlined-chip treatment of
                // an identifier but UNTINTED and naming no branch: the
                // instances' branches are named in the change header's
                // switcher. The class list is built by the shared helper, not
                // spelled out here, so the detail pane's chip cannot drift
                // from this one — see `identChipClass`.
                <span className={identChipClass(null, "row-worktree")}>
                    {count} worktrees
                </span>
            )}
            <span className="row-meta">
                {instance.change.artifacts.tasks &&
                    instance.change.totalTasks > 0 &&
                    !complete && (
                        <TaskProgress
                            completed={instance.change.completedTasks}
                            total={instance.change.totalTasks}
                        />
                    )}
                {complete && <CompletionMark />}
                <RowTime unixSeconds={instance.modifiedAt} />
                {/* Divergence is a property of an INSTANCE, so a row naming
                    several names none of them: it is shown per instance in
                    the change header's switcher instead
                    (`spec-browser`: *Per-Instance Divergence Label*). */}
                {!isMulti && instance.divergence && (
                    <DivergenceChip label={instance.divergence} />
                )}
                <SpecStateChip state={instance.specCommitState} />
            </span>
        </>
    )

    return (
        <Row
            nodeId={nodeId}
            depth={1}
            isLeaf
            label={stripInlineMarkdown(instance.change.title ?? logical.name)}
            title={instance.change.title ? logical.name : undefined}
            primarySwatch={color}
            complete={complete}
            detail={detail}
            favorite={favorite}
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
/// change's status: progress or the completion mark, the time of whichever of
/// the two moved last, the divergence label and the spec-state chip.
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
                {instance.change.artifacts.tasks &&
                    instance.change.totalTasks > 0 &&
                    !complete && (
                        <TaskProgress
                            completed={instance.change.completedTasks}
                            total={instance.change.totalTasks}
                        />
                    )}
                {complete && <CompletionMark />}
                <RowTime unixSeconds={Math.max(instance.modifiedAt, row.updatedAtUnix)} />
                {instance.divergence && <DivergenceChip label={instance.divergence} />}
                <SpecStateChip state={instance.specCommitState} />
            </span>
        </>
    )

    return (
        <Row
            nodeId={pullRequestRowId(containerId, pr)}
            aliasId={changeId}
            depth={1}
            isLeaf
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
            meta={pr.update && <PullRequestUpdateBadge reason={pr.update} />}
            title={mergedRowTitle(pr, branchLabel, logical.name)}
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
    return <span className="row-spec-state">{text}</span>
}

/// Repo-node working-tree rollup. Two distinct signals: a muted dot when any
/// worktree is dirty (the familiar source-control dot), and an accent mark when
/// that dirt includes uncommitted *specs* — so "a dirty source file" reads
/// differently from "an uncommitted spec". Both are suppressed when the repo is
/// clean.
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
                    className="status-dot status-dot--muted"
                    title={dirtyTitle}
                    aria-label="Uncommitted changes"
                />
            )}
            {hasUncommittedSpecs && (
                <span
                    className="status-dot status-dot--warn"
                    title="Uncommitted spec changes"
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
    closed: Set<string>
    forcedOpen: Set<string>
    toggle: (id: string) => void
    onOpenPullRequest: (address: PullRequestAddress) => void
}

/// One unregistered repository under "Other repositories": a top-level
/// disclosure row named `owner/repo`, with its provider and its pull-request
/// count, and beneath it its pull requests grouped by head branch. There is
/// nothing local to open, so a click or Enter only toggles it and it is never
/// selected.
///
/// Memoized: `repository` keeps its identity across a provider refresh that
/// did not change it (the tree's model is structurally shared).
const OtherRepositoryNode = memo(function OtherRepositoryNode({
    repository,
    closed,
    forcedOpen,
    toggle,
    onOpenPullRequest,
}: OtherRepositoryNodeProps) {
    const nodeId = repository.id
    const isOpen = forcedOpen.has(nodeId) || !closed.has(nodeId)
    const provider = PROVIDER_NAMES[repository.provider]
    const [saving, setSaving] = useState(false)
    const [failed, setFailed] = useState(false)
    async function hide() {
        setSaving(true)
        setFailed(false)
        try {
            await setPullRequestRepositoryVisibility(`${repository.provider}/${repository.name}`, false)
        } catch {
            setFailed(true)
        } finally {
            setSaving(false)
        }
    }

    return (
        <div>
            <Row
                nodeId={nodeId}
                depth={0}
                isExpanded={isOpen}
                grouping
                label={repository.name}
                title={`${repository.name} on ${provider}, not a registered repository`}
                meta={
                    <>
                        <span className="row-provider">{provider}</span>
                        <PullRequestCount count={repository.count} />
                        {repository.name !== UNKNOWN_REPOSITORY && (
                            <button
                                type="button"
                                className="row-hide-repository"
                                tabIndex={-1}
                                disabled={saving}
                                aria-label={`Hide ${repository.name} on ${provider}`}
                                aria-keyshortcuts="Delete Backspace"
                                title="Hide and stop fetching pull requests (Delete). Restore in Settings → Integrations."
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
                onToggle={() => toggle(nodeId)}
                onSelect={() => toggle(nodeId)}
            />
            {failed && <div role="alert" className="settings-error">Could not hide {repository.name}.</div>}
            {isOpen &&
                repository.groups.map((group) => (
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
}

/// Memoized for the same reason as RepoNode.
const FlatWorkspaceNode = memo(function FlatWorkspaceNode({
    workspace,
    changes,
    displayName,
    color,
    hasOpenSpec,
    closed,
    forcedOpen,
    favorites,
    toggleFavorite,
    toggle,
    onSelect,
}: FlatWorkspaceNodeProps) {
    const nodeId = flatWorkspaceId(workspace.uri)
    const isEmpty = changes.length === 0
    const isOpen = forcedOpen.has(nodeId) || !closed.has(nodeId)
    const label = displayName ?? workspace.name

    return (
        <div>
            <Row
                nodeId={nodeId}
                depth={0}
                isLeaf={isEmpty}
                isExpanded={!isEmpty && isOpen}
                grouping
                label={label}
                swatch={color}
                title={workspace.uri}
                meta={<RowCount count={changes.length} hasOpenSpec={hasOpenSpec} />}
                onToggle={isEmpty ? undefined : () => toggle(nodeId)}
                onSelect={() =>
                    onSelect(nodeId, {
                        kind: "workspace",
                        workspaceUri: workspace.uri,
                    })
                }
            />
            {!isEmpty && isOpen && (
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
    /// Owning workspace's palette colour — rendered as a dot on the change-name
    /// line, matching the git change row's treatment.
    color: PaletteColor | null
    favorites: Set<string>
    toggleFavorite: (id: string) => void
    onSelect: (nodeId: string, selection: TreeSelection, options?: SelectOptions) => void
}

/// A flat-workspace change row — a LEAF, like its git counterpart. Line 2
/// carries the change's own identifier where a git row carries worktree
/// identity, and the completion ✓ where a git row carries its status cluster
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
            isLeaf
            label={label}
            primarySwatch={color}
            complete={isCompleted}
            favorite={favorite}
            detail={
                <>
                    <span className="row-changeid" title={change.changeId}>
                        {change.changeId}
                    </span>
                    {isCompleted && (
                        <span className="row-meta">
                            <CompletionMark />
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
