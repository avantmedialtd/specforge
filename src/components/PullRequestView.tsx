import {
    useCallback,
    useEffect,
    useId,
    useLayoutEffect,
    useMemo,
    useReducer,
    useRef,
    useState,
    type MouseEvent as ReactMouseEvent,
    type PointerEvent as ReactPointerEvent,
    type ReactNode,
} from "react"
import {
    getPullRequestDetail,
    getPullRequestFile,
    getPullRequestFileImage,
    getPullRequestFileText,
    getReviewProgress,
    isWeb,
    openImageWindow,
    onReviewProgressChanged,
    onReviewFileGroupsChanged,
    onReviewSkipPatternsChanged,
    openPullRequest as openProviderPage,
    openPullRequestLink,
    openPullRequestWindow,
    setFileIncluded,
    setFileViewed,
    setHunkViewed,
} from "../api"
import { fileKey, groupedFileOrder, isImageFile, isLfsPointerFile } from "../diffFiles"
import { imageWindowAddress, imageWindowTitle, type ImageWindowSource } from "../imageWindow"
import { hunkFirstLine } from "../diffLayout"
import { pullRequestTitle } from "../pullRequestOpen"
import {
    answeredRead,
    askedRead,
    checkLink,
    checkStateLabel,
    FILE_CHANGED_TEXT,
    fileCounts,
    fileFailureText,
    fileHunkStates,
    changedSinceViewedWords,
    changesGitattributes,
    GENERATED_LABEL,
    GITATTRIBUTES_NOTE,
    importableViewed,
    importViewedWords,
    filesLeftWords,
    fileSlotSignature,
    fileViewedIn,
    textFailureText,
    fromFork,
    endRowFor,
    hostFileLink,
    hunkMarkKey,
    hunkMarkLabel,
    imageReadLinksToHost,
    linkedChange,
    newlyGenerated,
    newlySkipped,
    NO_READ,
    noticeOffersRefresh,
    noticeWords,
    nowUnix,
    popOutAddress,
    progressByPath,
    progressWords,
    providerPage,
    PROVIDER_NAMES,
    readAge,
    readFor,
    referenceKey,
    resolutionNotice,
    reviewNewlySubmitted,
    reviewStateLabel,
    stateChipText,
    awaitedTeamsText,
    omittedText,
    SETTINGS_INTEGRATIONS,
    scrollerEdges,
    shownCounterpart,
    shownRow,
    skipMark,
    splitThreads,
    threadPlace,
    unlistedFilesText,
    unresolvedThreadStep,
    viewedMark,
    type FileSlotInputs,
    type LinkedChange,
    type NoticeWords,
    type ReadTrigger,
    type SkipMark,
    type ViewedMark,
    type ViewRead,
} from "../pullRequestView"
import { referenceOf, sameReference, type PullRequestAddress } from "../routing/address"
import {
    anchorDraftItems,
    anchorInlineDrafts,
    anchorThreads,
    fileKeysByPath,
    commentableLines,
    renderedLines,
    threadReplacedLines,
    type DraftAnchors,
    rangeLines,
    suggestionBlock,
} from "../reviewAnchors"
import {
    dragRange,
    highlightedRange,
    parseLinePlace,
    shiftClickAnchor,
    type LinePlace,
    type LineRange,
} from "../lineRangeGesture"
import { SuggestionHost } from "../pullRequestMarkdown"
import { createSlotCache, lineSlotLookup, type LineSlotEntry } from "../slotCache"
import { shareStructure } from "../structuralShare"
import { sha256Hex } from "../sha256"
import { prProgressReconciler } from "../prContentLoading"
import { encodeAddress } from "../routing/codec"
import type { PullRequestResolution } from "../routing/resolve"
import type {
    DiffFile,
    DiffSide,
    DraftItem,
    ImageVersions,
    PlacedInlineItem,
    PlacedReplyItem,
    PullRequestAction,
    PullRequestCheck,
    PullRequestDetail,
    PullRequestDetailOutcome,
    PullRequestLinks,
    PullRequestProvider,
    PullRequestReference,
    PullRequestSummary,
    ReviewProgress,
    ReviewThread,
    UnplacedInlineItem,
    WorkspaceView,
} from "../types"
import { useLatest } from "../hooks/useLatest"
import { actionChangesFeedback } from "../pullRequestActions"
import { useDefaultFileFilter } from "../hooks/useDefaultFileFilter"
import { useSeenPullRequest } from "../hooks/usePullRequestUpdates"
import { publishShownPullRequest, withdrawShownPullRequest, type ShownPullRequest } from "../pullRequestShown"
import { usePullRequestWorkspace } from "../hooks/usePullRequestWorkspace"
import { touchedChanges } from "../pullRequestChange"
import {
    FILE_FILTERS, progressFilter, reviewFileList, restingScroll, tabByKey, workspaceTabs,
    fileTabStatus, firstChangedSinceViewed, changedNoticeKey, noticeDismissed, dismissNotice, restoreNotice, importNoticeKey, importTakenKey, groupedChecks, openingFile, checkSummary, focusFollowsSelection, nextCandidate, orderedReviewThreads, reviewShortcut, workspaceScrollPort, type FileFilter, type ReviewJump,
} from "../pullRequestWorkspace"
import { PullRequestActionsContext, usePullRequestActions } from "../hooks/usePullRequestActions"
import {
    ReviewDraftEditorProvider,
    useDraftItemsEditorContext,
} from "../hooks/useReviewDraftEditor"
import {
    DiffView,
    EscapedText,
    type DiffViewHandle,
    type FileSlots,
    type HunkSlots,
    type LineAction,
    type LineRangeHighlight,
    type LineSlot,
} from "./DiffView"
import { IdentityTrailing } from "./DocumentView"
import { BitbucketMark, CommentIcon, CompletionMark, GitHubMark, Refresh } from "./icons"
import { copyElement } from "../clipboard"
import { EmptyState } from "./EmptyState"
import { prettifyError } from "./errors"
import { MarkdownView } from "./MarkdownView"
import { OpenReaderControl } from "./OpenReaderControl"
import { PullRequestMarkers, PullRequestSignalCells } from "./PullRequestSignals"
import { checksLabel, reviewCellTitle, reviewCounts } from "../pullRequestSnapshot"
import { PullRequestDiscussion, type ThreadFilter } from "./PullRequestDiscussion"
import { PullRequestReviewBlocked } from "./PullRequestReviewBlocked"
import { PullRequestChangeTab } from "./PullRequestChangeTab"
import { PullRequestReviewSheet } from "./PullRequestReviewSheet"
import { ReviewKeysSheet } from "./ReviewKeysSheet"
import {
    PullRequestOpsContext,
    PullRequestStateActions,
    ThreadResolution,
    useThreadFold,
    usePullRequestOps,
} from "./PullRequestStateActions"
import { CommentBlock } from "./PullRequestComment"
import { PullRequestConversation } from "./PullRequestConversation"
import {
    DraftItemCard,
    DraftItemEditor,
    isInlineItem,
    ThreadlessReplyDrafts,
    ThreadReply,
} from "./PullRequestDrafts"
import {
    PullRequestLoadingProvider, PullRequestLoadingScope, usePullRequestLoading,
} from "./PullRequestLoadingContext"

/// What only the center pane offers, which the pull-request window does not:
/// the pop-out control, the linked change as a way to it, and a link to
/// Settings › Integrations. The window is already detached, and it cannot
/// navigate the main window, so there the linked change is passive text and
/// the notices name Settings › Integrations as text (`pull-request-viewer`:
/// *Pull-Request View*, *Linked Change in the Pull-Request View*,
/// *Pull-Request Window*).
export interface PaneNavigation {
    /// App's `openWorktree`, which lands where `worktreeDestination` says,
    /// through `go`.
    openWorktree: (repoId: string, worktreePath: string) => void
    /// Settings › Integrations, through `go`.
    openSettings: () => void
}

export interface PullRequestViewProps {
    /// The pull request: the matched row's spelling while it is listed, else
    /// the address as it was spelt.
    address: PullRequestAddress
    /// Its row in its provider's snapshot, while the snapshot lists it; null
    /// when it does not.
    row: PullRequestSummary | null
    views: WorkspaceView[]
    links: PullRequestLinks | null
    /// The center pane's navigation; absent in the pull-request window.
    pane?: PaneNavigation
    /// Told the pull request's title as the view shows it, for the window's.
    onTitle?: (title: string | null) => void
}

/// A pull-request address as its resolution has it, the same in the center
/// pane and in the pull-request window (`view-routing`: *Pull-Request
/// Addresses*, *Cold-Load Address Resolution*; `pull-request-viewer`:
/// *Pull-Request Window*): "Loading…" while pending, never another surface; a
/// notice when its provider is off or its list cannot be read; and the view
/// when it is listed, or when it is not, where the view asks once for the
/// pull request's cached detail and reports it not listed when there is none.
///
/// The view is keyed by the pull request, so another one starts afresh, while
/// an address respelt in another case keeps the view on screen as it is.
export function PullRequestAtAddress({
    address,
    resolution,
    views,
    links,
    pane,
    onTitle,
}: {
    address: PullRequestAddress
    resolution: PullRequestResolution
    views: WorkspaceView[]
    links: PullRequestLinks | null
    pane?: PaneNavigation
    onTitle?: (title: string | null) => void
}) {
    switch (resolution.status) {
        case "pending":
            return <div className="detail-pane-status">Loading…</div>
        case "providerOff":
        case "unavailable":
            return (
                <PullRequestResolutionNotice
                    provider={address.provider}
                    resolution={resolution}
                    onOpenSettings={pane?.openSettings}
                />
            )
        case "listed":
        case "notListed": {
            const listed = resolution.status === "listed" ? resolution : null
            return (
                <PullRequestView
                    key={referenceKey(address)}
                    address={listed ? listed.address : address}
                    row={listed ? listed.row : null}
                    views={views}
                    links={links}
                    pane={pane}
                    onTitle={onTitle}
                />
            )
        }
    }
}

const OPEN: ReadTrigger = { kind: "open" }
const FILE_REFUSED: ReadTrigger = { kind: "fileRefused" }
const SUBMITTED: ReadTrigger = { kind: "submitted" }
const MANUAL: ReadTrigger = { kind: "manual" }
const TRANSIENT: PullRequestDetailOutcome = { kind: "transient" }

