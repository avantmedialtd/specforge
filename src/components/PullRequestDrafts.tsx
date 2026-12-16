import { useMemo, useState, type ReactNode } from "react"
import { useDraftItemsEditorContext } from "../hooks/useReviewDraftEditor"
import { threadPlace } from "../pullRequestView"
import { bodyBytes, MAX_BODY_BYTES, nearByteLimit } from "../reviewActions"
import { SuggestionHost, useInSuggestionHost } from "../pullRequestMarkdown"
import { anchorLines, type DraftAnchors } from "../reviewAnchors"
import type {
    DiffFile,
    DiffSide,
    DraftItem,
    PlacedInlineItem,
    PlacedReplyItem,
    PullRequestReference,
    ReviewThread,
    UnplacedInlineItem,
    UnplacedReplyItem,
} from "../types"
import { MarkdownView } from "./MarkdownView"

// The reader's own draft items and the controls that write them, shared by
// the Files tab and the Discussion tab's thread index, both under the one
// draft editor the view provides (`pr-review-workspace`: *The Thread Index
// Acts as Files Does*).

/// A draft item's name where its host gives it no anchor of its own.
function draftItemLabel(item: DraftItem, place: string): string {
    if (item.kind === "unplacedInline") { return `Former comment on ${place}` }
    if (item.kind === "unplacedReply") { return `Former reply to thread ${item.target}` }
    if (item.kind === "placedReply") { return "Reply" }
    return place
}

/// The label of the control that starts placing a draft item.
function placeActionLabel(unplaced: boolean, kind: DraftItem["kind"]): string {
    if (!unplaced) { return "Move" }
    return kind === "unplacedReply" ? "Choose a replyable thread" : "Choose a current line"
}

/// One draft item's prose, anchor and controls. A placed item states the line,
/// range or thread it is on; an unplaced one states its former anchor and
/// offers the explicit conversion the stale-recovery rule requires.
export function DraftItemCard({
    item,
    reference,
    anchor,
    file,
}: {
    item: DraftItem
    reference: PullRequestReference
    anchor?: string
    /// The file a placed comment is on, as the diff shows it: a suggested
    /// change in the comment is shown against its lines. Without it, or for
    /// an unplaced comment, a suggestion shows its own lines alone; a reply
    /// keeps its thread's.
    file?: DiffFile
}) {
    const editor = useDraftItemsEditorContext()
    const [editing, setEditing] = useState(false)
    const inHost = useInSuggestionHost()
    const replaced = useMemo(
        () => item.kind === "placedInline"
            ? anchorLines(file, item.side, item.startLine ?? item.line, item.line)
            : null,
        [item, file],
    )
    if (!editor) { return null }
    // A reply inside its thread keeps the thread's lines; anything else is a
    // host of its own.
    const hosted = (body: ReactNode) =>
        isReplyItem(item) && inHost ? body : <SuggestionHost lines={replaced}>{body}</SuggestionHost>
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
            className="pull-request-view-draft-item"
            data-review-draft={item.id}
            tabIndex={-1}
            aria-label={label}
        >
            <div className="pull-request-view-draft-anchor">
                <span className={`pr-thread-state${unplaced ? " pr-thread-state--unplaced" : ""}`}>
                    Pending
                </span>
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
                hosted(<MarkdownView content={item.body} pullRequest={reference} pullRequestPublished={false} />)
            )}
            {!editing && editor.editable && (
                <div className="pull-request-comment-actions">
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
export function DraftItemEditor({
    label,
    initial = "",
    submitLabel,
    errorId,
    tools,
    onBodyChange,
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
    /// Told the body after every change, typed or appended.
    onBodyChange?: (body: string) => void
    onSubmit: (body: string) => Promise<boolean>
    onCancel: () => void
}) {
    const editor = useDraftItemsEditorContext()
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
                onChange={(event) => change(event.currentTarget.value)}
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

/// The reply affordance beside one thread, and the editor it opens. A reply is
/// offered only where the detail says the thread is replyable; while an
/// unplaced reply is choosing a target, each replyable thread offers "Place
/// reply here" instead.
export function ThreadReply({ thread }: { thread: ReviewThread }) {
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

export function isInlineItem(item: DraftItem): item is PlacedInlineItem | UnplacedInlineItem {
    return item.kind === "placedInline" || item.kind === "unplacedInline"
}

function isReplyItem(item: DraftItem): item is PlacedReplyItem | UnplacedReplyItem {
    return item.kind === "placedReply" || item.kind === "unplacedReply"
}

/// Draft replies no listed thread can hold: a reply whose former target is
/// gone, and a reply whose target thread is not in this detail, each with its
/// placement control. Files lists them after the files, Discussion after the
/// thread index.
export function ThreadlessReplyDrafts({
    anchors,
    reference,
}: {
    anchors: DraftAnchors
    reference: PullRequestReference
}) {
    const replies = anchors.unplacedReplies
    const orphans = anchors.orphanReplies
    return <>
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
                        anchor={`Reply to thread ${item.target}`}
                    />
                ))}
            </div>
        )}
    </>
}
