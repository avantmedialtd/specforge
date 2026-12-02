import { useEffect, useLayoutEffect, useRef, useState } from "react"
import { useReviewDraftEditorContext } from "../hooks/useReviewDraftEditor"
import {
    bodyBytes,
    decisionCapability,
    decisionLabel,
    MAX_BODY_BYTES,
    nearByteLimit,
    REVIEW_DECISIONS,
    submitEligibility,
    unplacedCount,
} from "../reviewActions"
import type { PullRequestReference, ReviewDecision } from "../types"
import { ChoiceGroup, type ChoiceOption } from "./ChoiceGroup"
import { prettifyError } from "./errors"
import { PullRequestReviewStatus } from "./PullRequestReviewStatus"

// `pull-request-actions`: *Draft Items and Decisions Are Explicit and Valid*.
// The review composer: the draft's exact summary, one explicit decision from
// the current capabilities, and a submission that freezes the revision the
// reviewer read. Mounted from `PullRequestView`'s review sheet, inside the one
// draft editor the diff's line and thread affordances also write through, in
// the desktop app and in the browser skin. The desktop submits on Submit;
// a browser tab still asks in the page, in place of its Submit button.

/// The browser's confirmation of one submission: the words the server gave
/// for the revision it froze, and the two answers. `text` is rendered as text,
/// its line breaks kept by the stylesheet, never as markup. Focus starts on
/// Cancel, so a stray Enter declines, and Escape declines too without closing
/// the sheet around it. The first answer is the only one: the region then
/// stays, reading as busy, until the submission or the cancel has ended.
function SubmissionConfirmation({
    text,
    onAnswer,
}: {
    text: string
    onAnswer: (accept: boolean) => void
}) {
    const [answer, setAnswer] = useState<boolean | null>(null)
    const cancel = useRef<HTMLButtonElement>(null)
    useEffect(() => {
        cancel.current?.focus()
    }, [])
    const choose = (accept: boolean) => {
        if (answer !== null) { return }
        setAnswer(accept)
        onAnswer(accept)
    }
    // An answered button stays focusable, so the keyboard keeps its place
    // while the answer is carried out; it only reads as busy.
    const waiting = answer !== null || undefined
    const textId = "pull-request-composer-confirm-text"
    return (
        <div
            className="pull-request-composer-confirm"
            role="alertdialog"
            aria-label="Submit review"
            aria-describedby={textId}
            onKeyDown={(event) => {
                if (event.key !== "Escape") { return }
                event.preventDefault()
                event.stopPropagation()
                choose(false)
            }}
        >
            <p className="pull-request-composer-confirm-text" id={textId}>
                {text}
            </p>
            <div className="pull-request-composer-confirm-actions">
                <button
                    type="button"
                    className="pull-request-view-action pr-finish-review"
                    aria-disabled={waiting}
                    aria-busy={waiting}
                    onClick={() => choose(true)}
                >
                    {answer === true ? "Submitting…" : "Submit review"}
                </button>
                <button
                    type="button"
                    className="pull-request-view-action"
                    ref={cancel}
                    aria-disabled={waiting}
                    aria-busy={waiting}
                    onClick={() => choose(false)}
                >
                    Cancel
                </button>
            </div>
        </div>
    )
}

