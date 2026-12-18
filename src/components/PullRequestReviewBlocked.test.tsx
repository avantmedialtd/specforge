import { describe, expect, test } from "bun:test"
import { renderToStaticMarkup } from "react-dom/server"
import type { PullRequestActions } from "../hooks/usePullRequestActions"
import { PullRequestActionsContext } from "../hooks/usePullRequestActions"
import type { PullRequestReference, ReviewActionState } from "../types"
import { PullRequestReviewBlocked } from "./PullRequestReviewBlocked"

// `pull-request-actions`: *A Blocked Review Says So Where the Reviewer
// Comments*. The banner above a pull request's content: when it is drawn and
// what it says.

const REFERENCE: PullRequestReference = {
    provider: "github",
    owner: "acme",
    repo: "api",
    number: 42,
}

function actionState(overrides: Partial<ReviewActionState> = {}): ReviewActionState {
    return {
        reference: REFERENCE,
        capabilities: [
            { name: "comment", available: true, reason: null },
            { name: "inlineComment", available: true, reason: null },
            { name: "reply", available: true, reason: null },
        ],
        blockedReason: null,
        ...overrides,
    }
}

function renderBanner(state: ReviewActionState | null): string {
    const actions: PullRequestActions = {
        state,
        error: null,
        reload: () => Promise.resolve(state),
    }
    return renderToStaticMarkup(
        <PullRequestActionsContext.Provider value={actions}>
            <PullRequestReviewBlocked />
        </PullRequestActionsContext.Provider>,
    )
}

describe("the blocked-review banner", () => {
    test("draws nothing while the review is not blocked or not read", () => {
        expect(renderBanner(null)).toBe("")
        expect(renderBanner(actionState())).toBe("")
        expect(renderBanner(actionState({ blockedReason: "detailRequired" }))).toBe("")
    })

    test("new commits say why commenting is off, and to refresh", () => {
        const html = renderBanner(actionState({ blockedReason: "staleCommits" }))
        expect(html).toContain('role="status"')
        expect(html).toContain(
            "Commenting is off. The branch has new commits since this pull request was last read. Refresh and try again.",
        )
        // Nothing to recover: the view's own refresh is the way on.
        expect(html).not.toContain("<button")
    })

    test("a credential saved in plain text points at Settings", () => {
        expect(renderBanner(actionState({ blockedReason: "legacyCredential" })))
            .toContain("Save it again in Settings to review.")
    })
})
