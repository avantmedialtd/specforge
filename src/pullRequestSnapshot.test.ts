import { describe, expect, test } from "bun:test"
import {
    getBitbucketPullRequests,
    getGithubPullRequests,
    onBitbucketPullRequestsUpdated,
    onGithubPullRequestsUpdated,
} from "./api"
import {
    CERTIFICATE_HINT,
    checksLabel,
    conversationsLabel,
    PROVIDER_MESSAGES,
    REVIEW_UNKNOWN,
    reviewCellCounts,
    reviewCellTitle,
    SNAPSHOT_SOURCES,
    unavailableReasonText,
} from "./pullRequestSnapshot"
import type { UnavailableReason } from "./types"

describe("provider messages", () => {
    test("the unauthenticated line points at Settings, per provider", () => {
        expect(PROVIDER_MESSAGES.bitbucket.unauthenticated).toContain("Settings")
        expect(PROVIDER_MESSAGES.bitbucket.unauthenticated).toContain("BitBucket")
        expect(PROVIDER_MESSAGES.github.unauthenticated).toContain("Settings")
        expect(PROVIDER_MESSAGES.github.unauthenticated).toContain("GitHub")
    })

    test("the unavailable line names its provider", () => {
        expect(PROVIDER_MESSAGES.bitbucket.unavailable).toBe("BitBucket is unavailable right now.")
        expect(PROVIDER_MESSAGES.github.unavailable).toBe("GitHub is unavailable right now.")
    })
})

// `bitbucket-pull-requests`: *Unavailable and Stale Snapshots Carry a Reason*.
describe("unavailable reasons", () => {
    test("an untrusted certificate says this machine does not trust it, and where a root goes", () => {
        expect(unavailableReasonText({ kind: "certificateUntrusted" })).toBe(
            "this machine does not trust the server's certificate. " +
                "Add your organisation's root CA to the system store or SSL_CERT_FILE.",
        )
    })

    test("each other reason has its own words", () => {
        const cases: [UnavailableReason, string][] = [
            [{ kind: "tls" }, "the secure connection could not be set up."],
            [{ kind: "dns" }, "the host name api.bitbucket.org did not resolve."],
            [{ kind: "connect" }, "the connection was refused, reset or unreachable."],
            [{ kind: "timeout" }, "the request timed out."],
            [{ kind: "httpStatus", status: 503 }, "it answered HTTP 503."],
            [{ kind: "unexpectedResponse" }, "its reply could not be read."],
            [{ kind: "rateLimited" }, "too many requests, so SpecForge waits before asking again."],
        ]
        for (const [reason, words] of cases) {
            expect(unavailableReasonText(reason)).toBe(words)
        }
    })

    test("the certificate hint says how a root CA is added", () => {
        expect(CERTIFICATE_HINT).toContain("update-ca-certificates")
        expect(CERTIFICATE_HINT).toContain("SSL_CERT_FILE")
    })
})

describe("checksLabel", () => {
    test("says each checks state in words", () => {
        expect(checksLabel("passing")).toBe("Checks passing")
        expect(checksLabel("failing")).toBe("Checks failing")
        expect(checksLabel("pending")).toBe("Checks pending")
    })
})

describe("conversationsLabel", () => {
    test("counts unresolved conversations in words", () => {
        expect(conversationsLabel(1)).toBe("1 unresolved conversation")
        expect(conversationsLabel(2)).toBe("2 unresolved conversations")
    })
})

describe("reviewCellCounts", () => {
    const glyphs = (review: Parameters<typeof reviewCellCounts>[0]) =>
        reviewCellCounts(review).map(({ glyph, count }) => `${glyph}${count}`)

    test("reads approvals, changes requested, pending — in that order", () => {
        expect(glyphs({ approvals: 2, changesRequested: 3, pending: 1 })).toEqual([
            "✓2",
            "✗3",
            "○1",
        ])
        expect(
            reviewCellCounts({ approvals: 1, changesRequested: 1, pending: 1 }).map(
                (entry) => entry.kind,
            ),
        ).toEqual(["approvals", "changesRequested", "pending"])
    })

    test("leaves out a count that is zero", () => {
        // The spec's scenario: two approvals, no change requests, one pending.
        expect(glyphs({ approvals: 2, changesRequested: 0, pending: 1 })).toEqual(["✓2", "○1"])
        expect(glyphs({ approvals: 0, changesRequested: 3, pending: 5 })).toEqual(["✗3", "○5"])
    })

    test("no reviews is no counts, and an absent summary is not that", () => {
        expect(reviewCellCounts({ approvals: 0, changesRequested: 0, pending: 0 })).toEqual([])
        expect(REVIEW_UNKNOWN).toBe("?")
    })

    test("the tooltip says the same numbers in words", () => {
        expect(reviewCellTitle({ approvals: 2, changesRequested: 0, pending: 1 })).toBe(
            "2 approved · 0 changes requested · 1 pending",
        )
        expect(reviewCellTitle(null)).toBe("Review state unknown")
    })
})

describe("provider routing", () => {
    test("each provider listens to its own update event", () => {
        expect(SNAPSHOT_SOURCES.github.onUpdated).toBe(onGithubPullRequestsUpdated)
        expect(SNAPSHOT_SOURCES.bitbucket.onUpdated).toBe(onBitbucketPullRequestsUpdated)
        expect(SNAPSHOT_SOURCES.github.onUpdated).not.toBe(SNAPSHOT_SOURCES.bitbucket.onUpdated)
    })

    test("each provider fetches its own snapshot", () => {
        // The fetchers wrap the getters, so pin them by what they call.
        expect(SNAPSHOT_SOURCES.github.fetch.toString()).toContain(getGithubPullRequests.name)
        expect(SNAPSHOT_SOURCES.bitbucket.fetch.toString()).toContain(getBitbucketPullRequests.name)
    })
})
