import { useEffect, useId, useLayoutEffect, useRef, useState } from "react"
import type { ArtifactRead, ArtifactReads } from "../hooks/useArtifactReads"
import {
    artifactsToRead, escapedPlain, STATUS_LABELS, taskProgress, taskProgressText,
    type ChangeArtifact, type TouchedChange,
} from "../pullRequestChange"
import type { PullRequestReference } from "../types"
import { TaskProgress } from "./changeMarks"
import { EscapedText } from "./EscapedText"
import { MarkdownView } from "./MarkdownView"

/// An artifact another part of the view asks the tab to show: its change,
/// and the file's key in the diff.
export interface ShownArtifact {
    id: string
    path: string
}

/// The Change tab (`pr-review-workspace`: *The Change Tab*): the pull
/// request's own OpenSpec changes, one at a time, each artifact it adds or
/// modifies rendered as of the head commit in the pull-request Markdown mode,
/// which is the guard for text the pull request carries. An artifact that
/// arrived whole in the diff renders from it; any other is read once per
/// commits, while the tab shows, through the view's reads, which the Tasks tab's
/// Tasks share. Nothing here writes.
export function PullRequestChangeTab({
    changes, reference, reads, visible, show, onShown, onDiff,
}: {
    /// The changes the pull request touches, by name; never empty.
    changes: readonly TouchedChange[]
    reference: PullRequestReference
    /// The view's artifact reads, at the commits it rendered.
    reads: ArtifactReads
    /// Whether the tab shows: reads go only while it does.
    visible: boolean
    /// An artifact to choose the change of and scroll to, once.
    show: ShownArtifact | null
    onShown: () => void
    /// Selects the file the path names in Files.
    onDiff: (path: string) => void
}) {
    const [chosen, setChosen] = useState<string | null>(null)
    const change = changes.find((candidate) => candidate.id === chosen) ?? changes[0]
    const selectorId = useId()
    const rootRef = useRef<HTMLElement>(null)

    const { request, held } = reads
    const pending = change && visible
        ? artifactsToRead(change, (path) => path, (path) => held(path) || reads.stateOf(path) !== null) : []
    const wanted = pending.map((artifact) => artifact.path).join("\n")
    useEffect(() => {
        if (wanted) { request(wanted.split("\n")) }
    }, [wanted, request])

    // The asked-for artifact: its change first, then, once that change's
    // sections are in the page, its section at the top with focus on it.
    useLayoutEffect(() => {
        if (!show || !visible) { return }
        if (change?.id !== show.id && changes.some((candidate) => candidate.id === show.id)) {
            setChosen(show.id)
            return
        }
        const target = Array.from(rootRef.current?.querySelectorAll<HTMLElement>("[data-artifact-path]") ?? [])
            .find((section) => section.getAttribute("data-artifact-path") === show.path)
        target?.scrollIntoView?.({ block: "start" })
        target?.focus?.({ preventScroll: true })
        onShown()
    }, [show, visible, change, changes, onShown])

    if (!change) { return null }
    let archiveNote: string | null = null
    if (change.archivedHere) { archiveNote = "archived here" } else if (change.archived) { archiveNote = "archived" }
    return (
        <section ref={rootRef} className="pull-request-view-section pr-change" aria-labelledby={`${selectorId}-heading`}>
            <div className="pr-section-toolbar">
                <h2 className="pull-request-view-heading" id={`${selectorId}-heading`}>
                    OpenSpec change{" "}
                    <span className="pr-change-name"><EscapedText text={change.id} /></span>
                    {archiveNote && <>{" "}<span className="pr-section-count-note">{archiveNote}</span></>}
                </h2>
                {changes.length > 1 && (
                    <label className="pr-change-selector">Change{" "}
                        <select value={change.id} onChange={(event) => setChosen(event.currentTarget.value)}>
                            {changes.map((candidate) => (
                                <option key={candidate.id} value={candidate.id}>{escapedPlain(candidate.id)}</option>
                            ))}
                        </select>
                    </label>
                )}
            </div>
            {change.artifacts.length === 0 && (
                <p className="pull-request-view-empty">This pull request changes none of this change's artifacts.</p>
            )}
            {change.artifacts.map((artifact) => (
                <ArtifactSection key={artifact.path} artifact={artifact} reference={reference}
                    text={reads.textOf(artifact)} read={reads.stateOf(artifact.path)}
                    onDiff={onDiff} onRetry={reads.retry} />
            ))}
        </section>
    )
}

function ArtifactSection({ artifact, reference, text, read, onDiff, onRetry }: {
    artifact: ChangeArtifact
    reference: PullRequestReference
    text: string | null
    read: ArtifactRead | null
    onDiff: (path: string) => void
    onRetry: (path: string) => void
}) {
    const headingId = useId()
    const progress = artifact.kind === "tasks" && text !== null ? taskProgress(text) : null
    const progressText = progress ? taskProgressText(progress) : null
    const path = escapedPlain(artifact.path)
    const diff = (label: string) => (
        <button type="button" className="pull-request-view-action pr-change-diff"
            aria-label={`${label}: ${path}`} title={`Open ${path} in Files`}
            onClick={() => onDiff(artifact.path)}>{label}</button>
    )
    let body
    if (artifact.status === "deleted") {
        body = <p className="pull-request-view-empty">Deleted by this pull request.</p>
    } else if (text !== null) {
        // Text the pull request carries: the pull-request mode, with no
        // image read, since no published body names it.
        body = <MarkdownView content={text} pullRequest={reference} pullRequestPublished={false} />
    } else if (read?.status === "failed") {
        body = (
            <p className="pr-change-failure" role="status">
                {read.text}{" "}
                {read.retry && <button type="button" className="pull-request-view-action"
                    onClick={() => onRetry(artifact.path)}>Try again</button>}{" "}
                {diff("Show the diff")}
            </p>
        )
    } else {
        body = <p className="detail-pane-status">Loading…</p>
    }
    return (
        <article className="pr-change-artifact" aria-labelledby={headingId}
            data-artifact-path={artifact.path} tabIndex={-1}>
            <header className="pr-change-artifact-head">
                <h3 className="pr-change-artifact-name" id={headingId}><EscapedText text={artifact.name} /></h3>
                <span className="chip chip--muted">{STATUS_LABELS[artifact.status]}</span>
                {progress && progressText && (
                    <span className="pr-change-tasks">
                        {/* The meter shows work under way only (`visual-identity`:
                            *Task Progress Meter*); the words say when it is done. */}
                        {progress.completed < progress.total && <span aria-hidden="true">
                            <TaskProgress completed={progress.completed} total={progress.total} label={progressText} />
                        </span>}
                        <span>{progressText}</span>
                    </span>
                )}
                {diff("Diff")}
            </header>
            <div className="pr-change-artifact-body">{body}</div>
        </article>
    )
}
