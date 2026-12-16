import { expect, test } from "bun:test"
import { renderToStaticMarkup } from "react-dom/server"
import type { PullRequestProvider, ReviewThread } from "../types"
import {
    type PullRequestOps,
    PullRequestOpsContext,
    PullRequestStateActions,
    ThreadResolution,
} from "./PullRequestStateActions"

function ops(provider: PullRequestProvider, available: boolean, failure: PullRequestOps["failure"] = null): PullRequestOps {
    return {
        reference: { provider, owner: "acme", repo: "api", number: 7 },
        available,
        busy: null,
        failure,
        run: async () => true,
    }
}

function thread(resolved: boolean): ReviewThread {
    return {
        id: "T1",
        path: "src/a.ts",
        side: "new",
        line: 3,
        startSide: null,
        startLine: null,
        originalLine: null,
        originalStartLine: null,
        resolved,
        outdated: false,
        replyable: true,
        comments: [],
    }
}

function render(value: PullRequestOps | null, node: React.ReactNode): string {
    return renderToStaticMarkup(<PullRequestOpsContext.Provider value={value}>{node}</PullRequestOpsContext.Provider>)
}

test("a thread offers to resolve or unresolve only while actions are available", () => {
    expect(render(ops("github", true), <ThreadResolution thread={thread(false)} />)).toContain("Resolve conversation")
    expect(render(ops("github", true), <ThreadResolution thread={thread(true)} />)).toContain("Unresolve conversation")
    expect(render(ops("github", false), <ThreadResolution thread={thread(false)} />)).toBe("")
    expect(render(null, <ThreadResolution thread={thread(false)} />)).toBe("")
})

test("a thread's failure is shown beside its own control", () => {
    const html = render(ops("github", true, { key: "thread:T1", text: "GitHub refused: Nope." }),
        <ThreadResolution thread={thread(false)} />)
    expect(html).toContain("GitHub refused: Nope.")
    expect(html).toContain('role="alert"')
})

test("a listed pull request offers merge methods and closing in its provider's words", () => {
    const github = render(ops("github", true), <PullRequestStateActions listed={true} state="open" />)
    expect(github).toContain("Squash and merge")
    expect(github).toContain("Merge…")
    expect(github).toContain("Close pull request…")
    const bitbucket = render(ops("bitbucket", true), <PullRequestStateActions listed={true} state="open" />)
    expect(bitbucket).toContain("Fast-forward")
    expect(bitbucket).toContain("Decline pull request…")
})

// `pull-request-actions`: *A closed GitHub pull request offers reopen*.
test("a closed pull request offers Reopen on GitHub and nothing on BitBucket", () => {
    for (const listed of [true, false]) {
        const github = render(ops("github", true), <PullRequestStateActions listed={listed} state="closed" />)
        expect(github).toContain("Reopen pull request")
        expect(github).toContain("closed without merging")
        expect(github).not.toContain("Merge…")
        expect(github).not.toContain("Close pull request")
        const bitbucket = render(ops("bitbucket", true), <PullRequestStateActions listed={listed} state="closed" />)
        expect(bitbucket).toContain("This pull request was declined.")
        expect(bitbucket).not.toContain("<button")
    }
})

// `pull-request-actions`: *A merged pull request offers no reopen*.
test("a merged pull request offers nothing and says it was merged", () => {
    for (const provider of ["github", "bitbucket"] as const) {
        const html = render(ops(provider, true), <PullRequestStateActions listed={true} state="merged" />)
        expect(html).toContain("This pull request was merged.")
        expect(html).not.toContain("<button")
        expect(html).not.toContain("<select")
    }
})

// `pull-request-actions`: *A pull request that left the list while open offers nothing*.
test("one that left the list while last read open offers nothing and says why", () => {
    for (const provider of ["github", "bitbucket"] as const) {
        const html = render(ops(provider, true), <PullRequestStateActions listed={false} state="open" />)
        expect(html).toContain("It may have been merged or closed")
        expect(html).not.toContain("<button")
    }
})

test("without access the section says so and offers no control", () => {
    const html = render(ops("github", false), <PullRequestStateActions listed={true} state="open" />)
    expect(html).toContain("unavailable now")
    expect(html).not.toContain("<button")
    const closed = render(ops("github", false), <PullRequestStateActions listed={false} state="closed" />)
    expect(closed).toContain("unavailable now")
    expect(closed).not.toContain("<button")
    const merged = render(ops("github", false), <PullRequestStateActions listed={true} state="merged" />)
    expect(merged).toContain("was merged")
    expect(merged).not.toContain("unavailable now")
})
