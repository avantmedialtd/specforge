import { useLayoutEffect, useRef, useState } from "react"
import { createPortal } from "react-dom"
import { useReviewDraftEditorContext } from "../hooks/useReviewDraftEditor"
import { SuggestionChange, suggestionBlocks } from "../pullRequestMarkdown"
import { fileCounts, pendingItemsText, sheetProgressText } from "../pullRequestView"
import { anchorLines, fileAtPath, threadReplacedLines } from "../reviewAnchors"
import type { ReviewJump } from "../pullRequestWorkspace"
import { submittedReviewText } from "../reviewActions"
import type { DraftItem, PullRequestDetail, PullRequestReference, ReviewProgress } from "../types"
import { PullRequestReviewComposer } from "./PullRequestReviewComposer"
import { EscapedText } from "./DiffView"

/** Lives below the shared editor, so closing the sheet cannot discard edits. */
export function PullRequestReviewSheet({
    reference, detail, progress, onJump,
}: {
    reference: PullRequestReference
    detail: PullRequestDetail | null
    progress: ReviewProgress | null
    onJump: (jump: ReviewJump) => void
}) {
    const editor = useReviewDraftEditorContext()
    const [open, setOpen] = useState(false)
    // Set when a submission from the sheet closed it, until it opens again:
    // the closed sheet's control then announces the submitted review.
    const [submitted, setSubmitted] = useState(false)
    const trigger = useRef<HTMLButtonElement>(null)
    const dialog = useRef<HTMLDialogElement>(null)
    const jumpRef = useRef(false)
    useLayoutEffect(() => {
        if (!open) { return }
        const element = dialog.current
        const invoking = trigger.current
        element?.showModal()
        return () => {
            element?.close()
            if (!jumpRef.current) { invoking?.focus({ preventScroll: true }) }
            jumpRef.current = false
        }
    }, [open])
    if (!editor) { return null }
    const close = () => {
        // A confirmation the reviewer can no longer see is declined, never
        // left open behind a closed sheet.
        editor.answerConfirmation(false)
        editor.saveForm()
        setOpen(false)
    }
    // A submitted review closes the sheet as GitHub and BitBucket close
    // theirs. It saves nothing more: the submission saved the draft before
    // freezing it, and there is no question left to decline.
    const finish = () => {
        setSubmitted(true)
        setOpen(false)
    }
    const items = editor.draft?.items ?? []
    // Worded from the one count model every surface shares.
    const progressText = sheetProgressText(detail ? fileCounts(detail, progress) : null)
    const failed = editor.notice?.failed === true
    const operation = editor.state?.operation ?? null
    // Said only while the sheet is closed; open, the sheet says it itself.
    let announcement: string | null | undefined = null
    if (!open) {
        if (failed) {
            announcement = editor.notice?.text
        } else if (submitted && operation?.phase === "submitted") {
            announcement = submittedReviewText(operation)
        }
    }
    let saveNote = ""
    if (editor.saving) {
        saveNote = " · Saving…"
    } else if (failed) {
        saveNote = " · Save needs attention"
    }
    return <>
        <button type="button" className="pull-request-view-action pr-finish-review"
            ref={trigger} aria-haspopup="dialog" onClick={() => {
                setSubmitted(false)
                setOpen(true)
            }}
            onPointerDown={(event) => {
                event.preventDefault()
                event.currentTarget.focus({ preventScroll: true })
            }}
            title={failed ? editor.notice?.text : undefined}>
            {/* The count in a badge, read as "(n)". */}
            Finish review<span className="pr-finish-review-count">
                <span className="sr-only"> (</span>{items.length}<span className="sr-only">)</span>
            </span>{saveNote && <span className="pr-finish-review-note">{saveNote}</span>}
        </button>
        {/* Mounted throughout, so a message that appears in it is announced. */}
        <span className="sr-only" role="status">{announcement}</span>
        {open && createPortal(
            <dialog className="pr-review-sheet" ref={dialog} aria-labelledby="pr-review-sheet-title"
                onCancel={(event) => { event.preventDefault(); close() }}
                onKeyDown={(event) => {
                    if (event.key === "Escape") {
                        event.preventDefault()
                        event.stopPropagation()
                        close()
                    } else if (event.key === "Tab" && !event.ctrlKey && !event.metaKey && !event.altKey) {
                        const controls = Array.from(event.currentTarget.querySelectorAll<HTMLElement>(
                            'button:not([disabled]), input:not([disabled]), textarea:not([disabled]), select:not([disabled]), a[href], summary, [tabindex="0"]',
                        )).filter((element) => element.tabIndex >= 0 && element.getClientRects().length > 0)
                        const first = controls[0]
                        const last = controls[controls.length - 1]
                        if (event.shiftKey && document.activeElement === first) {
                            event.preventDefault()
                            last?.focus()
                        } else if (!event.shiftKey && document.activeElement === last) {
                            event.preventDefault()
                            first?.focus()
                        }
                    }
                }}>
                <div className="pr-section-toolbar">
                    <h2 id="pr-review-sheet-title">Finish review</h2>
                    <button type="button" className="pull-request-view-action" onClick={close}>Close</button>
                </div>
                <p className="pull-request-view-note">{progressText}</p>
                <h3 className="pull-request-view-heading">{pendingItemsText(items.length)}</h3>
                <ol className="pr-thread-index">
                    {items.map((item) => {
                        const path = "path" in item ? item.path :
                            detail?.threads.find((thread) => thread.id === item.target)?.path ?? ""
                        const unplaced = item.kind === "unplacedInline" || item.kind === "unplacedReply"
                        let kindLabel = "Comment"
                        if (unplaced) {
                            kindLabel = "Needs placement"
                        } else if (item.kind === "placedReply") {
                            kindLabel = "Reply"
                        }
                        // A suggested change shows as one, beneath the entry,
                        // rather than as its fence's text in the excerpt.
                        const { prose, suggestions } = suggestionBlocks(item.body)
                        const replaced = suggestions.length > 0 ? sheetReplacedLines(item, detail) : null
                        return <li key={item.id}>
                            <button type="button" className="pr-thread-jump" onClick={() => {
                                jumpRef.current = true
                                close()
                                onJump({ kind: "draft", id: item.id, path })
                            }}>
                                <span>{kindLabel}
                                    {path && <> · <EscapedText text={path} /></>}</span>
                                <span className="pr-thread-excerpt"><EscapedText text={prose.slice(0, 180)} /></span>
                                <span className="pr-thread-jump-label">{unplaced ? "Choose placement →" : "View in Files →"}</span>
                            </button>
                            {suggestions.map((lines, index) => (
                                <SuggestionChange key={index} added={lines} replaced={replaced} />
                            ))}
                        </li>
                    })}
                </ol>
                <PullRequestReviewComposer reference={reference} onSubmitted={finish} />
            </dialog>, document.body,
        )}
    </>
}

/// The lines a suggested change in a draft item would replace, as the Finish
/// review sheet shows it (`pull-request-viewer`: *Suggested Changes Render as
/// Changes*): a placed comment's lines, or the lines of the thread a placed
/// reply answers, from the detail's files; none for an unplaced item, a file
/// whose lines the detail does not hold, or no detail yet.
export function sheetReplacedLines(item: DraftItem, detail: PullRequestDetail | null): string[] | null {
    if (detail === null) { return null }
    if (item.kind === "placedInline") {
        return anchorLines(fileAtPath(detail.files, item.path), item.side, item.startLine ?? item.line, item.line)
    }
    if (item.kind === "placedReply") {
        const thread = detail.threads.find((candidate) => candidate.id === item.target)
        return thread ? threadReplacedLines(thread, fileAtPath(detail.files, thread.path), detail.reference.provider) : null
    }
    return null
}
