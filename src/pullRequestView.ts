// The pull-request view's decisions (`pull-request-viewer`: *Pull-Request
// View*, *Changed Files in the Pull-Request View*, *Linked Change in the
// Pull-Request View*, *Detail Reads Are Scoped to the Snapshot*, *Shared
// Backoff and Detail Budget*, *Review Progress*; design D5, D8, D9 and D11).
//
// When the view asks the service for a read, and what each answer leaves on
// screen; what its notices say, the deferral's time included; what the header
// says about review progress; which check earns a link; how a review thread
// names its place, and which file it sits with; and which change the header
// names. Each is a pure function here, for the reason `pullRequestOpen.ts`
// gives: JSX is not exercised by `bun test` and a frontend-only diff skips the
// mutation gate, so these tests are the only coverage the decisions get.

import { TEXT_REFUSED_TEXT, TextRefusal } from "./diffContext"
import { fileKey } from "./diffFiles"
import { hunkFirstLine } from "./diffLayout"
import { worktreeDestination, worktreeName, worktreesForPullRequest } from "./pullRequestLinks"
import { pullRequestHref } from "./pullRequestMarkdown"
import { pullRequestAddressFor } from "./pullRequestOpen"
import { fileKeysByPath } from "./reviewAnchors"
import { sha256Hex } from "./sha256"
import type { PullRequestAddress } from "./routing/address"
import type { PullRequestResolution } from "./routing/resolve"
import type {
    ChecksState,
    ConversationEntry,
    PullRequestCommit,
    DiffFile,
    DiffSide,
    FileReadFailure,
    FileReviewProgress,
    Hunk,
    PlacedInlineItem,
    PlacedReplyItem,
    PullRequestCheckState,
    PullRequestDetail,
    PullRequestDetailOutcome,
    PullRequestImageOutcome,
    PullRequestLinks,
    PullRequestProvider,
    PullRequestReference,
    PullRequestState,
    PullRequestSummary,
    ReviewActionState,
    ReviewProgress,
    ReviewState,
    ReviewThread,
    UnplacedInlineItem,
    WorkspaceView,
} from "./types"

/// Each provider's name, as the view, its notices and the header chips say it.
export const PROVIDER_NAMES: Record<PullRequestProvider, string> = {
    bitbucket: "BitBucket",
    github: "GitHub",
}

/// A pull request's identity as the view is keyed by it: its provider, its
/// owner and repository with ASCII letters lowered, and its number. Two
/// spellings of one pull request, which `sameReference` holds equal, share one
/// key, so replacing a case variant with its row's spelling re-renders the view
/// and its diff rather than remounting them.
export function referenceKey(reference: PullRequestReference): string {
    return [
        reference.provider,
        asciiLower(reference.owner),
        asciiLower(reference.repo),
        reference.number,
    ].join("/")
}

function asciiLower(text: string): string {
    return text.replace(/[A-Z]+/g, (run) => run.toLowerCase())
}

/// The seconds of the Unix epoch now, as the service counts them.
export function nowUnix(): number {
    return Math.floor(Date.now() / 1000)
}

/// How long ago the detail on screen was read, as the checks status says it
/// (`pr-review-workspace`: *Actionable PR Status*): "read just now" under a
/// minute, then whole minutes, hours and days, each rounded down. A read time
/// ahead of the clock (a skewed clock, a reply stamped late) reads as just now.
export function readAge(readAtUnix: number, nowUnix: number): string {
    return `read ${ageText(readAtUnix, nowUnix)}`
}

/// How long ago an instant was, in the words `readAge` says it: "just now"
/// under a minute, then whole minutes, hours and days, each rounded down, and
/// an instant ahead of the clock as just now.
export function ageText(atUnix: number, nowUnix: number): string {
    const seconds = Math.max(0, nowUnix - atUnix)
    const minutes = Math.floor(seconds / 60)
    if (minutes < 1) { return "just now" }
    if (minutes < 60) { return `${minutes} min ago` }
    const hours = Math.floor(minutes / 60)
    if (hours < 24) { return `${hours} h ago` }
    return `${Math.floor(hours / 24)} d ago`
}

/// Which ends of a sideways scroller have content past them, so the header's
/// folded line fades at that end (`pr-review-workspace`: *Narrow Panes Keep
/// the Diff in View*). A pixel of slack absorbs the fractional scroll
/// positions a zoomed or high-density screen reports; a scroller with no
/// box (no width at all) has neither.
export function scrollerEdges(
    scrollLeft: number,
    scrollWidth: number,
    clientWidth: number,
): { start: boolean; end: boolean } {
    return {
        start: scrollLeft > 1,
        end: scrollLeft + clientWidth < scrollWidth - 1,
    }
}

/// Of the controls that stand for one another (the same control drawn in two
/// places, of which the stylesheet shows one), the shown one with `label`, or
/// null. How focus follows a control whose copy the pane's width has hidden.
export function shownCounterpart<T>(
    label: string | null,
    candidates: readonly T[],
    labelOf: (candidate: T) => string | null,
    shown: (candidate: T) => boolean,
): T | null {
    if (label === null || label === "") { return null }
    return candidates.find((candidate) => labelOf(candidate) === label && shown(candidate)) ?? null
}

// ---- Reads -----------------------------------------------------------------

/// What the freshness rule watches of a pull request's row: its updated time
/// and, on GitHub, its checks and its count of unresolved conversations. A
/// BitBucket row carries neither of the last two, so its updated time alone
/// decides. Nothing else takes part: a retitle alone brings no read.
export interface RowSignals {
    updatedAtUnix: number
    checks: ChecksState | null
    unresolvedThreads: number
}

export function rowSignals(row: PullRequestSummary): RowSignals {
    return {
        updatedAtUnix: row.updatedAtUnix,
        checks: row.checks,
        unresolvedThreads: row.unresolvedThreads,
    }
}

export function sameSignals(a: RowSignals, b: RowSignals): boolean {
    return (
        a.updatedAtUnix === b.updatedAtUnix &&
        a.checks === b.checks &&
        a.unresolvedThreads === b.unresolvedThreads
    )
}

/// What the view says after an answer that brought no fresh detail:
///
/// - `deferred` — a deadline or the hourly budget holds until `untilUnix`, and
///   the service sent nothing;
/// - `transient` — the read failed and may succeed later;
/// - `unauthenticated` — the provider did not accept the credential;
/// - `unavailable` — the provider says the pull request cannot be read;
/// - `notListed` — the provider's list does not hold it and nothing is cached;
/// - `refused` — its provider is switched off.
export type ReadNotice =
    | { kind: "deferred"; untilUnix: number }
    | { kind: "transient" }
    | { kind: "unauthenticated" }
    | { kind: "unavailable" }
    | { kind: "notListed" }
    | { kind: "refused" }

/// The view's read state: what is on screen, and what the freshness rule
/// remembers between announcements.
export interface ViewRead {
    /// The detail on screen, or null while there is none to show.
    detail: PullRequestDetail | null
    /// What the view says beside the detail, or in its place.
    notice: ReadNotice | null
    /// The row's signals when the view last asked for a read: null before its
    /// first ask, and when it asked while the pull request was not listed.
    askedWith: RowSignals | null
    /// When the view's last read was deferred, the time it named; null once
    /// the view asks again.
    deferredUntilUnix: number | null
}

export const NO_READ: ViewRead = {
    detail: null,
    notice: null,
    askedWith: null,
    deferredUntilUnix: null,
}

/// The read state once the view has asked for a read, under `row` while the
/// pull request is listed. A deferral ends here: the read it held back has now
/// been asked for, so a later unchanged announcement asks for nothing more.
/// What is on screen stays until the answer lands, so a re-read never puts a
/// loading state in the detail's place.
export function askedRead(read: ViewRead, row: PullRequestSummary | null): ViewRead {
    return { ...read, askedWith: row ? rowSignals(row) : null, deferredUntilUnix: null }
}

