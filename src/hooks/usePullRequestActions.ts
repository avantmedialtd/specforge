import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState } from "react"
import { getReviewActionState, onReviewActionChanged } from "../api"
import { sameReference } from "../routing/address"
import { createRequestSequence } from "../refreshSignals"
import { shareStructure } from "../structuralShare"
import type { PullRequestReference, ReviewActionState } from "../types"

// `pull-request-actions`. One pull request's action state, read on mount and
// re-read after an action invalidation for that pull request, in a desktop
// window and in a browser tab alike.

/// What one pull request's presentations hold of its review actions.
export interface PullRequestActions {
    /// The state the service last gave, or null until a read answers. It is
    /// the same in the center pane and in a detached window, both reading
    /// through this hook.
    state: ReviewActionState | null
    /// Why the last read failed, in words (`readFailureText`); the state
    /// stays as it was. Cleared by a read that answers.
    error: string | null
    /// Reads the state again, and resolves with what the service said, or
    /// null when it could not be read or a newer read superseded this one.
    reload: () => Promise<ReviewActionState | null>
}

/// The action state one pull request's presentations share. `PullRequestView`
/// provides the one hook's value, so its center-pane and detached-window
/// presentations read one state and one blocking reason.
export const PullRequestActionsContext = createContext<PullRequestActions | null>(null)

/// The enclosing pull request's action state. Throws outside a
/// `PullRequestActionsContext`: every action control renders inside a
/// pull-request view, and no other surface has an action state.
export function useReviewActions(): PullRequestActions {
    const actions = useContext(PullRequestActionsContext)
    if (!actions) { throw new Error("review actions are read only inside a pull-request view") }
    return actions
}

/// Why a state read failed, in words. The web transport rejects with an
/// `Error`, whose message is the server's reason (a non-loopback bind
/// offers no review actions); the desktop's rejection is its own text.
export function readFailureText(err: unknown): string {
    if (err instanceof Error) { return err.message }
    return String(err)
}

/// One pull request's current review-action state, kept current by the action
/// broadcast: the desktop's `review-action-changed` event, and the same frame
/// on the web event stream.
///
/// The first read is the mount read, which is how a window or tab that missed
/// an event obtains current state. After that a read follows an invalidation
/// for this reference alone: another pull request's edit never re-reads this
/// one. Replies are newest-first-wins, and an equal reply keeps the state's
/// identity, so nothing derived from it renders again.
///
/// An invalidation for this reference also calls `onActed`: an action took
/// effect on the pull request, in this window or another view of the same
/// service, so the view reads the pull request itself again.
///
/// A server that does not offer review actions refuses the read, so `state`
/// stays null and `error` carries the server's reason; no action control is
/// offered.
export function usePullRequestActions(
    reference: PullRequestReference,
    onActed?: () => void,
): PullRequestActions {
    const [state, setState] = useState<ReviewActionState | null>(null)
    const [error, setError] = useState<string | null>(null)
    const [sequence] = useState(createRequestSequence)
    // Read at the time a read starts or an event arrives, so a caller that
    // rebuilds an equal reference does not re-subscribe and re-read.
    const referenceRef = useRef(reference)
    referenceRef.current = reference
    const onActedRef = useRef(onActed)
    onActedRef.current = onActed

    const reload = useCallback((): Promise<ReviewActionState | null> => {
        const request = sequence.next()
        return getReviewActionState(referenceRef.current).then(
            (next) => {
                if (!sequence.isLatest(request)) { return null }
                setError(null)
                setState((previous) => shareStructure(previous, next))
                return next
            },
            (err: unknown) => {
                if (sequence.isLatest(request)) { setError(readFailureText(err)) }
                return null
            },
        )
    }, [sequence])

    useEffect(() => {
        void reload()
        const subscription = onReviewActionChanged((invalidation) => {
            // An unparseable frame arrives as `undefined`.
            if (invalidation && sameReference(invalidation.reference, referenceRef.current)) {
                void reload()
                onActedRef.current?.()
            }
        })
        return () => {
            // Nothing still in flight lands after the view lets go.
            sequence.cancel()
            void subscription.then(
                (unlisten) => unlisten(),
                () => {},
            )
        }
    }, [reload, sequence])

    return useMemo(() => ({ state, error, reload }), [state, error, reload])
}