/// One pull request, rendered the same in the center pane and in its own
/// window from one detail (`pull-request-viewer`: *Pull-Request View*): a
/// header naming it, with its row's signals, its linked change and its review
/// progress; its description and conversation as untrusted content; its
/// checks; and its changed files through the one diff renderer, with review
/// threads above their files and a viewed mark in each file's header.
///
/// It reads only by the freshness rule, never on a timer, and keeps what it
/// shows on screen through a re-read. Nothing in it posts, approves, merges or
/// marks anything on either host: a viewed mark is this machine's alone.
///
/// The caller keys it by `referenceKey`, so another pull request starts afresh
/// while a respelt address keeps the view as it is.
export function PullRequestView({
    address,
    row,
    views,
    links,
    pane,
    onTitle,
}: PullRequestViewProps) {
    const { provider } = address
    const reference = useMemo(
        () => referenceOf(address),
        // The address's fields, not the object a caller may rebuild per render.
        // eslint-disable-next-line react-hooks/exhaustive-deps
        [address.provider, address.owner, address.repo, address.number],
    )
    const { read, reading, refresh, fileRefused, submitted } = usePullRequestRead(reference, row)
    const { detail, notice } = read
    // Acknowledged against what the view read, which may be newer than the
    // row: a push the detail shows, or the reader's own action below.
    const actedHere = useSeenPullRequest(reference, row, detail?.headCommit ?? null)
    const publishedBodies = useMemo(() => new Set(detail ? [
        detail.description,
        ...detail.conversation.filter(entry => !entry.comment.deleted).map(entry => entry.comment.body),
        ...detail.threads.flatMap(thread => thread.comments.filter(comment => !comment.deleted).map(comment => comment.body)),
    ].map(sha256Hex) : []), [detail])
    const [progress, reloadProgress] = useReviewProgress(reference, detail)
    // One action state for this pull request's presentations: the center pane
    // and the detached window render this component, and its composer reads
    // the value from here, in the desktop app and in a browser tab alike
    // (`pull-request-actions`).
    const actions = usePullRequestActions(reference)
    // Resolving a thread, merging, closing and reopening act at once and
    // read the pull request again after (`pull-request-actions`:
    // *Immediate Pull-Request Actions*).
    const afterAction = useCallback((action: PullRequestAction) => {
        if (actionChangesFeedback(action)) { actedHere() }
        refresh()
    }, [actedHere, refresh])
    const ops = usePullRequestOps(reference, actions.state, afterAction)

    // The action state answers from the service's cached detail, which every
    // detail read replaces: on opening the action read can beat the detail
    // read, and after a submission the service drops the cached detail until
    // a read stores it again, with the same commits. So every detail that
    // lands reads the action state again — a local read that sends nothing
    // to the provider, and one whose equal answer keeps its identity.
    const reloadActions = actions.reload
    const actionDetailRef = useRef(detail)
    useEffect(() => {
        if (!detail || actionDetailRef.current === detail) { return }
        actionDetailRef.current = detail
        void reloadActions()
    }, [detail, reloadActions])

    // A submission while the view is open, in this window or another, put
    // threads at the provider that the view has not read: read the detail
    // again, which in turn reads the action state again above.
    const actionStateRef = useRef(actions.state)
    useEffect(() => {
        const previous = actionStateRef.current
        actionStateRef.current = actions.state
        if (reviewNewlySubmitted(previous, actions.state)) {
            actedHere()
            submitted()
        }
    }, [actions.state, submitted, actedHere])

    const headed = shownRow(row, detail)
    const title = headed?.title ?? null
    useEffect(() => {
        onTitle?.(title)
    }, [title, onTitle])

    const linked = useMemo(
        () => (headed ? linkedChange(views, links, headed.url) : null),
        [views, links, headed],
    )

    // Publish the header's height, so each file's header pins just below it
    // rather than behind it, wherever the header wraps. Written imperatively,
    // as `DocumentView` publishes its own, since the height changes with the
    // pane's width and is not worth a render.
    const rootRef = useRef<HTMLDivElement>(null)
    const headerRef = useRef<HTMLDivElement>(null)
    const barRef = useRef<HTMLDivElement>(null)
    const lineRef = useRef<HTMLDivElement>(null)
    const tabsRef = useRef<HTMLDivElement>(null)
    // The OpenSpec changes the pull request's listed files touch, which
    // offer the Change tab (`pr-review-workspace`: *The Change Tab*).
    const detailFiles = detail?.files
    const changes = useMemo(() => touchedChanges(detailFiles ?? []), [detailFiles])
    const tabs = workspaceTabs(changes.length > 0)
    const shownTabCount = tabs.length
    const workspace = usePullRequestWorkspace(reference, pane ? "main" : "detached", rootRef, detail, tabs)
    // Read with the view rather than in Files, which mounts on its first
    // visit: by then the default has landed, so Files starts on it.
    const defaultFileFilter = useDefaultFileFilter().filter ?? "all"
    const [threadFilter, setThreadFilter] = useState<ThreadFilter>("all")
    const [jump, setJump] = useState<ReviewJump | null>(null)
    const [jumpNotice, setJumpNotice] = useState<string | null>(null)
    const [sectionJump, setSectionJump] = useState<string | null>(null)
    const lastThread = useRef<string | null>(null)
    const goSection = (id: string) => {
        workspace.choose("overview")
        setSectionJump(id)
    }
    useLayoutEffect(() => {
        if (!sectionJump) { return }
        const target = rootRef.current?.querySelector<HTMLElement>(`#${sectionJump}`)
        target?.scrollIntoView({ block: "start" })
        target?.focus({ preventScroll: true })
        setSectionJump(null)
    }, [sectionJump, workspace.tab])
    // What the jump under way moves to, which words a jump that finds nothing.
    const jumpKind = useRef<ReviewJump["kind"] | null>(null)
    const jumpThread = (thread: ReviewThread) => {
        lastThread.current = thread.id
        workspace.choose("files", "jump")
        setJumpNotice(null)
        jumpKind.current = "thread"
        setJump({ kind: "thread", id: thread.id, path: thread.path })
    }
    const chooseTab = workspace.choose
    // The Change tab's Diff control: the file itself, selected in Files.
    const jumpFile = useCallback((path: string) => {
        chooseTab("files", "jump")
        setJumpNotice(null)
        jumpKind.current = "file"
        setJump({ kind: "file", path })
    }, [chooseTab])
    const jumpFinished = useCallback((found: boolean) => {
        setJump(null)
        if (!found && jumpKind.current === "file") {
            // The file left the pull request since the tab listed it: Files
            // stays, saying so, as the reread brings the tab up to date.
            setJumpNotice("That file is no longer in this pull request.")
        } else if (!found) {
            setJumpNotice("This review item is no longer available. Check the review threads in Discussion.")
            chooseTab("discussion")
            setSectionJump("pr-thread-index")
        }
    }, [chooseTab])
    const hasHeader = headed !== null
    // Only the tab bar stays pinned: the header sticks at minus the height of
    // the rows above the bar, so they scroll away with the page and return at
    // its top, with no change of height that could move what is being read.
    // `--diff-sticky-top` is what stays pinned (the bar, and on macOS the
    // titlebar clearance above it), and `data-stuck` marks the pinned state
    // for the bar's compact title.
    useLayoutEffect(() => {
        const root = rootRef.current
        const header = headerRef.current
        if (!root) { return }
        const bar = barRef.current
        const port = workspaceScrollPort(root)
        let pin = 0
        const stick = () => {
            if (!header || !port) { return }
            const offset = header.getBoundingClientRect().top - port.getBoundingClientRect().top
            header.toggleAttribute("data-stuck", pin > 0 && offset <= 0.5 - pin)
        }
        const publish = () => {
            const clearance = header && bar ? parseFloat(getComputedStyle(header).paddingTop) || 0 : 0
            const pinned = bar ? bar.offsetHeight + clearance : header?.offsetHeight ?? 0
            pin = Math.max(0, (header?.offsetHeight ?? 0) - pinned)
            root.style.setProperty("--diff-sticky-top", `${pinned}px`)
            root.style.setProperty("--pr-header-pin", `${pin}px`)
            root.style.setProperty("--pr-header-clearance", `${clearance}px`)
            stick()
        }
        publish()
        port?.addEventListener("scroll", stick, { passive: true })
        const observer = header && typeof ResizeObserver !== "undefined" ? new ResizeObserver(publish) : null
        if (header) { observer?.observe(header) }
        return () => {
            port?.removeEventListener("scroll", stick)
            observer?.disconnect()
        }
    }, [hasHeader])

    // The folded header line fades at whichever end has more past it, under
    // any pointer (`scrollerEdges`). On a wide pane the line has no box, so
    // neither end is marked.
    useLayoutEffect(() => {
        const line = lineRef.current
        if (!line) { return }
        const mark = () => {
            const edges = scrollerEdges(line.scrollLeft, line.scrollWidth, line.clientWidth)
            for (const [name, on] of [["data-more-start", edges.start], ["data-more-end", edges.end]] as const) {
                if (on) { line.setAttribute(name, "") } else { line.removeAttribute(name) }
            }
        }
        mark()
        line.addEventListener("scroll", mark, { passive: true })
        // The line's own box, and its two rows, whose widths follow their
        // content (a new read age, the progress line) as well as the pane.
        const observer = typeof ResizeObserver !== "undefined" ? new ResizeObserver(mark) : null
        for (const element of [line, ...Array.from(line.children)]) { observer?.observe(element) }
        return () => {
            line.removeEventListener("scroll", mark)
            observer?.disconnect()
        }
    }, [hasHeader])

    // A bar too narrow for every tab scrolls them sideways, fading at
    // whichever end has more past it, as the folded header line does. The
    // strip rests with the chosen tab whole and its neighbours peeking past
    // the fades, otherwise as far toward its end as it goes (`restingScroll`).
    useLayoutEffect(() => {
        const strip = tabsRef.current
        if (!strip) { return }
        const mark = () => {
            const edges = scrollerEdges(strip.scrollLeft, strip.scrollWidth, strip.clientWidth)
            for (const [name, on] of [["data-more-start", edges.start], ["data-more-end", edges.end]] as const) {
                if (on) { strip.setAttribute(name, "") } else { strip.removeAttribute(name) }
            }
        }
        mark()
        strip.addEventListener("scroll", mark, { passive: true })
        // The strip, and its tabs, whose counts change their widths.
        const observer = typeof ResizeObserver !== "undefined" ? new ResizeObserver(mark) : null
        for (const element of [strip, ...Array.from(strip.children)]) { observer?.observe(element) }
        return () => {
            strip.removeEventListener("scroll", mark)
            observer?.disconnect()
        }
    }, [hasHeader, shownTabCount])
    useLayoutEffect(() => {
        const strip = tabsRef.current
        if (!strip || !(strip.scrollWidth > strip.clientWidth)) { return }
        const children = Array.from(strip.children)
        const chosen = children.findIndex((tab) => tab.getAttribute("aria-selected") === "true")
        if (chosen < 0) { return }
        const origin = strip.getBoundingClientRect().left - strip.scrollLeft
        const boxes = children.map((tab) => {
            const box = tab.getBoundingClientRect()
            return { left: box.left - origin, width: box.width }
        })
        strip.scrollLeft = restingScroll(boxes, chosen, strip.clientWidth, strip.scrollWidth)
    }, [hasHeader, workspace.tab, shownTabCount])

    const words = notice
        ? noticeWords(provider, notice, { kept: detail !== null, nowUnix: nowUnix() })
        : null

    // The rail beside the center pane lists this pull request's commits, at
    // the commits this view rendered, marking those after the reader's last
    // mark (`commit-graph`: *Commit-Graph Rail Pane*); while the view shows no
    // detail, it says why instead, in the notice's words. The pull-request
    // window has no rail, so it publishes nothing.
    const inPane = pane !== undefined
    const shownHead = detail?.headCommit ?? null
    const shownBase = detail?.baseCommit ?? null
    const railNotice = shownHead === null ? words?.title ?? null : null
    const lastMarkedHead = progress?.lastMarkedHead ?? null
    const railPage = providerPage(row, detail)
    const railPageUrl = railPage?.url ?? null
    const railPageThrough = railPage?.through ?? null
    const published = useRef<ShownPullRequest | null>(null)
    useEffect(() => {
        if (!inPane) { return }
        const next: ShownPullRequest = {
            reference,
            commits: shownHead !== null && shownBase !== null ? { head: shownHead, base: shownBase } : null,
            notice: railNotice,
            lastMarkedHead,
            page: railPageUrl !== null && railPageThrough !== null
                ? { url: railPageUrl, through: railPageThrough } : null,
        }
        published.current = next
        publishShownPullRequest(next)
    }, [inPane, reference, shownHead, shownBase, railNotice, lastMarkedHead, railPageUrl, railPageThrough])
    useEffect(() => () => {
        if (published.current) { withdrawShownPullRequest(published.current) }
    }, [])

    // In place of the detail while there is none: the notice an answer left,
    // or "Loading…" until the first answer lands.
    const placeholder =
        notice && words ? (
            <NoticeBlock
                words={words}
                onOpenSettings={pane?.openSettings}
                onRefresh={noticeOffersRefresh(notice) ? refresh : undefined}
            />
        ) : (
            <div className="detail-pane-status">Loading…</div>
        )

    if (!headed) {
        // Nothing to head the view with: not listed, and nothing cached.
        return (
            <PullRequestActionsContext.Provider value={actions}>
            <PullRequestOpsContext.Provider value={ops}>
                <div className="detail-pane pull-request-view" ref={rootRef}>
                    {placeholder}
                </div>
            </PullRequestOpsContext.Provider>
            </PullRequestActionsContext.Provider>
        )
    }

    const page = providerPage(row, detail)
    const popOut = pane ? popOutAddress(provider, row, detail) : null
    const reviewed = detail ? progressWords(fileCounts(detail, progress)) : null
    const fileTab = fileTabStatus(detail, progress)
    const head = detail?.headBranch ?? headed.sourceBranch
    const base = detail?.baseBranch ?? headed.destinationBranch
    const author = detail?.author ?? headed.author
    const checks = groupedChecks(detail?.checks ?? [])
    const threadOrder = detail ? orderedReviewThreads(detail.threads, detail.files) : []
    const nextThread = unresolvedThreadStep(threadOrder, lastThread.current)
    const previousThread = unresolvedThreadStep(threadOrder, lastThread.current, -1)

    const checkState = detail
        ? (["failing", "pending", "passing"] as const).find((state) =>
            detail.checks.some((check) => check.state === state)) ?? null
        : headed.checks
    const checksText = () => {
        if (detail) { return checkSummary(detail.checks) }
        if (headed.checks) { return checksLabel(headed.checks) }
        return "Unknown"
    }
    const unresolvedCount = detail
        ? detail.threads.filter((thread) => !thread.resolved).length : headed.unresolvedThreads
    const tabLabels = { overview: "Overview", change: "Change", discussion: "Discussion", files: "Files" }
    const tabDescriptions = {
        change: changes.length > 1 ? `Change; ${changes.length} OpenSpec changes` : undefined,
        discussion: unresolvedCount > 0 ? `Discussion; ${unresolvedCount} unresolved ${unresolvedCount === 1 ? "thread" : "threads"}` : undefined,
        files: fileTab ? `Files; ${fileTab.label}` : undefined,
        overview: undefined,
    }
    const goThread = (id: string | null) => {
        const thread = detail?.threads.find((item) => item.id === id)
        if (thread) { jumpThread(thread) }
    }
    const goNextThread = () => goThread(nextThread)
    const goPreviousThread = () => goThread(previousThread)
    // Offered only while a thread is unresolved, so a pull request with none
    // keeps its toolbar to file navigation and layout.
    const nextThreadControl = detail && unresolvedCount > 0 && (
        <button type="button" className="pull-request-view-action" disabled={!nextThread}
            title="Next unresolved thread (N); P goes back" onClick={goNextThread}>Next unresolved thread →</button>
    )
    const reviewers = detail?.reviewers ?? []
    const awaited = detail?.awaitedReviewers ?? []
    const awaitedTeams = detail ? awaitedTeamsText(detail.awaitedTeams, awaited.length) : null
    const stateChip = detail ? stateChipText(provider, detail.state) : null

    const view = (
        <div className="detail-pane pull-request-view" ref={rootRef}>
            {/* The `.detail-identity` the change header is, so in the macOS
                main window it takes the same titlebar clearance as a direct
                child of the center pane's `.detail-pane`, and the pop-out
                control is revealed on its hover as the reader control is. */}
            <div className="detail-identity pull-request-view-header" ref={headerRef}>
                {/* The title row and the meta and status rows. On a narrow pane
                    the title keeps its controls at its trailing edge while
                    they fit, and gives them the end of the folded line when
                    they do not; on a wide pane this draws nothing. */}
                <div className="pr-header-rows">
                <div className="detail-identity-inner pull-request-view-identity">
                    <h1 className="pull-request-view-title">
                        <span className="pull-request-view-number">#{reference.number}</span>{" "}
                        <EscapedText text={headed.title} />
                    </h1>
                    <IdentityTrailing>
                        <button
                            type="button"
                            className="pull-request-view-action pull-request-view-action--icon"
                            onClick={refresh}
                            aria-busy={reading || undefined}
                            aria-label={reading ? "Refreshing…" : "Refresh"}
                            title={reading ? "Refreshing…" : "Refresh"}
                        >
                            <Refresh width={14} height={14} />
                        </button>
                        {page && (
                            <ProviderControl provider={provider} page={page} reference={reference} />
                        )}
                        {popOut && (
                            <OpenReaderControl
                                onClick={() =>
                                    openPullRequestWindow(
                                        encodeAddress(popOut),
                                        pullRequestTitle(referenceOf(popOut), title),
                                    )
                                }
                            />
                        )}
                    </IdentityTrailing>
                </div>
                {/* The meta row and the status strip: two rows on a wide pane,
                    one line that scrolls sideways within itself below 640px of
                    pane width (*Narrow Panes Keep the Diff in View*). */}
                <div className="pr-header-line" ref={lineRef}>
                <div className="detail-identity-inner pull-request-view-meta">
                    <span className="pull-request-view-repo">
                        {headed.repoFullName || `${reference.owner}/${reference.repo}`}
                    </span>
                    <BranchChip head={head} base={base} />
                    {author && <span className="pull-request-view-author">by {author}</span>}
                    {stateChip && (
                        <span className={`pr-state-chip pr-state-chip--${detail?.state ?? "open"}`}
                            title={`Its last read says it was ${stateChip.toLowerCase()}.`}>
                            {stateChip}
                        </span>
                    )}
                    <PullRequestMarkers pr={headed} />
                    {!detail && <PullRequestSignalCells pr={headed} />}
                    {(row === null || detail?.noLongerListed) && (
                        <span
                            className="identity-missing"
                            title={`This pull request has left ${PROVIDER_NAMES[provider]}'s list. Its last read is still shown.`}
                        >
                            no longer listed
                        </span>
                    )}
                    {linked && <LinkedChangeName linked={linked} pane={pane} />}
                </div>
                <div className="pr-workspace-status">
                    <button type="button" className="pr-status-item" onClick={() => goSection("pr-checks")}
                        title={detail ? `Last read ${new Date(detail.readAtUnix * 1000).toLocaleString()}` : undefined}>
                        <span className={`pull-request-view-check-dot${checkState ? ` pull-request-view-check-dot--${checkState}` : ""}`}
                            aria-hidden="true" />
                        <span className="pr-status-label">Checks</span>
                        <span>{checksText()}</span>
                        {detail && <ReadAge readAtUnix={detail.readAtUnix} />}
                    </button>
                    <button type="button" className="pr-status-item" onClick={() => goSection("pr-reviews")}
                        title={reviewCellTitle(headed.review)}>
                        <span className="pr-status-label">Reviews</span>
                        <span>{reviewCellTitle(headed.review, "compact")}</span>
                    </button>
                    {reviewed && (
                        <span className="pull-request-view-progress">
                            {reviewed.viewed}
                            {reviewed.skipped && (
                                <>
                                    {" · "}
                                    <span className="pull-request-view-progress-skipped">
                                        {reviewed.skipped}
                                    </span>
                                </>
                            )}
                            {reviewed.changed && (
                                <>
                                    {" · "}
                                    <span className="pull-request-view-progress-changed">
                                        {reviewed.changed}
                                    </span>
                                    {reviewed.since && <> ({reviewed.since})</>}
                                </>
                            )}
                        </span>
                    )}
                </div>
                </div>
                </div>
                <div className="pr-workspace-bar" ref={barRef}>
                <div className="pr-workspace-tabs" role="tablist" aria-label="Pull request views" ref={tabsRef}>
                    {tabs.map((tab) => (
                        <button
                            key={tab}
                            id={`pr-tab-${tab}`}
                            role="tab"
                            type="button"
                            aria-selected={workspace.tab === tab}
                            aria-controls={`pr-panel-${tab}`}
                            aria-label={tabDescriptions[tab]}
                            title={tab === "files" ? fileTab?.label : undefined}
                            tabIndex={workspace.tab === tab ? 0 : -1}
                            onPointerDown={(event) => {
                                // Default focus can scroll a sticky button's
                                // normal-flow box before we capture this tab.
                                event.preventDefault()
                                event.currentTarget.focus({ preventScroll: true })
                            }}
                            onClick={() => workspace.choose(tab)}
                            onKeyDown={(event) => {
                                const next = tabByKey(tabs, tab, event.key)
                                if (next === null) { return }
                                event.preventDefault()
                                workspace.choose(next)
                                const target = event.currentTarget.parentElement
                                    ?.querySelectorAll<HTMLButtonElement>('[role="tab"]')[tabs.indexOf(next)]
                                target?.focus({ preventScroll: true })
                                // A narrow bar scrolls its tabs sideways: bring
                                // the focused one in, moving nothing else.
                                target?.scrollIntoView?.({ inline: "nearest", block: "nearest" })
                            }}
                        >
                            {tabLabels[tab]}
                            {tab === "discussion" && unresolvedCount > 0 && (
                                <span className="pr-workspace-tab-count">{unresolvedCount}</span>
                            )}
                            {/* The total, only while no figures stand in its
                                place; the name and tooltip keep it. */}
                            {tab === "files" && fileTab && !fileTab.review && (
                                <span className="pr-workspace-tab-count">{fileTab.count}</span>
                            )}
                            {tab === "files" && fileTab?.review && (
                                <span className="pr-workspace-tab-progress" aria-hidden="true">
                                    {fileTab.review.complete ? <CompletionMark /> : (
                                        <span className="pr-workspace-tab-fraction">
                                            {fileTab.review.completed}/{fileTab.review.total}
                                        </span>
                                    )}
                                </span>
                            )}
                        </button>
                    ))}
                </div>
                {/* The title again, shown only while the rows above have
                    scrolled away; the heading itself names the view. */}
                <span className="pr-workspace-bar-title" aria-hidden="true">
                    <span className="pull-request-view-number">#{reference.number}</span>{" "}
                    <EscapedText text={headed.title} />
                </span>
                {/* At the bar's trailing edge, which pins, so it is in
                    reach at any depth (*Persistent Finish-Review Sheet*). */}
                <PullRequestReviewSheet reference={reference} detail={detail}
                    progress={progress} onJump={(target) => {
                        workspace.choose("files", "jump")
                        setJumpNotice(null)
                        jumpKind.current = target.kind
                        setJump(target)
                    }} />
                </div>
            </div>

            {detail === null ? (
                placeholder
            ) : (
                <>
                    {words && (
                            <p className="pull-request-view-banner" role="status">
                                {words.text}
                            </p>
                    )}
                    {jumpNotice && <p className="pull-request-view-banner" role="status">{jumpNotice}</p>}
                    <PullRequestReviewBlocked />
                    <PullRequestLoadingScope visible={workspace.tab === "overview"}>
                    <div className="pr-overview-frame">
                    <div id="pr-panel-overview" role="tabpanel" aria-labelledby="pr-tab-overview"
                        hidden={workspace.tab !== "overview"} className="pull-request-view-body">
                        <section className="pull-request-view-section">
                            <h2 className="pull-request-view-heading">Description</h2>
                            {detail.description.trim() === "" ? (
                                <p className="pull-request-view-empty">No description.</p>
                            ) : (
                                <MarkdownView content={detail.description} pullRequest={reference} />
                            )}
                        </section>
                        <aside className="pr-overview-side" aria-label="Reviews and checks">
                        <section className="pull-request-view-section" id="pr-reviews" tabIndex={-1}>
                            <h2 className="pull-request-view-heading">Reviews</h2>
                            <p className="pr-review-summary">
                                {headed.review ? reviewCounts(headed.review).map(({ kind, count, label }) => (
                                    <span key={kind}><strong>{count}</strong> {label}</span>
                                )) : reviewCellTitle(null)}
                            </p>
                            {(reviewers.length > 0 || awaited.length > 0 || awaitedTeams) && <ul className="pr-reviewers">
                                {/* BitBucket's display names need not be unique. */}
                                {reviewers.map((reviewer, index) => <li key={`reviewed:${index}:${reviewer.name}`}>
                                    <span className="pr-reviewer-name"><EscapedText text={reviewer.name} /></span>
                                    <span className={`pull-request-view-review-state pull-request-view-review-state--${reviewer.stance}`}>
                                        {reviewStateLabel(reviewer.stance)}
                                    </span>
                                </li>)}
                                {awaited.map((name, index) => <li key={`awaited:${index}:${name}`}>
                                    <span className="pr-reviewer-name"><EscapedText text={name} /></span>
                                    <span className="pull-request-view-review-state pr-reviewer-awaited">Awaited</span>
                                </li>)}
                                {awaitedTeams && <li key="teams">
                                    <span className="pr-reviewer-name">{awaitedTeams}</span>
                                    <span className="pull-request-view-review-state pr-reviewer-awaited">Awaited</span>
                                </li>}
                            </ul>}
                        </section>
                            <section className="pull-request-view-section" id="pr-checks" tabIndex={-1}>
                                <h2 className="pull-request-view-heading">Checks</h2>
                                {detail.checks.length === 0 && <p className="pull-request-view-empty">No checks reported.</p>}
                                <ul className="pull-request-view-checks">
                                    {checks.other.map((check, index) => (
                                        <CheckRow
                                            key={`${index}:${check.name}`}
                                            check={check}
                                            reference={reference}
                                        />
                                    ))}
                                </ul>
                                {checks.passing.length > 0 && <details className="pr-passing-checks">
                                    <summary>{checks.passing.length} passed</summary>
                                    <ul className="pull-request-view-checks">
                                        {checks.passing.map((check, index) => <CheckRow
                                            key={`${index}:${check.name}`} check={check} reference={reference} />)}
                                    </ul>
                                </details>}
                            </section>
                            <PullRequestStateActions listed={row !== null && !detail.noLongerListed}
                                state={detail.state} />
                        </aside>
                    </div>
                    </div>
                    </PullRequestLoadingScope>
                    {changes.length > 0 && <PullRequestLoadingScope visible={workspace.tab === "change"}>
                    <div id="pr-panel-change" role="tabpanel" aria-labelledby="pr-tab-change"
                        hidden={workspace.tab !== "change"} className="pull-request-view-body">
                        {workspace.changeMounted && <PullRequestChangeTab changes={changes} reference={reference}
                            head={detail.headCommit} base={detail.baseCommit} fork={fromFork(detail.row)}
                            visible={workspace.tab === "change"} onDiff={jumpFile} onChanged={fileRefused} />}
                    </div>
                    </PullRequestLoadingScope>}
                    <PullRequestLoadingScope visible={workspace.tab === "discussion"}>
                    <div id="pr-panel-discussion" role="tabpanel" aria-labelledby="pr-tab-discussion"
                        hidden={workspace.tab !== "discussion"} className="pull-request-view-body">
                        <PullRequestDiscussion threads={detail.threads} files={detail.files} reference={reference} filter={threadFilter}
                            onFilter={setThreadFilter} onJump={jumpThread}
                            threadNotice={<OmittedNotice count={detail.omittedThreads} noun="thread"
                                page={page} reference={reference} />}>
                        <OmittedNotice count={detail.omittedComments} noun="comment" page={page} reference={reference} />
                        <PullRequestConversation entries={detail.conversation} reference={reference} />
                        </PullRequestDiscussion>
                    </div>
                    </PullRequestLoadingScope>
                    <PullRequestLoadingScope visible={workspace.tab === "files"}>
                    <div id="pr-panel-files" role="tabpanel" aria-labelledby="pr-tab-files"
                        hidden={workspace.tab !== "files"} className="pr-files-panel">
                    {workspace.filesMounted && <PullRequestFiles
                        detail={detail}
                        reference={reference}
                        progress={progress}
                        reloadProgress={reloadProgress}
                        onFileRefused={fileRefused}
                        visible={workspace.tab === "files"}
                        jump={jump}
                        onJumpFinished={jumpFinished}
                        initialPath={workspace.initialPath}
                        defaultFilter={defaultFileFilter}
                        actions={nextThreadControl || null}
                        onNextThread={goNextThread}
                        onPreviousThread={goPreviousThread}
                        notice={<OmittedNotice count={detail.omittedThreads} noun="thread"
                            page={page} reference={reference} />}
                    />}
                    </div>
                    </PullRequestLoadingScope>
                </>
            )}
        </div>
    )

    return (
        <PullRequestLoadingProvider bodies={publishedBodies}>
        <PullRequestActionsContext.Provider value={actions}>
        <PullRequestOpsContext.Provider value={ops}>
            <ReviewDraftEditorProvider reference={reference} actions={actions}>
                {view}
            </ReviewDraftEditorProvider>
        </PullRequestOpsContext.Provider>
        </PullRequestActionsContext.Provider>
        </PullRequestLoadingProvider>
    )
}

