import { pullRequestAddressFor } from "./pullRequestOpen"
import { referenceKey } from "./pullRequestView"
import type {
    PullRequestProvider, PullRequestSeenChange, PullRequestSeenUpdate, PullRequestSummary,
} from "./types"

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
/// is empty when unknown. The grammar is the same wherever a baseline is
/// kept, by the service now and in local storage before (`spec-browser`:
/// *Update Baselines Are Kept by the Service*), so a build from before these
/// signals reads a value with the suffix as damaged and replaces it with
/// that pull request's signals, quietly (`unreadBaselines`): a downgrade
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

/// The baselines in a list of `[key, baseline]` pairs, in its order: what the
/// service answers, and what local storage held. A pair that is not two
/// strings, or whose baseline is not one, is left out, and that pull request
/// is given its row's signals again, quietly (`unreadBaselines`).
export function baselinesOf(pairs: unknown): Map<string, string> {
    const result = new Map<string, string>()
    if (!Array.isArray(pairs)) { return result }
    for (const pair of pairs) {
        if (!Array.isArray(pair)) { continue }
        const [key, value] = pair
        if (typeof key === "string" && typeof value === "string" && STORED.test(value)) {
            result.set(key, value)
        }
    }
    return result
}

/// The pairs of such a list whose value is no baseline, by key: written by
/// a version with another grammar, or damaged. The tree replaces each with
/// its row's signals, quietly (`seedUpdate`).
export function unreadBaselines(pairs: unknown): Map<string, string> {
    const result = new Map<string, string>()
    if (!Array.isArray(pairs)) { return result }
    for (const pair of pairs) {
        if (!Array.isArray(pair)) { continue }
        const [key, value] = pair
        if (typeof key === "string" && typeof value === "string" && !STORED.test(value)) {
            result.set(key, value)
        }
    }
    return result
}

/// The baselines an earlier version kept in local storage, as it wrote them.
export function readBaselines(raw: string | null): Map<string, string> {
    if (!raw) { return new Map() }
    try {
        return baselinesOf(JSON.parse(raw))
    } catch {
        // Damaged view state starts quietly, just like a first visit.
        return new Map()
    }
}

/// `seen` with a change the service announced applied, as the service
/// applied it: the removals, then each set, its key moving to the end. A
/// baseline that is not one is left out, as `baselinesOf` leaves it.
export function applySeenChange(
    seen: ReadonlyMap<string, string>,
    change: PullRequestSeenChange,
): Map<string, string> {
    const next = new Map(seen)
    for (const key of change.remove) { next.delete(key) }
    for (const [key, value] of baselinesOf(change.set)) {
        next.delete(key)
        next.set(key, value)
    }
    return next
}

/// Whether two lists hold the same baselines in the same order.
export function sameBaselines(a: ReadonlyMap<string, string>, b: ReadonlyMap<string, string>): boolean {
    if (a.size !== b.size) { return false }
    const other = b.entries()
    for (const [key, value] of a) {
        const [otherKey, otherValue] = other.next().value!
        if (key !== otherKey || value !== otherValue) { return false }
    }
    return true
}

/// The most baselines kept. The service's own bound is a ceiling above it
/// (`MAX_PAIRS` in `pull_request_seen.rs`).
export const MAX_BASELINES = 512

/// What a refreshed list of pull requests asks to be stored. Neither kind of
/// write may replace what a view showing the pull request acknowledges at the
/// same moment, so neither is unconditional:
///
/// - a seed for each pull request listed for the first time, which the
///   service stores only while it holds no baseline for it;
/// - an adoption of the signals a baseline lacks and its row carries, and of
///   the row's signals over a stored value that is no baseline (`unread`),
///   which the service stores only while it still holds the value the
///   adoption was made from;
/// - past `MAX_BASELINES`, the oldest baselines of pull requests no longer
///   listed, dropped.
///
/// A row whose key `skip` holds adopts nothing. A key in `owed` is not
/// seeded: an earlier version's baseline for it is still to reach the service
/// (`usePullRequestUpdates`' hand-over), and a seed made from the row would
/// stand in its place. `null` when there is nothing to store: an ordinary
/// poll never replaces what the reader last saw.
export function seedUpdate(
    seen: ReadonlyMap<string, string>,
    rows: readonly { provider: PullRequestProvider; row: PullRequestSummary }[],
    skip: (key: string, listed: string) => boolean,
    unread: ReadonlyMap<string, string> = new Map(),
    owed: ReadonlySet<string> = new Set(),
): PullRequestSeenUpdate | null {
    const active = new Set<string>()
    const seed = new Map<string, string>()
    const adopt = new Map<string, { from: string; to: string }>()
    for (const { provider, row } of rows) {
        const key = updateKey(provider, row)
        if (!key) { continue }
        active.add(key)
        const listed = updateSignals(row)
        const previous = seen.get(key)
        if (previous === undefined) {
            const damaged = unread.get(key)
            // Listed twice, by both lists of one provider: one write.
            if (damaged !== undefined) {
                if (!adopt.has(key)) { adopt.set(key, { from: damaged, to: listed }) }
            } else if (!seed.has(key) && !owed.has(key)) {
                seed.set(key, listed)
            }
            continue
        }
        if (skip(key, listed)) { continue }
        // A baseline stored before the head and the counts were compared,
        // or acknowledged with them unknown, takes them quietly, keeping
        // its build and feedback.
        const next = adoptBaseline(adopt.get(key)?.to ?? previous, row)
        if (next !== null) { adopt.set(key, { from: previous, to: next }) }
    }
    if (seed.size + adopt.size === 0) { return null }
    // Bound history without evicting a still-listed PR.
    const remove: string[] = []
    let size = seen.size + seed.size
    for (const key of seen.keys()) {
        if (size <= MAX_BASELINES) { break }
        if (!active.has(key)) {
            remove.push(key)
            size -= 1
        }
    }
    return {
        seed: [...seed],
        adopt: [...adopt].map(([key, { from, to }]) => [key, from, to]),
        set: [],
        remove,
    }
}
