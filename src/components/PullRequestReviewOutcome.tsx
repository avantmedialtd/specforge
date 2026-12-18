import { useContext, useId, useLayoutEffect, useRef, useState } from "react"
import { createPortal } from "react-dom"
import { useReviewActions } from "../hooks/usePullRequestActions"
import {
    bodyBytes,
    decisionAction,
    decisionControlShown,
    decisionEligibility,
    decisionLabel,
    decisionOffers,
    decisionTakesNote,
    MAX_BODY_BYTES,
    nearByteLimit,
} from "../reviewActions"
import type { ReviewDecision } from "../types"
import { PullRequestOpsContext } from "./PullRequestStateActions"

/// The runner key of the review decision.
export const DECISION_KEY = "decision"

/// What the control says once a decision took effect.
function decidedText(decision: ReviewDecision): string {
    return decision === "approve" ? "Approved." : "Changes requested."
}

/// The review's outcome, a control of its own at the end of the pinned bar
/// (`pull-request-actions`: *The Review Decision Is Its Own Action*): Approve
/// or Request changes, sent at once and apart from any comment. GitHub takes
/// a note with either and needs one to request changes; BitBucket's marks
/// carry none. Absent until the action state is read, and while reviewing is
/// blocked, which the notice above the content explains.
export function PullRequestReviewOutcome() {
    const { state } = useReviewActions()
    const ops = useContext(PullRequestOpsContext)
    const [open, setOpen] = useState(false)
    const [decision, setDecision] = useState<ReviewDecision>("approve")
    const [note, setNote] = useState("")
    // The last decision that took effect from here, until the sheet opens
    // again: the closed control then announces it.
    const [decided, setDecided] = useState<ReviewDecision | null>(null)
    const trigger = useRef<HTMLButtonElement>(null)
    const dialog = useRef<HTMLDialogElement>(null)
    const title = useId()
    useLayoutEffect(() => {
        if (!open) { return }
        const element = dialog.current
        const invoking = trigger.current
        element?.showModal()
        return () => {
            element?.close()
            invoking?.focus({ preventScroll: true })
        }
    }, [open])
    if (!ops || !decisionControlShown(state)) { return null }
    const provider = ops.reference.provider
    const offers = decisionOffers(state)
    const anyOffered = offers.some((offer) => offer.available)
    // The first outcome on offer stands in for a choice that is not.
    const chosen = offers.find((offer) => offer.decision === decision && offer.available)?.decision
        ?? offers.find((offer) => offer.available)?.decision
        ?? decision
    const takesNote = decisionTakesNote(provider)
    const eligibility = decisionEligibility(state, provider, chosen, note)
    const sending = ops.busy === DECISION_KEY
    const failure = ops.failure?.key === DECISION_KEY ? ops.failure.text : null
    const bytes = bodyBytes(note)
    const close = () => setOpen(false)
    const send = async () => {
        if (!eligibility.eligible || ops.busy !== null) { return }
        if (await ops.run(DECISION_KEY, decisionAction(provider, chosen, note))) {
            setNote("")
            setDecided(chosen)
            setOpen(false)
        }
    }
    return <>
        <button type="button" className="pull-request-view-action pr-review-outcome"
            ref={trigger} aria-haspopup="dialog"
            onClick={() => {
                setDecided(null)
                setOpen(true)
            }}
            onPointerDown={(event) => {
                event.preventDefault()
                event.currentTarget.focus({ preventScroll: true })
            }}>
            Review
        </button>
        {/* Mounted throughout, so a message that appears in it is announced. */}
        <span className="sr-only" role="status">{!open && decided ? decidedText(decided) : null}</span>
        {open && createPortal(
            <dialog className="pr-review-sheet pr-review-outcome-sheet" ref={dialog} aria-labelledby={title}
                onCancel={(event) => { event.preventDefault(); close() }}>
                <div className="pr-section-toolbar">
                    <h2 id={title}>Review outcome</h2>
                    <button type="button" className="pull-request-view-action" onClick={close}>Close</button>
                </div>
                <p className="pull-request-view-note">
                    {takesNote
                        ? "Sent at once, apart from your comments, which are already posted."
                        : "Sent at once. BitBucket's approval and request for changes carry no note; say more in a comment."}
                </p>
                <fieldset className="pr-review-outcome-choices" disabled={sending}>
                    <legend className="sr-only">Outcome</legend>
                    {offers.map((offer) => (
                        <label key={offer.decision} className="pr-review-outcome-choice">
                            <input type="radio" name={`${title}-decision`} value={offer.decision}
                                checked={chosen === offer.decision && offer.available}
                                disabled={!offer.available}
                                onChange={() => setDecision(offer.decision)} />
                            <span>
                                {offer.label}
                                {!offer.available && offer.reason && (
                                    <span className="pr-review-outcome-reason"> — {offer.reason}</span>
                                )}
                            </span>
                        </label>
                    ))}
                </fieldset>
                {takesNote && anyOffered && (
                    <label className="pr-review-outcome-note">
                        <span>{chosen === "requestChanges" ? "What needs to change" : "Note (optional)"}</span>
                        <textarea className="settings-text-input pull-request-composer-item-body" rows={4}
                            value={note} readOnly={sending}
                            onChange={(event) => setNote(event.currentTarget.value)} />
                        {nearByteLimit(bytes) && (
                            <span className="pull-request-composer-count">{bytes} / {MAX_BODY_BYTES} bytes</span>
                        )}
                    </label>
                )}
                {anyOffered && eligibility.reason && (
                    <p className="pull-request-view-note">{eligibility.reason}</p>
                )}
                {failure && <p className="pull-request-action-failure" role="alert">{failure}</p>}
                {/* With neither outcome on offer there is nothing to send:
                    the reasons above are the whole answer. */}
                {anyOffered && (
                    <div className="pull-request-composer-item-actions">
                        <button type="button" className="btn-primary"
                            disabled={!eligibility.eligible || ops.busy !== null}
                            aria-busy={sending || undefined}
                            onClick={() => void send()}>
                            {sending ? "Sending…" : decisionLabel(chosen)}
                        </button>
                        <button type="button" className="pull-request-view-action" onClick={close}>Cancel</button>
                    </div>
                )}
            </dialog>, document.body,
        )}
    </>
}