/// The read state once an answer has landed:
///
/// - a detail replaces whatever was on screen, notice and all;
/// - a deferral shows the cached detail it carries, else keeps the one on
///   screen, and remembers its time for the freshness rule;
/// - a cache-only call with nothing cached paints nothing and changes nothing;
/// - a transient failure keeps any detail on screen;
/// - not listed, refused, unauthenticated and unavailable replace the detail
///   with their notice: none of them leaves anything the service would serve.
export function answeredRead(read: ViewRead, outcome: PullRequestDetailOutcome): ViewRead {
    switch (outcome.kind) {
        case "detail":
            return { ...read, detail: withShownFiles(read.detail, outcome.detail), notice: null }
        case "deferred":
            return {
                ...read,
                detail: outcome.detail ? withShownFiles(read.detail, outcome.detail) : read.detail,
                notice: { kind: "deferred", untilUnix: outcome.untilUnix },
                deferredUntilUnix: outcome.untilUnix,
            }
        case "notCached":
            return read
        case "transient":
            return { ...read, notice: { kind: "transient" } }
        case "notListed":
        case "refused":
        case "unauthenticated":
        case "unavailable":
            return { ...read, detail: null, notice: { kind: outcome.kind } }
    }
}

/// `next` as it replaces `shown`: read at the same head and base commits, the
/// two details' files are the same diff, so the files on screen are kept, the
/// same array. The diff view then keeps every withheld file the reader has
/// loaded and highlights nothing again, while its conversation, threads and
/// checks, which change without a push, are taken from `next`.
function withShownFiles(shown: PullRequestDetail | null, next: PullRequestDetail): PullRequestDetail {
    return shown !== null &&
        shown.headCommit === next.headCommit &&
        shown.baseCommit === next.baseCommit
        ? { ...next, files: shown.files }
        : next
}

/// What can make the view ask for a read (`pull-request-viewer`: *Detail Reads
/// Are Scoped to the Snapshot*). No timer is among them, so an idle view asks
/// for nothing:
///
/// - `open` — the view opened, in either presentation, having first painted
///   what a cache-only call returned;
/// - `announcement` — its provider announced a snapshot, in which the pull
///   request's row is `row`;
/// - `fileRefused` — the service refused a withheld file the view asked for,
///   because the cached detail moved on from the one the view shows;
/// - `manual` — the reader asked for a refresh;
/// - `submitted` — a review of this pull request was submitted while the view
///   was open, in this window or another, so the provider now holds threads
///   the view has not read (`pull-request-actions`: the completed submission
///   returns its threads through an ordinary detail read).
export type ReadTrigger =
    | { kind: "open" }
    | { kind: "announcement"; row: PullRequestSummary; nowUnix: number }
    | { kind: "fileRefused" }
    | { kind: "manual" }
    | { kind: "submitted" }

const AUTOMATIC = { manual: false } as const
const MANUAL = { manual: true } as const

/// The read `trigger` calls for, and whether it is a manual refresh, which
/// the service lets past its 60-second freshness rule; `null` when it calls
/// for none.
export function readFor(read: ViewRead, trigger: ReadTrigger): { manual: boolean } | null {
    switch (trigger.kind) {
        case "open":
        case "fileRefused":
        case "submitted":
            return AUTOMATIC
        case "manual":
            return MANUAL
        case "announcement":
            return announcementCallsForRead(read, trigger.row, trigger.nowUnix) ? AUTOMATIC : null
    }
}

/// Whether the action state moved from `previous` to `next` by a submission:
/// `next`'s operation is submitted and `previous` did not already show that
/// same operation submitted. The first state a view reads is no move, so
/// opening a pull request whose last review was submitted earlier reads
/// nothing extra.
export function reviewNewlySubmitted(
    previous: ReviewActionState | null,
    next: ReviewActionState | null,
): boolean {
    const operation = next?.operation ?? null
    if (previous === null || operation === null || operation.phase !== "submitted") { return false }
    const before = previous.operation
    return !(before !== null && before.id === operation.id && before.phase === "submitted")
}

/// Whether an announcement whose row is `row` calls for a read: the row's
/// updated time, checks or unresolved-conversation count changed since the
/// view last asked, or the view's last read was deferred and the time it
/// named has passed — the first announcement after that time reads whether or
/// not the row changed, since a poller announces only news and an unchanged
/// row could otherwise leave a deferred view waiting indefinitely (design D8).
/// While the deferral holds, no announcement asks: the view sends nothing, and
/// says when a read becomes possible.
export function announcementCallsForRead(
    read: ViewRead,
    row: PullRequestSummary,
    nowUnix: number,
): boolean {
    if (read.deferredUntilUnix !== null) { return nowUnix >= read.deferredUntilUnix }
    return read.askedWith === null || !sameSignals(read.askedWith, rowSignals(row))
}

// ---- Notices ---------------------------------------------------------------

/// Where every notice that needs the reader to act sends them.
export const SETTINGS_INTEGRATIONS = "Settings › Integrations"

/// Why the view, or the address it would show, says something other than the
/// pull request: an address's resolution (`providerOff`, and the list's
/// `listUnauthenticated` or `listUnavailable`) or a read's answer.
export type PullRequestNotice =
    | ReadNotice
    | { kind: "providerOff" }
    | { kind: "listUnauthenticated" }
    | { kind: "listUnavailable" }

/// The notice an address's resolution calls for in place of the pull request:
/// its provider switched off, or its list unauthenticated or unavailable.
/// `null` for the outcomes that are no notice of the address's own — pending
/// shows "Loading…", and listed and not listed show the view, which asks for
/// the detail (`view-routing`: *Pull-Request Addresses*).
export function resolutionNotice(resolution: PullRequestResolution): PullRequestNotice | null {
    switch (resolution.status) {
        case "providerOff":
            return { kind: "providerOff" }
        case "unavailable":
            return {
                kind:
                    resolution.reason === "unauthenticated"
                        ? "listUnauthenticated"
                        : "listUnavailable",
            }
        case "pending":
        case "listed":
        case "notListed":
            return null
    }
}

/// Whether a notice in place of the pull request offers a refresh: when a
/// later read may bring the detail — after a failure, a deferral, or a
/// credential or repository fixed elsewhere. Not when the pull request is not
/// listed, where the service answers from its cache alone, nor when its
/// provider is off, where it answers nothing.
export function noticeOffersRefresh(notice: ReadNotice): boolean {
    return notice.kind !== "notListed" && notice.kind !== "refused"
}

/// A notice's words, and whether it points to Settings › Integrations, which
/// its text then names: the center pane adds a link there, while the
/// pull-request window, which cannot navigate the main window, leaves the name
/// as text (`pull-request-viewer`: *Pull-Request Window*).
export interface NoticeWords {
    title: string
    text: string
    settings: boolean
}

/// What the view needs to word a notice: whether it keeps a detail on screen
/// beside it, the time now, and how a time of day is written.
export interface NoticeContext {
    kept: boolean
    nowUnix: number
    clock?: (unixSeconds: number) => string
}

