import { useEffect, useId, useRef, useState } from "react"
import { getPullRequestFileText } from "../api"
import {
    artifactReadFailureText, artifactReadKey, artifactsToRead, escapedPlain, keepArtifactText, readArtifactText,
    readRetryable, STATUS_LABELS, taskProgress, taskProgressText, textOfLines, wholeAddedText,
    type ChangeArtifact, type TouchedChange,
} from "../pullRequestChange"
import { FILE_CHANGED_TEXT } from "../pullRequestView"
import type { PullRequestReference } from "../types"
import { TaskProgress } from "./changeMarks"
import { EscapedText } from "./EscapedText"
import { prettifyError } from "./errors"
import { MarkdownView } from "./MarkdownView"

/// A read this tab sent: under way, answered with the artifact's text, or
/// failed with the words it says beside the file's diff, and whether the
/// reader may try it again.
type ReadState =
    | { status: "reading" }
    | { status: "read"; text: string }
    | { status: "failed"; text: string; retry: boolean }

/// The Change tab (`pr-review-workspace`: *The Change Tab*): the pull
/// request's own OpenSpec changes, one at a time, each artifact it adds or
/// modifies rendered as of the head commit in the pull-request Markdown mode,
/// which is the guard for text the pull request carries. An artifact that
/// arrived whole in the diff renders from it; any other is read once per
/// commits, while the tab shows. A read's answer is held here; the session's
/// cache of answers only spares a reopened view the read. Nothing here writes.
export function PullRequestChangeTab({
    changes, reference, head, base, fork, visible, onDiff, onChanged,
}: {
    /// The changes the pull request touches, by name; never empty.
    changes: readonly TouchedChange[]
    reference: PullRequestReference
    /// The commits the view rendered, which every read names.
    head: string
    base: string
    /// Whether the pull request comes from a fork, which words a failure.
    fork: boolean
    /// Whether the tab shows: reads go only while it does.
    visible: boolean
    /// Selects the file the path names in Files.
    onDiff: (path: string) => void
    /// The service answered that the pull request changed: read it again.
    onChanged: () => void
}) {
    const [chosen, setChosen] = useState<string | null>(null)
    const change = changes.find((candidate) => candidate.id === chosen) ?? changes[0]
    const [reads, setReads] = useState<ReadonlyMap<string, ReadState>>(new Map())
    // What this tab has asked for, so a second run of the effect, or a
    // render before an answer, asks nothing twice. Only Try again takes a
    // key out, and only the reader presses it.
    const asked = useRef(new Set<string>())
    const [attempt, setAttempt] = useState(0)
    const selectorId = useId()
    const keyOf = (path: string) => artifactReadKey(reference, head, base, path)

    const held = (key: string) => reads.get(key)?.status === "read"
    const pending = change && visible ? artifactsToRead(change, keyOf, held) : []
    const wanted = pending.map((artifact) => artifact.path).join("\n")
    useEffect(() => {
        if (!wanted) { return }
        for (const path of wanted.split("\n")) {
            const key = artifactReadKey(reference, head, base, path)
            if (asked.current.has(key)) { continue }
            asked.current.add(key)
            const settle = (state: ReadState) => setReads((previous) => new Map(previous).set(key, state))
            settle({ status: "reading" })
            getPullRequestFileText(reference, path, head, base).then((outcome) => {
                switch (outcome.kind) {
                    case "text": {
                        const text = textOfLines(outcome.lines)
                        keepArtifactText(key, text)
                        settle({ status: "read", text })
                        return
                    }
                    case "changed":
                        settle({ status: "failed", text: FILE_CHANGED_TEXT, retry: false })
                        onChanged()
                        return
                    case "failed":
                        settle({
                            status: "failed",
                            text: artifactReadFailureText(reference.provider, outcome.reason, outcome.untilUnix, fork),
                            retry: readRetryable(outcome.reason),
                        })
                }
            }, (err: unknown) => {
                settle({
                    status: "failed",
                    text: err instanceof Error ? err.message : prettifyError(err),
                    retry: readRetryable("transport"),
                })
            })
        }
    }, [wanted, attempt, reference, head, base, fork, onChanged])

    const retry = (path: string) => {
        const key = keyOf(path)
        asked.current.delete(key)
        setReads((previous) => {
            const next = new Map(previous)
            next.delete(key)
            return next
        })
        setAttempt((count) => count + 1)
    }

    if (!change) { return null }
    let archiveNote: string | null = null
    if (change.archivedHere) { archiveNote = "archived here" } else if (change.archived) { archiveNote = "archived" }
    return (
        <section className="pull-request-view-section pr-change" aria-labelledby={`${selectorId}-heading`}>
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
            {change.artifacts.map((artifact) => {
                const key = keyOf(artifact.path)
                const read = reads.get(key) ?? null
                return (
                    <ArtifactSection key={artifact.path} artifact={artifact} reference={reference}
                        text={artifactText(artifact, read, readArtifactText(key))}
                        read={read} onDiff={onDiff} onRetry={retry} />
                )
            })}
        </section>
    )
}

/// The text an artifact renders: none while deleted, its lines when it
/// arrived whole, else what this tab's read answered, else what an earlier
/// view's read at these commits did.
function artifactText(artifact: ChangeArtifact, read: ReadState | null, cached: string | undefined): string | null {
    if (artifact.status === "deleted") { return null }
    return wholeAddedText(artifact.file) ?? (read?.status === "read" ? read.text : cached) ?? null
}

function ArtifactSection({ artifact, reference, text, read, onDiff, onRetry }: {
    artifact: ChangeArtifact
    reference: PullRequestReference
    text: string | null
    read: ReadState | null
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
        <article className="pr-change-artifact" aria-labelledby={headingId}>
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