// ---- Reads -----------------------------------------------------------------

/// The view's reads (`pull-request-viewer`: *Detail Reads Are Scoped to the
/// Snapshot*, *Shared Backoff and Detail Budget*). On opening a listed pull
/// request it paints whatever a cache-only call returns, then asks for a read
/// under the freshness rule; one that is not listed asks once, which the
/// service answers from its cache alone. After that it asks only when an
/// announcement calls for a read by `readFor`'s rule, when a withheld file is
/// refused, and on a manual refresh — never on a timer. What is on screen stays
/// through every ask until its answer lands, and an answer overtaken by a later
/// ask's is dropped, so an older read never replaces a newer one.
function usePullRequestRead(reference: PullRequestReference, row: PullRequestSummary | null) {
    const [read, setRead] = useState<ViewRead>(NO_READ)
    const [inFlight, setInFlight] = useState(0)

    // Mirrors for the callbacks and effects below, which outlive any render.
    const readRef = useRef(read)
    readRef.current = read
    const referenceRef = useRef(reference)
    referenceRef.current = reference
    const rowRef = useRef(row)
    rowRef.current = row
    // Each ask's number, and the latest whose answer is on screen.
    const askedRef = useRef(0)
    const shownRef = useRef(0)
    const mountedRef = useRef(false)
    useEffect(() => {
        mountedRef.current = true
        return () => {
            mountedRef.current = false
        }
    }, [])

    const ask = useCallback((call: { manual: boolean }, cachedOnly = false): Promise<void> => {
        const asked = ++askedRef.current
        if (!cachedOnly) { setRead((current) => askedRead(current, rowRef.current)) }
        setInFlight((n) => n + 1)
        const settle = (outcome: PullRequestDetailOutcome) => {
            if (!mountedRef.current || asked < shownRef.current) { return }
            shownRef.current = asked
            setRead((current) => answeredRead(current, outcome))
        }
        return getPullRequestDetail(referenceRef.current, call.manual, cachedOnly)
            .then(settle, (err: unknown) => {
                // Only the transport failing rejects; the service answers every
                // provider failure as an outcome.
                console.warn("failed to read the pull request", err)
                settle(TRANSIENT)
            })
            .finally(() => {
                if (mountedRef.current) { setInFlight((n) => n - 1) }
            })
    }, [])

    // Opening, and the pull request entering or leaving its list, which
    // re-opens it in the other state. Once per state, so a development build's
    // second run of every effect asks nothing twice.
    const listed = row !== null
    const openedRef = useRef<boolean | null>(null)
    useEffect(() => {
        if (openedRef.current === listed) { return }
        openedRef.current = listed
        // Marked asked at once, so an announcement landing while the paint is
        // out asks nothing a second time.
        setRead((current) => askedRead(current, rowRef.current))
        const call = readFor(readRef.current, OPEN)
        if (call && listed) {
            void ask(call, true).then(() => {
                if (mountedRef.current) { void ask(call) }
            })
        } else if (call) {
            void ask(call)
        }
    }, [listed, ask])

    // Each of its provider's announcements re-reads the snapshot, so a new row
    // object is a new announcement. The row the view opened with is not one,
    // and neither is a row appearing, which the effect above handles.
    const announcedRef = useRef(row)
    useEffect(() => {
        const previous = announcedRef.current
        if (row === previous) { return }
        announcedRef.current = row
        if (row === null || previous === null) { return }
        const call = readFor(readRef.current, { kind: "announcement", row, nowUnix: nowUnix() })
        if (call) { void ask(call) }
    }, [row, ask])

    const refresh = useCallback(() => {
        const call = readFor(readRef.current, MANUAL)
        if (call) { void ask(call) }
    }, [ask])

    const fileRefused = useCallback(() => {
        const call = readFor(readRef.current, FILE_REFUSED)
        if (call) { void ask(call) }
    }, [ask])

    const submitted = useCallback(() => {
        const call = readFor(readRef.current, SUBMITTED)
        if (call) { void ask(call) }
    }, [ask])

    return { read, reading: inFlight > 0, refresh, fileRefused, submitted }
}

/// The pull request's review progress on this machine, read for each detail
/// the view shows and again whenever a mark anywhere in the service changes it
/// — in this view, another window, or a browser tab — compared ignoring ASCII
/// case (`pull-request-viewer`: *Review Progress*), and whenever the skip
/// patterns change, which can change every pull request's (*Review Skip
/// Patterns*). Null until read, and when it cannot be. The reload resolves
/// once its answer is applied, with what it read (null when it could not), so
/// a mark can tell whether it completed its file.
function useReviewProgress(
    reference: PullRequestReference,
    detail: PullRequestDetail | null,
): [ReviewProgress | null, () => Promise<ReviewProgress | null>] {
    const [progress, setProgress] = useState<ReviewProgress | null>(null)
    const referenceRef = useRef(reference)
    referenceRef.current = reference
    const askedRef = useRef(0)

    const reload = useCallback((): Promise<ReviewProgress | null> => {
        const asked = ++askedRef.current
        return getReviewProgress(referenceRef.current).then(
            (next) => {
                // Shared with the progress held, so an unchanged file's entry,
                // and its hunk states, keep their identity across a reload:
                // what keeps that file's slots, and its section, as they were
                // (`fileSlotSignature`).
                if (asked === askedRef.current) { setProgress((prev) => shareStructure(prev, next)) }
                return next
            },
            () => {
                if (asked === askedRef.current) { setProgress(null) }
                return null
            },
        )
    }, [])

    useEffect(() => {
        if (detail) { void reload() }
    }, [detail, reload])

    useEffect(() => {
        const unlisten = onReviewProgressChanged((changed) => {
            // An unparseable SSE frame arrives as `undefined`.
            if (changed && sameReference(changed, referenceRef.current)) { void reload() }
        })
        return () => {
            void unlisten.then((off) => off())
        }
    }, [reload])

    // A new list skips other files of every pull request, so its payload is
    // not read: the progress is, again.
    useEffect(() => {
        const unlisten = onReviewSkipPatternsChanged(() => void reload())
        return () => {
            void unlisten.then((off) => off())
        }
    }, [reload])

    // New groups regroup the files of every pull request: read again.
    useEffect(() => {
        const unlisten = onReviewFileGroupsChanged(() => void reload())
        return () => {
            void unlisten.then((off) => off())
        }
    }, [reload])

    return [progress, reload]
}

/// A rejection's words, from either transport.
function errorText(err: unknown): string {
    return err instanceof Error ? err.message : prettifyError(err)
}

// ---- Header pieces -----------------------------------------------------------