export function noticeWords(
    provider: PullRequestProvider,
    notice: PullRequestNotice,
    context: NoticeContext,
): NoticeWords {
    const name = PROVIDER_NAMES[provider]
    const credential = provider === "github" ? "token" : "credentials"
    switch (notice.kind) {
        case "providerOff":
        case "refused":
            return {
                title: `${name} is switched off`,
                text: `Turn on ${name} pull requests in ${SETTINGS_INTEGRATIONS} to show this pull request.`,
                settings: true,
            }
        case "listUnauthenticated":
            return {
                title: `${name} needs attention`,
                text: `${name} didn't accept the ${credential}, so its pull requests can't be listed. Check ${name} in ${SETTINGS_INTEGRATIONS}.`,
                settings: true,
            }
        case "unauthenticated":
            return {
                title: `${name} didn't accept the ${credential}`,
                text:
                    provider === "github"
                        ? `GitHub refused the token for this pull request. Check GitHub in ${SETTINGS_INTEGRATIONS}.`
                        : `BitBucket refused the credentials for this pull request; the token may lack a read scope it needs. Check BitBucket in ${SETTINGS_INTEGRATIONS}.`,
                settings: true,
            }
        case "listUnavailable":
            return {
                title: `${name} is unavailable`,
                text: `${name}'s pull requests can't be read right now. This one shows once they can.`,
                settings: false,
            }
        case "unavailable":
            return {
                title: "This pull request can't be read",
                text: `${name} says it's unavailable: it may have been moved or deleted, or its repository renamed.`,
                settings: false,
            }
        case "notListed":
            return {
                title: `Not in ${name}'s list`,
                text:
                    provider === "github"
                        ? "SpecForge reads only the open GitHub pull requests you authored or were asked to review, and this isn't one of them."
                        : "SpecForge reads only the open BitBucket pull requests you authored or were asked to review, and this isn't one of them.",
                settings: false,
            }
        case "transient":
            return {
                title: `${name} couldn't be reached`,
                text: context.kept
                    ? `${name} couldn't be reached just now, so this is the last read. Refresh to try again.`
                    : `${name} couldn't be reached just now. Refresh to try again.`,
                settings: false,
            }
        case "deferred":
            return {
                title: "Reading paused",
                text: deferralText(
                    provider,
                    notice.untilUnix,
                    context.nowUnix,
                    context.kept,
                    context.clock,
                ),
                settings: false,
            }
    }
}

/// The time of day a Unix time falls at, as the reader's own clock writes it.
export function clockTime(unixSeconds: number): string {
    return new Date(unixSeconds * 1000).toLocaleTimeString(undefined, {
        hour: "2-digit",
        minute: "2-digit",
    })
}

/// What the view says while a read is deferred: when a read becomes possible,
/// as a time of day rather than a countdown, which would go stale with no
/// timer to advance it, and no timer fires a read at that time either. Once the
/// time has passed it says that a refresh reads, since the next announcement,
/// which also would, may be a while coming. `kept` says whether a detail stays
/// on screen meanwhile (`pull-request-viewer`: *Shared Backoff and Detail
/// Budget*).
export function deferralText(
    provider: PullRequestProvider,
    untilUnix: number,
    nowUnix: number,
    kept: boolean,
    clock: (unixSeconds: number) => string = clockTime,
): string {
    const name = PROVIDER_NAMES[provider]
    const shown = kept ? "Showing the last read. " : ""
    return nowUnix < untilUnix
        ? `${shown}Reading from ${name} is paused until ${clock(untilUnix)}, to stay within its rate limits. Refresh after then to read this pull request.`
        : `${shown}Reading from ${name} was paused until ${clock(untilUnix)}. Refresh to read this pull request now.`
}

// ---- A file's load ---------------------------------------------------------

/// What a withheld file's row says when the service answers that the pull
/// request has changed since the view rendered it; the view then reads it
/// again, and the row goes with the detail it belonged to.
export const FILE_CHANGED_TEXT = "This pull request has changed. Reading it again…"

/// What a withheld file's row says when its load could not complete, beside
/// "Load diff", which stays to try again (`pull-request-viewer`: *Changed
/// Files in the Pull-Request View*). A deferral names the time of day a load
/// becomes possible, as `deferralText` does for a read.
export function fileFailureText(
    provider: PullRequestProvider,
    reason: FileReadFailure,
    untilUnix: number | null,
    clock: (unixSeconds: number) => string = clockTime,
): string {
    const name = PROVIDER_NAMES[provider]
    switch (reason) {
        case "deferred":
            return untilUnix === null
                ? `${name}'s rate limit holds. Try again later.`
                : `${name}'s rate limit holds until ${clock(untilUnix)}. Try again after then.`
        case "unauthenticated":
            return `${name} refused the credential. Check ${SETTINGS_INTEGRATIONS}.`
        case "unavailable":
            return `${name} no longer has this file at these commits.`
        case "refused":
            return `${name} is switched off.`
        case "transient":
            return `${name} did not answer. Try again.`
        case "redirected":
            return `${name} sent this file from somewhere SpecForge does not follow.`
    }
}

/// What the view says when BitBucket has no text for a file of a pull
/// request from a fork: the read asks the destination repository for the
/// source commit, which only the fork holds.
export const BITBUCKET_FORK_TEXT =
    "Can't expand: this file's text isn't available from BitBucket for a pull request from a fork."

/// Whether a pull request comes from a fork: its source repository is not its
/// destination, or the fork is gone (no source repository reported).
export function fromFork(row: PullRequestSummary): boolean {
    return row.sourceRepoFullName.toLowerCase() !== row.repoFullName.toLowerCase()
}

/// What an expand control says when a file's text read could not complete
/// (`pull-request-viewer`: *Pull-Request File Text Reads*): a file load's
/// words, except for two answers no later read changes, which are a
/// `TextRefusal` so the view stops offering the file's controls: a refusal,
/// the version's own, deleted, too large or not text, which the source
/// refuses before anything is sent; and a BitBucket file unavailable in a
/// pull request from a fork, said as such rather than as a file gone.
export function textFailureText(
    provider: PullRequestProvider,
    reason: FileReadFailure,
    untilUnix: number | null,
    fork: boolean,
    clock: (unixSeconds: number) => string = clockTime,
): string | TextRefusal {
    if (reason === "refused") { return new TextRefusal(TEXT_REFUSED_TEXT) }
    if (reason === "unavailable" && fork && provider === "bitbucket") {
        return new TextRefusal(BITBUCKET_FORK_TEXT)
    }
    return fileFailureText(provider, reason, untilUnix, clock)
}

/// Whether an image file's read leaves it linking to its diff on the host
/// (`pull-request-viewer`: *Changed Files in the Pull-Request View*): a
/// version it read is refused, or the read failed as `redirected` or
/// `unavailable`. A file whose pointer's diff reads "Stored in Git LFS", and
/// one with a version the web view cannot draw, link too; the view knows
/// those without a read.
export function imageReadLinksToHost(outcome: PullRequestImageOutcome): boolean {
    switch (outcome.kind) {
        case "images":
            return outcome.old.kind === "refused" || outcome.new.kind === "refused"
        case "failed":
            return outcome.reason === "redirected" || outcome.reason === "unavailable"
        case "changed":
            return false
    }
}

/// Where a too-large file's diff lives on its provider's page, from the page
/// the detail carries (`pull-request-viewer`: *Changed Files in the
/// Pull-Request View*): GitHub's files tab anchored at `#diff-` and the
/// SHA-256 of the file's path, or BitBucket's diff page anchored at `#chg-`
/// and the path. The path is the new one, or the old one of a deleted file.
/// `null` without a page or a path.
export function hostFileLink(
    provider: PullRequestProvider,
    page: string,
    file: Pick<DiffFile, "oldPath" | "newPath">,
): string | null {
    const path = file.newPath ?? file.oldPath
    if (page === "" || path === null) { return null }
    const base = page.replace(/\/+$/, "")
    return provider === "github"
        ? `${base}/files#diff-${sha256Hex(path)}`
        : `${base}/diff#chg-${encodeURI(path)}`
}

// ---- The header ------------------------------------------------------------

/// The row the header takes its title and signals from: the live row while
/// the pull request is listed, and once it is gone, the row its cached detail
/// was read through (`pull-request-viewer`: *Pull-Request View*).
export function shownRow(
    row: PullRequestSummary | null,
    detail: PullRequestDetail | null,
): PullRequestSummary | null {
    return row ?? detail?.row ?? null
}

/// Where the header's "Open on GitHub" or "Open on BitBucket" control leads,
/// and through which desktop command: `snapshot` while the pull request is
/// listed, through `openPullRequest`, which accepts only a URL of the current
/// snapshot; and `link` once it is no longer listed, through
/// `openPullRequestLink` with the URL its cached detail keeps. `null` when
/// neither has a URL. The browser skin links to the same URL either way.
export function providerPage(
    row: PullRequestSummary | null,
    detail: PullRequestDetail | null,
): { url: string; through: "snapshot" | "link" } | null {
    if (row) { return row.url === "" ? null : { url: row.url, through: "snapshot" } }
    if (detail && detail.row.url !== "") { return { url: detail.row.url, through: "link" } }
    return null
}

