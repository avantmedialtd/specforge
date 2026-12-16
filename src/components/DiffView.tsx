import {
    Fragment,
    memo,
    useCallback,
    useEffect,
    useId,
    useImperativeHandle,
    useLayoutEffect,
    useMemo,
    useRef,
    useState,
    type CSSProperties,
    type FocusEvent,
    type KeyboardEvent,
    type MouseEvent,
    type ReactNode,
    type Ref,
    type RefObject,
} from "react"
import { ChoiceGroup, type ChoiceOption } from "./ChoiceGroup"
import { Switch } from "./settings/Switch"
import {
    Check, ChevronDown, ChevronRight, Circle, CommentIcon, ExpandAll, ExpandDown, ExpandUp, HelpCircle, Maximize,
    Minus, PartialCircle, RotateCcw,
} from "./icons"
import { AlignedImage, ImageSurface, imageSurfaceStyle } from "./ImageSurface"
import { comparisonSize, type ImageSize } from "../imageDiffPixels"
import {
    contentStateLabel,
    fileKey,
    headerPath,
    isImageFile,
    isLfsPointerFile,
    navigatorKeyAction,
    navigatorFileLabel,
    navigatorTree,
    notShownInFull,
    notShownInFullLabel,
    sectionBeingRead,
    shownModes,
    statusLabel,
    statusLetter,
    groupNavigatorTree,
    nameTruncationParts,
    type NavigatorNode,
    type NavigatorReviewBadge,
} from "../diffFiles"
import { REVIEW_LABELS } from "../pullRequestWorkspace"
import {
    lineActionKey,
    lineActionMove,
    revealDelta,
    lineActionStop,
    type LineActionPlace,
    type LineActionSide,
    type RememberedLineAction,
} from "../lineActionFocus"
import {
    drawTokens,
    emphasisedTokens,
    languageFor,
    unifiedSide,
    type DrawnToken,
    type HunkTokens,
    type TokenLine,
} from "../diffHighlight"
import {
    NARROW_FALLBACK_TEXT,
    fallbackHolds,
    foldedHunk,
    hunkFoldControl,
    hunkRange,
    layoutControlShown,
    layoutInEffect,
    lineIdentity,
    lineNumberDigits,
    lineNumberLabel,
    modelCopyText,
    navigatorFoldsForSplit,
    nextNamedSide,
    oneColumnSide,
    placeKey,
    pruneShown,
    readStoredLayout,
    readStoredWrap,
    readClosedFileGroups,
    readStoredNavigatorWidth,
    storeClosedFileGroups,
    storeNavigatorWidth,
    navigatorWidthForKey,
    clampNavigatorWidth,
    NAVIGATOR_WIDTH,
    splitRowIdentity,
    splitRows,
    splitWidthCh,
    storeLayout,
    storeWrap,
    topmostVisible,
    widthInCh,
    withShown,
    wrappedRowOffset,
    type CodePosition,
    type DiffLayout,
    type ShownHunks,
    type Side,
    type SplitRow,
} from "../diffLayout"
import {
    IMAGE_MODE_OPTIONS,
    NearViewQueue,
    UNDRAWABLE_TEXT,
    decodeVersions,
    comparisonAvailable,
    comparisonName,
    holdsNoImage,
    imageDetails,
    refusalText,
    versionName,
    type DecodedImage,
    type DecodedSide,
    type DecodedVersions,
    type ImageMode,
} from "../diffImage"
import {
    NO_EXPANSION,
    TEXT_MISMATCH,
    TextRefusal,
    expandControls,
    expandGap,
    expandLabel,
    expandText,
    hiddenLines,
    isRevealed,
    revealedLineLabel,
    shownHunks,
    textMatches,
    type ExpandEdge,
    type Expansion,
    type ShownHunk,
} from "../diffContext"
import { escapeLine, escapeText, hunksWarn, sourceOffsetIn, type Segment } from "../hiddenChars"
import { reuseMap } from "../slotCache"
import { useDiffHorizontalScroll } from "../hooks/useDiffHorizontalScroll"
import { contentIsVisible, keepContentPlace, observeContent, type PrContentLoading } from "../prContentLoading"
import type { DiffContent, DiffFile, Hunk, ImageVersions, Line, LineKind } from "../types"

export interface DiffViewProps {
    visible?: boolean
    /// PR-only mixed scheduling. Other hosts retain their own read timing.
    automaticReads?: PrContentLoading
    automaticReady?: boolean
    navigation?: DiffNavigation
    /// Optional host-controlled single-file presentation. Keep the complete
    /// model so switching files never resets loads, folds or mounted editors.
    selection?: DiffFileSelection
    /// The model, in the order its sections and navigator rows are shown.
    files: DiffFile[]
    /// The names of the two sides, which the toolbar shows, escaped, while
    /// side by side is in effect: commit detail's first parent and commit, a
    /// pull request's base and head branches.
    sideNames: { old: string; new: string }
    /// Reads one withheld file alone. Offered only for a withheld file; the
    /// file it resolves to replaces that file's content and nothing else.
    loadFile: (file: DiffFile) => Promise<DiffFile>
    /// A file's slots (`diff-view`: *Diff View Hosts*): its header extra, its
    /// preamble, its per-hunk slots and the hunks the host folds, such as a
    /// pull request's marks and threads; undefined for a file that has none.
    /// Commit detail passes none, and its files render as they always have.
    /// The file carries its loaded content once a withheld read settles, with
    /// a stable identity until that content or the host's model changes.
    ///
    /// The host guarantees that a file's `FileSlots`, and each value in it,
    /// keeps its identity while that file's own inputs are unchanged; the view
    /// then renders again only the sections whose slots changed, and leaves
    /// its fold bookkeeping alone when none did (`diff-view`: *Host Slot
    /// Updates Re-render Only Their File*).
    fileSlots?: (file: DiffFile) => FileSlots | undefined
    /// Reads one image file's two versions (`diff-view`: *Image Comparison*),
    /// never its content. A host that passes none sees image files as any
    /// other files.
    readImage?: (file: DiffFile) => Promise<ImageVersions>
    /// Reads one file's new version as its lines, for expanding the hidden
    /// context around its hunks (`diff-view`: *Hidden Context Can Be
    /// Expanded*), once per file and `files` array; rejects with the words to
    /// show beside the control. A host that passes none offers no expansion.
    readText?: (file: DiffFile) => Promise<readonly string[]>
    /// When the image reader reads: as each image file's section nears the
    /// view, or when the reader asks. On request when not given.
    imageReads?: ImageReads
    /// Told when a version that is an image cannot be drawn by the web view.
    onImageUndrawable?: (file: DiffFile) => void
    /// Opens an image file's versions in their own window to zoom
    /// (`diff-view`: *Image Comparison*, Zooming). A host that passes none
    /// offers no Zoom.
    zoomImage?: (file: DiffFile) => void
    /// What a host may ask of the view: to collapse a section once.
    ref?: Ref<DiffViewHandle>
}

/// When a host's image reader reads (`diff-view`: *Diff View Hosts*).
export type ImageReads = "nearView" | "onRequest"

/// What a host adds to one file's hunks (`diff-view`: *Diff View Hosts*,
/// *Folded Hunks*). Indices count the file's hunks from zero, as rendered.
export interface HunkSlots {
    /// The hunks the host folds: each renders as one row, its heading, until
    /// the reader shows it.
    folded: ReadonlySet<number>
    /// Rendered in a hunk's heading row, in the gutter left of its `@@`
    /// heading, folded or not. Given no column, and the same in either layout.
    heading: (index: number, hunk: Hunk) => ReactNode
    /// Rendered as a row after an unfolded hunk's last line, across the
    /// section's full width; nothing renders no row.
    end: (index: number, hunk: Hunk) => ReactNode
}

/// Content for one rendered line, keyed by the side and number the view
/// assigns that line (`diff-view`: *Provider-Neutral Diff Line Slots*). The
/// file identity is the `FileSlots` this lookup belongs to: the host builds
/// them through `fileSlots(file)`, whose key is `fileKey(file)` — the new
/// path, or the old path when the file was deleted. A context line is asked
/// for both sides independently; a filler is never asked. Return nothing for
/// no content.
export type LineSlot = (side: Side, line: number) => ReactNode

/// A host's one action for a rendered line, by its side-qualified identity:
/// a small control the view draws in the line's gutter, shown while the
/// row is hovered or the control has keyboard focus, so a line offers its
/// action without a row of its own. A unified context line asks the new
/// side first and the old side only when the new answers nothing.
export type LineAction = (side: Side, line: number) => ReactNode

/// One file's slots (`DiffViewProps.fileSlots`). None is given a column, and
/// each renders the same in either layout.
export interface FileSlots {
    /// Rendered inside the file's sticky header, such as a pull request's
    /// "viewed" mark.
    headerExtra?: ReactNode
    /// Rendered between the header and the first hunk, across the section's
    /// full width, such as a pull request's review threads.
    preamble?: ReactNode
    /// The file's per-hunk slots and the hunks the host folds.
    hunks?: HunkSlots
    /// Content for one line of this file, by its side-qualified identity.
    /// Unified and one-sided layouts render it after its line across the
    /// section; side by side renders it beneath its half, both halves of a
    /// paired row being possible. It is outside the diff model, its
    /// numbering, pairing and copied text.
    line?: LineSlot
    /// One gutter action per line, drawn on hover or focus (see
    /// [`LineAction`]). Outside the copied text like every slot.
    lineAction?: LineAction
    /// One range of one side's lines to highlight, such as the lines a new
    /// comment covers (`diff-view`: *Host Range Highlight*). Every rendered
    /// line of that side numbered in it is marked `data-in-range`, in either
    /// layout; nothing else about the line changes.
    range?: LineRangeHighlight
}

/// Lines `startLine` to `line` of one side, both included.
export interface LineRangeHighlight {
    side: Side
    startLine: number
    line: number
}

/// What the view does for its host on request.
export interface DiffViewHandle {
    /// Collapses `file`'s section, once, as its header's toggle would: the
    /// collapse is the view's state, and the toggle reverses it.
    collapse: (file: DiffFile) => void
    reveal: (path: string) => void
    /// The section of the file `path` names, hidden or not; null when the
    /// view has none.
    section: (path: string) => HTMLElement | null
    /// Moves focus to the heading of the file `path` names, without
    /// scrolling: a host that selects files gives each heading a focus of
    /// its own, named by its path.
    focusHeading: (path: string) => void
}

export interface DiffNavigation {
    controls: {
        search: ReactNode
        filter: ReactNode
        clear?: ReactNode
    }
    candidates: ReadonlySet<string>
    remaining: ReadonlySet<string>
    badges: ReadonlyMap<string, NavigatorReviewBadge>
    progressKnown: boolean
    /// The review file groups' names, in order. When present, each group's
    /// files (by their badge's `group`) leave the tree for a section of
    /// their own below it, open until the reader closes it, and the files a
    /// skip pattern matches for a last one, closed until the reader opens
    /// it. The host leaves it out while a search narrows the list, where
    /// every match belongs in view; a filter keeps the sections.
    groups?: readonly string[]
    /// Marks a file viewed, or unmarks a viewed one. When present, a row's
    /// review mark is a control for it, except on a skipped file and on one
    /// whose state is unknown; the row itself still only selects.
    onMark?: (path: string, viewed: boolean) => void
}

export interface DiffFileSelection {
    path: string
    onSelect: (path: string) => void
    controls?: ReactNode
    /// Host actions carried to the toolbar's trailing edge.
    trailing?: ReactNode
}

/// A withheld file's read on request, by its key.
type FileLoad =
    | { status: "loading" }
    | { status: "failed"; message: string }
    | { status: "loaded"; file: DiffFile }

/// An image file's read of its versions, by its key.
type ImageRead =
    | { status: "loading" }
    | { status: "failed"; message: string }
    | { status: "read"; versions: DecodedVersions }

/// A file's expanded context, by its key: its new version once read, what
/// each gap revealed, the gap whose read is running, the gap whose read
/// failed, with the words to show beside its control, and whether the source
/// refused the text, or it did not match, which no later step changes.
interface FileExpansion {
    text: readonly string[] | null
    gaps: Expansion
    reading: number | null
    failure: { gap: number; message: string } | null
    refused: boolean
}

const NO_FILE_EXPANSION: FileExpansion = {
    text: null,
    gaps: NO_EXPANSION,
    reading: null,
    failure: null,
    refused: false,
}
const NO_EXPANSIONS: ReadonlyMap<string, FileExpansion> = new Map()
const NO_LOADS: ReadonlyMap<string, FileLoad> = new Map()
const NO_KEYS: ReadonlySet<string> = new Set()
const NO_SHOWN: ShownHunks = new Map()
const NO_IMAGES: ReadonlyMap<string, ImageRead> = new Map()
const NO_MODES: ReadonlyMap<string, ImageMode> = new Map()

const LAYOUT_OPTIONS: readonly ChoiceOption<DiffLayout>[] = [
    { value: "unified", label: "Unified" },
    { value: "split", label: "Side by side" },
]

const MARKERS: Record<LineKind, string> = { context: " ", added: "+", removed: "−" }

