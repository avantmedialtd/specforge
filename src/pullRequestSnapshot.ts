// A provider's pull-request snapshot as the frontend holds it, and the words
// every surface uses for what a snapshot or a row says: the provider messages,
// BitBucket's unavailable reasons, and the review, checks and conversation
// labels the tree's rows, the header chips and the pull-request view share.
//
// Pure, and tested in `pullRequestSnapshot.test.ts`, for the reason
// `pullRequestLinks.ts` gives: JSX is not exercised by `bun test` and a
// frontend-only diff skips the mutation gate, so these tests are the only
// coverage the wording and the routing get.

import type { UnlistenFn } from "@tauri-apps/api/event"
import {
    getBitbucketPullRequests,
    getGithubPullRequests,
    onBitbucketPullRequestsUpdated,
    onGithubPullRequestsUpdated,
} from "./api"
import type {
    BitbucketPullRequestsState,
    ChecksState,
    GithubPullRequestsState,
    PullRequestProvider,
    ReviewSummary,
    UnavailableReason,
} from "./types"

/// A provider's snapshot, tagged with the provider it came from, so every
/// function that reads one narrows on one discriminant.
export type PullRequestSnapshot =
    | { provider: "bitbucket"; snapshot: BitbucketPullRequestsState }
    | { provider: "github"; snapshot: GithubPullRequestsState }

interface SnapshotSource {
    fetch: () => Promise<PullRequestSnapshot>
    onUpdated: (handler: () => void) => Promise<UnlistenFn>
}

/// Which getter and which update event each provider's snapshot uses: the
/// routing behind "a GitHub refresh does not make the BitBucket snapshot
/// re-read". Exported so a test pins it: swapping two entries would pass every
/// rendering check while each provider re-read on the other's event.
export const SNAPSHOT_SOURCES: Record<PullRequestProvider, SnapshotSource> = {
    bitbucket: {
        fetch: () =>
            getBitbucketPullRequests().then((snapshot) => ({
                provider: "bitbucket" as const,
                snapshot,
            })),
        onUpdated: onBitbucketPullRequestsUpdated,
    },
    github: {
        fetch: () =>
            getGithubPullRequests().then((snapshot) => ({
                provider: "github" as const,
                snapshot,
            })),
        onUpdated: onGithubPullRequestsUpdated,
    },
}

/// The one quiet line each provider shows while it has no list to show. The
/// unauthenticated one points at Settings, where the credential is entered.
export const PROVIDER_MESSAGES: Record<
    PullRequestProvider,
    Record<"unauthenticated" | "unavailable", string>
> = {
    bitbucket: {
        unauthenticated: "Credentials need attention — check BitBucket in Settings.",
        unavailable: "BitBucket is unavailable right now.",
    },
    github: {
        unauthenticated: "Token needs attention — check GitHub in Settings.",
        unavailable: "GitHub is unavailable right now.",
    },
}

/// Why BitBucket is unavailable, in words that finish "BitBucket is
/// unavailable: …" (`bitbucket-pull-requests`: *Unavailable and Stale
/// Snapshots Carry a Reason*). An untrusted certificate points at the two
/// places a root CA can be added.
export function unavailableReasonText(reason: UnavailableReason): string {
    switch (reason.kind) {
        case "certificateUntrusted":
            return (
                "this machine does not trust the server's certificate. Add your " +
                "organisation's root CA to the system store or SSL_CERT_FILE."
            )
        case "tls":
            return "the secure connection could not be set up."
        case "dns":
            return "the host name api.bitbucket.org did not resolve."
        case "connect":
            return "the connection was refused, reset or unreachable."
        case "timeout":
            return "the request timed out."
        case "httpStatus":
            return `it answered HTTP ${reason.status}.`
        case "unexpectedResponse":
            return "its reply could not be read."
        case "rateLimited":
            return "too many requests, so SpecForge waits before asking again."
    }
}

/// How a root CA reaches the system store where most such machines need it:
/// the tooltip's hint beside an untrusted certificate.
export const CERTIFICATE_HINT =
    "On Linux and WSL, update-ca-certificates adds a root CA to the system " +
    "store; SSL_CERT_FILE can instead name a PEM file that holds it."

/// The wash a compact surface (a tree row, a chip) takes for a checks state,
/// in place of a build mark: the faint done green for passing checks, the faint
/// accent for pending ones. Neither asks for anything, so neither costs a mark;
/// failing checks keep the cross (`marksBuild`), and no checks state is plain.
export function checksWash(checks: ChecksState | null): "passing" | "pending" | null {
    return checks === "passing" || checks === "pending" ? checks : null
}

/// A checks state in words, for the mark's tooltip and accessible label.
export function checksLabel(checks: ChecksState): string {
    switch (checks) {
        case "passing":
            return "Checks passing"
        case "failing":
            return "Checks failing"
        case "pending":
            return "Checks pending"
    }
}

/// The unresolved-conversation count in words.
export function conversationsLabel(count: number): string {
    return `${count} unresolved conversation${count === 1 ? "" : "s"}`
}

/// One count of the review cell: its glyph and its number.
export interface ReviewCount {
    kind: "approvals" | "changesRequested" | "pending"
    glyph: string
    count: number
    label: string
}

/// Overview keeps all three counts, including zeros.
export function reviewCounts(review: ReviewSummary): ReviewCount[] {
    return [
        { kind: "approvals", glyph: "✓", count: review.approvals, label: "approved" },
        { kind: "changesRequested", glyph: "✗", count: review.changesRequested, label: "changes requested" },
        { kind: "pending", glyph: "○", count: review.pending, label: "pending" },
    ]
}

/// The review cell's counts: approvals, changes requested and pending
/// reviewers, always in that order, and only those that are not zero — three
/// zeros beside every unreviewed pull request are noise, and a count that is
/// absent reads as zero. No reviews at all is therefore an empty list and no
/// cell. An absent summary is not this: it is "unknown", which the cell shows
/// as `REVIEW_UNKNOWN` so that it does not read as "no activity".
export function reviewCellCounts(review: ReviewSummary): ReviewCount[] {
    return reviewCounts(review).filter((entry) => entry.count > 0)
}

/// What the review cell reads when the review summary is absent.
export const REVIEW_UNKNOWN = "?"

/// The review cell's tooltip and accessible label — the same three numbers in
/// words.
export function reviewCellTitle(review: ReviewSummary | null, format: "full" | "compact" = "full"): string {
    if (!review) { return "Review state unknown" }
    const counts = format === "compact" ? reviewCellCounts(review) : reviewCounts(review)
    return counts.map(({ count, label }) => `${count} ${label}`).join(" · ") || "No decisions yet"
}
