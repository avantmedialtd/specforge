import { describe, expect, test } from "bun:test"
import {
    bodyBytes,
    blockedReasonText,
    capabilityAvailable,
    decisionAction,
    decisionControlShown,
    decisionEligibility,
    decisionLabel,
    decisionOffers,
    decisionTakesNote,
    MAX_BODY_BYTES,
    nearByteLimit,
    REVIEW_DECISIONS,
    reviewBlockNotice,
    reviewCapability,
} from "./reviewActions"
import type {
    BlockedReason,
    PullRequestReference,
    ReviewActionState,
    ReviewCapability,
} from "./types"

// `pull-request-actions`: *Current State Authorises Every Action*, *The
// Review Decision Is Its Own Action*. The rules behind the comment editors
// and the review-outcome control, tested without a DOM.

const REFERENCE: PullRequestReference = {
    provider: "github",
    owner: "acme",
    repo: "api",
    number: 42,
}

const CAPABILITIES: ReviewCapability[] = [
    { name: "comment", available: true, reason: null },
    { name: "approve", available: true, reason: null },
    { name: "requestChanges", available: true, reason: null },
    { name: "inlineComment", available: true, reason: null },
    { name: "reply", available: true, reason: null },
]

function state(overrides: Partial<ReviewActionState> = {}): ReviewActionState {
    return { reference: REFERENCE, capabilities: CAPABILITIES, blockedReason: null, ...overrides }
}

/// A state whose two outcomes are withheld, as on the reviewer's own pull
/// request.
function ownPullRequest(): ReviewActionState {
    return state({
        capabilities: CAPABILITIES.map((capability) =>
            capability.name === "approve" || capability.name === "requestChanges"
                ? { ...capability, available: false, reason: "you cannot review your own pull request" }
                : capability),
    })
}

describe("decisions", () => {
    test("are offered Approve first, each under its own name", () => {
        expect(REVIEW_DECISIONS).toEqual(["approve", "requestChanges"])
        expect(REVIEW_DECISIONS.map(decisionLabel)).toEqual(["Approve", "Request changes"])
    })

    test("only GitHub's carry a note", () => {
        expect(decisionTakesNote("github")).toBe(true)
        expect(decisionTakesNote("bitbucket")).toBe(false)
    })
})

describe("blockedReasonText", () => {
    const reasons: BlockedReason[] = [
        "notListed", "detailRequired", "staleCommits", "legacyCredential",
        "credentialChanged", "actorChanged", "decisionUnavailable",
    ]

    test("every reason has words of its own", () => {
        const texts = reasons.map(blockedReasonText)
        expect(new Set(texts).size).toBe(reasons.length)
        for (const text of texts) { expect(text.length).toBeGreaterThan(10) }
    })

    test("new commits tell the reviewer to refresh", () => {
        expect(blockedReasonText("staleCommits")).toContain("Refresh")
    })
})

describe("reviewBlockNotice", () => {
    test("says nothing while nothing blocks, or before the state is read", () => {
        expect(reviewBlockNotice(null)).toBeNull()
        expect(reviewBlockNotice(state())).toBeNull()
    })

    test("says nothing while the pull request's own read is still to land", () => {
        expect(reviewBlockNotice(state({ blockedReason: "detailRequired" }))).toBeNull()
    })

    test("says commenting is off and why", () => {
        expect(reviewBlockNotice(state({ blockedReason: "staleCommits" })))
            .toBe(`Commenting is off. ${blockedReasonText("staleCommits")}`)
    })
})

describe("capabilities", () => {
    test("one the service named is found, one it did not is null", () => {
        expect(reviewCapability(state(), "reply")?.available).toBe(true)
        expect(reviewCapability(state({ capabilities: [] }), "reply")).toBeNull()
    })

    test("an unread or blocked state, and an unnamed capability, offer nothing", () => {
        expect(capabilityAvailable(state(), "inlineComment")).toBe(true)
        expect(capabilityAvailable(null, "inlineComment")).toBe(false)
        expect(capabilityAvailable(state({ blockedReason: "staleCommits" }), "inlineComment")).toBe(false)
        expect(capabilityAvailable(state({ capabilities: [] }), "inlineComment")).toBe(false)
    })

    test("a capability the service withholds is unavailable", () => {
        expect(capabilityAvailable(ownPullRequest(), "approve")).toBe(false)
        expect(capabilityAvailable(ownPullRequest(), "comment")).toBe(true)
    })
})

