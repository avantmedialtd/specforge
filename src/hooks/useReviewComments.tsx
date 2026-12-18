import { createContext, useCallback, useContext, useMemo, useRef, useState } from "react"
import type { PullRequestOps } from "../components/PullRequestStateActions"
import { bodyBytes, capabilityAvailable, MAX_BODY_BYTES } from "../reviewActions"
import type { DiffSide, ReviewActionState, ReviewThread } from "../types"

// `pull-request-actions`: *Review Comments Post at Once*. What the diff's
// line and thread affordances share: whether a comment or a reply is offered,
// the one new-comment editor open in the diff, and the two calls that post.
// Nothing is kept: a comment is sent when the reviewer says so, through the
// view's one action runner, and what shows afterwards is the provider's.

/// One line, or a range ending on it, a comment names.
export interface CommentAnchor {
    path: string
    side: DiffSide
    line: number
    /// A range's first line on the same side; absent or null for one line.
    startLine?: number | null
}

/// The runner key of the one new comment on lines of the diff.
export const NEW_COMMENT_KEY = "comment:new"

/// The runner key of a reply to `thread`.
export function replyKey(threadId: string): string {
    return `reply:${threadId}`
}

export interface ReviewComments {
    canInline: boolean
    canReply: boolean
    /// The one line whose new-comment editor is open, if any, with the
    /// range it covers: a line's gutter action opens it (a drag across lines
    /// opens it over them), the line's slot renders it, and the diff
    /// highlights its lines.
    composing: CommentAnchor | null
    /// Opens a new comment on `anchor`, empty, closing any other.
    beginComposing: (anchor: CommentAnchor) => void
    /// Moves the open comment to `anchor` in the same file, keeping what has
    /// been typed: a shift-click or the start-line choice changes its range,
    /// and the comment sits on the range's last line. Does nothing while no
    /// comment is open in that file.
    rangeComposing: (anchor: CommentAnchor) => void
    /// The open comment's text as typed, so it survives the comment moving to
    /// another line's slot. The editor writes it on every keystroke without a
    /// render; opening, posting or cancelling a comment empties it.
    composingBody: { current: string }
    cancelComposing: () => void
    /// Whether any action of this pull request is in flight: one is sent at
    /// a time.
    busy: boolean
    /// Why the control `key` last failed, or null.
    errorFor: (key: string) => string | null
    /// Posts a comment on `anchor`; resolves true once the provider holds it.
    addInline: (anchor: CommentAnchor, body: string) => Promise<boolean>
    /// Posts a reply to `thread`; resolves true once the provider holds it.
    addReply: (thread: ReviewThread, body: string) => Promise<boolean>
}

export const ReviewCommentsContext = createContext<ReviewComments | null>(null)

/// The enclosing pull-request view's comment controls, or null outside one.
/// Controls read this and render nothing without it.
export function useReviewCommentsContext(): ReviewComments | null {
    return useContext(ReviewCommentsContext)
}

/// Whether two anchors name the same line, whatever their ranges.
function sameLine(a: CommentAnchor, b: CommentAnchor): boolean {
    return a.path === b.path && a.side === b.side && a.line === b.line
}

/// Whether two anchors name the same line and range.
function sameAnchor(a: CommentAnchor, b: CommentAnchor): boolean {
    return sameLine(a, b) && (a.startLine ?? null) === (b.startLine ?? null)
}

/// Whether `body` is something to send: not blank, and within the bound.
export function sendable(body: string): boolean {
    return body.trim() !== "" && bodyBytes(body) <= MAX_BODY_BYTES
}

/// One pull request's comment controls over its action state and runner.
export function useReviewComments(state: ReviewActionState | null, ops: PullRequestOps): ReviewComments {
    const canInline = capabilityAvailable(state, "inlineComment")
    const canReply = capabilityAvailable(state, "reply")
    const [open, setOpen] = useState<CommentAnchor | null>(null)
    const composingBody = useRef("")
    // A state that stops offering comments closes the open editor's slot:
    // the line's affordance is gone, so nothing would render it.
    const composing = canInline ? open : null

    /// Opens one line's new-comment editor, closing any other: one editor is
    /// open at a time, as one gutter action opened it. Opening the one already
    /// open keeps it as it is, and opening it again over another range (a
    /// drag ending on the line it is open on) only re-ranges it: the editor
    /// stays mounted, so its text stays too. Any other line starts empty, in
    /// an editor of its own, since it renders in that line's slot.
    const beginComposing = useCallback((anchor: CommentAnchor) => {
        setOpen((current) => {
            if (current !== null && sameLine(current, anchor)) {
                return sameAnchor(current, anchor) ? current : anchor
            }
            composingBody.current = ""
            return anchor
        })
    }, [])

    /// Re-ranges the open editor in its own file, keeping its text.
    const rangeComposing = useCallback((anchor: CommentAnchor) => {
        setOpen((current) =>
            current === null || current.path !== anchor.path || sameAnchor(current, anchor)
                ? current
                : anchor,
        )
    }, [])

    const cancelComposing = useCallback(() => {
        composingBody.current = ""
        setOpen(null)
    }, [])

    const { run, busy: running, failure } = ops
    const addInline = useCallback(async (anchor: CommentAnchor, body: string) => {
        if (!canInline || !sendable(body)) { return false }
        const posted = await run(NEW_COMMENT_KEY, {
            kind: "addInlineComment",
            path: anchor.path,
            side: anchor.side,
            line: anchor.line,
            ...(anchor.startLine ? { startLine: anchor.startLine } : {}),
            body,
        })
        // Posted, the open comment's text is the provider's now.
        if (posted) { composingBody.current = "" }
        return posted
    }, [canInline, run])

    const addReply = useCallback(async (thread: ReviewThread, body: string) => {
        if (!canReply || !thread.replyable || !sendable(body)) { return false }
        return run(replyKey(thread.id), { kind: "replyToThread", threadId: thread.id, body })
    }, [canReply, run])

    const busy = running !== null
    const errorFor = useCallback(
        (key: string) => failure?.key === key ? failure.text : null,
        [failure],
    )
    return useMemo(
        () => ({
            canInline, canReply, composing, beginComposing, rangeComposing, composingBody,
            cancelComposing, busy, errorFor, addInline, addReply,
        }),
        [canInline, canReply, composing, beginComposing, rangeComposing, cancelComposing, busy,
            errorFor, addInline, addReply],
    )
}
