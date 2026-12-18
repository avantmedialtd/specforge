// `pull-request-actions`: *Immediate Pull-Request Actions*. The decisions and
// words behind the thread and pull-request controls: whether they are offered,
// what they are called on each provider, and how a refusal reads. Pure, and
// tested in `pullRequestActions.test.ts`.

import { blockedReasonText } from "./reviewActions"
import type {
    MergeMethod,
    PullRequestAction,
    PullRequestActionRefusal,
    PullRequestProvider,
    PullRequestState,
    ReviewActionState,
} from "./types"

const PROVIDER: Record<PullRequestProvider, string> = { github: "GitHub", bitbucket: "BitBucket" }

const REFUSAL_KINDS = new Set([
    "blocked", "unknownThread", "unknownComment", "notPermitted", "invalidBody",
    "unsupported", "permission", "rateLimited", "provider", "uncertain",
    "staleAnchor", "heldPending",
])

/// The structured refusal an immediate action rejected with, or null for any
/// other rejection.
export function actionRefusal(err: unknown): PullRequestActionRefusal | null {
    if (typeof err !== "object" || err === null) { return null }
    const kind = (err as { kind?: unknown }).kind
    if (typeof kind !== "string" || !REFUSAL_KINDS.has(kind)) { return null }
    return err as PullRequestActionRefusal
}

function sentence(text: string): string {
    const trimmed = text.trim()
    if (trimmed === "") { return trimmed }
    const capital = trimmed[0].toUpperCase() + trimmed.slice(1)
    return /[.!?]$/.test(capital) ? capital : `${capital}.`
}

/// A refusal in words.
export function actionRefusalText(
    refusal: PullRequestActionRefusal,
    provider: PullRequestProvider,
): string {
    const name = PROVIDER[provider]
    switch (refusal.kind) {
        case "blocked":
            return blockedReasonText(refusal.reason)
        case "unknownThread":
            return "This thread is not in the pull request as last read. Refresh and try again."
        case "unknownComment":
            return "This comment is not in the pull request as last read. Refresh and try again."
        case "notPermitted":
            return "You can't change this comment."
        case "invalidBody":
            return sentence(refusal.reason)
        case "unsupported":
        case "permission":
            return sentence(refusal.reason)
        case "rateLimited":
            return refusal.untilUnix === null
                ? `${name} is limiting requests. Try again shortly.`
                : `${name} is limiting requests. Try again after ${new Date(refusal.untilUnix * 1000).toLocaleTimeString()}.`
        case "provider":
            return `${name} refused: ${sentence(refusal.message)}`
        case "uncertain":
            return `No answer arrived from ${name}. Refresh to see whether it took effect.`
        case "staleAnchor":
            return "That line or thread is not in the pull request as last read. Refresh and try again."
        case "heldPending":
            return "GitHub kept this reply in a review you have pending there. Submit or discard that review on GitHub, and the reply with it."
    }
}

/// Any rejection of an immediate action in words.
export function actionFailureText(err: unknown, provider: PullRequestProvider): string {
    const refusal = actionRefusal(err)
    if (refusal) { return actionRefusalText(refusal, provider) }
    if (err instanceof Error) { return err.message }
    return String(err)
}

/// Whether the reviewer may act on the pull request now: the gate every
/// action passes, which the action state reports as the Comment capability.
export function actionsAvailable(state: ReviewActionState | null): boolean {
    return state?.capabilities.some((capability) => capability.name === "comment" && capability.available) ?? false
}

/// The thread control's label and the action it sends.
/// Whether `action`, once it took effect, changes what a row's comment count
/// or feedback says: comments, their edits and deletions, and a thread's
/// resolution do, and a review decision, whose note is a comment; merging,
/// closing and reopening do not. The view then
/// acknowledges those signals as unknown, so the next poll does not report
/// the reader's own action as news (`spec-browser`: *Pull-Request Update
/// Badges*).
export function actionChangesFeedback(action: PullRequestAction): boolean {
    switch (action.kind) {
        case "addComment":
        case "editComment":
        case "deleteComment":
        case "resolveThread":
        case "unresolveThread":
        case "addInlineComment":
        case "replyToThread":
        case "submitReview":
            return true
        case "merge":
        case "close":
        case "reopen":
            return false
    }
}

