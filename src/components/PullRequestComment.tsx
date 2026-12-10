import type { ReactNode } from "react"
import { minimisedText, reviewStateLabel } from "../pullRequestView"
import type { PullRequestComment, PullRequestReference, ReviewState } from "../types"
import { MarkdownView } from "./MarkdownView"
import { RelativeTime } from "./RelativeTime"

/// One comment or review summary: who, the review's state for a summary, when,
/// and its body as untrusted content. A comment GitHub reports as minimised is
/// collapsed behind its stated reason, as a conversation entry and as a thread
/// comment alike (`pull-request-viewer`: *A minimised comment stays collapsed*,
/// *A minimised thread comment stays collapsed*). `body`, when given, stands
/// in for the rendered body, as an editor does while the comment is edited;
/// `children` follow the body, as its controls do.
export function CommentBlock({
    comment,
    review,
    reference,
    body,
    status,
    folded = false,
    children,
}: {
    comment: PullRequestComment
    review: ReviewState | null
    reference: PullRequestReference
    body?: ReactNode
    /// Follows the author and any review state in the heading.
    status?: ReactNode
    /// Shows the heading alone: no body, no controls.
    folded?: boolean
    children?: ReactNode
}) {
    return (
        <article className="pull-request-view-comment">
            <div className="pull-request-view-comment-head">
                <span className="pull-request-view-comment-author">
                    {comment.author ?? "Deleted account"}
                </span>
                {review && (
                    <span
                        className={`pull-request-view-review-state pull-request-view-review-state--${review}`}
                    >
                        {reviewStateLabel(review)}
                    </span>
                )}
                {status}
                {comment.postedAtUnix > 0 && (
                    <span
                        className="pull-request-view-comment-time"
                        title={new Date(comment.postedAtUnix * 1000).toLocaleString()}
                    >
                        <RelativeTime unixSeconds={comment.postedAtUnix} />
                    </span>
                )}
            </div>
            {!folded && (body ?? <CommentBody comment={comment} reference={reference} />)}
            {!folded && children}
        </article>
    )
}

function CommentBody({
    comment,
    reference,
}: {
    comment: PullRequestComment
    reference: PullRequestReference
}) {
    if (comment.deleted) {
        return <p className="pull-request-view-empty">This comment was deleted.</p>
    }
    const body = <MarkdownView content={comment.body} pullRequest={reference} />
    if (comment.minimizedReason === null) { return body }
    return (
        <details className="pull-request-view-minimised">
            <summary>{minimisedText(comment.minimizedReason)}</summary>
            {body}
        </details>
    )
}

