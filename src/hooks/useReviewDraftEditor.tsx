import {
    createContext,
    useContext,
    useEffect,
    useMemo,
    useRef,
    useState,
    type ReactNode,
} from "react"
import { useLatest } from "./useLatest"
import {
    abandonReviewOperation,
    cancelReviewSubmission,
    confirmReviewSubmission,
    createReviewDraft,
    editReviewDraft,
    getReviewActionState,
    isTauri,
    prepareReviewSubmission,
    recoverReviewDraft,
    resumeReviewOperation,
    startReviewDraftOver,
    submitReview,
} from "../api"
import {
    bodyBytes,
    conflictingDraft,
    draftRefusal,
    isTerminalPhase,
    MAX_BODY_BYTES,
    MAX_DRAFT_ITEMS,
    refusalText,
    resumeEligible,
    reviewCapability,
    submitEligibility,
    unplacedCount,
} from "../reviewActions"
import { prettifyError } from "../components/errors"
import type { PullRequestActions } from "./usePullRequestActions"
import type {
    DiffSide,
    DraftItem,
    DraftItemInput,
    PlacedInlineItem,
    PlacedReplyItem,
    PullRequestReference,
    ReviewConfirmationOutcome,
    ReviewDecision,
    ReviewDraft,
    ReviewThread,
    UnplacedInlineItem,
    UnplacedReplyItem,
} from "../types"

// `pull-request-actions`: *Draft Items and Decisions Are Explicit and Valid*,
// *Stale Commit Recovery Never Remaps an Inline Comment*. One draft's form and
// item edits, shared by the composer and the diff's line and thread
// affordances so every control writes through one serialised whole-list
// mutation. Mounted by every pull-request view, in the desktop app and in the
// browser skin; the two differ only in how a submission is confirmed.

/// One line a reviewer may place an inline comment on.
export interface DraftAnchor {
    path: string
    side: DiffSide
    line: number
    /// A range's first line on the same side; absent or null for one line.
    startLine?: number | null
}

/// The unplaced item a reviewer is choosing a current line or thread for.
export type DraftPlacing =
    | { kind: "inline"; itemId: string }
    | { kind: "reply"; itemId: string }

export interface DraftItemError {
    itemId: string
    text: string
}

/// One explicit operation action the status block can be running.
export type ReviewAction = "recover" | "startOver" | "resume" | "abandon"

export interface Notice {
    text: string
    failed: boolean
}

/// The question a browser tab asks before a review is submitted: the words
/// the server gave for the one revision it froze, lines separated by `\n`.
/// Plain text, never markup. The freeze's id stays inside the editor.
export interface ReviewConfirmation {
    text: string
}

