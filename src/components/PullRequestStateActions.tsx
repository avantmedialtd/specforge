import {
    createContext,
    type ReactNode,
    type RefObject,
    useCallback,
    useContext,
    useId,
    useLayoutEffect,
    useMemo,
    useRef,
    useState,
} from "react"
import { actOnPullRequest } from "../api"
import {
    actionFailureText,
    actionsAvailable,
    closeLabel,
    mergeMethods,
    stateActionsOffer,
    threadResolution,
} from "../pullRequestActions"
import type {
    MergeMethod,
    PullRequestAction,
    PullRequestReference,
    PullRequestState,
    ReviewActionState,
    ReviewThread,
} from "../types"

// `pull-request-actions`: *Immediate Pull-Request Actions*. The controls that
// act on a pull request at once — a thread's Resolve or Unresolve
// conversation, and Merge, Close (BitBucket: Decline) and Reopen — and the one
// runner they share. Each sends one request; on success the view reads the
// pull request again, so what shows is what the provider now holds.

/// What one pull request's action controls share: whether they are offered,
/// the control running now, and the last failure with the control it belongs
/// to.
export interface PullRequestOps {
    reference: PullRequestReference
    available: boolean
    busy: string | null
    failure: { key: string; text: string } | null
    /// Sends `action` for the control `key`; resolves true when it took effect.
    run: (key: string, action: PullRequestAction) => Promise<boolean>
}

export const PullRequestOpsContext = createContext<PullRequestOps | null>(null)

/// The runner `PullRequestView` provides. `after` reads the pull request
/// again; it runs after success, and after an uncertain answer too, since
/// only a fresh read can tell whether that one took effect.
export function usePullRequestOps(
    reference: PullRequestReference,
    state: ReviewActionState | null,
    after: (action: PullRequestAction) => void,
): PullRequestOps {
    const [busy, setBusy] = useState<string | null>(null)
    const [failure, setFailure] = useState<{ key: string; text: string } | null>(null)
    const busyRef = useRef(false)
    const run = useCallback(async (key: string, action: PullRequestAction) => {
        if (busyRef.current) { return false }
        busyRef.current = true
        setBusy(key)
        setFailure(null)
        try {
            await actOnPullRequest(reference, action)
            after(action)
            return true
        } catch (err) {
            setFailure({ key, text: actionFailureText(err, reference.provider) })
            if ((err as { kind?: unknown } | null)?.kind === "uncertain") { after(action) }
            return false
        } finally {
            busyRef.current = false
            setBusy(null)
        }
    }, [reference, after])
    const available = actionsAvailable(state)
    return useMemo(
        () => ({ reference, available, busy, failure, run }),
        [reference, available, busy, failure, run],
    )
}

function Failure({ ops, id }: { ops: PullRequestOps; id: string }) {
    if (ops.failure?.key !== id) { return null }
    return <p className="pull-request-action-failure" role="alert">{ops.failure.text}</p>
}

/// One thread's Resolve or Unresolve conversation control, wherever the
/// thread renders. Absent outside a pull-request view and while actions are
/// unavailable.
export function ThreadResolution({ thread }: { thread: ReviewThread }) {
    const ops = useContext(PullRequestOpsContext)
    if (!ops || !ops.available) { return null }
    const key = `thread:${thread.id}`
    const { label, action } = threadResolution(thread.id, thread.resolved)
    return (
        <span className="pull-request-thread-resolution">
            <button
                type="button"
                className="pull-request-view-action"
                aria-label={`${label}: ${thread.path}`}
                aria-busy={ops.busy === key || undefined}
                disabled={ops.busy !== null}
                onClick={() => void ops.run(key, action)}
            >
                {ops.busy === key ? "Working…" : label}
            </button>
            <Failure ops={ops} id={key} />
        </span>
    )
}

/// One thread's fold, wherever the thread renders (`pr-review-workspace`:
/// *Resolved Threads Start Collapsed*).
export interface ThreadFold {
    folded: boolean
    /// Shows a resolved thread's conversation, as a jump to it does.
    reveal: () => void
    /// The heading's Show or Hide conversation control; null while the
    /// thread is unresolved, since nothing hides an open conversation.
    toggle: ReactNode
    /// Spread on the element holding the comments and the thread's controls.
    body: { id: string; hidden: boolean; ref: RefObject<HTMLDivElement | null> }
}

