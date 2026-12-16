import type { ReactNode } from "react"
import { escapeText, type Segment } from "../hiddenChars"

// Kept apart from `DiffView.tsx` so a surface in the main chunk (the rail's
// pull-request commits) can escape untrusted text without loading the diff
// renderer; `DiffView` re-exports `EscapedText` for its own hosts.

/// Text through the escapes: a path, a side name or a hunk's section heading,
/// and a host's text outside changed lines, such as a pull request's title and
/// branch names (`pull-request-viewer`: *Hidden characters in the header are
/// visible*).
export function EscapedText({ text }: { text: string }) {
    return <>{escapeText(text).segments.map(drawSegment)}</>
}

/// One drawn segment: text as itself, and an escape as its label, marked,
/// carrying its code point so a copy in document order puts the real
/// character back. The character itself is never in the page, so it can
/// reorder nothing around it.
export function drawSegment(segment: Segment, key: number): ReactNode {
    if (segment.kind === "text") { return segment.text }
    return (
        <span
            key={key}
            className={segment.warns ? "diff-escape diff-escape--warns" : "diff-escape"}
            data-code-point={segment.text.codePointAt(0)?.toString(16)}
        >
            {segment.label}
        </span>
    )
}
