import {
    useCallback,
    useEffect,
    useId,
    useLayoutEffect,
    useMemo,
    useRef,
    useState,
    type ReactNode,
} from "react"
import {
    getPullRequestDetail,
    getPullRequestFile,
    getPullRequestFileImage,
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
    fileFailureText,
    fileHunkStates,
    fileSlotSignature,
    fileViewedIn,
    endRowFor,
    hostFileLink,
    hunkMarkKey,
    hunkMarkLabel,
    imageReadLinksToHost,
    linkedChange,
    newlySkipped,
    NO_READ,
    noticeOffersRefresh,
    noticeWords,
    nowUnix,
    popOutAddress,
    progressByPath,
    progressWords,
    reviewerStates,
    providerPage,
    PROVIDER_NAMES,
    readFor,
    referenceKey,
    resolutionNotice,
    reviewNewlySubmitted,
    reviewStateLabel,
    SETTINGS_INTEGRATIONS,
    shownRow,
    skipMark,
    splitThreads,
    threadPlace,
    unlistedFilesText,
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
    type DraftAnchors,
    rangeLines,
    suggestionBlock,
} from "../reviewAnchors"
import { bodyBytes, MAX_BODY_BYTES, nearByteLimit } from "../reviewActions"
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
    UnplacedReplyItem,
    WorkspaceView,
} from "../types"
import { useLatest } from "../hooks/useLatest"
import { useDefaultFileFilter } from "../hooks/useDefaultFileFilter"
import { usePullRequestWorkspace } from "../hooks/usePullRequestWorkspace"
import {
    WORKSPACE_TABS, FILE_FILTERS, progressFilter, reviewFileList,
    fileTabStatus, groupedChecks, openingFile, checkSummary, nextCandidate, orderedReviewThreads, reviewShortcut, workspaceScrollPort, type FileFilter, type ReviewJump,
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
    type LineSlot,
} from "./DiffView"
import { IdentityTrailing } from "./DocumentView"
import { CommentIcon, CompletionMark, ExternalLink, Refresh } from "./icons"
import { copyElement } from "../clipboard"
import { EmptyState } from "./EmptyState"
import { prettifyError } from "./errors"
import { MarkdownView } from "./MarkdownView"
import { OpenReaderControl } from "./OpenReaderControl"
import { PullRequestMarkers, PullRequestSignalCells } from "./PullRequestSignals"
import { checksLabel, reviewCellTitle } from "../pullRequestSnapshot"
import { PullRequestDiscussion, type ThreadFilter } from "./PullRequestDiscussion"
import { PullRequestReviewBlocked } from "./PullRequestReviewBlocked"
import { PullRequestReviewSheet } from "./PullRequestReviewSheet"
import {
    PullRequestOpsContext,
    PullRequestStateActions,
    ThreadResolution,
    useThreadFold,
    usePullRequestOps,
} from "./PullRequestStateActions"
import { CommentBlock } from "./PullRequestComment"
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
    const ops = usePullRequestOps(reference, actions.state, refresh)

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
        if (reviewNewlySubmitted(previous, actions.state)) { submitted() }
    }, [actions.state, submitted])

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
    const workspace = usePullRequestWorkspace(reference, pane ? "main" : "detached", rootRef, detail)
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
    const jumpThread = (thread: ReviewThread) => {
        lastThread.current = thread.id
        workspace.choose("files", "jump")
        setJumpNotice(null)
        setJump({ kind: "thread", id: thread.id, path: thread.path })
    }
    const chooseTab = workspace.choose
    const jumpFinished = useCallback((found: boolean) => {
        setJump(null)
        if (!found) {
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

    const words = notice
        ? noticeWords(provider, notice, { kept: detail !== null, nowUnix: nowUnix() })
        : null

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
    const reviewed = progressWords(progress)
    const fileTab = fileTabStatus(detail, progress)
    const head = detail?.headBranch ?? headed.sourceBranch
    const base = detail?.baseBranch ?? headed.destinationBranch
    const author = detail?.author ?? headed.author
    const checks = groupedChecks(detail?.checks ?? [])
    const threadOrder = detail ? orderedReviewThreads(detail.threads, detail.files) : []
    const nextThread = nextCandidate(threadOrder.map((thread) => thread.id),
        new Set(threadOrder.filter((thread) => !thread.resolved).map((thread) => thread.id)), lastThread.current)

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
    const tabLabels = { overview: "Overview", discussion: "Discussion", files: "Files" }
    const tabDescriptions = {
        discussion: unresolvedCount > 0 ? `Discussion; ${unresolvedCount} unresolved ${unresolvedCount === 1 ? "thread" : "threads"}` : undefined,
        files: fileTab ? `Files; ${fileTab.label}` : undefined,
        overview: undefined,
    }
    const goNextThread = () => {
        const thread = detail?.threads.find((item) => item.id === nextThread)
        if (thread) { jumpThread(thread) }
    }
    // Offered only while a thread is unresolved, so a pull request with none
    // keeps its toolbar to file navigation and layout.
    const nextThreadControl = detail && unresolvedCount > 0 && (
        <button type="button" className="pull-request-view-action" disabled={!nextThread}
            title="Next unresolved thread (N)" onClick={goNextThread}>Next unresolved thread →</button>
    )
    const reviewers = detail ? reviewerStates(detail.conversation, author) : []

    const view = (
        <div className="detail-pane pull-request-view" ref={rootRef}>
            {/* The `.detail-identity` the change header is, so in the macOS
                main window it takes the same titlebar clearance as a direct
                child of the center pane's `.detail-pane`, and the pop-out
                control is revealed on its hover as the reader control is. */}
            <div className="detail-identity pull-request-view-header" ref={headerRef}>
                <div className="detail-identity-inner pull-request-view-identity">
                    <h1 className="pull-request-view-title">
                        <span className="pull-request-view-number">#{reference.number}</span>{" "}
                        <EscapedText text={headed.title} />
                    </h1>
                    <IdentityTrailing>
                        <PullRequestReviewSheet reference={reference} detail={detail}
                            progress={progress} onJump={(target) => {
                                workspace.choose("files", "jump")
                                setJumpNotice(null)
                                setJump(target)
                            }} />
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
                <div className="detail-identity-inner pull-request-view-meta">
                    <span className="pull-request-view-repo">
                        {headed.repoFullName || `${reference.owner}/${reference.repo}`}
                    </span>
                    <BranchChip head={head} base={base} />
                    {author && <span className="pull-request-view-author">by {author}</span>}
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
                        {detail && <span className="pr-status-caption">last read</span>}
                    </button>
                    <button type="button" className="pr-status-item" onClick={() => goSection("pr-reviews")}>
                        <span className="pr-status-label">Reviews</span>
                        <span>{reviewCellTitle(headed.review)}</span>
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
                <div className="pr-workspace-bar" ref={barRef}>
                <div className="pr-workspace-tabs" role="tablist" aria-label="Pull request views">
                    {WORKSPACE_TABS.map((tab, index) => (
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
                                let next: number
                                const count = WORKSPACE_TABS.length
                                if (event.key === "ArrowRight") { next = (index + 1) % count }
                                else if (event.key === "ArrowLeft") { next = (index + count - 1) % count }
                                else if (event.key === "Home") { next = 0 }
                                else if (event.key === "End") { next = count - 1 }
                                else { return }
                                event.preventDefault()
                                workspace.choose(WORKSPACE_TABS[next])
                                event.currentTarget.parentElement
                                    ?.querySelectorAll<HTMLButtonElement>('[role="tab"]')[next]?.focus({ preventScroll: true })
                            }}
                        >
                            {tabLabels[tab]}
                            {tab === "discussion" && unresolvedCount > 0 && (
                                <span className="pr-workspace-tab-count">{unresolvedCount}</span>
                            )}
                            {detail && tab === "files" && (
                                <span className="pr-workspace-tab-count">
                                    {detail.files.length + detail.unlistedFiles}
                                </span>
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
                            <p className="pr-review-summary">{reviewCellTitle(headed.review)}</p>
                            {reviewers.length > 0 && <ul className="pr-reviewers">
                                {reviewers.map((reviewer) => <li key={reviewer.name}>
                                    <span className="pr-reviewer-name"><EscapedText text={reviewer.name} /></span>
                                    <span className={`pull-request-view-review-state pull-request-view-review-state--${reviewer.state}`}>
                                        {reviewStateLabel(reviewer.state)}
                                    </span>
                                </li>)}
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
                            <PullRequestStateActions listed={row !== null && !detail.noLongerListed} />
                        </aside>
                    </div>
                    </div>
                    </PullRequestLoadingScope>
                    <PullRequestLoadingScope visible={workspace.tab === "discussion"}>
                    <div id="pr-panel-discussion" role="tabpanel" aria-labelledby="pr-tab-discussion"
                        hidden={workspace.tab !== "discussion"} className="pull-request-view-body">
                        <PullRequestDiscussion threads={detail.threads} reference={reference} filter={threadFilter}
                            onFilter={setThreadFilter} onJump={jumpThread}>
                        <section className="pull-request-view-section">
                            <h2 className="pull-request-view-heading">
                                Conversation
                                {detail.conversation.length > 0 && <>
                                    {" "}<span className="pr-section-count">{detail.conversation.length}</span>
                                </>}
                            </h2>
                            {detail.conversation.length === 0 && <p className="pull-request-view-empty">No conversation yet.</p>}
                            <ol className="pull-request-view-entries">
                                {detail.conversation.map((entry) => (
                                    <li key={entry.comment.id}>
                                        <CommentBlock comment={entry.comment} review={entry.review} reference={reference} />
                                    </li>
                                ))}
                            </ol>
                        </section>
                        </PullRequestDiscussion>
                    </div>
                    </PullRequestLoadingScope>
                    <PullRequestLoadingScope visible={workspace.tab === "files"}>
                    <div id="pr-panel-files" role="tabpanel" aria-labelledby="pr-tab-files"
                        hidden={workspace.tab !== "files"}>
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
                <ExternalLink width={14} height={14} />
            </a>
        )
    }
    const open = () => {
        const opening =
            page.through === "snapshot"
                ? openProviderPage(page.url)
                : openPullRequestLink(reference, page.url)
        opening.catch((err: unknown) => console.warn(`failed to open ${page.url}`, err))
    }
    return (
        <button type="button" className="pull-request-view-action pull-request-view-action--icon"
            aria-label={label} title={label} onClick={open}>
            <ExternalLink width={14} height={14} />
        </button>
    )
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
    const openingPath = useMemo(() => {
        const keys = detail.files.map(fileKey)
        const order = currentProgress
            ? groupedFileOrder(keys, (key) => navigation.badges.get(key)?.group ?? null, currentProgress.groups)
            : keys
        return openingFile(order, (key) => navigation.badges.get(key)?.reviewState === "skipped")
    }, [detail.files, currentProgress, navigation.badges])
    const selectedPath = selectedListed && selected !== null ? selected : openingPath
    const selectedIndex = Math.max(0, detail.files.findIndex((file) => fileKey(file) === selectedPath))
    const previousFile = nextCandidate(fileOrder, navigation.remaining, selectedPath, -1)
    const nextFile = nextCandidate(fileOrder, navigation.remaining, selectedPath)
    advance.current = (path) => {
        if (path === selectedPath && nextFile !== null) { chooseFile(nextFile) }
    }
    let navigationHint: string | null = null
    if (!currentProgress) {
        navigationHint = "Review progress unavailable."
    } else if (nextFile === null) {
        navigationHint = "No other matching unreviewed files."
    }
    const selection = {
        path: selectedPath,
        onSelect: chooseFile,
        controls: <nav className="pr-file-navigation" aria-label="Review file navigation" data-copy="skip">
            <button type="button" className="pull-request-view-action"
                aria-label="Previous unreviewed" disabled={previousFile === null}
                title={navigationHint ?? "Previous unreviewed file, skipping viewed and skipped files (K)"}
                aria-describedby={navigationHint ? fileNavigationHintId : undefined}
                onClick={() => { if (previousFile !== null) { chooseFile(previousFile) } }}>
                ← Previous
            </button>
            <span className="pr-file-position" role="status">File {Math.max(0, fileOrder.indexOf(selectedPath)) + 1} of {detail.files.length}</span>
            <button type="button" className="pull-request-view-action"
                aria-label="Next unreviewed" disabled={nextFile === null}
                title={navigationHint ?? "Next unreviewed file, skipping viewed and skipped files (J)"}
                aria-describedby={navigationHint ? fileNavigationHintId : undefined}
                onClick={() => { if (nextFile !== null) { chooseFile(nextFile) } }}>
                Next →
            </button>
            {navigationHint && <span id={fileNavigationHintId} className="sr-only">{navigationHint}</span>}
        </nav>,
        trailing: actions,
    }
    useLayoutEffect(() => {
        if (!visible || !jump) { return }
        diffRef.current?.reveal(fileKeysByPath(detail.files).get(jump.path) ?? jump.path)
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
    // Viewed box and its mark in the tree do, and `n` goes to the next
    // unresolved thread. Only while Files shows, never while the reader types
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
    })
    useEffect(() => {
        if (!visible || typeof document === "undefined" || !document.addEventListener) { return }
        const onKey = (event: globalThis.KeyboardEvent) => {
            if (event.defaultPrevented) { return }
            const target = event.target as Element | null
            const view = filesRoot.current?.closest(".pull-request-view")
            const within = !target || target === document.body || view?.contains(target)
            if (!within || document.querySelector("dialog[open]")) { return }
            const typing = Boolean(target?.closest?.("input, textarea, select, [contenteditable]"))
            const action = reviewShortcut(event, typing)
            if (action === null) { return }
            event.preventDefault()
            if (action === "nextFile") { shortcuts.current.step(1) }
            else if (action === "previousFile") { shortcuts.current.step(-1) }
            else if (action === "toggleViewed") { shortcuts.current.toggleViewed() }
            else { shortcuts.current.nextThread() }
        }
        document.addEventListener("keydown", onKey)
        return () => document.removeEventListener("keydown", onKey)
    }, [visible, shortcuts])

    // Each file a progress read shows skipped that the read before it did not
    // collapses, once, before it paints (`review-skip-patterns` design D10):
    // on opening, after the patterns change, and after a Skip, here or in
    // another view. Compared by path with the last read the files section
    // had, whichever detail each was for, so a file a push leaves skipped
    // keeps whatever the reader made of its section; and a failed read, which
    // leaves no progress, is no read to compare with. Nothing ever expands a
    // section here: the reader's own toggle does.
    const lastProgressRef = useRef<ReviewProgress | null>(null)
    useLayoutEffect(() => {
        if (progress === null) { return }
        const previous = lastProgressRef.current
        lastProgressRef.current = progress
        const paths = new Set(newlySkipped(previous, progress))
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
            draftAnchors,
        ],
    )
    const handlers = useLatest<SlotHandlers>({ markFile, markHunk, includeFile })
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
    const total = detail.files.length + detail.unlistedFiles

    return (
        <section className="pull-request-view-files" ref={filesRoot}>
            {/* The Files tab already names the section and its count. */}
            <h2 className="sr-only">Files changed {total}</h2>
            {unlisted && <p className="pull-request-view-note">{unlisted}</p>}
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
        </section>
    )
}

/// What a file's slots do, read at the time they do it.
interface SlotHandlers {
    markFile: (file: DiffFile, viewed: boolean) => void
    markHunk: (file: DiffFile, index: number, viewed: boolean) => void
    includeFile: (file: DiffFile, included: boolean) => void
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
///   ranged, without a line, or on a line the diff does not render;
/// - its line slots: every other review thread, on its side-qualified line,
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
                            <DraftItemCard key={item.id} item={item} reference={reference} />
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
                        inFile
                    />
                )}
            </>
        ) : null
    let line: LineSlot | undefined
    let lineAction: LineAction | undefined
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
            lineAction = (side, lineNo) =>
                offered[side].has(lineNo) ? (
                    <LineCommentAction path={key} side={side} line={lineNo} />
                ) : null
        }
        const composing =
            inputs.composing?.path === key && offered[inputs.composing.side].has(inputs.composing.line)
                ? inputs.composing
                : null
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
                                <DraftItemCard key={item.id} item={item} reference={reference} />
                            ))}
                        </div>
                    )}
                    {open && <LineComposer path={key} side={slot.side} line={slot.line}
                        choices={rangeLines(file, slot.side, slot.line)}
                        suggest={reference.provider === "github" && slot.side === "new"} />}
                    {slot.threads}
                </>,
            ])
        }
        line = lineSlotLookup(entries)
    }

    return { headerExtra, preamble, hunks, line, lineAction }
}