/// What the composer and the diff affordances hold of one draft.
export interface ReviewDraftEditor {
    state: PullRequestActions["state"]
    error: string | null
    reload: PullRequestActions["reload"]
    draft: ReviewDraft | null
    summary: string
    decision: ReviewDecision
    setSummary: (value: string) => void
    setDecision: (value: ReviewDecision) => void
    saveForm: () => void
    notice: Notice | null
    saving: boolean
    /// True from the click on Submit until the whole submission has ended:
    /// the saves, the confirmation however it is answered, and the run.
    submitting: boolean
    /// Submits the draft as stored, once any pending form edit is saved.
    /// Resolves, once the submission has ended, to whether it ended with the
    /// review submitted: the state read after it shows the operation
    /// submitted. A paused run, a refusal, a cancelled confirmation, a
    /// submission that could not start and a read that failed all answer
    /// false.
    submit: () => Promise<boolean>
    /// The confirmation open in the page, or null. Only a browser tab ever
    /// holds one: the desktop submits without asking.
    confirmation: ReviewConfirmation | null
    /// Answers the open confirmation: `true` submits the frozen revision and
    /// `false` drops it. Once answered it does nothing. With no question open
    /// yet, `false` during a submission withdraws it before it can ask, and
    /// anything else does nothing.
    answerConfirmation: (accept: boolean) => void
    /// Whether the summary and decision hold still: in a browser tab, for the
    /// whole of a submission, so nothing typed can differ from the revision
    /// being frozen or confirmed. Never on the desktop.
    formLocked: boolean
    editable: boolean
    canInline: boolean
    canReply: boolean
    inlineUnavailable: string | null
    replyUnavailable: string | null
    atItemLimit: boolean
    placing: DraftPlacing | null
    beginPlacing: (placing: DraftPlacing) => void
    cancelPlacing: () => void
    /// The one line whose new-comment editor is open, if any, with the
    /// range it covers: a line's gutter action opens it (a drag across lines
    /// opens it over them), the line's slot renders it, and the diff
    /// highlights its lines.
    composing: DraftAnchor | null
    /// Opens a new comment on `anchor`, empty, closing any other.
    beginComposing: (anchor: DraftAnchor) => void
    /// Moves the open comment to `anchor` in the same file, keeping what has
    /// been typed: a shift-click or the start-line choice changes its range,
    /// and the comment sits on the range's last line. Does nothing while no
    /// comment is open in that file.
    rangeComposing: (anchor: DraftAnchor) => void
    /// The open comment's text as typed, so it survives the comment moving to
    /// another line's slot. The editor writes it on every keystroke without a
    /// render; opening, adding or cancelling a comment empties it.
    composingBody: { current: string }
    cancelComposing: () => void
    itemBusy: string | null
    itemError: DraftItemError | null
    addInline: (anchor: DraftAnchor, body: string) => Promise<boolean>
    addReply: (thread: ReviewThread, body: string) => Promise<boolean>
    editItem: (item: DraftItem, body: string) => Promise<boolean>
    removeItem: (item: DraftItem) => Promise<boolean>
    moveInline: (
        item: PlacedInlineItem | UnplacedInlineItem,
        anchor: DraftAnchor,
    ) => Promise<boolean>
    moveReply: (item: PlacedReplyItem | UnplacedReplyItem, thread: ReviewThread) => Promise<boolean>
    actionBusy: ReviewAction | null
    recover: () => Promise<boolean>
    startOver: () => Promise<boolean>
    resume: () => Promise<boolean>
    abandon: () => Promise<boolean>
}

export const ReviewDraftEditorContext = createContext<ReviewDraftEditor | null>(null)

/// The enclosing pull-request view's draft editor, or null outside one.
/// Controls read this and render nothing without it.
export function useReviewDraftEditorContext(): ReviewDraftEditor | null {
    return useContext(ReviewDraftEditorContext)
}

/// The part of the editor the diff's affordances read: one per rendered line
/// slot, draft item and thread. It holds no form state, so a keystroke in the
/// summary leaves it, and every one of those consumers, untouched.
export type DraftItemsEditor = Pick<
    ReviewDraftEditor,
    | "draft"
    | "editable"
    | "canInline"
    | "canReply"
    | "atItemLimit"
    | "placing"
    | "beginPlacing"
    | "cancelPlacing"
    | "composing"
    | "beginComposing"
    | "rangeComposing"
    | "composingBody"
    | "cancelComposing"
    | "itemBusy"
    | "itemError"
    | "addInline"
    | "addReply"
    | "editItem"
    | "removeItem"
    | "moveInline"
    | "moveReply"
>

export const DraftItemsEditorContext = createContext<DraftItemsEditor | null>(null)

/// The enclosing pull-request view's draft-item editor, or null outside one.
export function useDraftItemsEditorContext(): DraftItemsEditor | null {
    return useContext(DraftItemsEditorContext)
}

/// `editor`'s item half, with one identity for as long as its item state is
/// unchanged. The callbacks call the latest editor's, so they never go stale
/// and never change identity.
export function useDraftItemsEditor(editor: ReviewDraftEditor): DraftItemsEditor {
    const latest = useLatest(editor)
    const actions = useMemo(
        () => ({
            beginPlacing: (placing: DraftPlacing) => latest.current.beginPlacing(placing),
            cancelPlacing: () => latest.current.cancelPlacing(),
            beginComposing: (anchor: DraftAnchor) => latest.current.beginComposing(anchor),
            rangeComposing: (anchor: DraftAnchor) => latest.current.rangeComposing(anchor),
            cancelComposing: () => latest.current.cancelComposing(),
            addInline: (anchor: DraftAnchor, body: string) =>
                latest.current.addInline(anchor, body),
            addReply: (thread: ReviewThread, body: string) =>
                latest.current.addReply(thread, body),
            editItem: (item: DraftItem, body: string) => latest.current.editItem(item, body),
            removeItem: (item: DraftItem) => latest.current.removeItem(item),
            moveInline: (item: PlacedInlineItem | UnplacedInlineItem, anchor: DraftAnchor) =>
                latest.current.moveInline(item, anchor),
            moveReply: (item: PlacedReplyItem | UnplacedReplyItem, thread: ReviewThread) =>
                latest.current.moveReply(item, thread),
        }),
        [latest],
    )
    const {
        draft,
        editable,
        canInline,
        canReply,
        atItemLimit,
        placing,
        composing,
        composingBody,
        itemBusy,
        itemError,
    } = editor
    return useMemo(
        () => ({
            draft,
            editable,
            canInline,
            canReply,
            atItemLimit,
            placing,
            composing,
            composingBody,
            itemBusy,
            itemError,
            ...actions,
        }),
        [
            draft,
            editable,
            canInline,
            canReply,
            atItemLimit,
            placing,
            composing,
            composingBody,
            itemBusy,
            itemError,
            actions,
        ],
    )
}

