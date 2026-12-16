// The pull request the center pane shows, as its view has read it, for the
// rail beside it (`commit-graph`: *Commit-Graph Rail Pane*;
// `pull-request-viewer`: *Pull-Request Commit Reads*). The view publishes its
// detail's commits and the reader's last mark here, and the rail reads them,
// so the rail reads commits only for what the view rendered and never reads a
// pull request's detail of its own. The pull-request window publishes
// nothing: it has no rail.

import { useSyncExternalStore } from "react"
import { referenceKey } from "./pullRequestView"
import type { PullRequestReference } from "./types"

export interface ShownPullRequest {
    reference: PullRequestReference
    /// The commits of the detail the view rendered; null while it shows none,
    /// before its first answer and after one that dropped it.
    commits: { head: string; base: string } | null
    /// Why the view shows no detail, as its notice words it; null while it
    /// shows one, or has said nothing yet.
    notice: string | null
    /// The head commit at the reader's last mark, or null before any.
    lastMarkedHead: string | null
    /// The pull request's page on its provider, as the header opens it.
    page: { url: string; through: "snapshot" | "link" } | null
}

let shown: ShownPullRequest | null = null
const listeners = new Set<() => void>()

function same(a: ShownPullRequest | null, b: ShownPullRequest | null): boolean {
    if (a === null || b === null) { return a === b }
    return referenceKey(a.reference) === referenceKey(b.reference) &&
        a.commits?.head === b.commits?.head &&
        a.commits?.base === b.commits?.base &&
        a.notice === b.notice &&
        a.lastMarkedHead === b.lastMarkedHead &&
        a.page?.url === b.page?.url &&
        a.page?.through === b.page?.through
}

/// Publishes what the view shows, or null when it shows nothing. An equal
/// value keeps the held one, so its readers do not render again.
export function publishShownPullRequest(next: ShownPullRequest | null): void {
    if (same(shown, next)) { return }
    shown = next
    for (const listener of listeners) { listener() }
}

/// Withdraws `published` if it is still the one shown: a view that unmounts
/// after another has published leaves the other's in place.
export function withdrawShownPullRequest(published: ShownPullRequest): void {
    if (shown !== null && same(shown, published)) { publishShownPullRequest(null) }
}

export function shownPullRequest(): ShownPullRequest | null {
    return shown
}

function subscribe(listener: () => void): () => void {
    listeners.add(listener)
    return () => { listeners.delete(listener) }
}

/// The pull request the center pane shows, following it.
export function useShownPullRequest(): ShownPullRequest | null {
    return useSyncExternalStore(subscribe, shownPullRequest, shownPullRequest)
}