export function threadResolution(threadId: string, resolved: boolean): { label: string; action: PullRequestAction } {
    return resolved
        ? { label: "Unresolve conversation", action: { kind: "unresolveThread", threadId } }
        : { label: "Resolve conversation", action: { kind: "resolveThread", threadId } }
}

/// The merge methods in the order offered, with each provider's own names.
export function mergeMethods(provider: PullRequestProvider): { method: MergeMethod; label: string }[] {
    return provider === "github"
        ? [
            { method: "merge", label: "Create a merge commit" },
            { method: "squash", label: "Squash and merge" },
            { method: "rebase", label: "Rebase and merge" },
        ]
        : [
            { method: "merge", label: "Merge commit" },
            { method: "squash", label: "Squash" },
            { method: "rebase", label: "Fast-forward" },
        ]
}

/// What closing without merging is called: BitBucket declines.
export function closeLabel(provider: PullRequestProvider): string {
    return provider === "github" ? "Close pull request" : "Decline pull request"
}

/// Whether the provider can reopen a closed pull request: BitBucket cannot
/// reopen a declined one.
export function canReopen(provider: PullRequestProvider): boolean {
    return provider === "github"
}

/// Which of Merge, Close and Reopen a pull request offers, and what the merge
/// section says about where it stands (`pull-request-actions`: *Immediate
/// Pull-Request Actions*; design D4). The state is the last read's: a pull
/// request that has left its list is never read again, so one last read as
/// open may since have been merged or closed, and offers nothing.
export interface StateActionsOffer {
    /// Merge and Close (BitBucket: Decline).
    mergeAndClose: boolean
    reopen: boolean
    /// Where the pull request stands, when that is why something is not
    /// offered; null for an open, listed one.
    note: string | null
}

export function stateActionsOffer(
    provider: PullRequestProvider,
    state: PullRequestState,
    listed: boolean,
): StateActionsOffer {
    const name = PROVIDER[provider]
    switch (state) {
        case "merged":
            return { mergeAndClose: false, reopen: false, note: "This pull request was merged." }
        case "closed":
            return canReopen(provider)
                ? { mergeAndClose: false, reopen: true, note: "This pull request was closed without merging." }
                : { mergeAndClose: false, reopen: false, note: "This pull request was declined." }
        case "open":
            return listed
                ? { mergeAndClose: true, reopen: false, note: null }
                : {
                    mergeAndClose: false,
                    reopen: false,
                    note: "This pull request is no longer listed. It may have been merged or closed, "
                        + `or your review is no longer requested; its page on ${name} says where it stands.`,
                }
    }
}

/// A GitHub conversation reply's opening (`pr-review-workspace`: *The
/// Conversation Takes Comments*): GitHub's conversation has no threads, so a
/// reply is a new comment quoting the one it answers, attributed by name and
/// never by an @-mention, which would notify its author.
export function quoteReply(author: string | null, body: string): string {
    const quoted = body
        .replace(/\s+$/, "")
        .split("\n")
        .map((line) => line.trim() === "" ? ">" : `> ${line}`)
        .join("\n")
    return `${author ?? "A deleted account"} wrote:\n\n${quoted}\n\n`
}

/// `text` joined to what the reader has written so far, as a paragraph of
/// its own after it, so a quote never replaces an unfinished comment.
export function appendParagraph(current: string, text: string): string {
    return current.trim() === "" ? text : `${current.replace(/\s+$/, "")}\n\n${text}`
}

/// Whether a conversation reply on `provider` is threaded under the comment
/// it answers (BitBucket) or quotes it in a new comment (GitHub).
export function repliesThread(provider: PullRequestProvider): boolean {
    return provider === "bitbucket"
}
