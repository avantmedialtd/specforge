import { useContext, useEffect, useId, useLayoutEffect, useMemo, useRef, useState, type RefObject } from "react"
import { appendParagraph, quoteReply, repliesThread } from "../pullRequestActions"
import { isReviewEvent } from "../pullRequestView"
import { bodyBytes, MAX_BODY_BYTES, nearByteLimit } from "../reviewActions"
import type { ConversationEntry, PullRequestAction, PullRequestReference } from "../types"
import { CommentBlock, ReviewEvent } from "./PullRequestComment"
import { PullRequestOpsContext, type PullRequestOps } from "./PullRequestStateActions"

/// The key a new conversation comment's post runs under.
const NEW_COMMENT = "comment:new"

/// Discussion's general conversation, newest submission first — a review
/// submitted without a body as one line (`ReviewEvent`) — with the
/// conversation comment actions while they are available
/// (`pr-review-workspace`: *The Conversation Takes Comments*): a comment box
/// after the last entry, and Reply, Edit and Delete on each comment as it
/// allows. Every action is immediate (`pull-request-actions`: *Conversation
/// Comment Actions*); the view reads the pull request again after each.
export function PullRequestConversation({
    entries,
    reference,
}: {
    entries: readonly ConversationEntry[]
    reference: PullRequestReference
}) {
    const context = useContext(PullRequestOpsContext)
    const ops = context?.available ? context : null
    // The shared detail stays oldest first, in submission order.
    const newestFirst = useMemo(
        () => [...entries].sort((a, b) => b.comment.postedAtUnix - a.comment.postedAtUnix),
        [entries],
    )
    const [draft, setDraft] = useState("")
    const box = useRef<HTMLTextAreaElement>(null)
    // A quote lands after the render that holds it, so focus and the caret
    // follow the text rather than the text as it was.
    const [quoted, setQuoted] = useState(0)
    useEffect(() => {
        if (quoted === 0 || !box.current) { return }
        box.current.focus()
        box.current.setSelectionRange(box.current.value.length, box.current.value.length)
    }, [quoted])
    const quote = (entry: ConversationEntry) => {
        setDraft((current) => appendParagraph(current, quoteReply(entry.comment.author, entry.comment.body)))
        setQuoted((count) => count + 1)
    }
    return (
        <section className="pull-request-view-section pull-request-conversation">
            <h2 className="pull-request-view-heading">
                Conversation
                {entries.length > 0 && <>
                    {" "}<span className="pr-section-count">{entries.length}</span>
                </>}
            </h2>
            {entries.length === 0 && <p className="pull-request-view-empty">No conversation yet.</p>}
            <ol className="pull-request-view-entries pr-timeline">
                {newestFirst.map((entry) => (
                    <li key={entry.comment.id}>
                        {entry.review !== null && isReviewEvent(entry)
                            ? <ReviewEvent comment={entry.comment} review={entry.review} />
                            : <ConversationComment entry={entry} reference={reference} ops={ops} onQuote={quote} />}
                    </li>
                ))}
            </ol>
            {ops && (
                <CommentEditor
                    ops={ops}
                    runKey={NEW_COMMENT}
                    label="Add a comment"
                    submitLabel="Comment"
                    value={draft}
                    onChange={setDraft}
                    textarea={box}
                    onSubmit={async (body) => {
                        if (await ops.run(NEW_COMMENT, { kind: "addComment", body })) { setDraft("") }
                    }}
                />
            )}
        </section>
    )
}

type Mode = "read" | "reply" | "edit" | "delete"

