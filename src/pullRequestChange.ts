// The pull request's own OpenSpec change (`pr-review-workspace`: *The Change
// Tab*): which changes its listed files touch, which of each change's
// artifacts it adds, modifies or deletes, the text of an added artifact that
// arrived whole in the diff, and a tasks file's completion count. Pure, so
// `bun test` covers every decision the Change tab makes; the tab renders.

import { fileKey } from "./diffFiles"
import { escapeText } from "./hiddenChars"
import { referenceKey, fileFailureText } from "./pullRequestView"
import type { DiffFile, FileReadFailure, PullRequestProvider, PullRequestReference } from "./types"

const CHANGES = "openspec/changes/"
const ARCHIVE = "archive"
/// An archived change's folder: the date it was archived, then its name.
const ARCHIVED_FOLDER = /^\d{4}-\d{2}-\d{2}-(.+)$/

/// Where a path sits in an OpenSpec change: the change's name, whether the
/// path is under the archive, and the path within the change's folder.
export interface ChangePath {
    id: string
    archived: boolean
    rest: string
}

/// The change a repository path belongs to: under `openspec/changes/<id>/`
/// with `<id>` not `archive`, or under `openspec/changes/archive/<date>-<id>/`;
/// `null` for any other path, a change's folder itself included.
export function changeOfPath(path: string): ChangePath | null {
    if (!path.startsWith(CHANGES)) { return null }
    const parts = path.slice(CHANGES.length).split("/")
    if (parts[0] === ARCHIVE) {
        const id = ARCHIVED_FOLDER.exec(parts[1] ?? "")?.[1]
        const rest = parts.slice(2).join("/")
        return id && rest ? { id, archived: true, rest } : null
    }
    const rest = parts.slice(1).join("/")
    return parts[0] && rest ? { id: parts[0], archived: false, rest } : null
}

export type ArtifactKind = "proposal" | "design" | "tasks" | "spec"

/// Which artifact a path within a change's folder is, and its place in the
/// tab's order: proposal, design, tasks, then each capability's spec delta
/// by capability name. `null` for any other file of the change.
export function artifactOf(rest: string): { kind: ArtifactKind; capability: string | null } | null {
    if (rest === "proposal.md") { return { kind: "proposal", capability: null } }
    if (rest === "design.md") { return { kind: "design", capability: null } }
    if (rest === "tasks.md") { return { kind: "tasks", capability: null } }
    const spec = /^specs\/([^/]+)\/spec\.md$/.exec(rest)
    return spec ? { kind: "spec", capability: spec[1]! } : null
}

const KIND_ORDER: Record<ArtifactKind, number> = { proposal: 0, design: 1, tasks: 2, spec: 3 }

/// What the pull request does to an artifact: adds it, changes its text,
/// moves it with its text unchanged (into the archive, say), or deletes it.
export type ArtifactStatus = "added" | "modified" | "moved" | "deleted"

/// One artifact of a change that the pull request adds, modifies or deletes.
/// `path` is the file's key in the diff, which the Diff control selects and
/// a text read names; `name` is its path within the change's folder.
export interface ChangeArtifact {
    path: string
    name: string
    kind: ArtifactKind
    capability: string | null
    status: ArtifactStatus
    file: DiffFile
}

/// A change the pull request touches: its name, whether any path of it the
/// pull request lists is under the archive, whether the pull request moves
/// it there, and its artifacts in order.
export interface TouchedChange {
    id: string
    archived: boolean
    archivedHere: boolean
    artifacts: ChangeArtifact[]
}

/// Whether a renamed or copied file's diff changes no line.
function movedOnly(file: DiffFile): boolean {
    if (file.status.kind !== "renamed" && file.status.kind !== "copied") { return false }
    if (file.content.kind !== "hunks") { return false }
    return file.content.hunks.every((hunk) => hunk.lines.every((line) => line.kind === "context"))
}

function statusOf(file: DiffFile): ArtifactStatus {
    if (file.status.kind === "added") { return "added" }
    if (file.status.kind === "deleted") { return "deleted" }
    return movedOnly(file) ? "moved" : "modified"
}