/// The address the center pane's pop-out control opens the window at: the
/// matched row's spelling while the pull request is listed, as the new-window
/// gesture encodes it, so one pull request has one window; and once it is no
/// longer listed, the spelling of the row its cached detail was read through.
export function popOutAddress(
    provider: PullRequestProvider,
    row: PullRequestSummary | null,
    detail: PullRequestDetail | null,
): PullRequestAddress | null {
    if (row) { return pullRequestAddressFor(provider, row) }
    return detail ? { kind: "pullRequest", ...detail.reference } : null
}

/// Every count of a pull request's files, from which each surface words its
/// own (`pr-review-workspace`: *PR Working Views and Resumption*): the files
/// the detail lists, the ones it says it does not, and, while the progress
/// read is for this detail, the review's counts. One denominator serves every
/// count of files to view, the listed files not skipped, and one verb, viewed:
///
///     toView = listed - skipped,   left = toView - viewed
///
/// The service's counts come from the keys, the inclusions and the skip
/// patterns alone (`pull-request-viewer`: *Review Progress*), so a skipped
/// file is left out of the files to view, never counted viewed.
export interface FileCounts {
    listed: number
    unlisted: number
    /// Every changed file, the unlisted included.
    total: number
    /// Null while progress is unknown: none read, or a read for other
    /// commits or for another number of listed files.
    review: ReviewCounts | null
}

export interface ReviewCounts {
    toView: number
    viewed: number
    skipped: number
    left: number
    changedSinceViewed: number
    /// The head commit at the last mark, which dates the changed count.
    lastMarkedHead: string | null
}

export function fileCounts(
    detail: Pick<PullRequestDetail, "files" | "unlistedFiles" | "headCommit" | "baseCommit">,
    progress: ReviewProgress | null,
): FileCounts {
    const listed = detail.files.length
    const counts = { listed, unlisted: detail.unlistedFiles, total: listed + detail.unlistedFiles }
    if (!progress || progress.headCommit !== detail.headCommit ||
        progress.baseCommit !== detail.baseCommit || progress.total !== listed) {
        return { ...counts, review: null }
    }
    const toView = listed - progress.skipped
    return {
        ...counts,
        review: {
            toView,
            viewed: progress.viewed,
            skipped: progress.skipped,
            left: Math.max(0, toView - progress.viewed),
            changedSinceViewed: progress.changedSinceViewed,
            lastMarkedHead: progress.lastMarkedHead,
        },
    }
}

/// The header's review progress: `4 of 7 files viewed`, counting only the
/// files to view (`No files to view` when every listed file is skipped),
/// then `3 skipped` while any file is, then, when any file
/// changed since it was viewed, `1 changed since viewed`, dated by the head
/// commit at the last mark (`since you last marked, at abc1234`). `null`
/// while progress is unknown, or when no file is listed.
export interface ProgressWords {
    viewed: string
    skipped: string | null
    changed: string | null
    since: string | null
}

export function progressWords(counts: FileCounts | null): ProgressWords | null {
    const review = counts?.review
    if (!counts || !review || counts.listed === 0) { return null }
    const viewed = review.toView === 0
        ? "No files to view"
        : `${review.viewed} of ${review.toView} ${review.toView === 1 ? "file" : "files"} viewed`
    const skipped = review.skipped > 0 ? `${review.skipped} skipped` : null
    if (review.changedSinceViewed === 0) { return { viewed, skipped, changed: null, since: null } }
    return {
        viewed,
        skipped,
        changed: `${review.changedSinceViewed} changed since viewed`,
        since:
            review.lastMarkedHead === null
                ? null
                : `since you last marked, at ${review.lastMarkedHead.slice(0, 7)}`,
    }
}

/// The notice Files shows while files changed since the reader viewed them:
/// `3 files changed since you viewed them`, and its control's name, `Show
/// them`. `null` while progress is unknown or no file changed
/// (`pr-review-workspace`: *Files Offers What Changed Since Viewed*).
export function changedSinceViewedWords(counts: FileCounts | null): { text: string; show: string } | null {
    const changed = counts?.review?.changedSinceViewed ?? 0
    if (changed <= 0) { return null }
    return changed === 1
        ? { text: "1 file changed since you viewed it", show: "Show it" }
        : { text: `${changed} files changed since you viewed them`, show: "Show them" }
}

/// The files Files offers to mark viewed because the provider reports the
/// reader viewed them there (`pull-request-viewer`: *GitHub Viewed Marks Can
/// Be Imported*): the listed files `detail.providerViewed` names whose state
/// here is unviewed or partly viewed, in the detail's order. A file skipped,
/// already viewed or changed since viewed here is left alone, as is one the
/// progress does not name. None while progress is unknown: none read, or a
/// read for other commits or another number of listed files, as
/// `fileCounts` has it.
export function importableViewed(
    detail: Pick<PullRequestDetail, "files" | "providerViewed" | "headCommit" | "baseCommit">,
    progress: ReviewProgress | null,
): string[] {
    if (!progress || progress.headCommit !== detail.headCommit ||
        progress.baseCommit !== detail.baseCommit || progress.total !== detail.files.length) {
        return []
    }
    const reported = new Set(detail.providerViewed)
    const states = progressByPath(progress)
    return detail.files.map(fileKey).filter((path) => {
        const state = states.get(path)?.state
        return reported.has(path) && (state === "unviewed" || state === "partlyViewed")
    })
}

/// How many of a pull request's files the provider's viewed marks are read
/// for: GitHub's detail query asks for the first 100 files' states
/// (`DETAIL_QUERY` in `crates/openspec-app/src/github_detail.rs`).
export const VIEWED_MARKS_READ = 100

/// The import notice's words: `12 files you marked viewed on GitHub aren't
/// viewed here`, `(of the first 100 files)` added when more files are listed
/// than the marks were read for, its control's name, `Mark them viewed`, and
/// its Dismiss control's accessible name. `null` when there is nothing to
/// import.
export function importViewedWords(
    count: number,
    provider: PullRequestProvider,
    listed: number,
): { text: string; mark: string; dismiss: string } | null {
    if (count <= 0) { return null }
    const where = PROVIDER_NAMES[provider]
    const of = listed > VIEWED_MARKS_READ ? ` (of the first ${VIEWED_MARKS_READ} files)` : ""
    const dismiss = `Dismiss the ${where} viewed marks notice`
    return count === 1
        ? { text: `1 file you marked viewed on ${where} isn't viewed here${of}`, mark: "Mark it viewed", dismiss }
        : { text: `${count} files you marked viewed on ${where} aren't viewed here${of}`, mark: "Mark them viewed", dismiss }
}

/// The Files toolbar's count of files left to view: `4 left`, or `All
/// viewed` once none is, with the name assistive technology reads; while
/// some changed files are not listed it stays `0 left`, read as every
/// listed file viewed, since the unlisted ones were never seen. `null`
/// while progress is unknown or there is no file to view (*Bidirectional
/// Unreviewed File Controls*).
export function filesLeftWords(counts: FileCounts | null): { text: string; label: string } | null {
    const review = counts?.review
    if (!counts || !review || review.toView === 0) { return null }
    if (review.left === 0) {
        return counts.unlisted > 0
            ? { text: "0 left", label: "All listed files viewed" }
            : { text: "All viewed", label: "All files viewed" }
    }
    return {
        text: `${review.left} left`,
        label: `${review.left} ${review.left === 1 ? "file" : "files"} left to view`,
    }
}

