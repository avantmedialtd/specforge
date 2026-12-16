import { describe, expect, test } from "bun:test"
import {
    publishShownPullRequest,
    shownPullRequest,
    withdrawShownPullRequest,
    type ShownPullRequest,
} from "./pullRequestShown"

const acme: ShownPullRequest = {
    reference: { provider: "github", owner: "acme", repo: "api", number: 42 },
    commits: { head: "h".repeat(40), base: "b".repeat(40) },
    notice: null,
    lastMarkedHead: null,
    page: { url: "https://github.com/acme/api/pull/42", through: "snapshot" },
}

describe("the shown pull request", () => {
    test("an equal value keeps the one held", () => {
        publishShownPullRequest(acme)
        const held = shownPullRequest()
        publishShownPullRequest({
            ...acme,
            reference: { ...acme.reference, owner: "ACME" },
            commits: { ...acme.commits! },
            page: { ...acme.page! },
        })
        expect(shownPullRequest()).toBe(held)
        publishShownPullRequest(null)
    })

    test("each field that differs replaces it", () => {
        for (const next of [
            { ...acme, commits: { head: "p".repeat(40), base: "b".repeat(40) } },
            { ...acme, commits: { head: "h".repeat(40), base: "r".repeat(40) } },
            { ...acme, commits: null },
            { ...acme, commits: null, notice: "GitHub didn't accept the token" },
            { ...acme, lastMarkedHead: "h".repeat(40) },
            { ...acme, page: null },
            { ...acme, page: { url: acme.page!.url, through: "link" as const } },
            { ...acme, page: { url: "https://github.com/acme/api/pull/43", through: "snapshot" as const } },
            { ...acme, reference: { ...acme.reference, number: 7 } },
        ]) {
            publishShownPullRequest(acme)
            publishShownPullRequest(next)
            expect(shownPullRequest()).toBe(next)
        }
        publishShownPullRequest(null)
    })

    test("withdrawing leaves another view's value in place", () => {
        const other = { ...acme, reference: { ...acme.reference, number: 7 } }
        publishShownPullRequest(other)
        withdrawShownPullRequest(acme)
        expect(shownPullRequest()).toBe(other)
        withdrawShownPullRequest(other)
        expect(shownPullRequest()).toBeNull()
        withdrawShownPullRequest(other)
        expect(shownPullRequest()).toBeNull()
    })
})