/// The OpenSpec changes the listed files touch, ordered by name, each with
/// its artifacts in the tab's order. A file counts by its new path, or its
/// old one when deleted; a file moved out of a change (another change's
/// folder or none) or to another path in the same folder also leaves that
/// change's artifact deleted; a move into the archive does not. One change
/// may hold an artifact twice, in its active folder and in the archive: the
/// tab shows the one that is not deleted, the archived when both stand.
///
/// The pull request archives a change here when it moves one of the change's
/// files from its active folder into the archive, as a rename or as a
/// deletion there and an addition in the archive.
export function touchedChanges(files: readonly DiffFile[]): TouchedChange[] {
    interface Held {
        archived: boolean
        movedIn: boolean
        activeDeleted: boolean
        archiveAdded: boolean
        artifacts: Map<string, ChangeArtifact & { archivedPath: boolean }>
    }
    const changes = new Map<string, Held>()
    const touch = (place: ChangePath) => {
        let change = changes.get(place.id)
        if (!change) {
            change = { archived: false, movedIn: false, activeDeleted: false, archiveAdded: false, artifacts: new Map() }
            changes.set(place.id, change)
        }
        change.archived ||= place.archived
        return change
    }
    const add = (place: ChangePath, file: DiffFile, path: string, status: ArtifactStatus) => {
        const change = touch(place)
        const artifact = artifactOf(place.rest)
        if (!artifact) { return }
        const candidate = { path, name: place.rest, ...artifact, status, file, archivedPath: place.archived }
        const held = change.artifacts.get(place.rest)
        if (!held || preferred(candidate, held)) { change.artifacts.set(place.rest, candidate) }
    }
    for (const file of files) {
        const status = statusOf(file)
        const current = status === "deleted" ? file.oldPath : file.newPath
        const place = current === null ? null : changeOfPath(current)
        if (place && current !== null) {
            add(place, file, fileKey(file), status)
            const change = touch(place)
            change.activeDeleted ||= status === "deleted" && !place.archived
            change.archiveAdded ||= status === "added" && place.archived
        }
        const before = status === "deleted" || file.oldPath === null ? null : changeOfPath(file.oldPath)
        if (!before) { continue }
        if (place && place.id === before.id && place.archived && !before.archived) {
            touch(place).movedIn = true
        }
        // A move out of the change, or to another path within the same
        // folder, deletes the artifact where it was; a move into the archive
        // keeps it, as the same artifact at its new path.
        const elsewhere = place === null || before.id !== place.id ||
            (before.archived === place.archived && before.rest !== place.rest)
        if (elsewhere) { add(before, file, fileKey(file), "deleted") }
    }
    return [...changes.entries()]
        .sort(([a], [b]) => byName(a, b))
        .map(([id, change]) => ({
            id,
            archived: change.archived,
            archivedHere: change.movedIn || (change.activeDeleted && change.archiveAdded),
            artifacts: [...change.artifacts.values()]
                .sort((a, b) => KIND_ORDER[a.kind] - KIND_ORDER[b.kind] || byName(a.name, b.name))
                .map(({ archivedPath: _archived, ...artifact }) => artifact),
        }))
}

function byName(a: string, b: string): number {
    if (a === b) { return 0 }
    return a < b ? -1 : 1
}

function preferred(
    candidate: { status: ArtifactStatus; archivedPath: boolean },
    held: { status: ArtifactStatus; archivedPath: boolean },
): boolean {
    if ((candidate.status === "deleted") !== (held.status === "deleted")) { return held.status === "deleted" }
    return candidate.archivedPath && !held.archivedPath
}

const wholeTexts = new WeakMap<DiffFile, string | null>()

/// An added file's text when every line of it arrived in the diff, so it
/// renders with nothing sent: hunks with no old side, each holding as many
/// lines as its header counts, all added and numbered from 1 with none
/// missing, honouring the no-newline flag on the last line. `null` for
/// anything else, which the tab reads instead: an added file with no hunk
/// or no line, empty or reported as binary, included. Decided once per file.
export function wholeAddedText(file: DiffFile): string | null {
    const known = wholeTexts.get(file)
    if (known !== undefined) { return known }
    const text = wholeText(file)
    wholeTexts.set(file, text)
    return text
}

function wholeText(file: DiffFile): string | null {
    if (file.status.kind !== "added" || file.content.kind !== "hunks") { return null }
    const hunks = file.content.hunks
    if (hunks.some((hunk) => hunk.oldLines !== 0 || hunk.lines.length !== hunk.newLines)) { return null }
    const lines = hunks.flatMap((hunk) => hunk.lines)
    if (lines.length === 0) { return null }
    let expected = 1
    for (const line of lines) {
        if (line.kind !== "added" || line.newNo !== expected) { return null }
        expected++
    }
    if (file.additions !== null && file.additions !== lines.length) { return null }
    const text = lines.map((line) => line.text).join("\n")
    return lines[lines.length - 1]!.noNewline ? text : `${text}\n`
}