/// The Finish review sheet's progress line: `1 of 5 files viewed · 4 left ·
/// 2 skipped` (*Persistent Finish-Review Sheet*), the files left said only
/// while there are files to view and the skipped only while any is.
export function sheetProgressText(counts: FileCounts | null): string {
    if (counts?.total === 0) { return "This pull request changes no files." }
    const words = progressWords(counts)
    if (!words) { return "Review progress unavailable." }
    const left = (counts?.review?.toView ?? 0) > 0 ? `${counts?.review?.left} left` : null
    return [words.viewed, left, words.skipped].filter(Boolean).join(" · ")
}

/// The unresolved thread `n` (direction 1) or `p` (direction -1) goes to
/// from the thread last reached: the next or previous one in `order`, the
/// order *Discussion Index and Contextual Jumps* gives, wrapping once and
/// never the thread last reached. From none, `n` starts at the first and `p`
/// at the last. `null` when no other unresolved thread remains.
export function unresolvedThreadStep(
    order: readonly Pick<ReviewThread, "id" | "resolved">[],
    last: string | null,
    direction: 1 | -1 = 1,
): string | null {
    const count = order.length
    const index = last === null ? -1 : order.findIndex((thread) => thread.id === last)
    let start = index
    if (index < 0) { start = direction === 1 ? -1 : 0 }
    for (let step = 1; step <= count; step++) {
        const candidate = order[(((start + direction * step) % count) + count) % count]
        if (candidate.id !== last && !candidate.resolved) { return candidate.id }
    }
    return null
}

/// The linked change the header names (`pull-request-viewer`: *Linked Change in
/// the Pull-Request View*): the change the first linked worktree leads to
/// (`worktreeDestination`), or that worktree's branch alone when it hosts no
/// change to open.
export type LinkedChange =
    | { kind: "change"; name: string; repoId: string; worktreePath: string }
    | { kind: "branch"; name: string }

/// The first linked worktree's one active change, else its most recently
/// modified, else its branch; `null` for a pull request linked to no worktree.
/// `url` is the pull request's web URL, which the links snapshot is keyed by.
export function linkedChange(
    views: WorkspaceView[],
    links: PullRequestLinks | null,
    url: string,
): LinkedChange | null {
    const first = worktreesForPullRequest(links, url)[0]
    if (!first) { return null }
    const destination = worktreeDestination(views, first.repoId, first.worktreePath)
    return destination?.kind === "artifact"
        ? {
              kind: "change",
              name: destination.changeId,
              repoId: first.repoId,
              worktreePath: first.worktreePath,
          }
        : { kind: "branch", name: worktreeName(first) }
}

// ---- Conversation and checks -----------------------------------------------

const REVIEW_STATE_LABELS: Record<ReviewState, string> = {
    approved: "Approved",
    changesRequested: "Changes requested",
    commented: "Commented",
    dismissed: "Dismissed",
}

/// A review summary's state, as its conversation entry names it.
export function reviewStateLabel(state: ReviewState): string {
    return REVIEW_STATE_LABELS[state]
}

/// Whether a conversation entry is a review submitted without a body, which
/// the conversation shows as a one-line event — the reviewer, their decision
/// and its time — with no card and no Reply, Edit or Delete.
export function isReviewEvent(entry: ConversationEntry): boolean {
    return entry.review !== null && entry.comment.body.trim() === ""
}

const REVIEW_EVENT_WORDS: Record<ReviewState, string> = {
    approved: "approved these changes",
    changesRequested: "requested changes",
    commented: "reviewed",
    dismissed: "reviewed (dismissed)",
}

/// What a review submitted without a body did, after its reviewer's name:
/// "approved these changes", "requested changes", "reviewed".
export function reviewEventWords(state: ReviewState): string {
    return REVIEW_EVENT_WORDS[state]
}

/// The header's state chip for a pull request whose last read says it is no
/// longer open: "Merged", or "Closed" (BitBucket: "Declined"); null while
/// open (`pull-request-viewer`: *Pull-Request State and Reviewers*).
export function stateChipText(provider: PullRequestProvider, state: PullRequestState): string | null {
    if (state === "merged") { return "Merged" }
    if (state === "closed") { return provider === "github" ? "Closed" : "Declined" }
    return null
}

/// What Discussion or Files says of the entries the read left out: "40
/// comments are not shown", "1 thread is not shown"; null when nothing was
/// left out. Never "older": providers order what they leave out differently
/// (`pull-request-viewer`: *Detail Lists Keep the Newest Entries*).
export function omittedText(count: number, noun: "comment" | "thread"): string | null {
    if (count <= 0) { return null }
    return count === 1
        ? `1 ${noun} is not shown.`
        : `${count} ${noun}s are not shown.`
}

/// A draft's comments and replies, counted for the Finish review sheet's
/// heading and Start over's question: "1 pending comment or reply", "3
/// pending comments and replies", and so "0 pending comments and replies".
export function pendingItemsText(count: number): string {
    return count === 1 ? "1 pending comment or reply" : `${count} pending comments and replies`
}

/// Overview's count of the teams whose review is still awaited, after any
/// awaited people: "and 1 team", or "2 teams" when no person is awaited.
/// Teams are counted, never named, since naming one needs a token scope
/// SpecForge does not ask for.
export function awaitedTeamsText(teams: number, people: number): string | null {
    if (teams <= 0) { return null }
    const count = `${teams} ${teams === 1 ? "team" : "teams"}`
    return people > 0 ? `and ${count}` : count
}

/// What a minimised comment shows in place of its body: GitHub's stated
/// reason, or that it was hidden when GitHub states none.
export function minimisedText(reason: string): string {
    return reason === "" ? "This comment was hidden." : `This comment was marked as ${reason}.`
}

const CHECK_STATE_LABELS: Record<PullRequestCheckState, string> = {
    passing: "Passed",
    failing: "Failed",
    pending: "Pending",
    neutral: "Neutral",
    skipped: "Skipped",
    cancelled: "Cancelled",
    unknown: "Unknown",
}

/// A check's state in words.
export function checkStateLabel(state: PullRequestCheckState): string {
    return CHECK_STATE_LABELS[state]
}

/// The link a check earns: its URL when that parses as an absolute `http` or
/// `https` URL with a host, as a link in pull-request content must, and `null`
/// for anything else — a `file:`, `data:` or `javascript:` URL, a custom
/// scheme, a relative or empty one — which then shows no link at all
/// (*A check link with another scheme opens nothing*).
export function checkLink(url: string | null): string | null {
    if (url === null) { return null }
    const link = pullRequestHref(url)
    return link.kind === "open" ? link.url : null
}

// ---- Files, threads and progress -------------------------------------------

/// How a review thread names its place after its file: its side and line —
/// `old line 12`, `new lines 10–12`, or `old line 10 to new line 12` for a
/// range across sides — and, for an outdated thread, the line it was written
/// on (`originally new line 12`), since the line it named may no longer exist.
/// A thread with no line is on `the whole file`.
export function threadPlace(thread: ReviewThread): string {
    const line = thread.outdated ? (thread.originalLine ?? thread.line) : thread.line
    if (line === null) { return "the whole file" }
    const startLine = thread.outdated
        ? (thread.originalStartLine ?? thread.startLine)
        : thread.startLine
    const startSide = thread.startSide ?? thread.side
    let place = `${startSide} line ${startLine} to ${thread.side} line ${line}`
    if (startLine === null || (startLine === line && startSide === thread.side)) {
        place = `${thread.side} line ${line}`
    } else if (startSide === thread.side) {
        place = `${thread.side} lines ${startLine}–${line}`
    }
    return thread.outdated ? `originally ${place}` : place
}

/// Which review threads sit in which listed file's preamble, by the file's
/// key, and which follow the files because their file is not among the listed
/// ones: a file past GitHub's thousandth, or one an outdated thread names that
/// the pull request no longer changes (`pull-request-viewer`: *A thread on an
/// unlisted file follows the files*). A thread matches a file by its new path,
/// else by its old path, so a thread on a renamed or deleted file's old side
/// still sits with it. Threads keep their order.
export interface ThreadSplit {
    byFile: ReadonlyMap<string, readonly ReviewThread[]>
    unlisted: readonly ReviewThread[]
}

