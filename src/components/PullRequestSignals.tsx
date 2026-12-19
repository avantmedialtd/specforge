import {
    checksLabel,
    conversationsLabel,
    REVIEW_UNKNOWN,
    reviewCellCounts,
    reviewCellTitle,
} from "../pullRequestSnapshot"
import type { PullRequestSummary, ReviewSummary } from "../types"
import { CommentIcon } from "./icons"

// A pull request's markers and signal cells, as its row in the workspace tree
// shows them. The pull-request view's header repeats them from these same
// components, so the header and the row cannot treat one signal two ways
// (`pull-request-viewer`: *The header carries the row's signals*). The words
// are `pullRequestSnapshot.ts`'s.

/// A pull request's draft and conflict markers. Phrasing content only.
export function PullRequestMarkers({ pr }: { pr: PullRequestSummary }) {
    return (
        <>
            {pr.draft && <span className="pull-request-draft">Draft</span>}
            {pr.conflicting && (
                <span className="pull-request-conflict" title="Merge conflicts">
                    Conflicts
                </span>
            )}
        </>
    )
}

/// The review cell: each count that is not zero, its glyph set apart from its
/// number. No reviews renders nothing; an absent summary renders "unknown".
function ReviewCell({ review }: { review: ReviewSummary | null }) {
    const title = reviewCellTitle(review)
    if (!review) {
        return (
            <span
                className="pull-request-review pull-request-review--unknown"
                title={title}
                aria-label={title}
            >
                {REVIEW_UNKNOWN}
            </span>
        )
    }
    const counts = reviewCellCounts(review)
    if (counts.length === 0) { return null }
    return (
        <span className="pull-request-review" title={title} aria-label={title}>
            {counts.map(({ kind, glyph, count }) => (
                <span key={kind} className="pull-request-review-count">
                    <span aria-hidden="true">{glyph}</span>
                    {count}
                </span>
            ))}
        </span>
    )
}

/// A pull request's signal cells: the review cell, the checks indicator, and the
/// open-task or unresolved-conversation count when it is not zero. A value a
/// provider cannot know renders nothing. Phrasing content only.
///
/// The checks indicator is loudest where it asks for something: failing checks
/// are the word in the warn ink, pending ones the word in the ink around it,
/// and passing ones a quiet dot. No two states differ by colour alone.
export function PullRequestSignalCells({ pr }: { pr: PullRequestSummary }) {
    return (
        <>
            <ReviewCell review={pr.review} />
            {pr.checks && (
                <span
                    className={`pull-request-checks pull-request-checks--${pr.checks}`}
                    title={checksLabel(pr.checks)}
                    aria-label={checksLabel(pr.checks)}
                    role="img"
                >
                    {pr.checks === "pending" && "Pending"}
                    {pr.checks === "failing" && "Failing"}
                </span>
            )}
            {pr.openTasks > 0 && (
                <span
                    className="pull-request-tasks"
                    title={`${pr.openTasks} open task${pr.openTasks === 1 ? "" : "s"}`}
                >
                    <span aria-hidden="true">☐</span>
                    {pr.openTasks}
                </span>
            )}
            {pr.unresolvedThreads > 0 && (
                <span
                    className="pull-request-conversations"
                    title={conversationsLabel(pr.unresolvedThreads)}
                    aria-label={conversationsLabel(pr.unresolvedThreads)}
                >
                    <CommentIcon width={11} height={11} />
                    {pr.unresolvedThreads}
                </span>
            )}
        </>
    )
}