/// One conversation entry and, while the actions are available, its
/// controls after its body. Reply threads a box under it on BitBucket and
/// quotes it into the comment box on GitHub; Edit replaces the body with an
/// editor; Delete asks in place, focus on Cancel. A comment that carries a
/// resolution offers Resolve or Unresolve, and starts folded to its heading
/// while resolved, as bitbucket.org shows it (`pr-review-workspace`: *The
/// Conversation Resolves General Comments*).
function ConversationComment({
    entry,
    reference,
    ops,
    onQuote,
}: {
    entry: ConversationEntry
    reference: PullRequestReference
    ops: PullRequestOps | null
    onQuote: (entry: ConversationEntry) => void
}) {
    const { comment } = entry
    const [mode, setMode] = useState<Mode>("read")
    const [text, setText] = useState("")
    const keys = {
        reply: `reply:${comment.id}`,
        edit: `edit:${comment.id}`,
        delete: `delete:${comment.id}`,
        resolve: `resolve:${comment.id}`,
    }
    const busy = ops !== null && ops.busy !== null
    const resolved = entry.resolved === true
    const [fold, setFold] = useState({ resolved, shown: false })
    let shown = fold.shown
    if (fold.resolved !== resolved) {
        // React's adjust-on-prop-change: a read that changes the resolution
        // starts the fold over, so resolving folds and unresolving opens.
        shown = false
        setFold({ resolved, shown })
    }
    const folded = resolved && !shown
    // Resolving removes the control that had focus; it moves to Show comment.
    const toggle = useRef<HTMLButtonElement>(null)
    const resolving = useRef(false)
    useLayoutEffect(() => {
        if (folded && resolving.current) { toggle.current?.focus() }
        if (folded) { resolving.current = false }
    }, [folded])
    const resolveLabel = resolved ? "Unresolve" : "Resolve"
    const status = resolved && <>
        <span className="pull-request-comment-resolved">Resolved</span>
        <button ref={toggle} type="button" className="pr-thread-toggle" aria-expanded={!folded}
            onClick={() => setFold({ resolved, shown: folded })}>
            {folded ? "Show comment" : "Hide comment"}
        </button>
    </>
    const run = async (key: string, action: PullRequestAction) => {
        if (ops && await ops.run(key, action)) { setMode("read") }
    }
    const open = (next: Mode, initial = "") => { setText(initial); setMode(next) }
    const body = ops !== null && mode === "edit" ? (
        <CommentEditor
            ops={ops}
            runKey={keys.edit}
            label="Edit comment"
            submitLabel="Save"
            value={text}
            onChange={setText}
            focusOnOpen
            onCancel={() => setMode("read")}
            onSubmit={(next) => run(keys.edit, { kind: "editComment", commentId: comment.id, body: next })}
        />
    ) : undefined
    return (
        <CommentBlock comment={comment} review={entry.review} reference={reference} body={body}
            status={status} folded={folded}>
            {ops && !comment.deleted && mode === "read" && (
                <div className="pull-request-comment-actions">
                    <button type="button" className="pull-request-view-action" disabled={busy}
                        onClick={() => repliesThread(reference.provider) ? open("reply") : onQuote(entry)}>
                        Reply
                    </button>
                    {comment.viewerCanEdit && (
                        <button type="button" className="pull-request-view-action" disabled={busy}
                            onClick={() => open("edit", comment.body)}>
                            Edit
                        </button>
                    )}
                    {comment.viewerCanDelete && (
                        <button type="button" className="pull-request-view-action" disabled={busy}
                            onClick={() => setMode("delete")}>
                            Delete
                        </button>
                    )}
                    {entry.resolved !== null && (
                        <button type="button" className="pull-request-view-action" disabled={busy}
                            aria-busy={ops.busy === keys.resolve || undefined}
                            onClick={() => {
                                resolving.current = !resolved
                                void ops.run(keys.resolve, resolved
                                    ? { kind: "unresolveThread", threadId: comment.id }
                                    : { kind: "resolveThread", threadId: comment.id })
                            }}>
                            {ops.busy === keys.resolve ? "Working…" : resolveLabel}
                        </button>
                    )}
                </div>
            )}
            {ops && mode === "delete" && (
                <DeleteConfirmation
                    busy={ops.busy === keys.delete}
                    disabled={busy}
                    onDelete={() => void run(keys.delete, { kind: "deleteComment", commentId: comment.id })}
                    onCancel={() => setMode("read")}
                />
            )}
            {ops && mode === "reply" && (
                <div className="pull-request-comment-reply">
                    <CommentEditor
                        ops={ops}
                        runKey={keys.reply}
                        label={`Reply to ${comment.author ?? "a deleted account"}`}
                        submitLabel="Reply"
                        value={text}
                        onChange={setText}
                        focusOnOpen
                        onCancel={() => setMode("read")}
                        onSubmit={(next) => run(keys.reply,
                            { kind: "addComment", body: next, replyTo: comment.id })}
                    />
                </div>
            )}
            {ops && <Failure ops={ops} keys={[keys.delete, keys.resolve]} />}
        </CommentBlock>
    )
}