/// How long ago the detail on screen was read, ending the checks status
/// (`pr-review-workspace`: *Actionable PR Status*); the exact time is the
/// status's tooltip. Said again every minute while shown, by a timer (an
/// animation frame stalls in a hidden window), and as the window shows again.
function ReadAge({ readAtUnix }: { readAtUnix: number }) {
    const [now, setNow] = useState(nowUnix)
    useEffect(() => {
        const tick = () => setNow(nowUnix())
        const timer = setInterval(tick, 60_000)
        // A hidden window's timers may be held back: say it again the moment
        // the window shows.
        const shown = () => { if (document.visibilityState === "visible") { tick() } }
        document.addEventListener("visibilitychange", shown)
        return () => {
            clearInterval(timer)
            document.removeEventListener("visibilitychange", shown)
        }
    }, [])
    return <span className="pr-status-caption">{readAge(readAtUnix, now)}</span>
}

/// "Open on GitHub" or "Open on BitBucket": the pull request's own page,
/// outside SpecForge. On the desktop through `openPullRequest` while it is
/// listed, and through `openPullRequestLink` with its cached detail's URL once
/// it is not; in the browser skin an opener-isolated new tab. A plain control,
/// visible at rest on every device (`pull-request-viewer`: *The provider's page
/// opens from the header*).
function ProviderControl({
    provider,
    page,
    reference,
}: {
    provider: PullRequestProvider
    page: { url: string; through: "snapshot" | "link" }
    reference: PullRequestReference
}) {
    const label = `Open on ${PROVIDER_NAMES[provider]}`
    if (isWeb()) {
        return (
            <a
                className="pull-request-view-action pull-request-view-action--icon"
                href={page.url}
                target="_blank"
                rel="noopener noreferrer"
                aria-label={label}
                title={label}
            >
                <ProviderMark provider={provider} />
            </a>
        )
    }
    return (
        <button type="button" className="pull-request-view-action pull-request-view-action--icon"
            aria-label={label} title={label} onClick={() => openPage(page, reference)}>
            <ProviderMark provider={provider} />
        </button>
    )
}

/// The provider's mark, in the control's text colour, so the provider control
/// never reads as the pop-out control beside it (*Compact Header Controls*).
/// Decorative: the control's name says where it leads.
function ProviderMark({ provider }: { provider: PullRequestProvider }) {
    return provider === "github"
        ? <GitHubMark width={14} height={14} />
        : <BitbucketMark width={14} height={14} />
}

/// Opens the pull request's own page on the desktop: through
/// `openPullRequest` while it is listed, and through `openPullRequestLink`
/// with its cached detail's URL once it is not.
function openPage(page: { url: string; through: "snapshot" | "link" }, reference: PullRequestReference) {
    const opening =
        page.through === "snapshot"
            ? openProviderPage(page.url)
            : openPullRequestLink(reference, page.url)
    opening.catch((err: unknown) => console.warn(`failed to open ${page.url}`, err))
}

/// What a read left out of a list, said where the list is, with the way to
/// the pull request's page on its provider, which shows everything
/// (`pull-request-viewer`: *Detail Lists Keep the Newest Entries*). Nothing
/// at all when nothing was left out.
function OmittedNotice({
    count,
    noun,
    page,
    reference,
}: {
    count: number
    noun: "comment" | "thread"
    page: { url: string; through: "snapshot" | "link" } | null
    reference: PullRequestReference
}) {
    const text = omittedText(count, noun)
    if (text === null) { return null }
    const label = `See ${count === 1 ? "it" : "them"} on ${PROVIDER_NAMES[reference.provider]}`
    let link: ReactNode = null
    if (page && isWeb()) {
        link = <a className="pr-omitted-link" href={page.url}
            target="_blank" rel="noopener noreferrer">{label}</a>
    } else if (page) {
        // The desktop opens it through the application, as the header's
        // provider control does: a button, never a link the webview follows.
        link = <button type="button" className="pr-omitted-link"
            onClick={() => openPage(page, reference)}>{label}</button>
    }
    return <p className="pull-request-view-note pr-omitted-note">{text}{link && <> {link}</>}</p>
}

/// The two branches as one chip. Activating it copies the head branch's name,
/// the one a reviewer checks out; a span with the button's semantics, as
/// `CopyableIdentity` is, since WebKit refuses a selection inside a button and
/// the copy falls back to one.
function BranchChip({ head, base }: { head: string; base: string }) {
    const headRef = useRef<HTMLSpanElement>(null)
    const [copied, setCopied] = useState<boolean | null>(null)
    const timer = useRef<ReturnType<typeof setTimeout> | null>(null)
    useEffect(() => () => { if (timer.current) { clearTimeout(timer.current) } }, [])
    const copy = () => {
        if (!headRef.current) { return }
        void copyElement(headRef.current).then((ok) => {
            setCopied(ok)
            if (timer.current) { clearTimeout(timer.current) }
            timer.current = setTimeout(() => setCopied(null), 1400)
        })
    }
    return (
        <span className="pr-branch-chip" role="button" tabIndex={0}
            data-copied={copied ? "" : undefined}
            title="Click to copy the branch name"
            onClick={copy}
            onKeyDown={(event) => {
                if (event.key === "Enter" || event.key === " ") {
                    event.preventDefault()
                    copy()
                }
            }}>
            <span className="pr-branch-head" ref={headRef}><EscapedText text={head} /></span>
            <span className="pr-branch-arrow" aria-hidden="true">→</span>
            <span className="pr-branch-base"><EscapedText text={base} /></span>
            <span className="sr-only" role="status">
                {copiedText(copied)}
            </span>
        </span>
    )
}

/// What the branch chip announces after a copy; nothing before one.
function copiedText(copied: boolean | null): string {
    if (copied === null) { return "" }
    return copied ? "Branch name copied" : "Copy failed"
}

/// The change the pull request's linked worktree hosts, or the worktree's
/// branch when it hosts none. In the center pane the change's name navigates
/// there, adding a history entry, so Back returns to the pull request; in the
/// window it is passive text that navigates nothing and opens no reader
/// (`pull-request-viewer`: *Linked Change in the Pull-Request View*).
function LinkedChangeName({ linked, pane }: { linked: LinkedChange; pane?: PaneNavigation }) {
    if (linked.kind === "branch") {
        return (
            <span className="pull-request-view-linked">
                <span className="pull-request-view-linked-label">Worktree</span>{" "}
                <span className="pull-request-view-linked-name">{linked.name}</span>
            </span>
        )
    }
    return (
        <span className="pull-request-view-linked">
            <span className="pull-request-view-linked-label">Change</span>{" "}
            {pane ? (
                <button
                    type="button"
                    className="pull-request-view-linked-name pull-request-view-linked-name--control"
                    onClick={() => pane.openWorktree(linked.repoId, linked.worktreePath)}
                >
                    {linked.name}
                </button>
            ) : (
                <span className="pull-request-view-linked-name">{linked.name}</span>
            )}
        </span>
    )
}

// ---- Notices -----------------------------------------------------------------

/// A notice in place of the pull request. One the reader can act on in
/// Settings names Settings › Integrations in its words, and the center pane,
/// which passes `onOpenSettings`, also links there through `go`, adding a
/// history entry; the pull-request window leaves the name as text.
function NoticeBlock({
    words,
    onOpenSettings,
    onRefresh,
}: {
    words: NoticeWords
    onOpenSettings?: () => void
    onRefresh?: () => void
}) {
    const settingsLink = words.settings ? onOpenSettings : undefined
    return (
        <EmptyState
            title={words.title}
            body={
                <>
                    <p>{words.text}</p>
                    {(settingsLink || onRefresh) && (
                        <div className="disabled-notice-actions">
                            {settingsLink && (
                                <button className="archive-back" onClick={settingsLink}>
                                    Open {SETTINGS_INTEGRATIONS}
                                </button>
                            )}
                            {onRefresh && (
                                <button className="archive-back" onClick={onRefresh}>
                                    Refresh
                                </button>
                            )}
                        </div>
                    )}
                </>
            }
        />
    )
}

/// What a pull-request address that resolved to no pull request shows: its
/// provider switched off, or its list unauthenticated or unavailable
/// (`view-routing`: *Pull-Request Addresses*). The center pane passes
/// `onOpenSettings`, which links to Settings › Integrations; the pull-request
/// window does not, and its words name the place as text.
function PullRequestResolutionNotice({
    provider,
    resolution,
    onOpenSettings,
}: {
    provider: PullRequestProvider
    resolution: PullRequestResolution
    onOpenSettings?: () => void
}) {
    const notice = resolutionNotice(resolution)
    if (!notice) { return null }
    return (
        <NoticeBlock
            words={noticeWords(provider, notice, { kept: false, nowUnix: nowUnix() })}
            onOpenSettings={onOpenSettings}
        />
    )
}

// ---- Conversation and checks ---------------------------------------------------

/// One check: its name and its state, and a link to its page only when its
/// URL is an absolute `http` or `https` URL with a host
/// (`pull-request-viewer`: *Checks link out*, *A check link with another
/// scheme opens nothing*).
function CheckRow({
    check,
    reference,
}: {
    check: PullRequestCheck
    reference: PullRequestReference
}) {
    const link = checkLink(check.url)
    return (
        <li className="pull-request-view-check">
            <span
                className={`pull-request-view-check-dot pull-request-view-check-dot--${check.state}`}
                aria-hidden="true"
            />
            <span className="pull-request-view-check-name">{check.name}</span>
            <span className="pull-request-view-check-state">{checkStateLabel(check.state)}</span>
            {link && (
                <ContentLink href={link} reference={reference}>
                    Details
                </ContentLink>
            )}
        </li>
    )
}

/// A link out of pull-request content, as the pull-request mode opens its own:
/// through `openPullRequestLink` on the desktop, never navigating the window,
/// and as an opener-isolated new tab in the browser skin (`pull-request-viewer`:
/// *Desktop Link Opener*). `href` has already passed `checkLink`.
function ContentLink({
    href,
    reference,
    children,
}: {
    href: string
    reference: PullRequestReference
    children: ReactNode
}) {
    if (isWeb()) {
        return (
            <a
                className="markdown-link markdown-link--external"
                href={href}
                target="_blank"
                rel="noopener noreferrer"
            >
                {children}
            </a>
        )
    }
    return (
        <a
            className="markdown-link markdown-link--external"
            href={href}
            onClick={(event) => {
                event.preventDefault()
                openPullRequestLink(reference, href).catch((err: unknown) =>
                    console.warn(`failed to open ${href}`, err),
                )
            }}
        >
            {children}
        </a>
    )
}

// ---- Files -------------------------------------------------------------------

