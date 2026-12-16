/// A pull request's Updated badge (`spec-browser`: *Pull-Request Update
/// Badges*): "Updated" to the eye, the reason (`updateReason`) on hover and
/// to assistive technology. The tree's rows and the Dashboard's "Waiting on
/// you" card share it, so the two word one pull request's news alike.
export function PullRequestUpdateBadge({ reason }: { reason: string }) {
    return (
        <span className="row-pr-update" title={reason}>
            <span aria-hidden="true">Updated</span>
            <span className="sr-only">{reason}</span>
        </span>
    )
}
