import { useEffect, useImperativeHandle, useRef, useState, type Ref } from "react"
import { createPortal } from "react-dom"

/// How long the quiet open-failure indication stays visible — the same tone
/// (and a comparable order of magnitude) as the mermaid invalid-diagram
/// note, but transient since there's no fenced block here to permanently
/// replace.
const LINK_FAILURE_MS = 1600

/// What `MarkdownViewImpl` asks of its failure indication.
export interface LinkFailureHandle {
    /// Shows the indication, or restarts it while it shows.
    report: () => void
}

/// A quiet, transient indication that the last click couldn't be opened — no
/// blanking, no navigation, matching the invalid-mermaid tone. Its own
/// component, owning its count and its timer, so showing and clearing it
/// renders this alone and never reruns the document's markdown pipeline
/// (`spec-browser`: *Rendered Blocks Survive Document Re-renders*; design D2).
///
/// Keyed by a bump counter (not a boolean) so a second failure while the first
/// toast is still showing restarts its timer, and its animation, instead of
/// leaving a stale one racing to clear it early.
///
/// Rendered into `document.body`: it is fixed to the window, and an ancestor
/// that is a query container (the diff view, the pull-request Files panel)
/// would otherwise be its containing block and carry it off screen.
export function LinkFailureToast({ ref }: { ref: Ref<LinkFailureHandle> }) {
    const [failureCount, setFailureCount] = useState(0)
    const failureTimer = useRef<number | undefined>(undefined)

    useEffect(() => () => window.clearTimeout(failureTimer.current), [])

    useImperativeHandle(
        ref,
        () => ({
            report() {
                window.clearTimeout(failureTimer.current)
                setFailureCount((n) => n + 1)
                failureTimer.current = window.setTimeout(
                    () => setFailureCount(0),
                    LINK_FAILURE_MS,
                )
            },
        }),
        [],
    )

    if (failureCount === 0) { return null }
    return createPortal(
        <div key={failureCount} className="markdown-link-failure" role="status">
            Couldn’t open that link
        </div>,
        document.body,
    )
}