/// The one diff renderer every host uses (`diff-view`: *Diff View Hosts*;
/// design D5): commit detail and the pull-request viewer. A host passes the
/// model, the names of its two sides and a loader for withheld files, and adds
/// what it needs through its per-file and per-hunk slots, the hunks it folds
/// and a request to collapse a section; nothing else forks.
///
/// The view owns the layout control, and lays the same model out unified or
/// side by side (D8). The decisions live in pure modules with their tests —
/// `diffLayout.ts`, `diffFiles.ts`, `diffHighlight.ts` and `hiddenChars.ts` —
/// and this component only measures, renders and wires events to them.
///
/// Everything it holds is view state, kept per file key and never persisted:
/// collapse, loaded content and the folded hunks the reader showed (both
/// dropped when the host passes a new `files` array), and the navigator's
/// mark. The layout is read from the surface's stored choice once, as the
/// view mounts, so a host that re-renders with new files keeps the open
/// view's layout, and one that remounts the view for another commit or pull
/// request starts from the stored choice.
///
/// Folding, showing and collapsing keep one row where it was (*Folded
/// Hunks*): the row the reader acted on, and otherwise the topmost visible
/// line, recorded before the change reaches the page and restored before it
/// paints.
export function DiffView({
    visible = true,
    navigation,
    selection,
    files,
    sideNames,
    loadFile,
    fileSlots,
    readImage,
    readText,
    imageReads = "onRequest",
    automaticReads,
    automaticReady = true,
    onImageUndrawable,
    zoomImage,
    ref,
}: DiffViewProps) {
    const [chosen, setChosen] = useState<DiffLayout>(() => readStoredLayout())
    // Whether lines wrap (`diff-view`: *Lines Can Wrap*): the surface's stored
    // choice, read once as the view mounts, like the layout.
    const [wrap, setWrap] = useState(() => readStoredWrap())
    // The navigator's width, once the reader has dragged it: null leaves the
    // stylesheet's. Published as the custom property the probe also reads, so
    // the fold side by side needs follows the dragged width.
    const [navigatorWidth, setNavigatorWidth] = useState<number | null>(() => readStoredNavigatorWidth())
    const resizeNavigator = useCallback((width: number, keep: boolean) => {
        const next = clampNavigatorWidth(width)
        setNavigatorWidth(next)
        if (keep) { storeNavigatorWidth(next) }
    }, [])
    // The layout in effect: null until the sections column has been measured,
    // which happens before the first paint, so no row ever paints in one
    // layout and then flips to the other (*No flash of the wrong layout*).
    const [inEffect, setInEffect] = useState<DiffLayout | null>(null)
    // Whether the layout control shows: hidden under a coarse pointer while
    // side by side could not apply, decided with the layout as the widths are
    // measured, and hidden there until they are (`layoutControlShown`). The
    // ref holds the last decision, which the next one's hysteresis reads.
    const [layoutShown, setLayoutShown] = useState(() => !coarsePointer())
    const layoutShownRef = useRef(layoutShown)
    const [collapsed, setCollapsed] = useState<ReadonlySet<string>>(NO_KEYS)
    const [revealPath, setRevealPath] = useState<string | null>(null)
    const [navigatorOpen, setNavigatorOpen] = useState(false)
    const selectedPath = selection?.path
    const selectFile = selection?.onSelect
    // Loaded content belongs to the `files` array it was read for, so a new
    // array from the host drops it with no effect and no stale frame.
    const [loadState, setLoadState] = useState(() => ({ files, byKey: NO_LOADS }))
    const loads = loadState.files === files ? loadState.byKey : NO_LOADS
    // The folded hunks the reader showed belong to the `files` array they
    // were shown in, as loaded content does.
    const [shownState, setShownState] = useState(() => ({ files, byKey: NO_SHOWN }))
    const shown = shownState.files === files ? shownState.byKey : NO_SHOWN
    // An image file's read and its comparison mode belong to the `files`
    // array they were made in, as loaded content does: never persisted.
    const [imageState, setImageState] = useState(() => ({ files, byKey: NO_IMAGES }))
    const images = imageState.files === files ? imageState.byKey : NO_IMAGES
    const [modeState, setModeState] = useState(() => ({ files, byKey: NO_MODES }))
    const modes = modeState.files === files ? modeState.byKey : NO_MODES
    // Expanded context belongs to the `files` array it was expanded in, as
    // loaded content does: a new model shows its hunks as they come.
    const [expandState, setExpandState] = useState(() => ({ files, byKey: NO_EXPANSIONS }))
    const expansions = expandState.files === files ? expandState.byKey : NO_EXPANSIONS
    // Under host selection, the files whose sections have been built: each
    // the first time it is selected or revealed, then kept, hidden when not
    // selected, so its loads, folds and editors survive (`diff-view`:
    // *Host-Selected File Visibility*; design D4). A file never shown is
    // never built. Unlike loaded content, a key outlives a new `files` array:
    // a re-read after a push must not drop a shown file's unsent reply or
    // edit. A key the new model lacks is pruned (rendering maps over `files`,
    // so it would draw nothing anyway), so a file that leaves and comes back
    // is built again only when shown. Grown during render, so the section a
    // selection names is in the very commit that selects it.
    const [builtState, setBuiltState] = useState(() => ({ files, keys: NO_KEYS }))
    let built = builtState.keys
    let builtChanged = false
    if (builtState.files !== files) {
        const present = new Set(files.map(fileKey))
        const kept = Array.from(built).filter((key) => present.has(key))
        built = kept.length === built.size ? built : new Set(kept)
        builtChanged = true
    }
    if (selectedPath !== undefined && !built.has(selectedPath)) {
        built = new Set(built).add(selectedPath)
        builtChanged = true
    }
    if (builtChanged) {
        setBuiltState({ files, keys: built })
    }
    const fallbackId = useId()
    const wrapId = useId()

    const rootRef = useRef<HTMLDivElement>(null)
    const toolbarRef = useRef<HTMLDivElement>(null)
    const visibleRef = useRef(visible)
    visibleRef.current = visible
    const bodyRef = useRef<HTMLDivElement>(null)
    const sectionsRef = useRef<HTMLDivElement>(null)
    const chProbeRef = useRef<HTMLSpanElement>(null)
    const navigatorProbeRef = useRef<HTMLSpanElement>(null)

    // Mirrors for the measuring callback and the document listeners, which
    // outlive any one render.
    const chosenRef = useRef(chosen)
    chosenRef.current = chosen
    const filesRef = useRef(files)
    filesRef.current = files
    const loadFileRef = useRef(loadFile)
    loadFileRef.current = loadFile
    const readImageRef = useRef(readImage)
    readImageRef.current = readImage
    const readTextRef = useRef(readText)
    readTextRef.current = readText
    const expansionsRef = useRef(expansions)
    expansionsRef.current = expansions
    const onUndrawableRef = useRef(onImageUndrawable)
    onUndrawableRef.current = onImageUndrawable
    const zoomImageRef = useRef(zoomImage)
    zoomImageRef.current = zoomImage
    // The last layout decided, which is the hysteresis' "until then". State
    // only mirrors it for rendering, so two measurements before a render
    // still decide from the right previous layout.
    const decidedRef = useRef<DiffLayout | null>(null)
    // The reader's place, taken as a switch begins and restored once the new
    // layout has rendered, before it paints.
    const placeRef = useRef<Place | null>(null)
    const asyncRestoreRef = useRef<(() => void) | null>(null)
    const mounted = useRef(true)
    const flights = useRef(new WeakMap<DiffFile[], Map<string, Promise<void>>>())
    const autoLatest = useRef({ visible, collapsed, loads, images, automaticReads, automaticReady, selectedPath })
    autoLatest.current = { visible, collapsed, loads, images, automaticReads, automaticReady, selectedPath }
    useEffect(() => {
        mounted.current = true
        return () => { mounted.current = false }
    }, [])
    // The scroll position that restoring the place set, for the navigator,
    // which tells it from a reader's scroll.
    const restoredTopRef = useRef<number | null>(null)
    // The side named for selection: a ref and an attribute on the root, so a
    // drag across thousands of rows renders nothing.
    const namedSideRef = useRef<Side | null>(null)
    // Keeping the reader's place across a fold, a show or a collapse: the
    // row the reader just acted on, measured as the click began; the place a
    // fold change keeps, taken while the page still shows the folds before
    // it; and the folds the page shows now.
    const actedOnRef = useRef<Anchor | null>(null)
    const foldPlaceRef = useRef<Anchor | null>(null)
    const committedFoldsRef = useRef<string | null>(null)

    // ---- Measuring ------------------------------------------------------

    /// Decide the navigator's fold and the layout in effect from the widths
    /// as they stand: the view's and the sections column's, in `ch` of the
    /// code font, which the probe measures so the thresholds follow the
    /// font's size and the zoom. Never the window's width.
    const measure = useCallback(() => {
        if (!visibleRef.current) { return }
        const root = rootRef.current
        const body = bodyRef.current
        const sections = sectionsRef.current
        const chProbe = chProbeRef.current
        const navigatorProbe = navigatorProbeRef.current
        if (!root || !body || !sections || !chProbe || !navigatorProbe) { return }
        // Every width in layout pixels, which no transform on an ancestor
        // scales. The probe is a hundred `ch` wide, for a precise one.
        const chPx = chProbe.offsetWidth / 100
        // The navigator's width is the stylesheet's, read off a probe, never
        // off the navigator itself, which may already be folded.
        const viewCh = widthInCh(body.clientWidth, chPx)
        const navigatorCh = widthInCh(navigatorProbe.offsetWidth, chPx)
        const folds = navigatorFoldsForSplit(chosenRef.current, viewCh, navigatorCh)
        // An attribute the stylesheet folds on, set here rather than through
        // a render so the sections column below is read in its folded width.
        root.toggleAttribute("data-navigator-folded", folds)
        const next = layoutInEffect(
            chosenRef.current,
            widthInCh(sections.clientWidth, chPx),
            decidedRef.current ?? "unified",
        )
        decidedRef.current = next
        setInEffect(next)
        // Judged on the width side by side would get, whichever layout is
        // chosen, against whether the control showed until now.
        layoutShownRef.current = layoutControlShown(
            coarsePointer(),
            splitWidthCh(viewCh, navigatorCh),
            layoutShownRef.current,
        )
        setLayoutShown(layoutShownRef.current)
    }, [])

    useLayoutEffect(() => {
        measure()
    }, [chosen, visible, measure])

    // One observer keeps both widths current, as `FigureLightbox` does: the
    // view and the sections column for the space, the probe for the font.
    useLayoutEffect(() => {
        const observer = new ResizeObserver(() => measure())
        for (const element of [
            bodyRef.current,
            sectionsRef.current,
            chProbeRef.current,
            navigatorProbeRef.current,
        ]) {
            if (element) { observer.observe(element) }
        }
        return () => observer.disconnect()
    }, [measure])

    // Restore the reader's place once the layout a switch decided is the one
    // rendered. Runs after the measuring effect above, which is what decides
    // it, and after every commit, since the new layout may land a render
    // later.
    useLayoutEffect(() => {
        if (asyncRestoreRef.current) {
            asyncRestoreRef.current()
            asyncRestoreRef.current = null
            placeRef.current = null
        }
        const place = placeRef.current
        if (!visible || place === null || inEffect !== decidedRef.current) { return }
        placeRef.current = null
        restoredTopRef.current = restorePlace(sectionsRef.current, place)
    })

    // ---- The layout control ---------------------------------------------

    // While lines wrap, a row reflows across a switch: its place keeps its
    // top in view (`wrappedRowOffset`).
    const choose = useCallback((next: DiffLayout) => {
        placeRef.current = wrap ? recordWrappedPlace(sectionsRef.current) : recordPlace(sectionsRef.current)
        // Best-effort: a refused write keeps the choice for this view alone,
        // and the next diff opens in the layout stored before.
        storeLayout(next)
        setChosen(next)
    }, [wrap])

    // Wrapping changes every long line's height, so the reader's place is
    // kept across it as across a layout switch, a row recorded wrapped
    // keeping its top in view.
    const chooseWrap = useCallback((next: boolean) => {
        placeRef.current = recordWrappedPlace(sectionsRef.current)
        storeWrap(next)
        setWrap(next)
    }, [])

    // ---- Collapse and loading -------------------------------------------

    const toggle = useCallback((key: string) => {
        setCollapsed((previous) => {
            const next = new Set(previous)
            if (!next.delete(key)) { next.add(key) }
            return next
        })
    }, [])

    const load = useCallback((file: DiffFile): Promise<void> => {
        const key = fileKey(file)
        const requestedFor = filesRef.current
        let running = flights.current.get(requestedFor)
        if (!running) { flights.current.set(requestedFor, running = new Map()) }
        const pending = running.get(`diff:${key}`)
        if (pending) { return pending }
        const settle = (next: FileLoad) => {
            if (!mounted.current || filesRef.current !== requestedFor) { return }
            if (next.status === "loaded" && autoLatest.current.automaticReads) {
                const section = sectionOf(sectionsRef.current, key)
                if (section && !section.hidden) {
                    asyncRestoreRef.current ??= keepContentPlace(section, true)
                    placeRef.current ??= recordPlace(sectionsRef.current)
                }
            }
            setLoadState((previous) => {
                // A read that lands after the host passed new files is
                // dropped with the content it would have replaced.
                if (filesRef.current !== requestedFor) { return previous }
                const byKey = new Map(previous.files === requestedFor ? previous.byKey : [])
                byKey.set(key, next)
                return { files: requestedFor, byKey }
            })
        }
        settle({ status: "loading" })
        const promise = Promise.resolve().then(() => loadFileRef.current(file)).then(
            (loaded) => settle({ status: "loaded", file: { ...file, content: loaded.content } }),
            (error: unknown) => settle({ status: "failed", message: String(error) }),
        ).finally(() => running.delete(`diff:${key}`))
        running.set(`diff:${key}`, promise)
        return promise
    }, [])

    // ---- Expanded context -----------------------------------------------

    /// One step at gap `gap` of a file's hunks. The first reads the file's
    /// text through the host and steps once it lands; later steps read
    /// nothing. A text that is not the version the hunks show, or a failed
    /// read, leaves the hunks as they were and says why beside the control;
    /// a refused or mismatched text ends the file's expansion, so it is never
    /// read again. A read that lands after the host passed new files is
    /// dropped, as a load is.
    const expandContext = useCallback(
        (file: DiffFile, hunks: readonly Hunk[], gap: number, edge: ExpandEdge) => {
            const key = fileKey(file)
            const requestedFor = filesRef.current
            const update = (change: (previous: FileExpansion) => FileExpansion) => {
                if (!mounted.current) { return }
                setExpandState((previous) => {
                    if (filesRef.current !== requestedFor) { return previous }
                    const byKey = new Map(previous.files === requestedFor ? previous.byKey : [])
                    byKey.set(key, change(byKey.get(key) ?? NO_FILE_EXPANSION))
                    return { files: requestedFor, byKey }
                })
            }
            const current = expansionsRef.current.get(key)
            if (current?.refused) { return }
            const text = current?.text
            if (text) {
                update((previous) => ({
                    ...previous,
                    gaps: expandGap(hunks, gap, text.length, previous.gaps, edge),
                    failure: null,
                }))
                return
            }
            const reader = readTextRef.current
            if (!reader) { return }
            let running = flights.current.get(requestedFor)
            if (!running) { flights.current.set(requestedFor, running = new Map()) }
            if (running.has(`text:${key}`)) { return }
            update((previous) => ({ ...previous, reading: gap, failure: null }))
            const promise = Promise.resolve().then(() => reader(file)).then(
                (lines) => update((previous) =>
                    textMatches(hunks, lines)
                        ? {
                            ...previous,
                            text: lines,
                            reading: null,
                            gaps: expandGap(hunks, gap, lines.length, previous.gaps, edge),
                        }
                        : { ...previous, reading: null, refused: true, failure: { gap, message: TEXT_MISMATCH } }),
                (error: unknown) => update((previous) => ({
                    ...previous,
                    reading: null,
                    refused: error instanceof TextRefusal,
                    failure: { gap, message: String(error) },
                })),
            ).finally(() => running.delete(`text:${key}`))
            running.set(`text:${key}`, promise)
        },
        [],
    )

    // ---- Image reads ----------------------------------------------------

    /// Reads one image file's versions through the host's reader, decoding
    /// each image's bytes once. A read that lands after the host passed new
    /// files is dropped, as a load is.
    const readImageFile = useCallback((file: DiffFile): Promise<void> => {
        const reader = readImageRef.current
        if (!reader) { return Promise.resolve() }
        const key = fileKey(file)
        const requestedFor = filesRef.current
        let running = flights.current.get(requestedFor)
        if (!running) { flights.current.set(requestedFor, running = new Map()) }
        const pending = running.get(`image:${key}`)
        if (pending) { return pending }
        const settle = (next: ImageRead) => {
            if (!mounted.current || filesRef.current !== requestedFor) { return }
            if (next.status === "read" && autoLatest.current.automaticReads) {
                const section = sectionOf(sectionsRef.current, key)
                if (section && !section.hidden) {
                    asyncRestoreRef.current ??= keepContentPlace(section, true)
                    placeRef.current ??= recordPlace(sectionsRef.current)
                }
            }
            setImageState((previous) => {
                if (filesRef.current !== requestedFor) { return previous }
                const byKey = new Map(previous.files === requestedFor ? previous.byKey : [])
                byKey.set(key, next)
                return { files: requestedFor, byKey }
            })
        }
        settle({ status: "loading" })
        const promise = Promise.resolve().then(() => reader(file)).then(
            (versions) => settle({ status: "read", versions: decodeVersions(versions) }),
            (error: unknown) => settle({ status: "failed", message: String(error) }),
        ).finally(() => running.delete(`image:${key}`))
        running.set(`image:${key}`, promise)
        return promise
    }, [])

    // The near-view queue of the files array it reads for: a new array
    // starts a new queue, and the old one's reads land in nothing.
    const queueRef = useRef<{ files: DiffFile[]; queue: NearViewQueue } | null>(null)
    const queueFor = useCallback((): NearViewQueue => {
        const current = filesRef.current
        if (queueRef.current?.files !== current) {
            queueRef.current?.queue.dispose()
            const queue = new NearViewQueue((key) => {
                const file = current.find((candidate) => fileKey(candidate) === key)
                return file ? readImageFile(file) : Promise.resolve()
            })
            queueRef.current = { files: current, queue }
        }
        return queueRef.current.queue
    }, [readImageFile])

    // One observer for every image placeholder, rooted at the scroll port,
    // whose margin of one viewport height above and below is "near the view".
    const observerRef = useRef<IntersectionObserver | null>(null)
    const observeImage = useCallback(
        (element: HTMLElement): (() => void) => {
            if (autoLatest.current.automaticReads) { return () => {} }
            const key = element.dataset.imagePlaceholder
            if (key === undefined) { return () => {} }
            let observer = observerRef.current
            if (!observer) {
                const port = scrollPortOf(sectionsRef.current)
                const margin = port?.clientHeight ?? window.innerHeight
                observer = new IntersectionObserver(
                    (entries) => {
                        const queue = queueFor()
                        for (const entry of entries) {
                            const near = (entry.target as HTMLElement).dataset.imagePlaceholder
                            if (near === undefined) { continue }
                            if (entry.isIntersecting && autoLatest.current.visible &&
                                (autoLatest.current.selectedPath === undefined || autoLatest.current.selectedPath === near)) { queue.near(near) }
                            else { queue.left(near) }
                        }
                    },
                    { root: port, rootMargin: `${margin}px 0px` },
                )
                observerRef.current = observer
            }
            observer.observe(element)
            const observing = observer
            return () => {
                observing.unobserve(element)
                queueFor().left(key)
            }
        },
        [queueFor],
    )
    useEffect(() => () => {
        observerRef.current?.disconnect()
        queueRef.current?.queue.dispose()
    }, [])

    useEffect(() => {
        if (!automaticReads || !sectionsRef.current) { return }
        const generation = automaticReads.modelKey(files)
        const cleanups: (() => void)[] = []
        for (const node of sectionsRef.current.querySelectorAll<HTMLElement>("[data-file-key]")) {
            const key = node.dataset.fileKey
            const file = files.find(f => fileKey(f) === key)
            if (!file || key === undefined) { continue }
            const loaded = loads.get(key)
            const content = contentOf(file, loads)
            const image = readImageRef.current && isImageFile({ ...file, content })
            const kind = automaticReadKind(content.kind === "withheld", image)
            if (!kind || content.kind === "tooLarge" || isLfsPointerFile({ ...file, content })) { continue }
            if ((kind === "diff" && loaded) || (kind === "image" && images.has(key))) { continue }
            const work = automaticReads.watch(`${generation}:${kind}:${key}`, kind,
                () => kind === "diff" ? load(file) : readImageFile(file),
                () => filesRef.current === files && autoLatest.current.visible && autoLatest.current.automaticReady
                    && (autoLatest.current.selectedPath === undefined || autoLatest.current.selectedPath === key)
                    && !autoLatest.current.collapsed.has(key) && contentIsVisible(node))
            const off = observeContent(node, work.near)
            cleanups.push(() => { off(); work.dispose() })
        }
        return () => { for (const off of cleanups) { off() } }
    }, [automaticReads, files, loads, images, collapsed, visible, automaticReady, inEffect, selectedPath, load, readImageFile])

    /// Reads an image file as its host says: "Show image" reads it at once,
    /// and "Try again" near the view reads it next in the queue.
    const requestImage = useCallback(
        (file: DiffFile) => {
            if (imageReads === "nearView" && !automaticReads) { queueFor().retry(fileKey(file)) }
            else { void readImageFile(file) }
        },
        [imageReads, automaticReads, queueFor, readImageFile],
    )

    const chooseMode = useCallback((key: string, mode: ImageMode) => {
        const chosenFor = filesRef.current
        setModeState((previous) => {
            const byKey = new Map(previous.files === chosenFor ? previous.byKey : [])
            byKey.set(key, mode)
            return { files: chosenFor, byKey }
        })
    }, [])
    const requestLoad = useCallback((file: DiffFile) => { void load(file) }, [load])

    const reportUndrawable = useCallback((file: DiffFile) => {
        onUndrawableRef.current?.(file)
    }, [])

    // Stable, so a host's new callback re-renders no section.
    const zoom = useCallback((file: DiffFile) => {
        zoomImageRef.current?.(file)
    }, [])

    // ---- Folds and showing ----------------------------------------------

    // Each file's slots, by key, whose values keep their identity while a
    // file's inputs do. The previous map, and the hunk map derived from it,
    // are kept when no entry changed, so a host render that changed no file's
    // slots reruns neither the pruning below nor the place-keeping `folds`,
    // and every section skips its render.
    const allSlotsRef = useRef<ReadonlyMap<string, FileSlots | undefined> | null>(null)
    const allSlots = useMemo(() => {
        const next = new Map(files.map((file) => {
            const loaded = loads.get(fileKey(file))
            const rendered = loaded?.status === "loaded" ? loaded.file : file
            return [fileKey(file), fileSlots?.(rendered)] as const
        }))
        return (allSlotsRef.current = reuseMap(allSlotsRef.current, next))
    }, [files, loads, fileSlots])

    // The hunk slots alone, which is what fold bookkeeping reads. Kept when
    // every file's `hunks` is the same object, which holds across a host
    // render that rebuilt no file's slots; a file whose slots were rebuilt
    // for any reason brings a new `hunks` with them.
    const slotsByKeyRef = useRef<ReadonlyMap<string, HunkSlots | undefined> | null>(null)
    const slotsByKey = useMemo(() => {
        const next = new Map([...allSlots].map(([key, slots]) => [key, slots?.hunks] as const))
        return (slotsByKeyRef.current = reuseMap(slotsByKeyRef.current, next))
    }, [allSlots])

    const show = useCallback((key: string, index: number, isShown: boolean) => {
        const shownFor = filesRef.current
        setShownState((previous) => {
            const byKey = previous.files === shownFor ? previous.byKey : NO_SHOWN
            return { files: shownFor, byKey: withShown(byKey, key, index, isShown) }
        })
    }, [])

    // A hunk the host stops folding forgets that the reader showed it, so the
    // host folding it again folds it. Settles at once: nothing to drop leaves
    // the state as it is.
    useLayoutEffect(() => {
        setShownState((previous) => {
            const byKey = pruneShown(previous.byKey, (key) => slotsByKey.get(key)?.folded)
            return byKey === previous.byKey ? previous : { files: previous.files, byKey }
        })
    }, [slotsByKey])

    // What the page folds and collapses, as one value: when it changes, the
    // reader's place is kept across the change. An image file's comparison
    // replacing its placeholder, and its mode, count as such a change
    // (`diff-view`: *Image Comparison*, the reader's place).
    const folds = useMemo(() => {
        const parts: string[] = []
        for (const [key, slots] of slotsByKey) {
            const folded = [...(slots?.folded ?? [])].filter(
                (index) => !shown.get(key)?.has(index),
            )
            if (folded.length > 0 || collapsed.has(key)) {
                parts.push(`${key}\u0000${collapsed.has(key) ? "c" : ""}${folded.join(",")}`)
            }
        }
        for (const [key, read] of images) {
            if (read.status === "read") { parts.push(`${key}\u0000i${modes.get(key) ?? "both"}`) }
        }
        return parts.join("\u0001")
    }, [slotsByKey, shown, collapsed, images, modes])

    // Taken during the render that changes the folds, while the page still
    // shows the ones before: the row the reader acted on, else the topmost
    // visible line. Taken once per change, so a render React throws away
    // and repeats takes the same place.
    if (
        inEffect !== null &&
        committedFoldsRef.current !== null &&
        folds !== committedFoldsRef.current &&
        foldPlaceRef.current === null
    ) {
        foldPlaceRef.current = actedOnRef.current ?? placeAnchor(recordPlace(sectionsRef.current))
    }

    useLayoutEffect(() => {
        actedOnRef.current = null
        if (folds === committedFoldsRef.current) { return }
        const first = committedFoldsRef.current === null
        committedFoldsRef.current = folds
        const anchor = foldPlaceRef.current
        foldPlaceRef.current = null
        if (visible && !first && anchor) { restoredTopRef.current = restoreAnchor(sectionsRef.current, anchor) }
    }, [folds, visible])

    // The row the reader acts on, measured before anything changes the page.
    // An action that changes nothing leaves no anchor for a later change.
    const actOn = useCallback((anchor: Anchor | null) => {
        actedOnRef.current = anchor
        setTimeout(() => {
            if (actedOnRef.current === anchor) { actedOnRef.current = null }
        }, 0)
    }, [])

    // A click in a hunk's heading row, its end row, or its file's header.
    const onClickCapture = useCallback(
        (event: MouseEvent<HTMLDivElement>) => {
            if (event.target instanceof Element) { actOn(anchorAt(event.target)) }
        },
        [actOn],
    )

    useImperativeHandle(
        ref,
        () => ({
            collapse(file: DiffFile) {
                const key = fileKey(file)
                const header = sectionOf(sectionsRef.current, key)?.querySelector(
                    ".diff-file-header",
                )
                actOn(header ? anchorAt(header) : null)
                setCollapsed((previous) =>
                    previous.has(key) ? previous : new Set(previous).add(key),
                )
            },
            reveal(path: string) {
                if (filesRef.current.some((file) => fileKey(file) === path)) {
                    selectFile?.(path)
                    setBuiltState((previous) =>
                        previous.keys.has(path)
                            ? previous
                            : { files: previous.files, keys: new Set(previous.keys).add(path) },
                    )
                }
                setCollapsed((previous) => {
                    const next = new Set(previous)
                    next.delete(path)
                    return next
                })
                for (const index of slotsByKey.get(path)?.folded ?? []) { show(path, index, true) }
                setRevealPath(path)
            },
            section(path: string) {
                return sectionOf(sectionsRef.current, path)
            },
            focusHeading(path: string) {
                sectionOf(sectionsRef.current, path)
                    ?.querySelector<HTMLElement>("[data-file-heading]")
                    ?.focus({ preventScroll: true })
            },
        }),
        [actOn, slotsByKey, show, selectFile],
    )

    const lastSelectionRef = useRef(selectedPath)
    useLayoutEffect(() => {
        if (!visible || selectedPath === lastSelectionRef.current) { return }
        lastSelectionRef.current = selectedPath
        const target = toolbarRef.current
        const port = scrollPortOf(sectionsRef.current)
        if (target && port) {
            // Keep the paired controls in view after a switch, not scrolled
            // just above the sticky workspace header.
            port.scrollTop += target.getBoundingClientRect().top - port.getBoundingClientRect().top -
                (parseFloat(getComputedStyle(target).getPropertyValue("--diff-sticky-top")) || 0)
        }
    }, [visible, selectedPath])

    useLayoutEffect(() => {
        if (!visible || revealPath === null) { return }
        const section = sectionOf(sectionsRef.current, revealPath)
        const port = scrollPortOf(sectionsRef.current)
        if (section && !section.hidden && port) {
            port.scrollTop += section.getBoundingClientRect().top - port.getBoundingClientRect().top -
                (parseFloat(getComputedStyle(section).getPropertyValue("--diff-sticky-top")) || 0)
            section.tabIndex = -1
            section.focus({ preventScroll: true })
        }
        setRevealPath(null)
    }, [visible, revealPath, collapsed, shown, selectedPath])

    // ---- What the files show now ----------------------------------------

    // The hunks as shown, revealed context included, which is what a copy
    // reads lines from (`diff-view`: *Hidden Context Can Be Expanded*).
    const hunksByKey = useMemo(() => {
        const byKey = new Map<string, readonly Hunk[]>()
        for (const file of files) {
            const content = contentOf(file, loads)
            if (content.kind !== "hunks") { continue }
            const key = fileKey(file)
            const expansion = expansions.get(key)
            byKey.set(
                key,
                expansion?.text
                    ? shownHunks(content.hunks, expansion.text, expansion.gaps).map((shown) => shown.hunk)
                    : content.hunks,
            )
        }
        return byKey
    }, [files, loads, expansions])

    const notShownLabel = useMemo(
        () =>
            notShownInFullLabel(
                notShownInFull(files.map((file) => ({ ...file, content: contentOf(file, loads) }))),
            ),
        [files, loads],
    )

    const viewRef = useRef<ViewSnapshot | null>(null)
    viewRef.current =
        inEffect === null
            ? null
            : {
                  files,
                  inEffect,
                  hunksOf: (key) => hunksByKey.get(key),
                  folded: (key, index) =>
                      foldedHunk(slotsByKey.get(key)?.folded, shown, key, index),
              }

    // ---- Selection and copying ------------------------------------------

    // The side-naming rule, driven from the document: a pointer-down outside
    // any code cell, the view's or not, clears the side. Only the primary
    // button takes part, so opening a context menu to copy keeps the side the
    // drag named.
    useEffect(() => {
        const name = (side: Side | null) => {
            namedSideRef.current = side
            if (side === null) { rootRef.current?.removeAttribute("data-named-side") }
            else { rootRef.current?.setAttribute("data-named-side", side) }
        }
        const onPointerDown = (event: PointerEvent) => {
            if (event.button !== 0) { return }
            const root = rootRef.current
            const cell =
                event.target instanceof Element
                    ? event.target.closest<HTMLElement>(".diff-code")
                    : null
            const codeCell =
                cell && root?.contains(cell)
                    ? ((cell.dataset.side as Side | undefined) ?? "unified")
                    : null
            name(nextNamedSide(namedSideRef.current, { type: "pointerDown", codeCell }))
        }
        const onPointerUp = (event: PointerEvent) => {
            if (event.button !== 0) { return }
            const root = rootRef.current
            const selection = document.getSelection()
            const collapsed = !selection || selection.rangeCount === 0 || selection.isCollapsed
            const insideView =
                !collapsed && root !== null && selection.getRangeAt(0).intersectsNode(root)
            name(nextNamedSide(namedSideRef.current, { type: "pointerUp", collapsed, insideView }))
        }
        document.addEventListener("pointerdown", onPointerDown, true)
        document.addEventListener("pointerup", onPointerUp, true)
        return () => {
            document.removeEventListener("pointerdown", onPointerDown, true)
            document.removeEventListener("pointerup", onPointerUp, true)
        }
    }, [])

    // Every copy of a selection that reaches into the view is built here and
    // written inside the copy event, which every origin permits. Listened for
    // on the document, because a selection made by dragging leaves the focus
    // where it was, and the event fires there. A copy from a text field or an
    // editable region is that field's own, whatever the document's selection
    // still holds: Firefox keeps a field's selection apart from it, and a
    // host's editor in a slot (a reply box) holds a real document range.
    useEffect(() => {
        const onCopy = (event: ClipboardEvent) => {
            const target = event.target
            if (
                target instanceof HTMLInputElement ||
                target instanceof HTMLTextAreaElement ||
                (target instanceof HTMLElement && target.isContentEditable)
            ) {
                return
            }
            const root = rootRef.current
            const view = viewRef.current
            const selection = document.getSelection()
            if (event.defaultPrevented || !event.clipboardData || !root || !view) { return }
            if (!selection || selection.rangeCount === 0 || selection.isCollapsed) { return }
            const range = selection.getRangeAt(0)
            if (!range.intersectsNode(root)) { return }
            event.clipboardData.setData(
                "text/plain",
                clipboardText(range, root, view, namedSideRef.current),
            )
            event.preventDefault()
        }
        document.addEventListener("copy", onCopy)
        return () => document.removeEventListener("copy", onCopy)
    }, [])

    const fallback = inEffect !== null && fallbackHolds(chosen, inEffect)

    return (
        <div className="diff-view" ref={rootRef} data-review-navigation={navigation ? "" : undefined}
            data-wrap={wrap ? "" : undefined}
            data-navigator-open={navigatorOpen ? "" : undefined}
            style={navigatorWidth === null ? undefined
                : { "--diff-navigator-width": `${navigatorWidth}px` } as CSSProperties}>
            <div className="diff-view-probes" aria-hidden="true" data-copy="skip">
                <span className="diff-view-probe-ch" ref={chProbeRef} />
                <span className="diff-view-probe-navigator" ref={navigatorProbeRef} />
            </div>
            <div className="diff-toolbar" ref={toolbarRef}>
                {navigation && <button type="button" className="pull-request-view-action diff-navigator-disclosure"
                    aria-expanded={navigatorOpen} onClick={() => setNavigatorOpen((open) => !open)}>
                    Files and filters
                </button>}
                {selection?.controls}
                {layoutShown && <ChoiceGroup
                    options={LAYOUT_OPTIONS}
                    value={chosen}
                    onChange={choose}
                    label="Diff layout"
                    describedBy={fallback ? fallbackId : undefined}
                />}
                <span className="diff-wrap-control">
                    <Switch id={wrapId} checked={wrap} onChange={chooseWrap} />
                    <label htmlFor={wrapId}>Wrap lines</label>
                </span>
                {fallback && layoutShown && (
                    <span id={fallbackId} className="diff-toolbar-note">
                        {NARROW_FALLBACK_TEXT}
                    </span>
                )}
                {inEffect === "split" && (
                    <span className="diff-side-names">
                        <span className="diff-side-name">
                            <span className="diff-side-label">old</span>{" "}
                            <EscapedText text={sideNames.old} />
                        </span>{" "}
                        <span className="diff-side-name">
                            <span className="diff-side-label">new</span>{" "}
                            <EscapedText text={sideNames.new} />
                        </span>
                    </span>
                )}
                {notShownLabel !== null && (
                    <span className="diff-toolbar-count">{notShownLabel}</span>
                )}
                {selection?.trailing && (
                    <span className="diff-toolbar-trailing">{selection.trailing}</span>
                )}
            </div>
            <div className="diff-view-body" ref={bodyRef}>
                <Navigator
                    visible={visible}
                    navigation={navigation}
                    selection={selection}
                    files={files}
                    sectionsRef={sectionsRef}
                    restoredTopRef={restoredTopRef}
                    layout={inEffect}
                    collapsed={collapsed}
                    loads={loads}
                    folds={folds}
                />
                <NavigatorResizer width={navigatorWidth ?? NAVIGATOR_WIDTH.initial} onResize={resizeNavigator} />
                <div className="diff-sections" ref={sectionsRef} onClickCapture={onClickCapture}>
                    {inEffect !== null &&
                        files.map((file, index) => {
                            const key = fileKey(file)
                            if (selectedPath !== undefined && !built.has(key)) { return null }
                            return (
                                <FileSection
                                    key={key}
                                    file={file}
                                    index={index}
                                    hidden={selectedPath !== undefined && selectedPath !== key}
                                    headingFocusable={selectedPath !== undefined}
                                    content={contentOf(file, loads)}
                                    load={loads.get(key)}
                                    collapsed={collapsed.has(key)}
                                    layout={inEffect}
                                    wrap={wrap}
                                    onToggle={toggle}
                                    onLoad={requestLoad}
                                    headerExtra={allSlots.get(key)?.headerExtra}
                                    preamble={allSlots.get(key)?.preamble}
                                    slots={slotsByKey.get(key)}
                                    lineSlot={allSlots.get(key)?.line}
                                    lineAction={allSlots.get(key)?.lineAction}
                                    range={allSlots.get(key)?.range}
                                    shown={shown.get(key)}
                                    onShow={show}
                                    expansion={readText ? (expansions.get(key) ?? NO_FILE_EXPANSION) : undefined}
                                    onExpand={expandContext}
                                    imageReads={readImage ? imageReads : undefined}
                                    manualImageRequest={automaticReads !== undefined}
                                    imageRead={images.get(key)}
                                    imageMode={modes.get(key) ?? "both"}
                                    sideNames={sideNames}
                                    onImageRequest={requestImage}
                                    onImageMode={chooseMode}
                                    observeImage={observeImage}
                                    onImageUndrawable={reportUndrawable}
                                    onImageZoom={zoomImage ? zoom : undefined}
                                />
                            )
                        })}
                </div>
            </div>
        </div>
    )
}

