import { useLayoutEffect, useRef } from "react"
import { createPortal } from "react-dom"
import { REVIEW_KEYS, type ReviewKey } from "../pullRequestWorkspace"

/// The key sheet `?` opens in Files (`pr-review-workspace`: *Single-Key
/// Review*): every key of the view, then the keys of a diff's line actions
/// (`diff-view`: *Line Actions Are One Tab Stop per File*). A modal dialog,
/// so the view's own keys are silent while it is open; Escape or Close shuts
/// it, and focus returns to where it was when it opened.
export function ReviewKeysSheet({ onClose }: { onClose: () => void }) {
    const dialog = useRef<HTMLDialogElement>(null)
    const close = useRef<HTMLButtonElement>(null)
    useLayoutEffect(() => {
        const element = dialog.current
        // Read before the dialog takes focus: where the reader was.
        const returnTo = document.activeElement as HTMLElement | null
        element?.showModal()
        close.current?.focus()
        return () => {
            element?.close()
            if (returnTo && returnTo !== document.body) { returnTo.focus({ preventScroll: true }) }
        }
    }, [])
    return createPortal(
        <dialog className="pr-review-sheet pr-keys-sheet" ref={dialog} aria-labelledby="pr-keys-sheet-title"
            onCancel={(event) => { event.preventDefault(); onClose() }}
            onKeyDown={(event) => {
                if (event.key !== "Escape") { return }
                event.preventDefault()
                event.stopPropagation()
                onClose()
            }}>
            <div className="pr-section-toolbar">
                <h2 id="pr-keys-sheet-title">Keyboard shortcuts</h2>
                <button type="button" className="pull-request-view-action" ref={close} onClick={onClose}>
                    Close
                </button>
            </div>
            {/* One grid for both groups, so their key columns share a width. */}
            <div className="pr-keys-groups">
                <KeyList title="In Files" keys={REVIEW_KEYS.files} />
                <KeyList title="On a line of a diff" keys={REVIEW_KEYS.lines} />
            </div>
        </dialog>,
        document.body,
    )
}

function KeyList({ title, keys }: { title: string; keys: readonly ReviewKey[] }) {
    return <>
        <h3 className="pull-request-view-heading">{title}</h3>
        <dl className="pr-keys">
            {keys.map((key) => <div key={key.does} className="pr-keys-row">
                <dt>
                    {key.keys.map((name, index) => <kbd key={name}>
                        <span aria-hidden="true">{name}</span>
                        <span className="sr-only">{key.names[index]}</span>
                    </kbd>)}
                </dt>
                <dd>{key.does}</dd>
            </div>)}
        </dl>
    </>
}
