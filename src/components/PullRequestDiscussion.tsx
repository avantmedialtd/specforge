import type { ReactNode } from "react"
import { threadPlace } from "../pullRequestView"
import type { PullRequestReference, ReviewThread } from "../types"
import { EscapedText } from "./DiffView"
import { CommentBlock } from "./PullRequestComment"
import { ThreadResolution, useThreadFold } from "./PullRequestStateActions"

export type ThreadFilter = "all" | "unresolved" | "outdated"

export function PullRequestDiscussion({
    threads, reference, filter, onFilter, onJump, children,
}: {
    threads: readonly ReviewThread[]
    reference: PullRequestReference
    filter: ThreadFilter
    onFilter: (filter: ThreadFilter) => void
    onJump: (thread: ReviewThread) => void
    children: ReactNode
}) {
    const shown = threads.filter((thread) => filter === "all" ||
        (filter === "unresolved" && !thread.resolved) || (filter === "outdated" && thread.outdated))
    const unresolved = threads.filter((thread) => !thread.resolved).length
    return <>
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
            {shown.length === 0 && <p className="pull-request-view-empty">No matching threads.</p>}
            <ol className="pr-thread-index">
                {shown.map((thread) =>
                    <ThreadIndexEntry key={thread.id} thread={thread} reference={reference} onJump={onJump} />)}
            </ol>
        </section>
    </>
}

/// One entry: its heading, then the whole conversation and Resolve
/// conversation after the last comment, folded away while resolved.
function ThreadIndexEntry({ thread, reference, onJump }: {
    thread: ReviewThread
    reference: PullRequestReference
    onJump: (thread: ReviewThread) => void
}) {
    const fold = useThreadFold(thread, false)
    const replies = Math.max(0, thread.comments.length - 1)
    return <li className={`pr-thread-entry${fold.folded ? " pr-thread-entry--folded" : ""}`}>
        <div className="pr-thread-head">
            <span className="pr-thread-path"><EscapedText text={thread.path} /> · {threadPlace(thread)}</span>
            <span className="pr-thread-meta">{thread.resolved ? "Resolved" : "Unresolved"}
                {thread.outdated ? " · Outdated" : ""} · {replies} {replies === 1 ? "reply" : "replies"}</span>
            <span className="pr-thread-head-actions">
                {fold.toggle}
                <button type="button" className="pr-thread-jump" onClick={() => onJump(thread)}>
                    Jump to thread →
                </button>
            </span>
        </div>
        <div className="pr-thread-body" {...fold.body}>
            {thread.comments.length === 0
                ? <p className="pull-request-view-empty">This comment was deleted.</p>
                : <ol className="pull-request-view-entries">
                    {thread.comments.map((comment) => <li key={comment.id}>
                        <CommentBlock comment={comment} review={null} reference={reference} />
                    </li>)}
                </ol>}
            <div className="pull-request-thread-actions">
                <ThreadResolution thread={thread} />
            </div>
        </div>
    </li>
}