/// Delete's question in place: Delete and Cancel, focus on Cancel, the safe
/// answer, as Start over's question does; nothing is sent until Delete.
function DeleteConfirmation({ busy, disabled, onDelete, onCancel }: {
    busy: boolean
    disabled: boolean
    onDelete: () => void
    onCancel: () => void
}) {
    const id = useId()
    const cancel = useRef<HTMLButtonElement>(null)
    useEffect(() => { cancel.current?.focus() }, [])
    return (
        <div className="pull-request-comment-confirm" role="group" aria-labelledby={id}>
            <span id={id}>Delete this comment?</span>
            <button type="button" className="pull-request-view-action"
                disabled={disabled} aria-busy={busy || undefined} onClick={onDelete}>
                {busy ? "Deleting…" : "Delete"}
            </button>
            <button ref={cancel} type="button" className="pull-request-view-action" onClick={onCancel}>
                Cancel
            </button>
        </div>
    )
}

/// One body editor for a new comment, a reply or an edit: its byte count
/// from 90% of the 30 KiB limit, refusal of an empty or oversized body
/// before anything is asked, ⌘/Ctrl-Enter to send, and the refusal of its
/// own run beside it. The text is the caller's, so a failed post keeps it.
function CommentEditor({
    ops,
    runKey,
    label,
    submitLabel,
    value,
    onChange,
    onSubmit,
    onCancel,
    focusOnOpen = false,
    textarea,
}: {
    ops: PullRequestOps
    runKey: string
    label: string
    submitLabel: string
    value: string
    onChange: (value: string) => void
    onSubmit: (body: string) => Promise<void>
    onCancel?: () => void
    focusOnOpen?: boolean
    textarea?: RefObject<HTMLTextAreaElement | null>
}) {
    const own = useRef<HTMLTextAreaElement>(null)
    const field = textarea ?? own
    // An editor the reader just opened takes focus, once.
    const opening = useRef(focusOnOpen)
    useEffect(() => {
        if (opening.current) { field.current?.focus() }
        opening.current = false
    }, [field])
    const bytes = bodyBytes(value)
    const tooLarge = bytes > MAX_BODY_BYTES
    const empty = value.trim() === ""
    const working = ops.busy === runKey
    const submit = () => {
        if (empty || tooLarge || ops.busy !== null) { return }
        void onSubmit(value)
    }
    return (
        <div className="pull-request-comment-editor" role="group" aria-label={label}>
            <textarea
                ref={field}
                className="settings-text-input pull-request-composer-item-body"
                aria-label={label}
                placeholder={label}
                rows={3}
                value={value}
                onChange={(event) => onChange(event.currentTarget.value)}
                onKeyDown={(event) => {
                    if (event.key === "Enter" && (event.metaKey || event.ctrlKey)) {
                        event.preventDefault()
                        submit()
                    }
                }}
            />
            {(nearByteLimit(bytes) || tooLarge) && (
                <div className="pull-request-composer-item-meta">
                    <span className="pull-request-composer-count">{bytes} / {MAX_BODY_BYTES} bytes</span>
                    {tooLarge && (
                        <span className="pull-request-composer-item-error" role="alert">
                            A comment can be at most 30 KiB.
                        </span>
                    )}
                </div>
            )}
            <div className="pull-request-composer-item-actions">
                <button type="button" className="pull-request-view-action"
                    disabled={empty || tooLarge || ops.busy !== null} aria-busy={working || undefined}
                    onClick={submit}>
                    {working ? "Working…" : submitLabel}
                </button>
                {onCancel && (
                    <button type="button" className="pull-request-view-action" onClick={onCancel}>
                        Cancel
                    </button>
                )}
            </div>
            <Failure ops={ops} keys={[runKey]} />
        </div>
    )
}

function Failure({ ops, keys }: { ops: PullRequestOps; keys: readonly string[] }) {
    if (!ops.failure || !keys.includes(ops.failure.key)) { return null }
    return <p className="pull-request-action-failure" role="alert">{ops.failure.text}</p>
}
