import type { ArtifactRead, ArtifactReads } from "../hooks/useArtifactReads"
import {
    changeTasks, sumProgress, taskProgress, taskProgressText, tasksArtifact, taskTextSpans,
    type ChangeArtifact, type TaskGroup, type TaskProgress as Progress, type TouchedChange,
} from "../pullRequestChange"
import { TaskProgress } from "./changeMarks"
import { EscapedText } from "./EscapedText"
import { Square, TaskCheckMark } from "./icons"

/// One touched change's tasks file as Overview shows it: its text when it is
/// known, else the state of its read (`null`: not asked for yet).
export interface ChangeTasksEntry {
    change: TouchedChange
    artifact: ChangeArtifact
    text: string | null
    read: ArtifactRead | null
}

/// The tasks files the Tasks tab show (`pr-review-workspace`: *Tasks of
/// the Change in Overview*): one per touched change that lists a `tasks.md`
/// and does not delete it, less any known to hold no task.
export function changeTasksEntries(changes: readonly TouchedChange[], reads: ArtifactReads): ChangeTasksEntry[] {
    return changes.flatMap((change) => {
        const artifact = tasksArtifact(change)
        if (!artifact) { return [] }
        const text = reads.textOf(artifact)
        if (text !== null && taskProgress(text).total === 0) { return [] }
        return [{ change, artifact, text, read: reads.stateOf(artifact.path) }]
    })
}

/// The count over every entry whose text is known; `null` while none is.
export function knownTaskProgress(entries: readonly ChangeTasksEntry[]): Progress | null {
    const known = entries.flatMap((entry) => entry.text === null ? [] : [taskProgress(entry.text)])
    return known.length === 0 ? null : sumProgress(known)
}

/// "12 of 20 done", as the status line says it beside its Tasks label.
export function taskStatusText(progress: Progress): string {
    return `${progress.completed} of ${progress.total} done`
}

/// The header's Tasks item: a meter while work is left, and the count. It
/// leads to the Tasks tab.
export function TasksStatusItem({ progress, onOpen }: { progress: Progress; onOpen: () => void }) {
    const words = taskProgressText(progress) ?? ""
    return (
        <button type="button" className="pr-status-item pr-status-tasks" onClick={onOpen} title={words}>
            <span className="pr-status-label">Tasks</span>
            {progress.completed < progress.total && <span aria-hidden="true" className="pr-status-meter">
                <TaskProgress completed={progress.completed} total={progress.total} label={words} />
            </span>}
            <span>{taskStatusText(progress)}</span>
        </button>
    )
}

/// The Tasks tab: per change the count, every task under its group's
/// heading in the file's order, the finished ones ticked and dimmed, and
/// the way to the file in the Change tab. The text is the pull request's:
/// plain, escaped, with backtick spans as code. Nothing here writes.
export function PullRequestTasksSection({ entries, onShow, onRead, onRetry }: {
    /// Empty once every tasks file is known to hold no task.
    entries: readonly ChangeTasksEntry[]
    /// Shows the change's `tasks.md` in the Change tab.
    onShow: (entry: ChangeTasksEntry) => void
    /// Reads a tasks file the view did not read by itself.
    onRead: (path: string) => void
    onRetry: (path: string) => void
}) {
    return (
        <section className="pull-request-view-section pr-tasks" id="pr-tasks">
            <h2 className="pull-request-view-heading">Tasks</h2>
            {entries.length === 0 && (
                <p className="pull-request-view-empty">The change's tasks file holds no task.</p>
            )}
            {entries.map((entry) => (
                <ChangeTasks key={entry.change.id} entry={entry} named={entries.length > 1}
                    onShow={onShow} onRead={onRead} onRetry={onRetry} />
            ))}
        </section>
    )
}

function ChangeTasks({ entry, named, onShow, onRead, onRetry }: {
    entry: ChangeTasksEntry
    named: boolean
    onShow: (entry: ChangeTasksEntry) => void
    onRead: (path: string) => void
    onRetry: (path: string) => void
}) {
    const { change, artifact, text, read } = entry
    const name = named && (
        <h3 className="pr-tasks-change"><EscapedText text={change.id} /></h3>
    )
    if (text === null) {
        let body
        if (read?.status === "failed") {
            body = (
                <p className="pr-change-failure" role="status">
                    {read.text}{" "}
                    {read.retry && <button type="button" className="pull-request-view-action"
                        onClick={() => onRetry(artifact.path)}>Try again</button>}
                </p>
            )
        } else if (read?.status === "reading") {
            body = <p className="detail-pane-status">Loading…</p>
        } else {
            body = (
                <p className="pull-request-view-empty">
                    <button type="button" className="pull-request-view-action"
                        onClick={() => onRead(artifact.path)}>Read tasks</button>
                </p>
            )
        }
        return <div className="pr-tasks-of">{name}{body}</div>
    }
    const groups = changeTasks(text)
    const progress = taskProgress(text)
    const words = taskProgressText(progress) ?? ""
    return (
        <div className="pr-tasks-of">
            {name}
            <p className="pr-tasks-summary">
                {progress.completed < progress.total && <span aria-hidden="true">
                    <TaskProgress completed={progress.completed} total={progress.total} label={words} />
                </span>}
                <span>{progress.completed >= progress.total && progress.total > 1 ? `All ${words.replace(/^\d+ of /, "")}` : words}</span>
            </p>
            <TaskGroups groups={groups} />
            <button type="button" className="pull-request-view-action pr-tasks-show"
                onClick={() => onShow(entry)}>Show tasks.md in Change</button>
        </div>
    )
}

function TaskGroups({ groups }: { groups: readonly TaskGroup[] }) {
    return (
        <>
            {groups.map((group, index) => (
                <div className="pr-tasks-group" key={index}>
                    {group.title !== null && <h4 className="pr-tasks-group-title"><EscapedText text={group.title} /></h4>}
                    <ul className="pr-tasks-list">
                        {group.tasks.map(({ done, text }, at) => (
                            <li key={at} className={`pr-task${done ? " pr-task--done" : ""}`}>
                                <span className="pr-task-mark" aria-hidden="true">
                                    {done ? <TaskCheckMark width={16} height={16} /> : <Square width={16} height={16} />}
                                </span>
                                <span className="sr-only">{done ? "Done: " : "Open: "}</span>
                                <span className="pr-task-text">
                                    {taskTextSpans(text).map((span, part) => span.code
                                        ? <code key={part}><EscapedText text={span.text} /></code>
                                        : <EscapedText key={part} text={span.text} />)}
                                </span>
                            </li>
                        ))}
                    </ul>
                </div>
            ))}
        </>
    )
}