/// A file's content as the view shows it: what its read on request brought,
/// in place of the withheld content, once it has landed.
function contentOf(file: DiffFile, loads: ReadonlyMap<string, FileLoad>): DiffContent {
    const load = loads.get(fileKey(file))
    return load?.status === "loaded" ? load.file.content : file.content
}

/// The scrolling ancestor whose port the sections scroll through. The view
/// owns no scroller of its own, so its sticky headers stick to the host's.
function scrollPortOf(element: Element | null): HTMLElement | null {
    for (let parent = element?.parentElement ?? null; parent; parent = parent.parentElement) {
        const { overflowY } = getComputedStyle(parent)
        if (overflowY === "auto" || overflowY === "scroll") { return parent }
    }
    return null
}

// -------------------------------------------------------------------------
// Keeping the reader's place across a switch
// -------------------------------------------------------------------------

/// Where the reader was: a file's section, the side and number of its
/// topmost visible line when one was found, the hunk that line belongs to or
/// the folded hunk whose heading was topmost, and how far below the port's
/// top that line, heading or section sat.
interface Place {
    file: string
    key: { side: Side; line: number } | null
    hunk: number | null
    offset: number
}

/// The reader's place, by the side-qualified identity of the topmost visible
/// line, or a folded hunk's heading when that is topmost. None while the top
/// of the diff is itself in view: the switch then keeps the scroll as it is,
/// toolbar and all.
function recordPlace(sections: HTMLElement | null): Place | null {
    const port = scrollPortOf(sections)
    if (!sections || !port) { return null }
    const portTop = port.getBoundingClientRect().top
    if (sections.getBoundingClientRect().top >= portTop) { return null }
    const rows = Array.from(sections.querySelectorAll<HTMLElement>(
        ".diff-row, .diff-split-row, [data-hunk-folded]",
    )).filter((row) => !row.closest<HTMLElement>(".diff-file")?.hidden)
    const row =
        rows[topmostVisible(rows.length, (i) => rows[i].getBoundingClientRect().bottom, portTop)]
    // Without a line below the port's top, every file left is collapsed or
    // shows a state row: keep the place by the topmost visible section.
    const sectionList = Array.from(sections.children).filter((section) => !(section as HTMLElement).hidden)
    const anchor =
        row ??
        sectionList[
            topmostVisible(
                sectionList.length,
                (i) => sectionList[i].getBoundingClientRect().bottom,
                portTop,
            )
        ]
    const section = anchor?.closest<HTMLElement>(".diff-file")
    if (!anchor || !section) { return null }
    const number = (value: string | undefined) => (value === undefined ? null : Number(value))
    const foldedHeading = row?.dataset.hunkFolded !== undefined
    const hunk = foldedHeading
        ? number(row?.dataset.hunkHeading)
        : number(row?.querySelector<HTMLElement>("[data-hunk-index]")?.dataset.hunkIndex)
    return {
        file: section.dataset.fileKey ?? "",
        key:
            row && !foldedHeading
                ? placeKey({ old: number(row.dataset.oldLine), new: number(row.dataset.newLine) })
                : null,
        hunk,
        offset: anchor.getBoundingClientRect().top - portTop,
    }
}

/// The reader's place, recorded across a wrap switch or a layout switch while
/// lines wrap: a row's offset keeps its top at or below the port's, since the
/// row reflows (`wrappedRowOffset`). A section's offset is kept as it is.
function recordWrappedPlace(sections: HTMLElement | null): Place | null {
    const place = recordPlace(sections)
    if (!place || (place.key === null && place.hunk === null)) { return place }
    return { ...place, offset: wrappedRowOffset(place.offset) }
}

/// Scroll the line or section a place names back to where it sat, and return
/// the scroll position that leaves, or null when nothing moved. Files are
/// matched by key through the dataset, never interpolated into a selector,
/// since paths may hold any character.
function restorePlace(sections: HTMLElement | null, place: Place): number | null {
    const port = scrollPortOf(sections)
    const section = sectionOf(sections, place.file)
    if (!port || !section || section.hidden) { return null }
    const line = place.key
        ? section.querySelector(`[data-${place.key.side}-line="${place.key.line}"]`)
        : null
    // A line whose hunk folded meanwhile gives its place to the hunk's
    // heading, as a folded heading that was topmost keeps its own.
    const heading =
        line === null && place.hunk !== null ? headingOf(section, place.hunk) : null
    const target = line ?? heading ?? section
    const offset = line || heading || (!place.key && place.hunk === null) ? place.offset : 0
    port.scrollTop += target.getBoundingClientRect().top - port.getBoundingClientRect().top - offset
    return port.scrollTop
}

/// The section of the file `key`, matched through the dataset, never
/// interpolated into a selector, since paths may hold any character.
function sectionOf(sections: HTMLElement | null, key: string): HTMLElement | null {
    return (
        Array.from(sections?.children ?? []).find(
            (element): element is HTMLElement =>
                element instanceof HTMLElement && element.dataset.fileKey === key,
        ) ?? null
    )
}

/// Hunk `hunk`'s heading row in `section`, folded or not.
function headingOf(section: HTMLElement, hunk: number): HTMLElement | null {
    return section.querySelector<HTMLElement>(`[data-hunk-heading="${hunk}"]`)
}

