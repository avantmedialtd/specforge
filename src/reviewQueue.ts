// The Dashboard's "Recently updated" and "Waiting on you" cards.
//
// Built from the two pull-request snapshots `App` already holds, through the
// tree's own reading of them (`treePullRequests`). BitBucket keeps reviewers
// assigned after approval, so those rows can have news without needing review.
// Whether a provider is on comes from its enabled flag, not its snapshot: a
// snapshot reads `disabled` until its first poll lands, which is "checking",
// not "off". Pure, and tested in `reviewQueue.test.ts`, for the reason
// `pullRequestLinks.ts` gives: JSX is not exercised by `bun test` and a
// frontend-only diff skips the mutation gate.
//
// Only the updates list sorts across providers. The action groups keep
// snapshot order, GitHub's before BitBucket's.

import type { PullRequestSnapshot } from "./pullRequestSnapshot"
import {
    markUpdates,
    providerNotices,
    treePullRequests,
    type TreeNotice,
    type TreeNoticeKind,
    type TreePullRequest,
} from "./pullRequestTree"
import { PROVIDER_NAMES } from "./pullRequestView"
import type { PullRequestProviderFlags } from "./routing/resolve"
import type { PullRequestProvider } from "./types"

export type ReviewQueueGroupKind = "reviewRequested" | "changesRequested" | "failingChecks"

export interface ReviewQueueGroup {
    kind: ReviewQueueGroupKind
    heading: string
    pullRequests: TreePullRequest[]
}

/// What the card knows of one provider:
///
/// - `off`: its flag is not on (false, or not read yet); it contributes
///   nothing and says nothing;
/// - `checking`: on, with no list yet (its snapshot unread, or still the
///   `disabled` it starts as before its first poll);
/// - `signedOut`: its credential needs attention;
/// - `unavailable`: it could not be reached and kept no list;
/// - `listed`: its rows are on the card, perhaps kept from an earlier refresh
///   (`stale`) or missing some results (`partial`: GitHub withheld some, or
///   BitBucket skipped a workspace).
export type ProviderQueueState = "off" | "checking" | "signedOut" | "unavailable" | "listed"

export interface ProviderQueueStatus {
    provider: PullRequestProvider
    state: ProviderQueueState
    stale: boolean
    partial: boolean
}

/// One line the card says about a provider it could not list in full: the
/// tree's own notice (same words, same tooltip, the same way to Settings ›
/// Integrations), or the line of a provider still being checked.
export interface ProviderLine extends Omit<TreeNotice, "kind"> {
    kind: TreeNoticeKind | "checking"
}

/// The card: its groups in their fixed order (a group with no rows left
/// out), each provider's state, GitHub's first, the lines for the providers
/// not fully listed, and, with no rows, the quiet note or `null` when the
/// lines alone have something to say.
export interface ReviewQueue {
    updates: TreePullRequest[]
    groups: ReviewQueueGroup[]
    providers: ProviderQueueStatus[]
    lines: ProviderLine[]
    empty: string | null
}

export const REVIEW_QUEUE_TITLE = "Waiting on you"
export const NOTHING_WAITING = "Nothing waiting on you"

export const GROUP_HEADINGS: Record<ReviewQueueGroupKind, string> = {
    reviewRequested: "Review requested",
    changesRequested: "Changes requested",
    failingChecks: "Failing checks",
}

const GROUP_ORDER: ReviewQueueGroupKind[] = ["reviewRequested", "changesRequested", "failingChecks"]
const PROVIDER_ORDER: PullRequestProvider[] = ["github", "bitbucket"]

export function checkingText(provider: PullRequestProvider): string {
    return `Checking ${PROVIDER_NAMES[provider]}…`
}

/// "Nothing waiting on you on GitHub": the quiet note when only some of the
/// enabled providers could be listed, or listed in full.
export function nothingWaitingOn(providers: PullRequestProvider[]): string {
    return `${NOTHING_WAITING} on ${providers.map((provider) => PROVIDER_NAMES[provider]).join(" or ")}`
}