/// A resolved thread starts folded to its heading, as GitHub and BitBucket
/// show one, unless it holds the reader's draft replies; an unresolved one
/// is always open. A read that changes the thread's resolution starts it
/// over, so resolving folds it and unresolving opens it.
export function useThreadFold(thread: ReviewThread, holdsDrafts: boolean): ThreadFold {
    const [stored, setStored] = useState({ resolved: thread.resolved, shown: holdsDrafts })
    let fold = stored
    if (stored.resolved !== thread.resolved) {
        // React's adjust-on-prop-change: re-render now, never a frame late.
        fold = { resolved: thread.resolved, shown: holdsDrafts }
        setStored(fold)
    }
    const folded = thread.resolved && !fold.shown
    const id = useId()
    const bodyRef = useRef<HTMLDivElement>(null)
    const toggleRef = useRef<HTMLButtonElement>(null)
    // Folding hides whatever had focus inside, the reader's own Resolve
    // conversation included; focus moves to the control that shows it again.
    useLayoutEffect(() => {
        if (folded && bodyRef.current?.contains(document.activeElement)) { toggleRef.current?.focus() }
    }, [folded])
    const resolved = thread.resolved
    const reveal = useCallback(() => setStored({ resolved, shown: true }), [resolved])
    const word = folded ? "Show conversation" : "Hide conversation"
    const toggle = resolved
        ? <button ref={toggleRef} type="button" className="pr-thread-toggle"
            aria-expanded={!folded} aria-controls={id} aria-label={`${word}: ${thread.path}`}
            onClick={() => setStored({ resolved, shown: folded })}>
            {word}
        </button>
        : null
    return { folded, reveal, toggle, body: { id, hidden: folded, ref: bodyRef } }
}

/// Merge, Close and Reopen, in Overview's side column, as the last read's
/// state and the list allow (`stateActionsOffer`): Merge and Close while the
/// pull request is listed and open, Reopen for a closed GitHub one, and for
/// a merged one, or one that left the list while open, nothing but where it
/// stands. Merging and closing ask once more in place, since neither can be
/// undone from here; the merge is pinned to the head commit last read, so a
/// push in between is refused.
export function PullRequestStateActions({ listed, state }: { listed: boolean; state: PullRequestState }) {
    const ops = useContext(PullRequestOpsContext)
    const methods = useMemo(() => ops ? mergeMethods(ops.reference.provider) : [], [ops])
    const [method, setMethod] = useState<MergeMethod>("merge")
    const [asking, setAsking] = useState<"merge" | "close" | null>(null)
    if (!ops) { return null }
    const provider = ops.reference.provider
    const offer = stateActionsOffer(provider, state, listed)
    const offered = offer.mergeAndClose || offer.reopen
    const mergeable = ops.available && offer.mergeAndClose
    const closing = closeLabel(provider)
    const methodLabel = methods.find((entry) => entry.method === method)?.label ?? ""
    const idle = ops.busy === null
    const confirmLabel = () => {
        if (ops.busy !== null) { return "Working…" }
        if (asking === "merge") { return "Confirm merge" }
        return closing
    }
    return (
        <section className="pull-request-view-section pr-state-actions" aria-label="Merge">
            <h2 className="pull-request-view-heading">Merge</h2>
            {offer.note && <p className="pull-request-view-empty pr-state-actions-note">{offer.note}</p>}
            {offered && !ops.available && (
                <p className="pull-request-view-empty">
                    Merging and closing need the same access as reviewing, which is unavailable now.
                </p>
            )}
            {ops.available && offer.reopen && (
                <>
                    <button type="button" className="pull-request-view-action" disabled={!idle}
                        aria-busy={ops.busy === "reopen" || undefined}
                        onClick={() => void ops.run("reopen", { kind: "reopen" })}>
                        {ops.busy === "reopen" ? "Reopening…" : "Reopen pull request"}
                    </button>
                    <Failure ops={ops} id="reopen" />
                </>
            )}
            {mergeable && asking === null && (
                <div className="pr-state-actions-row">
                    <label className="pr-state-actions-method">
                        <span className="sr-only">Merge method</span>
                        <select value={method} disabled={!idle}
                            onChange={(event) => setMethod(event.currentTarget.value as MergeMethod)}>
                            {methods.map((entry) => <option key={entry.method} value={entry.method}>{entry.label}</option>)}
                        </select>
                    </label>
                    <button type="button" className="btn-primary" disabled={!idle}
                        onClick={() => setAsking("merge")}>
                        Merge…
                    </button>
                    <button type="button" className="pull-request-view-action" disabled={!idle}
                        onClick={() => setAsking("close")}>
                        {closing}…
                    </button>
                </div>
            )}
            {mergeable && asking !== null && (
                <div className="pr-state-actions-confirm" role="group"
                    aria-label={asking === "merge" ? "Confirm merge" : `Confirm ${closing.toLowerCase()}`}>
                    <p>
                        {asking === "merge"
                            ? `Merge #${ops.reference.number} with “${methodLabel}”? This cannot be undone here.`
                            : `${closing} #${ops.reference.number} without merging?`}
                    </p>
                    <div className="pr-state-actions-row">
                        <button type="button" className="btn-primary" disabled={!idle}
                            aria-busy={ops.busy !== null || undefined}
                            onClick={() => {
                                const key = asking
                                const action: PullRequestAction = key === "merge"
                                    ? { kind: "merge", method }
                                    : { kind: "close" }
                                void ops.run(key, action).then(() => setAsking(null))
                            }}>
                            {confirmLabel()}
                        </button>
                        <button type="button" className="pull-request-view-action" disabled={!idle}
                            onClick={() => setAsking(null)}>
                            Cancel
                        </button>
                    </div>
                </div>
            )}
            <Failure ops={ops} id="merge" />
            <Failure ops={ops} id="close" />
        </section>
    )
}