describe("body size", () => {
    test("is counted in UTF-8 bytes", () => {
        expect(bodyBytes("abc")).toBe(3)
        expect(bodyBytes("é")).toBe(2)
        expect(MAX_BODY_BYTES).toBe(30720)
    })

    test("the count shows from nine tenths of the limit", () => {
        expect(nearByteLimit(MAX_BODY_BYTES * 0.9 - 1)).toBe(false)
        expect(nearByteLimit(MAX_BODY_BYTES * 0.9)).toBe(true)
    })
})

describe("decisionOffers", () => {
    test("both outcomes are on offer on someone else's pull request", () => {
        expect(decisionOffers(state())).toEqual([
            { decision: "approve", label: "Approve", available: true, reason: null },
            { decision: "requestChanges", label: "Request changes", available: true, reason: null },
        ])
    })

    test("a withheld outcome carries the service's reason", () => {
        for (const offer of decisionOffers(ownPullRequest())) {
            expect(offer.available).toBe(false)
            expect(offer.reason).toBe("you cannot review your own pull request")
        }
    })

    test("nothing is on offer before the state is read, with no reason to give", () => {
        expect(decisionOffers(null).map((offer) => [offer.available, offer.reason]))
            .toEqual([[false, null], [false, null]])
    })

    test("the control shows once the state is read and unblocked", () => {
        expect(decisionControlShown(null)).toBe(false)
        expect(decisionControlShown(state({ blockedReason: "staleCommits" }))).toBe(false)
        expect(decisionControlShown(state())).toBe(true)
        expect(decisionControlShown(ownPullRequest())).toBe(true)
    })
})

describe("decisionEligibility", () => {
    test("an approval needs no note", () => {
        expect(decisionEligibility(state(), "github", "approve", "")).toEqual({ eligible: true, reason: null })
    })

    test("GitHub's request for changes needs words, and blank ones are none", () => {
        const empty = decisionEligibility(state(), "github", "requestChanges", "  \n")
        expect(empty.eligible).toBe(false)
        expect(empty.reason).toBe("Say what needs to change before requesting changes.")
        expect(decisionEligibility(state(), "github", "requestChanges", "Rename it.").eligible).toBe(true)
    })

    test("BitBucket's request for changes is a bare mark", () => {
        expect(decisionEligibility(state(), "bitbucket", "requestChanges", "")).toEqual({ eligible: true, reason: null })
    })

    test("a note at the limit passes and one byte past it does not", () => {
        expect(decisionEligibility(state(), "github", "approve", "a".repeat(MAX_BODY_BYTES)).eligible).toBe(true)
        const over = decisionEligibility(state(), "github", "approve", "a".repeat(MAX_BODY_BYTES + 1))
        expect(over.eligible).toBe(false)
        expect(over.reason).toBe("The note is longer than 30 KiB.")
    })

    test("a withheld outcome says why, and an unread state says it is not offered", () => {
        expect(decisionEligibility(ownPullRequest(), "github", "approve", "")).toEqual({
            eligible: false,
            reason: "Approve is unavailable: you cannot review your own pull request",
        })
        expect(decisionEligibility(null, "github", "requestChanges", "x").reason)
            .toBe("Request changes is unavailable: not offered for this pull request")
    })
})

describe("decisionAction", () => {
    test("GitHub's carries the note the reviewer wrote", () => {
        expect(decisionAction("github", "approve", "Looks good."))
            .toEqual({ kind: "submitReview", decision: "approve", body: "Looks good." })
    })

    test("a blank note is no note", () => {
        expect(decisionAction("github", "approve", "  ")).toEqual({ kind: "submitReview", decision: "approve" })
    })

    test("BitBucket's never carries one", () => {
        expect(decisionAction("bitbucket", "requestChanges", "Rename it."))
            .toEqual({ kind: "submitReview", decision: "requestChanges" })
    })
})
