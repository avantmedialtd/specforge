import type { CSSProperties, ReactNode } from "react"
import {
    authorHue,
    authorInitials,
    commentExcerpt,
    minimisedText,
    reviewEventWords,
    reviewStateLabel,
} from "../pullRequestView"
import type { PullRequestComment, PullRequestReference, ReviewState } from "../types"
import { EscapedText } from "./DiffView"
import { MarkdownView } from "./MarkdownView"
import { RelativeTime } from "./RelativeTime"

/// One comment or review summary: who, the review's state for a summary, when,
/// and its body as untrusted content. A comment GitHub reports as minimised is
/// collapsed behind its stated reason, as a conversation entry and as a thread
/// comment alike (`pull-request-viewer`: *A minimised comment stays collapsed*,
/// *A minimised thread comment stays collapsed*). `body`, when given, stands
/// in for the rendered body, as an editor does while the comment is edited;
/// `children` follow the body, as its controls do. The author's initials
/// stand beside it where a provider shows a picture, and a folded comment
/// keeps its first line in its heading, so the reader knows what it hides.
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
    /// Shows the heading alone, with the comment's first line: no body, no
    /// controls.
    folded?: boolean
    children?: ReactNode
}) {
    const excerpt = folded && !comment.deleted && comment.minimizedReason === null
        ? commentExcerpt(comment.body)
        : ""
    return (
        <article className={`pull-request-view-comment${folded ? " pull-request-view-comment--folded" : ""}`}>
            <span className="pr-comment-avatar" aria-hidden="true"
                style={{ "--avatar-hue": authorHue(comment.author) } as CSSProperties}>
                {authorInitials(comment.author)}
            </span>
            <div className="pr-comment-main">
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
                    {excerpt !== "" && (
                        <span className="pr-comment-excerpt"><EscapedText text={excerpt} /></span>
                    )}
                    <CommentTime comment={comment} />
                </div>
                {!folded && (body ?? <CommentBody comment={comment} reference={reference} />)}
                {!folded && children}
            </div>
        </article>
    )
}

function CommentTime({ comment }: { comment: PullRequestComment }) {
    if (comment.postedAtUnix <= 0) { return null }
    return (
        <span
            className="pull-request-view-comment-time"
            title={new Date(comment.postedAtUnix * 1000).toLocaleString()}
        >
            <RelativeTime unixSeconds={comment.postedAtUnix} />
        </span>
    )
}

/// A review submitted without a body, as one line in the conversation: the
/// reviewer, what they decided and when, with no card, no body and no Reply,
/// Edit or Delete (`pull-request-viewer`: *A bare approval names its
/// reviewer*). Its initials keep the conversation's rail.
export function ReviewEvent({ comment, review }: { comment: PullRequestComment; review: ReviewState }) {
    return (
        <article className="pull-request-view-comment pull-request-view-comment--folded pr-review-event">
            <span className="pr-comment-avatar" aria-hidden="true"
                style={{ "--avatar-hue": authorHue(comment.author) } as CSSProperties}>
                {authorInitials(comment.author)}
            </span>
            <div className="pr-comment-main">
                <div className="pull-request-view-comment-head">
                    <span className="pull-request-view-comment-author">
                        {comment.author ?? "Deleted account"}
                    </span>
                    <span className={`pr-review-event-decision pr-review-event-decision--${review}`}>
                        {reviewEventWords(review)}
                    </span>
                    <CommentTime comment={comment} />
                </div>
            </div>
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

