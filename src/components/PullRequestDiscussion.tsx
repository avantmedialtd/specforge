import { useMemo, type ReactNode } from "react"
import { threadPlace } from "../pullRequestView"
import { SuggestionHost } from "../pullRequestMarkdown"
import { fileAtPath, threadReplacedLines } from "../reviewAnchors"
import type { DiffFile, PullRequestReference, ReviewThread } from "../types"
import { EscapedText } from "./DiffView"
import { CommentBlock } from "./PullRequestComment"
import { ThreadReply } from "./PullRequestCommentEditor"
import { ThreadResolution, useThreadFold } from "./PullRequestStateActions"

export type ThreadFilter = "all" | "unresolved" | "outdated"

export function PullRequestDiscussion({
    threads, files, reference, filter, onFilter, onJump, threadNotice = null, children,
}: {
    threads: readonly ReviewThread[]
    files: readonly DiffFile[]
    reference: PullRequestReference
    filter: ThreadFilter
    onFilter: (filter: ThreadFilter) => void
    onJump: (thread: ReviewThread) => void
    /// What the host says under the thread index's heading, such as the
    /// threads the read left out.
    threadNotice?: ReactNode
    children: ReactNode
}) {
    const shown = useMemo(() => threads
        .filter((thread) => filter === "all" ||
            (filter === "unresolved" && !thread.resolved) || (filter === "outdated" && thread.outdated))
        .map((thread) => ({
            thread,
            latest: thread.comments.reduce((time, comment) => Math.max(time, comment.postedAtUnix), 0),
        }))
        .sort((a, b) => b.latest - a.latest), [threads, filter])
    const unresolved = threads.filter((thread) => !thread.resolved).length
    const toThreads = () => {
        const index = document.getElementById("pr-thread-index")
        index?.scrollIntoView({ block: "start" })
        index?.focus({ preventScroll: true })
    }
    return <>
        {/* The threads follow the whole conversation, however long it runs;
            the unresolved ones are what the tab's count sent the reader for. */}
        {threads.length > 0 && <nav className="pr-discussion-nav" aria-label="Discussion sections">
            <button type="button" className="pr-discussion-jump" onClick={toThreads}>
                {unresolved > 0
                    ? `${unresolved} unresolved review ${unresolved === 1 ? "thread" : "threads"} ↓`
                    : `Review threads (${threads.length}) ↓`}
            </button>
        </nav>}
        {children}
        <section className="pull-request-view-section" id="pr-thread-index" tabIndex={-1}>
            <div className="pr-section-toolbar">
                <h2 className="pull-request-view-heading">
                    Review threads
                    {threads.length > 0 && <>
                        {" "}<span className="pr-section-count">{threads.length}</span>
                        {unresolved > 0 && <>
                            {" "}<span className="pr-section-count-note">{unresolved} unresolved</span>
                        </>}
                    </>}
                </h2>
                <label>Show threads{" "}
                    <select value={filter} onChange={(event) => onFilter(event.currentTarget.value as ThreadFilter)}>
                        <option value="all">All</option>
                        <option value="unresolved">Unresolved</option>
                        <option value="outdated">Outdated</option>
                    </select>
                </label>
            </div>
            {threadNotice}
            {shown.length === 0 && <p className="pull-request-view-empty">No matching threads.</p>}
            <ol className="pr-thread-index pr-thread-index--cards">
                {shown.map(({ thread }) =>
                    <ThreadIndexEntry key={thread.id} thread={thread} reference={reference} onJump={onJump}
                        file={fileAtPath(files, thread.path)} />)}
            </ol>
        </section>
    </>
}

/// One entry: its heading, then the whole conversation, and Reply and
/// Resolve conversation after the last comment, as in Files (*The Thread
/// Index Acts as Files Does*); folded away while resolved.
function ThreadIndexEntry({ thread, reference, onJump, file }: {
    thread: ReviewThread
    reference: PullRequestReference
    onJump: (thread: ReviewThread) => void
    file: DiffFile | undefined
}) {
    const replaced = useMemo(() => threadReplacedLines(thread, file, reference.provider),
        [thread, file, reference.provider])
    const fold = useThreadFold(thread)
    const replyCount = Math.max(0, thread.comments.length - 1)
    const state = thread.resolved ? "resolved" : "unresolved"
    return <li className={`pr-thread-entry pr-thread-entry--${state}${fold.folded ? " pr-thread-entry--folded" : ""}`}>
        <div className="pr-thread-head">
            <span className="pr-thread-path"><EscapedText text={thread.path} /> · {threadPlace(thread)}</span>
            <span className="pr-thread-meta">
                <span className={`pr-thread-state pr-thread-state--${state}`}>
                    {thread.resolved ? "Resolved" : "Unresolved"}
                </span>
                {thread.outdated && <span className="pr-thread-state">Outdated</span>}
                <span>{replyCount} {replyCount === 1 ? "reply" : "replies"}</span>
            </span>
            <span className="pr-thread-head-actions">
                {fold.toggle}
                <button type="button" className="pr-thread-jump" onClick={() => onJump(thread)}>
                    Jump to thread →
                </button>
            </span>
        </div>
        <div className="pr-thread-body" {...fold.body}>
            {thread.comments.length === 0 && <p className="pull-request-view-empty">This comment was deleted.</p>}
            {thread.comments.length > 0 && <SuggestionHost lines={replaced}>
                <ol className="pull-request-view-entries">
                    {thread.comments.map((comment) => <li key={comment.id}>
                        <CommentBlock comment={comment} review={null} reference={reference} />
                    </li>)}
                </ol>
            </SuggestionHost>}
            <div className="pull-request-thread-actions">
                <ThreadReply thread={thread} />
                <ThreadResolution thread={thread} />
            </div>
        </div>
    </li>
}
