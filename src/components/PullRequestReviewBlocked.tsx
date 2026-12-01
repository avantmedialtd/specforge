import { useReviewDraftEditorContext } from "../hooks/useReviewDraftEditor"
import { reviewBlockNotice } from "../reviewActions"

/// Why this pull request takes no comment or reply right now, above the
/// content the reviewer would comment on (`pull-request-actions`: *A Blocked
/// Review Says So Where the Reviewer Comments*). A blocked review removes
/// every line's comment action and every thread's reply, so the reason is
/// said here and not only inside the Finish-review sheet. A stale draft's
/// explicit recovery is offered in place; it is the same action the sheet
/// offers, and it never remaps an inline comment.
export function PullRequestReviewBlocked() {
    const editor = useReviewDraftEditorContext()
    const notice = reviewBlockNotice(editor?.state ?? null)
    if (!editor || !notice) { return null }
    const busy = editor.actionBusy !== null || editor.submitting
    return (
        <div className="pull-request-view-banner pull-request-view-banner--blocked" role="status">
            <span className="pull-request-view-banner-text">{notice.text}</span>
            {notice.recoverable && (
                <button
                    type="button"
                    className="pull-request-view-action"
                    disabled={busy}
                    title="Keeps the summary and every reply that is still valid. Each inline comment waits for you to choose a current line."
                    onClick={() => void editor.recover()}
                >
                    {editor.actionBusy === "recover"
                        ? "Recovering…"
                        : "Recover onto current commits"}
                </button>
            )}
        </div>
    )
}