export function splitThreads(
    threads: readonly ReviewThread[],
    files: readonly DiffFile[],
): ThreadSplit {
    // New paths first, then old paths, so a path one file was renamed to keeps
    // its threads even when another file was renamed from it.
    const keyByPath = fileKeysByPath(files)
    const byFile = new Map<string, ReviewThread[]>()
    const unlisted: ReviewThread[] = []
    for (const thread of threads) {
        const key = keyByPath.get(thread.path)
        if (key === undefined) {
            unlisted.push(thread)
        } else {
            const sitting = byFile.get(key)
            if (sitting) { sitting.push(thread) }
            else { byFile.set(key, [thread]) }
        }
    }
    return { byFile, unlisted }
}

/// What the view says of the files it does not list.
export function unlistedFilesText(count: number, provider: PullRequestProvider): string | null {
    if (count <= 0) { return null }
    const files = count === 1 ? "file isn't" : "files aren't"
    return `${count} more changed ${files} listed here. Open the pull request on ${PROVIDER_NAMES[provider]} to see every file.`
}

/// The root attributes file, whose changes in a pull request never decide
/// what its review skips: generated files follow the base branch's.
const GITATTRIBUTES_PATH = ".gitattributes"

/// The note Files shows while a pull request changes `.gitattributes`
/// (`pull-request-viewer`: *Generated Files Are Collapsed*).
export const GITATTRIBUTES_NOTE =
    "This pull request changes .gitattributes; generated files follow the base branch's"

/// Whether the pull request changes the root `.gitattributes`: a listed file
/// whose old or new path is it, in any case, added, modified, renamed or
/// deleted. Its
/// own version is never read, so Files says the base's rules still apply.
export function changesGitattributes(detail: Pick<PullRequestDetail, "files">): boolean {
    return detail.files.some((file) =>
        [file.oldPath, file.newPath].some((path) => path?.toLowerCase() === GITATTRIBUTES_PATH))
}

/// Each file's review progress, by its key path (`newPath ?? oldPath`), which
/// is how the service names it.
export function progressByPath(
    progress: ReviewProgress | null,
): ReadonlyMap<string, FileReviewProgress> {
    return new Map((progress?.files ?? []).map((file) => [file.path, file]))
}

/// Why a file keyed by the head commit counts as changed: it has no patch
/// text to compare, nor a GitHub blob id, so any push or retarget does.
export const KEYED_BY_HEAD_REASON =
    "it has no patch to compare, so any push or retarget counts as a change"

/// A file's viewed mark in its header (`pull-request-viewer`: *Changed Files in
/// the Pull-Request View*, *Review Progress*): its box, checked when the file
/// is viewed and mixed when some of its hunks are, and what the header says
/// beside it, flagged when the file changed since viewed, with why when the
/// reason is not its patch. A file progress has not been read for shows
/// unviewed.
export interface ViewedMark {
    box: "checked" | "mixed" | "unchecked"
    /// The header's words beside the box; null for none.
    note: string | null
    /// The words flag a change since viewed.
    changed: boolean
    reason: string | null
}

/// `file`'s mark, its `hunks` the hunk states that hold for the detail shown
/// (`hunkStates`), null when they do not or are not known:
///
/// | state                | hunks given | the header says                            |
/// |----------------------|-------------|--------------------------------------------|
/// | partly viewed        | yes         | "4 of 9 hunks viewed"                      |
/// | partly viewed        | no          | "some hunks viewed"                        |
/// | changed since viewed | yes         | "changed since viewed · 3 hunks to review" |
/// | changed since viewed | no          | "changed since viewed", and why if keyed by the head |
///
/// A skipped file's box is unchecked, as an unviewed file's is, and
/// activating it marks the file; what the header says of its pattern is
/// `skipMark`'s.
export function viewedMark(
    file: FileReviewProgress | undefined,
    hunks: readonly boolean[] | null = null,
): ViewedMark {
    const none: ViewedMark = { box: "unchecked", note: null, changed: false, reason: null }
    if (!file) { return none }
    const viewedHunks = hunks?.filter((viewed) => viewed).length ?? 0
    const count = (n: number, of: string) => `${n} ${n === 1 ? of : `${of}s`}`
    switch (file.state) {
        case "viewed":
            return { ...none, box: "checked" }
        case "unviewed":
        case "skipped":
            return none
        case "partlyViewed":
            return {
                ...none,
                box: "mixed",
                note:
                    hunks === null
                        ? "some hunks viewed"
                        : `${viewedHunks} of ${count(hunks.length, "hunk")} viewed`,
            }
        case "changedSinceViewed": {
            const toReview = hunks === null ? 0 : hunks.length - viewedHunks
            return {
                box: viewedHunks > 0 ? "mixed" : "unchecked",
                note:
                    hunks === null
                        ? "changed since viewed"
                        : `changed since viewed · ${count(toReview, "hunk")} to review`,
                changed: true,
                reason: file.keyedByHead ? KEYED_BY_HEAD_REASON : null,
            }
        }
    }
}

/// How the view labels a file the base commit's root `.gitattributes` marks
/// `linguist-generated`, in its header (`pull-request-viewer`: *Generated
/// Files Are Skipped*). The file is never skipped: it starts collapsed and
/// stays a file to review.
export const GENERATED_LABEL = "Generated (.gitattributes)"

/// What a file's header says of the skip pattern that matches it, and the
/// control beside it (`pull-request-viewer`: *Changed Files in the
/// Pull-Request View*):
///
/// - a skipped file says `skipped · matches <pattern>` and offers **Review**,
///   which includes it in the review;
/// - a file whose path is included says `matches <pattern>` beside whatever
///   its state gives, and offers **Skip**, which excludes it again.
///
/// `null` for a file no pattern matches, and for one that its own older marks
/// keep out of the skipped state without an inclusion, which neither control
/// would change.
export interface SkipMark {
    words: "skipped · matches" | "matches"
    pattern: string
    control: "review" | "skip"
}

export function skipMark(file: FileReviewProgress | undefined): SkipMark | null {
    if (!file || file.matched === null) { return null }
    if (file.state === "skipped") {
        return { words: "skipped · matches", pattern: file.matched, control: "review" }
    }
    return file.included ? { words: "matches", pattern: file.matched, control: "skip" } : null
}

/// The paths of the files `next` flags generated that `previous`, the
/// view's previous progress read of this pull request, did not: the files
/// the view asks the diff view to collapse, once, as it does a newly skipped
/// file (`pull-request-viewer`: *Generated Files Are Collapsed*). Compared by
/// path, whatever detail either read was for, so a later read, a push
/// included, never collapses a generated file the reader expanded. With no
/// previous read, every generated file is new.
export function newlyGenerated(previous: ReviewProgress | null, next: ReviewProgress): string[] {
    const before = new Set((previous?.files ?? []).filter((file) => file.generated).map((file) => file.path))
    return next.files.filter((file) => file.generated && !before.has(file.path)).map((file) => file.path)
}

/// The paths of the files `next` shows skipped that `previous`, the view's
/// previous progress read of this pull request, did not: the files the view
/// asks the diff view to collapse, once (`pull-request-viewer`: *Changed
/// Files in the Pull-Request View*; `review-skip-patterns` design D10).
/// Opening the pull request, a change to the skip patterns and a Skip, here
/// or in another view, are how a file becomes skipped. Compared by path,
/// whatever detail either read was for, so a push that leaves a file skipped
/// collapses nothing the reader expanded. With no previous read, every
/// skipped file is new.
export function newlySkipped(previous: ReviewProgress | null, next: ReviewProgress): string[] {
    const before = new Set(
        (previous?.files ?? []).filter((file) => file.state === "skipped").map((file) => file.path),
    )
    return next.files
        .filter((file) => file.state === "skipped" && !before.has(file.path))
        .map((file) => file.path)
}

