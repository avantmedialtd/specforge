import { useCallback, useMemo, useRef, useState } from "react"
import { getPullRequestFileText } from "../api"
import { prettifyError } from "../components/errors"
import {
    artifactReadFailureText, artifactReadKey, keepArtifactText, readArtifactText, readRetryable, textOfLines,
    wholeAddedText, type ChangeArtifact,
} from "../pullRequestChange"
import { FILE_CHANGED_TEXT } from "../pullRequestView"
import type { PullRequestReference } from "../types"

/// A read the view sent: under way, answered with the artifact's text, or
/// failed with the words it says, and whether the reader may try it again.
export type ArtifactRead =
    | { status: "reading" }
    | { status: "read"; text: string }
    | { status: "failed"; text: string; retry: boolean }

/// The text reads of a pull request's change artifacts, at the commits the
/// view rendered.
export interface ArtifactReads {
    /// What this view's read of the file answered; `null` when it sent none.
    stateOf: (path: string) => ArtifactRead | null
    /// The text an artifact renders: none while deleted, its lines when it
    /// arrived whole, else what this view's read answered, else what an
    /// earlier view's read at these commits did.
    textOf: (artifact: ChangeArtifact) => string | null
    /// Whether the file's text is held by this view or an earlier one.
    held: (path: string) => boolean
    /// Reads each file not yet asked for. Asking again sends nothing.
    request: (paths: readonly string[]) => void
    /// Sends a failed read again. Only the reader starts it.
    retry: (path: string) => void
}

/// One owner for every artifact read of a pull-request view
/// (`pr-review-workspace`: *The Change Tab*, *The Tasks Tab*): the Change tab and the Tasks tab both ask here, so a file
/// is read once per commits whichever shows first, and a failed read stays
/// failed for both until the reader tries it again. A read's answer is held
/// here; the session's cache of answers only spares a reopened view the read.
export function useArtifactReads(
    reference: PullRequestReference,
    head: string,
    base: string,
    fork: boolean,
    /// The service answered that the pull request changed: read it again.
    onChanged: () => void,
): ArtifactReads {
    const [reads, setReads] = useState<ReadonlyMap<string, ArtifactRead>>(new Map())
    // What this view has asked for, so a second request, or a render before
    // an answer, asks nothing twice. Only Try again takes a key out.
    const asked = useRef(new Set<string>())

    const send = useCallback((path: string) => {
        const key = artifactReadKey(reference, head, base, path)
        if (asked.current.has(key)) { return }
        asked.current.add(key)
        const settle = (state: ArtifactRead) => setReads((previous) => new Map(previous).set(key, state))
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
    }, [reference, head, base, fork, onChanged])

    const request = useCallback((paths: readonly string[]) => {
        for (const path of paths) { send(path) }
    }, [send])

    const retry = useCallback((path: string) => {
        const key = artifactReadKey(reference, head, base, path)
        asked.current.delete(key)
        send(path)
    }, [reference, head, base, send])

    return useMemo(() => {
        const stateOf = (path: string) => reads.get(artifactReadKey(reference, head, base, path)) ?? null
        const cached = (path: string) => readArtifactText(artifactReadKey(reference, head, base, path))
        return {
            stateOf,
            textOf: (artifact) => {
                if (artifact.status === "deleted") { return null }
                const read = stateOf(artifact.path)
                return wholeAddedText(artifact.file) ?? (read?.status === "read" ? read.text : cached(artifact.path)) ?? null
            },
            held: (path) => stateOf(path)?.status === "read" || cached(path) !== undefined,
            request,
            retry,
        }
    }, [reads, reference, head, base, request, retry])
}
