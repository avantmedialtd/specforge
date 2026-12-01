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
    const github = render(ops("github", true), <PullRequestStateActions listed={true} />)
    expect(github).toContain("Squash and merge")
    expect(github).toContain("Merge…")
    expect(github).toContain("Close pull request…")
    const bitbucket = render(ops("bitbucket", true), <PullRequestStateActions listed={true} />)
    expect(bitbucket).toContain("Fast-forward")
    expect(bitbucket).toContain("Decline pull request…")
})

test("an unlisted pull request offers Reopen on GitHub and nothing on BitBucket", () => {
    const github = render(ops("github", true), <PullRequestStateActions listed={false} />)
    expect(github).toContain("Reopen pull request")
    expect(github).not.toContain("Merge…")
    expect(render(ops("bitbucket", true), <PullRequestStateActions listed={false} />)).toBe("")
})

test("without access the section says so and offers no control", () => {
    const html = render(ops("github", false), <PullRequestStateActions listed={true} />)
    expect(html).toContain("unavailable now")
    expect(html).not.toContain("<button")
})