/// The hunk states of the file at `path` that hold for the detail the view
/// shows: none unless the progress was read for that detail's head and base
/// commits, since the states are positional (`pull-request-viewer`: *Hunk
/// states of another detail are not applied*), and none while the file's
/// hunks are not known.
export function hunkStates(
    progress: ReviewProgress | null,
    detail: { headCommit: string; baseCommit: string },
    path: string,
): boolean[] | null {
    if (
        !progress ||
        progress.headCommit !== detail.headCommit ||
        progress.baseCommit !== detail.baseCommit
    ) {
        return null
    }
    return progress.files.find((file) => file.path === path)?.hunks ?? null
}

/// Whether `progress`, read for the detail the view shows, has the file at
/// `path` viewed: what decides whether a mark the reader made completed it
/// (`pull-request-viewer`: *Completing a file*).
export function fileViewedIn(
    progress: ReviewProgress | null,
    detail: { headCommit: string; baseCommit: string },
    path: string,
): boolean {
    return (
        progress !== null &&
        progress.headCommit === detail.headCommit &&
        progress.baseCommit === detail.baseCommit &&
        progress.files.some((file) => file.path === path && file.state === "viewed")
    )
}

/// The longest hunk that is marked from its heading alone: an unviewed hunk
/// with more lines ends with a row that marks it too.
export const END_ROW_AFTER_LINES = 40

/// Whether a hunk of `lines` lines ends with a "Mark hunk viewed" row.
export function endRowFor(lines: number, viewed: boolean): boolean {
    return !viewed && lines > END_ROW_AFTER_LINES
}

/// A hunk's checkbox, named by its file and its first line.
export function hunkMarkLabel(path: string, hunk: Hunk): string {
    return `Viewed: ${path}, hunk from ${hunkFirstLine(hunk)}`
}

/// A hunk's key among the marks in flight: its file's key and its index.
export function hunkMarkKey(path: string, index: number): string {
    return `${path}\u0000${index}`
}

/// Everything the pull-request view's per-file slots read, for every file at
/// once: `fileSlotSignature` picks out one file's part of it.
export interface FileSlotInputs {
    /// The progress read, for `hunkStates`, which applies it only to the
    /// detail whose head and base it names.
    progress: ReviewProgress | null
    /// Its files by path (`progressByPath`).
    byPath: ReadonlyMap<string, FileReviewProgress>
    /// The detail the view rendered.
    head: string
    base: string
    /// The pull request's page on the host (`detail.row.url`).
    page: string
    reference: PullRequestReference
    /// Marks in flight, by file key, and by `hunkMarkKey` for hunks.
    pending: ReadonlyMap<string, boolean>
    hunkPending: ReadonlyMap<string, boolean>
    includePending: ReadonlyMap<string, boolean>
    /// Refused marks' words, by file key.
    failed: ReadonlyMap<string, string>
    /// Review threads, by file key (`splitThreads`).
    threads: ReadonlyMap<string, readonly ReviewThread[]>
    /// Placed draft replies, by the thread they answer (`anchorDraftItems`).
    repliesByThread: ReadonlyMap<string, readonly PlacedReplyItem[]>
    /// Image files that link to their diff on the host once read.
    linked: ReadonlySet<string>
    /// Whether every rendered line carries a comment affordance: the draft
    /// editor offers inline comments and the draft has room for one.
    inlineAffordances: boolean
    /// The one line whose new-comment editor is open, if any, by file key,
    /// side and line, with the first line of the range it covers.
    composing: { path: string; side: DiffSide; line: number; startLine?: number | null } | null
    /// The range a drag on one file's comment controls has chosen so far,
    /// before it opens a comment over it; null while no drag is under way.
    selecting: { path: string; side: DiffSide; startLine: number; line: number } | null
    /// Placed inline draft comments, by file key (`anchorDraftItems`).
    inlineDrafts: ReadonlyMap<string, readonly PlacedInlineItem[]>
    /// Unplaced inline draft comments whose former path belongs to a listed
    /// file, by that file's key (`anchorDraftItems`).
    unplacedInline: ReadonlyMap<string, readonly UnplacedInlineItem[]>
}

/// The hunk states of the file at `path`, as `hunkStates` gives them, read
/// from `byPath` rather than by a search of the progress's files, so building
/// every file's slots stays linear in the files.
export function fileHunkStates(inputs: FileSlotInputs, path: string): boolean[] | null {
    const { progress } = inputs
    if (!progress || progress.headCommit !== inputs.head || progress.baseCommit !== inputs.base) {
        return null
    }
    return inputs.byPath.get(path)?.hunks ?? null
}

/// The marks in flight for `path`'s hunks, as one comparable string.
function hunkPendingOf(hunkPending: ReadonlyMap<string, boolean>, path: string): string {
    const prefix = hunkMarkKey(path, 0).slice(0, -1)
    const parts: string[] = []
    for (const [key, viewed] of hunkPending) {
        if (key.startsWith(prefix)) { parts.push(`${key.slice(prefix.length)}:${viewed ? 1 : 0}`) }
    }
    return parts.join(",")
}

/// The signature `PullRequestView`'s slot cache keys `file`'s slots on
/// (`pull-request-viewer`: *Review Marks Re-render Only the Marked File*;
/// `diff-view`: *Host Slot Updates Re-render Only Their File*; design D5): a
/// flat tuple of that file's own inputs, compared element by element with
/// `Object.is`, so a mark, a pending state or a progress reload that touches
/// another file leaves it equal and this file's section skips its render.
///
/// THE INVARIANT: every value `buildFileSlots` (in `PullRequestView.tsx`)
/// reads for a file appears here. A new input to the builder is added to this
/// tuple in the same change, or the file's slots go stale. The handlers it
/// calls are the exception: the builder reads them through a latest-ref, so
/// they never go stale.
///
/// Objects appear by identity: the file itself, its progress entry and its
/// hunk states keep theirs across equal progress reads because the view
/// passes every reply through `shareStructure`. The reference appears as its
/// four fields, since a caller may rebuild an equal one.
/// The placed draft replies a file's threads show, as a value-stable string.
/// `repliesByThread` is shared across files and rebuilt whenever any item
/// changes, so a file keys on the replies to its own threads rather than on
/// the map's identity: a reply on one file leaves every other file's slots
/// cached.
function replySignature(inputs: FileSlotInputs, key: string): string {
    const threads = inputs.threads.get(key)
    if (threads === undefined) { return "" }
    let signature = ""
    for (const thread of threads) {
        for (const reply of inputs.repliesByThread.get(thread.id) ?? []) {
            signature += `${thread.id}\u0000${reply.id}\u0000${reply.body}\u0000`
        }
    }
    return signature
}

export function fileSlotSignature(file: DiffFile, inputs: FileSlotInputs): readonly unknown[] {
    const key = fileKey(file)
    const { reference } = inputs
    return [
        file,
        inputs.byPath.get(key),
        fileHunkStates(inputs, key),
        inputs.pending.get(key),
        hunkPendingOf(inputs.hunkPending, key),
        inputs.includePending.get(key),
        inputs.failed.get(key),
        inputs.threads.get(key),
        replySignature(inputs, key),
        inputs.linked.has(key),
        inputs.inlineAffordances,
        // Only the file holding the open editor rebuilds when it moves or
        // its range changes, and only the file being dragged over while a
        // drag chooses lines.
        inputs.composing?.path === key ? inputs.composing.side : null,
        inputs.composing?.path === key ? inputs.composing.line : null,
        inputs.composing?.path === key ? (inputs.composing.startLine ?? null) : null,
        inputs.selecting?.path === key ? inputs.selecting.side : null,
        inputs.selecting?.path === key ? inputs.selecting.startLine : null,
        inputs.selecting?.path === key ? inputs.selecting.line : null,
        inputs.inlineDrafts.get(key),
        inputs.unplacedInline.get(key),
        reference.provider,
        reference.owner,
        reference.repo,
        reference.number,
        inputs.page,
        inputs.head,
        inputs.base,
    ]
}