// -------------------------------------------------------------------------
// Keeping the reader's place across a fold, a show or a collapse
// -------------------------------------------------------------------------

/// The row a fold change keeps where it was (`diff-view`: *Folded Hunks*),
/// with how far below the port's top it sat: a hunk's heading row, for a
/// control in it; the first row after a hunk, for its end row; a file's
/// header, for a control in it or a collapse the host asked for; else the
/// reader's place.
type Anchor =
    | { kind: "heading"; file: string; hunk: number; offset: number }
    | { kind: "after"; file: string; hunk: number; offset: number }
    | { kind: "header"; file: string; offset: number }
    | { kind: "place"; place: Place }

/// The anchor for a reader acting on `target`, measured now; null outside
/// those rows.
function anchorAt(target: Element): Anchor | null {
    const section = target.closest<HTMLElement>(".diff-file")
    const port = scrollPortOf(section)
    if (!section || section.hidden || !port) { return null }
    const file = section.dataset.fileKey ?? ""
    const below = (element: Element) =>
        element.getBoundingClientRect().top - port.getBoundingClientRect().top
    const heading = target.closest<HTMLElement>("[data-hunk-heading]")
    if (heading) {
        const hunk = Number(heading.dataset.hunkHeading)
        return { kind: "heading", file, hunk, offset: below(heading) }
    }
    const end = target.closest<HTMLElement>("[data-hunk-end]")
    if (end) {
        const hunk = Number(end.dataset.hunkEnd)
        const after = afterHunk(section, hunk)
        return after && { kind: "after", file, hunk, offset: below(after) }
    }
    const header = target.closest<HTMLElement>(".diff-file-header")
    if (header) { return { kind: "header", file, offset: below(header) } }
    return null
}

/// What an automatic read of a file fetches: its withheld diff, else its
/// image when it is one, else nothing.
function automaticReadKind(withheld: boolean, image: boolean | undefined): "diff" | "image" | null {
    if (withheld) { return "diff" }
    if (image) { return "image" }
    return null
}

/// The reader's place, as an anchor; null where there is none to keep.
function placeAnchor(place: Place | null): Anchor | null {
    return place && { kind: "place", place }
}

/// The first row after hunk `hunk` of `section`: the next hunk's heading
/// row, or after its last hunk, the next file's section.
function afterHunk(section: HTMLElement, hunk: number): HTMLElement | null {
    let next = section.nextElementSibling
    while (next instanceof HTMLElement && next.hidden) { next = next.nextElementSibling }
    return headingOf(section, hunk + 1) ?? (next instanceof HTMLElement ? next : null)
}

/// Scroll the row `anchor` names back to where it sat, and return the scroll
/// position that leaves, or null when nothing moved.
function restoreAnchor(sections: HTMLElement | null, anchor: Anchor): number | null {
    if (anchor.kind === "place") { return restorePlace(sections, anchor.place) }
    const port = scrollPortOf(sections)
    const section = sectionOf(sections, anchor.file)
    if (!port || !section || section.hidden) { return null }
    let target: Element | null
    if (anchor.kind === "heading") {
        target = headingOf(section, anchor.hunk)
    } else if (anchor.kind === "after") {
        target = afterHunk(section, anchor.hunk)
    } else {
        target = section.querySelector(".diff-file-header")
    }
    if (!target) { return null }
    port.scrollTop +=
        target.getBoundingClientRect().top - port.getBoundingClientRect().top - anchor.offset
    return port.scrollTop
}

// -------------------------------------------------------------------------
// Copying
// -------------------------------------------------------------------------

/// What the copy handler reads of the view as it stands.
interface ViewSnapshot {
    files: readonly DiffFile[]
    inEffect: DiffLayout
    hunksOf: (key: string) => readonly Hunk[] | undefined
    /// Whether a hunk is folded now, its lines not shown.
    folded: (key: string, hunk: number) => boolean
}

/// The clipboard text for a selection that reaches into the view: built from
/// the model when both ends lie in code cells of one file and unified is in
/// effect or a side is named (`modelCopyText`), and otherwise in document
/// order.
function clipboardText(
    range: Range,
    root: HTMLElement,
    view: ViewSnapshot,
    namedSide: Side | null,
): string {
    const start = codePositionAt(range.startContainer, range.startOffset, root, view)
    const end = codePositionAt(range.endContainer, range.endOffset, root, view)
    return (
        modelCopyText({
            start,
            end,
            inEffect: view.inEffect,
            namedSide,
            hunksOf: view.hunksOf,
            folded: view.folded,
        }) ??
        documentOrderText(range, namedSide)
    )
}

/// One end of a selection mapped back to the model, or null when it is not in
/// one of the view's code cells. The cell names its hunk and line; the offset
/// is the count of characters drawn before the point, mapped through the
/// line's escape segments, so a point inside an escape's label lands before
/// or after its real character.
function codePositionAt(
    node: Node,
    offset: number,
    root: HTMLElement,
    view: ViewSnapshot,
): CodePosition | null {
    const element = node instanceof Element ? node : node.parentElement
    const cell = element?.closest<HTMLElement>(".diff-code")
    const section = cell?.closest<HTMLElement>(".diff-file")
    if (!cell || !section || !root.contains(cell)) { return null }
    const file = view.files[Number(section.dataset.fileIndex)]
    const hunk = Number(cell.dataset.hunkIndex)
    const index = Number(cell.dataset.lineIndex)
    const line = file ? view.hunksOf(fileKey(file))?.[hunk]?.lines[index] : undefined
    if (!file || !line) { return null }
    return {
        file: fileKey(file),
        hunk,
        line: index,
        offset: sourceOffsetIn(escapeLine(line).segments, drawnOffset(cell, node, offset)),
    }
}

/// How many characters a code cell draws before a point: none for a point
/// before its text, such as in the marker, and all of them for one after it,
/// such as in the badge.
function drawnOffset(cell: HTMLElement, node: Node, offset: number): number {
    const text = cell.querySelector(".diff-text")
    if (!text) { return 0 }
    const range = document.createRange()
    range.selectNodeContents(text)
    const where = range.comparePoint(node, offset)
    if (where < 0) { return 0 }
    if (where === 0) { range.setEnd(node, offset) }
    return range.toString().length
}

/// The column a named side leaves out; null while no side is named.
function otherSideOf(namedSide: Side | null): Side | null {
    if (namedSide === null) { return null }
    return namedSide === "old" ? "new" : "old"
}

/// A selection's text in document order, as the page shows it: a line for
/// every rendered line (an element marked `data-copy-line`) and, elsewhere,
/// for every run of text in a block of its own. It leaves out every element
/// marked `data-copy="skip"` (line numbers, markers, fillers and badges),
/// visually hidden text, and, while a side is named, the other column's cells,
/// which old WebKit copies although `user-select: none` hides them. Every
/// escape becomes the real character it stands for.
///
/// The walk steps from node to node rather than testing each child against
/// the range, which costs a sibling count per test and would go quadratic on
/// a table of thousands of rows.
function documentOrderText(range: Range, namedSide: Side | null): string {
    const root = range.commonAncestorContainer
    const otherSide = otherSideOf(namedSide)
    const styles = new Map<Element, { display: string; whiteSpace: string }>()
    const styleOf = (element: Element) => {
        let style = styles.get(element)
        if (style === undefined) {
            const computed = getComputedStyle(element)
            style = { display: computed.display, whiteSpace: computed.whiteSpace }
            styles.set(element, style)
        }
        return style
    }
    const displayOf = (element: Element) => styleOf(element).display
    const skipped = (element: Element) =>
        element.getAttribute("data-copy") === "skip" ||
        element.classList.contains("sr-only") ||
        (otherSide !== null && element.getAttribute("data-side") === otherSide) ||
        !(element instanceof HTMLElement) ||
        (element.closest("[data-copy-line]") === null && displayOf(element) === "none")
    // The element a run of text belongs to: its line, else its nearest block.
    const unitOf = (node: Node): Element | null => {
        const parent = node instanceof Element ? node : node.parentElement
        const line = parent?.closest("[data-copy-line]")
        if (line) { return line }
        for (let element = parent; element; element = element.parentElement) {
            const display = displayOf(element)
            if (!display.startsWith("inline") && display !== "contents") { return element }
        }
        return null
    }

    // A selection wholly inside something left out copies nothing, and one
    // wholly inside an escape's label its character or nothing.
    const rootElement = root instanceof Element ? root : root.parentElement
    for (let element = rootElement; element; element = element.parentElement) {
        if (element.classList.contains("diff-escape")) {
            return escapeSelected(range, element) ? escapedCharacter(element) : ""
        }
        if (skipped(element)) { return "" }
    }

    // The text so far, a line at a time; `text` is null until a line begins.
    // A code cell's line is the file's text and is kept exactly, an empty
    // one included. Any other line is the page's text: its whitespace is
    // collapsed where the page collapses it, and it is trimmed, and dropped
    // when nothing is left.
    const out = {
        lines: [] as { text: string; exact: boolean }[],
        text: null as string | null,
        unit: null as Element | null,
    }
    const begin = (unit: Element | null) => {
        if (out.text !== null) {
            const exact = out.unit?.classList.contains("diff-code") ?? false
            const text = exact ? out.text : out.text.trim()
            if (exact || text !== "") { out.lines.push({ text, exact }) }
        }
        out.text = ""
        out.unit = unit
    }
    const write = (node: Node, piece: string) => {
        const unit = unitOf(node)
        if (out.text === null || unit !== out.unit) { begin(unit) }
        const parent = node instanceof Element ? node : node.parentElement
        const collapses =
            !unit?.classList.contains("diff-code") &&
            parent !== null &&
            !styleOf(parent).whiteSpace.startsWith("pre") &&
            !styleOf(parent).whiteSpace.startsWith("break-spaces")
        const text = out.text ?? ""
        if (!collapses) {
            out.text = text + piece
            return
        }
        // Collapsed across neighbouring text, as the page collapses it.
        const collapsed = piece.replace(/[\t\n\f\r ]+/g, " ")
        out.text =
            text + (collapsed.startsWith(" ") && (text === "" || text.endsWith(" "))
                ? collapsed.slice(1)
                : collapsed)
    }
    const finish = () => {
        begin(null)
        return out.lines.map((line) => line.text).join("\n")
    }

    let node = firstNodeOf(range)
    const stop = nodeAfter(range)
    // A start inside a line begins that line, so a selected empty line still
    // counts. A start inside something left out begins after it, and one
    // inside an escape's label after its character, taken or not.
    const startElement = node instanceof Element ? node : (node?.parentElement ?? null)
    const startLine = startElement?.closest("[data-copy-line]")
    if (startLine) { begin(startLine) }
    for (let element = startElement; element && element !== root; element = element.parentElement) {
        const escape = element.classList.contains("diff-escape")
        if (!escape && !skipped(element)) { continue }
        if (escape && escapeSelected(range, element)) { write(element, escapedCharacter(element)) }
        if (stop !== null && element.contains(stop)) { return finish() }
        node = following(element, root, false)
    }

    while (node && node !== stop) {
        let descend = true
        if (node instanceof Text) {
            const from = node === range.startContainer ? range.startOffset : 0
            const to = node === range.endContainer ? range.endOffset : node.data.length
            if (to > from) { write(node, node.data.slice(from, to)) }
        } else if (node instanceof Element) {
            const escape = node.classList.contains("diff-escape")
            if (escape || skipped(node)) {
                descend = false
                if (escape && escapeSelected(range, node)) { write(node, escapedCharacter(node)) }
                if (stop !== null && node.contains(stop)) { break }
            } else if (node.hasAttribute("data-copy-line")) {
                begin(node)
            }
        }
        node = following(node, root, descend)
    }
    return finish()
}

/// The real character an escape stands for, from the code point it carries.
function escapedCharacter(escape: Element): string {
    const codePoint = Number.parseInt(escape.getAttribute("data-code-point") ?? "", 16)
    return Number.isFinite(codePoint) ? String.fromCodePoint(codePoint) : ""
}

/// The first node a range covers, in document order.
function firstNodeOf(range: Range): Node | null {
    const { startContainer, startOffset } = range
    if (startContainer instanceof CharacterData) { return startContainer }
    return (
        startContainer.childNodes[startOffset] ??
        following(startContainer, range.commonAncestorContainer, false)
    )
}

/// The first node past a range's end, in document order, or null when the
/// range runs to the end of its common ancestor.
function nodeAfter(range: Range): Node | null {
    const { endContainer, endOffset, commonAncestorContainer } = range
    if (endContainer instanceof CharacterData) {
        return following(endContainer, commonAncestorContainer, false)
    }
    return (
        endContainer.childNodes[endOffset] ??
        following(endContainer, commonAncestorContainer, false)
    )
}

/// The node after `node` in document order within `root`: its first child
/// when `descend`, else the next node past its subtree.
function following(node: Node, root: Node, descend: boolean): Node | null {
    if (descend && node.firstChild) { return node.firstChild }
    for (let current: Node | null = node; current && current !== root; ) {
        if (current.nextSibling) { return current.nextSibling }
        current = current.parentNode
    }
    return null
}

/// Whether a selection takes an escape's real character, by the rule
/// `sourceOffset` gives a point inside its label: a start at the label's
/// start takes it, a start further in does not, and an end takes it from one
/// character into the label on.
function escapeSelected(range: Range, escape: Element): boolean {
    const label = escape.firstChild
    if (!label) { return false }
    return (
        range.comparePoint(label, 0) === 0 &&
        !(range.endContainer === label && range.endOffset === 0)
    )
}

// -------------------------------------------------------------------------
// The navigator
// -------------------------------------------------------------------------

interface NavigatorProps {
    visible: boolean
    navigation?: DiffNavigation
    selection?: DiffFileSelection
    files: readonly DiffFile[]
    sectionsRef: RefObject<HTMLDivElement | null>
    /// The scroll position a switch's place-keeping last set, until the
    /// navigator has seen it: a scroll to it is the view's own, not the
    /// reader's, so it keeps an activated file's mark.
    restoredTopRef: RefObject<number | null>
    /// What moves the sections: the mark is decided again whenever the
    /// layout, a collapse, a loaded file or a fold changes them.
    layout: DiffLayout | null
    collapsed: ReadonlySet<string>
    loads: ReadonlyMap<string, FileLoad>
    folds: string
}

/// Whether the primary pointer is coarse: a touch device, where the reader
/// cannot widen the view by dragging, so the layout control hides while side
/// by side cannot apply. Read with each measure; false without a window.
function coarsePointer(): boolean {
    return typeof window !== "undefined" && window.matchMedia?.("(pointer: coarse)").matches === true
}

/// The changed files as a tree by directory (`diff-view`: *File Navigator*):
/// one Tab stop with a roving current row, as the workspace tree keeps one.
/// Activating a file scrolls its section into view and marks it, and
/// scrolling moves the mark to the section being read. It holds the mark and
/// its scroll listener itself, so scrolling renders the navigator alone and
/// never the sections.
/// The handle between the navigator and the sections, where they sit side by
/// side: a drag, the arrow keys, Home and End resize the navigator, and a
/// double click returns it to its initial width. A separator with a value,
/// so it is a tab stop that says what it controls.
function NavigatorResizer({ width, onResize }: { width: number; onResize: (width: number, keep: boolean) => void }) {
    const drag = useRef<{ x: number; width: number } | null>(null)
    return (
        <div
            className="diff-navigator-resizer"
            role="separator"
            aria-orientation="vertical"
            aria-label="Resize the file list"
            aria-valuemin={NAVIGATOR_WIDTH.min}
            aria-valuemax={NAVIGATOR_WIDTH.max}
            aria-valuenow={width}
            tabIndex={0}
            data-copy="skip"
            title="Drag to resize the file list"
            onPointerDown={(event) => {
                if (event.button !== 0) { return }
                event.preventDefault()
                event.currentTarget.setPointerCapture?.(event.pointerId)
                drag.current = { x: event.clientX, width }
            }}
            onPointerMove={(event) => {
                if (drag.current) { onResize(drag.current.width + event.clientX - drag.current.x, false) }
            }}
            onPointerUp={(event) => {
                if (!drag.current) { return }
                onResize(drag.current.width + event.clientX - drag.current.x, true)
                drag.current = null
            }}
            onPointerCancel={() => { drag.current = null }}
            onDoubleClick={() => onResize(NAVIGATOR_WIDTH.initial, true)}
            onKeyDown={(event) => {
                if (event.altKey || event.ctrlKey || event.metaKey) { return }
                const next = navigatorWidthForKey(event.key, width)
                if (next === null) { return }
                event.preventDefault()
                onResize(next, true)
            }}
        />
    )
}