function providerStatus(
    provider: PullRequestProvider,
    flag: boolean | null,
    tagged: PullRequestSnapshot | null,
): ProviderQueueStatus {
    const status = (state: ProviderQueueState, stale = false, partial = false): ProviderQueueStatus => ({
        provider,
        state,
        stale,
        partial,
    })
    if (flag !== true) { return status("off") }
    if (!tagged) { return status("checking") }
    switch (tagged.snapshot.status) {
        case "disabled":
            return status("checking")
        case "unauthenticated":
            return status("signedOut")
        case "unavailable":
            return status("unavailable")
        case "ok":
            return status(
                "listed",
                tagged.snapshot.stale,
                tagged.provider === "github"
                    ? tagged.snapshot.withheld > 0
                    : tagged.snapshot.skippedWorkspaces.length > 0,
            )
    }
}

/// Which group an own pull request belongs to, if any: requested changes
/// first, so one that also fails its checks is listed once, there.
function ownGroup(pr: TreePullRequest): ReviewQueueGroupKind | null {
    if ((pr.row.review?.changesRequested ?? 0) > 0) { return "changesRequested" }
    if (pr.row.checks === "failing") { return "failingChecks" }
    return null
}

/// The card, or `null` when it is absent: while no provider's flag is on.
/// Flags not read yet show nothing either, rather than a card that is then
/// taken away; they come from settings and land at once. `seen` is the update
/// badges' baselines (`usePullRequestUpdates`): a row with news carries the
/// reason the tree's badge shows.
export function reviewQueue(
    flags: PullRequestProviderFlags,
    bitbucket: PullRequestSnapshot | null,
    github: PullRequestSnapshot | null,
    seen?: ReadonlyMap<string, string>,
): ReviewQueue | null {
    if (flags.github !== true && flags.bitbucket !== true) { return null }
    const snapshots: Record<PullRequestProvider, PullRequestSnapshot | null> = { github, bitbucket }
    const providers = PROVIDER_ORDER.map((provider) =>
        providerStatus(provider, flags[provider], snapshots[provider]),
    )
    const listed = providers.filter((p) => p.state === "listed").map((p) => p.provider)

    // GitHub's before BitBucket's, each in its snapshot's order; only a
    // listed provider's rows, so a provider switched off keeps none.
    const rows = listed.flatMap((provider) =>
        provider === "github" ? treePullRequests(null, github) : treePullRequests(bitbucket, null),
    )
    if (seen) { markUpdates(rows, seen) }
    // The snapshots list each PR once, before the tree places it under
    // potentially several clones. A timestamp orders news, never creates it.
    const updates = rows.filter((pr) => pr.update).sort((a, b) => b.row.updatedAtUnix - a.row.updatedAtUnix)
    const byGroup: Record<ReviewQueueGroupKind, TreePullRequest[]> = {
        reviewRequested: [],
        changesRequested: [],
        failingChecks: [],
    }
    for (const pr of rows) {
        if (pr.role === "reviewRequested" && pr.row.review?.viewerApproved) { continue }
        const kind = pr.role === "reviewRequested" ? "reviewRequested" : ownGroup(pr)
        if (kind) { byGroup[kind].push(pr) }
    }
    const groups = GROUP_ORDER.filter((kind) => byGroup[kind].length > 0).map((kind) => ({
        kind,
        heading: GROUP_HEADINGS[kind],
        pullRequests: byGroup[kind],
    }))

    const lines: ProviderLine[] = providers.flatMap((p): ProviderLine[] => {
        if (p.state === "off") { return [] }
        if (p.state === "checking") {
            return [
                {
                    key: `${p.provider}:checking`,
                    provider: p.provider,
                    kind: "checking",
                    text: checkingText(p.provider),
                    title: null,
                    opensSettings: false,
                },
            ]
        }
        return providerNotices(snapshots[p.provider])
    })

    const enabled = providers.filter((p) => p.state !== "off")
    const complete = enabled.every((p) => p.state === "listed" && !p.stale && !p.partial)
    let empty: string | null = null
    if (groups.length === 0) {
        if (complete) { empty = NOTHING_WAITING }
        else if (listed.length > 0) { empty = nothingWaitingOn(listed) }
    }
    return { updates, groups, providers, lines, empty }
}

/// A row's React key and `data-queue-key`: a number is unique within its
/// repository only.
export function queueRowKey(pr: TreePullRequest): string {
    return `${pr.provider}:${pr.row.repoFullName}#${pr.row.id}`
}
