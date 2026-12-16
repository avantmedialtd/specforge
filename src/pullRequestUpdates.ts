import { pullRequestAddressFor } from "./pullRequestOpen"
import { referenceKey } from "./pullRequestView"
import type { PullRequestProvider, PullRequestSummary } from "./types"

/// A baseline belongs to the PR, not to a particular clone, branch or list.
export function updateKey(provider: PullRequestProvider, row: PullRequestSummary): string | null {
    const address = pullRequestAddressFor(provider, row)
    return address && referenceKey(address)
}

/// What a baseline holds, parsed. Every signal but the build may be unknown
/// (`null`): the head and both counts when the row carried none, or in a
/// baseline stored before they were compared, and the feedback, the head and
/// the counts when the reader's own view read them more recently than the
/// row (`acknowledgedBaseline`). An unknown signal is never compared, and the
/// next row fills it in quietly (`adoptBaseline`).
interface Signals {
    build: string
    feedback: string | null
    head: string | null
    commits: number | null
    comments: number | null
}

const BUILD_STATES = "none|passing|failing|pending"
/// `build:feedback`, as stored before commits and comments were compared,
/// optionally followed by `:head:commits:comments`; every part but the build
/// is empty when unknown. The storage key (`specforge.prSeen.v1`) is
/// unchanged, so a build from before these signals reads a value with the
/// suffix as damaged and seeds that pull request again, quietly: a downgrade
/// forgets news, never invents it.
const STORED = new RegExp(
    `^(${BUILD_STATES}):(\\d+(?:,\\d+){4})?(?::([0-9a-fA-F]*):(\\d*):(\\d*))?$`,
)

function signalsOf(row: PullRequestSummary): Signals {
    const { review } = row
    const feedback = [
        review?.approvals ?? 0,
        review?.changesRequested ?? 0,
        review?.pending ?? 0,
        row.unresolvedThreads,
        row.openTasks,
    ]
    return {
        build: row.checks ?? "none",
        feedback: feedback.join(","),
        // A head that is not a commit id would break the stored shape.
        head: row.headCommit !== null && /^[0-9a-f]+$/i.test(row.headCommit) ? row.headCommit : null,
        commits: count(row.commits),
        comments: count(row.comments),
    }
}

function count(value: number | null): number | null {
    return value !== null && Number.isSafeInteger(value) && value >= 0 ? value : null
}

function serialize(signals: Signals): string {
    const { build, feedback, head, commits, comments } = signals
    return `${build}:${feedback ?? ""}:${head ?? ""}:${commits ?? ""}:${comments ?? ""}`
}

function parse(value: string): Signals | null {
    const match = STORED.exec(value)
    if (!match) { return null }
    const number = (text: string | undefined) => text ? Number(text) : null
    return {
        build: match[1]!,
        feedback: match[2] || null,
        head: match[3] || null,
        commits: number(match[4]),
        comments: number(match[5]),
    }
}

/// Only signals the tree actually reports. In particular updatedAtUnix can
/// change on a title edit and stay the same when a build finishes.
export function updateSignals(row: PullRequestSummary): string {
    return serialize(signalsOf(row))
}

function plural(n: number, noun: string): string {
    return `${n} new ${noun}${n === 1 ? "" : "s"}`
}

/// Whether two ids name one commit: a listing may carry an abbreviated id
/// (BitBucket's is 12 characters) where a detail read carries the full one.
export function sameCommit(a: string, b: string): boolean {
    const [x, y] = [a.toLowerCase(), b.toLowerCase()]
    return x !== "" && y !== "" && (x.startsWith(y) || y.startsWith(x))
}

/// Each kind of news, in order: new commits for any move of the head,
/// counted only when both sides carry a count and it rose; new comments,
/// counted; then build and feedback. A comment count that fell is feedback,
/// never counted. A signal either side does not know is not compared:
/// `adoptBaseline` takes it quietly (`spec-browser`: *Pull-Request Update
/// Badges*).
export function updateReason(previous: string | undefined, row: PullRequestSummary): string | null {
    const before = previous ? parse(previous) : null
    if (!before) { return null }
    const now = signalsOf(row)
    const news: string[] = []
    let feedback = before.feedback !== null && now.feedback !== null && before.feedback !== now.feedback
    if (before.head !== null && now.head !== null && before.head !== now.head) {
        const added = before.commits !== null && now.commits !== null ? now.commits - before.commits : 0
        news.push(added > 0 ? plural(added, "commit") : "New commits")
    }
    if (before.comments !== null && now.comments !== null && before.comments !== now.comments) {
        if (now.comments > before.comments) { news.push(plural(now.comments - before.comments, "comment")) }
        else { feedback = true }
    }
    if (before.build !== now.build) { news.push("Build updated") }
    if (feedback) { news.push("Feedback updated") }
    return news.length > 0 ? news.join(" · ") : null
}

/// The baseline with each signal it does not know and the row carries taken
/// from the row, so a baseline stored before a signal was compared, while
/// the row lacked it, or by a view that read it more recently, starts
/// comparing it without reporting it. `null` when there is nothing to adopt.
export function adoptBaseline(previous: string, row: PullRequestSummary): string | null {
    const before = parse(previous)
    if (!before) { return null }
    const now = signalsOf(row)
    const adopted: Signals = {
        ...before,
        feedback: before.feedback ?? now.feedback,
        head: before.head ?? now.head,
        commits: before.commits ?? now.commits,
        comments: before.comments ?? now.comments,
    }
    const value = serialize(adopted)
    return value === serialize(before) ? null : value
}

/// What a view showing the pull request knows more recently than its row.
export interface FresherReads {
    /// The head commit the view read. When the row names another, the head
    /// and the commit count are taken as unknown.
    viewedHead?: string | null
    /// The reader acted on the pull request here (a comment, an edit, a
    /// deletion, a resolution or a submitted review) since the row was read:
    /// its comment count and feedback are taken as unknown.
    acted?: boolean
}

/// The baseline a visible view acknowledges: the row's signals, except that
/// a signal the view read more recently is stored unknown, so the next poll
/// adopts it quietly rather than reporting the reader's own news; and a
/// signal the row does not carry keeps what was stored, never overwritten
/// by an absence (`spec-browser`: *Pull-Request Update Badges*).
export function acknowledgedBaseline(
    previous: string | undefined,
    row: PullRequestSummary,
    fresher: FresherReads = {},
): string {
    const before = previous ? parse(previous) : null
    const now = signalsOf(row)
    const { viewedHead, acted = false } = fresher
    const moved = viewedHead != null && now.head !== null && !sameCommit(viewedHead, now.head)
    return serialize({
        build: now.build,
        feedback: acted ? null : now.feedback,
        head: moved ? null : now.head ?? before?.head ?? null,
        commits: moved ? null : now.commits ?? before?.commits ?? null,
        comments: acted ? null : now.comments ?? before?.comments ?? null,
    })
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
            if (typeof key === "string" && typeof value === "string" && STORED.test(value)) {
                result.set(key, value)
            }
        }
    } catch {
        // Damaged view state starts quietly, just like a first visit.
    }
    return result
}