const Navigator = memo(function Navigator({
    visible,
    navigation,
    selection,
    files,
    sectionsRef,
    restoredTopRef,
    layout,
    collapsed,
    loads,
    folds,
}: NavigatorProps) {
    const fullTree = useMemo(() => navigatorTree(files), [files])
    const [closed, setClosed] = useState<ReadonlySet<string>>(NO_KEYS)
    const [scrolledMark, setMarked] = useState<string | null>(null)
    const marked = selection?.path ?? scrolledMark
    const selectFile = selection?.onSelect
    const tree = useMemo(() => {
        if (!navigation) { return fullTree }
        const prune = (nodes: readonly NavigatorNode[]): NavigatorNode[] => nodes.flatMap<NavigatorNode>((node) => {
            if (node.kind === "directory") {
                const children = prune(node.children)
                return children.length ? [{ ...node, children }] : []
            }
            // Matches only: a current file the filter leaves out is named
            // by the controls' note, never listed as though it matched.
            return navigation.candidates.has(node.path) ? [node] : []
        })
        return prune(fullTree)
    }, [fullTree, navigation])
    const badges = navigation?.badges
    const groupNames = navigation?.groups
    const sectionOf = useCallback((path: string): string | null => {
        const badge = badges?.get(path)
        if (badge?.reviewState === "skipped") { return SKIPPED_SECTION }
        return badge?.group ? `g:${badge.group}` : null
    }, [badges])
    const sections = useMemo(() => groupNames
        ? groupNavigatorTree(tree, (file) => sectionOf(file.path),
            [...groupNames.map((name) => `g:${name}`), SKIPPED_SECTION])
        : { rest: tree, groups: [] }, [tree, groupNames, sectionOf])
    // A section opens and closes by the reader's hand. Until they choose, a
    // group is open, and the skipped files are closed except around the
    // file being read: a current file is not hidden behind a closed row
    // unasked. A group's choice is kept for this surface, by its name; the
    // skipped section's lasts as long as the view.
    const [sectionChoices, setSectionChoices] = useState<ReadonlyMap<string, boolean>>(
        () => new Map(readClosedFileGroups().map((name) => [`g:${name}`, false])))
    const markedSection = marked === null ? null : sectionOf(marked)
    const sectionOpen = (key: string) =>
        sectionChoices.get(key) ?? (key !== SKIPPED_SECTION || markedSection === SKIPPED_SECTION)
    const toggleSection = (key: string) => {
        const next = new Map(sectionChoices).set(key, !sectionOpen(key))
        setSectionChoices(next)
        storeClosedFileGroups([...next].flatMap(([section, open]) =>
            !open && section.startsWith("g:") ? [section.slice(2)] : []))
    }
    const treeRef = useRef<HTMLDivElement>(null)
    const currentRef = useRef<string | null>(null)
    // Set by an activation: the mark stays on the activated file until the
    // port scrolls away from where the activation left it, even where the
    // file is too near the end for its section to reach the port's top.
    const lockRef = useRef<{ top: number } | null>(null)

    const recompute = useCallback(() => {
        if (!visible || selectFile) { return }
        const sections = sectionsRef.current
        const port = scrollPortOf(sections)
        if (!sections || !port) { return }
        // Whichever comes first after a switch, its scroll event or the
        // effect below, sees the place-keeping's position once.
        const restored = restoredTopRef.current
        restoredTopRef.current = null
        if (lockRef.current !== null) {
            if (restored !== null && Math.abs(port.scrollTop - restored) < 1) {
                lockRef.current = { top: port.scrollTop }
                return
            }
            if (Math.abs(port.scrollTop - lockRef.current.top) < 1) { return }
            lockRef.current = null
        }
        const list = sections.children
        const index = sectionBeingRead(
            list.length,
            (i) => list[i].getBoundingClientRect().top,
            port.getBoundingClientRect().top + 1 +
                (parseFloat(getComputedStyle(sections).getPropertyValue("--diff-sticky-top")) || 0),
        )
        const section = list[index]
        setMarked(section instanceof HTMLElement ? (section.dataset.fileKey ?? null) : null)
    }, [sectionsRef, restoredTopRef, visible, selectFile])

    useEffect(() => {
        const port = scrollPortOf(sectionsRef.current)
        if (!port) { return }
        port.addEventListener("scroll", recompute, { passive: true })
        return () => port.removeEventListener("scroll", recompute)
    }, [recompute, sectionsRef])

    useEffect(() => {
        recompute()
    }, [recompute, files, layout, collapsed, loads, folds])

    const activate = useCallback(
        (_index: number, key: string) => {
            // A different selection scrolls after its section becomes visible.
            // The current file is already visible and must scroll even though
            // its host-controlled selection will not change.
            if (selectFile && key !== marked) {
                selectFile(key)
                return
            }
            // By key: under selection only the files shown so far have a
            // section, so a section's place among its siblings is no index.
            const section = Array.from(sectionsRef.current?.children ?? []).find(
                (element) => element instanceof HTMLElement && element.dataset.fileKey === key)
            const port = scrollPortOf(sectionsRef.current)
            if (!section || !port) { return }
            port.scrollTop += section.getBoundingClientRect().top - port.getBoundingClientRect().top -
                (parseFloat(getComputedStyle(section).getPropertyValue("--diff-sticky-top")) || 0)
            lockRef.current = { top: port.scrollTop }
            setMarked(key)
        },
        [sectionsRef, selectFile, marked],
    )

    const toggleDirectory = useCallback((path: string) => {
        setClosed((previous) => {
            const next = new Set(previous)
            if (!next.delete(path)) { next.add(path) }
            return next
        })
    }, [])

    const matchLabel = `${navigation?.candidates.size ?? 0} matching ${navigation?.candidates.size === 1 ? "file" : "files"}`

    const handleFocus = (e: FocusEvent<HTMLDivElement>) => {
        const row = (e.target as HTMLElement).closest<HTMLElement>('[role="treeitem"]')
        if (!row) { return }
        currentRef.current = row.dataset.navId ?? null
        rovingStop(treeRef.current, row)
        const port = treeRef.current
        const name = row.querySelector<HTMLElement>(".diff-nav-name")
        if (navigation && port && name) {
            // Scroll only this viewport, not every ancestor as scrollIntoView
            // would. A wide directory label needs a readable prefix, not its
            // entire flexible box; keep its leading chevron/status visible too.
            const view = port.getBoundingClientRect()
            const scale = view.width / port.offsetWidth || 1
            const box = row.getBoundingClientRect()
            if (box.top < view.top) { port.scrollTop += (box.top - view.top) / scale }
            else if (box.bottom > view.top + port.clientHeight * scale) {
                port.scrollTop += (box.bottom - view.top) / scale - port.clientHeight
            }
            const label = name.getBoundingClientRect()
            const leading = row.querySelector<HTMLElement>(".chevron, .diff-nav-status")?.getBoundingClientRect()
            const left = leading?.left ?? label.left
            const right = label.left + Math.min(label.width, port.clientWidth * scale / 2)
            if (left < view.left) { port.scrollLeft += (left - view.left) / scale }
            else if (right > view.left + port.clientWidth * scale) {
                port.scrollLeft += (right - view.left) / scale - port.clientWidth
            }
        }
    }

    const handleKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
        if (e.altKey || e.ctrlKey || e.metaKey) { return }
        const tree = treeRef.current
        const row = (e.target as HTMLElement).closest<HTMLElement>('[role="treeitem"]')
        if (!tree || !row) { return }
        const rows = Array.from(tree.querySelectorAll<HTMLElement>('[role="treeitem"]'))
        const action = navigatorKeyAction(
            e.key,
            rows.map((r) => ({
                level: Number(r.getAttribute("aria-level")),
                expanded: r.hasAttribute("aria-expanded")
                    ? r.getAttribute("aria-expanded") === "true"
                    : null,
            })),
            rows.indexOf(row),
        )
        if (action === null) { return }
        e.preventDefault()
        if (action.kind === "focus") {
            const target = rows[action.index]
            target.focus({ preventScroll: navigation !== undefined })
            if (!navigation) { target.scrollIntoView({ block: "nearest" }) }
        } else if (action.kind !== "none") {
            // Toggling a directory and activating a file are both its
            // click, so the keyboard shares the pointer's contract.
            row.click()
        }
    }

    // Exactly one row is the Tab stop after every render: the current row,
    // or the first once the current one has gone with a closed directory.
    useEffect(() => {
        const tree = treeRef.current
        if (!tree) { return }
        const rows = Array.from(tree.querySelectorAll<HTMLElement>('[role="treeitem"]'))
        rovingStop(tree, rows.find((r) => r.dataset.navId === currentRef.current) ?? rows[0])
    })

    const rows = (nodes: readonly NavigatorNode[], level: number) => <NavigatorRows
        nodes={nodes}
        level={level}
        closed={closed}
        marked={marked}
        onToggle={toggleDirectory}
        onActivate={activate}
        badges={badges}
        onMark={navigation?.onMark}
    />
    const entries = <>
        {rows(sections.rest, 1)}
        {sections.groups.map((section) => {
            const skipped = section.key === SKIPPED_SECTION
            const name = skipped ? "Skipped" : section.key.slice(2)
            const open = sectionOpen(section.key)
            return <div className="diff-nav-group" key={section.key} data-skipped={skipped ? "" : undefined}>
                <div
                    className="diff-nav-row diff-nav-row--directory diff-nav-row--group"
                    role="treeitem"
                    tabIndex={-1}
                    aria-level={1}
                    aria-expanded={open}
                    aria-label={escapedLabel(`${name}, ${section.count} ${section.count === 1 ? "file" : "files"}`)}
                    title={skipped ? "Files your skip patterns match, left out of the review" : undefined}
                    data-nav-id={`s:${section.key}`}
                    style={{ paddingLeft: 4 }}
                    onClick={() => toggleSection(section.key)}
                >
                    <span className="chevron" aria-hidden="true">
                        {open ? <ChevronDown /> : <ChevronRight />}
                    </span>
                    <span className="diff-nav-name"><EscapedText text={name} /></span>
                    <span className="diff-nav-group-count" aria-hidden="true">{section.count}</span>
                </div>
                {open && <div role="group">{rows(section.nodes, 2)}</div>}
            </div>
        })}
    </>

    return (
        // Chrome, like the workspace tree: its rows select no text, and a copy
        // in document order leaves it out.
        <div className="diff-navigator" data-copy="skip">
            {navigation && <div className="pr-file-controls">
                {navigation.controls.search}
                <div className="pr-file-toolbar">
                    {navigation.controls.filter}
                    <span className="pr-file-matches" title={matchLabel}>
                        <span aria-hidden="true">{navigation.candidates.size}</span>
                        <span className="sr-only">{matchLabel}</span>
                    </span>
                </div>
                {navigation.controls.clear}
                {!navigation.progressKnown && <p className="pull-request-view-note">Review progress unavailable.</p>}
                {navigation.candidates.size === 0 && <p role="status">No matching files.</p>}
                {marked && !navigation.candidates.has(marked) && <p className="pull-request-view-note">
                    Current file is outside this filter: <EscapedText text={marked} />
                </p>}
            </div>}
            <div
                role="tree"
                aria-label="Changed files"
                className={navigation ? "pr-file-tree" : undefined}
                ref={treeRef}
                onKeyDown={handleKeyDown}
                onFocus={handleFocus}
            >
                {navigation ? <div className="pr-file-tree-content">{entries}</div> : entries}
            </div>
            {navigation && <ReviewLegend />}
        </div>
    )
})

/// Make `row` the tree's one Tab stop.
function rovingStop(tree: HTMLElement | null, row: HTMLElement | undefined) {
    if (!tree || !row) { return }
    for (const other of tree.querySelectorAll<HTMLElement>('[role="treeitem"][tabindex="0"]')) {
        if (other !== row) { other.tabIndex = -1 }
    }
    row.tabIndex = 0
}

interface NavigatorRowsProps {
    badges?: ReadonlyMap<string, NavigatorReviewBadge>
    nodes: readonly NavigatorNode[]
    level: number
    closed: ReadonlySet<string>
    marked: string | null
    onToggle: (path: string) => void
    onActivate: (index: number, key: string) => void
    onMark?: (path: string, viewed: boolean) => void
}

/// The key of the navigator section holding the files a skip pattern
/// matches; a review file group's is `g:` and its name.
const SKIPPED_SECTION = "skipped"

/// `text` with the characters that render as nothing named, for an
/// attribute, as `EscapedText` shows them.
function escapedLabel(text: string): string {
    return escapeText(text).segments
        .map((segment) => (segment.kind === "text" ? segment.text : segment.label)).join("")
}

const REVIEW_STATE_ICONS: Record<NonNullable<NavigatorReviewBadge["reviewState"]>, typeof Check> = {
    unviewed: Circle,
    viewed: Check,
    partlyViewed: PartialCircle,
    changedSinceViewed: RotateCcw,
    skipped: Minus,
}

/// What the rows' marks mean, in words, behind a disclosure at the foot of
/// the review navigator: the marks tell states apart by shape, and a shape
/// with no key is a guess.
function ReviewLegend() {
    return (
        <details className="pr-file-legend">
            <summary>Icon key</summary>
            <ul>
                {(Object.keys(REVIEW_STATE_ICONS) as (keyof typeof REVIEW_STATE_ICONS)[]).map((state) => {
                    const Icon = REVIEW_STATE_ICONS[state]
                    return <li key={state}>
                        <span className="pr-file-legend-mark" aria-hidden="true" data-review-state={state}><Icon /></span>
                        {REVIEW_LABELS[state]}
                    </li>
                })}
                <li>
                    <span className="pr-file-legend-mark" aria-hidden="true" data-review-state="unknown"><HelpCircle /></span>
                    Review progress unknown
                </li>
                <li>
                    <span className="pr-file-legend-mark" aria-hidden="true"><CommentIcon /></span>
                    Has discussion
                </li>
            </ul>
        </details>
    )
}

function NavigatorRows({ nodes, level, closed, marked, onToggle, onActivate, badges, onMark }: NavigatorRowsProps) {
    // Visible indentation must agree with aria-level at every depth.
    const indent = { paddingLeft: (level - 1) * 12 + 4 }
    return nodes.map((node) => {
        if (node.kind === "directory") {
            const open = !closed.has(node.path)
            return (
                <div key={`d:${node.path}`}>
                    <div
                        className="diff-nav-row diff-nav-row--directory"
                        role="treeitem"
                        tabIndex={-1}
                        aria-level={level}
                        aria-expanded={open}
                        data-nav-id={`d:${node.path}`}
                        style={indent}
                        onClick={() => onToggle(node.path)}
                    >
                        <span className="chevron" aria-hidden="true">
                            {open ? <ChevronDown /> : <ChevronRight />}
                        </span>
                        <span className="diff-nav-name">
                            <EscapedText text={node.name} />
                        </span>
                    </div>
                    {open && (
                        <div role="group">
                            <NavigatorRows
                                nodes={node.children}
                                level={level + 1}
                                closed={closed}
                                marked={marked}
                                onToggle={onToggle}
                                onActivate={onActivate}
                                badges={badges}
                                onMark={onMark}
                            />
                        </div>
                    )}
                </div>
            )
        }
        const badge = badges?.get(node.path)
        const label = badge ? navigatorFileLabel(node.file, badge) : undefined
        const ReviewIcon = badge?.reviewState ? REVIEW_STATE_ICONS[badge.reviewState] : HelpCircle
        // A review row names itself through `aria-label`, so its visible name
        // may be cut in two and truncate in the middle.
        const parts = badge ? nameTruncationParts(node.name) : null
        // The mark is a control where the host takes marks and the file has
        // a state a mark changes: a pointer's shortcut, so it is no Tab stop
        // and the row's own activation still only selects.
        const state = badge?.reviewState ?? null
        const markable = onMark !== undefined && state !== null && state !== "skipped"
        const markLabel = `${state === "viewed" ? "Unmark viewed" : "Mark viewed"}: ${escapedLabel(node.path)}`
        return (
            <div
                key={`f:${node.index}`}
                className="diff-nav-row diff-nav-row--file"
                role="treeitem"
                tabIndex={-1}
                aria-level={level}
                aria-current={marked === node.path ? "true" : undefined}
                aria-label={label}
                title={label}
                data-nav-id={`f:${node.index}`}
                style={indent}
                onClick={() => onActivate(node.index, node.path)}
            >
                <span
                    className={`diff-nav-status diff-status--${node.file.status.kind}`}
                    aria-hidden="true"
                >
                    {statusLetter(node.file.status)}
                </span>
                {/* The spaces between the row's flex items draw nothing, and
                    keep its parts apart in its accessible name. */}
                <span className="sr-only">{statusLabel(node.file.status)}</span>{" "}
                {parts && parts.tail !== "" ? (
                    <span className="diff-nav-name diff-nav-name--split">
                        <span className="diff-nav-name-head"><EscapedText text={parts.head} /></span>
                        <span className="diff-nav-name-tail"><EscapedText text={parts.tail} /></span>
                    </span>
                ) : (
                    <span className="diff-nav-name">
                        <EscapedText text={node.name} />
                    </span>
                )}{" "}
                <Counts file={node.file} />
                {badge && <>
                    {badge.discussionCount > 0 && <span className="pr-file-discussion" aria-hidden="true">
                        <CommentIcon />
                    </span>}
                    {markable ? (
                        <button
                            type="button"
                            className="pr-file-review pr-file-review--action"
                            tabIndex={-1}
                            data-review-state={state}
                            aria-label={markLabel}
                            title={markLabel}
                            onClick={(event) => {
                                event.stopPropagation()
                                onMark(node.path, state !== "viewed")
                            }}
                        >
                            <ReviewIcon />
                        </button>
                    ) : (
                        <span className="pr-file-review" aria-hidden="true" data-review-state={state ?? "unknown"}>
                            <ReviewIcon />
                        </span>
                    )}
                </>}
            </div>
        )
    })
}

// -------------------------------------------------------------------------
// File sections
// -------------------------------------------------------------------------

interface FileSectionProps {
    file: DiffFile
    index: number
    hidden: boolean
    /// Whether the heading takes focus (`tabIndex` -1): while the host
    /// selects files, focus that would be lost with a hidden section moves
    /// to the newly selected file's heading.
    headingFocusable: boolean
    /// What the file shows now: its loaded content in place of a withheld one.
    content: DiffContent
    load: FileLoad | undefined
    collapsed: boolean
    layout: DiffLayout
    /// Whether lines wrap, which changes how far the code scrolls sideways.
    wrap: boolean
    onToggle: (key: string) => void
    onLoad: (file: DiffFile) => void
    /// The host's header extra and preamble for this file, if any: values,
    /// not render functions, so a host that keeps them lets this section skip
    /// its render. A slot that renders nothing leaves no box behind.
    headerExtra: ReactNode
    preamble: ReactNode
    /// The host's hunk slots and folds for this file, if any.
    slots: HunkSlots | undefined
    /// The host's content for one rendered line of this file, if any.
    lineSlot: LineSlot | undefined
    /// The host's gutter action for one rendered line of this file, if any.
    lineAction: LineAction | undefined
    /// The host's highlighted range of this file's lines, if any.
    range: LineRangeHighlight | undefined
    /// The folded hunks of this file the reader showed.
    shown: ReadonlySet<number> | undefined
    onShow: (key: string, index: number, shown: boolean) => void
    /// This file's expanded context; undefined when the host reads no text.
    expansion: FileExpansion | undefined
    onExpand: (file: DiffFile, hunks: readonly Hunk[], gap: number, edge: ExpandEdge) => void
    /// When the host reads image files; undefined when it reads none.
    imageReads: ImageReads | undefined
    /// A PR keeps immediate access even while automatic work is waiting.
    manualImageRequest: boolean
    /// This file's read of its versions, if any.
    imageRead: ImageRead | undefined
    imageMode: ImageMode
    sideNames: { old: string; new: string }
    onImageRequest: (file: DiffFile) => void
    onImageMode: (key: string, mode: ImageMode) => void
    /// Watches a placeholder for nearing the view; returns its unwatching.
    observeImage: (element: HTMLElement) => () => void
    onImageUndrawable: (file: DiffFile) => void
    onImageZoom: ((file: DiffFile) => void) | undefined
}

/// What both layouts draw around a file's hunks: the host's slots, and which
/// hunks are folded now.
interface HunkFolds {
    slots: HunkSlots | undefined
    /// The host's content for one rendered line, if any.
    line: LineSlot | undefined
    /// The host's gutter action for one rendered line, if any.
    action: LineAction | undefined
    /// The host's highlighted range, if any.
    range: LineRangeHighlight | undefined
    /// Whether the host folds hunk `index`, shown or not.
    hostFolds: (index: number) => boolean
    /// Whether hunk `index` is folded now.
    folded: (index: number) => boolean
    /// Shows hunk `index`, or hides it again.
    onShow: (index: number, shown: boolean) => void
    /// The file's context expansion, when its host reads text.
    expand: HunkExpansion | undefined
}

