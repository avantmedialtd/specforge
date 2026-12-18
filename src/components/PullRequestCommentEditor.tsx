import { useState, type ReactNode } from "react"
import { replyKey, useReviewCommentsContext } from "../hooks/useReviewComments"
import { threadPlace } from "../pullRequestView"
import { bodyBytes, MAX_BODY_BYTES, nearByteLimit } from "../reviewActions"
import type { ReviewThread } from "../types"

// The editors a reviewer writes a review comment in, shared by the Files tab
// and the Discussion tab's thread index, both under the one set of comment
// controls the view provides (`pr-review-workspace`: *The Thread Index Acts
// as Files Does*). What is written is posted at once.

/// The textarea one comment or reply is written in. It refuses an empty body
/// and one over 30 KiB before asking the provider, and words a refusal beside
/// the field, where what was typed stays for another try.
export function CommentEditor({
    label,
    initial = "",
    submitLabel,
    busy,
    error,
    tools,
    onBodyChange,
    onSubmit,
    onCancel,
}: {
    label: string
    initial?: string
    submitLabel: string
    /// Whether another action is in flight, so this one waits its turn.
    busy: boolean
    /// Why the last attempt failed, in words, or null.
    error: string | null
    /// Extra controls beside Cancel, handed a function that appends text to
    /// the body as a paragraph of its own.
    tools?: (append: (text: string) => void) => ReactNode
    /// Told the body after every change, typed or appended.
    onBodyChange?: (body: string) => void
    onSubmit: (body: string) => Promise<boolean>
    onCancel: () => void
}) {
    const [body, setBody] = useState(initial)
    const change = (next: string) => {
        setBody(next)
        onBodyChange?.(next)
    }
    const append = (text: string) =>
        change(body.trim() === "" ? text : `${body.replace(/\s+$/, "")}\n\n${text}`)
    const [working, setWorking] = useState(false)
    const bytes = bodyBytes(body)
    const tooLarge = bytes > MAX_BODY_BYTES
    const empty = body.trim() === ""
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
                readOnly={working}
                onChange={(event) => change(event.currentTarget.value)}
                onKeyDown={(event) => {
                    if (event.key === "Enter" && (event.metaKey || event.ctrlKey)) {
                        event.preventDefault()
                        void submit()
                    }
                }}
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
                    aria-busy={working || undefined}
                    onClick={() => void submit()}
                >
                    {working ? "Posting…" : submitLabel}
                </button>
                <button type="button" className="pull-request-view-action" disabled={working} onClick={onCancel}>
                    Cancel
                </button>
                {tools?.(append)}
            </div>
        </div>
    )
}

/// The reply affordance beside one thread, and the editor it opens. A reply is
/// offered only where the detail says the thread is replyable, and is posted
/// when the reviewer sends it.
export function ThreadReply({ thread }: { thread: ReviewThread }) {
    const comments = useReviewCommentsContext()
    const [open, setOpen] = useState(false)
    if (!comments || !comments.canReply || !thread.replyable) { return null }
    const label = `Reply to thread on ${thread.path}, ${threadPlace(thread)}`
    return (
        <div className="pull-request-composer-reply">
            {!open && (
                <button
                    type="button"
                    className="pull-request-view-action"
                    aria-label={label}
                    onClick={() => setOpen(true)}
                >
                    Reply
                </button>
            )}
            {open && (
                <CommentEditor
                    label={label}
                    submitLabel="Reply"
                    busy={comments.busy}
                    error={comments.errorFor(replyKey(thread.id))}
                    onSubmit={(body) => comments.addReply(thread, body)}
                    onCancel={() => setOpen(false)}
                />
            )}
        </div>
    )
}
