import { describe, expect, test } from "bun:test"
import { renderToStaticMarkup } from "react-dom/server"
import type { PullRequestActions } from "../hooks/usePullRequestActions"
import { PullRequestActionsContext } from "../hooks/usePullRequestActions"
import { ReviewDraftEditorProvider } from "../hooks/useReviewDraftEditor"
import type { PullRequestReference, ReviewActionState, ReviewDraft } from "../types"
import { PullRequestReviewBlocked } from "./PullRequestReviewBlocked"

// `pull-request-actions`: *A Blocked Review Says So Where the Reviewer
// Comments*. The banner above a pull request's content: when it is drawn,
// what it says, and when it offers the stale draft's recovery.

const REFERENCE: PullRequestReference = {
    provider: "github",
    owner: "acme",
    repo: "api",
    number: 42,
}

function draft(overrides: Partial<ReviewDraft> = {}): ReviewDraft {
    return {
        id: "draft-1",
        reference: REFERENCE,
        revision: 3,
        basis: { head: "head1", base: "base1" },
        decision: "comment",
        summary: "Kept",
        items: [],
        ...overrides,
    }
}

function actionState(overrides: Partial<ReviewActionState> = {}): ReviewActionState {
    return {
        reference: REFERENCE,
        draft: draft(),
        capabilities: [
            { name: "comment", available: true, reason: null },
            { name: "inlineComment", available: true, reason: null },
            { name: "reply", available: true, reason: null },
        ],
        blockedReason: null,
        operation: null,
        staleBasis: false,
        ...overrides,
    }
}

function renderBanner(state: ReviewActionState | null): string {
    const actions: PullRequestActions = {
        state,
        error: null,
        reload: () => Promise.resolve(state),
        resolveConflict: () => Promise.resolve(state),
    }
    return renderToStaticMarkup(
        <PullRequestActionsContext.Provider value={actions}>
            <ReviewDraftEditorProvider reference={REFERENCE} actions={actions}>
                <PullRequestReviewBlocked />
            </ReviewDraftEditorProvider>
        </PullRequestActionsContext.Provider>,
    )
}

describe("the blocked-review banner", () => {
    test("draws nothing outside a pull-request view", () => {
        expect(renderToStaticMarkup(<PullRequestReviewBlocked />)).toBe("")
    })

    test("draws nothing while the review is not blocked or not read", () => {
        expect(renderBanner(null)).toBe("")
        expect(renderBanner(actionState())).toBe("")
        expect(renderBanner(actionState({ blockedReason: "detailRequired" }))).toBe("")
    })

    test("a stale draft says why commenting is off and offers its recovery", () => {
        const html = renderBanner(
            actionState({ blockedReason: "staleCommits", staleBasis: true }),
        )
        expect(html).toContain('role="status"')
        expect(html).toContain(
            "Commenting is off. The branch has new commits since this review was started.",
        )
        expect(html).toContain("Recover onto current commits")
        expect(html).not.toContain("disabled")
    })

    test("a reason recovery cannot answer is said without the control", () => {
        const html = renderBanner(
            actionState({ blockedReason: "credentialChanged", staleBasis: true }),
        )
        expect(html).toContain(
            "Commenting is off. The credential changed since this review was started.",
        )
        expect(html).not.toContain("<button")
    })
})