/// Provides one draft editor to a pull-request view's composer, files and
/// threads: the whole editor to the composer and its status, and the item
/// half to the diff, so typing a summary re-renders no line slot.
export function ReviewDraftEditorProvider({
    reference,
    actions,
    children,
}: {
    reference: PullRequestReference
    actions: PullRequestActions
    children: ReactNode
}) {
    const editor = useReviewDraftEditor(reference, actions)
    const items = useDraftItemsEditor(editor)
    return (
        <ReviewDraftEditorContext.Provider value={editor}>
            <DraftItemsEditorContext.Provider value={items}>{children}</DraftItemsEditorContext.Provider>
        </ReviewDraftEditorContext.Provider>
    )
}

/// Whether two anchors name the same line, whatever their ranges.
function sameLine(a: DraftAnchor, b: DraftAnchor): boolean {
    return a.path === b.path && a.side === b.side && a.line === b.line
}

/// Whether two anchors name the same line and range.
function sameAnchor(a: DraftAnchor, b: DraftAnchor): boolean {
    return sameLine(a, b) && (a.startLine ?? null) === (b.startLine ?? null)
}

/// The body stored for a field: empty when it is empty after whitespace is
/// ignored, exactly as typed otherwise.
function storedBody(value: string): string {
    return value.trim() === "" ? "" : value
}

/// One item as the whole-list edit carries it back unchanged.
function carried(items: readonly DraftItem[]): DraftItemInput[] {
    return items.map((item) => ({ kind: "carried", item }))
}