/// The changed files through `DiffView` (`pull-request-viewer`: *Changed Files
/// in the Pull-Request View*): the detail's files, named by the base and head
/// branches, in the layout commit detail uses; each file's current
/// single-line review threads on their lines, the rest in its preamble, and
/// its viewed mark in its header; each hunk's mark in its heading, a long
/// one's again at its end, every viewed hunk folded; and the threads on files
/// the detail does not list after the files.
///
/// Keyed by the pull request, so a re-read re-renders the diff rather than
/// remounting it, and the layout, collapse and loaded files the reader has
/// stay as they are. Exported for the render tests in
/// `PullRequestView.test.tsx`.
export function PullRequestFiles({
    detail,
    reference,
    progress,
    reloadProgress,
    onFileRefused,
    visible = true,
    jump = null,
    onJumpFinished,
    initialPath = null,
    defaultFilter = "all",
    actions = null,
    onNextThread,
    onPreviousThread,
    notice = null,
}: {
    detail: PullRequestDetail
    reference: PullRequestReference
    progress: ReviewProgress | null
    reloadProgress: () => Promise<ReviewProgress | null>
    onFileRefused: () => void
    visible?: boolean
    jump?: ReviewJump | null
    onJumpFinished?: (found: boolean) => void
    initialPath?: string | null
    /// The stored default file filter: the navigator follows it until the
    /// reader picks a filter here (`pr-review-workspace`: *Files Start on the
    /// Default Filter*).
    defaultFilter?: FileFilter
    /// Host actions for the files toolbar's trailing edge.
    actions?: ReactNode
    /// Goes to the next unresolved thread, for the `n` shortcut.
    onNextThread?: () => void
    /// Goes to the previous unresolved thread, for the `p` shortcut.
    onPreviousThread?: () => void
    /// What the host says above the files, such as the review threads the
    /// read left out.
    notice?: ReactNode
}) {
    const { headCommit: head, baseCommit: base } = detail
    const loading = usePullRequestLoading()
    const currentModel = useRef(detail.files)
    currentModel.current = detail.files
    const staleModels = useRef(new WeakSet<DiffFile[]>())
    const refused = useCallback(() => {
        if (currentModel.current !== detail.files || staleModels.current.has(detail.files)) { return }
        staleModels.current.add(detail.files)
        onFileRefused()
    }, [detail.files, onFileRefused])
    const reconciler = useMemo(() => prProgressReconciler(reloadProgress), [reloadProgress])
    useEffect(() => {
        reconciler.activate()
        return () => reconciler.dispose()
    }, [reconciler])
    const sideNames = useMemo(
        () => ({ old: detail.baseBranch, new: detail.headBranch }),
        [detail.baseBranch, detail.headBranch],
    )

    // With the commits the view rendered, so a file read since a push is
    // answered `changed` rather than shown against the wrong detail, and only
    // then does the view read the pull request again (*A withheld-file
    // request after a push is refused*). A load that could not complete says
    // why and leaves "Load diff" to try again (*A load that cannot complete
    // does not read the pull request again*). `DiffView` shows a rejection as
    // it is given, so it gets the words alone. A file that loads brings hunks
    // a file read may only now have keyed, so progress is read again (*A
    // loaded file gets its hunk marks*).
    const loadFile = useCallback(
        (file: DiffFile) =>
            getPullRequestFile(reference, fileKey(file), head, base).then(
                (outcome) => {
                    switch (outcome.kind) {
                        case "file":
                            reconciler.request()
                            return outcome.file
                        case "changed":
                            refused()
                            throw FILE_CHANGED_TEXT
                        case "failed":
                            throw fileFailureText(
                                reference.provider,
                                outcome.reason,
                                outcome.untilUnix,
                            )
                    }
                },
                (err: unknown) => {
                    throw errorText(err)
                },
            ),
        [reference, head, base, refused, reconciler],
    )

    // The image files that link to their diff on the host once read: a
    // refused or undrawable version, or a read failed as `redirected` or
    // `unavailable`. They belong to the files they were read for, as
    // `DiffView`'s reads do.
    const [hostLinked, setHostLinked] = useState(() => ({
        files: detail.files,
        keys: NO_KEYS,
    }))
    const linked = hostLinked.files === detail.files ? hostLinked.keys : NO_KEYS
    const linkToHost = useCallback(
        (file: DiffFile) => {
            const files = detail.files
            setHostLinked((previous) => {
                const keys = previous.files === files ? previous.keys : NO_KEYS
                if (keys.has(fileKey(file))) { return previous }
                return { files, keys: new Set(keys).add(fileKey(file)) }
            })
        },
        [detail.files],
    )

    // An image file's versions, read when the reader activates "Show image",
    // with the commits the view rendered (*Pull-Request Image Reads*). Answered
    // as a file's load is: `changed` reads the pull request again, and a
    // failure says why beside "Show image". A read brings no hunks, so the
    // progress is not read again after one.
    const readImage = useCallback(
        (file: DiffFile) =>
            getPullRequestFileImage(reference, fileKey(file), head, base).then(
                (outcome): ImageVersions => {
                    if (imageReadLinksToHost(outcome)) { linkToHost(file) }
                    switch (outcome.kind) {
                        case "images":
                            return { old: outcome.old, new: outcome.new }
                        case "changed":
                            refused()
                            throw FILE_CHANGED_TEXT
                        case "failed":
                            throw fileFailureText(
                                reference.provider,
                                outcome.reason,
                                outcome.untilUnix,
                            )
                    }
                },
                (err: unknown) => {
                    throw errorText(err)
                },
            ),
        [reference, head, base, refused, linkToHost],
    )

    // A file's new version, read for expanding the context around its hunks
    // the first time the reader asks, with the commits the view rendered
    // (*Pull-Request File Text Reads*). Answered as a file's load is:
    // `changed` reads the pull request again, and a failure says why beside
    // the control.
    const fork = fromFork(detail.row)
    const readText = useCallback(
        (file: DiffFile) =>
            getPullRequestFileText(reference, fileKey(file), head, base).then(
                (outcome): readonly string[] => {
                    switch (outcome.kind) {
                        case "text":
                            return outcome.lines
                        case "changed":
                            refused()
                            throw FILE_CHANGED_TEXT
                        case "failed":
                            throw textFailureText(
                                reference.provider,
                                outcome.reason,
                                outcome.untilUnix,
                                fork,
                            )
                    }
                },
                (err: unknown) => {
                    throw errorText(err)
                },
            ),
        [reference, head, base, refused, fork],
    )

    // Zoom opens the file's versions in a window of their own, which reads
    // them again as an image read of this detail's commits.
    const zoomImage = useCallback(
        (file: DiffFile) => {
            const source: ImageWindowSource = {
                kind: "pullRequest",
                reference,
                path: fileKey(file),
                head,
                base,
                sides: sideNames,
            }
            openImageWindow(imageWindowAddress(source), imageWindowTitle(source))
        },
        [reference, head, base, sideNames],
    )

    const split = useMemo(
        () => splitThreads(detail.threads, detail.files),
        [detail.threads, detail.files],
    )
    // The draft's own items, grouped once for every file's slots and for the
    // items no listed file can hold (`pull-request-viewer`: *Changed Files in
    // the Pull-Request View*). A view with no editor above it has no items
    // and renders no draft control.
    const editor = useDraftItemsEditorContext()
    const draftItems = editor?.draft?.items ?? NO_DRAFT_ITEMS
    const draftAnchors = useMemo(
        () => anchorDraftItems(draftItems, detail.files, detail.threads),
        [draftItems, detail.files, detail.threads],
    )
    const byPath = useMemo(() => progressByPath(progress), [progress])
    // A mark the reader makes here that leaves its file viewed collapses that
    // file, once the progress after it says so (*Completing a file*).
    const diffRef = useRef<DiffViewHandle>(null)
    const filesRoot = useRef<HTMLElement>(null)
    const [fileQuery, setFileQuery] = useState("")
    // Null until the reader picks a filter here; until then the filter is the
    // stored default, followed as it changes. Clear filters picks All.
    const [pickedFilter, setFileFilter] = useState<FileFilter | null>(null)
    const fileFilter = pickedFilter ?? defaultFilter
    // The file the reader chose, or the saved place: null until there is
    // one, and the view then shows the opening file worked out below.
    const [selected, setSelected] = useState(initialPath)
    const chooseFile = useCallback((path: string) => setSelected(path), [])
    // Drop a removed selection rather than reviving it if a later refresh
    // reintroduces the same path. Progress/filter changes never select a file.
    // Reconcile before committing: an effect here would race a mount-time
    // discussion jump and overwrite the explicit selection with the fallback.
    const selectedListed = selected !== null && detail.files.some((file) => fileKey(file) === selected)
    if (selected !== null && !selectedListed) { setSelected(null) }
    const fileNavigationHintId = useId()
    const fileBarHintId = useId()
    const changedNoticeId = useId()
    const importNoticeId = useId()
    const currentProgress = progress?.headCommit === head && progress.baseCommit === base &&
        progress.total === detail.files.length ? progress : null
    // A mark the reader makes here that leaves the file being read viewed
    // moves on to the next unreviewed file, when there is one (*Marking
    // advances*). A whole-file mark moves at once, as its box shows its new
    // state at once; a hunk's mark moves once the progress after it shows
    // its file viewed, and collapses that file as before. Read through a
    // ref: the target is whatever the navigator lists when the mark is made.
    const advance = useRef<(path: string) => void>(() => {})
    const completed = useCallback((file: DiffFile, through: "file" | "hunk") => {
        diffRef.current?.collapse(file)
        if (through === "hunk") { advance.current(fileKey(file)) }
    }, [])
    const { pending, hunkPending, includePending, failed, markFile: storeFileMark, markHunk, includeFile } =
        useReviewMarks(reference, detail, reloadProgress, completed)
    const markFile = useCallback((file: DiffFile, viewed: boolean) => {
        storeFileMark(file, viewed)
        if (viewed) { advance.current(fileKey(file)) }
    }, [storeFileMark])
    const filesRef = useLatest(detail.files)
    const markPath = useCallback((path: string, viewed: boolean) => {
        const file = filesRef.current.find((item) => fileKey(item) === path)
        if (file) { markFile(file, viewed) }
    }, [filesRef, markFile])
    // A progress filter lists as All while progress is unknown, whether the
    // reader picked it or it is the default, and applies once progress lands.
    const appliedFilter = !currentProgress && progressFilter(fileFilter) ? "all" : fileFilter
    const navigation = useMemo(() => ({
        ...reviewFileList(detail.files, currentProgress, detail.threads, fileQuery, appliedFilter, pending),
        progressKnown: currentProgress !== null,
        onMark: markPath,
        // Sections hold under any filter; only a search lists flat.
        groups: fileQuery.trim() === "" && currentProgress ? currentProgress.groups : undefined,
        controls: {
            search: <label className="pr-file-search"><span className="sr-only">Find file</span>
                <input type="search" value={fileQuery} onChange={(event) => setFileQuery(event.currentTarget.value)}
                    placeholder="Path or filename…" />
            </label>,
            filter: <label className="pr-file-filter"><span className="sr-only">Show files</span>
                <select value={appliedFilter}
                    onChange={(event) => setFileFilter(event.currentTarget.value as FileFilter)}>
                    {FILE_FILTERS.map((filter) => <option key={filter.value} value={filter.value}
                        disabled={!currentProgress && progressFilter(filter.value)}>{filter.label}</option>)}
                </select>
            </label>,
            clear: (fileQuery || appliedFilter !== "all") ? <button type="button" className="pull-request-view-action"
                onClick={() => { setFileQuery(""); setFileFilter("all") }}>Clear filters</button> : null,
        },
    }), [detail.files, detail.threads, currentProgress, fileQuery, appliedFilter, pending, markPath])
    // Previous and Next follow the navigator: the files of no group, then
    // each group's, the skipped ones never being a target.
    const fileOrder = useMemo(() => {
        const keys = detail.files.map(fileKey)
        const groups = navigation.groups
        return groups
            ? groupedFileOrder(keys, (key) => navigation.badges.get(key)?.group ?? null, groups)
            : keys
    }, [detail.files, navigation])
    // With no choice and no saved place the view opens on the first file
    // the navigator lists outside Skipped, once progress says which those
    // are: a file the reader set aside is not where a review starts. Taken
    // in the sections' order whatever is searched for, so typing a query
    // into an untouched view does not change the file it shows.
    const sectionOrder = useMemo(() => {
        const keys = detail.files.map(fileKey)
        return currentProgress
            ? groupedFileOrder(keys, (key) => navigation.badges.get(key)?.group ?? null, currentProgress.groups)
            : keys
    }, [detail.files, currentProgress, navigation.badges])
    const openingPath = useMemo(
        () => openingFile(sectionOrder, (key) => navigation.badges.get(key)?.reviewState === "skipped"),
        [sectionOrder, navigation.badges],
    )
    const selectedPath = selectedListed && selected !== null ? selected : openingPath
    const selectedIndex = Math.max(0, detail.files.findIndex((file) => fileKey(file) === selectedPath))
    const previousFile = nextCandidate(fileOrder, navigation.remaining, selectedPath, -1)
    const nextFile = nextCandidate(fileOrder, navigation.remaining, selectedPath)
    advance.current = (path) => {
        if (path === selectedPath && nextFile !== null) { chooseFile(nextFile) }
    }
    const counts = fileCounts(detail, progress)
    const left = filesLeftWords(counts)
    // Files changed since the reader viewed them, offered above the diff
    // until dismissed for these commits; opening never applies it
    // (`pr-review-workspace`: *Files Offers What Changed Since Viewed*).
    // Show them filters to them and selects the first in the sections'
    // order, which is the offer taken.
    // Dismissal lasts the session, for these commits (`changedNoticeKey`).
    // Focus never falls to the page as the notice goes: Show them focuses
    // the heading of the file it selects (the toolbar when the selection
    // stays), Dismiss the toolbar's first control.
    const noticeKey = changedNoticeKey(reference, head, base)
    // The session set lives outside React: a change to it renders through this.
    const [, noticesChanged] = useReducer((n: number) => n + 1, 0)
    const changedWords = noticeDismissed(noticeKey) ? null : changedSinceViewedWords(counts)
    const focusAfterNotice = useRef<{ heading: string } | "toolbar" | null>(null)
    const dismissChanged = () => {
        focusAfterNotice.current ??= "toolbar"
        dismissNotice(noticeKey)
        noticesChanged()
    }
    const showChanged = () => {
        setFileQuery("")
        setFileFilter("changed")
        const first = firstChangedSinceViewed(sectionOrder, (key) => navigation.badges.get(key)?.reviewState)
        focusAfterNotice.current = first !== null && first !== selectedPath ? { heading: first } : "toolbar"
        if (first !== null) { chooseFile(first) }
        dismissChanged()
    }
    // The files the provider reports the reader viewed there that are not
    // viewed here, offered until dismissed for these commits; nothing is
    // marked until the reader asks (`pull-request-viewer`: *GitHub Viewed
    // Marks Can Be Imported*). Mark them viewed takes every file offered at
    // once, so the notice leaves (focus going to the toolbar's first
    // control), then writes each through the reader's own mark, one after
    // another, at the commits shown, quietly: the selection stays and the
    // file shown stays open. A file whose write fails is offered again; a
    // taken file the reader unmarks here is not, while one the provider
    // reports viewed later is.
    const importKey = importNoticeKey(reference, head, base)
    const offered = importableViewed(detail, progress)
        .filter((path) => !noticeDismissed(importTakenKey(importKey, path)))
    const importWords = noticeDismissed(importKey)
        ? null
        : importViewedWords(offered.length, reference.provider, detail.files.length)
    const dismissImport = () => {
        focusAfterNotice.current ??= "toolbar"
        dismissNotice(importKey)
        noticesChanged()
    }
    const importViewed = async () => {
        const taken = offered.flatMap((path) => {
            const file = filesRef.current.find((item) => fileKey(item) === path)
            return file ? [file] : []
        })
        for (const file of taken) { dismissNotice(importTakenKey(importKey, fileKey(file))) }
        focusAfterNotice.current ??= "toolbar"
        noticesChanged()
        for (const file of taken) {
            const saved = await new Promise<boolean>((settled) => { storeFileMark(file, true, true, settled) })
            if (!saved) {
                restoreNotice(importTakenKey(importKey, fileKey(file)))
                noticesChanged()
            }
        }
    }
    useLayoutEffect(() => {
        const target = focusAfterNotice.current
        if (target === null) { return }
        focusAfterNotice.current = null
        if (target !== "toolbar" && diffRef.current?.section(target.heading)) {
            diffRef.current.focusHeading(target.heading)
            return
        }
        toolbarControl(filesRoot.current)?.focus()
    })
    // The key sheet, `?` or the toolbar's Keys control: open while true.
    const [keysOpen, setKeysOpen] = useState(false)
    let navigationHint: string | null = null
    if (!currentProgress) {
        navigationHint = "Review progress unavailable."
    } else if (nextFile === null) {
        navigationHint = "No other matching unreviewed files."
    }
    // Previous, the files left and Next: in the diff toolbar on a wide pane,
    // and in the bar pinned to the pane's bottom below 640px of pane width,
    // which the stylesheet decides; the copy not in use draws nothing and is
    // neither read nor focused (*Narrow Panes Keep the Diff in View*).
    const fileNavigation = (hintId: string, className: string) => (
        <nav className={className} aria-label="Review file navigation" data-copy="skip">
            <button type="button" className="pull-request-view-action"
                aria-label="Previous unreviewed" disabled={previousFile === null}
                title={navigationHint ?? "Previous unreviewed file, skipping viewed and skipped files (K)"}
                aria-describedby={navigationHint ? hintId : undefined}
                onClick={() => { if (previousFile !== null) { chooseFile(previousFile) } }}>
                ← Previous
            </button>
            {/* How far the reader has to go, in the terms of every other
                count; mounted throughout, so a change is announced. */}
            <span className="pr-files-left" role="status">
                {left && <><span aria-hidden="true">{left.text}</span><span className="sr-only">{left.label}</span></>}
            </span>
            <button type="button" className="pull-request-view-action"
                aria-label="Next unreviewed" disabled={nextFile === null}
                title={navigationHint ?? "Next unreviewed file, skipping viewed and skipped files (J)"}
                aria-describedby={navigationHint ? hintId : undefined}
                onClick={() => { if (nextFile !== null) { chooseFile(nextFile) } }}>
                Next →
            </button>
            {navigationHint && <span id={hintId} className="sr-only">{navigationHint}</span>}
        </nav>
    )
    const selection = {
        path: selectedPath,
        onSelect: chooseFile,
        controls: fileNavigation(fileNavigationHintId, "pr-file-navigation"),
        trailing: <>
            {actions}
            <button type="button" className="pull-request-view-action pr-keys-control" aria-haspopup="dialog"
                title="Keyboard shortcuts (?)" onClick={() => setKeysOpen(true)}>Keys</button>
        </>,
    }
    useLayoutEffect(() => {
        if (!visible || !jump) { return }
        const key = fileKeysByPath(detail.files).get(jump.path) ?? jump.path
        diffRef.current?.reveal(key)
        if (jump.kind === "file") {
            // The file itself: its section at the top, its heading focused.
            const frame = requestAnimationFrame(() => {
                const section = diffRef.current?.section(key)
                const port = section ? workspaceScrollPort(section) : null
                if (section && port) {
                    port.scrollTop += section.getBoundingClientRect().top - port.getBoundingClientRect().top -
                        (parseFloat(getComputedStyle(section).getPropertyValue("--diff-sticky-top")) || 0)
                }
                if (section) { diffRef.current?.focusHeading(key) }
                onJumpFinished?.(section !== null && section !== undefined)
            })
            return () => cancelAnimationFrame(frame)
        }
        const frame = requestAnimationFrame(() => {
            const attribute = jump.kind === "thread" ? "data-review-thread" : "data-review-draft"
            const target = Array.from(filesRoot.current?.querySelectorAll<HTMLElement>(`[${attribute}]`) ?? [])
                .find((item) => item.getAttribute(attribute) === jump.id)
            if (target) {
                const port = workspaceScrollPort(target)
                if (port) { port.scrollTop += target.getBoundingClientRect().top - port.getBoundingClientRect().top -
                    (parseFloat(getComputedStyle(target).getPropertyValue("--diff-sticky-top")) || 0) }
                target.focus({ preventScroll: true })
            }
            onJumpFinished?.(target !== undefined)
        })
        return () => cancelAnimationFrame(frame)
    }, [visible, jump, onJumpFinished, detail.files])
    // Single-key review: `j`/`k` step through unreviewed files, `v` marks the
    // current file viewed and moves on (or unmarks it and stays), as its
    // Viewed box and its mark in the tree do, `n`/`p` go to the next and
    // previous unresolved thread, and `?` opens the key sheet. Only while Files shows, never while the reader types
    // or a dialog is open, and only for a key pressed within the pull-request
    // view or with nothing focused.
    const shortcuts = useLatest({
        step: (direction: 1 | -1) => {
            const target = direction === 1 ? nextFile : previousFile
            if (target !== null) { chooseFile(target) }
        },
        toggleViewed: () => {
            const file = detail.files[selectedIndex]
            const state = currentProgress?.files.find((item) => item.path === selectedPath)?.state
            if (!file || state === undefined) { return }
            markFile(file, state !== "viewed")
        },
        nextThread: () => onNextThread?.(),
        previousThread: () => onPreviousThread?.(),
        keys: () => setKeysOpen(true),
    })
    useEffect(() => {
        if (!visible || typeof document === "undefined" || !document.addEventListener) { return }
        const onKey = (event: globalThis.KeyboardEvent) => {
            if (event.defaultPrevented) { return }
            const target = event.target as Element | null
            const view = filesRoot.current?.closest(".pull-request-view")
            const within = !target || target === document.body || view?.contains(target)
            if (!within || document.querySelector("dialog[open]")) { return }
            // A checkbox or radio takes no text: `v` on the Viewed box marks.
            const typing = Boolean(target?.closest?.(
                "input:not([type=checkbox]):not([type=radio]), textarea, select, [contenteditable]"))
            const action = reviewShortcut(event, typing)
            if (action === null) { return }
            event.preventDefault()
            if (action === "nextFile") { shortcuts.current.step(1) }
            else if (action === "previousFile") { shortcuts.current.step(-1) }
            else if (action === "toggleViewed") { shortcuts.current.toggleViewed() }
            else if (action === "nextThread") { shortcuts.current.nextThread() }
            else if (action === "previousThread") { shortcuts.current.previousThread() }
            else { shortcuts.current.keys() }
        }
        document.addEventListener("keydown", onKey)
        return () => document.removeEventListener("keydown", onKey)
    }, [visible, shortcuts])

    // Focus follows the selection when it would otherwise be lost: from the
    // section a change hides (the Viewed box just ticked, a line's control)
    // or from nowhere (`v`, `j` with nothing focused), it moves to the new
    // file's heading, without scrolling past what the selection did. In the
    // tree or the toolbar it stays (*Single-File Review Presentation*).
    const shownPath = useRef(selectedPath)
    useLayoutEffect(() => {
        const previous = shownPath.current
        if (previous === selectedPath) { return }
        shownPath.current = selectedPath
        if (!visible || typeof document === "undefined") { return }
        const leaving = diffRef.current?.section(previous) ?? null
        if (focusFollowsSelection(document.activeElement, document.body, leaving)) {
            diffRef.current?.focusHeading(selectedPath)
        }
    }, [visible, selectedPath])

    // Each file a progress read shows skipped that the read before it did not
    // collapses, once, before it paints (`review-skip-patterns` design D10):
    // on opening, after the patterns change, and after a Skip, here or in
    // another view. So does each file it first flags generated, which starts
    // collapsed but stays a file to review (`pull-request-viewer`:
    // *Generated Files Are Collapsed*). Compared by path with the last read
    // the files section had, whichever detail each was for, so a file a push
    // leaves skipped or generated keeps whatever the reader made of its
    // section; and a failed read, which leaves no progress, is no read to
    // compare with. Nothing ever expands a section here: the reader's own
    // toggle does.
    const lastProgressRef = useRef<ReviewProgress | null>(null)
    useLayoutEffect(() => {
        if (progress === null) { return }
        const previous = lastProgressRef.current
        lastProgressRef.current = progress
        const paths = new Set([...newlySkipped(previous, progress), ...newlyGenerated(previous, progress)])
        if (paths.size === 0) { return }
        for (const file of detail.files) {
            if (paths.has(fileKey(file))) { diffRef.current?.collapse(file) }
        }
    }, [progress, detail.files])

    // Each file's slots, built through a cache keyed on that file's own
    // inputs (`fileSlotSignature`), so a mark, its time in flight and the
    // progress read after it rebuild only the marked file's slots, and every
    // other file's section skips its render (`pull-request-viewer`: *Review
    // Marks Re-render Only the Marked File*; design D5). The handlers go
    // through a latest-ref, so a cached slot never calls a stale one.
    const page = detail.row.url
    // The lines a drag on one file's comment controls has chosen so far,
    // highlighted until it opens a comment over them (design D2, D3).
    const [selecting, setSelecting] = useState<FileSlotInputs["selecting"]>(null)
    const selectRange = useCallback((path: string, range: LineRange | null) => {
        setSelecting(range === null ? null : { path, ...range })
    }, [])
    const inputs: FileSlotInputs = useMemo(
        () => ({
            progress,
            byPath,
            head,
            base,
            page,
            reference,
            pending,
            hunkPending,
            includePending,
            failed,
            threads: split.byFile,
            repliesByThread: draftAnchors.repliesByThread,
            linked,
            inlineAffordances:
                editor !== null &&
                (editor.placing?.kind === "inline" ||
                    (editor.placing === null &&
                        editor.editable &&
                        editor.canInline &&
                        !editor.atItemLimit)),
            composing: editor?.composing ?? null,
            selecting,
            inlineDrafts: draftAnchors.inlineByFile,
            unplacedInline: draftAnchors.unplacedInlineByFile,
        }),
        [
            progress,
            byPath,
            head,
            base,
            page,
            reference,
            pending,
            hunkPending,
            includePending,
            failed,
            split.byFile,
            linked,
            editor,
            selecting,
            draftAnchors,
        ],
    )
    const handlers = useLatest<SlotHandlers>({ markFile, markHunk, includeFile, selectRange })
    const [slotCache] = useState(() => createSlotCache<FileSlots>())
    useEffect(() => {
        slotCache.retain(detail.files.map(fileKey))
    }, [slotCache, detail.files])
    const fileSlots = useCallback(
        (file: DiffFile) =>
            slotCache.get(fileKey(file), fileSlotSignature(file, inputs), () =>
                buildFileSlots(file, inputs, handlers),
            ),
        [slotCache, inputs, handlers],
    )

    const unlisted = unlistedFilesText(detail.unlistedFiles, reference.provider)
    const attributesChanged = changesGitattributes(detail)
    const total = detail.files.length + detail.unlistedFiles
    const selectedFile = detail.files.find((file) => fileKey(file) === selectedPath) ?? null
    const hasBar = selectedFile !== null
    // The stepping controls and the Viewed box are drawn twice, of which the
    // pane's width shows one (*Narrow Panes Keep the Diff in View*). As the
    // width crosses over, focus on the copy being hidden moves to the copy
    // being shown, which the browser would otherwise drop to the page. And
    // the bar's height is published, for the room a focused control keeps
    // above it.
    useEffect(() => {
        const root = filesRoot.current
        if (!root || typeof ResizeObserver === "undefined") { return }
        const bar = root.querySelector<HTMLElement>(":scope > .pr-files-bar")
        let last: HTMLElement | null = null
        const onFocus = (event: FocusEvent) => {
            const target = event.target as HTMLElement | null
            last = target?.matches?.(STANDING_COPIES) ? target : null
        }
        root.addEventListener("focusin", onFocus)
        const observer = new ResizeObserver(() => {
            root.style.setProperty("--pr-files-bar-height", `${bar?.offsetHeight ?? 0}px`)
            const lost = last
            if (!lost || lost.getClientRects().length > 0) { return }
            const active = document.activeElement
            if (active !== null && active !== lost && active !== document.body) { return }
            shownCounterpart(
                lost.getAttribute("aria-label"),
                Array.from(root.querySelectorAll<HTMLElement>(STANDING_COPIES)),
                (element) => element.getAttribute("aria-label"),
                (element) => element.getClientRects().length > 0,
            )?.focus()
        })
        observer.observe(root)
        if (bar) { observer.observe(bar) }
        return () => {
            root.removeEventListener("focusin", onFocus)
            observer.disconnect()
        }
    }, [hasBar])

    return (
        <section className="pull-request-view-files" ref={filesRoot}>
            {/* The Files tab already names the section and its count. */}
            <h2 className="sr-only">Files changed {total}</h2>
            {unlisted && <p className="pull-request-view-note">{unlisted}</p>}
            {attributesChanged && <p className="pull-request-view-note pr-gitattributes-note">
                {GITATTRIBUTES_NOTE}
            </p>}
            {notice}
            {changedWords && <p className="pull-request-view-note pr-changed-notice">
                <span id={changedNoticeId}>{changedWords.text}</span>{" "}
                <button type="button" className="pr-notice-action" aria-describedby={changedNoticeId}
                    onClick={showChanged}>
                    {changedWords.show}
                </button>{" "}
                <button type="button" className="pr-notice-action" aria-label="Dismiss the changed files notice"
                    onClick={dismissChanged}>Dismiss</button>
            </p>}
            {importWords && <p className="pull-request-view-note pr-import-notice">
                <span id={importNoticeId}>{importWords.text}</span>{" "}
                <button type="button" className="pr-notice-action" aria-describedby={importNoticeId}
                    onClick={() => { void importViewed() }}>
                    {importWords.mark}
                </button>{" "}
                <button type="button" className="pr-notice-action" aria-label={importWords.dismiss}
                    onClick={dismissImport}>Dismiss</button>
            </p>}
            {detail.files.length === 0 ? (
                <>
                    {actions && <div className="diff-toolbar">
                        <span className="diff-toolbar-trailing">{actions}</span>
                    </div>}
                    <p className="pull-request-view-empty">This pull request changes no files.</p>
                </>
            ) : (
                <DiffView
                    visible={visible}
                    navigation={navigation}
                    selection={selection}
                    key={referenceKey(reference)}
                    files={detail.files}
                    sideNames={sideNames}
                    loadFile={loadFile}
                    fileSlots={fileSlots}
                    readImage={readImage}
                    readText={readText}
                    imageReads={loading?.preferences?.autoShowImages ? "nearView" : "onRequest"}
                    automaticReads={loading?.controller}
                    automaticReady={currentProgress !== null}
                    onImageUndrawable={linkToHost}
                    zoomImage={zoomImage}
                    ref={diffRef}
                />
            )}
            {split.unlisted.length > 0 && (
                <section className="pull-request-view-unlisted-threads">
                    <h3 className="pull-request-view-subheading">Comments on files not listed</h3>
                    <ReviewThreads
                        threads={split.unlisted}
                        reference={reference}
                        repliesByThread={draftAnchors.repliesByThread}
                    />
                </section>
            )}
            <DetachedDrafts anchors={draftAnchors} reference={reference} />
            {/* Below 640px of pane width, file stepping and the selected
                file's Viewed control, pinned to the pane's bottom in thumb
                reach and after the diff in reading order; on a wide pane it
                draws nothing (*Narrow Panes Keep the Diff in View*). */}
            {selectedFile && (
                <div className="pr-files-bar">
                    {fileNavigation(fileBarHintId, "pr-file-navigation pr-files-bar-navigation")}
                    <ViewedBox
                        path={selectedPath}
                        mark={viewedMark(inputs.byPath.get(selectedPath), fileHunkStates(inputs, selectedPath))}
                        pending={pending.get(selectedPath)}
                        onChange={(viewed) => markFile(selectedFile, viewed)}
                    />
                </div>
            )}
            {keysOpen && <ReviewKeysSheet onClose={() => setKeysOpen(false)} />}
        </section>
    )
}

