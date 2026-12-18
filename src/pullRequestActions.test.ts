import { expect, test } from "bun:test"
import {
    actionChangesFeedback,
    actionFailureText,
    actionRefusal,
    actionRefusalText,
    actionsAvailable,
    appendParagraph,
    canReopen,
    closeLabel,
    mergeMethods,
    quoteReply,
    repliesThread,
    stateActionsOffer,
    threadResolution,
} from "./pullRequestActions"
import { blockedReasonText } from "./reviewActions"
import type { ReviewActionState, ReviewCapability } from "./types"

function state(comment: boolean): ReviewActionState {
    const capability = (name: ReviewCapability["name"], available: boolean): ReviewCapability =>
        ({ name, available, reason: available ? null : "no" })
    return {
        reference: { provider: "github", owner: "acme", repo: "api", number: 7 },
        capabilities: [capability("comment", comment), capability("approve", false)],
        blockedReason: null,
    }
}

test("a structured refusal is recognised and anything else is not", () => {
    expect(actionRefusal({ kind: "uncertain" })).toEqual({ kind: "uncertain" })
    expect(actionRefusal({ kind: "noDraft" })).toBeNull()
    expect(actionRefusal(new Error("x"))).toBeNull()
    expect(actionRefusal(null)).toBeNull()
})

test("each refusal reads as a sentence naming the provider where it matters", () => {
    expect(actionRefusalText({ kind: "blocked", reason: "staleCommits" }, "github"))
        .toBe(blockedReasonText("staleCommits"))
    expect(actionRefusalText({ kind: "provider", message: "Pull request is not mergeable" }, "github"))
        .toBe("GitHub refused: Pull request is not mergeable.")
    expect(actionRefusalText({ kind: "uncertain" }, "bitbucket"))
        .toBe("No answer arrived from BitBucket. Refresh to see whether it took effect.")
    expect(actionRefusalText({ kind: "permission", reason: "the review credential may not perform this review action" }, "github"))
        .toBe("The review credential may not perform this review action.")
    expect(actionRefusalText({ kind: "unsupported", reason: "BitBucket cannot reopen a declined pull request" }, "bitbucket"))
        .toBe("BitBucket cannot reopen a declined pull request.")
    expect(actionRefusalText({ kind: "rateLimited", untilUnix: null }, "github"))
        .toBe("GitHub is limiting requests. Try again shortly.")
    expect(actionRefusalText({ kind: "rateLimited", untilUnix: 0 }, "github")).toContain("Try again after")
    expect(actionRefusalText({ kind: "unknownThread" }, "github")).toContain("Refresh")
    expect(actionRefusalText({ kind: "staleAnchor" }, "github"))
        .toBe("That line or thread is not in the pull request as last read. Refresh and try again.")
    expect(actionRefusalText({ kind: "heldPending" }, "github")).toContain("pending")
    expect(actionRefusal({ kind: "staleAnchor" })).toEqual({ kind: "staleAnchor" })
    expect(actionRefusal({ kind: "heldPending" })).toEqual({ kind: "heldPending" })
})

test("a rejection that is no refusal keeps its own words", () => {
    expect(actionFailureText(new Error("socket closed"), "github")).toBe("socket closed")
    expect(actionFailureText("plain", "github")).toBe("plain")
    expect(actionFailureText({ kind: "uncertain" }, "github")).toContain("GitHub")
})

test("actions are offered exactly while the Comment capability is", () => {
    expect(actionsAvailable(state(true))).toBe(true)
    expect(actionsAvailable(state(false))).toBe(false)
    expect(actionsAvailable(null)).toBe(false)
})

test("a thread offers the opposite of its state", () => {
    expect(threadResolution("T", false)).toEqual({
        label: "Resolve conversation", action: { kind: "resolveThread", threadId: "T" },
    })
    expect(threadResolution("T", true)).toEqual({
        label: "Unresolve conversation", action: { kind: "unresolveThread", threadId: "T" },
    })
})

test("each provider names its merge methods, closing and reopening its own way", () => {
    expect(mergeMethods("github").map((entry) => entry.method)).toEqual(["merge", "squash", "rebase"])
    expect(mergeMethods("bitbucket").map((entry) => entry.label)).toEqual(["Merge commit", "Squash", "Fast-forward"])
    expect(closeLabel("github")).toBe("Close pull request")
    expect(closeLabel("bitbucket")).toBe("Decline pull request")
    expect(canReopen("github")).toBe(true)
    expect(canReopen("bitbucket")).toBe(false)
})

