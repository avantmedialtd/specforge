import { pullRequestAddressFor } from "./pullRequestOpen"
import { referenceKey } from "./pullRequestView"
import type { PullRequestProvider, PullRequestSummary } from "./types"

/// A baseline belongs to the PR, not to a particular clone, branch or list.
export function updateKey(provider: PullRequestProvider, row: PullRequestSummary): string | null {
    const address = pullRequestAddressFor(provider, row)
    return address && referenceKey(address)
}

/// Only signals the tree actually reports. In particular updatedAtUnix can
/// change on a title edit and stay the same when a build finishes.
export function updateSignals(row: PullRequestSummary): string {
    const { review } = row
    const feedback = [
        review?.approvals ?? 0,
        review?.changesRequested ?? 0,
        review?.pending ?? 0,
        row.unresolvedThreads,
        row.openTasks,
    ]
    return `${row.checks ?? "none"}:${feedback.join(",")}`
}

export function updateReason(previous: string | undefined, row: PullRequestSummary): string | null {
    if (!previous) { return null }
    const [build, feedback] = updateSignals(row).split(":")
    const [lastBuild, lastFeedback] = previous.split(":")
    if (build !== lastBuild) {
        return feedback !== lastFeedback ? "Build and feedback updated" : "Build updated"
    }
    return feedback !== lastFeedback ? "Feedback updated" : null
}

export function readBaselines(raw: string | null): Map<string, string> {
    const result = new Map<string, string>()
    if (!raw) { return result }
    try {
        const entries: unknown = JSON.parse(raw)
        if (!Array.isArray(entries)) { return result }
        for (const entry of entries) {
            if (!Array.isArray(entry)) { continue }
            const [key, value] = entry
            if (typeof key === "string" && typeof value === "string" &&
                /^(none|passing|failing|pending):\d+(,\d+){4}$/.test(value)) {
                result.set(key, value)
            }
        }
    } catch {
        // Damaged view state starts quietly, just like a first visit.
    }
    return result
}