/// A text read's lines as the text they were split from. The read drops a
/// final newline, which Markdown does not need.
export function textOfLines(lines: readonly string[]): string {
    return lines.join("\n")
}

export interface TaskProgress {
    completed: number
    total: number
}

/// Rust's `trim_start`: Unicode `White_Space`, which holds NEL (U+0085) but
/// not the byte-order mark that JavaScript's `trimStart` also removes.
const RUST_WHITE_SPACE = new Set([
    0x09, 0x0a, 0x0b, 0x0c, 0x0d, 0x20, 0x85, 0xa0, 0x1680,
    0x2000, 0x2001, 0x2002, 0x2003, 0x2004, 0x2005, 0x2006, 0x2007, 0x2008, 0x2009, 0x200a,
    0x2028, 0x2029, 0x202f, 0x205f, 0x3000,
])

function rustTrimStart(line: string): string {
    let start = 0
    while (start < line.length && RUST_WHITE_SPACE.has(line.charCodeAt(start))) { start++ }
    return line.slice(start)
}

/// A tasks file's completion, counted line by line as the change browser
/// counts a local one (`parse_task_line` in `openspec-core`'s `parser.rs`):
/// a line that, past its indentation, starts `- [ ] `, `- [x] ` or `- [X] `.
export function taskProgress(text: string): TaskProgress {
    let completed = 0
    let total = 0
    for (const line of text.split(/\r?\n/)) {
        const mark = TASK_LINE.exec(rustTrimStart(line))
        if (!mark) { continue }
        total++
        if (mark[1] !== " ") { completed++ }
    }
    return { completed, total }
}

/// A task line's mark, past its indentation: `- [ ] `, `- [x] ` or `- [X] `.
const TASK_LINE = /^- \[([ xX])\] /

/// One task of a tasks file: whether it is ticked, and its text.
export interface ChangeTask {
    done: boolean
    text: string
}

/// The tasks under one heading of a tasks file, in the file's order; `title`
/// is `null` for tasks above the first heading.
export interface TaskGroup {
    title: string | null
    tasks: ChangeTask[]
}

/// A tasks file's tasks under their headings (`pr-review-workspace`: *The Tasks Tab*). A task is a line `taskProgress` counts, so
/// the list and the count never disagree; its group is the nearest heading
/// above it, whatever the heading's level. A heading with no task under it
/// is no group.
export function changeTasks(text: string): TaskGroup[] {
    const groups: TaskGroup[] = []
    let current: TaskGroup = { title: null, tasks: [] }
    for (const line of text.split(/\r?\n/)) {
        const trimmed = rustTrimStart(line)
        // The marker alone is matched, and the title cut by hand: the text
        // is the pull request's, and a pattern that also spanned the title
        // would backtrack over a long run of spaces.
        const heading = /^#{1,6}(?=\s)/.exec(trimmed)
        if (heading) {
            if (current.tasks.length > 0) { groups.push(current) }
            current = { title: trimmed.slice(heading[0].length).trim() || null, tasks: [] }
            continue
        }
        const mark = TASK_LINE.exec(trimmed)
        if (mark) { current.tasks.push({ done: mark[1] !== " ", text: trimmed.slice(mark[0].length).trim() }) }
    }
    if (current.tasks.length > 0) { groups.push(current) }
    return groups
}

/// A task's text as plain and code spans: a pair of backticks holds code,
/// an unpaired one is text. Nothing else in it is syntax.
export function taskTextSpans(text: string): { code: boolean; text: string }[] {
    const parts = text.split("`")
    // An even count of parts is an odd count of backticks: the last opens
    // nothing, so it and what follows stay text.
    const paired = parts.length % 2 === 1 ? parts.length : parts.length - 1
    const spans: { code: boolean; text: string }[] = []
    for (let index = 0; index < parts.length; index++) {
        const code = index % 2 === 1 && index < paired
        const part = index >= paired && index > 0 ? `\`${parts[index]!}` : parts[index]!
        if (part === "") { continue }
        const last = spans[spans.length - 1]
        if (last && last.code === code) { last.text += part } else { spans.push({ code, text: part }) }
    }
    return spans
}