/// The controls Files draws twice, in the diff toolbar and in the bottom bar,
/// one copy shown by the pane's width: the stepping buttons and the Viewed
/// boxes (*Narrow Panes Keep the Diff in View*).
const STANDING_COPIES = ".pr-file-navigation button, .pull-request-view-viewed input"

/// The Files toolbar's first control the reader can reach: enabled, and
/// shown (on a narrow pane the stepping controls' toolbar copy is not).
function toolbarControl(root: Element | null): HTMLElement | null {
    const elements = (node: Node): Element[] => Array.from(node.childNodes)
        .filter((child): child is Element => child.nodeType === 1)
        .flatMap((child) => [child, ...elements(child)])
    const toolbar = root && elements(root)
        .find((element) => (element.getAttribute("class") ?? "").split(/\s+/).includes("diff-toolbar"))
    if (!toolbar) { return null }
    const control = elements(toolbar).find((element) =>
        ["button", "input", "select"].includes(element.localName) && !element.hasAttribute("disabled") &&
        element.getClientRects().length > 0)
    return (control as HTMLElement | undefined) ?? null
}

/// What a file's slots do, read at the time they do it.
interface SlotHandlers {
    markFile: (file: DiffFile, viewed: boolean) => void
    markHunk: (file: DiffFile, index: number, viewed: boolean) => void
    includeFile: (file: DiffFile, included: boolean) => void
    /// Records the range a drag on file `path`'s comment controls has chosen
    /// so far, or that none is being chosen.
    selectRange: (path: string, range: LineRange | null) => void
}

/// One file's slots (`DiffView`'s `FileSlots`):
///
/// - its header extra: the viewed mark, and Skip or Review;
/// - its hunk slots, for a file whose hunk states the progress gives for this
///   detail: a checkbox in each hunk's heading, a "Mark hunk viewed" row
///   ending a long unviewed one, and every viewed hunk folded. A mark in
///   flight, of the hunk or of its whole file, shows its new state at once;
/// - its preamble: a link to its diff on the host for a file too large to
///   preview, an image file stored in Git LFS or one whose versions cannot
///   all be shown (*A too-large file links to its diff on the host*), above
///   its review threads that its diff cannot render on their line — outdated,
///   without a line, or on a line the diff does not render;
/// - its line slots: every other review thread, on its side-qualified line
///   (a range on its last line),
///   the reviewer's placed draft comments, and the line's comment affordance
///   while inline comments are offered (`pull-request-viewer`: *Changed Files
///   in the Pull-Request View*).
///
/// THE INVARIANT: every value read here for `file`, apart from `handlers`,
/// appears in `fileSlotSignature` (`src/pullRequestView.ts`), which is what
/// the cache keys these slots on. A new input here goes into that signature in
/// the same change, or the file's slots go stale. The handlers are read
/// through their ref when a control is used, never when the slots are built.
/// One side-qualified line's combined thread, draft and affordance content.
interface LineSlotParts {
    side: DiffSide
    line: number
    threads: ReactNode[]
    items: PlacedInlineItem[]
}

