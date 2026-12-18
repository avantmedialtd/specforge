import { useReviewActions } from "../hooks/usePullRequestActions"
import { reviewBlockNotice } from "../reviewActions"

/// Why this pull request takes no comment or reply right now, above the
/// content the reviewer would comment on (`pull-request-actions`: *A Blocked
/// Review Says So Where the Reviewer Comments*). A blocked review removes
/// every line's comment action and every thread's reply, so the reason is
/// said here.
export function PullRequestReviewBlocked() {
    const notice = reviewBlockNotice(useReviewActions().state)
    if (!notice) { return null }
    return (
        <div className="pull-request-view-banner pull-request-view-banner--blocked" role="status">
            <span className="pull-request-view-banner-text">{notice}</span>
        </div>
    )
}