/// A comment's first line of prose as plain text, for the one-line heading a
/// folded comment keeps: Markdown's marks are dropped, a link or image reads
/// as its text, and a long line is cut at a word. Empty when the body holds
/// no prose. The result is untrusted text, never markup.
export function commentExcerpt(body: string, limit = 140): string {
    for (const raw of body.split("\n")) {
        const line = raw
            .replace(/^\s*(?:[#>]+|[-*+]|\d+[.)])\s+/, "")
            .replace(/!?\[([^\]]*)\]\([^)]*\)/g, "$1")
            .replace(/[*_`~]+/g, "")
            .replace(/\s+/g, " ")
            .trim()
        if (line === "" || /^[-=]+$/.test(line)) { continue }
        if (line.length <= limit) { return line }
        const cut = line.slice(0, limit)
        const space = cut.lastIndexOf(" ")
        return `${(space > limit / 2 ? cut.slice(0, space) : cut).trimEnd()}…`
    }
    return ""
}

/// The one or two letters that stand for an author where a provider's picture
/// would: the first letters of the first and last words of a display name, or
/// the first letter of a login. A deleted account has none.
export function authorInitials(author: string | null): string {
    const words = (author ?? "").split(/[\s._-]+/).filter((word) => /^[\p{L}\p{N}]/u.test(word))
    if (words.length === 0) { return "?" }
    const first = Array.from(words[0])[0]
    const last = words.length > 1 ? Array.from(words[words.length - 1])[0] : ""
    return (first + last).toUpperCase()
}

/// A hue, 0–359, that is the same for the same author every time, so one
/// speaker keeps one tint through a conversation.
export function authorHue(author: string | null): number {
    let hash = 0
    for (const char of author ?? "") { hash = (hash * 31 + (char.codePointAt(0) ?? 0)) % 360 }
    return hash
}

// ---- The rail's commits ------------------------------------------------------

/// The shortest commit prefix taken as naming a commit, as git abbreviates
/// one; BitBucket names a pull request's commits by 12.
const SHORT_COMMIT = 7

/// Whether two names of a commit name the same one: equal ignoring case, or
/// one a prefix of the other of at least seven characters. A BitBucket mark
/// carries the payload's short hash while the commits list carries full
/// ones.
export function sameCommit(a: string, b: string): boolean {
    const [shorter, longer] = a.length <= b.length ? [a, b] : [b, a]
    if (shorter.length < SHORT_COMMIT) { return false }
    return longer.toLowerCase().startsWith(shorter.toLowerCase())
}

/// Which of the rail's commits are new since the reader last looked
/// (`pull-request-viewer`: *Pull-Request Commit Reads*; design D4). The
/// commits come newest first: every one before the commit the last mark was
/// made at is new. With no mark nothing is new. With a mark at a commit the
/// list does not hold, it depends on whether the list is the whole history:
/// when the provider holds more (`total` past the list, or not counted), the
/// mark lies past the list and every listed commit is new (`pastTheList`);
/// when it holds no more, the mark's commit was rewritten away, nothing is
/// new and the history changed since the mark.
export interface CommitMarks {
    fresh: ReadonlySet<string>
    historyChanged: boolean
    pastTheList: boolean
}

const NO_MARKS: CommitMarks = { fresh: new Set(), historyChanged: false, pastTheList: false }

export function commitMarks(
    commits: readonly Pick<PullRequestCommit, "id">[],
    lastMarkedHead: string | null,
    total: number | null,
): CommitMarks {
    if (lastMarkedHead === null) { return NO_MARKS }
    const at = commits.findIndex((commit) => sameCommit(commit.id, lastMarkedHead))
    if (at >= 0) {
        return { fresh: new Set(commits.slice(0, at).map((commit) => commit.id)), historyChanged: false, pastTheList: false }
    }
    if (total === null || total > commits.length) {
        return { fresh: new Set(commits.map((commit) => commit.id)), historyChanged: false, pastTheList: true }
    }
    return { fresh: new Set(), historyChanged: true, pastTheList: false }
}

/// What the rail says when its last-mark commit is not among the commits and
/// the list is the whole history.
export const HISTORY_CHANGED_TEXT =
    "The history changed since your last mark, so no commit is marked new."

/// The rail's count of new commits, said once above the list: "1 new commit
/// since your last mark", "More than 50 new commits since your last mark"
/// when the mark lies past the list, or null when none is new.
export function freshCommitsText(count: number, pastTheList = false): string | null {
    if (count <= 0) { return null }
    if (pastTheList) { return `More than ${count} new ${count === 1 ? "commit" : "commits"} since your last mark` }
    return count === 1 ? "1 new commit since your last mark" : `${count} new commits since your last mark`
}

/// What the rail says when the provider holds more commits than it lists,
/// beside the way to the pull request's page: "Showing the newest 100 of 240
/// commits.", or "Showing the newest 50 commits." when the provider named more
/// without counting them; null when the list is the whole history.
export function commitsShownText(shown: number, total: number | null): string | null {
    if (total === null) { return `Showing the newest ${shown} ${shown === 1 ? "commit" : "commits"}.` }
    if (total <= shown) { return null }
    return `Showing the newest ${shown} of ${total} commits.`
}

/// A commit's age in the rail, in the header's words, or null when the
/// provider gave no time for it.
export function commitAge(committedAtUnix: number, nowUnix: number): string | null {
    return committedAtUnix > 0 ? ageText(committedAtUnix, nowUnix) : null
}

/// A commit's short id, as the rail and the header name a commit.
export function shortCommit(id: string): string {
    return id.slice(0, SHORT_COMMIT)
}

/// Each provider's own site, the only place a commit's page may lead
/// (`pull-request-viewer`: *Pull-Request Commit Reads*). The service keeps no
/// other, and the rail checks again before it offers one.
const COMMIT_PAGE_PREFIX: Record<PullRequestProvider, string> = {
    github: "https://github.com/",
    bitbucket: "https://bitbucket.org/",
}

/// The commit's page on its provider, when it has one on the provider's own
/// site; null otherwise, and the commit is listed without a link.
export function commitPage(provider: PullRequestProvider, url: string | null): string | null {
    return url !== null && url.startsWith(COMMIT_PAGE_PREFIX[provider]) ? url : null
}

/// The heading of the rail's placeholder whenever its commits cannot be
/// shown, whatever the reason: "No commits" would read as an empty pull
/// request, which only an empty list is.
export const COMMITS_UNAVAILABLE_TITLE = "Commits unavailable"

/// What the rail says while the view has no detail and has not said why: the
/// commits are read for the detail the view shows.
export const COMMITS_AWAIT_DETAIL_TEXT = "Commits show once the pull request is read."

/// Why the rail shows no commits, in its placeholder (`commit-graph`:
/// *Commit-Graph Rail Pane*): a failed read by its reason, a deferral naming
/// the time of day the rail reads again, as `fileFailureText` names one.
export function commitsFailureText(
    provider: PullRequestProvider,
    reason: FileReadFailure,
    untilUnix: number | null,
    clock: (unixSeconds: number) => string = clockTime,
): string {
    const name = PROVIDER_NAMES[provider]
    switch (reason) {
        case "deferred":
            return untilUnix === null
                ? `${name}'s rate limit holds. Show the pull request again later.`
                : `${name}'s rate limit holds until ${clock(untilUnix)}. Its commits show after then.`
        case "unauthenticated":
            return `${name} refused the credential. Check ${SETTINGS_INTEGRATIONS}.`
        case "unavailable":
        case "redirected":
            return `${name} did not give this pull request's commits.`
        case "refused":
            return `${name} is switched off.`
        case "transient":
            return `${name} did not answer. Show the pull request again to retry.`
    }
}

/// What the rail says when the service answers that the pull request changed
/// since the view read it: the view's next read brings the commits.
export const COMMITS_CHANGED_TEXT =
    "This pull request changed since it was read. Refresh it to see its commits."