/// One pull request's draft form and item edits, serialised so no two
/// whole-list writes are in flight from this window at once.
export function useReviewDraftEditor(
    reference: PullRequestReference,
    actions: PullRequestActions,
): ReviewDraftEditor {
    const { state, error, reload, resolveConflict } = actions
    const draft = state?.draft ?? null
    const blocked = state?.blockedReason ?? null

    const [summary, setSummary] = useState(() => draft?.summary ?? "")
    const [decision, setDecision] = useState<ReviewDecision>(() => draft?.decision ?? "comment")
    const [notice, setNotice] = useState<Notice | null>(null)
    const [saving, setSaving] = useState(false)
    const [submitting, setSubmitting] = useState(false)
    const submittingRef = useRef(false)
    const [confirmation, setConfirmation] = useState<ReviewConfirmation | null>(null)
    // The open confirmation's answer: set while the page shows the question,
    // taken by the first answer, so a second one finds nothing to resolve.
    const answerRef = useRef<((accept: boolean) => void) | null>(null)
    // A decline that came before the question could open: the sheet closed
    // while the submission was still saving or preparing. The submission
    // then ends without asking.
    const declinedRef = useRef(false)
    const unmountedRef = useRef(false)
    const [placing, setPlacing] = useState<DraftPlacing | null>(null)
    const [composing, setComposing] = useState<DraftAnchor | null>(null)
    const composingBody = useRef("")
    const [itemBusy, setItemBusy] = useState<string | null>(null)
    const [itemError, setItemError] = useState<DraftItemError | null>(null)
    const [actionBusy, setActionBusy] = useState<ReviewAction | null>(null)
    const actionBusyRef = useRef<ReviewAction | null>(null)

    const stateRef = useRef(state)
    stateRef.current = state
    const summaryRef = useRef(summary)
    const decisionRef = useRef(decision)
    // The latest draft the service is known to hold, which is what an item
    // mutation builds its whole list from even when a re-read has not reached
    // this render yet.
    const latestDraftRef = useRef<ReviewDraft | null>(draft)

    const dirtyRef = useRef(false)
    const baseRevisionRef = useRef<number | null>(null)
    // The stored summary and decision the form's unsaved edit started from:
    // what a newer revision must still hold for that edit to move onto it.
    const baseFormRef = useRef<Pick<ReviewDraft, "id" | "summary" | "decision"> | null>(null)
    const editRef = useRef(0)
    const savingRef = useRef(false)
    const pendingRef = useRef(false)
    const adoptedRef = useRef<string | null>(null)
    const latestRevisionRef = useRef<number | null>(draft?.revision ?? null)
    // One whole-list write at a time, in the order the reviewer asked for
    // them: a save, an item edit and a submission never interleave revisions.
    const queueRef = useRef<Promise<unknown>>(Promise.resolve())

    const runExclusive = <T,>(work: () => Promise<T>): Promise<T> => {
        const next = queueRef.current.then(work, work)
        queueRef.current = next.then(
            () => undefined,
            () => undefined,
        )
        return next
    }

    const adopt = (next: ReviewDraft) => {
        adoptedRef.current = `${next.id}:${next.revision}`
        latestRevisionRef.current = next.revision
        latestDraftRef.current = next
        summaryRef.current = next.summary
        setSummary(next.summary)
        decisionRef.current = next.decision
        setDecision(next.decision)
    }

    // Take up a draft that changed elsewhere — another window's edit, or this
    // composer's own save — unless the form holds an edit of its own. A
    // revision conflict is then decided when that edit is attempted, from the
    // authoritative draft the refusal carries.
    //
    // A newer revision that still holds the summary and decision the form's
    // edit started from conflicts with nothing the form holds: the service
    // moved an empty draft onto new commits, or another window changed only
    // the items, which every save carries from the latest draft. The edit
    // moves onto that revision, so saving it is no conflict and what was
    // typed is not replaced.
    useEffect(() => {
        latestDraftRef.current = draft
        if (!draft) { return }
        const key = `${draft.id}:${draft.revision}`
        if (adoptedRef.current === key) { return }
        adoptedRef.current = key
        if (dirtyRef.current) {
            const base = baseFormRef.current
            if (
                base !== null &&
                base.id === draft.id &&
                base.summary === draft.summary &&
                base.decision === draft.decision &&
                draft.revision > (baseRevisionRef.current ?? 0)
            ) {
                baseRevisionRef.current = draft.revision
                latestRevisionRef.current = draft.revision
            }
            return
        }
        latestRevisionRef.current = draft.revision
        summaryRef.current = draft.summary
        setSummary(draft.summary)
        decisionRef.current = draft.decision
        setDecision(draft.decision)
    }, [draft])

    // A placing choice names an item that another window may remove.
    useEffect(() => {
        if (!placing) { return }
        if (!draft?.items.some((item) => item.id === placing.itemId)) { setPlacing(null) }
    }, [draft, placing])

    const markEdited = () => {
        editRef.current += 1
        if (!dirtyRef.current) {
            dirtyRef.current = true
            baseRevisionRef.current =
                latestRevisionRef.current ?? stateRef.current?.draft?.revision ?? null
            baseFormRef.current = latestDraftRef.current
        }
        if (savingRef.current) { pendingRef.current = true }
    }

    const setSummaryValue = (value: string) => {
        setSummary(value)
        summaryRef.current = value
        markEdited()
    }

    const setDecisionValue = (next: ReviewDecision) => {
        setDecision(next)
        decisionRef.current = next
        markEdited()
    }

    /// The form now agrees with `updated` (no newer edit landed meanwhile), or
    /// a newer edit is rebased on the revision just stored.
    const finish = (updated: ReviewDraft, generation: number) => {
        latestDraftRef.current = updated
        if (editRef.current === generation) {
            dirtyRef.current = false
            baseRevisionRef.current = null
            adopt(updated)
            setNotice(null)
        } else {
            dirtyRef.current = true
            baseRevisionRef.current = updated.revision
            latestRevisionRef.current = updated.revision
            baseFormRef.current = updated
        }
    }

    /// A failed mutation: a revision conflict adopts the draft the service
    /// returned and re-reads the rest of the state; every other refusal keeps
    /// the form and words the reason.
    const fail = (err: unknown) => {
        const refusal = draftRefusal(err)
        if (!refusal) {
            setNotice({ text: `Couldn't save the draft — ${prettifyError(err)}`, failed: true })
            return
        }
        const current = conflictingDraft(refusal)
        if (current) {
            dirtyRef.current = false
            baseRevisionRef.current = null
            adopt(current)
            setNotice({
                text: "Another window changed this review. Its newer draft is shown; check it before submitting.",
                failed: true,
            })
            void resolveConflict(current)
            return
        }
        setNotice({ text: refusalText(refusal), failed: true })
        void reload()
    }

    /// Stores the form's current values. Creates the draft when there is none,
    /// so the first edit or an empty approval needs no separate "start" step.
    /// A conflict or failure answers null and leaves the form as it was.
    const persist = async (): Promise<ReviewDraft | null> => {
        const current = stateRef.current
        if (!current) { return null }
        const generation = editRef.current
        let stored = latestDraftRef.current ?? current.draft
        try {
            if (!stored) { stored = await createReviewDraft(reference) }
            latestDraftRef.current = stored
            const summaryValue = storedBody(summaryRef.current)
            const nextDecision = decisionRef.current
            if (stored.summary === summaryValue && stored.decision === nextDecision) {
                finish(stored, generation)
                await reload()
                return stored
            }
            const updated = await editReviewDraft(
                reference,
                baseRevisionRef.current ?? stored.revision,
                nextDecision,
                summaryValue === "" ? null : summaryValue,
                carried(stored.items),
            )
            finish(updated, generation)
            await reload()
            return updated
        } catch (err) {
            fail(err)
            return null
        }
    }

    /// Saves until no edit arrived while a save was in flight. A clean form
    /// with a draft is already saved.
    const saveNow = async (): Promise<ReviewDraft | null> => {
        if (!dirtyRef.current && latestDraftRef.current) { return latestDraftRef.current }
        savingRef.current = true
        setSaving(true)
        try {
            let saved: ReviewDraft | null = null
            do {
                pendingRef.current = false
                saved = await persist()
                if (saved === null) { break }
            } while (pendingRef.current)
            return saved
        } finally {
            savingRef.current = false
            setSaving(false)
        }
    }

    const save = () => runExclusive(saveNow)

    const answerConfirmation = (accept: boolean) => {
        const answer = answerRef.current
        if (!answer) {
            // No question is open. A decline during a submission withdraws
            // it, so its question never opens where nobody is looking.
            if (!accept && submittingRef.current) { declinedRef.current = true }
            return
        }
        answerRef.current = null
        answer(accept)
    }

    // A view that goes away with its question open declines it, so the queue
    // drains and the server drops the freeze rather than letting it lapse.
    useEffect(() => {
        unmountedRef.current = false
        return () => {
            unmountedRef.current = true
            const answer = answerRef.current
            answerRef.current = null
            answer?.(false)
        }
    }, [])

    /// The browser's confirmation, asked in the page: freeze `revision` on
    /// the server, show the words it answers and wait for the reviewer.
    /// Accepting submits exactly that freeze, whatever the form holds by
    /// then; declining drops it. The freeze's id never leaves this function.
    ///
    /// A submission withdrawn before its question could open, by an unmount
    /// or a decline, never asks: withdrawn during the save it freezes
    /// nothing, and withdrawn during the prepare it drops the freeze made.
    const confirmInPage = async (revision: number): Promise<ReviewConfirmationOutcome> => {
        const withdrawn = () => unmountedRef.current || declinedRef.current
        if (withdrawn()) { return "cancelled" }
        const request = await prepareReviewSubmission(reference, revision)
        const accepted = withdrawn()
            ? false
            : await new Promise<boolean>((resolve) => {
                  answerRef.current = resolve
                  setConfirmation({ text: request.text })
              })
        if (!accepted) {
            // A cancel that fails leaves a freeze that lapses by itself.
            await cancelReviewSubmission(request.id).catch(() => {})
            return "cancelled"
        }
        await confirmReviewSubmission(request.id)
        return "accepted"
    }

    /// Saves any pending form edit, then freezes exactly the stored
    /// revision: the desktop submits it at once, and a browser tab asks in
    /// the page first. A cancel there writes nothing. Resolves to whether the
    /// review ended submitted: acceptance only means the run began, and a run
    /// can stop paused, so the state read after it decides.
    const submit = (): Promise<boolean> => {
        if (submittingRef.current || actionBusyRef.current !== null) {
            return Promise.resolve(false)
        }
        const current = stateRef.current
        const eligibility = submitEligibility(
            current,
            decisionRef.current,
            summaryRef.current,
            current?.draft?.items.length ?? 0,
            unplacedCount(current?.draft?.items),
        )
        if (!eligibility.eligible) { return Promise.resolve(false) }
        declinedRef.current = false
        submittingRef.current = true
        setSubmitting(true)
        return runExclusive(async () => {
            try {
                let saved = await saveNow()
                if (!saved) { return false }
                // An edit that landed after the save loop closed is saved too,
                // so the frozen revision is the form the reviewer saw.
                while (dirtyRef.current) {
                    const next = await saveNow()
                    if (!next) { return false }
                    saved = next
                }
                const outcome = isTauri()
                    ? await submitReview(reference, saved.revision)
                    : await confirmInPage(saved.revision)
                if (outcome !== "accepted") { return false }
                setNotice(null)
                // A read started after this one, such as the one the run's
                // own notice starts, supersedes it and it answers null; that
                // read updates the view, and this asks the service once more
                // for the answer it supersedes.
                const after = (await reload()) ??
                    (await getReviewActionState(reference).catch(() => null))
                return after?.operation?.phase === "submitted"
            } catch (err) {
                fail(err)
                return false
            } finally {
                answerRef.current = null
                setConfirmation(null)
                submittingRef.current = false
                setSubmitting(false)
            }
        })
    }

    /// Writes one whole-list item mutation, creating the draft first when the
    /// reviewer has not started one. `build` reads the draft the service
    /// holds now and answers the complete list to store, or null to write
    /// nothing. A conflict adopts the authoritative draft; every other
    /// refusal is worded beside the item and in the composer.
    const mutateItems = (
        itemId: string | null,
        build: (stored: ReviewDraft) => DraftItemInput[] | null,
    ): Promise<boolean> =>
        runExclusive(async () => {
            setItemBusy(itemId ?? "new")
            setItemError(null)
            try {
                let stored = latestDraftRef.current ?? stateRef.current?.draft ?? null
                if (!stored) {
                    try {
                        stored = await createReviewDraft(reference)
                    } catch (err) {
                        fail(err)
                        return false
                    }
                    latestDraftRef.current = stored
                }
                const items = build(stored)
                if (items === null) { return false }
                const generation = editRef.current
                const summaryValue = storedBody(summaryRef.current)
                const updated = await editReviewDraft(
                    reference,
                    baseRevisionRef.current ?? stored.revision,
                    decisionRef.current,
                    summaryValue === "" ? null : summaryValue,
                    items,
                )
                finish(updated, generation)
                const next = await reload()
                if (
                    next?.draft &&
                    next.draft.id === latestDraftRef.current?.id &&
                    next.draft.revision >= (latestDraftRef.current?.revision ?? 0)
                ) {
                    latestDraftRef.current = next.draft
                }
                if (itemId !== null) {
                    setPlacing((current) => (current?.itemId === itemId ? null : current))
                }
                return true
            } catch (err) {
                const refusal = draftRefusal(err)
                setItemError({
                    itemId: itemId ?? "new",
                    text: refusal
                        ? refusalText(refusal)
                        : `Couldn't save the draft — ${prettifyError(err)}`,
                })
                fail(err)
                return false
            } finally {
                setItemBusy(null)
            }
        })

    const itemCount = draft?.items.length ?? 0
    const inlineCapability = state ? reviewCapability(state, "inlineComment") : null
    const replyCapability = state ? reviewCapability(state, "reply") : null
    const editable = state !== null && blocked === null
    const canInline = editable && inlineCapability?.available === true
    const canReply = editable && replyCapability?.available === true
    const atItemLimit = itemCount >= MAX_DRAFT_ITEMS

    // A blocked or closed draft offers no placing target; drop one a state
    // change made stale rather than leaving inert buttons in the diff.
    useEffect(() => {
        if (!editable) { setPlacing(null) }
    }, [editable])

    const addInline = (anchor: DraftAnchor, body: string): Promise<boolean> => {
        if (!canInline || atItemLimit || body.trim() === "" || bodyBytes(body) > MAX_BODY_BYTES) {
            return Promise.resolve(false)
        }
        return mutateItems("new", (stored) => [
            ...carried(stored.items),
            {
                kind: "newInline",
                body,
                path: anchor.path,
                side: anchor.side,
                line: anchor.line,
                ...(anchor.startLine ? { startLine: anchor.startLine } : {}),
            },
        ]).then((added) => {
            // Added, the open comment's text is the draft's now.
            if (added) { composingBody.current = "" }
            return added
        })
    }

    const addReply = (thread: ReviewThread, body: string): Promise<boolean> => {
        if (
            !canReply ||
            atItemLimit ||
            !thread.replyable ||
            body.trim() === "" ||
            bodyBytes(body) > MAX_BODY_BYTES
        ) {
            return Promise.resolve(false)
        }
        return mutateItems("new", (stored) => [
            ...carried(stored.items),
            { kind: "newReply", body, target: thread.id },
        ])
    }

    const editItem = (item: DraftItem, body: string): Promise<boolean> => {
        if (!editable || body === item.body) { return Promise.resolve(true) }
        if (body.trim() === "" || bodyBytes(body) > MAX_BODY_BYTES) { return Promise.resolve(false) }
        return mutateItems(item.id, (stored) => {
            if (!stored.items.some((current) => current.id === item.id)) { return null }
            return carried(
                stored.items.map((current) =>
                    current.id === item.id ? { ...current, body } : current,
                ),
            )
        })
    }

    const removeItem = (item: DraftItem): Promise<boolean> => {
        if (!editable) { return Promise.resolve(false) }
        return mutateItems(item.id, (stored) => {
            if (!stored.items.some((current) => current.id === item.id)) { return null }
            return carried(stored.items.filter((current) => current.id !== item.id))
        })
    }

    const moveInline = (
        item: PlacedInlineItem | UnplacedInlineItem,
        anchor: DraftAnchor,
    ): Promise<boolean> => {
        if (!editable) { return Promise.resolve(false) }
        return mutateItems(item.id, (stored) => {
            if (!stored.items.some((current) => current.id === item.id)) { return null }
            const placed: PlacedInlineItem = {
                kind: "placedInline",
                id: item.id,
                body: item.body,
                path: anchor.path,
                side: anchor.side,
                line: anchor.line,
            }
            return carried(
                stored.items.map((current) => (current.id === item.id ? placed : current)),
            )
        })
    }

    const moveReply = (
        item: PlacedReplyItem | UnplacedReplyItem,
        thread: ReviewThread,
    ): Promise<boolean> => {
        if (!editable || !thread.replyable) { return Promise.resolve(false) }
        return mutateItems(item.id, (stored) => {
            if (!stored.items.some((current) => current.id === item.id)) { return null }
            const placed: PlacedReplyItem = {
                kind: "placedReply",
                id: item.id,
                body: item.body,
                target: thread.id,
            }
            return carried(
                stored.items.map((current) => (current.id === item.id ? placed : current)),
            )
        })
    }

    /// Runs one explicit status action through the same queue as every draft
    /// write, so a recovery, start-over, resume or abandonment never interleaves
    /// with a save or item mutation. During a submission none runs, and none
    /// queues behind it: the revision being frozen, and the question about
    /// it, are about the draft and operation as they stand.
    const perform = (
        action: ReviewAction,
        work: () => Promise<boolean>,
    ): Promise<boolean> => {
        if (actionBusyRef.current !== null || submittingRef.current) {
            return Promise.resolve(false)
        }
        actionBusyRef.current = action
        setActionBusy(action)
        return runExclusive(work).finally(() => {
            actionBusyRef.current = null
            setActionBusy(null)
        })
    }

    /// Explicit stale recovery: save the form's exact prose first, then move the
    /// draft onto the cached detail's current commits. The service preserves the
    /// summary and every still-valid reply, and unplaces each inline comment;
    /// the adopted draft is what the composer and diff then show.
    const recover = (): Promise<boolean> =>
        perform("recover", async () => {
            const current = stateRef.current
            if (!current || !current.staleBasis) { return false }
            try {
                const saved = await saveNow()
                if (!saved) { return false }
                const recovered = await recoverReviewDraft(reference, saved.revision)
                dirtyRef.current = false
                baseRevisionRef.current = null
                pendingRef.current = false
                editRef.current += 1
                adopt(recovered)
                setPlacing(null)
                setItemError(null)
                setNotice(null)
                await reload()
                return true
            } catch (err) {
                fail(err)
                return false
            }
        })

    /// Explicit local Start over: a fresh empty draft under current state, with
    /// no old summary, item, decision or provider-effect state. Offered only
    /// while no operation is unfinished; nothing here sends a provider write.
    const startOver = (): Promise<boolean> =>
        perform("startOver", async () => {
            const current = stateRef.current
            if (!current) { return false }
            if (current.operation !== null && !isTerminalPhase(current.operation.phase)) {
                return false
            }
            try {
                const fresh = await startReviewDraftOver(reference)
                dirtyRef.current = false
                baseRevisionRef.current = null
                pendingRef.current = false
                editRef.current += 1
                adopt(fresh)
                setPlacing(null)
                setItemError(null)
                setNotice(null)
                await reload()
                return true
            } catch (err) {
                fail(err)
                return false
            }
        })

    /// Explicit Resume of the paused operation, skipping every confirmed step.
    /// An uncertain or failed first unresolved step, or a blocked state, keeps
    /// it unavailable here as it is at the service.
    const resume = (): Promise<boolean> =>
        perform("resume", async () => {
            const current = stateRef.current
            if (!current?.operation || current.blockedReason !== null) { return false }
            if (!resumeEligible(current.operation)) { return false }
            try {
                await resumeReviewOperation(reference)
                await reload()
                return true
            } catch (err) {
                fail(err)
                return false
            }
        })

    /// Explicit Abandon: always a local terminal transition, permitted even
    /// when the frozen operation's credential or actor no longer authorises a
    /// provider cleanup. The receipt keeps every confirmed or uncertain effect.
    const abandon = (): Promise<boolean> =>
        perform("abandon", async () => {
            const current = stateRef.current
            if (!current?.operation || current.operation.phase !== "paused") { return false }
            try {
                await abandonReviewOperation(reference)
                await reload()
                return true
            } catch (err) {
                fail(err)
                return false
            }
        })

    const beginPlacing = (next: DraftPlacing) => {
        if (!editable) { return }
        if (!draft?.items.some((item) => item.id === next.itemId)) { return }
        setItemError(null)
        setComposing(null)
        setPlacing(next)
    }

    /// Opens one line's new-comment editor, closing any other: one editor is
    /// open at a time, as one gutter action opened it. Opening the one already
    /// open keeps it as it is, and opening it again over another range (a
    /// drag ending on the line it is open on) only re-ranges it: the editor
    /// stays mounted, so its text stays too. Any other line starts empty, in
    /// an editor of its own, since it renders in that line's slot.
    const beginComposing = (anchor: DraftAnchor) => {
        if (!editable) { return }
        setItemError(null)
        if (composing !== null && sameLine(composing, anchor)) {
            if (!sameAnchor(composing, anchor)) { setComposing(anchor) }
            return
        }
        composingBody.current = ""
        setComposing(anchor)
    }

    /// Re-ranges the open editor in its own file, keeping its text.
    const rangeComposing = (anchor: DraftAnchor) => {
        if (!editable) { return }
        setComposing((current) =>
            current === null || current.path !== anchor.path || sameAnchor(current, anchor)
                ? current
                : anchor,
        )
    }

    const inlineReason =
        inlineCapability && !inlineCapability.available
            ? inlineCapability.reason || "not offered for this pull request"
            : null
    const replyReason =
        replyCapability && !replyCapability.available
            ? replyCapability.reason || "not offered for this pull request"
            : null

    return {
        state,
        error,
        reload,
        draft,
        summary,
        decision,
        setSummary: setSummaryValue,
        setDecision: setDecisionValue,
        saveForm: () => {
            if (dirtyRef.current) { void save() }
        },
        notice,
        saving,
        submitting,
        submit,
        confirmation,
        answerConfirmation,
        // The desktop's dialog is modal over its window, so its form needs
        // no lock and keeps its focus; a browser tab has only the page.
        formLocked: submitting && !isTauri(),
        editable,
        canInline,
        canReply,
        inlineUnavailable: inlineReason,
        replyUnavailable: replyReason,
        atItemLimit,
        placing,
        beginPlacing,
        cancelPlacing: () => setPlacing(null),
        composing,
        beginComposing,
        rangeComposing,
        composingBody,
        cancelComposing: () => {
            composingBody.current = ""
            setComposing(null)
        },
        itemBusy,
        itemError,
        addInline,
        addReply,
        editItem,
        removeItem,
        moveInline,
        moveReply,
        actionBusy,
        recover,
        startOver,
        resume,
        abandon,
    }
}