const NO_DRAFT_ITEMS: readonly DraftItem[] = []

/// One side-qualified line's gutter action, drawn by the diff on hover or
/// focus: a comment icon that opens the line's editor, or, while an unplaced
/// or moved comment is choosing a line, the icon that places it here. Its
/// accessible name says which, and names the side and line.
function LineCommentAction({
    path,
    side,
    line,
}: {
    path: string
    side: DiffSide
    line: number
}) {
    const editor = useDraftItemsEditorContext()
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
    return (
        <button
            type="button"
            className="pull-request-line-comment"
            aria-label={`Comment on ${side} line ${line} of ${path}`}
            title="Comment on this line"
            onClick={() => editor.beginComposing({ path, side, line })}
        >
            <CommentIcon width={14} height={14} />
        </button>
    )
}

/// The open new-comment editor beneath the line it was opened on. It lives
/// in the draft editor's state, not here, so it survives this slot
/// re-rendering or the affordances turning off while the reviewer types.
/// "From line" widens the comment to a range of earlier lines of the same
/// hunk and side; on GitHub's new side, Suggest change quotes the range in a
/// suggested-change block the author can apply.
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
    const [start, setStart] = useState(line)
    if (!editor) { return null }
    const first = choices.some((choice) => choice.line === start) ? start : line
    const range = first < line ? first : null
    const label = range === null
        ? `Comment on ${side} line ${line} of ${path}`
        : `Comment on ${side} lines ${range}–${line} of ${path}`
    const quoted = choices.filter((choice) => choice.line >= first)
    return (
        <div className="pull-request-composer-line">
            {choices.length > 1 && (
                <label className="pull-request-composer-range">
                    From line{" "}
                    <select value={first} onChange={(event) => setStart(Number(event.currentTarget.value))}>
                        {choices.map((choice) => (
                            <option key={choice.line} value={choice.line}>{choice.line}</option>
                        ))}
                    </select>
                    {" "}to {line}
                </label>
            )}
            <DraftItemEditor
                label={label}
                submitLabel="Add comment"
                errorId="new"
                tools={suggest && quoted.length > 0 ? (append) => (
                    <button type="button" className="pull-request-view-action"
                        onClick={() => append(suggestionBlock(quoted))}>
                        Suggest change
                    </button>
                ) : undefined}
                onSubmit={(body) => editor.addInline(
                    range === null ? { path, side, line } : { path, side, line, startLine: range }, body)}
                onCancel={editor.cancelComposing}
            />
        </div>
    )
}

