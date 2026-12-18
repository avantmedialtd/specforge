import type {
    BlockedReason,
    PullRequestProvider,
    ReviewActionState,
    ReviewCapability,
    ReviewCapabilityName,
    ReviewDecision,
} from "./types"

// `pull-request-actions`: *Current State Authorises Every Action*, *The
// Review Decision Is Its Own Action*. The provider-neutral wording and
// eligibility behind the comment editors and the review-outcome control.
// Pure, so the rules are tested without a DOM.

/// The bound one comment, reply or note may hold, as UTF-8 bytes
/// (30 × 1024), mirroring `MAX_BODY_BYTES` in
/// `crates/openspec-app/src/review_actions.rs`.
export const MAX_BODY_BYTES = 30 * 1024

/// The outcomes a review can have, in the order the control offers them.
export const REVIEW_DECISIONS: readonly ReviewDecision[] = ["approve", "requestChanges"]

/// A decision's visible text, which is also its accessible name.
export function decisionLabel(decision: ReviewDecision): string {
    return decision === "approve" ? "Approve" : "Request changes"
}

/// Why the service blocks an action, in words a reviewer can act on.
export function blockedReasonText(reason: BlockedReason): string {
    switch (reason) {
        case "notListed":
            return "This pull request is no longer in the provider's list."
        case "detailRequired":
            return "A current read of this pull request is required before reviewing."
        case "staleCommits":
            return "The branch has new commits since this pull request was last read. Refresh and try again."
        case "legacyCredential":
            return "This credential was saved in plain text. Save it again in Settings to review."
        case "credentialChanged":
            return "The credential changed while this was being sent. Try again."
        case "actorChanged":
            return "A different account is signed in than the one this pull request was read as. Refresh and try again."
        case "decisionUnavailable":
            return "That is not available for this pull request."
    }
}

/// The notice a blocked review shows above the view's content, or null when
/// there is nothing to say (`pull-request-actions`: *A Blocked Review Says So
/// Where the Reviewer Comments*). A blocked state removes every comment and
/// reply control, so without these words the diff would only look read-only.
///
/// `detailRequired` says nothing: it is what the state reads on opening,
/// before the pull request's own read lands, and that read is the view's to
/// make and to report.
export function reviewBlockNotice(state: ReviewActionState | null): string | null {
    const reason = state?.blockedReason ?? null
    if (reason === null || reason === "detailRequired") { return null }
    return `Commenting is off. ${blockedReasonText(reason)}`
}

/// One of the five actions the current state offers, or null when the service
/// did not name it.
export function reviewCapability(
    state: ReviewActionState,
    name: ReviewCapabilityName,
): ReviewCapability | null {
    return state.capabilities.find((capability) => capability.name === name) ?? null
}

/// Whether the current state offers `name`. A missing capability is
/// unavailable: the service always names all five, and one it did not name
/// is no permission to act.
export function capabilityAvailable(
    state: ReviewActionState | null,
    name: ReviewCapabilityName,
): boolean {
    if (state === null || state.blockedReason !== null) { return false }
    return reviewCapability(state, name)?.available === true
}

/// A body's size as UTF-8, the bound the service enforces.
export function bodyBytes(body: string): number {
    return new TextEncoder().encode(body).length
}

/// Whether an editor shows its byte count: from 90% of the limit, so the
/// count appears only when it starts to matter. Every body editor asks this
/// one rule.
export function nearByteLimit(bytes: number): boolean {
    return bytes >= MAX_BODY_BYTES * 0.9
}

/// Whether a decision on `provider` carries a note: GitHub's review has a
/// body, while BitBucket's approval and request for changes are bare marks.
export function decisionTakesNote(provider: PullRequestProvider): boolean {
    return provider === "github"
}

/// One outcome as the control offers it.
export interface DecisionOffer {
    decision: ReviewDecision
    label: string
    available: boolean
    /// Why it is unavailable, in the service's words; null while available.
    reason: string | null
}

/// The outcomes the control lists, each as current state offers it.
export function decisionOffers(state: ReviewActionState | null): DecisionOffer[] {
    return REVIEW_DECISIONS.map((decision) => {
        const capability = state ? reviewCapability(state, decision) : null
        const available = capabilityAvailable(state, decision)
        return {
            decision,
            label: decisionLabel(decision),
            available,
            reason: available ? null : capability?.reason ?? null,
        }
    })
}

/// Whether the review-outcome control is shown at all: once the state is
/// read and unblocked. An author's own pull request still shows it, with
/// both outcomes unavailable and the reason why.
export function decisionControlShown(state: ReviewActionState | null): boolean {
    return state !== null && state.blockedReason === null
}

/// Whether `decision` can be sent with `note` now, and why not when it
/// cannot. GitHub refuses a request for changes that says nothing.
export function decisionEligibility(
    state: ReviewActionState | null,
    provider: PullRequestProvider,
    decision: ReviewDecision,
    note: string,
): { eligible: boolean; reason: string | null } {
    const offer = decisionOffers(state).find((candidate) => candidate.decision === decision)
    if (!offer?.available) {
        return {
            eligible: false,
            reason: `${decisionLabel(decision)} is unavailable: ${offer?.reason ?? "not offered for this pull request"}`,
        }
    }
    if (!decisionTakesNote(provider)) { return { eligible: true, reason: null } }
    if (bodyBytes(note) > MAX_BODY_BYTES) {
        return { eligible: false, reason: `The note is longer than ${MAX_BODY_BYTES / 1024} KiB.` }
    }
    if (decision === "requestChanges" && note.trim() === "") {
        return { eligible: false, reason: "Say what needs to change before requesting changes." }
    }
    return { eligible: true, reason: null }
}

/// The action a decision sends: the note only where the provider takes one
/// and the reviewer wrote one.
export function decisionAction(
    provider: PullRequestProvider,
    decision: ReviewDecision,
    note: string,
): { kind: "submitReview"; decision: ReviewDecision; body?: string } {
    return decisionTakesNote(provider) && note.trim() !== ""
        ? { kind: "submitReview", decision, body: note }
        : { kind: "submitReview", decision }
}
