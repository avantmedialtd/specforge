import { useEffect, useRef, useState, type ReactNode } from "react"
import { getPullRequestCommits, isWeb, openPullRequest, openPullRequestLink } from "../api"
import {
    COMMITS_AWAIT_DETAIL_TEXT,
    COMMITS_CHANGED_TEXT,
    COMMITS_UNAVAILABLE_TITLE,
    commitAge,
    commitMarks,
    commitPage,
    commitsFailureText,
    commitsShownText,
    freshCommitsText,
    HISTORY_CHANGED_TEXT,
    nowUnix,
    PROVIDER_NAMES,
    referenceKey,
    shortCommit,
} from "../pullRequestView"
import { useShownPullRequest, type ShownPullRequest } from "../pullRequestShown"
import type { PullRequestAddress } from "../routing/address"
import type { PullRequestResolution } from "../routing/resolve"
import type {
    PullRequestCommit,
    PullRequestCommitsOutcome,
    PullRequestProvider,
    PullRequestReference,
} from "../types"
import { EmptyState } from "./EmptyState"
import { EscapedText } from "./EscapedText"
import { LinkFailureToast, type LinkFailureHandle } from "./LinkFailureToast"

/// The rail while the center pane shows a pull request (`commit-graph`:
/// *Commit-Graph Rail Pane*; `pull-request-viewer`: *Pull-Request Commit
/// Reads*): its commits, newest first, read once for the commits the view
/// rendered, and a placeholder saying why while they are unavailable. It never
/// shows the graph of the repository whose group holds the pull request's row.
///
/// It reads nothing until the view has read the pull request, nothing while
/// the view shows no detail, nothing for a pull request its provider no
/// longer lists, and, being mounted only while the rail is shown, nothing
/// while the rail is hidden.
export function PullRequestCommitsRail({
    address,
    resolution,
}: {
    address: PullRequestAddress
    resolution: PullRequestResolution["status"]
}) {
    const shown = useShownPullRequest()
    const name = PROVIDER_NAMES[address.provider]
    switch (resolution) {
        case "pending":
            return <div className="detail-pane-status">Loading…</div>
        case "providerOff":
            return <Unavailable body={`${name} is switched off.`} />
        case "unavailable":
            return <Unavailable body={`${name}'s pull requests can't be read, so this one's commits aren't either.`} />
        case "notListed":
            return <Unavailable body={`${name} no longer lists this pull request, so its commits aren't read.`} />
        case "listed":
            break
    }
    if (!shown || referenceKey(shown.reference) !== referenceKey(address)) {
        return <div className="detail-pane-status">Loading commits…</div>
    }
    if (shown.commits === null) {
        return shown.notice === null
            ? <div className="detail-pane-status">{COMMITS_AWAIT_DETAIL_TEXT}</div>
            : <Unavailable body={shown.notice} />
    }
    return <ReadCommits key={readKey(shown.reference, shown.commits)} shown={shown} commits={shown.commits} />
}

/// The placeholder whenever the commits cannot be shown, whatever the reason.
function Unavailable({ body }: { body: string }) {
    return <EmptyState title={COMMITS_UNAVAILABLE_TITLE} body={body} />
}

/// One commits read per pull request and commits: the view's re-read at the
/// same commits reads nothing new, and one at new commits starts afresh.
function readKey(reference: PullRequestReference, commits: { head: string; base: string }): string {
    return `${referenceKey(reference)}@${commits.head}..${commits.base}`
}

/// A little past the deferral's end, so the read it schedules is admitted.
const RETRY_SLACK_MS = 1000

function ReadCommits({ shown, commits }: { shown: ShownPullRequest; commits: { head: string; base: string } }) {
    const [outcome, setOutcome] = useState<PullRequestCommitsOutcome | null>(null)
    // Bumped when a deferral ends, which reads again.
    const [attempt, setAttempt] = useState(0)
    const { reference } = shown
    const { provider, owner, repo, number } = reference
    const { head, base } = commits
    // By the reference's fields, not the object: a republished value (a new
    // mark) reads nothing again.
    useEffect(() => {
        let live = true
        getPullRequestCommits({ provider, owner, repo, number }, head, base).then(
            (answer) => { if (live) { setOutcome(answer) } },
            (err: unknown) => {
                console.warn("failed to read the pull request's commits", err)
                if (live) { setOutcome({ kind: "failed", reason: "transient", untilUnix: null }) }
            },
        )
        return () => { live = false }
    }, [provider, owner, repo, number, head, base, attempt])
    // A deferral names when reading is possible again: read then, on a timer
    // (an animation frame stalls in a hidden window).
    const retryAt = outcome?.kind === "failed" && outcome.reason === "deferred" ? outcome.untilUnix : null
    useEffect(() => {
        if (retryAt === null) { return }
        const timer = setTimeout(
            () => setAttempt((n) => n + 1),
            Math.max(0, retryAt * 1000 - Date.now()) + RETRY_SLACK_MS,
        )
        return () => clearTimeout(timer)
    }, [retryAt])
    const now = useMinuteClock()

    if (outcome === null) {
        return <div className="detail-pane-status">Loading commits…</div>
    }
    switch (outcome.kind) {
        case "changed":
            return <Unavailable body={COMMITS_CHANGED_TEXT} />
        case "failed":
            return <Unavailable body={commitsFailureText(reference.provider, outcome.reason, outcome.untilUnix)} />
        case "commits":
            return (
                <PullRequestCommitList
                    commits={outcome.commits}
                    total={outcome.total}
                    shown={shown}
                    nowUnix={now}
                />
            )
    }
}