/// A draft item's name where its host gives it no anchor of its own.
function draftItemLabel(item: DraftItem, place: string): string {
    if (item.kind === "unplacedInline") { return `Former comment on ${place}` }
    if (item.kind === "unplacedReply") { return `Former reply to thread ${item.target}` }
    if (item.kind === "placedReply") { return "Draft reply" }
    return `Draft comment on ${place}`
}

/// The label of the control that starts placing a draft item.
function placeActionLabel(unplaced: boolean, kind: DraftItem["kind"]): string {
    if (!unplaced) { return "Move" }
    return kind === "unplacedReply" ? "Choose a replyable thread" : "Choose a current line"
}

/// One draft item's prose, anchor and controls. A placed item states the line,
/// range or thread it is on; an unplaced one states its former anchor and
/// offers the explicit conversion the stale-recovery rule requires.
function DraftItemCard({
    item,
    reference,
    anchor,
}: {
    item: DraftItem
    reference: PullRequestReference
    anchor?: string
}) {
    const editor = useDraftItemsEditorContext()
    const [editing, setEditing] = useState(false)
    if (!editor) { return null }
    const unplaced = item.kind === "unplacedInline" || item.kind === "unplacedReply"
    const busy = editor.itemBusy === item.id
    const error = editor.itemError?.itemId === item.id ? editor.itemError.text : null
    const placing = editor.placing?.itemId === item.id ? editor.placing : null
    const place =
        item.kind === "placedInline" || item.kind === "unplacedInline"
            ? `${sideWord(item.side)} ${item.startLine ? `lines ${item.startLine}–${item.line}` : `line ${item.line}`} of ${item.path}`
            : "a reply"
    const label = anchor ?? draftItemLabel(item, place)
    return (
        <section
            className={`pull-request-view-draft-item${unplaced ? " pull-request-view-draft-item--unplaced" : ""}`}
            data-review-draft={item.id}
            tabIndex={-1}
            aria-label={label}
        >
            <div className="pull-request-view-draft-anchor">
                <span>{label}</span>
                {item.kind === "unplacedInline" && (
                    <span className="pull-request-view-draft-basis">
                        {item.basis.base}…{item.basis.head}
                    </span>
                )}
            </div>
            {editing ? (
                <DraftItemEditor
                    label={`Edit ${label}`}
                    initial={item.body}
                    submitLabel="Save comment"
                    errorId={item.id}
                    onSubmit={(body) => editor.editItem(item, body)}
                    onCancel={() => setEditing(false)}
                />
            ) : (
                <MarkdownView content={item.body} pullRequest={reference} pullRequestPublished={false} />
            )}
            {!editing && editor.editable && (
                <div className="pull-request-view-draft-actions">
                    <button
                        type="button"
                        className="pull-request-view-action"
                        disabled={busy}
                        onClick={() => setEditing(true)}
                    >
                        Edit
                    </button>
                    <button
                        type="button"
                        className="pull-request-view-action"
                        disabled={busy}
                        onClick={() => void editor.removeItem(item)}
                    >
                        Delete
                    </button>
                    {!placing && (
                        <button
                            type="button"
                            className="pull-request-view-action"
                            disabled={busy}
                            onClick={() =>
                                editor.beginPlacing({
                                    kind:
                                        item.kind === "placedReply" ||
                                        item.kind === "unplacedReply"
                                            ? "reply"
                                            : "inline",
                                    itemId: item.id,
                                })
                            }
                        >
                            {placeActionLabel(unplaced, item.kind)}
                        </button>
                    )}
                    {placing && (
                        <>
                            <span className="pull-request-view-note" role="status">
                                {placing.kind === "inline"
                                    ? "Choose a line in the diff."
                                    : "Choose a replyable thread."}
                            </span>
                            <button
                                type="button"
                                className="pull-request-view-action"
                                onClick={editor.cancelPlacing}
                            >
                                Cancel
                            </button>
                        </>
                    )}
                </div>
            )}
            {error && (
                <p className="pull-request-composer-item-error" role="alert">
                    {error}
                </p>
            )}
        </section>
    )
}