/// The `tasks.md` of a change the pull request lists and does not delete,
/// which the Tasks tab show; `null` when it has none.
export function tasksArtifact(change: TouchedChange): ChangeArtifact | null {
    return change.artifacts.find((artifact) => artifact.kind === "tasks" && artifact.status !== "deleted") ?? null
}

/// How many changes' tasks files are read when the pull request opens; a
/// further one is read on request.
export const EAGER_TASK_READS = 4

/// The tasks files to read as the detail shows: those of the first
/// `EAGER_TASK_READS` changes that have one, less any that arrived whole.
export function eagerTaskPaths(changes: readonly TouchedChange[]): string[] {
    return changes
        .map(tasksArtifact)
        .filter((artifact): artifact is ChangeArtifact => artifact !== null)
        .slice(0, EAGER_TASK_READS)
        .filter((artifact) => wholeAddedText(artifact.file) === null)
        .map((artifact) => artifact.path)
}

/// Counts summed over several tasks files.
export function sumProgress(all: readonly TaskProgress[]): TaskProgress {
    return all.reduce((sum, one) => ({ completed: sum.completed + one.completed, total: sum.total + one.total }),
        { completed: 0, total: 0 })
}

/// "12 of 20 tasks done", or `null` for a tasks file with no task line.
export function taskProgressText(progress: TaskProgress): string | null {
    if (progress.total === 0) { return null }
    return `${progress.completed} of ${progress.total} ${progress.total === 1 ? "task" : "tasks"} done`
}

export const STATUS_LABELS: Record<ArtifactStatus, string> = {
    added: "Added",
    modified: "Modified",
    moved: "Moved",
    deleted: "Deleted",
}

/// Untrusted text for an attribute or an option, where no markup can draw
/// an escape: each hidden character as its label (`hiddenChars.ts`).
export function escapedPlain(text: string): string {
    return escapeText(text).segments.map((segment) => segment.kind === "text" ? segment.text : segment.label).join("")
}

/// What an artifact says in place of its text when its text read could not
/// complete, beside the link to its diff: a file load's words, except a
/// version the source refuses to send as text, and a BitBucket file of a
/// pull request from a fork, which no later read changes.
export function artifactReadFailureText(
    provider: PullRequestProvider,
    reason: FileReadFailure,
    untilUnix: number | null,
    fork: boolean,
    clock?: (unixSeconds: number) => string,
): string {
    if (reason === "refused") { return "This file can't be shown as text: it is too large or not text." }
    if (reason === "unavailable" && fork && provider === "bitbucket") {
        return "BitBucket doesn't serve this file's text for a pull request from a fork."
    }
    return fileFailureText(provider, reason, untilUnix, clock)
}

// ---- Reads, once per commits ------------------------------------------------

/// A text read's key: the pull request, the commits the view rendered and
/// the file. A read answered for a key is never sent again.
export function artifactReadKey(reference: PullRequestReference, head: string, base: string, path: string): string {
    return `${referenceKey(reference)}@${head}..${base}:${path}`
}

const READ_LIMIT = 64
const readTexts = new Map<string, string>()

/// The text an earlier read answered for `key`, in this window's session.
export function readArtifactText(key: string): string | undefined {
    return readTexts.get(key)
}

/// Keeps a read's text for `key`, the latest 64 kept.
export function keepArtifactText(key: string, text: string): void {
    readTexts.delete(key)
    readTexts.set(key, text)
    while (readTexts.size > READ_LIMIT) { readTexts.delete(readTexts.keys().next().value!) }
}

/// The artifacts of `change` the tab must read, by the files' keys: every
/// one not deleted that did not arrive whole, and whose text neither this
/// tab (`held`) nor an earlier read at these commits holds.
export function artifactsToRead(
    change: TouchedChange,
    keyOf: (path: string) => string,
    held: (key: string) => boolean = () => false,
): ChangeArtifact[] {
    return change.artifacts.filter((artifact) => {
        if (artifact.status === "deleted" || wholeAddedText(artifact.file) !== null) { return false }
        const key = keyOf(artifact.path)
        return !held(key) && readArtifactText(key) === undefined
    })
}

/// Whether a failed read is worth trying again by hand: the provider did not
/// answer, or its rate limit held. Any other failure stands until the pull
/// request changes.
export function readRetryable(reason: FileReadFailure | "transport"): boolean {
    return reason === "transient" || reason === "deferred" || reason === "transport"
}