/// The commits as the rail lists them: a line saying which are new since the
/// reader's last mark, or that the history changed since it; each commit's
/// short id, headline (escaped, a link to its page on the provider's own
/// site), author and age, the new ones marked; and, when the provider holds
/// more than the list, how many are shown with the way to the pull request's
/// page.
export function PullRequestCommitList({
    commits,
    total,
    shown,
    nowUnix: now,
}: {
    commits: PullRequestCommit[]
    total: number | null
    shown: ShownPullRequest
    nowUnix: number
}) {
    const { reference, lastMarkedHead, page } = shown
    // A failed desktop open says so as a markdown link's does.
    const toastRef = useRef<LinkFailureHandle>(null)
    const reportFailure = (target: string) => (err: unknown) => {
        console.warn(`failed to open ${target}`, err)
        toastRef.current?.report()
    }
    if (commits.length === 0) {
        return <EmptyState title="No commits" body="This pull request has no commits to list." />
    }
    const marks = commitMarks(commits, lastMarkedHead, total)
    const fresh = freshCommitsText(marks.fresh.size, marks.pastTheList)
    const notice = marks.historyChanged ? HISTORY_CHANGED_TEXT : fresh
    const more = commitsShownText(commits.length, total)
    return (
        <div className="pr-commits-rail">
            <div className="pr-commits-heading">
                <span className="pr-commits-title">Commits</span>
                <span className="pr-commits-count">{total ?? commits.length}</span>
            </div>
            {notice && <p className="pr-commits-notice">{notice}</p>}
            <ol className="pr-commits-list">
                {commits.map((commit) => {
                    const isNew = marks.fresh.has(commit.id)
                    const age = commitAge(commit.committedAtUnix, now)
                    const href = commitPage(reference.provider, commit.url)
                    const headline = <EscapedText text={commit.headline === "" ? "(no message)" : commit.headline} />
                    return (
                        <li key={commit.id} className={`pr-commit${isNew ? " pr-commit--new" : ""}`}>
                            <div className="pr-commit-line">
                                <code className="pr-commit-id">{shortCommit(commit.id)}</code>
                                {isNew && <span className="pr-commit-new">New</span>}
                            </div>
                            <div className="pr-commit-headline">
                                {href
                                    ? <CommitLink href={href} reference={reference} onFailure={reportFailure(href)}>{headline}</CommitLink>
                                    : headline}
                            </div>
                            {(commit.author !== null || age !== null) && (
                                <div className="pr-commit-meta">
                                    {commit.author !== null && <EscapedText text={commit.author} />}
                                    {commit.author !== null && age !== null && " · "}
                                    {age}
                                </div>
                            )}
                        </li>
                    )
                })}
            </ol>
            {more && (
                <p className="pr-commits-more">
                    {more}
                    {page && <> <PageLink page={page} reference={reference} provider={reference.provider}
                        onFailure={reportFailure(page.url)} /></>}
                </p>
            )}
            <LinkFailureToast ref={toastRef} />
        </div>
    )
}

/// A commit's page on its provider, as the view opens a link out of pull-request
/// content (`pull-request-viewer`: *Desktop Link Opener*): through
/// `openPullRequestLink` on the desktop, never navigating the window, and as an
/// opener-isolated new tab in the browser skin. `href` has passed `commitPage`.
function CommitLink({
    href,
    reference,
    onFailure,
    children,
}: {
    href: string
    reference: PullRequestReference
    onFailure: (err: unknown) => void
    children: ReactNode
}) {
    if (isWeb()) {
        return <a className="pr-commit-link" href={href} target="_blank" rel="noopener noreferrer">{children}</a>
    }
    return (
        <a
            className="pr-commit-link"
            href={href}
            onClick={(event) => {
                event.preventDefault()
                openPullRequestLink(reference, href).catch(onFailure)
            }}
        >
            {children}
        </a>
    )
}

/// The pull request's page on its provider, which lists every commit: as the
/// header's provider control opens it.
function PageLink({
    page,
    reference,
    provider,
    onFailure,
}: {
    page: NonNullable<ShownPullRequest["page"]>
    reference: PullRequestReference
    provider: PullRequestProvider
    onFailure: (err: unknown) => void
}) {
    const label = `See them all on ${PROVIDER_NAMES[provider]}`
    if (isWeb()) {
        return <a className="pr-commits-page" href={page.url} target="_blank" rel="noopener noreferrer">{label}</a>
    }
    const open = () => {
        const opening = page.through === "snapshot" ? openPullRequest(page.url) : openPullRequestLink(reference, page.url)
        opening.catch(onFailure)
    }
    return <button type="button" className="pr-commits-page" onClick={open}>{label}</button>
}

/// The clock the ages are said against, said again every minute while shown,
/// by a timer (an animation frame stalls in a hidden window), and as the window
/// shows again, as the header's read age is.
function useMinuteClock(): number {
    const [now, setNow] = useState(nowUnix)
    useEffect(() => {
        const tick = () => setNow(nowUnix())
        const timer = setInterval(tick, 60_000)
        const shownAgain = () => { if (document.visibilityState === "visible") { tick() } }
        document.addEventListener("visibilitychange", shownAgain)
        return () => {
            clearInterval(timer)
            document.removeEventListener("visibilitychange", shownAgain)
        }
    }, [])
    return now
}
