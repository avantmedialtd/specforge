import {
    checksLabel,
    conversationsLabel,
    REVIEW_UNKNOWN,
    reviewCellCounts,
    reviewCellTitle,
} from "../pullRequestSnapshot"
import type { ChecksState, PullRequestSummary, ReviewSummary } from "../types"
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

/// The one-word form of a checks state, beside its mark where there is room.
const CHECKS_WORDS: Record<ChecksState, string> = {
    passing: "Passing",
    failing: "Failing",
    pending: "Pending",
}

/// Whether a compact surface (a tree row, a chip) draws the build mark for a
/// checks state. Passing checks draw none there: the surface takes the faint
/// done-green wash instead, so a mark is left for the builds that ask for
/// something or are still running. No checks state draws nothing at all.
export function marksBuild(checks: ChecksState | null): checks is "failing" | "pending" {
    return checks === "failing" || checks === "pending"
}

/// The build mark: one glyph per checks state, as the providers draw them: a
/// check for passing, a cross for failing, a ring around a dot for pending.
/// Each state has its own shape, so none is told from another by colour alone;
/// the ink reinforces it. `worded` adds the state's word after the glyph, where
/// the surface has room (the pull-request view's header). The tree and the
/// chip show the glyph alone, and only for failing and pending (`marksBuild`).
export function ChecksMark({
    checks,
    worded,
    decorative,
}: {
    checks: ChecksState
    worded?: boolean
    /// Inside a control that already names the state in its own label.
    decorative?: boolean
}) {
    const label = checksLabel(checks)
    return (
        <span
            className={`pull-request-checks pull-request-checks--${checks}`}
            title={decorative ? undefined : label}
            aria-label={decorative ? undefined : label}
            aria-hidden={decorative ? true : undefined}
            role={decorative ? undefined : "img"}
        >
            <svg
                className="pull-request-checks-glyph"
                viewBox="0 0 12 12"
                width={12}
                height={12}
                aria-hidden="true"
            >
                {checks === "passing" && <polyline points="2.5 6.5 5 9 9.5 3.5" />}
                {checks === "failing" && <path d="M3 3l6 6M9 3l-6 6" />}
                {checks === "pending" && (
                    <>
                        <circle cx="6" cy="6" r="4.25" />
                        <circle className="pull-request-checks-core" cx="6" cy="6" r="1.75" />
                    </>
                )}
            </svg>
            {worded && <span aria-hidden="true">{CHECKS_WORDS[checks]}</span>}
        </span>
    )
}

/// A pull request's signal cells: the review cell, the build mark, and the
/// open-task or unresolved-conversation count when it is not zero. A value a
/// provider cannot know renders nothing. Phrasing content only.
///
/// `checks` is `false` for a host that shows the build mark in a slot of its
/// own: the tree's rows, where it ends line 1 so the marks of a column of
/// rows sit on one edge.
export function PullRequestSignalCells({
    pr,
    checks = true,
}: {
    pr: PullRequestSummary
    checks?: boolean
}) {
    return (
        <>
            <ReviewCell review={pr.review} />
            {checks && pr.checks && <ChecksMark checks={pr.checks} worded />}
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
