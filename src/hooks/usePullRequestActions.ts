import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState } from "react"
import { getReviewActionState, onReviewActionChanged } from "../api"
import { draftRefusal, refusalText } from "../reviewActions"
import { sameReference } from "../routing/address"
import { createRequestSequence } from "../refreshSignals"
import { shareStructure } from "../structuralShare"
import type { PullRequestReference, ReviewActionState, ReviewDraft } from "../types"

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
    /// A revision conflict's authoritative draft: adopt it now, so the next
    /// edit names the revision the service holds, and re-read the rest of the
    /// state a conflict cannot carry — capabilities, the blocking reason and
    /// any operation.
    resolveConflict: (current: ReviewDraft) => Promise<ReviewActionState | null>
}

/// The action state one pull request's presentations share. `PullRequestView`
/// provides the one hook's value, so its center-pane and detached-window
/// presentations — and the composer inside either — read one state, one
/// revision and one blocking reason.
export const PullRequestActionsContext = createContext<PullRequestActions | null>(null)

/// The enclosing pull request's action state. Throws outside a
/// `PullRequestActionsContext`: every action control renders inside a
/// pull-request view, and no other surface has an action state.
export function useReviewActions(): PullRequestActions {
    const actions = useContext(PullRequestActionsContext)
    if (!actions) { throw new Error("review actions are read only inside a pull-request view") }
    return actions
}

/// Why a state read failed, in words. Either transport rejects a refused read
/// with the structured refusal, which is worded as the composer words any
/// other; the web transport rejects everything else with an `Error`, whose
/// message is the server's reason; the desktop's rejection is its own text.
export function readFailureText(err: unknown): string {
    const refusal = draftRefusal(err)
    if (refusal) { return refusalText(refusal) }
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
/// A server that does not offer review actions refuses the read, so `state`
/// stays null and `error` carries the server's reason; the composer shows it
/// and offers no draft control.
export function usePullRequestActions(reference: PullRequestReference): PullRequestActions {
    const [state, setState] = useState<ReviewActionState | null>(null)
    const [error, setError] = useState<string | null>(null)
    const [sequence] = useState(createRequestSequence)
    // Read at the time a read starts or an event arrives, so a caller that
    // rebuilds an equal reference does not re-subscribe and re-read.
    const referenceRef = useRef(reference)
    referenceRef.current = reference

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

    const resolveConflict = useCallback(
        (current: ReviewDraft): Promise<ReviewActionState | null> => {
            setState((previous) => (previous ? { ...previous, draft: current } : previous))
            return reload()
        },
        [reload],
    )

    useEffect(() => {
        void reload()
        const subscription = onReviewActionChanged((invalidation) => {
            // An unparseable frame arrives as `undefined`.
            if (invalidation && sameReference(invalidation.reference, referenceRef.current)) {
                void reload()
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

    return useMemo(
        () => ({ state, error, reload, resolveConflict }),
        [state, error, reload, resolveConflict],
    )
}