/// What both layouts draw for a file's expanded context (`diff-view`:
/// *Hidden Context Can Be Expanded*): every hunk as shown, and each gap's
/// controls, gap `k` above hunk `k` and gap `hunks.length` below the last.
interface HunkExpansion {
    /// Every hunk as shown; null while nothing is revealed.
    shown: readonly ShownHunk[] | null
    controls: (gap: number) => readonly ExpandEdge[]
    hidden: (gap: number) => number | null
    /// The gap whose read is running. While one runs, every control of the
    /// file is disabled.
    reading: number | null
    failure: { gap: number; message: string } | null
    onExpand: (gap: number, edge: ExpandEdge) => void
    hunkCount: number
    /// The file's path, plain, for the controls' names.
    path: string
}

/// One file (`diff-view`: *File Sections*): a sticky header that is the
/// section's own child, never a cell of a grid and outside unified's
/// sideways scroller; then the preamble slot; then the content in the layout
/// in effect, or one full-width state row. Every file keeps its section,
/// whatever its state. Memoised, so collapsing or loading one file renders
/// that file alone.
const FileSection = memo(function FileSection({
    file,
    index,
    hidden,
    headingFocusable,
    content,
    load,
    collapsed,
    layout,
    wrap,
    onToggle,
    onLoad,
    headerExtra,
    preamble,
    slots,
    lineSlot,
    lineAction,
    range,
    shown,
    onShow,
    expansion,
    onExpand,
    imageReads,
    manualImageRequest,
    imageRead,
    imageMode,
    sideNames,
    onImageRequest,
    onImageMode,
    observeImage,
    onImageUndrawable,
    onImageZoom,
}: FileSectionProps) {
    const key = fileKey(file)
    // The gap one of whose controls held the focus when it was pressed, until
    // its step lands.
    const expandFocusRef = useRef<number | null>(null)
    const hunks = content.kind === "hunks" ? content.hunks : null
    // An image file shows its versions in place of its state row or its
    // pointer's hunks, when its host reads images (*Image Comparison*).
    const imageFile = imageReads !== undefined && isImageFile({ ...file, content })
    const folded = (index: number) => slots?.folded.has(index) === true && shown?.has(index) !== true
    // The hunks as shown once context is revealed; the model's own until then.
    const shownList = hunks !== null && expansion?.text
        ? shownHunks(hunks, expansion.text, expansion.gaps)
        : null
    const total = expansion?.text?.length ?? null
    const gaps = expansion?.gaps ?? NO_EXPANSION
    const folds: HunkFolds = {
        slots,
        line: lineSlot,
        action: lineAction,
        range,
        hostFolds: (index) => slots?.folded.has(index) === true,
        folded,
        onShow: (index, isShown) => onShow(key, index, isShown),
        expand: expansion === undefined || hunks === null || hunks.length === 0 ? undefined : {
            shown: shownList,
            controls: (gap) => expansion.refused ? [] : expandControls(hunks, gap, total, gaps, folded),
            hidden: (gap) => hiddenLines(hunks, gap, total, gaps),
            reading: expansion.reading,
            failure: expansion.failure,
            onExpand: (gap, edge) => {
                // Whether one of this gap's controls held the focus (see
                // `expandFocusRef`).
                expandFocusRef.current =
                    document.activeElement?.getAttribute("data-expand-gap") === String(gap) ? gap : null
                onExpand(file, hunks, gap, edge)
            },
            hunkCount: hunks.length,
            path: plainEscaped(key),
        },
    }
    const modes = shownModes(file)
    const state = contentStateLabel(content)
    const shownModel = useMemo(
        () => shownList === null ? hunks : shownList.map((entry) => entry.hunk),
        [shownList, hunks],
    )
    const style = { "--diff-num-ch": lineNumberDigits(shownModel ?? []) } as CSSProperties
    // The toggle is named by the file's path, so a long commit's toggles are
    // told apart, and its state is `aria-expanded`'s.
    const pathId = useId()
    const toggleRef = useRef<HTMLButtonElement>(null)
    // Whether "Load diff" held the focus when it was pressed: the button
    // leaves with the state row once the file lands, and the focus then moves
    // to this file's toggle rather than falling to the page.
    const refocusRef = useRef(false)
    const loading = load?.status === "loading"
    // Measured again as revealed lines arrive, which can widen the code.
    const measured = useMemo<DiffContent>(
        () => shownList === null ? content : { kind: "hunks", hunks: shownList.map((entry) => entry.hunk) },
        [shownList, content],
    )
    const horizontal = useDiffHorizontalScroll(layout, measured, collapsed, slots, shown, wrap)
    const lineActions = useLineActionStop(horizontal.sectionRef, lineAction !== undefined, layout === "split")
    useLayoutEffect(() => {
        if (load?.status !== "loaded" || !refocusRef.current) { return }
        refocusRef.current = false
        toggleRef.current?.focus()
    }, [load?.status])
    // Once the step lands, the gap's control that was pressed may have gone
    // with the focus it held: a gap down to `EXPAND_STEP` lines offers one
    // control in place of two, and a gap fully shown offers none, its
    // heading row then bare or not drawn. The focus then moves to the gap's
    // remaining control, else to the heading of the hunk the gap touches,
    // else to this file's toggle, rather than falling to the page; focus the
    // reader moved elsewhere meanwhile stays where it is.
    const sectionRef = horizontal.sectionRef
    useLayoutEffect(() => {
        const gap = expandFocusRef.current
        const section = sectionRef.current
        if (gap === null || section === null || (expansion?.reading ?? null) !== null) { return }
        expandFocusRef.current = null
        const active = document.activeElement
        if (active !== null && active !== document.body && active.isConnected) { return }
        const lastHunk = Math.max(0, (hunks?.length ?? 1) - 1)
        const target = section.querySelector<HTMLElement>(`[data-expand-gap="${gap}"]`)
            ?? section.querySelector<HTMLElement>(`[data-hunk-heading="${Math.min(gap, lastHunk)}"]`)
            ?? toggleRef.current
        target?.focus({ preventScroll: true })
    }, [expansion, hunks, sectionRef])
    const renderBody = () => {
        if (imageFile && imageReads !== undefined) {
            return (
                <ImageBody
                    file={file}
                    content={content}
                    reads={imageReads}
                    manualRequest={manualImageRequest}
                    read={imageRead}
                    mode={imageMode}
                    sideNames={sideNames}
                    onRequest={onImageRequest}
                    onMode={onImageMode}
                    observe={observeImage}
                    onUndrawable={onImageUndrawable}
                    onZoom={onImageZoom}
                />
            )
        }
        if (hunks !== null && hunks.length > 0) {
            return layout === "split" ? (
                <SplitHunks hunks={hunks} language={languageFor(key)} folds={folds} />
            ) : (
                <UnifiedHunks hunks={hunks} language={languageFor(key)} folds={folds} />
            )
        }
        return (
            <div
                className="diff-state-row"
                data-copy-line=""
                aria-busy={loading || undefined}
            >
                <span>{state}</span>
                {content.kind === "withheld" && (
                    <>
                        {" "}
                        <Counts file={file} />{" "}
                        {/* `aria-disabled` rather than `disabled`, which
                            would drop a keyboard reader's focus. */}
                        <button
                            type="button"
                            className="diff-load"
                            data-copy="skip"
                            aria-disabled={loading || undefined}
                            onClick={(event) => {
                                if (loading) { return }
                                refocusRef.current =
                                    document.activeElement === event.currentTarget
                                onLoad(file)
                            }}
                        >
                            {loading ? "Loading…" : "Load diff"}
                        </button>
                        {load?.status === "failed" && (
                            <>
                                {" "}
                                <span className="diff-load-error" role="alert">
                                    {load.message}
                                </span>
                            </>
                        )}
                    </>
                )}
            </div>
        )
    }
    return (
        <section className="diff-file" data-file-index={index} data-file-key={key} style={style} hidden={hidden}
            ref={horizontal.sectionRef} onScrollCapture={horizontal.onScrollCapture}
            onFocus={lineActions.onFocus} onKeyDown={lineActions.onKeyDown}>
            <div className="diff-file-header" data-copy-line="">
                <button
                    ref={toggleRef}
                    type="button"
                    className="diff-file-toggle"
                    aria-expanded={!collapsed}
                    aria-labelledby={pathId}
                    data-copy="skip"
                    onClick={() => onToggle(key)}
                >
                    {collapsed ? <ChevronRight /> : <ChevronDown />}
                </button>{" "}
                <h2 className="diff-file-path" id={pathId} tabIndex={headingFocusable ? -1 : undefined}
                    data-file-heading={headingFocusable ? "" : undefined}>
                    <EscapedText text={headerPath(file)} />
                </h2>{" "}
                <span className={`diff-chip diff-status diff-status--${file.status.kind}`}>
                    {statusLabel(file.status)}
                </span>{" "}
                {modes && (
                    <span className="diff-chip diff-file-modes">
                        {modes.old} → {modes.new}
                    </span>
                )}{" "}
                <Counts file={file} />{" "}
                <span className="diff-horizontal-hint" data-copy="skip"
                    title="Scroll either code column horizontally; both sides move together.">↔ Scroll code</span>
                {hunks !== null && hunksWarn(hunks) && (
                    <span className="diff-chip diff-warning">hidden characters</span>
                )}
                {hasContent(headerExtra) && (
                    <span className="diff-file-extra">{headerExtra}</span>
                )}
            </div>
            {!collapsed && (
                <div className="diff-file-body">
                    {hasContent(preamble) && (
                        <div className="diff-file-preamble">{preamble}</div>
                    )}
                    {renderBody()}
                </div>
            )}
            {!collapsed && layout === "split" && !imageFile && hunks !== null && hunks.length > 0 && (
                <div className="diff-horizontal-scroll" ref={horizontal.barRef}
                    tabIndex={0} role="region" aria-label={`Scroll code horizontally in ${plainEscaped(key)}`}
                    data-copy="skip">
                    <div className="diff-horizontal-spacer" />
                </div>
            )}
        </section>
    )
})

/// One rendered line action of a section: its box, the control in it, the
/// row it sits on, and its place for `lineActionFocus`.
interface RenderedLineAction {
    box: HTMLElement
    control: HTMLElement
    row: HTMLElement
    place: LineActionPlace
}

/// The section's line actions in reading order, each with the first control
/// its host rendered in it, disabled or not. A box the host left empty is no
/// action.
function renderedLineActions(section: HTMLElement): RenderedLineAction[] {
    const rows = new Map<HTMLElement, number>()
    const actions: RenderedLineAction[] = []
    for (const box of Array.from(section.querySelectorAll<HTMLElement>("[data-line-action]"))) {
        const control = firstControl(box)
        const row = lineRowOf(box)
        if (!control || !row) { continue }
        if (!rows.has(row)) { rows.set(row, rows.size) }
        const key = box.getAttribute("data-line-action") ?? ""
        const side: LineActionSide = key.startsWith("old:") ? "old" : "new"
        const disabled = control.hasAttribute("disabled")
        actions.push({ box, control, row, place: { key, row: rows.get(row)!, side, disabled } })
    }
    return actions
}

/// The first element in `box` that takes focus: what the host rendered there.
function firstControl(box: HTMLElement): HTMLElement | null {
    for (const child of Array.from(box.children) as HTMLElement[]) {
        const name = child.localName
        if (name === "button" || name === "a" || name === "input" || name === "select" ||
            name === "textarea" || child.hasAttribute("tabindex")) { return child }
        const nested = firstControl(child)
        if (nested) { return nested }
    }
    return null
}

/// The diff row a line action sits on: unified's line, or side by side's
/// paired row, either carrying its line numbers.
function lineRowOf(element: HTMLElement): HTMLElement | null {
    for (let node: HTMLElement | null = element; node; node = node.parentElement) {
        if (node.hasAttribute("data-old-line") || node.hasAttribute("data-new-line")) { return node }
    }
    return null
}

/// The line-action box holding `target`, within `section`.
function lineActionBoxOf(target: EventTarget | null, section: HTMLElement): HTMLElement | null {
    for (let node = target as HTMLElement | null; node && node !== section; node = node.parentElement) {
        if (node.hasAttribute("data-line-action")) { return node }
    }
    return null
}

/// A file's line actions as one Tab stop (`diff-view`: *Line Actions Are One
/// Tab Stop per File*). After every render of the section, and whenever its
/// host's content changes beneath it, exactly one action is in the Tab order,
/// the one last focused, else the first; the arrows, Home and End move the
/// focus among them (`lineActionFocus.ts` decides where) and scroll its line
/// into view below the pinned heading. A section whose host supplies no line
/// action gets no handler and is never touched.
function useLineActionStop(sectionRef: RefObject<HTMLElement | null>, enabled: boolean, sideBySide: boolean) {
    const remembered = useRef<RememberedLineAction | null>(null)
    const apply = useCallback(() => {
        const section = sectionRef.current
        if (!section) { return }
        const actions = renderedLineActions(section)
        const places = actions.map((action) => action.place)
        // While its line is rendered, keep where it stands, so a line that
        // goes later falls to its neighbours of the moment.
        const held = remembered.current
        const at = held === null ? -1 : places.findIndex((place) => place.key === held.key)
        if (held !== null && at >= 0) { held.index = at }
        const stop = actions[lineActionStop(places, held)]?.control
        for (const { control } of actions) {
            const value = control === stop ? "0" : "-1"
            if (control.getAttribute("tabindex") !== value) { control.setAttribute("tabindex", value) }
        }
    }, [sectionRef])
    useLayoutEffect(() => {
        if (enabled) { apply() }
    })
    // A host's action can change without this section rendering, as one that
    // reads a context does: a new control would join the Tab order unasked,
    // and one that turns enabled again must be able to take the stop back.
    // Only `disabled` is watched among attributes, so the `tabindex` writes
    // above never wake the observer.
    useEffect(() => {
        const section = sectionRef.current
        if (!enabled || !section || typeof MutationObserver === "undefined") { return }
        const observer = new MutationObserver(apply)
        observer.observe(section, { childList: true, subtree: true, attributes: true, attributeFilter: ["disabled"] })
        return () => observer.disconnect()
    }, [enabled, apply, sectionRef])
    const onFocus = useCallback((event: FocusEvent<HTMLElement>) => {
        const box = lineActionBoxOf(event.target, event.currentTarget)
        if (!box) { return }
        const actions = renderedLineActions(event.currentTarget)
        remembered.current = {
            key: box.getAttribute("data-line-action") ?? "",
            index: Math.max(0, actions.findIndex((action) => action.box === box)),
        }
        apply()
    }, [apply])
    // Moving focus fires `onFocus`, which records the line and moves the stop.
    const onKeyDown = useCallback((event: KeyboardEvent<HTMLElement>) => {
        const key = lineActionKey(event)
        const section = event.currentTarget
        const box = key === null ? null : lineActionBoxOf(event.target, section)
        if (key === null || !box) { return }
        const actions = renderedLineActions(section)
        const target = lineActionMove(actions.map((action) => action.place),
            actions.findIndex((action) => action.box === box), key, sideBySide)
        // Up, Down, Home and End are the lines' while one is focused, even at
        // an end; Left and Right only when they cross, so the code scrolls.
        if (target !== null || (key !== "ArrowLeft" && key !== "ArrowRight")) { event.preventDefault() }
        const next = target === null ? undefined : actions[target]
        if (!next) { return }
        next.control.focus({ preventScroll: true })
        revealLine(section, next.row)
    }, [sideBySide])
    return enabled ? { onFocus, onKeyDown } : { onFocus: undefined, onKeyDown: undefined }
}

/// Scrolls `row` of `section` into view below the file's pinned heading.
function revealLine(section: HTMLElement, row: HTMLElement) {
    const port = scrollPortOf(section)
    if (!port) { return }
    const area = port.getBoundingClientRect()
    const heading = section.children[0]?.getBoundingClientRect()
    const line = row.getBoundingClientRect()
    port.scrollTop += revealDelta(line.top, line.bottom, Math.max(area.top, heading?.bottom ?? area.top), area.bottom)
}

/// Whether a slot rendered anything: React draws nothing for these.
function hasContent(node: ReactNode): boolean {
    return node !== undefined && node !== null && node !== false && node !== true && node !== ""
}

/// One populated slot of a rendered line.
interface PopulatedLineSlot {
    side: Side
    line: number
    content: ReactNode
}

/// The host's slot for one side-qualified line, or null when it supplies
/// nothing there. A filler passes a null number and is never asked
/// (`diff-view`: *Provider-Neutral Diff Line Slots*).
function oneLineSlot(
    side: Side,
    line: number | null,
    lookup: LineSlot | undefined,
): PopulatedLineSlot | null {
    if (!lookup || line === null) { return null }
    const content = lookup(side, line)
    return hasContent(content) ? { side, line, content } : null
}

/// The host's gutter action for one line, wrapped for the view: none when
/// the host gives none or gives nothing renderable.
function lineActionBox(
    lookup: LineAction | undefined,
    side: Side,
    line: number | null,
): ReactNode | null {
    if (!lookup || line === null) { return null }
    const content = lookup(side, line)
    return hasContent(content) ? (
        <span className="diff-line-action" data-copy="skip" data-line-action={`${side}:${line}`}>
            {content}
        </span>
    ) : null
}

/// What a unified row's number cells name for a gesture that reads lines
/// off the diff (`data-line-number`): the row's new line, else its old one,
/// the same identity its one gutter action takes, so a row seen once is one
/// line whichever number the pointer is over.
function unifiedLinePlace(identity: { old: number | null; new: number | null }): string | undefined {
    if (identity.new !== null) { return `new:${identity.new}` }
    return identity.old === null ? undefined : `old:${identity.old}`
}

/// Whether a line carrying `identity` falls in the host's highlighted range:
/// its number on the range's side is within it. `side`, when given, is the
/// one half of a side-by-side row being drawn, which is in range only when
/// it is the range's side.
function inRange(
    range: LineRangeHighlight | undefined,
    identity: { old: number | null; new: number | null },
    side?: Side,
): boolean {
    if (range === undefined || (side !== undefined && side !== range.side)) { return false }
    const number = identity[range.side]
    return number !== null && number >= range.startLine && number <= range.line
}

/// A unified row's one gutter action: the new side's when it answers, else
/// the old side's, so a context line, carrying both identities on one row,
/// offers at most one.
function unifiedLineAction(
    lookup: LineAction | undefined,
    identity: { old: number | null; new: number | null },
): ReactNode | null {
    return (
        lineActionBox(lookup, "new", identity.new) ?? lineActionBox(lookup, "old", identity.old)
    )
}