function buildFileSlots(
    file: DiffFile,
    inputs: FileSlotInputs,
    handlers: { readonly current: SlotHandlers },
): FileSlots {
    const key = fileKey(file)
    const { reference } = inputs
    const fileProgress = inputs.byPath.get(key)
    const states = fileHunkStates(inputs, key)

    const headerExtra = (
        <ViewedToggle
            path={key}
            mark={viewedMark(fileProgress, states)}
            generated={fileProgress?.generated ?? false}
            skip={skipMark(fileProgress)}
            pending={inputs.pending.get(key)}
            including={inputs.includePending.get(key)}
            error={inputs.failed.get(key)}
            onChange={(viewed) => handlers.current.markFile(file, viewed)}
            onInclude={(included) => handlers.current.includeFile(file, included)}
        />
    )

    let hunks: HunkSlots | undefined
    if (states !== null) {
        const whole = inputs.pending.get(key)
        const viewedAt = (index: number) =>
            inputs.hunkPending.get(hunkMarkKey(key, index)) ?? whole ?? states[index] === true
        hunks = {
            folded: new Set(states.flatMap((_, index) => (viewedAt(index) ? [index] : []))),
            heading: (index, hunk) =>
                index < states.length && (
                    <HunkToggle
                        label={hunkMarkLabel(key, hunk)}
                        viewed={viewedAt(index)}
                        busy={inputs.hunkPending.has(hunkMarkKey(key, index)) || whole !== undefined}
                        onChange={(viewed) => handlers.current.markHunk(file, index, viewed)}
                    />
                ),
            end: (index, hunk) =>
                index < states.length &&
                endRowFor(hunk.lines.length, viewedAt(index)) && (
                    <button
                        type="button"
                        className="diff-hunk-action"
                        aria-label={`Mark hunk viewed: ${key}, from ${hunkFirstLine(hunk)}`}
                        onClick={() => handlers.current.markHunk(file, index, true)}
                    >
                        Mark hunk viewed
                    </button>
                ),
        }
    }

    const threads = inputs.threads.get(key)
    // A thread or draft comment the diff cannot render on its line keeps the
    // preamble, where its anchor is stated, rather than disappearing inside
    // the diff.
    const rendered = renderedLines(file, hunks?.folded)
    const anchors = anchorThreads(threads ?? [], file, hunks?.folded, rendered)
    const drafts = anchorInlineDrafts(
        inputs.inlineDrafts.get(key) ?? [],
        file,
        hunks?.folded,
        rendered,
    )
    const unplaced = inputs.unplacedInline.get(key) ?? []
    const image = isImageFile(file) && (isLfsPointerFile(file) || inputs.linked.has(key))
    const host =
        file.content.kind === "tooLarge" || image
            ? hostFileLink(reference.provider, inputs.page, file)
            : null
    const preamble =
        host ||
        drafts.preamble.length > 0 ||
        unplaced.length > 0 ||
        anchors.preamble.length > 0 ? (
            <>
                {host && (
                    <p className="pull-request-view-host-file">
                        <ContentLink href={host} reference={reference}>
                            View this file on {PROVIDER_NAMES[reference.provider]}
                        </ContentLink>
                    </p>
                )}
                {(drafts.preamble.length > 0 || unplaced.length > 0) && (
                    <div className="pull-request-view-draft-items">
                        {drafts.preamble.map((item) => (
                            <DraftItemCard key={item.id} item={item} reference={reference} file={file} />
                        ))}
                        {unplaced.map((item) => (
                            <UnplacedInlineDraft key={item.id} item={item} reference={reference} />
                        ))}
                    </div>
                )}
                {anchors.preamble.length > 0 && (
                    <ReviewThreads
                        threads={anchors.preamble}
                        reference={reference}
                        repliesByThread={inputs.repliesByThread}
                        file={file}
                        inFile
                    />
                )}
            </>
        ) : null
    let line: LineSlot | undefined
    let lineAction: LineAction | undefined
    let range: LineRangeHighlight | undefined
    if (anchors.slots.length > 0 || drafts.slots.length > 0 || inputs.inlineAffordances) {
        const entries: LineSlotEntry<ReactNode>[] = []
        const byPlace = new Map<string, LineSlotParts>()
        for (const slot of anchors.slots) {
            byPlace.set(`${slot.side}\u0000${slot.line}`, {
                side: slot.side,
                line: slot.line,
                threads: [
                    <ReviewThreads
                        key="threads"
                        threads={slot.threads}
                        reference={reference}
                        repliesByThread={inputs.repliesByThread}
                        file={file}
                        inFile
                    />,
                ],
                items: [],
            })
        }
        for (const slot of drafts.slots) {
            const place = `${slot.side}\u0000${slot.line}`
            const sitting = byPlace.get(place)
            if (sitting) { sitting.items = [...slot.items] }
            else
                { byPlace.set(place, {
                    side: slot.side,
                    line: slot.line,
                    threads: [],
                    items: [...slot.items],
                }) }
        }
        // The lines that offer a comment: one per row, on a context line's
        // new side. They offer it as a gutter action on hover, never as a
        // row of their own; a line gets a slot only for content — a thread,
        // a draft, or the one editor that is open.
        const offered = commentableLines(file, hunks?.folded)
        if (inputs.inlineAffordances) {
            const onSelecting = (chosen: LineRange | null) => handlers.current.selectRange(key, chosen)
            lineAction = (side, lineNo) =>
                offered[side].has(lineNo) ? (
                    <LineCommentAction path={key} file={file} side={side} line={lineNo}
                        onSelecting={onSelecting} />
                ) : null
        }
        const composing =
            inputs.composing?.path === key && offered[inputs.composing.side].has(inputs.composing.line)
                ? inputs.composing
                : null
        // The lines a drag is choosing, else those the open comment covers
        // (`pull-request-actions`: *A Range Is Chosen on Its Lines*).
        range = highlightedRange(file, key, inputs.selecting, composing) ?? undefined
        if (composing) {
            const place = `${composing.side}\u0000${composing.line}`
            if (!byPlace.has(place)) {
                byPlace.set(place, {
                    side: composing.side,
                    line: composing.line,
                    threads: [],
                    items: [],
                })
            }
        }
        for (const slot of byPlace.values()) {
            const open = composing?.side === slot.side && composing.line === slot.line
            entries.push([
                slot.side,
                slot.line,
                <>
                    {slot.items.length > 0 && (
                        <div className="pull-request-view-draft-items">
                            {slot.items.map((item) => (
                                <DraftItemCard key={item.id} item={item} reference={reference} file={file} />
                            ))}
                        </div>
                    )}
                    {/* Keyed by its line, so an editor opened anew, which
                        starts from the editor's emptied text, is a new one
                        wherever the slot it lands in sat before. */}
                    {open && <LineComposer key={`${slot.side}:${slot.line}`} path={key} side={slot.side}
                        line={slot.line}
                        choices={rangeLines(file, slot.side, slot.line)}
                        suggest={reference.provider === "github" && slot.side === "new"} />}
                    {slot.threads}
                </>,
            ])
        }
        line = lineSlotLookup(entries)
    }

    return { headerExtra, preamble, hunks, line, lineAction, range }
}

const NO_DRAFT_ITEMS: readonly DraftItem[] = []

/// One side-qualified line's gutter action, drawn by the diff on hover or
/// focus: a comment icon that opens the line's editor, or, while an unplaced
/// or moved comment is choosing a line, the icon that places it here. Its
/// accessible name says which, and names the side and line.
///
/// Under a fine pointer it also chooses a range (`pull-request-actions`: *A
/// Range Is Chosen on Its Lines*; design D2): pressed and dragged over other
/// lines' controls or number cells of its side, it opens a comment over the
/// lines from it to the one released over; shift-clicked while a comment is
/// open in its file, it re-ranges that comment to it. `lineRangeGesture.ts`
/// decides both. A plain click opens a one-line comment, as it always has.
function LineCommentAction({
    path,
    file,
    side,
    line,
    onSelecting,
}: {
    path: string
    file: DiffFile
    side: DiffSide
    line: number
    onSelecting: (range: LineRange | null) => void
}) {
    const editor = useDraftItemsEditorContext()
    // The comment control is drawn, which a drag needs to go on: placing, a
    // block or the item limit withdraws it while this stays mounted.
    const offered = editor !== null && editor.placing === null && editor.editable && editor.canInline &&
        !editor.atItemLimit
    const gesture = useRangeDrag(onSelecting, offered)
    if (!editor) { return null }
    const place = editor.placing
    if (place !== null && place.kind !== "inline") { return null }
    if (place?.kind === "inline") {
        const item = editor.draft?.items.find((candidate) => candidate.id === place.itemId)
        if (!item || !isInlineItem(item)) { return null }
        const label = `Place comment on ${side} line ${line} of ${path}`
        return (
            <button
                type="button"
                className="pull-request-line-comment pull-request-line-comment--place"
                aria-label={label}
                title="Place comment here"
                disabled={editor.itemBusy !== null}
                onClick={() => void editor.moveInline(item, { path, side, line })}
            >
                <CommentIcon width={14} height={14} />
            </button>
        )
    }
    if (!editor.editable || !editor.canInline || editor.atItemLimit) { return null }
    const pressed: LinePlace = { side, line }
    return (
        <button
            type="button"
            className="pull-request-line-comment"
            aria-label={`Comment on ${side} line ${line} of ${path}`}
            title="Comment on this line"
            // A shift-click extends no text selection across the diff.
            onMouseDown={(event) => { if (event.shiftKey) { event.preventDefault() } }}
            onPointerDown={(event) => gesture.press(event)}
            onPointerMove={(event) => gesture.move(event, (over, held) => dragRange(file, pressed, over, held))}
            onPointerUp={(event) => {
                const range = gesture.release(event)
                if (range !== null) {
                    editor.beginComposing({ path, side, line: range.line, startLine: range.startLine })
                }
            }}
            onPointerCancel={(event) => gesture.abandon(event)}
            onLostPointerCapture={(event) => gesture.abandon(event)}
            onClick={(event) => {
                if (gesture.answered(event)) { return }
                if (event.shiftKey && !coarsePointer()) {
                    const anchor = shiftClickAnchor(file, path, pressed, editor.composing)
                    if (anchor === "ignore") { return }
                    if (anchor !== null) {
                        editor.rangeComposing(anchor)
                        return
                    }
                }
                editor.beginComposing({ path, side, line })
            }}
        >
            <CommentIcon width={14} height={14} />
        </button>
    )
}

/// One drag under way from a line's comment control.
interface RangeDrag {
    pointerId: number
    target: HTMLElement
    /// The range chosen so far; null while it covers the pressed line alone.
    range: LineRange | null
    /// The animation frame that will publish `range`, if one is pending.
    frame: number | null
    /// Removes the Escape listener the drag holds.
    unlisten: () => void
}

/// A line control's drag across lines (design D2): pointer capture on a
/// primary press under a fine pointer, the range published to the host for
/// its highlight at most once per animation frame (every publish rebuilds the
/// file's slots, so a fast drag over a long file must not re-render it per
/// event), and one end however the drag ends. Releasing answers the chosen
/// range, which the caller opens a comment over; a release with no button
/// down seen on a move, Escape, a cancelled pointer, a lost capture and an
/// unmount all end it with nothing. A frame that never comes (rAF stalls in a
/// hidden window) costs only the highlight: the release still answers the
/// range. The click a drag ends in, or one that follows Escape, is the
/// drag's: `answered` swallows it, but never a keyboard's click, and the next
/// press forgets it. A control withdrawn mid-drag (`offered` false) ends it.
function useRangeDrag(onSelecting: (range: LineRange | null) => void, offered: boolean) {
    const drag = useRef<RangeDrag | null>(null)
    const swallow = useRef(false)
    const publish = useLatest(onSelecting)
    const stop = useCallback(() => {
        const held = drag.current
        if (held === null) { return }
        drag.current = null
        if (held.frame !== null) { cancelAnimationFrame(held.frame) }
        held.unlisten()
        if (held.target.hasPointerCapture?.(held.pointerId)) { held.target.releasePointerCapture(held.pointerId) }
        publish.current(null)
    }, [publish])
    // A control that leaves mid-drag hears no release, so it clears the
    // highlight it set; so does one withdrawn in place.
    useEffect(() => stop, [stop])
    useEffect(() => {
        if (!offered) { stop() }
    }, [offered, stop])
    const schedule = (held: RangeDrag) => {
        if (typeof requestAnimationFrame !== "function") {
            publish.current(held.range)
            return
        }
        held.frame ??= requestAnimationFrame(() => {
            held.frame = null
            if (drag.current === held) { publish.current(held.range) }
        })
    }
    return {
        press(event: ReactPointerEvent<HTMLElement>) {
            swallow.current = false
            stop()
            if (event.button !== 0 || event.shiftKey || event.altKey || event.ctrlKey ||
                event.metaKey || event.pointerType === "touch" || coarsePointer()) { return }
            const onKey = (key: KeyboardEvent) => {
                if (key.key !== "Escape") { return }
                key.preventDefault()
                key.stopPropagation()
                swallow.current = true
                stop()
            }
            window.addEventListener("keydown", onKey, true)
            drag.current = {
                pointerId: event.pointerId,
                target: event.currentTarget,
                range: null,
                frame: null,
                unlisten: () => window.removeEventListener("keydown", onKey, true),
            }
            event.currentTarget.setPointerCapture?.(event.pointerId)
        },
        move(
            event: ReactPointerEvent<HTMLElement>,
            choose: (over: LinePlace | null, held: LineRange | null) => LineRange | null,
        ) {
            const held = drag.current
            if (held?.pointerId !== event.pointerId) { return }
            // The release went somewhere this control never heard of.
            if ((event.buttons & 1) === 0) {
                stop()
                return
            }
            const next = choose(linePlaceAt(event.clientX, event.clientY, event.currentTarget), held.range)
            if (sameRange(next, held.range)) { return }
            held.range = next
            schedule(held)
        },
        release(event: ReactPointerEvent<HTMLElement>): LineRange | null {
            const held = drag.current
            if (held?.pointerId !== event.pointerId) { return null }
            stop()
            if (held.range !== null) { swallow.current = true }
            return held.range
        },
        abandon(event: ReactPointerEvent<HTMLElement>) {
            if (drag.current?.pointerId === event.pointerId) { stop() }
        },
        /// Whether this click is the one a drag or Escape already answered.
        answered(event: ReactMouseEvent<HTMLElement>): boolean {
            if (!swallow.current) { return false }
            swallow.current = false
            return event.detail !== 0
        },
    }
}

/// Whether the primary pointer is coarse, where neither range gesture is
/// offered and the start-line choice is the way to a range.
function coarsePointer(): boolean {
    return typeof window !== "undefined" && window.matchMedia?.("(pointer: coarse)").matches === true
}

/// The line under the point, read off the diff's number cells and line
/// actions in the same file section as `from`; null over anything else.
function linePlaceAt(x: number, y: number, from: Element): LinePlace | null {
    const hit = document.elementFromPoint(x, y)
    const section = from.closest("[data-file-key]")
    if (!hit || !section || hit.closest("[data-file-key]") !== section) { return null }
    const marked = hit.closest("[data-line-action], [data-line-number]")
    return parseLinePlace(marked?.getAttribute("data-line-action") ?? marked?.getAttribute("data-line-number"))
}

function sameRange(a: LineRange | null, b: LineRange | null): boolean {
    return a === b || (a !== null && b !== null && a.side === b.side && a.startLine === b.startLine &&
        a.line === b.line)
}

/// The open new-comment editor beneath the line it sits on. It lives in the
/// draft editor's state, not here, so it survives this slot re-rendering or
/// the affordances turning off while the reviewer types, and its text moves
/// with it when a gesture moves it to another line. "From line" widens the
/// comment to a range of earlier lines of the same hunk and side, and shows
/// the range a gesture chose; on GitHub's new side, Suggest change quotes the
/// range in a suggested-change block the author can apply.
function LineComposer({
    path,
    side,
    line,
    choices,
    suggest,
}: {
    path: string
    side: DiffSide
    line: number
    choices: readonly { line: number; text: string }[]
    suggest: boolean
}) {
    const editor = useDraftItemsEditorContext()
    if (!editor) { return null }
    const open = editor.composing
    const start = open?.path === path && open.side === side && open.line === line
        ? (open.startLine ?? line)
        : line
    const first = choices.some((choice) => choice.line === start) ? start : line
    const range = first < line ? first : null
    const label = range === null
        ? `Comment on ${side} line ${line} of ${path}`
        : `Comment on ${side} lines ${range}–${line} of ${path}`
    const quoted = choices.filter((choice) => choice.line >= first)
    const body = editor.composingBody
    return (
        <div className="pull-request-composer-line">
            {choices.length > 1 && (
                <label className="pull-request-composer-range">
                    From line{" "}
                    <select value={first} onChange={(event) => {
                        const chosen = Number(event.currentTarget.value)
                        editor.rangeComposing({ path, side, line, startLine: chosen < line ? chosen : null })
                    }}>
                        {choices.map((choice) => (
                            <option key={choice.line} value={choice.line}>{choice.line}</option>
                        ))}
                    </select>
                    {" "}to {line}
                </label>
            )}
            <DraftItemEditor
                label={label}
                initial={body.current}
                onBodyChange={(text) => { body.current = text }}
                submitLabel="Add comment"
                errorId="new"
                tools={suggest && quoted.length > 0 ? (append) => (
                    <button type="button" className="pull-request-view-action"
                        onClick={() => append(suggestionBlock(quoted))}>
                        Suggest change
                    </button>
                ) : undefined}
                onSubmit={(text) => editor.addInline(
                    range === null ? { path, side, line } : { path, side, line, startLine: range }, text)}
                onCancel={editor.cancelComposing}
            />
        </div>
    )
}

