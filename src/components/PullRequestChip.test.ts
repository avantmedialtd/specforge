import { describe, expect, test } from "bun:test"
import type { LinkedPullRequest } from "../types"
import { createElement } from "react"
import { renderToStaticMarkup } from "react-dom/server"
import { overflowChipLabel, PullRequestChip, pullRequestChipLabel } from "./PullRequestChip"

function linked(overrides: Partial<LinkedPullRequest> = {}): LinkedPullRequest {
    return {
        provider: "github",
        role: "authored",
        id: 42,
        title: "Add the panel",
        url: "https://github.com/acme/api/pull/42",
        repoFullName: "acme/api",
        draft: false,
        checks: null,
        conflicting: false,
        review: { approvals: 1, changesRequested: 0, pending: 2 },
        ...overrides,
    }
}

describe("pullRequestChipLabel", () => {
    test("states provider, repository, number, title, role and review in words", () => {
        expect(pullRequestChipLabel(linked())).toBe(
            "GitHub pull request #42 in acme/api: Add the panel. Yours. " +
                "1 approved · 0 changes requested · 2 pending",
        )
    })

    test("says the checks state in words, and the draft and conflict markers", () => {
        const label = pullRequestChipLabel(
            linked({ checks: "failing", draft: true, conflicting: true }),
        )
        expect(label).toContain("Checks failing")
        expect(label).toContain("Draft")
        expect(label).toContain("Merge conflicts")
    })

    test("a review request and a BitBucket pull request are named as such", () => {
        expect(pullRequestChipLabel(linked({ role: "reviewRequested" }))).toContain(
            "Awaiting your review",
        )
        expect(pullRequestChipLabel(linked({ provider: "bitbucket" }))).toStartWith(
            "BitBucket pull request #42",
        )
    })

    test("an unknown review state is said to be unknown, not zero", () => {
        expect(pullRequestChipLabel(linked({ review: null }))).toContain("Review state unknown")
    })

    test("no checks state, no checks words", () => {
        expect(pullRequestChipLabel(linked())).not.toContain("Checks")
    })
})

describe("overflowChipLabel", () => {
    test("lists every pull request the +N chip stands for", () => {
        expect(
            overflowChipLabel([
                linked({ id: 3, title: "Third" }),
                linked({ id: 4, title: "Fourth", provider: "bitbucket" }),
            ]),
        ).toBe("2 more linked pull requests:\nGitHub #3 — Third\nBitBucket #4 — Fourth")
        expect(overflowChipLabel([linked({ id: 3, title: "Third" })])).toStartWith(
            "1 more linked pull request:",
        )
    })
})

describe("PullRequestChip checks", () => {
    const chip = (checks: LinkedPullRequest["checks"]) =>
        renderToStaticMarkup(createElement(PullRequestChip, { pr: linked({ checks }) }))

    test("failing and pending are the build mark's glyph, as on the tree's row, named by the chip's own label", () => {
        for (const state of ["failing", "pending"] as const) {
            const html = chip(state)
            expect(html).toContain(`pull-request-checks--${state}" aria-hidden="true"><svg class="pull-request-checks-glyph"`)
            // No word in the chip: the glyph alone.
            expect(html).not.toMatch(/Failing<|Pending<|Passing</)
            expect(html).not.toContain("pull-request-chip--checks-passing")
        }
        // Two shapes, so neither is told from the other by its ink alone.
        expect(chip("failing")).toContain('<path d="M3 3l6 6M9 3l-6 6"')
        expect(chip("pending")).toContain("pull-request-checks-core")
    })

    test("passing is the chip's wash and no mark, as on the tree's row; no checks state is neither", () => {
        expect(chip("passing")).toContain('class="ident-chip pull-request-chip pull-request-chip--checks-passing"')
        expect(chip("passing")).not.toContain("pull-request-checks")
        expect(chip("passing")).toContain("Checks passing")
        expect(chip(null)).not.toContain("pull-request-checks")
        expect(chip(null)).not.toContain("pull-request-chip--checks-passing")
    })
})