/// The host's populated slots for a line carrying `identity`, old first then
/// new.
function populatedLineSlots(
    lookup: LineSlot | undefined,
    identity: { old: number | null; new: number | null },
): PopulatedLineSlot[] {
    const slots: PopulatedLineSlot[] = []
    const old = oneLineSlot("old", identity.old, lookup)
    if (old !== null) { slots.push(old) }
    const next = oneLineSlot("new", identity.new, lookup)
    if (next !== null) { slots.push(next) }
    return slots
}

/// One populated line slot's box: its content and the accessible association
/// naming the side-qualified line it follows. The key lets both of a context
/// line's slots sit side by side in one array.
function lineSlotBox(slot: PopulatedLineSlot): ReactNode {
    return (
        <div
            key={slot.side}
            className="diff-line-slot"
            role="group"
            aria-label={`${slot.side} line ${slot.line}`}
            data-line-slot-side={slot.side}
            data-line-slot-line={slot.line}
        >
            {slot.content}
        </div>
    )
}

function Counts({ file }: { file: DiffFile }) {
    if (file.additions === null && file.deletions === null) { return null }
    return (
        <span className="diff-counts">
            {file.additions !== null && (
                <span className="diff-count diff-count--added">+{file.additions}</span>
            )}
            {file.additions !== null && file.deletions !== null && " "}
            {file.deletions !== null && (
                <span className="diff-count diff-count--removed">−{file.deletions}</span>
            )}
        </span>
    )
}

// -------------------------------------------------------------------------
// Image files
// -------------------------------------------------------------------------

interface ImageBodyProps {
    file: DiffFile
    content: DiffContent
    reads: ImageReads
    manualRequest: boolean
    read: ImageRead | undefined
    mode: ImageMode
    sideNames: { old: string; new: string }
    onRequest: (file: DiffFile) => void
    onMode: (key: string, mode: ImageMode) => void
    observe: (element: HTMLElement) => () => void
    onUndrawable: (file: DiffFile) => void
    onZoom: ((file: DiffFile) => void) | undefined
}

/// An image file's body (`diff-view`: *Image Comparison*): "Stored in Git
/// LFS" for a pointer's diff, with no control and no read; its placeholder
/// until a read lands, offering "Show image" when the host reads on request
/// and watched for nearing the view otherwise; then its comparison, or the
/// state row a file with no image at all would show.
function ImageBody({
    file,
    content,
    reads,
    manualRequest,
    read,
    mode,
    sideNames,
    onRequest,
    onMode,
    observe,
    onUndrawable,
    onZoom,
}: ImageBodyProps) {
    const key = fileKey(file)
    // Watched only while near-view reads apply, from mount to unmount.
    const watch = useCallback(
        (element: HTMLElement | null) => (element ? observe(element) : undefined),
        [observe],
    )
    if (isLfsPointerFile({ ...file, content })) {
        return (
            <div className="diff-state-row" data-copy-line="">
                <span>{refusalText("lfs")}</span>
            </div>
        )
    }
    if (read?.status === "read") {
        if (holdsNoImage(read.versions)) {
            return (
                <div className="diff-state-row" data-copy-line="">
                    <span>{contentStateLabel(content)}</span>
                </div>
            )
        }
        return (
            <ImageComparison
                file={file}
                versions={read.versions}
                mode={mode}
                sideNames={sideNames}
                onMode={onMode}
                onUndrawable={onUndrawable}
                onZoom={onZoom}
            />
        )
    }
    const loading = read?.status === "loading"
    const control = reads === "nearView" && read?.status === "failed" ? "Try again" : "Show image"
    return (
        <div
            className="diff-state-row diff-image-placeholder"
            data-copy-line=""
            data-image-placeholder={key}
            aria-busy={loading || undefined}
            ref={reads === "nearView" ? watch : undefined}
        >
            {reads === "nearView" && !manualRequest && read?.status !== "failed" && <span>Loading image…</span>}
            {(reads === "onRequest" || manualRequest || read?.status === "failed") && (
                // `aria-disabled` rather than `disabled`, which would drop a
                // keyboard reader's focus.
                <button
                    type="button"
                    className="diff-load"
                    data-copy="skip"
                    aria-disabled={loading || undefined}
                    onClick={() => {
                        if (!loading) { onRequest(file) }
                    }}
                >
                    {loading ? "Loading…" : control}
                </button>
            )}
            {read?.status === "failed" && (
                <>
                    {" "}
                    <span className="diff-load-error" role="alert">
                        {read.message}
                    </span>
                </>
            )}
        </div>
    )
}

interface ImageComparisonProps {
    file: DiffFile
    versions: DecodedVersions
    mode: ImageMode
    sideNames: { old: string; new: string }
    onMode: (key: string, mode: ImageMode) => void
    onUndrawable: (file: DiffFile) => void
    /// Opens the file's zoom window; undefined when the host offers none.
    onZoom: ((file: DiffFile) => void) | undefined
}

/// All image-review modes live here, not in a PR-specific renderer. Image
/// layout is independent of text layout and every version shares one scale.
const ImageComparison = memo(function ImageComparison({
    file,
    versions,
    mode,
    sideNames,
    onMode,
    onUndrawable,
    onZoom,
}: ImageComparisonProps) {
    const key = fileKey(file)
    const path = plainEscaped(key)
    const [undrawable, setUndrawable] = useState<ReadonlySet<Side>>(NO_SIDES)
    const [diffStatus, setDiffStatus] = useState("")
    const markUndrawable = useCallback(
        (side: Side) => {
            setUndrawable((previous) => new Set(previous).add(side))
            onUndrawable(file)
        },
        [file, onUndrawable],
    )
    const chooseMode = useCallback((next: ImageMode) => onMode(key, next), [key, onMode])
    const offered = comparisonAvailable(versions) && undrawable.size === 0
    const sides = (["old", "new"] as const).filter((side) => versions[side].kind !== "absent")
    const before = versions.old.kind === "image" ? versions.old.image : undefined
    const nextImage = versions.new.kind === "image" ? versions.new.image : undefined
    const firstSize = before ?? nextImage ?? { width: 1, height: 1 }
    const size = comparisonSize(firstSize, nextImage ?? firstSize)
    const pickShownSides = () => {
        if (offered && mode === "before") { return ["old"] as const }
        if (offered && mode === "after") { return ["new"] as const }
        return sides
    }
    const shownSides = pickShownSides()
    const composite =
        offered && (mode === "diff" || mode === "slider" || mode === "blink")
            && before && nextImage
            ? { before, after: nextImage, mode }
            : null
    // Zoom opens the file's own window, when the host lets its files zoom and
    // a version is an image to zoom (`diff-view`: *Image Comparison*,
    // Zooming).
    const zoomable = sides.some((side) => versions[side].kind === "image" && !undrawable.has(side))
    const zoom = onZoom && zoomable ? () => onZoom(file) : undefined
    return (
        <div className="diff-image-comparison">
            {(offered || zoom) && (
                <div className="diff-image-tools" data-copy="skip">
                    {offered && (
                        <ChoiceGroup
                            options={IMAGE_MODE_OPTIONS}
                            value={offered ? mode : "both"}
                            onChange={chooseMode}
                            label={`Compare ${path}`}
                        />
                    )}
                    {zoom && (
                        <button
                            type="button"
                            className="diff-image-zoom"
                            onClick={zoom}
                            aria-label={`Zoom ${path} in its own window`}
                            title="Open in its own window to zoom"
                        >
                            <Maximize width={14} height={14} /> Zoom
                        </button>
                    )}
                </div>
            )}
            {composite ? (
                <figure className="diff-image-version">
                    <div className={compositeFrameClass(mode, zoom !== undefined)}
                        style={imageSurfaceStyle(size)} onClick={mode === "diff" ? zoom : undefined}>
                        <ImageSurface before={composite.before} after={composite.after}
                            mode={composite.mode}
                            name={comparisonName(mode, path, plainEscaped(sideNames.old), plainEscaped(sideNames.new))}
                            onError={markUndrawable} onStatus={setDiffStatus} />
                    </div>
                    {mode === "diff" && <div className="diff-image-details" role="status" data-copy-line="">{diffStatus}</div>}
                    <figcaption className="diff-image-caption diff-image-caption--pair">
                        {sides.map(side => (
                            <ImageCaption key={side} side={side} sideName={sideNames[side]}
                                image={side === "old" ? composite.before : composite.after}
                                before={side === "new" ? before : undefined} />
                        ))}
                    </figcaption>
                </figure>
            ) : (
                <div className={`diff-image-versions diff-image-versions--${shownSides.length === 1 ? "single" : "split"}`}>
                    {shownSides.map((side) => (
                        <ImageVersion
                            key={side}
                            side={side}
                            version={versions[side]}
                            sideName={sideNames[side]}
                            path={path}
                            before={side === "new" ? before : undefined}
                            size={size}
                            undrawable={undrawable.has(side)}
                            onUndrawable={markUndrawable}
                            onOpen={zoom}
                        />
                    ))}
                </div>
            )}
        </div>
    )
})

const NO_SIDES: ReadonlySet<Side> = new Set()

/// The class of the frame a composite comparison draws in.
function compositeFrameClass(mode: ImageMode, zoomable: boolean): string {
    if (mode === "diff" && zoomable) { return "diff-image-frame diff-image-frame--zoomable" }
    return mode === "blink" ? "diff-image-frame diff-image-frame--blink" : "diff-image-frame"
}

/// What a version shows in place of its image; null when it has nothing to say.
function versionNote(version: DecodedSide, undrawable: boolean): string | null {
    if (version.kind === "refused") { return refusalText(version.reason) }
    return undrawable ? UNDRAWABLE_TEXT : null
}

/// One version: its image over a checkerboard, at its natural size and never
/// larger, its box reserved from its dimensions; or what it shows instead.
/// Captioned with its side's name, then its dimensions and size, and for the
/// new side of two images the change in size.
function ImageVersion({
    side,
    version,
    sideName,
    path,
    before,
    size,
    undrawable,
    onUndrawable,
    onOpen,
}: {
    side: Side
    version: DecodedSide
    sideName: string
    path: string
    before: DecodedImage | undefined
    size: ImageSize
    undrawable: boolean
    onUndrawable: (side: Side) => void
    /// Opens the zoom window, as a click on the version asks; undefined
    /// when there is none to open.
    onOpen: (() => void) | undefined
}) {
    const image = version.kind === "image" ? version.image : null
    const note = versionNote(version, undrawable)
    return (
        <figure className={`diff-image-version diff-image-version--${side}`}>
            {image && !undrawable ? (
                // A pointer's shortcut to the Zoom control, which keyboard
                // readers reach as the comparison's own button.
                <div
                    className={onOpen ? "diff-image-frame diff-image-frame--zoomable" : "diff-image-frame"}
                    onClick={onOpen}
                    style={imageSurfaceStyle(size)}
                >
                    <div className="image-surface">
                        <AlignedImage image={image} size={size}
                            alt={versionName(path, plainEscaped(sideName))}
                            onError={() => onUndrawable(side)} />
                    </div>
                </div>
            ) : (
                <div className="diff-image-note">{note}</div>
            )}
            <figcaption className="diff-image-caption">
                <ImageCaption side={side} sideName={sideName} image={image ?? undefined} before={before} />
            </figcaption>
        </figure>
    )
}

function ImageCaption({ side, sideName, image, before }: {
    side: Side
    sideName: string
    image: DecodedImage | undefined
    before: DecodedImage | undefined
}) {
    return (
        <span className="diff-image-caption">
            <span className="diff-image-side" data-copy-line="">
                {side === "old" ? "Before" : "After"} · <EscapedText text={sideName} />
            </span>
            {image && <span className="diff-image-details" data-copy-line="">{imageDetails(image, before)}</span>}
        </span>
    )
}

/// Text through the escapes as plain text, each escape as its label, for an
/// attribute such as an image's accessible name, which holds no marks.
function plainEscaped(text: string): string {
    return escapeText(text)
        .segments.map((segment) => (segment.kind === "text" ? segment.text : segment.label))
        .join("")
}

// -------------------------------------------------------------------------
// Unified
// -------------------------------------------------------------------------

/// One column in the model's order (`diff-view`: *Unified and Side-by-Side
/// Layouts*). Unless the reader turns on Wrap lines (`data-wrap` on the root),
/// lines do not wrap: they scroll sideways in a scroller that holds the lines
/// alone, with the sticky header outside it.
///
/// Rows are drawn by plain functions rather than components, here and side by
/// side: a page at the budget holds thousands of them, and a component per row
/// costs a switch its weight in fibers for no state. A folded hunk draws its
/// heading row alone, and its tokens wait until it is shown.
function UnifiedHunks({
    hunks,
    language,
    folds,
}: {
    hunks: readonly Hunk[]
    language: string | null
    folds: HunkFolds
}) {
    const shownList = folds.expand?.shown ?? null
    const only = oneColumnSide(shownList === null ? hunks : shownList.map((entry) => entry.hunk))
    const gutterSide = only ?? "new"
    const below = expandEndRow(folds.expand, hunks.length)
    return (
        <div className="diff-unified" data-single-side={only ?? undefined}>
            <div className="diff-unified-lines">
                {hunks.map((hunk, h) => {
                    const folded = folds.folded(h)
                    const parts = headingParts(hunk, h, folds, folded)
                    const heading = parts !== null && (
                        <div
                            className={headingClass("diff-hunk", folded, parts.bare)}
                            data-copy-line={parts.bare ? undefined : ""}
                            data-copy={parts.bare ? "skip" : undefined}
                            data-hunk-heading={h}
                            data-hunk-folded={folded ? "" : undefined}
                            // Where the focus goes when an expand control
                            // it held leaves.
                            tabIndex={folds.expand === undefined ? undefined : -1}
                        >
                            {parts.row}
                        </div>
                    )
                    if (folded) { return <Fragment key={h}>{heading}</Fragment> }
                    const entry = shownList?.[h]
                    const shownHunk = entry?.hunk ?? hunk
                    const tokens = emphasisedTokens(shownHunk, language)
                    const end = folds.slots?.end(h, hunk)
                    // The hunk's own lines end here; lines revealed below it
                    // follow the host's end row.
                    const ownEnd = (entry?.before ?? 0) + hunk.lines.length
                    const row = (line: Line, i: number) => {
                        if (entry !== undefined && isRevealed(entry, i)) {
                            return unifiedRevealedRow(line, h, i, tokens.new[i], only)
                        }
                        const identity = lineIdentity(line)
                        const action = unifiedLineAction(folds.action, identity)
                        // Only a host with line actions reads lines
                        // off the diff, so commit detail names none.
                        const place = folds.action === undefined ? undefined : unifiedLinePlace(identity)
                        return (
                            <Fragment key={i}>
                                <div
                                    className={`diff-row diff-line--${line.kind}`}
                                    data-old-line={identity.old ?? undefined}
                                    data-new-line={identity.new ?? undefined}
                                    data-in-range={inRange(folds.range, identity) ? "" : undefined}
                                >
                                    {only === null && (
                                        <span className="diff-num" data-copy="skip" data-line-number={place}>
                                            {lineNumber("old", identity.old, line.kind)}
                                        </span>
                                    )}
                                    <span
                                        className={
                                            action === null
                                                ? "diff-num"
                                                : "diff-num diff-num--action"
                                        }
                                        data-copy="skip"
                                        data-line-number={place}
                                    >
                                        {lineNumber(gutterSide, identity[gutterSide], line.kind)}
                                        {action}
                                    </span>
                                    <span
                                        className="diff-code"
                                        data-hunk-index={h}
                                        data-line-index={i}
                                        data-copy-line=""
                                    >
                                        {codeLine(line, tokens[unifiedSide(line.kind)][i])}
                                    </span>
                                </div>
                                {populatedLineSlots(folds.line, identity).map(lineSlotBox)}
                            </Fragment>
                        )
                    }
                    return (
                        <Fragment key={h}>
                            {heading}
                            {shownHunk.lines.slice(0, ownEnd).map(row)}
                            {hasContent(end) && (
                                <div className="diff-hunk-end" data-hunk-end={h} data-copy="skip">
                                    {end}
                                </div>
                            )}
                            {shownHunk.lines.slice(ownEnd).map((line, j) => row(line, ownEnd + j))}
                        </Fragment>
                    )
                })}
                {below !== null && (
                    <div className="diff-hunk diff-expand-end" data-expand-end="" data-copy="skip">
                        {below}
                    </div>
                )}
            </div>
        </div>
    )
}

/// A unified row of revealed context: both numbers, the new side's tokens,
/// and no line action, slot or range (`diff-view`: *Hidden Context Can Be
/// Expanded*). Its code cell names its place in the hunk as shown, which is
/// what a copy reads.
function unifiedRevealedRow(
    line: Line,
    hunkIndex: number,
    lineIndex: number,
    tokens: TokenLine | null,
    only: Side | null,
): ReactNode {
    return (
        <div
            key={lineIndex}
            className="diff-row diff-line--context"
            data-expanded=""
            data-old-line={line.oldNo ?? undefined}
            data-new-line={line.newNo ?? undefined}
        >
            {only === null && (
                <span className="diff-num" data-copy="skip">
                    {lineNumber("old", line.oldNo, line.kind, true)}
                </span>
            )}
            <span className="diff-num" data-copy="skip">
                {lineNumber(only ?? "new", only === "old" ? line.oldNo : line.newNo, line.kind, true)}
            </span>
            <span
                className="diff-code"
                data-hunk-index={hunkIndex}
                data-line-index={lineIndex}
                data-copy-line=""
            >
                {codeLine(line, tokens)}
            </span>
        </div>
    )
}

// -------------------------------------------------------------------------
// Side by side
// -------------------------------------------------------------------------

const COLUMN_HEADERS: Record<Side, readonly [string, string]> = {
    old: ["old line", "old"],
    new: ["new line", "new"],
}