/// One pull request's review composer, reading the action state and draft
/// editor its pull-request view provides so the center pane and the detached
/// window show one draft, one revision and one blocking reason. `onSubmitted`
/// runs once a submission started here has ended with the review submitted,
/// which is when the review sheet closes.
export function PullRequestReviewComposer({
    reference,
    onSubmitted,
}: {
    reference: PullRequestReference
    onSubmitted?: () => void
}) {
    const editor = useReviewDraftEditorContext()
    // The question takes the Submit button's place, and hands focus back to
    // it on closing. A Submit button that is disabled or gone cannot hold
    // focus, which would fall to the page: the composer itself takes it
    // then, whether the button is unusable as the question closes (the
    // review was submitted) or becomes so just after (a refusal's re-read
    // blocks the draft).
    const asking = editor != null && editor.confirmation !== null
    const sectionRef = useRef<HTMLElement>(null)
    const submitRef = useRef<HTMLButtonElement>(null)
    const wasAsking = useRef(false)
    // True while focus sits on Submit because this composer put it there.
    const handedRef = useRef(false)
    useLayoutEffect(() => {
        if (!handedRef.current) { return }
        const submit = submitRef.current
        if (submit && !submit.hasAttribute("disabled")) { return }
        handedRef.current = false
        sectionRef.current?.focus()
    })
    useEffect(() => {
        if (wasAsking.current && !asking) {
            const submit = submitRef.current
            if (submit && !submit.hasAttribute("disabled")) {
                submit.focus()
                handedRef.current = true
            } else {
                sectionRef.current?.focus()
            }
        }
        wasAsking.current = asking
    }, [asking])
    if (!editor) { throw new Error("the review composer renders only inside a pull-request view") }
    const {
        state,
        error,
        reload,
        draft,
        summary,
        decision,
        setSummary,
        setDecision,
        saveForm,
        notice,
        saving,
        submitting,
        submit,
        confirmation,
        answerConfirmation,
        formLocked,
        actionBusy,
        editable,
        inlineUnavailable,
        replyUnavailable,
        atItemLimit,
    } = editor
    const decisions = state
        ? REVIEW_DECISIONS.map((value) => ({
              value,
              capability: decisionCapability(state, value),
          }))
        : []
    const options: ChoiceOption<ReviewDecision>[] = decisions
        .filter(({ capability }) => capability?.available === true)
        .map(({ value }) => ({ value, label: decisionLabel(value) }))
    const eligibility = submitEligibility(
        state,
        decision,
        summary,
        draft?.items.length ?? 0,
        unplacedCount(draft?.items),
    )
    const loading = state === null && error === null
    // A blocked state refuses every capability for the one reason the status
    // block already shows; repeating it once per decision and capability says
    // nothing more.
    const blocked = state?.blockedReason != null
    const reasonId = "pull-request-composer-submit-reason"

    return (
        <section
            className="pull-request-view-section pull-request-composer"
            aria-label={`Review of pull request #${reference.number}`}
            ref={sectionRef}
            tabIndex={-1}
        >
            <h2 className="pull-request-view-heading">Review</h2>
            {error && (
                <div className="pull-request-composer-status">
                    <p className="pull-request-composer-error" role="alert">
                        Couldn't read the review state — {prettifyError(error)}
                    </p>
                    <button
                        type="button"
                        className="pull-request-view-action"
                        onClick={() => void reload()}
                    >
                        Try again
                    </button>
                </div>
            )}
            {loading && (
                <p className="pull-request-view-note" role="status">
                    Reading review state…
                </p>
            )}
            <PullRequestReviewStatus />
            {(editable || draft) && (
                <>
                    <div className="pull-request-composer-field">
                        <label
                            className="pull-request-composer-label"
                            htmlFor="pull-request-composer-summary"
                        >
                            Summary{" "}
                            <span className="pull-request-composer-optional">optional</span>
                        </label>
                        <textarea
                            id="pull-request-composer-summary"
                            className="settings-text-input pull-request-composer-summary"
                            rows={4}
                            value={summary}
                            placeholder="Leave a summary for this review."
                            disabled={!editable || formLocked}
                            onChange={(event) => setSummary(event.currentTarget.value)}
                            onBlur={saveForm}
                        />
                        {nearByteLimit(bodyBytes(summary)) && <span className="pull-request-composer-count">
                            {bodyBytes(summary)} / {MAX_BODY_BYTES} bytes
                        </span>}
                    </div>
                    <div className="pull-request-composer-decisions">
                        <span className="pull-request-composer-label">Decision</span>
                        {!editable || formLocked ? (
                            <p className="pull-request-composer-decision">{decisionLabel(decision)}</p>
                        ) : options.length > 0 ? (
                            <ChoiceGroup
                                options={options}
                                value={decision}
                                onChange={(next) => {
                                    setDecision(next)
                                    saveForm()
                                }}
                                label="Review decision"
                                describedBy={!eligibility.eligible ? reasonId : undefined}
                            />
                        ) : blocked ? null : (
                            <p className="pull-request-view-note">
                                No decision is available for this pull request.
                            </p>
                        )}
                        {!blocked &&
                            decisions.map(({ value, capability }) =>
                                !capability || !capability.available ? (
                                    <p key={value} className="pull-request-composer-unavailable">
                                        {decisionLabel(value)} is unavailable:{" "}
                                        {capability?.reason ?? "not offered for this pull request"}
                                    </p>
                                ) : null,
                            )}
                    </div>
                    {state && (
                        <div className="pull-request-composer-capabilities">
                            {!blocked && inlineUnavailable && (
                                <p className="pull-request-composer-unavailable">
                                    Inline comments are unavailable: {inlineUnavailable}
                                </p>
                            )}
                            {!blocked && replyUnavailable && (
                                <p className="pull-request-composer-unavailable">
                                    Replies are unavailable: {replyUnavailable}
                                </p>
                            )}
                            {atItemLimit && (
                                <p className="pull-request-composer-unavailable">
                                    This review holds the maximum of 100 comments and replies.
                                </p>
                            )}
                        </div>
                    )}
                    <div className="pull-request-composer-actions">
                        {confirmation ? (
                            <SubmissionConfirmation
                                text={confirmation.text}
                                onAnswer={answerConfirmation}
                            />
                        ) : (
                            <button
                                type="button"
                                className="btn-primary pull-request-composer-submit"
                                ref={submitRef}
                                onBlur={() => {
                                    handedRef.current = false
                                }}
                                disabled={
                                    !eligibility.eligible ||
                                    saving ||
                                    submitting ||
                                    actionBusy !== null
                                }
                                aria-describedby={!eligibility.eligible ? reasonId : undefined}
                                onClick={() => {
                                    void submit().then((submitted) => {
                                        if (submitted) { onSubmitted?.() }
                                    })
                                }}
                            >
                                {submitting ? "Submitting…" : "Submit review"}
                            </button>
                        )}
                        {saving && (
                            <span className="pull-request-composer-saving" role="status">
                                Saving draft…
                            </span>
                        )}
                        {!eligibility.eligible && (
                            <p className="pull-request-composer-reason" id={reasonId}>
                                {eligibility.reason}
                            </p>
                        )}
                    </div>
                </>
            )}
            {notice && (
                <p
                    className={`pull-request-composer-notice${notice.failed ? " pull-request-composer-notice--failed" : ""}`}
                    role={notice.failed ? "alert" : "status"}
                >
                    {notice.text}
                </p>
            )}
        </section>
    )
}