/// The textarea one draft item is written in, shared by new comments, new
/// replies and edits. It refuses an empty body and one over 30 KiB before
/// asking the service, and words a service refusal beside the field.
function DraftItemEditor({
    label,
    initial = "",
    submitLabel,
    errorId,
    tools,
    onSubmit,
    onCancel,
}: {
    label: string
    initial?: string
    submitLabel: string
    errorId: string
    /// Extra controls beside Cancel, handed a function that appends text to
    /// the body as a paragraph of its own.
    tools?: (append: (text: string) => void) => ReactNode
    onSubmit: (body: string) => Promise<boolean>
    onCancel: () => void
}) {
    const editor = useDraftItemsEditorContext()
    const [body, setBody] = useState(initial)
    const append = (text: string) =>
        setBody((current) => current.trim() === "" ? text : `${current.replace(/\s+$/, "")}\n\n${text}`)
    const [working, setWorking] = useState(false)
    const bytes = bodyBytes(body)
    const tooLarge = bytes > MAX_BODY_BYTES
    const empty = body.trim() === ""
    const busy = editor?.itemBusy !== null && editor?.itemBusy !== undefined
    const error = editor?.itemError?.itemId === errorId ? editor.itemError.text : null
    const submit = async () => {
        if (empty || tooLarge || busy || working) { return }
        setWorking(true)
        try {
            if (await onSubmit(body)) { onCancel() }
        } finally {
            setWorking(false)
        }
    }
    return (
        <div className="pull-request-composer-item-editor" role="group" aria-label={label}>
            <textarea
                className="settings-text-input pull-request-composer-item-body"
                aria-label={label}
                rows={3}
                value={body}
                onChange={(event) => setBody(event.currentTarget.value)}
            />
            {(nearByteLimit(bytes) || error) && (
                <div className="pull-request-composer-item-meta">
                    {nearByteLimit(bytes) && (
                        <span className="pull-request-composer-count">
                            {bytes} / {MAX_BODY_BYTES} bytes
                        </span>
                    )}
                    {tooLarge && (
                        <span className="pull-request-composer-item-error" role="alert">
                            A comment can be at most 30 KiB.
                        </span>
                    )}
                    {error && (
                        <span className="pull-request-composer-item-error" role="alert">
                            {error}
                        </span>
                    )}
                </div>
            )}
            <div className="pull-request-composer-item-actions">
                <button
                    type="button"
                    className="btn-primary pull-request-composer-item-save"
                    disabled={empty || tooLarge || busy || working}
                    onClick={() => void submit()}
                >
                    {submitLabel}
                </button>
                <button type="button" className="pull-request-view-action" onClick={onCancel}>
                    Cancel
                </button>
                {tools?.(append)}
            </div>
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
    const replies = anchors.unplacedReplies
    const orphans = anchors.orphanReplies
    if (inline.length === 0 && replies.length === 0 && orphans.length === 0) { return null }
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
            {replies.length > 0 && (
                <div className="pull-request-view-draft-after pull-request-view-draft-replies">
                    <h3 className="pull-request-view-subheading">Draft replies without a thread</h3>
                    {replies.map((item) => (
                        <DraftItemCard key={item.id} item={item} reference={reference} />
                    ))}
                </div>
            )}
            {orphans.length > 0 && (
                <div className="pull-request-view-draft-after pull-request-view-draft-orphan-replies">
                    <h3 className="pull-request-view-subheading">
                        Draft replies whose thread is not here
                    </h3>
                    {orphans.map((item) => (
                        <DraftItemCard
                            key={item.id}
                            item={item}
                            reference={reference}
                            anchor={`Draft reply to thread ${item.target}`}
                        />
                    ))}
                </div>
            )}
        </section>
    )
}