/// One grid per file in two fixed, equal halves: old number, old code, new
/// number, new code, exposed as a table with visually hidden column headers.
/// A file whose every line is on one side takes one full-width column headed
/// by that side instead (`oneColumnSide`). Unless the reader turns on Wrap
/// lines, source lines do not wrap: their viewports scroll together while the
/// table's paired rows remain level. Wrapped, each half wraps at its own width
/// and a row grows to its taller half.
function SplitHunks({
    hunks,
    language,
    folds,
}: {
    hunks: readonly Hunk[]
    language: string | null
    folds: HunkFolds
}) {
    const shownList = folds.expand?.shown ?? null
    const only = oneColumnSide(shownList === null ? hunks : shownList.map((entry) => entry.hunk))
    const sides: readonly Side[] = only === null ? ["old", "new"] : [only]
    const below = expandEndRow(folds.expand, hunks.length)
    return (
        <table className={only === null ? "diff-split" : "diff-split diff-split--one"}>
            <colgroup>
                {sides.map((side) => (
                    <Fragment key={side}>
                        <col className="diff-split-num" />
                        <col />
                    </Fragment>
                ))}
            </colgroup>
            <thead>
                <tr>
                    {sides.flatMap((side) =>
                        COLUMN_HEADERS[side].map((header) => (
                            <th key={header} scope="col">
                                <span className="sr-only">{header}</span>
                            </th>
                        )),
                    )}
                </tr>
            </thead>
            <tbody>
                {hunks.map((hunk, h) => {
                    const folded = folds.folded(h)
                    const parts = headingParts(hunk, h, folds, folded)
                    const heading = parts !== null && (
                        <tr
                            className={headingClass("diff-hunk-row", folded, parts.bare)}
                            data-hunk-heading={h}
                            data-hunk-folded={folded ? "" : undefined}
                            // Where the focus goes when an expand control
                            // it held leaves.
                            tabIndex={folds.expand === undefined ? undefined : -1}
                        >
                            <td
                                className={headingClass("diff-hunk", folded, parts.bare)}
                                colSpan={sides.length * 2}
                                data-copy-line={parts.bare ? undefined : ""}
                                data-copy={parts.bare ? "skip" : undefined}
                            >
                                {parts.row}
                            </td>
                        </tr>
                    )
                    if (folded) { return <Fragment key={h}>{heading}</Fragment> }
                    const entry = shownList?.[h]
                    const shownHunk = entry?.hunk ?? hunk
                    const tokens = emphasisedTokens(shownHunk, language)
                    const end = folds.slots?.end(h, hunk)
                    // Rows of lines revealed below the hunk follow the host's
                    // end row; revealed rows are context, one line each.
                    const ownEnd = (entry?.before ?? 0) + hunk.lines.length
                    const rows = only === null ? splitRows(shownHunk) : []
                    const firstBelow = rows.findIndex((row) => (row.new ?? row.old ?? 0) >= ownEnd)
                    const split = firstBelow === -1 ? rows.length : firstBelow
                    const pairedRow = (row: SplitRow, r: number) =>
                        splitRow(shownHunk, h, row, tokens, r, folds, entry)
                    return (
                        <Fragment key={h}>
                            {heading}
                            {only === null
                                ? rows.slice(0, split).map(pairedRow)
                                : hunk.lines.map((line, i) => {
                                      const identity = lineIdentity(line)
                                      const slot = oneLineSlot(only, identity[only], folds.line)
                                      return (
                                          <Fragment key={i}>
                                              <tr
                                                  className="diff-split-row"
                                                  data-old-line={identity.old ?? undefined}
                                                  data-new-line={identity.new ?? undefined}
                                              >
                                                  {sideCells(
                                                      only,
                                                      line,
                                                      h,
                                                      i,
                                                      tokens[only][i],
                                                      lineActionBox(folds.action, only, identity[only]),
                                                      inRange(folds.range, identity, only),
                                                      folds.action !== undefined,
                                                  )}
                                              </tr>
                                              {slot !== null && (
                                                  <tr
                                                      className="diff-line-slot-row"
                                                      data-line-slot-row=""
                                                  >
                                                      <td
                                                          className="diff-line-slot-cell"
                                                          colSpan={2}
                                                      >
                                                          {lineSlotBox(slot)}
                                                      </td>
                                                  </tr>
                                              )}
                                          </Fragment>
                                      )
                                  })}
                            {hasContent(end) && (
                                <tr className="diff-hunk-end-row" data-hunk-end={h}>
                                    <td
                                        className="diff-hunk-end"
                                        colSpan={sides.length * 2}
                                        data-copy="skip"
                                    >
                                        {end}
                                    </td>
                                </tr>
                            )}
                            {rows.slice(split).map((row, r) => pairedRow(row, split + r))}
                        </Fragment>
                    )
                })}
                {below !== null && (
                    <tr className="diff-hunk-row diff-expand-end-row" data-expand-end="">
                        <td className="diff-hunk diff-expand-end" colSpan={sides.length * 2} data-copy="skip">
                            {below}
                        </td>
                    </tr>
                )}
            </tbody>
        </table>
    )
}

/// One side-by-side row: each half the line it shows, or a filler. A half
/// that shows a line may carry the host's slot beneath it, so a paired row
/// can carry one under each half; a filler never carries one.
function splitRow(
    hunk: Hunk,
    hunkIndex: number,
    row: SplitRow,
    tokens: HunkTokens,
    key: number,
    folds: HunkFolds,
    shown: ShownHunk | undefined,
): ReactNode {
    const { line, action } = folds
    const identity = splitRowIdentity(hunk, row)
    // A row of revealed context: one line on both halves, drawn from the new
    // side's tokens, with no line action, slot or range.
    const index = row.new ?? row.old
    if (shown !== undefined && index !== null && isRevealed(shown, index)) {
        const revealedLine = hunk.lines[index]
        return (
            <tr
                key={key}
                className="diff-split-row"
                data-expanded=""
                data-old-line={identity.old ?? undefined}
                data-new-line={identity.new ?? undefined}
            >
                {sideCells("old", revealedLine, hunkIndex, index, tokens.new[index], null, false, false, true)}
                {sideCells("new", revealedLine, hunkIndex, index, tokens.new[index], null, false, false, true)}
            </tr>
        )
    }
    const half = (side: Side) => {
        const index = row[side]
        if (index === null) {
            return <td className="diff-filler" colSpan={2} aria-hidden="true" data-copy="skip" />
        }
        return sideCells(
            side,
            hunk.lines[index],
            hunkIndex,
            index,
            tokens[side][index],
            lineActionBox(action, side, identity[side]),
            inRange(folds.range, identity, side),
            action !== undefined,
        )
    }
    return (
        <Fragment key={key}>
            <tr
                className="diff-split-row"
                data-old-line={identity.old ?? undefined}
                data-new-line={identity.new ?? undefined}
            >
                {half("old")}
                {half("new")}
            </tr>
            {splitRowSlots(hunk, row, line)}
        </Fragment>
    )
}

/// The line-slot row beneath one paired row, when either half has content.
/// The old content sits beneath the old number and code, the new beneath the
/// new; a half that is a filler, or has nothing, keeps an empty cell so the
/// other half stays under its own side.
function splitRowSlots(hunk: Hunk, row: SplitRow, lookup: LineSlot | undefined): ReactNode {
    if (!lookup) { return null }
    const old = oneLineSlot(
        "old",
        row.old === null ? null : hunk.lines[row.old].oldNo,
        lookup,
    )
    const next = oneLineSlot(
        "new",
        row.new === null ? null : hunk.lines[row.new].newNo,
        lookup,
    )
    if (old === null && next === null) { return null }
    return (
        <tr className="diff-line-slot-row" data-line-slot-row="">
            {old === null ? (
                <td
                    className="diff-line-slot-cell diff-line-slot-cell--empty"
                    colSpan={2}
                    aria-hidden="true"
                    data-copy="skip"
                />
            ) : (
                <td className="diff-line-slot-cell" colSpan={2}>
                    {lineSlotBox(old)}
                </td>
            )}
            {next === null ? (
                <td
                    className="diff-line-slot-cell diff-line-slot-cell--empty"
                    colSpan={2}
                    aria-hidden="true"
                    data-copy="skip"
                />
            ) : (
                <td className="diff-line-slot-cell" colSpan={2}>
                    {lineSlotBox(next)}
                </td>
            )}
        </tr>
    )
}

/// One half of a side-by-side row: the line's number on that side, then its
/// code. Both carry the side, which the named-side rule keys on, and the
/// line's kind, which tints them. `named`, for a host with line actions, puts
/// the line's place on its number cell for a gesture to read.
function sideCells(
    side: Side,
    line: Line,
    hunkIndex: number,
    lineIndex: number,
    tokens: TokenLine | null,
    action: ReactNode | null = null,
    highlighted = false,
    named = false,
    revealed = false,
): ReactNode {
    const cell = `diff-line--${line.kind} diff-cell--${side}`
    const number = side === "old" ? line.oldNo : line.newNo
    return (
        <>
            <td
                className={`diff-num ${cell}${action === null ? "" : " diff-num--action"}`}
                data-copy="skip"
                data-line-number={!named || number === null ? undefined : `${side}:${number}`}
                data-in-range={highlighted ? "" : undefined}
            >
                {lineNumber(side, side === "old" ? line.oldNo : line.newNo, line.kind, revealed)}
                {action}
            </td>
            <td
                className={`diff-code ${cell}`}
                data-side={side}
                data-in-range={highlighted ? "" : undefined}
                data-hunk-index={hunkIndex}
                data-line-index={lineIndex}
                data-copy-line=""
            >
                <div className="diff-split-code-cell">
                    {lineMarker(line.kind)}
                    <div className="diff-code-line" data-code-scroll="" tabIndex={-1}>
                        <div className="diff-code-scroll-content" data-code-scroll-content="">
                            {codeLine(line, tokens, false)}
                        </div>
                    </div>
                </div>
            </td>
        </>
    )
}

// -------------------------------------------------------------------------
// Pieces both layouts draw
// -------------------------------------------------------------------------

/// A hunk's heading row, the same in either layout: the host's heading extra
/// in the gutter, the heading, and while the host folds the hunk, the control
/// that shows its lines or hides them again (`diff-view`: *Folded Hunks*).
/// Only the heading is copied.
///
/// In a file whose context expands (*Hidden Context Can Be Expanded*), the
/// gutter is the row's lead, pinned to the sideways scroller's left edge, and
/// holds the controls that expand the context above the hunk after the
/// host's extra, so they are in view however long the heading or far the
/// lines scroll; a failed read's words follow it, where the code starts.
/// Once the gap above an unfolded hunk is fully shown, the hunk reads as one
/// with the hunk above: its row is `bare`, keeping only what the host puts
/// there, and is not drawn at all when the host puts nothing. While the hunk
/// above is folded, nothing above shows the lines it joins, so it keeps its
/// heading.
function headingParts(
    hunk: Hunk,
    index: number,
    folds: HunkFolds,
    folded: boolean,
): { row: ReactNode; bare: boolean } | null {
    const extra = folds.slots?.heading(index, hunk)
    const control = folds.hostFolds(index) ? hunkFoldControl(hunk, !folded) : null
    const bare = !folded && !folds.folded(index - 1) && folds.expand?.shown?.[index]?.joined === true
    if (bare && !hasContent(extra) && control === null) { return null }
    const foldButton = control && (
        <>
            {" "}
            <button
                type="button"
                className="diff-hunk-action diff-hunk-fold"
                aria-expanded={!folded}
                aria-label={control.label}
                data-copy="skip"
                onClick={() => folds.onShow(index, folded)}
            >
                {control.text}
            </button>
        </>
    )
    if (folds.expand === undefined) {
        return {
            bare,
            row: (
                <>
                    {hasContent(extra) && (
                        <span className="diff-hunk-gutter" data-copy="skip">
                            {extra}
                        </span>
                    )}
                    {!bare && hunkHeading(hunk)}
                    {foldButton}
                </>
            ),
        }
    }
    return {
        bare,
        row: (
            <div className="diff-hunk-line">
                {expandLead(
                    hasContent(extra) && (
                        <span className="diff-hunk-gutter" data-copy="skip">
                            {extra}
                        </span>
                    ),
                    bare ? null : gapControls(folds.expand, index),
                )}
                {!bare && gapFailure(folds.expand, index)}
                {!bare && <span className="diff-hunk-text">{hunkHeading(hunk)}</span>}
                {foldButton}
            </div>
        ),
    }
}

/// The row a file's controls below its last hunk sit in, as a heading row's
/// lead and failure (see [`headingParts`]); null when it offers nothing.
function expandEndRow(expand: HunkExpansion | undefined, gap: number): ReactNode | null {
    if (!expand) { return null }
    const controls = gapControls(expand, gap)
    const failure = gapFailure(expand, gap)
    if (controls === null && failure === null) { return null }
    return (
        <div className="diff-hunk-line">
            {expandLead(null, controls)}
            {failure}
        </div>
    )
}

/// A heading row's lead: the host's extra, then the gap's controls.
function expandLead(extra: ReactNode, controls: ReactNode): ReactNode {
    return (
        <span className="diff-hunk-lead" data-copy="skip">
            {extra}
            {controls}
        </span>
    )
}

/// A heading row's classes: folded, or bare once its hunk joined the one
/// above it.
function headingClass(base: string, folded: boolean, bare: boolean): string {
    if (folded) { return `${base} ${base}--folded` }
    return bare ? `${base} ${base}--joined` : base
}

const EXPAND_ICONS = { up: ExpandUp, down: ExpandDown, all: ExpandAll } as const

/// The controls that expand gap `gap`, each an icon named by the lines it
/// reveals; null when the gap offers none. While a read of the file's text
/// runs, every control of the file is disabled, and the gap's own say they
/// are reading.
function gapControls(expand: HunkExpansion, gap: number): ReactNode | null {
    const edges = expand.controls(gap)
    if (edges.length === 0) { return null }
    const busy = expand.reading !== null
    const reading = expand.reading === gap
    const hidden = expand.hidden(gap)
    return (
        <span className="diff-expand">
            {edges.map((edge) => {
                const Icon = EXPAND_ICONS[edge]
                const words = reading ? "Reading…" : expandText(edge, hidden)
                return (
                    // `aria-disabled` rather than `disabled`, which would
                    // drop a keyboard reader's focus.
                    <button
                        key={edge}
                        type="button"
                        className="diff-hunk-action diff-expand-action"
                        data-expand={edge}
                        data-expand-gap={gap}
                        aria-disabled={busy || undefined}
                        aria-busy={reading || undefined}
                        aria-label={expandLabel(edge, hidden, gap, expand.hunkCount, expand.path)}
                        title={words}
                        onClick={() => {
                            if (!busy) { expand.onExpand(gap, edge) }
                        }}
                    >
                        <Icon width={12} height={12} />
                        <span className="sr-only">{words}</span>
                    </button>
                )
            })}
        </span>
    )
}

/// The words of a failed read of the file's text beside gap `gap`'s
/// controls; null when no read failed there.
function gapFailure(expand: HunkExpansion, gap: number): ReactNode | null {
    if (expand.failure?.gap !== gap) { return null }
    return (
        <span className="diff-load-error diff-expand-failure" role="alert" data-copy="skip">
            {expand.failure.message}
        </span>
    )
}

/// A hunk header, `@@ -a,b +c,d @@`, and its section heading, drawn through
/// the escapes as context text.
function hunkHeading(hunk: Hunk): ReactNode {
    return (
        <>
            {hunkRange(hunk)}
            {hunk.section !== null && (
                <>
                    {" "}
                    <span className="diff-hunk-section">
                        <EscapedText text={hunk.section} />
                    </span>
                </>
            )}
        </>
    )
}

/// A line number, its visible digits hidden from assistive technology and
/// its side, number and kind named for it instead; a revealed line is named
/// as expanded context.
function lineNumber(side: Side, number: number | null, kind: LineKind, revealed = false): ReactNode {
    if (number === null) { return null }
    return (
        <>
            <span aria-hidden="true">{number}</span>
            <span className="sr-only">
                {revealed ? revealedLineLabel(side, number) : lineNumberLabel(side, number, kind)}
            </span>
        </>
    )
}

/// Each line's tokens with its escapes drawn inside them, kept per token line
/// they were drawn from (a context line is drawn from both sides' tokens side
/// by side), so a layout switch draws no line again. The model's lines and
/// `emphasisedTokens`' arrays are stable, so both serve as keys.
const drawnByLine = new WeakMap<Line, Map<TokenLine | null, DrawnToken[]>>()

function drawnTokens(line: Line, tokens: TokenLine | null): DrawnToken[] {
    let byTokens = drawnByLine.get(line)
    if (!byTokens) {
        byTokens = new Map()
        drawnByLine.set(line, byTokens)
    }
    let drawn = byTokens.get(tokens)
    if (!drawn) {
        drawn = drawTokens(
            tokens ?? (line.text === "" ? [] : [{ text: line.text, scopes: [] }]),
            escapeLine(line).segments,
        )
        byTokens.set(tokens, drawn)
    }
    return drawn
}

/// Split markers sit outside the scrolling source viewport.
function lineMarker(kind: LineKind): ReactNode {
    return <span className="diff-marker" aria-hidden="true" data-copy="skip">{MARKERS[kind]}</span>
}

/// A code cell's tokens with their escapes and no-newline badge; unified also
/// includes the marker here. Only tokens contribute to copied source text. A
/// changed word's piece sits in one more span, innermost, which only tints it
/// (`diff-view`: *Changed Words Are Emphasised*): no role, no label, and no
/// text of its own.
function codeLine(line: Line, tokens: TokenLine | null, marker = true): ReactNode {
    const drawn = drawnTokens(line, tokens)
    return (
        <>
            {marker && lineMarker(line.kind)}
            <span className="diff-text">
                {drawn.map((token, index) =>
                    scoped(
                        token.scopes,
                        token.emphasis ? <span className="diff-word">{token.pieces.map(drawSegment)}</span>
                            : token.pieces.map(drawSegment),
                        index,
                    ),
                )}
            </span>
            {line.noNewline && (
                <span className="diff-badge" data-copy="skip">
                    <span aria-hidden="true">no newline</span>
                    <span className="sr-only">No newline at end of file</span>
                </span>
            )}
        </>
    )
}

/// A token's pieces inside one span per scope, outermost first, as
/// `rehype-highlight` nests them, so the palette's descendant rules
/// (`.hljs-class .hljs-title`) match here as they do in fenced code.
function scoped(scopes: readonly string[], children: ReactNode, key: number): ReactNode {
    if (scopes.length === 0) { return <Fragment key={key}>{children}</Fragment> }
    const inner = scopes
        .slice(1)
        .reduceRight<ReactNode>((child, scope) => <span className={scope}>{child}</span>, children)
    return (
        <span key={key} className={scopes[0]}>
            {inner}
        </span>
    )
}

/// Text through the escapes: a path, a side name or a hunk's section heading,
/// and a host's text outside changed lines, such as a pull request's title and
/// branch names (`pull-request-viewer`: *Hidden characters in the header are
/// visible*).
export function EscapedText({ text }: { text: string }) {
    return <>{escapeText(text).segments.map(drawSegment)}</>
}

/// One drawn segment: text as itself, and an escape as its label, marked,
/// carrying its code point so a copy in document order puts the real
/// character back. The character itself is never in the page, so it can
/// reorder nothing around it.
function drawSegment(segment: Segment, key: number): ReactNode {
    if (segment.kind === "text") { return segment.text }
    return (
        <span
            key={key}
            className={segment.warns ? "diff-escape diff-escape--warns" : "diff-escape"}
            data-code-point={segment.text.codePointAt(0)?.toString(16)}
        >
            {segment.label}
        </span>
    )
}