// `pull-request-actions`: *Immediate Pull-Request Actions*; design D4.
test("an open, listed pull request offers Merge and Close and says nothing", () => {
    for (const provider of ["github", "bitbucket"] as const) {
        expect(stateActionsOffer(provider, "open", true)).toEqual({ mergeAndClose: true, reopen: false, note: null })
    }
})

test("a merged pull request offers nothing and says it was merged, listed or not", () => {
    for (const provider of ["github", "bitbucket"] as const) {
        for (const listed of [true, false]) {
            expect(stateActionsOffer(provider, "merged", listed)).toEqual({
                mergeAndClose: false, reopen: false, note: "This pull request was merged.",
            })
        }
    }
})

test("a closed GitHub pull request offers Reopen alone, and a declined BitBucket one nothing", () => {
    for (const listed of [true, false]) {
        expect(stateActionsOffer("github", "closed", listed)).toEqual({
            mergeAndClose: false, reopen: true, note: "This pull request was closed without merging.",
        })
        expect(stateActionsOffer("bitbucket", "closed", listed)).toEqual({
            mergeAndClose: false, reopen: false, note: "This pull request was declined.",
        })
    }
})

test("one that left the list while last read open offers nothing and says why it may have left", () => {
    const github = stateActionsOffer("github", "open", false)
    expect(github.mergeAndClose).toBe(false)
    expect(github.reopen).toBe(false)
    expect(github.note).toBe(
        "This pull request is no longer listed. It may have been merged or closed, "
            + "or your review is no longer requested; its page on GitHub says where it stands.",
    )
    expect(stateActionsOffer("bitbucket", "open", false).note).toContain("its page on BitBucket says")
})

test("the comment refusals are recognised and worded", () => {
    for (const refusal of [
        { kind: "unknownComment" },
        { kind: "notPermitted" },
        { kind: "invalidBody", reason: "a comment cannot be empty" },
    ] as const) {
        expect(actionRefusal(refusal)).toEqual(refusal)
    }
    expect(actionRefusalText({ kind: "unknownComment" }, "github"))
        .toBe("This comment is not in the pull request as last read. Refresh and try again.")
    expect(actionRefusalText({ kind: "notPermitted" }, "bitbucket")).toBe("You can't change this comment.")
    expect(actionRefusalText({ kind: "invalidBody", reason: "a comment cannot be empty" }, "github"))
        .toBe("A comment cannot be empty.")
})

test("a GitHub reply quotes the comment it answers, by name", () => {
    expect(quoteReply("ada", "Why a mutex?\n\nContention is low.\n\n")).toBe(
        "ada wrote:\n\n> Why a mutex?\n>\n> Contention is low.\n\n",
    )
    expect(quoteReply(null, "Gone.")).toBe("A deleted account wrote:\n\n> Gone.\n\n")
    expect(quoteReply("ada", "x")).not.toContain("@")
})

test("a quote joins what the reader has written as a paragraph of its own", () => {
    expect(appendParagraph("", "q")).toBe("q")
    expect(appendParagraph("  \n", "q")).toBe("q")
    expect(appendParagraph("Agreed.\n\n", "q")).toBe("Agreed.\n\nq")
})

test("only BitBucket threads a conversation reply", () => {
    expect(repliesThread("bitbucket")).toBe(true)
    expect(repliesThread("github")).toBe(false)
})

test("comments and resolutions change a row's feedback; state changes do not", () => {
    for (const action of [
        { kind: "addComment", body: "Yes" },
        { kind: "addComment", body: "Yes", replyTo: "c1" },
        { kind: "editComment", commentId: "c1", body: "Yes" },
        { kind: "deleteComment", commentId: "c1" },
        { kind: "resolveThread", threadId: "t1" },
        { kind: "unresolveThread", threadId: "t1" },
        { kind: "addInlineComment", path: "a.ts", side: "new", line: 3, body: "Yes" },
        { kind: "replyToThread", threadId: "t1", body: "Yes" },
        { kind: "submitReview", decision: "approve" },
    ] as const) {
        expect(actionChangesFeedback(action)).toBe(true)
    }
    for (const action of [
        { kind: "merge", method: "squash" }, { kind: "close" }, { kind: "reopen" },
    ] as const) {
        expect(actionChangesFeedback(action)).toBe(false)
    }
})