/// An unplaced inline comment in its former file's preamble: its prose and
/// former anchor, with an explicit current-line choice. It is never moved by
/// path, line number or text.
function UnplacedInlineDraft({
    item,
    reference,
}: {
    item: UnplacedInlineItem
    reference: PullRequestReference
}) {
    return <DraftItemCard item={item} reference={reference} />
}

/// Draft items no listed file can hold: an unplaced comment whose former path
/// is not listed, a placed comment whose file has left the detail, a reply
/// whose former target is gone, and a reply whose target thread is not in this
/// detail. They follow the files, each naming its former anchor or target.
function DetachedDrafts({
    anchors,
    reference,
}: {
    anchors: DraftAnchors
    reference: PullRequestReference
}) {
    const inline = anchors.inlineAfter
    if (inline.length === 0 && anchors.unplacedReplies.length === 0 && anchors.orphanReplies.length === 0) {
        return null
    }
    return (
        <section
            className="pull-request-view-detached-drafts"
            aria-label="Draft comments and replies not placed"
        >
            {inline.length > 0 && (
                <div className="pull-request-view-draft-after">
                    <h3 className="pull-request-view-subheading">Draft comments to place</h3>
                    {inline.map((item) => (
                        <DraftItemCard key={item.id} item={item} reference={reference} />
                    ))}
                </div>
            )}
            <ThreadlessReplyDrafts anchors={anchors} reference={reference} />
        </section>
    )
}

const NO_PENDING: ReadonlyMap<string, boolean> = new Map()
const NO_FAILURES: ReadonlyMap<string, string> = new Map()
const NO_KEYS: ReadonlySet<string> = new Set()

function without<V>(map: ReadonlyMap<string, V>, key: string): ReadonlyMap<string, V> {
    if (!map.has(key)) { return map }
    const next = new Map(map)
    next.delete(key)
    return next
}

/// Marks and unmarks files, and hunks of them, viewed through the service,
/// and includes files the skip patterns match in the review or excludes them
/// again, naming the head and base commits of the detail the view rendered;
/// the service computes every key from its cached detail
/// (`pull-request-viewer`: *Review Progress*). A file or hunk being marked
/// shows its new state until the progress that follows the mark lands, and a
/// file being included shows its control busy. A refused mark or inclusion
/// says why in the file's header until the file or one of its hunks is marked
/// or included again or a new detail arrives, and asks for no read. When the
/// progress that follows a mark the reader made here shows its file viewed,
/// `completed` is told, with whether the mark was the file's own or one of
/// its hunks', and nothing else ever tells it: an inclusion never completes a
/// file, and neither does a quiet mark, an import's, which leaves the file as
/// it is shown. `settled`, when given, hears whether the mark was saved and
/// the progress after it read.
function useReviewMarks(
    reference: PullRequestReference,
    detail: PullRequestDetail,
    reloadProgress: () => Promise<ReviewProgress | null>,
    completed: (file: DiffFile, through: "file" | "hunk") => void,
) {
    const [pending, setPending] = useState(NO_PENDING)
    const [hunkPending, setHunkPending] = useState(NO_PENDING)
    const [includePending, setIncludePending] = useState(NO_PENDING)
    const [failed, setFailed] = useState(NO_FAILURES)

    useEffect(() => {
        setFailed(NO_FAILURES)
    }, [detail])

    const { headCommit: head, baseCommit: base } = detail
    // One mark's write, the progress read after it, and what follows: a
    // completed file collapses, a refusal says why, and the mark in flight
    // ends either way.
    const settle = useCallback(
        (
            file: DiffFile,
            mark: "file" | "hunk" | null,
            write: Promise<void>,
            done: () => void,
            settled?: (saved: boolean) => void,
        ) => {
            const key = fileKey(file)
            setFailed((current) => without(current, key))
            write
                .then(() => reloadProgress())
                .then(
                    (next) => {
                        const shown = { headCommit: head, baseCommit: base }
                        if (mark !== null && fileViewedIn(next, shown, key)) { completed(file, mark) }
                        settled?.(true)
                    },
                    (err: unknown) => {
                        setFailed((current) =>
                            new Map(current).set(key, `Not saved: ${errorText(err)}`),
                        )
                        settled?.(false)
                    },
                )
                .finally(done)
        },
        [head, base, reloadProgress, completed],
    )

    const markFile = useCallback(
        (file: DiffFile, viewed: boolean, quiet = false, settled?: (saved: boolean) => void) => {
            const key = fileKey(file)
            setPending((current) => new Map(current).set(key, viewed))
            settle(
                file,
                viewed && !quiet ? "file" : null,
                setFileViewed(reference, key, viewed, head, base),
                () => setPending((current) => without(current, key)),
                settled,
            )
        },
        [reference, head, base, settle],
    )

    const markHunk = useCallback(
        (file: DiffFile, index: number, viewed: boolean) => {
            const key = fileKey(file)
            const at = hunkMarkKey(key, index)
            setHunkPending((current) => new Map(current).set(at, viewed))
            settle(file, viewed ? "hunk" : null, setHunkViewed(reference, key, index, viewed, head, base), () =>
                setHunkPending((current) => without(current, at)),
            )
        },
        [reference, head, base, settle],
    )

    // Review and Skip. Never `viewed`, so an inclusion completes no file;
    // a Skip's file collapses once the progress after it shows it skipped.
    const includeFile = useCallback(
        (file: DiffFile, included: boolean) => {
            const key = fileKey(file)
            setIncludePending((current) => new Map(current).set(key, included))
            settle(file, null, setFileIncluded(reference, key, included, head, base), () =>
                setIncludePending((current) => without(current, key)),
            )
        },
        [reference, head, base, settle],
    )

    return { pending, hunkPending, includePending, failed, markFile, markHunk, includeFile }
}

/// A hunk's mark, in the gutter of its heading row: a bare checkbox, named by
/// its file and its first line. Left out of a copy, as the row's controls are.
function HunkToggle({
    label,
    viewed,
    busy,
    onChange,
}: {
    label: string
    viewed: boolean
    /// A mark of the hunk, or of its whole file, is in flight.
    busy: boolean
    onChange: (viewed: boolean) => void
}) {
    return (
        <input
            type="checkbox"
            className="pull-request-view-hunk-mark"
            checked={viewed}
            aria-label={label}
            aria-busy={busy || undefined}
            title="Viewed"
            onChange={(event) => {
                if (!busy) { onChange(event.currentTarget.checked) }
            }}
        />
    )
}

/// A file's viewed mark, in its sticky header: the box, checked when the file
/// is viewed and mixed while some of its hunks are; and beside it how many
/// hunks are viewed, or that the file changed since viewed with how many to
/// review, and why when the reason is not its patch. For a generated file,
/// "Generated (.gitattributes)". For a file a skip pattern matches, the
/// pattern, with Review to include a skipped file or Skip to exclude an
/// included one. Left out of a copy, as the header's own controls are.
function ViewedToggle({
    path,
    mark,
    generated,
    skip,
    pending,
    including,
    error,
    onChange,
    onInclude,
}: {
    path: string
    mark: ViewedMark
    /// The base branch's `.gitattributes` marks the file generated.
    generated: boolean
    skip: SkipMark | null
    /// The state a mark in flight asks for.
    pending: boolean | undefined
    /// The inclusion an inclusion in flight asks for.
    including: boolean | undefined
    error: string | undefined
    onChange: (viewed: boolean) => void
    onInclude: (included: boolean) => void
}) {
    const settled = pending === undefined
    return (
        <span className="pull-request-view-mark" data-copy="skip">
            {settled && mark.note && (
                <span
                    className={
                        mark.changed
                            ? "diff-chip pull-request-view-changed"
                            : "diff-chip pull-request-view-partly"
                    }
                >
                    {mark.note}
                </span>
            )}
            {settled && mark.reason && (
                <span className="pull-request-view-changed-reason">{mark.reason}</span>
            )}
            {generated && <span className="pull-request-view-generated">{GENERATED_LABEL}</span>}
            {skip && (
                <SkipControl
                    path={path}
                    skip={skip}
                    busy={including !== undefined}
                    onInclude={onInclude}
                />
            )}
            <ViewedBox path={path} mark={mark} pending={pending} onChange={onChange} />
            {error && (
                <span className="diff-load-error" role="alert">
                    {error}
                </span>
            )}
        </span>
    )
}

/// A file's Viewed control: in its sticky header, and below 640px of pane
/// width in the Files bar for the selected file instead (*Narrow Panes Keep
/// the Diff in View*). A native checkbox, mixed while some of the file's
/// hunks are viewed; while a mark is in flight it shows the state asked for
/// and takes no other.
function ViewedBox({
    path,
    mark,
    pending,
    onChange,
}: {
    path: string
    mark: ViewedMark
    /// The state a mark in flight asks for.
    pending: boolean | undefined
    onChange: (viewed: boolean) => void
}) {
    const settled = pending === undefined
    // A native checkbox's mixed state is a property, never an attribute, so
    // it is set on the element; activating a mixed box marks the file.
    const mixed = settled && mark.box === "mixed"
    const boxRef = useCallback(
        (input: HTMLInputElement | null) => {
            if (input) { input.indeterminate = mixed }
        },
        [mixed],
    )
    return (
        <label className="pull-request-view-viewed" title="Marks the file viewed and moves to the next unreviewed file (V)">
            <input
                ref={boxRef}
                type="checkbox"
                checked={pending ?? mark.box === "checked"}
                aria-label={`Viewed: ${path}`}
                aria-busy={!settled || undefined}
                onChange={(event) => {
                    if (settled) { onChange(event.currentTarget.checked) }
                }}
            />{" "}
            Viewed
        </label>
    )
}

/// What a file's header says of the skip pattern that matches it, and the
/// control that goes with it: "skipped · matches `<pattern>`" and Review,
/// which includes the file in the review without expanding its section, or
/// "matches `<pattern>`" and Skip, which excludes it again
/// (`pull-request-viewer`: *Changed Files in the Pull-Request View*). The
/// pattern is the reader's own, shown as written, its hidden characters
/// escaped as any untrusted text's are.
function SkipControl({
    path,
    skip,
    busy,
    onInclude,
}: {
    path: string
    skip: SkipMark
    /// An inclusion of the file is in flight.
    busy: boolean
    onInclude: (included: boolean) => void
}) {
    const label = skip.control === "review" ? "Review" : "Skip"
    return (
        <>
            <span className="pull-request-view-skip">
                {skip.words}{" "}
                <code className="pull-request-view-skip-pattern">
                    <EscapedText text={skip.pattern} />
                </code>
            </span>
            <button
                type="button"
                className="diff-hunk-action pull-request-view-include"
                aria-label={`${label}: ${path}`}
                aria-busy={busy || undefined}
                onClick={() => {
                    if (!busy) { onInclude(skip.control === "review") }
                }}
            >
                {label}
            </button>
        </>
    )
}

/// Review threads, each naming its file, its side and its line, with its
/// comments under it (`pull-request-viewer`: *A thread names its file, side
/// and line*). Above a file's diff in its preamble, across the section's full
/// width and the same in either layout; or after the files for a file the
/// detail does not list. `inFile` marks threads drawn inside their own file's
/// section, whose header already names the path, so their headings leave it
/// out (`pr-review-workspace`: *A Thread in Its File Names No Path*).
function ReviewThreads({
    threads,
    reference,
    repliesByThread,
    file,
    inFile = false,
}: {
    threads: readonly ReviewThread[]
    reference: PullRequestReference
    repliesByThread?: ReadonlyMap<string, readonly PlacedReplyItem[]>
    /// The threads' file as the diff shows it, whose lines a suggested
    /// change in a comment is shown against; absent for a file not listed.
    file?: DiffFile
    inFile?: boolean
}) {
    return (
        <div className="pull-request-view-threads">
            {threads.map((thread) => (
                <ReviewThreadSection
                    key={thread.id}
                    thread={thread}
                    reference={reference}
                    replies={repliesByThread?.get(thread.id) ?? NO_REPLIES}
                    file={file}
                    inFile={inFile}
                />
            ))}
        </div>
    )
}

const NO_REPLIES: readonly PlacedReplyItem[] = []

/// One thread in Files, folded to its heading while resolved. A jump
/// focuses the section itself, which shows a folded conversation; focus
/// arriving inside it, on the heading's toggle, does not. Inside its own
/// file's section the heading shows no path; the section's name keeps it.
function ReviewThreadSection({
    thread,
    reference,
    replies,
    file,
    inFile,
}: {
    thread: ReviewThread
    reference: PullRequestReference
    replies: readonly PlacedReplyItem[]
    file: DiffFile | undefined
    inFile: boolean
}) {
    // What a suggested change in its comments would replace (*Suggested
    // Changes Render as Changes*): its current lines, or none.
    const replaced = useMemo(() => threadReplacedLines(thread, file, reference.provider),
        [thread, file, reference.provider])
    const place = threadPlace(thread)
    const fold = useThreadFold(thread, replies.length > 0)
    const count = thread.comments.length
    return (
        <section
            data-review-thread={thread.id}
            tabIndex={-1}
            className={`pull-request-view-thread${thread.resolved ? " pull-request-view-thread--resolved" : ""}`}
            aria-label={`Review thread on ${thread.path}, ${place}`}
            onFocus={(event) => { if (event.target === event.currentTarget && fold.folded) { fold.reveal() } }}
        >
            <div className="pull-request-view-thread-anchor">
                {!inFile && (
                    <span className="pull-request-view-thread-path">
                        <EscapedText text={thread.path} />
                    </span>
                )}
                <span className="pull-request-view-thread-place">{place}</span>
                {thread.outdated && <span className="diff-chip">outdated</span>}
                {thread.resolved && <span className="diff-chip">resolved</span>}
                {thread.resolved && (
                    <span className="pull-request-view-thread-count">
                        {count} {count === 1 ? "comment" : "comments"}
                    </span>
                )}
                {fold.toggle}
            </div>
            <div {...fold.body}>
                <SuggestionHost lines={replaced}>
                    <ol className="pull-request-view-entries">
                        {thread.comments.map((comment) => (
                            <li key={comment.id}>
                                <CommentBlock
                                    comment={comment}
                                    review={null}
                                    reference={reference}
                                />
                            </li>
                        ))}
                        {replies.map((reply) => (
                            <li key={reply.id}>
                                <DraftItemCard
                                    item={reply}
                                    reference={reference}
                                    anchor="Your reply"
                                />
                            </li>
                        ))}
                    </ol>
                </SuggestionHost>
                <div className="pull-request-thread-actions">
                    <ThreadReply thread={thread} />
                    <ThreadResolution thread={thread} />
                </div>
            </div>
        </section>
    )
}