/// The reply affordance beside one thread, and the editor it opens. A reply is
/// offered only where the detail says the thread is replyable; while an
/// unplaced reply is choosing a target, each replyable thread offers "Place
/// reply here" instead.
function ThreadReply({ thread }: { thread: ReviewThread }) {
    const editor = useDraftItemsEditorContext()
    const [open, setOpen] = useState(false)
    if (!editor) { return null }
    if (editor.placing !== null && editor.placing.kind !== "reply") { return null }
    const placing = editor.placing?.kind === "reply" ? editor.placing : null
    if (placing) {
        if (!thread.replyable) { return null }
        const item = editor.draft?.items.find((candidate) => candidate.id === placing.itemId)
        if (!item || !isReplyItem(item)) { return null }
        return (
            <button
                type="button"
                className="pull-request-composer-place"
                aria-label={`Place reply on thread on ${thread.path}, ${threadPlace(thread)}`}
                disabled={editor.itemBusy !== null}
                onClick={() => void editor.moveReply(item, thread)}
            >
                Place reply here
            </button>
        )
    }
    if (!editor.canReply || editor.atItemLimit || !thread.replyable) { return null }
    return (
        <div className="pull-request-composer-reply">
            {!open && (
                <button
                    type="button"
                    className="pull-request-view-action"
                    aria-label={`Reply to thread on ${thread.path}, ${threadPlace(thread)}`}
                    onClick={() => setOpen(true)}
                >
                    Reply
                </button>
            )}
            {open && (
                <DraftItemEditor
                    label={`Reply to thread on ${thread.path}, ${threadPlace(thread)}`}
                    submitLabel="Add reply"
                    errorId="new"
                    onSubmit={(body) => editor.addReply(thread, body)}
                    onCancel={() => setOpen(false)}
                />
            )}
        </div>
    )
}

function sideWord(side: DiffSide): string {
    return side === "old" ? "old" : "new"
}

function isInlineItem(item: DraftItem): item is PlacedInlineItem | UnplacedInlineItem {
    return item.kind === "placedInline" || item.kind === "unplacedInline"
}

function isReplyItem(item: DraftItem): item is PlacedReplyItem | UnplacedReplyItem {
    return item.kind === "placedReply" || item.kind === "unplacedReply"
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
/// file.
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
        ) => {
            const key = fileKey(file)
            setFailed((current) => without(current, key))
            write
                .then(() => reloadProgress())
                .then(
                    (next) => {
                        const shown = { headCommit: head, baseCommit: base }
                        if (mark !== null && fileViewedIn(next, shown, key)) { completed(file, mark) }
                    },
                    (err: unknown) => {
                        setFailed((current) =>
                            new Map(current).set(key, `Not saved: ${errorText(err)}`),
                        )
                    },
                )
                .finally(done)
        },
        [head, base, reloadProgress, completed],
    )

    const markFile = useCallback(
        (file: DiffFile, viewed: boolean) => {
            const key = fileKey(file)
            setPending((current) => new Map(current).set(key, viewed))
            settle(file, viewed ? "file" : null, setFileViewed(reference, key, viewed, head, base), () =>
                setPending((current) => without(current, key)),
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
/// review, and why when the reason is not its patch. For a file a skip
/// pattern matches, the pattern, with Review to include a skipped file or
/// Skip to exclude an included one. Left out of a copy, as the header's own
/// controls are.
function ViewedToggle({
    path,
    mark,
    skip,
    pending,
    including,
    error,
    onChange,
    onInclude,
}: {
    path: string
    mark: ViewedMark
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
            {skip && (
                <SkipControl
                    path={path}
                    skip={skip}
                    busy={including !== undefined}
                    onInclude={onInclude}
                />
            )}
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
            {error && (
                <span className="diff-load-error" role="alert">
                    {error}
                </span>
            )}
        </span>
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
    inFile = false,
}: {
    threads: readonly ReviewThread[]
    reference: PullRequestReference
    repliesByThread?: ReadonlyMap<string, readonly PlacedReplyItem[]>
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
    inFile,
}: {
    thread: ReviewThread
    reference: PullRequestReference
    replies: readonly PlacedReplyItem[]
    inFile: boolean
}) {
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
                <div className="pull-request-thread-actions">
                    <ThreadReply thread={thread} />
                    <ThreadResolution thread={thread} />
                </div>
            </div>
        </section>
    )
}
